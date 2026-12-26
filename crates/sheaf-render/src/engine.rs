//! A document open in one of the two engines sheaf draws with
//! ([`RenderEngine`]), and its pages drawn: [`EngineDoc`], which the pool
//! owns, and [`Pictures`], a file drawn outside the pool.
//!
//! Each engine is the PDF family's, opened through its trait over engines
//! (`RenderBackend`) and drawn through its trait for a document one opened
//! (`RenderedDoc`), so how sheaf asks for a page is one code ([`Pages`]) for
//! both: at sheaf's own size of the page, a tile of it every time, a large
//! picture in parts.

use std::sync::Arc;

use anyhow::Result;
use sheaf_doc::pdf::render::raster::{self, MAX_PIXELS, RenderOpts, Viewport};
use sheaf_doc::pdf::render::{
    BackendError, Options, RenderBackend, RenderedDoc, RustBackend, Segments,
};
use sheaf_doc::source::Limits;
use sheaf_edit::{PageSize, Rotation};
use sheaf_image::raster::{PixelFormat, Raster};

use crate::{Draw, Job, PageIndex, pdfium, sized};

/// Which engine draws pages. By its name, `pdfium` or `rust`, it reads and
/// shows as a setting and a flag have it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum RenderEngine {
    /// PDFium, through the PDF family's adapter ([`pdfium::backend`]). It
    /// holds one lock over the process, so its draws take turns.
    #[default]
    Pdfium,
    /// The PDF family's own, in Rust (`pdf-raster`). It holds no lock, so
    /// it draws on as many threads as ask it to, one document's pages too.
    Rust,
}

impl RenderEngine {
    /// Each of them, the default first.
    pub const ALL: [RenderEngine; 2] = [RenderEngine::Pdfium, RenderEngine::Rust];

    /// What a message calls it, mid-sentence: every message that names an
    /// engine names it so. (Its `Display` is the setting's word.)
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            RenderEngine::Pdfium => "PDFium",
            RenderEngine::Rust => "the pure-Rust engine",
        }
    }

    /// What opens a document in it: PDFium bound for the process, at the
    /// first use of it, or the pure-Rust engine, which is always there.
    fn backend(self) -> Result<&'static dyn RenderBackend> {
        Ok(match self {
            RenderEngine::Pdfium => pdfium::backend()?,
            RenderEngine::Rust => &RUST,
        })
    }

    /// The longest side, in pixels, it's asked to draw in a call. PDFium is
    /// given no cap on a side, as it never was: its parts are cut by their
    /// pixels alone, and it fills a longer side whole, which is all that's
    /// held of one (`tests/pixel_format.rs`); a stroke it stops at pixel
    /// 32,000 of a call's side, and no cap here mends that yet. The pure-Rust
    /// engine refuses a side past 65,535, and near that can fail: its
    /// rasterizer (vello 0.4) rounds a side, and what's drawn past it, up to
    /// whole cells in 16 bits. Half of it is clear of any rounding, and only
    /// a picture no screen shows is cut.
    const fn longest_side(self) -> u32 {
        match self {
            RenderEngine::Pdfium => u32::MAX,
            RenderEngine::Rust => 1 << 15,
        }
    }
}

impl std::fmt::Display for RenderEngine {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            RenderEngine::Pdfium => "pdfium",
            RenderEngine::Rust => "rust",
        })
    }
}

impl std::str::FromStr for RenderEngine {
    type Err = String;

    fn from_str(name: &str) -> Result<RenderEngine, String> {
        match name {
            "pdfium" => Ok(RenderEngine::Pdfium),
            "rust" => Ok(RenderEngine::Rust),
            _ => Err(format!("{name:?} isn't an engine: pdfium or rust")),
        }
    }
}

/// The process's pure-Rust engine: the family's defaults (PDFium's rules for
/// reading a file, its built-in outlines for a font that isn't embedded),
/// under sheaf's bounds. They are [`Limits::DEFAULT`]'s,
/// whatever a source was opened under: what the pool opens carries none.
static RUST: RustBackend = {
    let mut options = Options::DEFAULT;
    options.bounds = Limits::DEFAULT.rendering();
    RustBackend::new().with_options(options)
};

/// The most pixels one picture has: as many as PDFium makes a bitmap
/// of, 2 GiB, a pixel four bytes, and as many under either engine. The
/// family draws [`MAX_PIXELS`] in a call, so more are drawn a part at a time
/// ([`parts`]). What else bounds a render is the pool's budgets and each
/// caller's sizes.
const MOST_PIXELS: u64 = (i32::MAX / 4) as u64;

/// A picture `w` by `h` pixels as the parts it's drawn in, each at most
/// `most` pixels and `side` a side: `(x, y, w, h)`, in bands from its top,
/// each band from its left. One part where it's small enough, bands as wide
/// as it is where a row is.
fn parts(w: u32, h: u32, most: u64, side: u32) -> impl Iterator<Item = (u32, u32, u32, u32)> {
    let wide = u64::from(w.min(side)).min(most) as u32;
    let high = (most / u64::from(wide)).min(u64::from(h.min(side))) as u32;
    (0..h).step_by(high as usize).flat_map(move |y| {
        (0..w)
            .step_by(wide as usize)
            .map(move |x| (x, y, wide.min(w - x), high.min(h - y)))
    })
}

/// What a page is drawn over for the view, RGBA: opaque white, as
/// PDFium cleared sheaf's bitmaps before the family's adapter
/// (`FPDFBitmap_FillRect`). Past a page's edge, a tile is white too.
const WHITE: [u8; 4] = [255; 4];

/// What a stamp's picture is drawn over, RGBA: white and clear, the bytes a
/// clear pixel of one has always held under PDFium. (The pure-Rust engine
/// holds a clear pixel as zeros, whatever it's drawn over.)
const CLEAR: [u8; 4] = [255, 255, 255, 0];

/// `rotation` as the family's viewports turn a page.
fn turned(rotation: Rotation) -> raster::Rotation {
    raster::Rotation::from_degrees(rotation.degrees().into())
}

/// A document open in an engine, its pages drawn. The engine holds the
/// file's segments; dropped, the document closes itself, PDFium's under its
/// lock. It may be drawn from several threads at once: PDFium's take turns,
/// the pure-Rust engine's don't.
pub struct EngineDoc {
    engine: RenderEngine,
    doc: Box<dyn RenderedDoc>,
}

impl EngineDoc {
    /// Open in `engine` a file read from `segments` one after another
    /// (M10.5 §10.1): a source's bytes and a section after them, read where
    /// they are, with no copy of the file. The document model keeps the same
    /// bytes, so saves read what the engine shows.
    ///
    /// The engine is asked with no password first, then with `password`,
    /// the family's order. So a file that opens with none (it isn't
    /// encrypted, or its user password is empty) is opened so, whatever
    /// `password` is: its owner's, or a wrong one. And PDFium loads a file
    /// that needs `password` twice, the first load failing.
    pub fn open_segments(
        engine: RenderEngine,
        segments: Vec<Arc<[u8]>>,
        password: Option<&str>,
    ) -> Result<EngineDoc> {
        let source = Arc::new(Segments::new(segments));
        // The pure-Rust backend tries the empty password only where it's
        // given no other, though `RenderBackend::open` says it goes first,
        // so it's given it first.
        let empty_first = ["", password.unwrap_or_default()];
        let passwords = match engine {
            RenderEngine::Rust if password.is_some() => &empty_first,
            _ => password.as_slice(),
        };
        let doc = loaded(engine, engine.backend()?.open(source, passwords))?;
        Ok(EngineDoc { engine, doc })
    }

    /// `doc` as one open in `engine`: a test's own, which says what a draw
    /// does.
    #[cfg(test)]
    pub(crate) fn of(engine: RenderEngine, doc: Box<dyn RenderedDoc>) -> EngineDoc {
        EngineDoc { engine, doc }
    }

    fn pages(&self) -> Pages<'_> {
        Pages {
            engine: self.engine,
            doc: &*self.doc,
        }
    }

    /// Page `page`, `size` points as it shows here (its own `/Rotate`
    /// applied), drawn as `job` asks with what `draw` asks beside its
    /// content. How sheaf draws: `size` is its own reading of the page,
    /// so the engine is asked for pixels alone. It sizes a [`Job::Page`]
    /// ([`sized`]); a [`Job::Tile`] has its page's pixels already.
    pub fn draw(
        &self,
        page: PageIndex,
        size: PageSize,
        job: Job,
        format: PixelFormat,
        draw: Draw,
    ) -> Result<Raster> {
        Ok(self.draw_telling(page, size, job, format, draw)?.0)
    }

    /// [`draw`](Self::draw), and whether the engine says it drew the page
    /// approximately: something of it substituted, simplified or skipped
    /// (the family's `RenderSummary::approximated`, of any part). PDFium
    /// says nothing of that, so never. What the pool draws by, so that who
    /// judges a page by its picture knows the picture isn't all of it
    /// ([`Rendered::approximated`](crate::Rendered::approximated)).
    pub fn draw_telling(
        &self,
        page: PageIndex,
        size: PageSize,
        job: Job,
        format: PixelFormat,
        draw: Draw,
    ) -> Result<(Raster, bool)> {
        self.pages().draw(page, || Ok(size), job, format, draw)
    }

    /// A page, `size` points as it shows here, `width` pixels wide,
    /// RGBA, transparent where nothing is drawn: a stamp's picture, to
    /// lay over another page.
    pub fn render_transparent(
        &self,
        page: PageIndex,
        size: PageSize,
        width: u32,
    ) -> Result<Raster> {
        self.pages().transparent(page, size, width)
    }
}

/// How sheaf asks an engine for a page, whichever it is: `doc`, open in
/// `engine`. [`EngineDoc`]'s draws, and the tests' typed PDFium engine's
/// (`pdfium::PdfiumEngine`).
#[derive(Clone, Copy)]
pub(crate) struct Pages<'a> {
    pub(crate) engine: RenderEngine,
    pub(crate) doc: &'a dyn RenderedDoc,
}

impl Pages<'_> {
    /// [`EngineDoc::draw_telling`], the page's `size` asked for only where
    /// it's needed.
    pub(crate) fn draw(
        self,
        page: PageIndex,
        size: impl FnOnce() -> Result<PageSize>,
        job: Job,
        format: PixelFormat,
        draw: Draw,
    ) -> Result<(Raster, bool)> {
        self.drawn(page, Tile::of(job, size)?, draw, WHITE, format)
    }

    /// [`EngineDoc::render_transparent`].
    pub(crate) fn transparent(self, page: PageIndex, size: PageSize, width: u32) -> Result<Raster> {
        let tile = Tile::whole(sized(size, width, Rotation::R0), Rotation::R0);
        let (raster, _) = self.drawn(page, tile, Draw::ALL, CLEAR, PixelFormat::Rgba)?;
        Ok(raster)
    }

    /// The byte order the engine is asked for a picture wanted in `format`.
    /// PDFium is asked for BGRA, its bitmaps' own order, whatever is wanted,
    /// and sheaf reorders the bytes, as it always has: PDFium's other order
    /// is a flag of its draw, which sheaf's draws have never set. The
    /// pure-Rust engine writes either order from a buffer of its own, so
    /// it's asked for the one that's wanted.
    fn asked(self, format: PixelFormat) -> raster::PixelFormat {
        match (self.engine, format) {
            (RenderEngine::Rust, PixelFormat::Rgba) => raster::PixelFormat::Rgba8,
            (RenderEngine::Pdfium, _) | (_, PixelFormat::Bgra) => raster::PixelFormat::Bgra8,
        }
    }

    /// `tile` of page `page` drawn by the family's engine, with what `draw`
    /// asks beside its content, over `background` (RGBA), in `format`, and
    /// whether the engine drew any of it approximately; one larger than the
    /// family draws in a call, a part at a time ([`parts`]), a slanted
    /// edge's pixels then a step or so off one draw's, as any tile's are.
    /// PDFium draws BGRA, as it always has for sheaf, and RGBA is that with
    /// B and R swapped here; the pure-Rust engine is asked for the order
    /// that's wanted ([`asked`](Self::asked)). The other options are the
    /// family's defaults: no print quality and every smoothing on, which set
    /// the PDFium flags pdfium-render sets by default, as sheaf's own draws
    /// did.
    fn drawn(
        self,
        page: PageIndex,
        tile: Tile,
        draw: Draw,
        background: [u8; 4],
        format: PixelFormat,
    ) -> Result<(Raster, bool)> {
        let (width, height) = tile.size;
        let pixels = u64::from(width) * u64::from(height);
        if pixels > MOST_PIXELS {
            anyhow::bail!(
                "{width} by {height} pixels is a larger picture than {} draws",
                self.engine.name()
            );
        }
        let asked = self.asked(format);
        let mut approximated = false;
        let mut part = |part| -> Result<Vec<u8>> {
            let mut opts = RenderOpts::with_viewport(tile.viewport(part));
            opts.background = Some(background);
            opts.format = asked;
            opts.draw = raster::Draw::new(draw.annots, draw.forms);
            let (pixmap, summary) = self.doc.render_page(page.0 as usize, &opts)?;
            approximated |= summary.approximated;
            Ok(pixmap.into_bytes())
        };
        let side = self.engine.longest_side();
        let mut data = if pixels <= MAX_PIXELS && width.max(height) <= side {
            part((0, 0, width, height))?
        } else {
            let mut data = vec![0; pixels as usize * 4];
            let stride = width as usize * 4;
            for (x, y, w, h) in parts(width, height, MAX_PIXELS, side) {
                let drawn = part((x, y, w, h))?;
                let (x, w) = (x as usize * 4, w as usize * 4);
                let rows = data[y as usize * stride..].chunks_exact_mut(stride);
                for (row, from) in rows.zip(drawn.chunks_exact(w)) {
                    row[x..x + w].copy_from_slice(from);
                }
            }
            data
        };
        if format == PixelFormat::Rgba && asked == raster::PixelFormat::Bgra8 {
            for px in data.as_chunks_mut::<4>().0 {
                px.swap(0, 2);
            }
        }
        let raster = Raster {
            width,
            height,
            format,
            data,
        };
        Ok((raster, approximated))
    }
}

/// What's drawn of a page: `size` pixels at `at` of the page drawn
/// `page` pixels once turned by `rotation`. sheaf sizes a page itself,
/// so every draw asks the family for a tile, a whole page the tile that
/// is all of it.
#[derive(Clone, Copy)]
struct Tile {
    page: (u32, u32),
    at: (u32, u32),
    size: (u32, u32),
    rotation: Rotation,
}

impl Tile {
    /// What `job` draws, a whole page's `size` in points asked for only
    /// where it's needed.
    fn of(job: Job, size: impl FnOnce() -> Result<PageSize>) -> Result<Tile> {
        Ok(match job {
            Job::Page { width, rotation } => Tile::whole(sized(size()?, width, rotation), rotation),
            Job::Tile {
                page_width,
                page_height,
                x,
                y,
                w,
                h,
                rotation,
            } => Tile {
                page: (page_width.max(1), page_height.max(1)),
                at: (x, y),
                size: (w.max(1), h.max(1)),
                rotation,
            },
        })
    }

    /// A whole page `size` pixels once turned by `rotation`.
    fn whole(size: (u32, u32), rotation: Rotation) -> Tile {
        Tile {
            page: size,
            at: (0, 0),
            size,
            rotation,
        }
    }

    /// The part `(x, y, w, h)` of it, as the family is asked for it.
    fn viewport(&self, (x, y, w, h): (u32, u32, u32, u32)) -> Viewport {
        Viewport::Tile {
            page_width: self.page.0,
            page_height: self.page.1,
            x: self.at.0.saturating_add(x),
            y: self.at.1.saturating_add(y),
            w,
            h,
            rotation: turned(self.rotation),
        }
    }
}

/// What `engine`'s open gave, or why it failed: no password that opens it
/// ([`BackendError::Locked`]: [`is_locked`](crate::is_locked)) and the file
/// refused ([`BackendError::Refused`]: [`is_refused`](crate::is_refused)) as
/// the PDF family says them; any other failure, the engine's own, with what
/// it was doing.
pub(crate) fn loaded<T>(
    engine: RenderEngine,
    doc: std::result::Result<T, BackendError>,
) -> Result<T> {
    doc.map_err(|err| match err {
        BackendError::Locked | BackendError::Refused { .. } => err.into(),
        err => anyhow::Error::new(err).context(format!("{} loading", engine.name())),
    })
}

/// A file sheaf has read, drawn outside the pool by an engine of its
/// own, on its caller's thread: an export's pictures, a print's bands,
/// a stamp's picture. The engine is over the bytes the source holds,
/// and each page is drawn at the size the source reads of it, so who
/// draws one pairs neither.
pub struct Pictures {
    src: sheaf_doc::Src,
    doc: EngineDoc,
}

impl Pictures {
    /// Of `src`, a file that opens without a password (a print file, a
    /// stamp's page): the bytes it holds, opened in `engine`.
    pub fn of(src: sheaf_doc::Src, engine: RenderEngine) -> Result<Pictures> {
        let doc = EngineDoc::open_segments(engine, vec![src.bytes().clone()], None)?;
        Ok(Pictures { src, doc })
    }

    /// How many pages it has, as sheaf reads the file.
    pub fn page_count(&self) -> u32 {
        self.src.page_count()
    }

    /// Page `page`'s size as it shows, as sheaf reads it: what it's
    /// drawn at.
    pub fn page_size(&self, page: u32) -> PageSize {
        self.src.page_size(page)
    }

    /// Page `page` drawn as `job` asks, with what `draw` asks beside
    /// its content ([`EngineDoc::draw`]).
    pub fn draw(&self, page: u32, job: Job, format: PixelFormat, draw: Draw) -> Result<Raster> {
        let size = self.page_size(page);
        self.doc.draw(PageIndex(page), size, job, format, draw)
    }

    /// [`draw`](Self::draw), and whether the engine drew the page
    /// approximately ([`EngineDoc::draw_telling`]).
    pub fn draw_telling(
        &self,
        page: u32,
        job: Job,
        format: PixelFormat,
        draw: Draw,
    ) -> Result<(Raster, bool)> {
        let size = self.page_size(page);
        (self.doc).draw_telling(PageIndex(page), size, job, format, draw)
    }

    /// Page `page`, `width` pixels wide, RGBA, transparent where
    /// nothing is drawn ([`EngineDoc::render_transparent`]).
    pub fn transparent(&self, page: u32, width: u32) -> Result<Raster> {
        let size = self.page_size(page);
        self.doc.render_transparent(PageIndex(page), size, width)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An engine's name reads back as it, the default is PDFium, and
    /// another word is refused with the two there are.
    #[test]
    fn an_engine_reads_back_from_its_name() {
        assert_eq!(RenderEngine::default(), RenderEngine::Pdfium);
        assert_eq!(RenderEngine::ALL.map(|e| e.to_string()), ["pdfium", "rust"]);
        for engine in RenderEngine::ALL {
            assert_eq!(engine.to_string().parse(), Ok(engine));
        }
        for word in ["", "PDFium", "Rust", "pdf-raster", " rust"] {
            let why = word.parse::<RenderEngine>().unwrap_err();
            assert_eq!(why, format!("{word:?} isn't an engine: pdfium or rust"));
        }
    }

    /// A locked file and a refused one are told as the family says them; any
    /// other failure says which engine was loading.
    #[test]
    fn another_failure_of_an_open_names_its_engine() {
        for engine in RenderEngine::ALL {
            let failed = |err| loaded::<()>(engine, Err(err)).unwrap_err();
            let locked = failed(BackendError::Locked);
            assert!(crate::is_locked(&locked), "{locked:#}");
            assert_eq!(locked.chain().count(), 1);
            let other = failed(BackendError::custom(std::io::Error::other("a cap")));
            assert!(!crate::is_locked(&other) && !crate::is_refused(&other));
            let name = engine.name();
            assert_eq!(format!("{other:#}"), format!("{name} loading: a cap"));
        }
    }

    /// Parts cover their picture, each pixel once, in rows of bands, none
    /// past either cap; with no cap on a side, a band is as wide as its
    /// picture where a row fits.
    #[test]
    fn parts_cover_a_picture_once_within_both_caps() {
        const NONE: u32 = u32::MAX;
        for (w, h) in [(1, 1), (7, 5), (5, 7), (40, 3), (3, 40), (13, 13)] {
            for most in [1, 6, 20, 1_000] {
                for side in [1, 4, 6, NONE] {
                    let what = format!("{w} by {h}, {most} pixels, {side} a side");
                    let mut drawn = vec![0; (w * h) as usize];
                    for (x, y, pw, ph) in parts(w, h, most, side) {
                        assert!(pw > 0 && ph > 0 && pw <= side && ph <= side, "{what}");
                        assert!(u64::from(pw) * u64::from(ph) <= most, "{what}");
                        for row in y..y + ph {
                            for col in x..x + pw {
                                drawn[(row * w + col) as usize] += 1;
                            }
                        }
                    }
                    assert!(drawn.iter().all(|&n| n == 1), "{what}");
                }
            }
        }
        // The view's preview of a page under a point wide, under each
        // engine's cap.
        let of = |side| parts(320, 195_840, MAX_PIXELS, side).collect::<Vec<_>>();
        assert_eq!(
            of(RenderEngine::Pdfium.longest_side()),
            [(0, 0, 320, 103_680), (0, 103_680, 320, 92_160)]
        );
        assert_eq!(
            of(RenderEngine::Rust.longest_side()),
            [
                (0, 0, 320, 32_768),
                (0, 32_768, 320, 32_768),
                (0, 65_536, 320, 32_768),
                (0, 98_304, 320, 32_768),
                (0, 131_072, 320, 32_768),
                (0, 163_840, 320, 32_000)
            ]
        );
    }
}
