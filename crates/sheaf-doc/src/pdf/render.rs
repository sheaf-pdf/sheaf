//! Rendering through `pdfs` (M18 slice 25), behind sheaf-doc's `render`
//! feature: a document an engine opened, whose pages the family's trait
//! draws ([`RenderedDoc`]), and how an open or a draw fails
//! ([`BackendError`], a refused file's [`Refusal`]); the PDFium adapter
//! ([`pdfium`]); what a page is drawn under ([`raster`]: `pdf-raster`'s
//! options); and the bytes an engine opens, a file held as buffers
//! ([`Segments`], over which a [`ByteSource`](super::ByteSource) reads
//! with no copy).
//!
//! Only what sheaf names is here. The family's trait over engines
//! (`RenderBackend`, which opens a document as any engine's) comes with
//! the second engine: sheaf opens PDFium's through the adapter's own
//! `open_doc`, for the document's own type.

pub use pdf_structure::read::Segments;
pub use pdfs::{BackendError, Refusal, RenderedDoc};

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
    //! draw fails ([`Error`], a cap passed by [`LimitKind`]).

    pub use pdf_gfx::Rotation;
    pub use pdfs::raster::{Draw, Error, LimitKind, MAX_PIXELS, PixelFormat, RenderOpts, Viewport};
}
