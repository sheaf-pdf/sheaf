//! Rasterization.
//!
//! Two layers:
//! - [`EngineDoc`]: an engine, synchronous: one document open in PDFium or
//!   in the PDF family's own engine, in Rust ([`RenderEngine`]), its pages
//!   drawn. [`Pictures`] is one over a file sheaf has read, for who draws
//!   outside the pool. What tests hold sheaf's own reading to, a typed
//!   PDFium engine that gives its pages' sizes and text and the document's
//!   kind of form (`pdfium::PdfiumEngine`), is behind the feature `oracle`,
//!   which no shipped build turns on.
//! - [`EnginePool`]: one worker thread that owns every engine it's asked
//!   for, all of one [`RenderEngine`], opening each when a request first
//!   needs it and closing them by its budgets (M10.5 §10.3), so the UI
//!   thread never blocks on a render. It draws PDFium's pages itself, and
//!   the pure-Rust engine's on a few threads at once.
//!   Replies come back on `oneshot` channels the caller can `.await`.
//!
//! An engine is the PDF family's (`pdfs`, through `sheaf_doc::pdf::render`):
//! its pages are drawn through the family's trait for a document an engine
//! opened (`RenderedDoc`), each whole page at the size its caller read of
//! it: an engine is asked for pixels alone. PDFium is process-global and
//! not thread-safe, so every use of it holds the adapter's one lock
//! (`PdfiumBackend::lock`): the pool's worker and the threads that open an
//! engine of their own (a print, an export) take turns. The pure-Rust
//! engine holds none. A scan for blank pages and Trim White's, like OCR,
//! read pages through the pool.

// Tests may use what clippy.toml bans (the lint ledger, M10.5 slice 19).
#![cfg_attr(test, allow(clippy::disallowed_methods))]

mod engine;
pub mod pool;

pub use engine::{EngineDoc, Pictures, RenderEngine};
pub use pool::{Budget, EnginePool, Fallback, Opened, Opener, Owner, Req, Target};

use std::path::PathBuf;

use anyhow::{Context, Result};
use sheaf_doc::pdf::render::BackendError;
use sheaf_edit::{PageSize, Rotation};
use sheaf_image::raster::Raster;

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
/// password: an engine's verdict on the file as it loaded it (the PDF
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
/// an engine's refusal of its file does ([`is_refused`]), so a request told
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
    use sheaf_doc::pdf::render::pdfium::PdfiumBackend;
    use sheaf_doc::pdf::render::pdfium::pdfium_render::prelude::*;
    use std::ffi::OsString;
    use std::path::Path;
    use std::sync::OnceLock;

    #[cfg(test)]
    mod bookmarks;
    #[cfg(test)]
    mod encrypted;
    #[cfg(test)]
    mod frames;
    #[cfg(any(test, feature = "oracle"))]
    mod oracle;
    #[cfg(test)]
    mod search_order;

    #[cfg(any(test, feature = "oracle"))]
    pub use oracle::{EngineChar, PageCharList, PdfiumEngine, appearance_text, render_appearances};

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
    /// own calls on PDFium, all of them tests' (a document's text and form,
    /// a flatten, a save), go through [`PdfiumBackend::pdfium`] and the
    /// adapter's document's own `document()`.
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
    /// Whether the engine says the picture isn't all of the page: something
    /// of it substituted, simplified or skipped
    /// ([`EngineDoc::draw_telling`]). Who decides something of the document
    /// by the picture (a page is blank) reads it first. PDFium says nothing
    /// of the kind, so under it this is never set.
    pub approximated: bool,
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
