//! Rasterization.
//!
//! Two layers:
//! - [`pdfium::PdfiumEngine`]: an engine, synchronous: one document open in
//!   PDFium, its pages drawn; and, for tests to hold sheaf's own reading
//!   to, its pages' sizes and text and the document's kind of form.
//! - [`EnginePool`]: one worker thread that owns every engine it's asked
//!   for, opening each when a request first needs it and closing them by
//!   its budgets (M10.5 §10.3), so the UI thread never blocks on PDFium.
//!   Replies come back on `oneshot` channels the caller can `.await`.
//!
//! An engine is the PDF family's PDFium document (`pdfs`' adapter, through
//! `sheaf_doc::pdf::render`): its pages are drawn through the family's
//! trait for a document an engine opened (`RenderedDoc`), each whole page
//! at the size its caller read of it, and what tests ask is asked of
//! PDFium itself. PDFium is process-global and not thread-safe, so every
//! use of it holds the adapter's one lock
//! (`PdfiumBackend::lock`): the pool's worker and the threads that open
//! an engine of their own (a print, an export) take turns. A scan for
//! blank pages and Trim White's, like OCR, read pages through the pool.

// Tests may use what clippy.toml bans (the lint ledger, M10.5 slice 19).
#![cfg_attr(test, allow(clippy::disallowed_methods))]

pub mod pool;

pub use pool::{Budget, EnginePool, Fallback, Opened, Opener, Owner, Req, Target};

use std::path::PathBuf;
use std::sync::Arc;

use anyhow::{Context, Result};
use sheaf_doc::pdf::render::BackendError;
use sheaf_edit::{Box2, PageSize, Rotation};
use sheaf_image::raster::{PixelFormat, Raster};

/// Zero-based index of a page within a *source file* (what the engine sees).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct PageIndex(pub u32);

/// What to rasterize. Sizes are device pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Job {
    /// The whole page, scaled to `width` wide (after `rotation`): [`sized`].
    Page { width: u32, rotation: Rotation },
    /// The `w`×`h` region at (`x`, `y`) of the page scaled to
    /// `page_width`×`page_height` (after `rotation`). Lets a zoomed-in page
    /// be rendered a viewport's worth at a time instead of as one huge bitmap.
    Tile {
        page_width: u32,
        page_height: u32,
        x: u32,
        y: u32,
        w: u32,
        h: u32,
        rotation: Rotation,
    },
}

impl Job {
    pub fn rotation(&self) -> Rotation {
        match self {
            Job::Page { rotation, .. } | Job::Tile { rotation, .. } => *rotation,
        }
    }

    /// The job turned a further `by`: what the page's engine has, turned
    /// as the page is (M10.5 §5's render delta), then as its pane is.
    pub fn turned(self, by: Rotation) -> Job {
        match self {
            Job::Page { width, rotation } => Job::Page {
                width,
                rotation: rotation.plus(by),
            },
            Job::Tile {
                page_width,
                page_height,
                x,
                y,
                w,
                h,
                rotation,
            } => Job::Tile {
                page_width,
                page_height,
                x,
                y,
                w,
                h,
                rotation: rotation.plus(by),
            },
        }
    }
}

/// A page of `size` points, as it shows before `rotation`, in pixels
/// `width` wide once turned by it: what a [`Job::Page`] draws. The height
/// is scaled in `f32` and rounded, and each side is at least 1. A width
/// under a point scales as a point, so such a page comes out `width` times
/// its height in points high.
pub fn sized(size: PageSize, width: u32, rotation: Rotation) -> (u32, u32) {
    let shown = size.rotated(rotation);
    let w = width.max(1);
    let h = ((w as f32) * shown.height / shown.width.max(1.0))
        .round()
        .max(1.0) as u32;
    (w, h)
}

/// What a render draws beside the page's content (M10.5 §10.4): others'
/// annotations (PDFium's `FPDF_ANNOT`), and the form's widgets, which
/// PDFium draws only through `FPDF_FFLDraw`. With `annots` off and `forms`
/// on, a page draws its widgets alone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Draw {
    pub annots: bool,
    pub forms: bool,
}

impl Draw {
    /// Everything.
    pub const ALL: Draw = Draw {
        annots: true,
        forms: true,
    };
}

/// One character the engine read on a page (see
/// [`PdfiumEngine::page_chars`](pdfium::PdfiumEngine::page_chars)).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EngineChar {
    pub ch: char,
    /// Its loose box in PageSpace (M10.5 §5: the page's user space, y
    /// up, so `y` is its bottom edge); None for the spaces and line
    /// breaks the engine adds between words and lines.
    pub rect: Option<Box2>,
    /// Which way it's drawn, in degrees counter-clockwise from PageSpace's
    /// x: 90 runs up the page, as a `/Rotate 90` page's upright text does.
    pub angle: f32,
}

/// A page's characters, each with its box (see
/// [`PdfiumEngine::page_chars`](pdfium::PdfiumEngine::page_chars)).
pub type PageCharList = Vec<EngineChar>;

/// Whether `err`, anywhere in its chain, is an engine that didn't open
/// for want of a password (the PDF family's [`BackendError::Locked`]):
/// the file needs one, and none was given or the one given is wrong. A
/// file whose user password is empty needs none, so it opens whatever
/// password is given.
pub fn is_locked(err: &anyhow::Error) -> bool {
    err.chain()
        .any(|c| matches!(c.downcast_ref::<BackendError>(), Some(BackendError::Locked)))
}

/// Whether `err`, anywhere in its chain, is the file refused whatever the
/// password: PDFium's verdict on the file as it loaded it (the PDF
/// family's [`BackendError::Refused`]: its format, a security handler it
/// doesn't support, bytes that didn't read, or no reason), which the same
/// bytes give again; or sheaf's own word that no engine is opened on it
/// ([`refused`]). sheaf may still read the file (M10.5 slice 13: its pages
/// are then drawn from sheaf's copy).
pub fn is_refused(err: &anyhow::Error) -> bool {
    err.chain().any(|c| {
        c.is::<NotOpened>()
            || matches!(
                c.downcast_ref::<BackendError>(),
                Some(BackendError::Refused { .. })
            )
    })
}

/// A refusal of sheaf's own, saying `why`: an engine's open that fails as
/// PDFium's refusal of its file does ([`is_refused`]), so a request told
/// of it reads its page from where else it is. No engine was asked, so it
/// isn't the family's error, which is an engine's verdict on a file.
pub fn refused(why: impl Into<String>) -> anyhow::Error {
    NotOpened(why.into()).into()
}

/// An engine sheaf didn't ask to open, and why ([`refused`]).
#[derive(Debug)]
struct NotOpened(String);

impl std::fmt::Display for NotOpened {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "no engine was opened: {}", self.0)
    }
}

impl std::error::Error for NotOpened {}

pub mod pdfium {
    use super::*;
    use sheaf_doc::pdf::forms::FormKind;
    use sheaf_doc::pdf::render::pdfium::pdfium_render::prelude::*;
    use sheaf_doc::pdf::render::pdfium::{PdfiumBackend, PdfiumDoc};
    use sheaf_doc::pdf::render::raster::{self, MAX_PIXELS, RenderOpts, Viewport};
    use sheaf_doc::pdf::render::{RenderedDoc, Segments};
    use std::ffi::OsString;
    use std::path::Path;
    use std::sync::OnceLock;

    #[cfg(test)]
    mod bookmarks;
    #[cfg(test)]
    mod encrypted;
    #[cfg(test)]
    mod frames;
    #[cfg(test)]
    mod search_order;

    /// `$PDFIUM_LIB_DIR`, where it is set and not empty: the one directory
    /// sheaf-render then takes libpdfium from ([`Search::Only`]). A test
    /// that names the library sheaf binds (the build's tripwire) reads the
    /// variable here, so that it has one reading; none binds a PDFium of
    /// its own ([`backend`] is the process's one).
    pub fn lib_dir() -> Option<PathBuf> {
        chosen(std::env::var_os("PDFIUM_LIB_DIR"))
    }

    /// The directory `$PDFIUM_LIB_DIR`'s value `var` names: set but empty
    /// is unset.
    fn chosen(var: Option<OsString>) -> Option<PathBuf> {
        var.filter(|dir| !dir.is_empty()).map(PathBuf::from)
    }

    /// Where [`bind`] looks for libpdfium.
    #[derive(Debug, PartialEq, Eq)]
    enum Search {
        /// `$PDFIUM_LIB_DIR` is set: that directory's library or none, so
        /// a run meant for one library (a comparison under another build)
        /// never runs under a different one unsaid.
        Only(PathBuf),
        /// Each directory in turn, then the system's library.
        Dirs(Vec<PathBuf>),
    }

    /// The search order, from what [`bind`] reads of the process:
    /// `lib_dir` is [`lib_dir`]'s, `exe_dir` the executable's directory,
    /// `vendored` `vendor/pdfium/<os>-<arch>` and `source_root` this
    /// source tree's root. With no `lib_dir`, it is the executable's
    /// `lib/` (how packaged builds ship it) and its own directory, then
    /// `vendored` from the cwd and from the source tree (for `cargo test`
    /// run from a crate directory), then the system.
    fn search(
        lib_dir: Option<PathBuf>,
        exe_dir: Option<&Path>,
        vendored: &Path,
        source_root: &Path,
    ) -> Search {
        if let Some(dir) = lib_dir {
            return Search::Only(dir);
        }
        let mut dirs = Vec::new();
        if let Some(exe_dir) = exe_dir {
            dirs.push(exe_dir.join("lib"));
            dirs.push(exe_dir.to_path_buf());
        }
        dirs.push(vendored.to_path_buf());
        dirs.push(source_root.join(vendored));
        Search::Dirs(dirs)
    }

    /// Locate and bind libpdfium, in [`search`]'s order. pdfium-render
    /// binds the API of the one build its feature names (pdfs' manifest,
    /// at the PDF family's pin) and refuses a library that lacks a
    /// function of it, so a library that doesn't bind is most often
    /// another build's.
    ///
    /// The first directory that holds a library decides: it binds, or
    /// nothing does. Only a directory with no library is passed over, so
    /// a library fetched for another build is an error that names it,
    /// never a run under whichever library comes next. The system's is
    /// tried where no directory holds one; no file says which build that
    /// is, so the log names what was bound.
    fn bind() -> Result<Pdfium> {
        let exe_dir = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(Path::to_path_buf));
        let vendored = PathBuf::from(format!(
            "vendor/pdfium/{}-{}",
            std::env::consts::OS,
            std::env::consts::ARCH
        ));
        let source_root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
        let dirs = match search(lib_dir(), exe_dir.as_deref(), &vendored, &source_root) {
            Search::Only(dir) => {
                let lib = Pdfium::pdfium_platform_library_name_at_path(&dir);
                return Pdfium::bind_to_library(&lib)
                    .map(Pdfium::new)
                    .map_err(|e| {
                        anyhow::anyhow!(
                            "$PDFIUM_LIB_DIR is {}, and {} doesn't bind ({e:?}): a library that doesn't bind isn't the PDFium build sheaf binds, which scripts/fetch-pdfium.sh fetches; unset it to search vendor/ and the system",
                            dir.display(),
                            lib.display()
                        )
                    });
            }
            Search::Dirs(dirs) => dirs,
        };

        for dir in &dirs {
            let lib = Pdfium::pdfium_platform_library_name_at_path(dir);
            match Pdfium::bind_to_library(&lib) {
                Ok(bindings) => {
                    log::info!("PDFium: bound {}", lib.display());
                    return Ok(Pdfium::new(bindings));
                }
                // No library there (nor a link to a missing one): the
                // next place.
                Err(_) if lib.symlink_metadata().is_err() => {}
                Err(e) => anyhow::bail!(
                    "{} doesn't bind ({e:?}): a library that doesn't bind isn't the PDFium build sheaf binds, which scripts/fetch-pdfium.sh fetches; it isn't passed over for a library elsewhere",
                    lib.display()
                ),
            }
        }
        let bindings = Pdfium::bind_to_system_library().with_context(|| {
            format!(
                "no libpdfium in {dirs:?}, and the system's doesn't bind: run scripts/fetch-pdfium.sh"
            )
        })?;
        log::info!("PDFium: bound the system's library, none being in {dirs:?}");
        Ok(Pdfium::new(bindings))
    }

    /// The process's one PDFium, behind the PDF family's adapter: the
    /// library `bind` finds, bound once (PDFium itself is a global
    /// library, `FPDF_InitLibrary` once per process). An engine opens its
    /// document through it and draws through the family's trait; sheaf's
    /// own calls on PDFium (a document's text and form, a flatten, a save,
    /// and tests that ask PDFium directly) go through
    /// [`PdfiumBackend::pdfium`] and [`PdfiumDoc::document`].
    ///
    /// Every use of PDFium holds the adapter's one lock
    /// ([`PdfiumBackend::lock`]), the adapter's own and sheaf's alike, from
    /// a load or a page's load to the drop of what it gave. PDFium's parser
    /// keeps its depth in a process global
    /// (`CPDF_SyntaxParser::s_CurrentRecursionDepth`) that each object
    /// parse saves, adds one to and puts back, so parses on two threads at
    /// once leave it too high; once it nears its limit (64), objects stop
    /// parsing, and every load after fails with `FormatError`, from any
    /// thread (M10 slice 1's note). pdfium-render's `thread_safe` feature
    /// locks each call alone, not a sequence of them (M18 slice 26). The
    /// lock is fair: a thread that unlocks and locks again at once, as a
    /// walk of a document's page sizes does, goes behind the threads already waiting
    /// (with std's mutex it kept winning, and a page-size walk beside
    /// another document's renders took minutes). A thread that holds it
    /// may take it again, so it may call into an engine while it does.
    pub fn backend() -> Result<&'static PdfiumBackend> {
        static CELL: OnceLock<std::result::Result<PdfiumBackend, String>> = OnceLock::new();
        let bound =
            CELL.get_or_init(|| bind().map(PdfiumBackend::new).map_err(|e| format!("{e:#}")));
        match bound {
            Ok(backend) => Ok(backend),
            Err(e) => anyhow::bail!("{e}"),
        }
    }

    /// The most pixels one picture has: as many as PDFium makes a bitmap
    /// of, 2 GiB, a pixel four bytes. The family draws [`MAX_PIXELS`] in a
    /// call, so more are drawn a part at a time ([`parts`]). What else
    /// bounds a render is the pool's budgets and each caller's sizes.
    const MOST_PIXELS: u64 = (i32::MAX / 4) as u64;

    /// A picture `w` by `h` pixels as the parts it's drawn in, each at most
    /// `most` pixels: `(x, y, w, h)`, in bands from its top, each band from
    /// its left. One part where it's small enough, bands as wide as it is
    /// where a row is.
    fn parts(w: u32, h: u32, most: u64) -> impl Iterator<Item = (u32, u32, u32, u32)> {
        let wide = u64::from(w).min(most) as u32;
        let high = (most / u64::from(wide)).min(u64::from(h)) as u32;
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

    /// What a stamp's picture is drawn over, RGBA: white and clear, the
    /// bytes a clear pixel of one has always held.
    const CLEAR: [u8; 4] = [255, 255, 255, 0];

    /// `rotation` as the family's viewports turn a page.
    fn turned(rotation: Rotation) -> raster::Rotation {
        raster::Rotation::from_degrees(rotation.degrees().into())
    }

    /// A document open in PDFium: the family's ([`PdfiumDoc`]), its pages
    /// drawn through the family's trait, and its text and form asked of
    /// PDFium under the lock. Dropped, the family's document closes itself
    /// under the lock.
    pub struct PdfiumEngine {
        doc: PdfiumDoc,
        backend: &'static PdfiumBackend,
    }

    impl PdfiumEngine {
        /// Open a file already in memory, sharing the buffer: the document
        /// model keeps the same bytes, so saves read what PDFium shows.
        pub fn open_bytes(bytes: Arc<[u8]>, password: Option<&str>) -> Result<Self> {
            Self::open_segments(vec![bytes], password)
        }

        /// Open a file read from `segments` one after another (M10.5
        /// §10.1): a source's bytes and a section after them, read where
        /// they are, with no copy of the file. The engine holds them.
        ///
        /// PDFium is asked with no password first, then with `password`,
        /// the family's order. So a file that opens with none (it isn't
        /// encrypted, or its user password is empty) is opened so,
        /// whatever `password` is: its owner's, or a wrong one. And a file
        /// that needs `password` is loaded twice, the first load failing.
        pub fn open_segments(segments: Vec<Arc<[u8]>>, password: Option<&str>) -> Result<Self> {
            let backend = backend()?;
            let source = Arc::new(Segments::new(segments));
            let doc = loaded(backend.open_doc(source, password.as_slice()))?;
            Ok(Self { doc, backend })
        }

        /// The PDFium document, for sheaf's own calls on it: each made,
        /// and what it gives used and dropped, under the lock.
        fn document(&self) -> &PdfDocument<'static> {
            self.doc.document()
        }

        /// How many pages the document has.
        pub fn page_count(&self) -> u32 {
            self.doc.page_count() as u32
        }

        /// The document's kind of form, as PDFium classes it: for tests,
        /// beside the kind sheaf reads (`Source::form_kind`).
        pub fn form_type(&self) -> FormKind {
            let _pdfium = self.backend.lock();
            match self.document().form().map(|f| f.form_type()) {
                Some(PdfFormType::Acrobat) => FormKind::AcroForm,
                Some(PdfFormType::XfaForeground) => FormKind::XfaForeground,
                Some(PdfFormType::XfaFull) => FormKind::XfaFull,
                Some(PdfFormType::None) | None => FormKind::None,
            }
        }

        /// Page `page`'s size in points, as PDFium shows it (its `/Rotate`
        /// applied): for tests, beside the size sheaf reads
        /// (`Source::page_size`, `DocState::engine_size`).
        pub fn page_size(&self, page: PageIndex) -> Result<PageSize> {
            let _pdfium = self.backend.lock();
            let r = self.document().pages().page_size(page.0 as i32)?;
            Ok(PageSize {
                width: r.width().value,
                height: r.height().value,
            })
        }

        /// How many real characters of text the page has, by PDFium's own
        /// count: glyphs the engine synthesizes (spaces, line breaks) and
        /// whitespace don't count. What tests check sheaf_doc's
        /// `PageChars::text_len`, which OCR's check and blank detection
        /// count a page's text by, against.
        pub fn page_text_len(&self, page: PageIndex) -> Result<usize> {
            let _pdfium = self.backend.lock();
            let p = self.document().pages().get(page.0 as i32)?;
            let text = p.text()?;
            Ok(text
                .chars()
                .iter()
                .filter(|c| !c.is_generated().unwrap_or(false))
                .filter(|c| c.unicode_char().is_some_and(|ch| !ch.is_whitespace()))
                .count())
        }

        /// The page's text in reading order, as the engine extracts it:
        /// for tests, beside the text sheaf reads (`Source::text_page`).
        pub fn page_text(&self, page: PageIndex) -> Result<String> {
            let _pdfium = self.backend.lock();
            let p = self.document().pages().get(page.0 as i32)?;
            Ok(p.text()?.all())
        }

        /// The page's characters in the engine's order, each with its box
        /// in PageSpace and the angle it's drawn at (see [`EngineChar`]).
        /// The boxes are the engine's as it gives them, in the page's own
        /// space, so neither the page's `/Rotate` nor its crop box moves
        /// them.
        pub fn page_chars(&self, page: PageIndex) -> Result<PageCharList> {
            let _pdfium = self.backend.lock();
            let p = self.document().pages().get(page.0 as i32)?;
            let text = p.text()?;
            let mut out = Vec::new();
            // The first half of a character past U+FFFF, which PDFium
            // gives as the two UTF-16 has it in.
            let mut half = None;
            for c in text.chars().iter() {
                let value = c.unicode_value();
                let ch = match (half.take(), value) {
                    (_, 0xD800..0xDC00) => {
                        half = Some(value);
                        continue;
                    }
                    (Some(high), 0xDC00..0xE000) => {
                        char::from_u32(0x10000 + ((high - 0xD800) << 10) + (value - 0xDC00))
                    }
                    _ => char::from_u32(value),
                };
                let Some(ch) = ch else { continue };
                // PDFium's boxes are in the page's user space: PageSpace.
                let rect = if c.is_generated().unwrap_or(false) {
                    None
                } else {
                    c.loose_bounds().ok().map(|b| Box2 {
                        x: b.left().value,
                        y: b.bottom().value,
                        w: b.right().value - b.left().value,
                        h: b.top().value - b.bottom().value,
                    })
                };
                // PDFium's angle is `atan2(c, a)` of the character's
                // matrix: clockwise, in y-up user space.
                let angle = c.angle_degrees().map_or(0.0, |cw| (360.0 - cw) % 360.0);
                out.push(EngineChar { ch, rect, angle });
            }
            Ok(out)
        }

        /// Page `page` drawn as `job` asks at the size PDFium gives it, with
        /// everything beside its content ([`Draw::ALL`]): for tests.
        pub fn render(&self, page: PageIndex, job: Job, format: PixelFormat) -> Result<Raster> {
            self.render_with(page, job, format, Draw::ALL)
        }

        /// Page `page` drawn whole, unturned, `target_width` pixels wide:
        /// [`render`](Self::render) of a [`Job::Page`].
        pub fn render_page(
            &self,
            page: PageIndex,
            target_width: u32,
            format: PixelFormat,
        ) -> Result<Raster> {
            self.render(
                page,
                Job::Page {
                    width: target_width,
                    rotation: Rotation::R0,
                },
                format,
            )
        }

        /// Page `page`, `size` points as it shows here (its own `/Rotate`
        /// applied), drawn as `job` asks with what `draw` asks beside its
        /// content. How sheaf draws: `size` is its own reading of the page,
        /// so PDFium is asked for pixels alone. It sizes a [`Job::Page`]
        /// ([`sized`]); a [`Job::Tile`] has its page's pixels already.
        pub fn draw(
            &self,
            page: PageIndex,
            size: PageSize,
            job: Job,
            format: PixelFormat,
            draw: Draw,
        ) -> Result<Raster> {
            self.drawn(page, Tile::of(job, || Ok(size))?, draw, WHITE, format)
        }

        /// [`draw`](Self::draw) of a page at the size PDFium gives it: for
        /// tests, what sheaf's own sizes are held to.
        pub fn render_with(
            &self,
            page: PageIndex,
            job: Job,
            format: PixelFormat,
            draw: Draw,
        ) -> Result<Raster> {
            let tile = Tile::of(job, || self.page_size(page))?;
            self.drawn(page, tile, draw, WHITE, format)
        }

        /// Page `page` drawn as [`render_appearances`] draws it. It
        /// flattens the page in this engine's document, which draws it
        /// flattened from then on: for an engine of the caller's own, never
        /// one an [`EnginePool`] serves.
        pub fn render_appearances(&self, page: PageIndex, width: u32) -> Result<Raster> {
            let _pdfium = self.backend.lock();
            appearances(self.document(), page, width)
        }

        /// The document as PDFium writes it (`FPDF_SaveAsCopy`), as another
        /// tool built on PDFium would save it: what such a save keeps of
        /// what sheaf wrote.
        pub fn save_copy(&self) -> Result<Vec<u8>> {
            let _pdfium = self.backend.lock();
            Ok(self.document().save_to_bytes()?)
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
            let tile = Tile::whole(sized(size, width, Rotation::R0), Rotation::R0);
            self.drawn(page, tile, Draw::ALL, CLEAR, PixelFormat::Rgba)
        }

        /// `tile` of page `page` drawn by the family's PDFium adapter, with
        /// what `draw` asks beside its content, over `background` (RGBA),
        /// in `format`; one larger than the family draws in a call, a part
        /// at a time ([`parts`]), a slanted edge's pixels then a step or so
        /// off one draw's, as any tile's are. PDFium draws BGRA, as it always has for
        /// sheaf, and RGBA is that with B and R swapped. The other options
        /// are the family's defaults: no print quality and every smoothing
        /// on, which set the PDFium flags pdfium-render sets by default, as
        /// sheaf's own draws did.
        fn drawn(
            &self,
            page: PageIndex,
            tile: Tile,
            draw: Draw,
            background: [u8; 4],
            format: PixelFormat,
        ) -> Result<Raster> {
            let (width, height) = tile.size;
            let pixels = u64::from(width) * u64::from(height);
            if pixels > MOST_PIXELS {
                anyhow::bail!("{width} by {height} pixels is a larger picture than PDFium draws");
            }
            let part = |part| -> Result<Vec<u8>> {
                let mut opts = RenderOpts::with_viewport(tile.viewport(part));
                opts.background = Some(background);
                opts.format = raster::PixelFormat::Bgra8;
                opts.draw = raster::Draw::new(draw.annots, draw.forms);
                let (pixmap, _) = self.doc.render_page(page.0 as usize, &opts)?;
                Ok(pixmap.into_bytes())
            };
            let mut data = if pixels <= MAX_PIXELS {
                part((0, 0, width, height))?
            } else {
                let mut data = vec![0; pixels as usize * 4];
                let stride = width as usize * 4;
                for (x, y, w, h) in parts(width, height, MAX_PIXELS) {
                    let drawn = part((x, y, w, h))?;
                    let (x, w) = (x as usize * 4, w as usize * 4);
                    let rows = data[y as usize * stride..].chunks_exact_mut(stride);
                    for (row, from) in rows.zip(drawn.chunks_exact(w)) {
                        row[x..x + w].copy_from_slice(from);
                    }
                }
                data
            };
            if format == PixelFormat::Rgba {
                for px in data.as_chunks_mut::<4>().0 {
                    px.swap(0, 2);
                }
            }
            Ok(Raster {
                width,
                height,
                format,
                data,
            })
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
                Job::Page { width, rotation } => {
                    Tile::whole(sized(size()?, width, rotation), rotation)
                }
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

    /// Page `page` of the file in `bytes`, `width` pixels wide, RGBA, as a
    /// viewer that draws only appearance streams shows it: each
    /// annotation's normal appearance (the state its `/AS` names), and
    /// nothing made from a field's value or `NeedAppearances`. The page
    /// view draws widgets with `FPDF_FFLDraw`, which makes an appearance
    /// from `/V` where there's none (M10 bug 10), so tests that check what
    /// other viewers show use this.
    ///
    /// PDFium's own flatten draws the appearances into a private copy of
    /// the page. (With form drawing just turned off, PDFium draws no
    /// widgets at all.) Where a check box or radio button has no `/AS`,
    /// the flatten would draw its first state; here it draws none (poppler
    /// draws its Off state, pdf.js the state of the field's value).
    pub fn render_appearances(
        bytes: &[u8],
        password: Option<&str>,
        page: PageIndex,
        width: u32,
    ) -> Result<Raster> {
        let backend = backend()?;
        let _pdfium = backend.lock();
        let doc = (backend.pdfium())
            .load_pdf_from_byte_slice(bytes, password)
            .context("pdfium loading")?;
        appearances(&doc, page, width)
    }

    /// [`render_appearances`]'s work, on `doc`.
    fn appearances(doc: &PdfDocument, page: PageIndex, width: u32) -> Result<Raster> {
        let p = flattened(doc, page)?;
        let w = width.max(1);
        let h = ((w as f32) * p.height().value / p.width().value.max(1.0))
            .round()
            .max(1.0) as u32;
        let cfg = PdfRenderConfig::new()
            .set_fixed_size(w as i32, h as i32)
            .set_format(PdfBitmapFormat::BGRA)
            .set_reverse_byte_order(false)
            .render_form_data(false);
        let bmp = p.render_with_config(&cfg)?;
        Ok(Raster {
            width: bmp.width() as u32,
            height: bmp.height() as u32,
            format: PixelFormat::Rgba,
            data: bmp.as_rgba_bytes(),
        })
    }

    /// Page `page`'s text as a viewer that draws only appearance streams
    /// has it: the text PDFium reads from the page flattened as
    /// [`render_appearances`] flattens it, so an annotation's text is
    /// read from the codes and fonts its appearance draws with.
    pub fn appearance_text(
        bytes: &[u8],
        password: Option<&str>,
        page: PageIndex,
    ) -> Result<String> {
        let backend = backend()?;
        let _pdfium = backend.lock();
        let doc = (backend.pdfium())
            .load_pdf_from_byte_slice(bytes, password)
            .context("pdfium loading")?;
        Ok(flattened(&doc, page)?.text()?.all())
    }

    /// Page `page` of `doc` with the appearances a viewer shows drawn into
    /// it (see [`render_appearances`]), in the box it showed before.
    /// PDFium's flatten (`FPDFPage_Flatten`) writes `/MediaBox` and
    /// `/CropBox` from the page's own keys alone, Letter where it has none,
    /// so a page that inherits them comes out Letter (M10.5 slice 2): the
    /// box PDFium showed, its inherited keys read, is put back. chromium/8125
    /// still does: its `fpdf_flatten.cpp` reads the boxes so, and
    /// `an_inherited_box_survives_the_flatten` fails without the two
    /// `set_*` lines below (M18 slice 26). And pdfium-render's flatten
    /// (0.9.6, as 0.9.4: its `page.rs` is the same file) loads the page
    /// again under a new handle but leaves its boxes on the one it closed,
    /// so the page is loaded afresh before any box is touched.
    fn flattened<'a>(doc: &PdfDocument<'a>, page: PageIndex) -> Result<PdfPage<'a>> {
        let mut p = doc.pages().get(page.0 as i32)?;
        let visible = p.boundaries().bounding()?.bounds;
        // pdfium-render flattens what would print; make that what shows.
        for mut a in p.annotations_mut().iter() {
            let no_state = a.as_form_field().is_some_and(|f| {
                let button = matches!(
                    f.field_type(),
                    PdfFormFieldType::Checkbox | PdfFormFieldType::RadioButton
                );
                button && f.appearance_stream().is_none()
            });
            let shown = !a.is_hidden() && !a.is_printable_but_not_viewable() && !no_state;
            a.set_is_printed(shown)?;
        }
        p.flatten()?;
        drop(p);
        let mut p = doc.pages().get(page.0 as i32)?;
        let boxes = p.boundaries_mut();
        boxes.set_media(visible)?;
        boxes.set_crop(visible)?;
        Ok(p)
    }

    /// An open's document, or why it failed: no password that opens it
    /// ([`BackendError::Locked`]: [`is_locked`]) and the file refused
    /// ([`BackendError::Refused`]: [`is_refused`]) as the PDF family says
    /// them; any other failure, the adapter's own, with what it was doing.
    fn loaded(doc: std::result::Result<PdfiumDoc, BackendError>) -> Result<PdfiumDoc> {
        doc.map_err(|err| match err {
            BackendError::Locked | BackendError::Refused { .. } => err.into(),
            err => anyhow::Error::new(err).context("pdfium loading"),
        })
    }
}

/// A render as the pool ran it: the page of its engine, and the job it
/// drew the page by.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct RenderRequest {
    pub page: PageIndex,
    pub job: Job,
}

/// A finished render plus how long the engine took.
#[derive(Clone)]
pub struct Rendered {
    pub request: RenderRequest,
    pub raster: Raster,
    pub render_time: std::time::Duration,
}

#[cfg(test)]
mod tests {
    use sheaf_doc::pdf::render::Refusal;

    use super::*;

    /// A refusal of sheaf's own is told as PDFium's is, under whatever it's
    /// wrapped in, in its own words, and isn't the family's error (no
    /// engine was asked); a locked file and any other failure are neither.
    #[test]
    fn a_refusal_of_sheafs_own_is_told_as_one_and_isnt_the_familys() {
        let own = refused("its source was refused since the page's view").context("an overlay");
        assert!(is_refused(&own) && !is_locked(&own));
        assert!(own.chain().all(|c| !c.is::<BackendError>()));
        assert_eq!(
            format!("{own:#}"),
            "an overlay: no engine was opened: its source was refused since the page's view"
        );

        let no_header = std::io::Error::other("no header");
        let engines = anyhow::Error::new(BackendError::refused(Refusal::Format, no_header));
        assert!(is_refused(&engines.context("an engine")));
        let locked = anyhow::Error::new(BackendError::Locked);
        assert!(is_locked(&locked) && !is_refused(&locked));
        let other = anyhow::anyhow!("a closed engine");
        assert!(!is_refused(&other) && !is_locked(&other));
    }
}
