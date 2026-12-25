//! PDFium asked what sheaf reads for itself, for tests to hold sheaf's
//! reading to: a document's pages, their sizes and text, its kind of form,
//! and pages drawn at the size PDFium gives them; and what other viewers
//! show of a file sheaf wrote (its appearances alone, a copy PDFium
//! saves).
//!
//! Behind sheaf-render's feature `oracle`, which only dev-dependencies turn
//! on: sheaf as it ships asks PDFium for pixels alone (`just boundaries`
//! and `just clippy` hold that).

use std::sync::Arc;

use sheaf_doc::pdf::forms::FormKind;
use sheaf_doc::pdf::render::pdfium::{PdfiumDoc, PdfiumLock};
use sheaf_doc::pdf::render::{RenderedDoc, Segments};
use sheaf_edit::Box2;
use sheaf_image::raster::PixelFormat;

use crate::engine::{Pages, loaded};

use super::*;

/// One character the engine read on a page (see
/// [`PdfiumEngine::page_chars`]).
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
/// [`PdfiumEngine::page_chars`]).
pub type PageCharList = Vec<EngineChar>;

/// A document open in PDFium, as the adapter's own type ([`PdfiumDoc`]), so
/// that PDFium can be asked about it too. It draws as [`EngineDoc`] does
/// under [`RenderEngine::Pdfium`], by the same code. Dropped, it closes
/// itself under the lock.
pub struct PdfiumEngine {
    doc: PdfiumDoc,
}

impl PdfiumEngine {
    /// Open a file already in memory, sharing the buffer.
    pub fn open_bytes(bytes: Arc<[u8]>, password: Option<&str>) -> Result<Self> {
        Self::open_segments(vec![bytes], password)
    }

    /// Open a file read from `segments` one after another, as
    /// [`EngineDoc::open_segments`] does.
    pub fn open_segments(segments: Vec<Arc<[u8]>>, password: Option<&str>) -> Result<Self> {
        let source = Arc::new(Segments::new(segments));
        let doc = backend()?.open_doc(source, password.as_slice());
        let doc = loaded(RenderEngine::Pdfium, doc)?;
        Ok(Self { doc })
    }

    fn pages(&self) -> Pages<'_> {
        Pages {
            engine: RenderEngine::Pdfium,
            doc: &self.doc,
        }
    }

    /// [`EngineDoc::draw`].
    pub fn draw(
        &self,
        page: PageIndex,
        size: PageSize,
        job: Job,
        format: PixelFormat,
        draw: Draw,
    ) -> Result<Raster> {
        Ok(self.pages().draw(page, || Ok(size), job, format, draw)?.0)
    }

    /// [`EngineDoc::render_transparent`].
    pub fn render_transparent(
        &self,
        page: PageIndex,
        size: PageSize,
        width: u32,
    ) -> Result<Raster> {
        self.pages().transparent(page, size, width)
    }

    /// The PDFium document, for sheaf's own calls on it: each made,
    /// and what it gives used and dropped, under the lock.
    pub(super) fn document(&self) -> &PdfDocument<'static> {
        self.doc.document()
    }

    /// The lock every use of PDFium holds ([`backend`]).
    fn lock(&self) -> PdfiumLock {
        let backend = backend().expect("PDFium was bound when this engine opened");
        backend.lock()
    }

    /// How many pages the document has.
    pub fn page_count(&self) -> u32 {
        self.doc.page_count() as u32
    }

    /// The document's kind of form, as PDFium classes it: for tests,
    /// beside the kind sheaf reads (`Source::form_kind`).
    pub fn form_type(&self) -> FormKind {
        let _pdfium = self.lock();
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
        let _pdfium = self.lock();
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
        let _pdfium = self.lock();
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
        let _pdfium = self.lock();
        let p = self.document().pages().get(page.0 as i32)?;
        Ok(p.text()?.all())
    }

    /// The page's characters in the engine's order, each with its box
    /// in PageSpace and the angle it's drawn at (see [`EngineChar`]).
    /// The boxes are the engine's as it gives them, in the page's own
    /// space, so neither the page's `/Rotate` nor its crop box moves
    /// them.
    pub fn page_chars(&self, page: PageIndex) -> Result<PageCharList> {
        let _pdfium = self.lock();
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

    /// [`draw`](Self::draw) of a page at the size PDFium gives it: for
    /// tests, what sheaf's own sizes are held to.
    pub fn render_with(
        &self,
        page: PageIndex,
        job: Job,
        format: PixelFormat,
        draw: Draw,
    ) -> Result<Raster> {
        let size = || self.page_size(page);
        Ok(self.pages().draw(page, size, job, format, draw)?.0)
    }

    /// Page `page` drawn as [`render_appearances`] draws it. It
    /// flattens the page in this engine's document, which draws it
    /// flattened from then on: for an engine of the caller's own, never
    /// one an [`EnginePool`] serves.
    pub fn render_appearances(&self, page: PageIndex, width: u32) -> Result<Raster> {
        let _pdfium = self.lock();
        appearances(self.document(), page, width)
    }

    /// The document as PDFium writes it (`FPDF_SaveAsCopy`), as another
    /// tool built on PDFium would save it: what such a save keeps of
    /// what sheaf wrote.
    pub fn save_copy(&self) -> Result<Vec<u8>> {
        let _pdfium = self.lock();
        Ok(self.document().save_to_bytes()?)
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
pub fn appearance_text(bytes: &[u8], password: Option<&str>, page: PageIndex) -> Result<String> {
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
