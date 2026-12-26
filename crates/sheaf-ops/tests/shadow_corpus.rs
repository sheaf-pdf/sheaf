//! Every page of the files tier-text reads (every form, the pool's sample,
//! every scan and the conformance suites' files that claim PDF/UA), drawn by
//! both of the engines sheaf can draw with ([`RenderEngine`]) and each pair
//! of pictures scored by the PDF family's rubric (M18 slice 28): how far the
//! pure-Rust engine is from PDFium, the default. How many pages come to each
//! grade, and how many an engine doesn't draw, are held exactly, by set, in
//! [`HELD`]: one that moves either way fails, so what a change to either
//! engine mends is written down with it, and so is what it breaks. A panic
//! is held by nothing: there is none. It gates nothing but itself, and
//! nothing here says the two should agree: PDFium isn't right by being
//! PDFium.
//!
//! # What's drawn
//!
//! Each page [`WIDTH`] pixels wide, with its annotations and widgets
//! ([`Draw::ALL`]), RGBA, through [`Pictures`] over the file's own bytes, so
//! a page is the size sheaf reads of it under both engines. That is each
//! file as it's opened, which is what the page view's first engine draws.
//! It isn't what an export draws, though an export draws through
//! [`Pictures`] too: an export's engine opens the print file sheaf writes of
//! the pages, and can draw a page whose own file an engine refuses (the
//! `rust:locked` pages here are of files the pure-Rust engine doesn't open
//! as they are, and exports in it all the same). So no file sheaf wrote is
//! scored here: not a print file, a page's group, a mark of sheaf's nor a
//! field's appearance it made. And of each file's
//! first page, a tile too, as the page view asks for one: a part of the page
//! [`TILE_PAGE`] pixels wide, turned as the file's path says ([`tile`],
//! [`turn`]: render_dump.rs's `tl=`). Tiles are counted apart, each count
//! with `tile:` before it.
//!
//! # The counts
//!
//! `files` are what's read. `file:unread` sheaf doesn't read, so nothing
//! draws them; `file:pdfium` only PDFium opens, `file:rust` only the
//! pure-Rust engine, `file:neither` neither does.
//!
//! `pages` are those sheaf reads of them, each counted once more by what
//! came of it ([`PAIR`]):
//!
//! - `exact`, `imperceptible`, `subtle`, `noticeable`, `divergent`: the
//!   rubric's grade of the pure-Rust engine's picture against PDFium's
//!   (a score of 100, the same bytes; from 98; from 92; from 75; under);
//! - `blank`: both pictures are one color, and the same: exact for nothing,
//!   so in no grade. A page only one engine leaves blank is graded;
//! - `rust:<why>`: the pure-Rust engine doesn't draw it, and PDFium does;
//!   `pdfium:<why>` the other way round. Why is one of [`Why`]:
//!   `budget`, the render's work or memory ran out; `dimensions`, a picture
//!   too large; `unreadable`, what can't be read; `locked`, what it can't
//!   decrypt; `rasterizer`, a panic of its rasterizer that the engine keeps;
//!   `no-page`, no such page as it counts them; or `other`;
//! - `neither`: neither engine draws it;
//! - `unscored`: both do, in a size the rubric doesn't take (past 64
//!   megapixels: a page under a point wide);
//! - `unopened`: a page of a file an engine doesn't open.
//!
//! And `approximated`, whatever its class: pages the pure-Rust engine says
//! it drew approximately, something substituted, simplified or skipped.
//!
//! # Running it
//!
//! PDFium draws on one thread, the files in their paths' order, since what
//! it draws can turn on what the process drew before; the pure-Rust engine
//! draws and the rubric scores beside it, a page a thread, on threads of the
//! default stack, as the pool's draw threads have. So two runs over the same
//! code and library count and write the same.
//!
//! - `SHEAF_SHADOW_DUMP=<file>` ([`DUMP`]) also writes a line a picture: its
//!   path, page from 1, set, `page` or `tile`, class, score, the rubric's
//!   three penalties (for structure, color and edges), its worst tile of 16
//!   by 16 pixels, `approximated` or `-`, and each engine's picture (its
//!   size and a checksum) or why there's none, the pure-Rust engine's first;
//!   and a line a file that doesn't open.
//! - `SHEAF_SHADOW_ONLY=<corpus paths, comma-separated>` ([`ONLY`]) draws
//!   those alone, prints their lines and holds nothing.
//! - `SHEAF_SHADOW_OUT=<directory>` ([`OUT`]) keeps each divergent pair as
//!   a PNG, the pure-Rust engine's picture on the left and PDFium's on the
//!   right: with [`ONLY`], every pair.
//! - `SHEAF_SHADOW_WRITE_HELD=1` ([`WRITE_HELD`]) writes [`HELD`] from what
//!   a whole run counts.
//!
//! ```sh
//! just tier-shadow
//! SHEAF_SHADOW_DUMP=$PWD/target/shadow.tsv just tier-shadow
//! ```
//!
//! In release, about 17 minutes. It skips where there's no corpus (see
//! `sheaf_doc::forms::corpus`), and needs libpdfium
//! (`scripts/fetch-pdfium.sh`).

use std::collections::{BTreeMap, BTreeSet};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock, mpsc};
use std::time::Instant;

use sheaf_doc::content::interp::GfxError;
use sheaf_doc::forms::corpus::Corpus;
use sheaf_doc::forms::fixture::Form;
use sheaf_doc::pdf::render::BackendError;
use sheaf_doc::pdf::render::raster::{Error as RasterError, LimitKind};
use sheaf_doc::pdf::render::rubric::{Grade, RgbaImage, RgbaImageExt, VisualScore, score_images};
use sheaf_doc::pdf::{BudgetExhausted, annots, forms};
use sheaf_doc::store::{BlobKind, Store};
use sheaf_doc::{PageSize, Rotation, Src};
use sheaf_image::raster::{PixelFormat, Raster};
use sheaf_render::{Draw, Job, Pictures, RenderEngine};

/// How wide each page is drawn, in pixels: a pixel a point on a Letter
/// page.
const WIDTH: u32 = 612;

/// How wide the page is that a tile is of, how far across the tile starts,
/// and its sides at most: render_dump.rs's.
const TILE_PAGE: u32 = 2 * WIDTH;
const TILE_X: u32 = WIDTH / 2;
const TILE_SIDE: u32 = 512;

/// The counts, held: a line a count ([`counts`]), a column a set
/// ([`SETS`]), after the lines of `#` that say what they are.
const HELD: &str = "tests/shadow_corpus_held.tsv";

/// Set, a whole run writes [`HELD`] from what it counts.
const WRITE_HELD: &str = "SHEAF_SHADOW_WRITE_HELD";

/// Where a run's lines go, if anywhere: an absolute path.
const DUMP: &str = "SHEAF_SHADOW_DUMP";

/// Corpus paths, comma-separated, to draw alone.
const ONLY: &str = "SHEAF_SHADOW_ONLY";

/// Where divergent pairs' pictures go, if anywhere: an absolute path.
const OUT: &str = "SHEAF_SHADOW_OUT";

/// The sets of files read, each file under the first that names it.
const SETS: [&str; 4] = ["forms", "pool sample", "scans", "PDF/UA"];

/// The counts of files, in [`HELD`]'s order.
const FILE: [&str; 5] = [
    "files",
    "file:unread",
    "file:pdfium",
    "file:rust",
    "file:neither",
];

/// What came of a page, or of a tile: every class a [`Pair`] has, in
/// [`HELD`]'s order.
const PAIR: [&str; 23] = [
    "exact",
    "imperceptible",
    "subtle",
    "noticeable",
    "divergent",
    "blank",
    "rust:budget",
    "rust:dimensions",
    "rust:unreadable",
    "rust:locked",
    "rust:rasterizer",
    "rust:no-page",
    "rust:other",
    "pdfium:budget",
    "pdfium:dimensions",
    "pdfium:unreadable",
    "pdfium:locked",
    "pdfium:rasterizer",
    "pdfium:no-page",
    "pdfium:other",
    "neither",
    "unscored",
    "unopened",
];

/// The count of pages the pure-Rust engine draws approximately.
const APPROXIMATED: &str = "approximated";

/// What a tile's counts have before them.
const TILE: &str = "tile:";

/// Every count there is, in [`HELD`]'s order.
fn counts() -> Vec<String> {
    let pairs = |all: &str, before: &str| -> Vec<String> {
        std::iter::once(all.to_string())
            .chain((PAIR.iter().chain([&APPROXIMATED])).map(|name| format!("{before}{name}")))
            .collect()
    };
    let files = FILE.iter().map(ToString::to_string);
    (files.chain(pairs("pages", "")))
        .chain(pairs("tiles", TILE))
        .collect()
}

type Counts = BTreeMap<String, u64>;

fn add(counts: &mut Counts, name: impl Into<String>) {
    *counts.entry(name.into()).or_default() += 1;
}

/// Why an engine doesn't draw a page of a file it opened.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Why {
    Budget,
    Dimensions,
    Unreadable,
    Locked,
    Rasterizer,
    NoPage,
    Other,
}

impl Why {
    const ALL: [Why; 7] = [
        Why::Budget,
        Why::Dimensions,
        Why::Unreadable,
        Why::Locked,
        Why::Rasterizer,
        Why::NoPage,
        Why::Other,
    ];

    /// The class of a page `engine` doesn't draw for it.
    fn class(self, engine: RenderEngine) -> &'static str {
        let of = match engine {
            RenderEngine::Rust => 6,
            RenderEngine::Pdfium => 13,
        };
        PAIR[of + Why::ALL.iter().position(|w| *w == self).unwrap()]
    }

    /// Of what a draw failed with. What isn't the family's error is sheaf's
    /// own refusal of a picture past the most it asks an engine for.
    fn of(error: &anyhow::Error) -> Why {
        let Some(error) = error.downcast_ref::<BackendError>() else {
            return Why::Dimensions;
        };
        let error = match error {
            BackendError::Raster(error) => error,
            BackendError::PageOutOfBounds { .. } => return Why::NoPage,
            BackendError::Locked => return Why::Locked,
            _ => return Why::Other,
        };
        match error {
            RasterError::Budget(_)
            | RasterError::Gfx(GfxError::Budget(_))
            | RasterError::Annot(annots::Error::Budget(_))
            | RasterError::Form(forms::Error::Budget(_)) => Why::Budget,
            RasterError::Limit(LimitKind::Dimensions | LimitKind::Pixels)
            | RasterError::InvalidViewport(_) => Why::Dimensions,
            RasterError::Unreadable(_)
            | RasterError::Pages(_)
            | RasterError::Gfx(GfxError::Unreadable(_) | GfxError::FormStream { .. })
            | RasterError::Annot(annots::Error::Unreadable(_))
            | RasterError::Form(forms::Error::Unreadable(_)) => Why::Unreadable,
            RasterError::RasterizerPanic => Why::Rasterizer,
            _ => Why::Other,
        }
    }
}

/// A picture of a page, or why there's none: a class of [`Why`], and the
/// engine's words.
type Drawn = Result<Raster, (Why, String)>;

/// `said` on a line of a dump.
fn one_line(said: &str) -> String {
    said.replace(['\n', '\r', '\t'], " ")
}

/// What `drawn` is, told in a dump: its size and a checksum of its pixels,
/// or why there's none.
fn told(drawn: &Drawn) -> String {
    match drawn {
        Ok(r) => format!(
            "{}x{}:{}",
            r.width,
            r.height,
            sheaf_util::checksum_hex(&r.data)
        ),
        Err((_, why)) => format!("none: {}", one_line(why)),
    }
}

/// How two pictures of a page compare: its class, one of [`PAIR`], and its
/// score where it's graded.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Pair {
    class: &'static str,
    score: Option<VisualScore>,
}

impl Pair {
    fn of(rust: &Drawn, pdfium: &Drawn) -> Pair {
        let ungraded = |class| Pair { class, score: None };
        let (rust, pdfium) = match (rust, pdfium) {
            (Ok(rust), Ok(pdfium)) => (rust, pdfium),
            (Err((why, _)), Ok(_)) => return ungraded(why.class(RenderEngine::Rust)),
            (Ok(_), Err((why, _))) => return ungraded(why.class(RenderEngine::Pdfium)),
            (Err(_), Err(_)) => return ungraded("neither"),
        };
        assert_eq!(
            (rust.width, rust.height),
            (pdfium.width, pdfium.height),
            "both engines draw the size they're asked"
        );
        if rust.data == pdfium.data && one_color(rust) {
            return ungraded("blank");
        }
        let image = |r: &Raster| RgbaImage::from_rgba(r.width, r.height, r.data.clone());
        // The only sizes it doesn't take are too large: neither is empty.
        let (Ok(rust), Ok(pdfium)) = (image(rust), image(pdfium)) else {
            return ungraded("unscored");
        };
        let score = score_images(&rust, &pdfium).expect("two pictures of a size are scored");
        let class = match score.grade {
            Grade::Exact => "exact",
            Grade::Imperceptible => "imperceptible",
            Grade::Subtle => "subtle",
            Grade::Noticeable => "noticeable",
            Grade::Divergent => "divergent",
        };
        let score = Some(score);
        Pair { class, score }
    }

    /// Its columns of a dump: its class, score, penalties and worst tile.
    fn columns(&self) -> String {
        let Some(s) = self.score else {
            return format!("{}\t-\t-\t-", self.class);
        };
        format!(
            "{}\t{:.2}\tstruct={:.2} color={:.2} edge={:.2}\t{},{}",
            self.class,
            s.score,
            s.struct_pen,
            s.color_pen,
            s.edge_pen,
            s.worst_tile.0,
            s.worst_tile.1
        )
    }
}

/// Whether every pixel of `raster` is the same.
fn one_color(raster: &Raster) -> bool {
    let (pixels, _) = raster.data.as_chunks::<4>();
    pixels.iter().all(|px| *px == pixels[0])
}

/// The turn the tile of the file at `path` is drawn at: a quarter turn
/// clockwise for each of its path's checksum mod 4, so each turn is drawn
/// over about a quarter of the files, and a file turns alike in every run.
fn turn(path: &str) -> Rotation {
    Rotation::from_degrees(90 * (sheaf_util::checksum(path.as_bytes()) % 4) as i32)
}

/// The tile drawn of a page `size` points, turned by `rotation`: of the page
/// [`TILE_PAGE`] pixels wide once turned, the part from [`TILE_X`] across
/// and a quarter of the way down, up to [`TILE_SIDE`] each way, and inside
/// the page.
fn tile(size: PageSize, rotation: Rotation) -> Job {
    let shown = size.rotated(rotation);
    let page_width = TILE_PAGE;
    let page_height = ((page_width as f32) * shown.height / shown.width.max(1.0))
        .round()
        .max(1.0) as u32;
    let (x, y) = (TILE_X, page_height / 4);
    Job::Tile {
        page_width,
        page_height,
        x,
        y,
        w: TILE_SIDE.min(page_width - x),
        h: TILE_SIDE.min(page_height - y),
        rotation,
    }
}

/// Every file read, by path, and its set: tier-text's (text_corpus.rs's
/// `picks`), narrowed by [`ONLY`].
fn picks(corpus: &Corpus) -> BTreeMap<String, &'static str> {
    let list = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../bench/pool-sample.txt");
    let pool = std::fs::read_to_string(list).expect("bench/pool-sample.txt");
    let pool = pool.lines().map(str::trim).filter(|l| !l.is_empty());
    let [forms_set, pool_set, scans_set, ua_set] = SETS;
    let forms = (corpus.forms().unwrap().into_iter()).map(|e| (e.path, forms_set));
    let pool = pool.map(|path| (path.to_string(), pool_set));
    let scans = (corpus.scans().unwrap().into_iter()).map(|e| (e.path, scans_set));
    let ua = (corpus.conformance().unwrap().into_iter())
        .filter(|e| e.column("claims").contains("PDF/UA"))
        .map(|e| (e.path, ua_set));
    let mut picks = BTreeMap::new();
    for (path, set) in forms.chain(pool).chain(scans).chain(ua) {
        picks.entry(path).or_insert(set);
    }
    let Ok(only) = std::env::var(ONLY) else {
        return picks;
    };
    let named: BTreeSet<&str> = (only.split(',').map(str::trim))
        .filter(|p| !p.is_empty())
        .collect();
    assert!(!named.is_empty(), "{ONLY} is set but names no file");
    picks.retain(|path, _| named.contains(path.as_str()));
    assert_eq!(
        picks.len(),
        named.len(),
        "{ONLY} names a file the tier doesn't read: {only}"
    );
    picks
}

/// Which pairs' pictures are kept, and where.
#[derive(Debug, Clone, Copy)]
struct Keep<'a> {
    dir: &'a Path,
    /// Every pair, not the divergent alone.
    all: bool,
}

impl Keep<'_> {
    /// Both pictures of `line`'s pair as one PNG, if it's one to keep.
    fn pair(&self, name: &str, pair: &Pair, rust: &Drawn, pdfium: &Drawn) {
        let (Ok(rust), Ok(pdfium)) = (rust, pdfium) else {
            return;
        };
        if !self.all && pair.class != "divergent" {
            return;
        }
        const BETWEEN: u32 = 8;
        let gap = [0xff, 0, 0xff, 0xff].repeat(BETWEEN as usize);
        let stride = rust.width as usize * 4;
        let rows = (rust.data.chunks_exact(stride)).zip(pdfium.data.chunks_exact(stride));
        let data: Vec<u8> = rows.flat_map(|(r, p)| [r, &gap, p].concat()).collect();
        let (width, height) = (rust.width * 2 + BETWEEN, rust.height);
        let picture = image::RgbaImage::from_raw(width, height, data).expect("two pictures' rows");
        let to = self.dir.join(format!("{name}.png"));
        (picture.save(&to)).unwrap_or_else(|e| panic!("{}: {e}", to.display()));
    }
}

/// A file sheaf read, drawn by PDFium: what the threads that draw it again
/// share.
struct Shadowed {
    index: usize,
    src: Src,
    /// Whether PDFium opened it, or why not.
    pdfium: Result<(), String>,
    /// It open in the pure-Rust engine, once a thread asks for it, or why
    /// it isn't.
    rust: OnceLock<Result<Pictures, String>>,
}

/// What a thread is asked for.
enum Ask {
    /// The file opened, and how that went told.
    Open(Arc<Shadowed>),
    /// One of its pages, or its first page's tile, drawn again beside
    /// PDFium's.
    Draw {
        file: Arc<Shadowed>,
        page: u32,
        tile: bool,
        job: Job,
        pdfium: Drawn,
    },
}

/// What came of a file, or of a part of it: its counts, its dump's lines,
/// by where they go, and what panicked.
#[derive(Default)]
struct Told {
    counts: Counts,
    lines: BTreeMap<(u32, bool), String>,
    panics: Vec<String>,
}

impl Told {
    fn merge(&mut self, other: Told) {
        for (name, n) in other.counts {
            *self.counts.entry(name).or_default() += n;
        }
        self.lines.extend(other.lines);
        self.panics.extend(other.panics);
    }
}

/// What `panic` said.
fn said(panic: Box<dyn std::any::Any + Send>) -> String {
    (panic.downcast_ref::<&str>().map(|s| s.to_string()))
        .or_else(|| panic.downcast_ref::<String>().cloned())
        .unwrap_or_else(|| "a panic".into())
}

/// `ask` asked, a panic of it an error, told of `what`.
fn guarded<T>(panics: &mut Vec<String>, what: &str, ask: impl FnOnce() -> T) -> Result<T, String> {
    catch_unwind(AssertUnwindSafe(ask)).map_err(|panic| {
        let said = said(panic);
        panics.push(format!("{what}: {said}"));
        said
    })
}

/// `src` open in `engine`.
fn opened(src: &Src, engine: RenderEngine) -> Result<Pictures, String> {
    Pictures::of(src.clone(), engine).map_err(|e| format!("{e:#}"))
}

/// Page `page` of `pictures` as the tier draws it, and whether the engine
/// says it drew it approximately.
fn drawn(pictures: &Pictures, page: u32, job: Job) -> (Drawn, bool) {
    match pictures.draw_telling(page, job, PixelFormat::Rgba, Draw::ALL) {
        Ok((raster, approximated)) => (Ok(raster), approximated),
        Err(e) => (Err((Why::of(&e), format!("{e:#}"))), false),
    }
}

/// How the file at `path`, of `set`, opened in the two engines.
fn open(file: &Shadowed, path: &str, set: &str) -> Told {
    let mut out = Told::default();
    let rust = guarded(&mut out.panics, path, || {
        let rust = (file.rust).get_or_init(|| opened(&file.src, RenderEngine::Rust));
        rust.as_ref().map(|_| ()).map_err(String::clone)
    });
    let (name, why) = match (&file.pdfium, rust.and_then(|rust| rust)) {
        (Ok(()), Ok(())) => return out,
        (Ok(()), Err(e)) => ("file:pdfium", format!("the pure-Rust engine: {e}")),
        (Err(e), Ok(())) => ("file:rust", format!("PDFium: {e}")),
        (Err(p), Err(r)) => (
            "file:neither",
            format!("the pure-Rust engine: {r}; PDFium: {p}"),
        ),
    };
    add(&mut out.counts, name);
    let line = format!("{path}\t-\t{set}\t{name}\t{}", one_line(&why));
    out.lines.insert((0, false), line);
    out
}

/// Page `page` of the file at `path`, of `set`, or its tile, drawn as `job`
/// says by the pure-Rust engine and set beside `pdfium`, PDFium's picture.
#[allow(clippy::too_many_arguments)]
fn shadow(
    file: &Shadowed,
    path: &str,
    set: &str,
    page: u32,
    tile: bool,
    job: Job,
    pdfium: &Drawn,
    keep: Option<Keep<'_>>,
) -> Told {
    let mut out = Told::default();
    let (before, all, kind) = if tile {
        (TILE, "tiles", "tile")
    } else {
        ("", "pages", "page")
    };
    let what = format!("{path} {kind} {}", page + 1);
    let shown = guarded(&mut out.panics, &what, || {
        let rust = (file.rust).get_or_init(|| opened(&file.src, RenderEngine::Rust));
        let Some(rust) = rust.as_ref().ok().filter(|_| file.pdfium.is_ok()) else {
            let class = "unopened";
            return (Pair { class, score: None }, false, "-\t-".to_string());
        };
        let (rust, approximated) = drawn(rust, page, job);
        let pair = Pair::of(&rust, pdfium);
        if let Some(keep) = keep {
            let name = format!("{}-{}.{kind}", path.replace('/', "_"), page + 1);
            keep.pair(&name, &pair, &rust, pdfium);
        }
        let pictures = format!("{}\t{}", told(&rust), told(pdfium));
        (pair, approximated, pictures)
    });
    let Ok((pair, approximated, pictures)) = shown else {
        return out;
    };
    add(&mut out.counts, all);
    add(&mut out.counts, format!("{before}{}", pair.class));
    if approximated {
        add(&mut out.counts, format!("{before}{APPROXIMATED}"));
    }
    let approximated = if approximated { APPROXIMATED } else { "-" };
    let line = format!(
        "{path}\t{}\t{set}\t{kind}\t{}\t{approximated}\t{pictures}",
        page + 1,
        pair.columns()
    );
    out.lines.insert((page + 1, tile), line);
    out
}

/// Every file of `files` (its path, its set), its bytes from `read`, in
/// their order: PDFium's pictures on this thread, one after another, the
/// pure-Rust engine's and the scores on others, a page a thread.
fn shadow_all(
    files: &[(&str, &str)],
    read: impl Fn(&str) -> Vec<u8>,
    keep: Option<Keep<'_>>,
) -> Vec<Told> {
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get().min(16));
    // As many pictures wait, drawn by PDFium, as are being drawn again.
    let (send, receive) = mpsc::sync_channel::<Ask>(threads);
    let receive = Mutex::new(receive);
    let out: Vec<Mutex<Told>> = files.iter().map(|_| Mutex::default()).collect();
    let tell = |index: usize, told: Told| out[index].lock().unwrap().merge(told);
    std::thread::scope(|s| {
        for _ in 0..threads {
            s.spawn(|| {
                loop {
                    let next = receive.lock().unwrap().recv();
                    let Ok(ask) = next else { break };
                    let (index, told) = match &ask {
                        Ask::Open(file) => {
                            let (path, set) = files[file.index];
                            (file.index, open(file, path, set))
                        }
                        Ask::Draw {
                            file,
                            page,
                            tile,
                            job,
                            pdfium,
                        } => {
                            let (path, set) = files[file.index];
                            let told = shadow(file, path, set, *page, *tile, *job, pdfium, keep);
                            (file.index, told)
                        }
                    };
                    tell(index, told);
                }
            });
        }
        for (index, (path, set)) in files.iter().enumerate() {
            let mut here = Told::default();
            add(&mut here.counts, "files");
            let kind = BlobKind::file(Path::new(path), None);
            let bytes = read(path);
            let src = guarded(&mut here.panics, path, || {
                Store::new()
                    .open(bytes.into(), kind)
                    .map_err(|e| format!("{e:#}"))
            });
            let src = match src.and_then(|src| src) {
                Ok(src) => src,
                Err(why) => {
                    add(&mut here.counts, "file:unread");
                    let line = format!("{path}\t-\t{set}\tfile:unread\t{}", one_line(&why));
                    here.lines.insert((0, false), line);
                    tell(index, here);
                    continue;
                }
            };
            let pdfium = opened(&src, RenderEngine::Pdfium);
            let file = Arc::new(Shadowed {
                index,
                src: src.clone(),
                pdfium: pdfium.as_ref().map(|_| ()).map_err(String::clone),
                rust: OnceLock::new(),
            });
            tell(index, here);
            let ask = |ask| send.send(ask).expect("the threads draw on");
            ask(Ask::Open(file.clone()));
            for page in 0..src.page_count() {
                let whole = Job::Page {
                    width: WIDTH,
                    rotation: Rotation::R0,
                };
                let first = (page == 0).then(|| (true, tile(src.page_size(0), turn(path))));
                for (tile, job) in std::iter::once((false, whole)).chain(first) {
                    let pdfium = match &pdfium {
                        Ok(pictures) => drawn(pictures, page, job).0,
                        Err(why) => Err((Why::Other, why.clone())),
                    };
                    let file = file.clone();
                    ask(Ask::Draw {
                        file,
                        page,
                        tile,
                        job,
                        pdfium,
                    });
                }
            }
        }
        drop(send);
    });
    out.into_iter()
        .map(|told| told.into_inner().unwrap())
        .collect()
}

/// The counts by set, a line a count and a column a set.
fn table(by_set: &BTreeMap<&str, Counts>) -> String {
    let names = counts();
    for name in by_set.values().flat_map(BTreeMap::keys) {
        assert!(names.contains(name), "{name} isn't one of the counts");
    }
    let mut out = format!("count\t{}\n", SETS.join("\t"));
    for name in names {
        let n = SETS.map(|set| {
            let n = by_set.get(set).and_then(|c| c.get(&name)).copied();
            n.unwrap_or(0).to_string()
        });
        out += &format!("{name}\t{}\n", n.join("\t"));
    }
    out
}

/// The lines of `held` that aren't its comment.
fn uncommented(held: &str) -> impl Iterator<Item = &str> {
    held.lines().filter(|l| !l.starts_with('#'))
}

/// Each line of `now`, a [`table`], that isn't `held`'s, and each of
/// `held`'s that is no more.
fn moved(held: &str, now: &str) -> Vec<String> {
    let rows = |text: &str| -> BTreeMap<String, String> {
        (uncommented(text).filter_map(|l| l.split_once('\t')))
            .map(|(name, n)| (name.to_string(), n.to_string()))
            .collect()
    };
    let (held, now) = (rows(held), rows(now));
    let names: BTreeSet<&String> = held.keys().chain(now.keys()).collect();
    (names.into_iter())
        .filter(|name| held.get(*name) != now.get(*name))
        .map(|name| {
            let of = |rows: &BTreeMap<String, String>| {
                rows.get(name)
                    .map_or("nothing".into(), |n| n.replace('\t', " "))
            };
            format!("{name}: {}, held {}", of(&now), of(&held))
        })
        .collect()
}

/// The absolute path the variable `name` has, if it's set.
fn path_in(name: &str) -> Option<PathBuf> {
    let path = PathBuf::from(std::env::var_os(name)?);
    let whole = path.is_absolute();
    assert!(whole, "{name}={} isn't an absolute path", path.display());
    Some(path)
}

/// Every page the tier reads drawn by the pure-Rust engine beside PDFium:
/// each pair in a class whose count [`HELD`] holds, by set, and no panic.
#[test]
#[ignore = "corpus tier: just tier-shadow"]
fn every_page_s_picture_beside_pdfium_s() {
    let Some(corpus) = Corpus::or_skip() else {
        return;
    };
    let narrowed = std::env::var_os(ONLY).is_some();
    let write_held = std::env::var_os(WRITE_HELD).is_some();
    assert!(!(narrowed && write_held), "{WRITE_HELD} with {ONLY}");
    let (dump, out) = (path_in(DUMP), path_in(OUT));
    if let Some(dir) = &out {
        std::fs::create_dir_all(dir).unwrap_or_else(|e| panic!("{}: {e}", dir.display()));
    }
    let keep = (out.as_deref()).map(|dir| Keep { dir, all: narrowed });
    let picks = picks(&corpus);
    let files: Vec<(&str, &str)> = picks.iter().map(|(p, set)| (p.as_str(), *set)).collect();
    let started = Instant::now();
    let read = |path: &str| {
        std::fs::read(corpus.root.join(path)).unwrap_or_else(|e| panic!("{path}: {e}"))
    };
    let told = shadow_all(&files, read, keep);
    eprintln!(
        "tier-shadow: {} files in {:.0} s",
        files.len(),
        started.elapsed().as_secs_f64()
    );

    let mut by_set: BTreeMap<&str, Counts> = BTreeMap::new();
    for ((_, set), told) in files.iter().zip(&told) {
        let of_set = by_set.entry(set).or_default();
        for (name, n) in &told.counts {
            *of_set.entry(name.clone()).or_default() += n;
        }
    }
    let lines: String = (told.iter().flat_map(|t| t.lines.values()))
        .map(|l| format!("{l}\n"))
        .collect();
    if let Some(dump) = &dump {
        std::fs::write(dump, &lines).unwrap_or_else(|e| panic!("{}: {e}", dump.display()));
    }
    if narrowed {
        for line in lines.lines() {
            eprintln!("tier-shadow: {line}");
        }
    }
    eprintln!(
        "tier-shadow: {:<24}{:>8}  {}",
        "count",
        "all",
        SETS.join(", ")
    );
    for name in counts() {
        let n = SETS.map(|set| {
            let n = by_set.get(set).and_then(|c| c.get(&name));
            n.copied().unwrap_or(0)
        });
        let all: u64 = n.iter().sum();
        eprintln!("tier-shadow: {name:<24}{all:>8}  {n:?}");
    }

    let panics: Vec<&String> = told.iter().flat_map(|t| &t.panics).collect();
    assert!(panics.is_empty(), "panics: {panics:#?}");
    if narrowed {
        eprintln!("tier-shadow: narrowed by {ONLY}: its counts are printed, not held");
        return;
    }
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(HELD);
    let held = std::fs::read_to_string(&path).expect("the counts held");
    let now = table(&by_set);
    if write_held {
        let comment = held.lines().take_while(|l| l.starts_with('#'));
        let comment: String = comment.map(|l| format!("{l}\n")).collect();
        std::fs::write(&path, comment + &now).expect("writing the counts");
        eprintln!("tier-shadow: {HELD} written");
        return;
    }
    let moved = moved(&held, &now);
    assert!(
        moved.is_empty(),
        "counts moved ({}):\n{}",
        SETS.join(", "),
        moved.join("\n")
    );
}

/// A picture `side` pixels each way, its pixels from `at`.
fn picture(side: u32, at: impl Fn(u32, u32) -> [u8; 4]) -> Drawn {
    let data = (0..side).flat_map(|y| (0..side).map(move |x| (x, y)));
    Ok(Raster {
        width: side,
        height: side,
        format: PixelFormat::Rgba,
        data: data.flat_map(|(x, y)| at(x, y)).collect(),
    })
}

const WHITE: [u8; 4] = [255; 4];

/// A square of `ink` on white, `side` pixels a side.
fn square(ink: [u8; 4]) -> Drawn {
    let inside = |v: u32| (16..48).contains(&v);
    picture(64, |x, y| if inside(x) && inside(y) { ink } else { WHITE })
}

/// A pair is in the class its two pictures say: its grade, blank where both
/// are the same one color, unscored past the rubric's size, and a refusal
/// by whose it is and why.
#[test]
fn a_pair_is_in_the_class_its_pictures_say() {
    let class = |rust: &Drawn, pdfium: &Drawn| Pair::of(rust, pdfium).class;
    let ink = |level: u8| square([level, level, level, 255]);
    let black = ink(0);
    let (white, gray) = (
        picture(64, |_, _| WHITE),
        picture(64, |_, _| [128, 128, 128, 255]),
    );
    assert_eq!(class(&ink(0), &black), "exact");
    assert_eq!(class(&ink(129), &ink(128)), "imperceptible");
    assert_eq!(class(&white, &black), "divergent");
    // Blank is both, and the same: one that's blank alone is graded, and so
    // are two of two colors.
    assert_eq!(class(&white, &white), "blank");
    assert_eq!(class(&gray, &gray), "blank");
    assert_eq!(class(&white, &gray), "divergent");
    // Every grade there is, from the worst to the best, as the square's ink
    // nears the other's.
    let mut met = Vec::new();
    for level in (128..=255).rev() {
        let pair = Pair::of(&ink(level), &ink(128));
        assert_eq!(pair.score.unwrap().grade == Grade::Exact, level == 128);
        if met.last() != Some(&pair.class) {
            met.push(pair.class);
        }
    }
    let grades: Vec<&str> = PAIR[..5].iter().rev().copied().collect();
    assert_eq!(met, grades);

    for why in Why::ALL {
        let none: Drawn = Err((why, "why".into()));
        let word = match why {
            Why::Budget => "budget",
            Why::Dimensions => "dimensions",
            Why::Unreadable => "unreadable",
            Why::Locked => "locked",
            Why::Rasterizer => "rasterizer",
            Why::NoPage => "no-page",
            Why::Other => "other",
        };
        assert_eq!(class(&none, &black), format!("rust:{word}"));
        assert_eq!(class(&black, &none), format!("pdfium:{word}"));
        assert_eq!(class(&none, &none), "neither");
    }
}

/// A pair's columns of a dump: its class and score, and what each picture
/// is or why there's none, on a line.
#[test]
fn a_pair_s_columns_say_what_it_is() {
    let black = square([0, 0, 0, 255]);
    let same = Pair::of(&black, &black);
    assert_eq!(
        same.columns(),
        "exact\t100.00\tstruct=0.00 color=0.00 edge=0.00\t0,0"
    );
    let told_black = told(&black);
    assert!(told_black.starts_with("64x64:"), "{told_black}");
    let none: Drawn = Err((Why::Budget, "out\nof\tit".into()));
    assert_eq!(Pair::of(&none, &black).columns(), "rust:budget\t-\t-\t-");
    assert_eq!(told(&none), "none: out of it");
}

/// Why a draw failed, by the family's error: whichever crate's budget ran
/// out is the budget, and what isn't the family's is sheaf's own refusal of
/// a size.
#[test]
fn a_failure_is_told_by_why() {
    let of = |e: RasterError| Why::of(&BackendError::Raster(e).into());
    let spent = || BudgetExhausted::Memory {
        used: 1,
        requested: 2,
        limit: 2,
    };
    assert_eq!(of(RasterError::Budget(spent())), Why::Budget);
    assert_eq!(of(GfxError::Budget(spent()).into()), Why::Budget);
    assert_eq!(of(annots::Error::Budget(spent()).into()), Why::Budget);
    assert_eq!(of(forms::Error::Budget(spent()).into()), Why::Budget);
    for limit in [LimitKind::Dimensions, LimitKind::Pixels] {
        assert_eq!(of(RasterError::Limit(limit)), Why::Dimensions);
    }
    assert_eq!(of(RasterError::Limit(LimitKind::LayerDepth)), Why::Other);
    assert_eq!(of(RasterError::RasterizerPanic), Why::Rasterizer);
    assert_eq!(of(GfxError::NotFinite.into()), Why::Other);
    let past = BackendError::PageOutOfBounds {
        page_index: 1,
        page_count: 1,
    };
    assert_eq!(Why::of(&past.into()), Why::NoPage);
    assert_eq!(Why::of(&BackendError::Locked.into()), Why::Locked);
    assert_eq!(Why::of(&anyhow::anyhow!("too large")), Why::Dimensions);
}

/// A tile lies inside its page however the page is turned, and is
/// [`TILE_SIDE`] a side where the page is that large.
#[test]
fn a_tile_lies_inside_its_page() {
    for (width, height) in [(612.0, 792.0), (792.0, 612.0), (2000.0, 10.0), (3.0, 700.0)] {
        for degrees in [0, 90, 180, 270] {
            let size = PageSize { width, height };
            let job = tile(size, Rotation::from_degrees(degrees));
            let Job::Tile {
                page_width,
                page_height,
                x,
                y,
                w,
                h,
                ..
            } = job
            else {
                panic!("{job:?}");
            };
            assert!(w > 0 && x + w <= page_width, "{job:?}");
            assert!(h > 0 && y + h <= page_height, "{job:?}");
            assert_eq!((page_width, w), (TILE_PAGE, TILE_SIDE));
        }
    }
}

/// Files drawn as the tier draws them: each page a line, in its place, the
/// first's tile after it, each counted once by what came of it, a file sheaf
/// doesn't read counted so; and the same again however the threads take
/// them.
#[test]
fn files_are_drawn_and_counted_alike_each_time() {
    let form: Vec<u8> = Form::new(3).bytes();
    let files = [("a.pdf", "forms"), ("b.pdf", "forms"), ("c.pdf", "scans")];
    let read = |path: &str| match path {
        "b.pdf" => b"no file of any kind".to_vec(),
        _ => form.clone(),
    };
    let run = || shadow_all(&files, read, None);
    let told = run();
    let lines = |told: &[Told]| -> Vec<Vec<String>> {
        let of = |t: &Told| t.lines.values().cloned().collect();
        told.iter().map(of).collect()
    };
    let first = lines(&told);
    let starts = |lines: &[String], starts: &[&str]| {
        assert_eq!(lines.len(), starts.len(), "{lines:#?}");
        for (line, start) in lines.iter().zip(starts) {
            assert!(line.starts_with(start), "{line:?} doesn't start {start:?}");
        }
    };
    starts(
        &first[0],
        &[
            "a.pdf\t1\tforms\tpage\t",
            "a.pdf\t1\tforms\ttile\t",
            "a.pdf\t2\tforms\tpage\t",
            "a.pdf\t3\tforms\tpage\t",
        ],
    );
    starts(&first[1], &["b.pdf\t-\tforms\tfile:unread\t"]);
    assert!(told.iter().all(|t| t.panics.is_empty()));
    // Helvetica isn't embedded, so the pure-Rust engine draws it its way.
    let counts = &told[0].counts;
    let n = |name: &str| counts.get(name).copied().unwrap_or(0);
    assert_eq!((n("files"), n("pages"), n("tiles")), (1, 3, 1));
    assert_eq!((n(APPROXIMATED), n("tile:approximated")), (3, 1));
    let classed = |before: &str| -> u64 { PAIR.iter().map(|c| n(&format!("{before}{c}"))).sum() };
    assert_eq!((classed(""), classed(TILE)), (3, 1));
    assert_eq!(
        told[1].counts,
        Counts::from([("file:unread".into(), 1), ("files".into(), 1)])
    );
    assert_eq!(told[2].counts, *counts);
    assert_eq!(lines(&run()), first);
}

#[test]
fn a_count_that_moves_either_way_is_told() {
    let of = |divergent: u64| {
        let of_set = Counts::from([("pages".into(), 5), ("divergent".into(), divergent)]);
        table(&BTreeMap::from([("scans", of_set)]))
    };
    let held = format!("# a comment\n{}", of(3));
    assert_eq!(moved(&held, &of(3)), [] as [String; 0]);
    for divergent in [2, 4] {
        assert_eq!(
            moved(&held, &of(divergent)),
            [format!("divergent: 0 0 {divergent} 0, held 0 0 3 0")]
        );
    }
    let gone = "count\tforms\tpool sample\tscans\tPDF/UA\nold\t1\t0\t0\t0\n";
    assert_eq!(moved(gone, &of(3)).len(), counts().len() + 1);
    // The committed one has every count, and nothing else.
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(HELD);
    let committed = std::fs::read_to_string(path).expect("the counts held");
    let names: Vec<&str> = (uncommented(&committed).skip(1))
        .filter_map(|l| l.split('\t').next())
        .collect();
    assert_eq!(names, counts());
}
