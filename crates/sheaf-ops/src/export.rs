//! Export pages to image or text files (File > Export Pages, `sheaf
//! export`). The pages go through the same file printing makes
//! (`sheaf_doc::export::printed`), so sheaf's own marks come out as they
//! look. sheaf reads that file back (`read_printed`): a page's text is what
//! the PDF family reads of what it shows, and a page's picture is PDFium's at the
//! chosen resolution, sized by sheaf's reading of the page. PDFium opens
//! the file for pictures alone. Each file is written durably.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use in_progress::Progress;
use sheaf_doc::content::Fonts;
use sheaf_doc::export::{ExportFrom, read_printed};
use sheaf_doc::geom::Rect;
use sheaf_doc::pdf::gfx::TextPage;
use sheaf_doc::serialize::durable;
use sheaf_doc::{PAGES, PageId, Src};
use sheaf_edit::Rotation;
use sheaf_image::encode::{TiffPage, TiffWriter};
use sheaf_image::raster::{PixelFormat, Raster};
use sheaf_render::pdfium::PdfiumEngine;
use sheaf_render::{Draw, Job, PageIndex};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Png,
    /// Quality 1–100.
    Jpeg(u8),
    /// Every page in one multi-page file.
    Tiff(TiffMode),
    /// The pages' text, one file, a form feed between pages.
    Text,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TiffMode {
    /// RGB, LZW.
    Color,
    /// 8-bit gray, LZW.
    Gray,
    /// 1-bit, CCITT Group 4: what scanned binders and document systems use.
    BlackWhite,
}

impl Format {
    pub fn extension(self) -> &'static str {
        match self {
            Format::Png => "png",
            Format::Jpeg(_) => "jpg",
            Format::Tiff(_) => "tif",
            Format::Text => "txt",
        }
    }

    /// One file for the whole job (else one per page).
    pub fn single_file(self) -> bool {
        matches!(self, Format::Tiff(_) | Format::Text)
    }
}

/// One export: which pages, how, and where.
#[derive(Debug, Clone)]
pub struct ExportJob {
    pub pages: Vec<PageId>,
    pub markup: bool,
    pub dpi: u32,
    pub format: Format,
    /// One file per page: `<dir>/<stem>_Page_<n>.<ext>`; for a
    /// single-file format, `<dir>/<stem>.<ext>`.
    pub dir: PathBuf,
    pub stem: String,
}

/// `<stem>_Page_<n>`, numbers padded so files sort: `_Page_007` of 120.
pub fn file_name(stem: &str, n: usize, of: usize, ext: &str) -> String {
    let width = of.to_string().len();
    format!("{stem}_Page_{n:0width$}.{ext}")
}

/// Run an export of `from`'s version on this thread, one page at a time. A
/// cancel stops it with `Cancelled` before the next page; per-page files
/// already written stay, a single-file export leaves nothing. Returns the
/// files written.
pub fn run(from: &ExportFrom, job: &ExportJob, progress: &dyn Progress) -> Result<Vec<PathBuf>> {
    if job.pages.is_empty() {
        bail!("no pages to export");
    }
    progress.check()?;
    // Its pages and count are the rendering's: printing only stops.
    let printing = progress.child("printing", 0.0);
    let src = printed(from, &job.pages, job.markup, &*printing)?;
    drop(printing);
    let n = src.page_count() as usize;
    progress.set_total(Some(n as u64), PAGES);
    std::fs::create_dir_all(&job.dir).with_context(|| format!("creating {}", job.dir.display()))?;
    if job.format == Format::Text {
        let path = job.dir.join(format!("{}.txt", job.stem));
        write_text(&src, &path, progress)?;
        return Ok(vec![path]);
    }
    let pictures = Pictures::of(src)?;
    if let Format::Tiff(mode) = job.format {
        let path = job.dir.join(format!("{}.tif", job.stem));
        write_tiff(&pictures, job.dpi, mode, &path, progress)?;
        return Ok(vec![path]);
    }
    let mut written = Vec::with_capacity(n);
    for i in 0..n {
        progress.check()?;
        let raster = pictures.page(i as u32, job.dpi)?;
        let bytes = encode(raster, job.format, job.dpi)?;
        let path = job
            .dir
            .join(file_name(&job.stem, i + 1, n, job.format.extension()));
        durable::write(&path, &bytes, None)?;
        written.push(path);
        progress.set(i as u64 + 1);
    }
    Ok(written)
}

/// `pages` of `from`'s version as they print, read back, `p` saying when to
/// stop.
fn printed(from: &ExportFrom, pages: &[PageId], markup: bool, p: &dyn Progress) -> Result<Src> {
    let bytes = sheaf_doc::export::printed(from.clone(), pages, markup, p)?;
    // From memory, so there's no temporary file for two exports at once
    // to share (one named by the clock could be, on macOS).
    read_printed(bytes.into()).context("reading the pages as they print")
}

/// A print file's pages, to draw: PDFium's drawing of each, at the size
/// sheaf reads of it.
struct Pictures {
    src: Src,
    engine: PdfiumEngine,
}

impl Pictures {
    /// Of the print file `src`, on the bytes it holds.
    fn of(src: Src) -> Result<Pictures> {
        let engine = PdfiumEngine::open_bytes(src.bytes().clone(), None)?;
        Ok(Pictures { src, engine })
    }

    /// Page `i` at `dpi`, RGBA.
    fn page(&self, i: u32, dpi: u32) -> Result<Raster> {
        let size = self.src.page_size(i);
        let width = (size.width * dpi as f32 / 72.0).round().max(1.0) as u32;
        let job = Job::Page {
            width,
            rotation: Rotation::R0,
        };
        (self.engine).draw(PageIndex(i), size, job, PixelFormat::Rgba, Draw::ALL)
    }
}

/// The text every page of `src` shows, in the reading order the PDF family
/// lays it out in, into one UTF-8 file. Pages are separated by a form feed
/// on a line of its own, which `less` and printers treat as a page break.
fn write_text(src: &Src, path: &Path, progress: &dyn Progress) -> Result<()> {
    // The pages' fonts, each read once.
    let fonts = Fonts::default();
    let mut out = String::new();
    for i in 0..src.page_count() {
        progress.check()?;
        if i > 0 {
            out.push_str("\u{c}\n");
        }
        let page = src.text_page(i, &fonts);
        let page = page.with_context(|| format!("reading the text of page {}", i + 1))?;
        out.push_str(&trimmed(&shown(&page, src.geom(i).visible())));
        progress.set(u64::from(i) + 1);
    }
    Ok(durable::write(path, out.as_bytes(), None)?)
}

/// `page`'s text without the characters outside `visible`, the box it
/// shows: what a crop hides (an area cut away, a printer's marks) isn't on
/// the page as it prints. One partly inside is kept. A line with nothing
/// left is left out whole, and the spaces around what's gone are one; with
/// nothing hidden it's [`TextPage::text`].
fn shown(page: &TextPage, visible: Rect) -> String {
    let mut out = String::with_capacity(page.text().len());
    // Where the line being read starts in `out`, and whether some of it is
    // hidden.
    let (mut start, mut hid) = (0, false);
    for c in page.chars() {
        let b = c.tight_box;
        if c.generated {
            let line = &out[start..];
            if hid && (line.is_empty() || (c.ch == ' ' && line.ends_with(' '))) {
                if c.ch == '\n' {
                    hid = false;
                }
                continue;
            }
        } else if b.x1 < visible.x0 || b.x0 > visible.x1 || b.y1 < visible.y0 || b.y0 > visible.y1 {
            hid = true;
            continue;
        }
        out.push(c.ch);
        if c.generated && c.ch == '\n' {
            (start, hid) = (out.len(), false);
        }
    }
    out
}

/// A page's `text` with no spaces at the ends of its lines nor blank lines
/// at its own end, and a final newline.
fn trimmed(text: &str) -> String {
    let lines: Vec<&str> = text.lines().map(str::trim_end).collect();
    let mut s = lines.join("\n").trim_end().to_string();
    if !s.is_empty() {
        s.push('\n');
    }
    s
}

/// All of `pages` into one TIFF at `path`.
fn write_tiff(
    pages: &Pictures,
    dpi: u32,
    mode: TiffMode,
    path: &Path,
    progress: &dyn Progress,
) -> Result<()> {
    // Write beside the target and rename, so a failure or cancel leaves
    // no half file.
    let tmp = path.with_extension("tif.part");
    let result = write_tiff_to(pages, dpi, mode, &tmp, progress);
    if result.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    result?;
    std::fs::rename(&tmp, path).with_context(|| format!("writing {}", path.display()))
}

fn write_tiff_to(
    pages: &Pictures,
    dpi: u32,
    mode: TiffMode,
    tmp: &Path,
    progress: &dyn Progress,
) -> Result<()> {
    let file = std::fs::File::create(tmp).with_context(|| format!("creating {}", tmp.display()))?;
    let n = pages.src.page_count() as usize;
    let mut tiff = TiffWriter::new(std::io::BufWriter::new(file), dpi, n)?;
    for i in 0..n {
        progress.check()?;
        let raster = pages.page(i as u32, dpi)?;
        match mode {
            TiffMode::Color => tiff.add(TiffPage::Rgb(&raster.to_rgb().context("raster size")?))?,
            TiffMode::Gray => {
                tiff.add(TiffPage::Gray(&raster.to_gray().context("raster size")?))?
            }
            TiffMode::BlackWhite => {
                tiff.add(TiffPage::Bilevel(&raster.to_gray().context("raster size")?))?
            }
        }
        progress.set(i as u64 + 1);
    }
    Ok(())
}

/// Encode a raster, recording its resolution where the format can.
pub fn encode(raster: Raster, format: Format, dpi: u32) -> Result<Vec<u8>> {
    // Pages are opaque: RGB is a quarter smaller.
    let rgb = || raster.to_rgb().context("raster size");
    match format {
        Format::Png => sheaf_image::encode::png(&rgb()?, dpi),
        Format::Jpeg(q) => sheaf_image::encode::jpeg(&rgb()?, q, dpi),
        Format::Tiff(_) | Format::Text => bail!("this format goes into one file"),
    }
}

/// Where a single-page export would land, to warn before overwriting.
pub fn existing(job: &ExportJob) -> Vec<PathBuf> {
    if job.format.single_file() {
        let p = job
            .dir
            .join(format!("{}.{}", job.stem, job.format.extension()));
        return if p.exists() { vec![p] } else { Vec::new() };
    }
    let n = job.pages.len();
    (1..=n)
        .map(|i| {
            job.dir
                .join(file_name(&job.stem, i, n, job.format.extension()))
        })
        .filter(|p| p.exists())
        .collect()
}

/// The document's file stem, for naming exports.
pub fn stem_of(path: &Path) -> String {
    path.file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("document")
        .to_string()
}

#[cfg(test)]
mod tests {
    use sheaf_doc::pdf::{Document as Pdf, Object, Stream, dictionary};

    use super::*;

    fn raster(w: u32, h: u32) -> Raster {
        let mut data = Vec::with_capacity((w * h * 4) as usize);
        for i in 0..w * h {
            data.extend_from_slice(&[(i % 256) as u8, 0, 255, 255]);
        }
        Raster {
            width: w,
            height: h,
            format: PixelFormat::Rgba,
            data,
        }
    }

    #[test]
    fn a_page_s_text_ends_its_lines_without_spaces() {
        let page = "Form 1040 \nwage-\nearner  \n\n  net\n \n";
        assert_eq!(trimmed(page), "Form 1040\nwage-\nearner\n\n  net\n");
        assert_eq!(trimmed("  \n"), "");
    }

    /// What a crop hides isn't in a page's text: a line of it, one side of
    /// a line, or its middle's words; a character the edge cuts is. With
    /// nothing hidden, the text is as it's laid out.
    #[test]
    fn a_page_s_text_is_what_it_shows() {
        let content = "BT /F1 10 Tf 100 700 Td (Slug line) Tj ET \
             BT /F1 10 Tf 100 500 Td (Left) Tj 100 0 Td (middle) Tj 100 0 Td (right) Tj ET \
             BT /F1 10 Tf 100 480 Td (Below) Tj ET";
        let font = dictionary! {
            "Type" => Object::name("Font"),
            "Subtype" => Object::name("Type1"),
            "BaseFont" => Object::name("Helvetica"),
        };
        let mut pdf = Pdf::with_version("1.5");
        let pages = pdf.new_object_id();
        let content = pdf.add_object(Stream::new(dictionary! {}, content.into()));
        let page = pdf.add_object(dictionary! {
            "Type" => Object::name("Page"), "Parent" => pages, "Contents" => content,
            "MediaBox" => vec![0.into(), 0.into(), 612.into(), 792.into()],
            "Resources" => dictionary! { "Font" => dictionary! { "F1" => font } },
        });
        let tree = dictionary! {
            "Type" => Object::name("Pages"), "Kids" => vec![page.into()], "Count" => 1,
        };
        pdf.objects.insert(pages, tree.into());
        let catalog = dictionary! { "Type" => Object::name("Catalog"), "Pages" => pages };
        let catalog = pdf.add_object(catalog);
        pdf.trailer.set("Root", catalog);
        let mut bytes = Vec::new();
        pdf.save_to(&mut bytes).unwrap();
        let src = read_printed(bytes.into()).unwrap();
        let page = src.text_page(0, &Fonts::default()).unwrap();
        let within = |x0, y0, x1, y1| shown(&page, Rect::new(x0, y0, x1, y1));
        let whole = "Slug line\nLeft middle right\nBelow";
        assert_eq!(page.text(), whole);
        assert_eq!(within(0.0, 0.0, 612.0, 792.0), whole);
        assert_eq!(within(0.0, 0.0, 612.0, 600.0), "Left middle right\nBelow");
        assert_eq!(within(190.0, 0.0, 612.0, 600.0), "middle right\n");
        assert_eq!(trimmed(&within(0.0, 0.0, 190.0, 600.0)), "Left\nBelow\n");
        assert_eq!(within(102.0, 470.0, 103.0, 490.0), "B");
        assert_eq!(within(0.0, 0.0, 50.0, 50.0), "");
    }

    #[test]
    fn names_sort() {
        assert_eq!(file_name("Return", 7, 120, "png"), "Return_Page_007.png");
        assert_eq!(file_name("Return", 1, 1, "jpg"), "Return_Page_1.jpg");
    }

    #[test]
    fn a_cancelled_export_writes_nothing() {
        let dir = std::env::temp_dir().join(format!("sheaf-export-cancel-{}", std::process::id()));
        let job = ExportJob {
            pages: vec![sheaf_doc::PageId(0)],
            markup: false,
            dpi: 72,
            format: Format::Png,
            dir: dir.clone(),
            stem: "x".into(),
        };
        let store = sheaf_doc::Store::new();
        let primary = sheaf_doc::store::blank(&store, 1);
        let from = sheaf_doc::Document::new(
            store,
            primary,
            "none.pdf".into(),
            None,
            &[],
            sheaf_doc::history::default_policy(),
        )
        .export_from(sheaf_doc::Actor::User);
        let tracker = crate::Tracker::new();
        tracker.cancel();
        let err = run(&from, &job, &tracker).unwrap_err();
        assert!(err.is::<crate::Cancelled>() && crate::was_cancelled(&err));
        assert!(!dir.exists());
    }

    #[test]
    fn jpeg_decodes_to_the_same_size() {
        let bytes = encode(raster(30, 20), Format::Jpeg(80), 150).unwrap();
        assert_eq!(&bytes[..2], &[0xFF, 0xD8]);
        let im = image::load_from_memory(&bytes).unwrap();
        assert_eq!((im.width(), im.height()), (30, 20));
    }
}
