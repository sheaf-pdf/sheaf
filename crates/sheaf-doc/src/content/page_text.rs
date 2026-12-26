//! A page's text, laid out: the characters its content draws, forms
//! included, in reading order, with the spaces and line breaks between
//! them, as pdf-gfx's text page lays them out after PDFium's
//! ([`TextPage`], M18 slice 27). What sheaf's lines, words and Find are
//! made from ([`PageChars::from_text_page`]).
//!
//! It is read past damage, as PDFium reads it: what doesn't read draws
//! nothing, a content stream of the page's among them, and the rest of the
//! page has its text; and content the file leaves open, a string or an
//! inline image that doesn't end, is read as far as it lexes, the page's
//! or a form's. So it's no reading to take text out by, which is
//! [`interp`](super::interp)'s, and fails for a damaged object.
//!
//! [`PageChars::from_text_page`]: crate::PageChars::from_text_page

use super::Fonts;
use super::page::{Concat, ContentFault, Objects, PageContent, ReadObjects, Unkept};
use crate::Rotation;
use crate::pdf::gfx::{self, TextPage, TextPageOpts};
use crate::pdf::{Object, ObjectId};
use crate::source::Limits;

/// Why a page's text can't be read.
#[derive(Debug, thiserror::Error)]
pub enum PageTextError {
    /// Its content streams don't read, for a reason that isn't the file's
    /// damage: I/O, a password, a cap.
    #[error(transparent)]
    Content(#[from] ContentFault),
    /// pdf-gfx stopped, and why: a cap, or an object the source can't read
    /// for a reason that isn't the file's (I/O, a password). Content that
    /// doesn't lex to its end is none: it's read as far as it lexes.
    #[error(transparent)]
    Gfx(#[from] gfx::Error),
}

/// The text of a page of `objects`: what the streams `contents` names draw
/// with `resources`, the page's `/Resources` as written, within `lim`; put
/// in order as the page is seen, turned by `rotation`, its own `/Rotate`.
/// `fonts` is `objects`' own ([`Fonts`] keeps a font by its object's
/// number) and reads their programs, which the characters' boxes are
/// from: [`Fonts::default`], not [`Fonts::for_text`].
pub fn page_text(
    objects: &impl ReadObjects,
    contents: &[ObjectId],
    resources: Option<&Object>,
    rotation: Rotation,
    lim: &Limits,
    fonts: &Fonts,
) -> Result<TextPage, PageTextError> {
    let content = PageContent::read_past_damage(objects, contents, lim)?;
    let content = content.concat();
    Ok(laid_out(objects, content, resources, rotation, lim, fonts)?)
}

/// [`page_text`] of `content`, a page's streams as one. What `objects`
/// doesn't keep is held for the call alone ([`Unkept`]), as an
/// interpretation's is.
pub(crate) fn laid_out(
    objects: &impl ReadObjects,
    content: &Concat,
    resources: Option<&Object>,
    rotation: Rotation,
    lim: &Limits,
    fonts: &Fonts,
) -> Result<TextPage, gfx::Error> {
    let rotation = gfx::Rotation::from_degrees(rotation.degrees().into());
    TextPage::extract(
        Objects::new(objects, &Unkept::default()),
        content,
        resources,
        fonts,
        TextPageOpts::DEFAULT.with_rotation(Some(rotation)),
        &mut lim.content.bounds().budget(),
    )
}
