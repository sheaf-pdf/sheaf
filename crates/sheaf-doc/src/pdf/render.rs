//! Rendering through `pdfs` (M18 slice 25), behind sheaf-doc's `render`
//! feature: a document an engine opened, whose pages the family's trait
//! draws ([`RenderedDoc`]), and how an open or a draw fails
//! ([`BackendError`], a refused file's [`Refusal`]); the family's trait
//! over engines, which opens a document as any engine's
//! ([`RenderBackend`]); the PDFium adapter ([`pdfium`]); the pure-Rust
//! engine ([`RustBackend`], M18 slice 28) and what it opens a file under
//! ([`Options`], its bounds the family's [`Bounds`](super::Bounds)); what a
//! page is drawn under ([`raster`]: `pdf-raster`'s options); and the bytes
//! an engine opens, a file held as buffers ([`Segments`], over which a
//! [`ByteSource`](super::ByteSource) reads with no copy). For tests, with
//! the `rubric` feature, two pictures of a page scored against each other
//! (`rubric`).
//!
//! Only what sheaf names is here.

pub use pdf_structure::read::Segments;
pub use pdfs::{BackendError, Options, Refusal, RenderBackend, RenderedDoc, RustBackend};

pub mod pdfium {
    //! The PDFium adapter (`pdfs`' `pdfium` feature): the backend over one
    //! PDFium for the process ([`PdfiumBackend`]), a document it opened
    //! ([`PdfiumDoc`], drawn through the trait and asked through
    //! pdfium-render), the one lock it holds over PDFium, which a host's
    //! own calls on PDFium hold too ([`PdfiumLock`]), what it fails with
    //! ([`Error`], an open's [`LoadFailure`]), and the pdfium-render it
    //! binds PDFium with ([`pdfium_render`]), for those calls.

    pub use pdfs::pdfium::{
        Error, LoadFailure, PdfiumBackend, PdfiumDoc, PdfiumLock, pdfium_render,
    };
}

pub mod raster {
    //! What a page is drawn under (`pdf-raster`): where and how big
    //! ([`Viewport`], turned a further [`Rotation`], pdf-gfx's), the
    //! options of one draw ([`RenderOpts`]: what's drawn, [`Draw`]; in
    //! what byte order, [`PixelFormat`]), the most pixels one draw makes ([`MAX_PIXELS`]), and how a
    //! draw fails ([`Error`], a cap passed by [`LimitKind`]). And what a
    //! document answers with ([`PageGeom`], pdf-gfx's; [`Pixmap`] and
    //! [`RenderSummary`]), for a test's own
    //! [`RenderedDoc`](super::RenderedDoc).

    pub use pdf_gfx::{PageGeom, Rotation};
    pub use pdfs::raster::{
        Draw, Error, LimitKind, MAX_PIXELS, PixelFormat, Pixmap, RenderOpts, RenderSummary,
        Viewport,
    };
}

#[cfg(feature = "rubric")]
pub mod rubric {
    //! The family's rubric (`pdf-raster-oracle`, M18 slice 28): two
    //! pictures of one page, the same size ([`RgbaImage`], made from bytes
    //! by [`RgbaImageExt::from_rgba`]), scored from 0 to 100
    //! ([`score_images`], a [`VisualScore`]) and graded ([`Grade`]), or why
    //! they can't be ([`Error`]). For tests alone: sheaf-render's `oracle`
    //! turns it on, and no binary sheaf ships has it (`just boundaries`).
    //!
    //! The rubric is all sheaf takes of that crate. How it finds and binds a
    //! PDFium, and the build its own lock names, aren't sheaf's.

    pub use pdf_raster_oracle::rubric::{
        Error, Grade, RgbaImage, RgbaImageExt, VisualScore, score_images,
    };
}
