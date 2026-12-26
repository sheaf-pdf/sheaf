//! Content interpreted and written again through `pdf-gfx` (M18 slice
//! 23): a page's content walked an operator at a time
//! ([`interpret_with`]), spending a budget and stopping at its caps
//! ([`Cap`]), what each step does
//! ([`Event`], [`Kind`]) in the state it's done in ([`State`]), what it
//! came to ([`Summary`]) or why it stopped ([`Error`]), what it read past
//! ([`Fault`], told to a [`Sink`](super::fault::Sink)); and the content
//! written again so no line depends on another ([`encode_with`],
//! [`EncodedPage`]). The events carry the family's geometry ([`Rect`],
//! [`Matrix`], [`Point`], [`Quad`]). A page's text, laid out
//! ([`TextPage`], M18 slice 27). And content drawn on a [`Canvas`], over
//! pdf-content-streams' writer: an annotation's appearance (M18 slice 24,
//! [`super::annots`]), the family's geometry its points; and a text
//! field's, from a border and a default appearance string (M10 slice 6,
//! [`super::forms`]).
//!
//! A page is read from a source's objects through [`Resolve`] and
//! [`Streams`]; `crate::content::Objects` is any of sheaf's sources as
//! both, as for fonts ([`super::fonts`]).
//!
//! [`Resolve`]: super::Resolve
//! [`Streams`]: super::Streams

pub use pdf_gfx::{
    Canvas, Cap, EncodedPage, Error, Event, Fault, Forms, Glyph, ImageOf, Kind, Mark, MarkProps,
    Matrix, Opts, Point, Rect, Refused, Seg, State, Summary, Unwritable, Wants, encode_with,
    interpret_with,
};

/// How deep Form XObjects are drawn within each other: PDFium's
/// `kMaxFormLevel`. A use deeper than this is skipped and reported, as
/// PDFium skips it, and the rest of the page is drawn.
pub use pdf_content_streams::FORM_DEPTH;

/// The family's caps on the states `q` saves in one content stream and on
/// the marked ranges open at once, a form's with its page's.
pub use pdf_gfx::{MARKED, STATES};

/// Text in a font and a fallback for what it can't draw (M10 slice 7): the
/// two as a set of fonts, each face drawn under its resource
/// ([`WithFallback`]), and the face that draws a grapheme cluster of text,
/// the first that has all of it ([`face_for`]), or the character none
/// draws ([`UnencodableChar`]). An embedded program is a
/// [`LayoutFont`](super::fonts::LayoutFont) too
/// ([`Program`](super::fonts::Program)), and one that records each glyph
/// it draws as it's laid out ([`ProgramFont`], M10 slice 8), for a drawing
/// that gives back no glyphs of its own.
pub use pdf_gfx::{ProgramFont, UnencodableChar, WithFallback, face_for};

/// A box's border as a [`Canvas`] draws it ([`BoxBorder`], its
/// [`BoxBorderStyle`]), and a default appearance string parsed
/// ([`DefaultAppearance`]): what a text field's appearance is made with
/// (M10 slice 6, [`super::forms`]).
pub use pdf_gfx::{BoxBorder, BoxBorderStyle, DefaultAppearance};

/// A page's text laid out (M18 slice 27): its characters in reading order,
/// each with where it's drawn ([`PageChar`], its box a [`Quad`]), and the
/// spaces and line breaks between them, as PDFium's text page has them
/// ([`TextPage`]), under its options ([`TextPageOpts`], how the page is
/// turned a [`Rotation`]).
pub use pdf_gfx::{PageChar, Quad, Rotation, TextPage, TextPageOpts};

/// What an event carries that only tests name: a clip's parts, an image
/// and a shading drawn, the marked ranges an event is in, and which use of
/// a form is drawn.
#[cfg(test)]
pub use pdf_gfx::{ClipPart, ImageDrawn, Marks, ShadingDrawn, UseId};

/// What a [`State`] holds that only the corpus's events dump names: its
/// color spaces, rendering intent, blend mode and soft mask.
#[cfg(test)]
pub use pdf_gfx::{ActiveColorSpace, BlendState, RenderingIntent, SoftMask, SoftMaskKind};
