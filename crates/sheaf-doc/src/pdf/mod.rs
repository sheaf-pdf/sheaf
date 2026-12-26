//! The single door to the PDF layer (M18): every module in `sheaf-doc` and
//! every other crate in the workspace reaches the `pdf-*` crates through
//! here, and names none of them itself.
//!
//! - The objects, a file's structure read lazily or whole, its filters and
//!   its encryption: `pdf-objects`, `pdf-structure`, `pdf-filters` and
//!   `pdf-crypt` (M18 slices 1 and 8–13), at this module's top.
//! - Text strings, the one place sheaf encodes and decodes them ([`text`]:
//!   `pdf-objects`, M18 slice 21).
//! - Content read and written ([`content`]: `pdf-content-streams`, M18
//!   slice 19), fonts ([`fonts`]: `pdf-fonts` and `pdf-gfx`, M18 slice 22),
//!   and content interpreted and written again ([`gfx`]: `pdf-gfx`, M18
//!   slice 23).
//! - Annotations ([`annots`]: `pdf-annots`, M18 slice 24) and form fields'
//!   appearances, a text field's (M10 slice 6) and a button's and a
//!   choice's, and a check box or radio group's rules (M10 slice 8)
//!   ([`forms`]: `pdf-forms`).
//! - The common structures ([`semantics`]: `pdf-semantics`, M18 slice 21):
//!   the date a mark is made at, name and number trees, the page tree's
//!   walk and what a file's XMP claims it conforms to.
//! - Pages drawn, with the `render` feature (`render`: `pdfs`' backend
//!   traits, its PDFium adapter and its pure-Rust backend, and
//!   `pdf-raster`'s options and pixmaps, M18 slices 25 and 28), and, for
//!   tests, two pictures scored against each other, with the `rubric`
//!   feature (`render::rubric`: `pdf-raster-oracle`'s).
//! - Where the family's readers tell what they read past ([`fault`]).

pub mod annots;
pub mod content;
mod document;
mod error;
pub mod fonts;
pub mod forms;
pub mod gfx;
mod reader;
#[cfg(feature = "render")]
pub mod render;
pub mod semantics;
mod stream;
#[cfg(any(test, feature = "fixtures"))]
pub mod test_crypt;
pub mod text;
pub mod write;

pub use document::Document;
pub use error::{DecryptionError, Error, Limit, Result};
#[cfg(any(test, feature = "fixtures"))]
pub use pdf_crypt::Ivs;
pub use pdf_crypt::{Changes, KeyCheck, Method, Password, Permissions, Printing, Protection};
/// An object followed already, as PDFium's `GetInteger` has it.
pub use pdf_objects::access::pdfium_integer_of;
pub use pdf_objects::limits::{Bounds, Budget, BudgetExhausted};
pub use pdf_objects::{
    Data, Dict as Dictionary, Entry as DictEntry, Form as StringFormat, Name, Object, ObjectId,
    Resolve, Rules, SmallBytes, Span, Str, Stream, Streams, Unreadable, Value, Why, resolve_fn,
};
pub use pdf_structure::{ByteSource, FileBytes};
pub use reader::{
    Handover, LazyPdf, RawCopies, ReadLimits, SECTIONS, XrefFacts, XrefKind, entries_read,
};
pub use stream::{StreamExt, deflate, deflate_best, deflate_fast, deflate_options, inflate};

/// Where a family reader tells what it read past and went on: a [`Sink`]
/// of faults, each at its [`Place`]. `()` is the sink that wants none.
///
/// [`Sink`]: fault::Sink
/// [`Place`]: fault::Place
pub mod fault {
    pub use pdf_objects::fault::{Place, Sink};
}

/// Constructs a literal PDF byte string (`(…)`), setting `Some(StringFormat::Literal)`
/// so `Object::eq` matches strings parsed from `(…)` tokens.
#[inline]
#[must_use]
pub fn literal(bytes: impl Into<SmallBytes>) -> Object {
    Object::new(Value::String(
        Str::bytes(bytes),
        Some(StringFormat::Literal),
    ))
}

#[doc(hidden)]
#[macro_export]
macro_rules! __pdf_dictionary {
    () => {
        $crate::pdf::Dictionary::new()
    };
    ($( $key:expr => $value:expr ),+ ,) => {
        $crate::__pdf_dictionary!( $($key => $value),+ )
    };
    ($( $key:expr => $value:expr ),*) => {{
        let mut dict = $crate::pdf::Dictionary::new();
        $(
            dict.set($key, $value);
        )*
        dict
    }};
}

#[doc(inline)]
pub use crate::__pdf_dictionary as dictionary;
