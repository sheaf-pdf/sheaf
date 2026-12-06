//! Rendering through `pdfs` (M18 slice 25), behind sheaf-doc's `render`
//! feature: the family's backend trait, an engine opening a document
//! ([`RenderBackend`]) and drawing its pages ([`RenderedDoc`]), and how
//! either fails ([`BackendError`], a refused file's [`Refusal`]); the
//! PDFium adapter ([`pdfium`]); what a page is drawn under and into
//! ([`raster`]: `pdf-raster`'s options and pixmaps); and the bytes an
//! engine opens, a file held as buffers ([`Segments`], over which a
//! [`ByteSource`](super::ByteSource) reads with no copy).
//!
//! A page's geometry as an engine gives it is pdf-gfx's [`PageGeom`].

pub use pdf_gfx::PageGeom;
pub use pdf_structure::read::Segments;
pub use pdfs::{BackendError, Refusal, RenderBackend, RenderedDoc};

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
    //! What a page is drawn under and into (`pdf-raster`): where and how
    //! big ([`Viewport`], turned a further [`Rotation`], pdf-gfx's), the
    //! options of one draw ([`RenderOpts`]: what's drawn, [`Draw`]; for
    //! what, [`RenderMedium`]; how edges are smoothed, [`AntiAlias`]; how
    //! appearances are had, [`Appearances`]; the bounds, [`Limits`]), the
    //! pixels drawn ([`Pixmap`], in a [`PixelFormat`]) and what a draw
    //! tells of itself ([`RenderSummary`]), and how a draw fails
    //! ([`Error`], a bound passed by [`LimitKind`]).

    pub use pdf_gfx::Rotation;
    pub use pdfs::raster::{
        AntiAlias, Appearances, Draw, Error, LimitKind, Limits, PixelFormat, Pixmap, RenderMedium,
        RenderOpts, RenderSummary, Viewport,
    };
}
