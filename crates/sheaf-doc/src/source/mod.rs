//! The files a document's pages come from, read lazily (M10.5 §3.1). A
//! [`Source`] is a PDF blob parsed: [`LazyPdf`] reads the file's
//! cross-reference sections and trailer when it opens, and each object
//! when it's first asked for, under one set of caps, [`Limits`]: a hostile
//! file is a typed error, never a panic, a hang or memory without bound.
//!
//! What a source says about itself is a pure function of its bytes, read
//! once: the page table and its kind of form when it opens; its
//! conformance claims, what its pages hold beside their content, its form
//! and signatures, whether its earlier revisions hold values its form
//! doesn't, the header and footer sheaf drew, and the watermarks and
//! backgrounds and the streams of their blocks, when first asked; and
//! whether PDFium refuses the bytes, once an engine has tried them. Sources
//! come from the [`Store`](crate::store::Store), one per distinct file.

pub(crate) mod annots;
mod conformance;
#[cfg(test)]
mod dump;
#[doc(hidden)]
pub mod fuzz;
#[cfg(test)]
pub(crate) mod lazy_tests;
mod limits;
mod pages;
pub(crate) mod showing;
#[cfg(test)]
pub(crate) mod tests;

use std::cell::RefCell;
use std::collections::HashMap;
use std::ops::Range;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, LazyLock, Mutex, OnceLock, PoisonError};

use crate::pdf::{LazyPdf, Object, ObjectId, XrefFacts};
use in_progress::{NoProgress, Progress};
use sheaf_edit::PageSize;

use crate::content::{
    ContentError, DrawnForms, Fonts, Marker, PageBlocks, PageTextError, page_text,
};
use crate::forms::FileForm;
use crate::forms::sigs::Signatures;
use crate::generate::Saved;
use crate::geom::Geom;
use crate::materialize::emit::catalog::GENERATORS;
use crate::open::{FileAnnots, FlatOutlineItem};
use crate::pdf::forms::{FieldFont, FormKind};
use crate::pdf::gfx::TextPage;
use crate::serialize::crypt::Crypt;
use crate::store::{Blob, BlobCollision, BlobId, BlobKind, MemoryKind, Origin, Src};

pub use crate::pdf::semantics::xmp::{Conformance, PdfA, PdfUa};
pub use limits::{ContentLimits, FormLimits, Limits, RenderLimits};
pub use pages::{PageFacts, Parent};

/// A PDF, parsed: its blob, read lazily, how it's encrypted, its page
/// table and its kind of form.
pub struct Source {
    blob: Blob,
    crypt: Option<Arc<Crypt>>,
    pdf: LazyPdf,
    limits: Limits,
    pages: Arc<[PageFacts]>,
    form_kind: FormKind,
    /// Each page's blocks, once asked for, and what's known of the forms
    /// its pages draw.
    blocks: Box<[OnceLock<Arc<PageBlocks>>]>,
    forms: DrawnForms,
    /// Whether its pages may hold sheaf's markers, each page's, once asked
    /// for, and what each stream read for them is marked as, so a stream
    /// pages share (a block, an isolating stream) is read once.
    marked: OnceLock<bool>,
    markers: Box<[OnceLock<Markers>]>,
    stream_marks: Mutex<HashMap<ObjectId, Option<Marker>>>,
    generators: OnceLock<Arc<[Saved]>>,
    conformance: OnceLock<Conformance>,
    annots: OnceLock<Arc<FileAnnots>>,
    outline: OnceLock<Arc<[FlatOutlineItem]>>,
    form: OnceLock<Arc<FileForm>>,
    /// The fonts its form's `/DR` gives the names its fields' `/DA`s name,
    /// each read once, or why it couldn't be ([`Source::field_font`]), at
    /// most [`FIELD_FONTS`] names.
    field_fonts: Mutex<HashMap<Vec<u8>, FieldFontRead>>,
    /// The fonts its pages' text is read with ([`Source::text_page`]), a
    /// font its pages share read once: at most [`TEXT_FONTS`] kept.
    text_fonts: Mutex<Arc<Fonts>>,
    signatures: OnceLock<Arc<Signatures>>,
    /// Whether its earlier revisions hold field values its latest one
    /// doesn't, once asked ([`Source::earlier_values`]).
    earlier_values: OnceLock<bool>,
    /// PDFium refused its bytes ([`Source::base_refused`]).
    refused: AtomicBool,
}

/// The most `/DA` font names a source keeps the font of
/// ([`Source::field_font`]): a form's fields name a handful. Past it a
/// font is read each time it's asked for.
pub const FIELD_FONTS: usize = 256;

/// The most fonts a source keeps for its pages' text
/// ([`Source::text_page`]): past it they're let go together, and those
/// the next pages draw in are read again. A file's pages share a few
/// dozen (the heavy 7,000-page fixture has 72, which a Find over it holds
/// in 4 MB); one put together from many files can have a subset of its
/// own for every page, and a Find over it would otherwise keep them all
/// for as long as the document is open.
pub const TEXT_FONTS: usize = 256;

/// A field's font as a source read it, or why it couldn't.
pub type FieldFontRead = Result<Arc<FieldFont>, crate::pdf::forms::Error>;

/// Whether a source keeps `read` for its name ([`Source::field_font`]): a
/// font, and a failure that would be the same on another read. Not one
/// the source's own I/O gave ([`Why::Source`](crate::pdf::Why::Source):
/// a drive gone for a moment), which another read may not meet: kept, it
/// would leave every later save's widgets of that font with no appearance
/// until the file is opened again.
fn keeps(read: &FieldFontRead) -> bool {
    use crate::pdf::forms::Error;
    !matches!(read, Err(Error::Unreadable(u)) if u.why == crate::pdf::Why::Source)
}

/// The streams of a page's `/Contents` sheaf marked, in order, by object
/// ([`Source::markers`]).
pub type Markers = Arc<[(ObjectId, Marker)]>;

/// An object of a source: what a record was read from, so what sheaf
/// doesn't model of it survives (M10.5 §2, rule 1). It pins the source.
/// Equal, ordered and hashed by the source's id and the object's.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ObjRef {
    pub src: Src,
    pub id: ObjectId,
}

/// A page of a source, by the source's blob and the page's object: what
/// the pages showing copies of it are found by
/// ([`DocState::page_showing`](crate::DocState::page_showing)). Unlike an
/// [`ObjRef`] it doesn't pin the source. Ordered by the blob and then the
/// object, so the copies of a page, keyed after it, are found together.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct PageObj {
    pub blob: BlobId,
    pub id: ObjectId,
}

/// Why a source didn't open.
#[derive(Debug, thiserror::Error)]
pub enum OpenError {
    #[error("the password is wrong, or the file needs one")]
    Password,
    #[error("reading the file: {0}")]
    Pdf(crate::pdf::Error),
    #[error(transparent)]
    PageTree(#[from] PageTreeError),
    #[error(transparent)]
    Collision(#[from] BlobCollision),
}

impl OpenError {
    /// Whether `err`, anywhere in its chain, is a wrong or missing
    /// password.
    pub fn is_password(err: &anyhow::Error) -> bool {
        err.chain()
            .any(|c| matches!(c.downcast_ref::<OpenError>(), Some(OpenError::Password)))
    }
}

impl From<crate::pdf::Error> for OpenError {
    fn from(e: crate::pdf::Error) -> OpenError {
        match e {
            crate::pdf::Error::InvalidPassword => OpenError::Password,
            e => OpenError::Pdf(e),
        }
    }
}

/// What's wrong with a page tree that has no page table.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum PageTreeError {
    #[error("the page tree lists a node inside itself")]
    Cycle,
    #[error("a page's /Parent chain loops")]
    ParentLoop,
    #[error("the page tree is too deep")]
    TooDeep,
    #[error("the page tree lists too many pages")]
    TooManyPages,
    #[error("the file has no pages")]
    NoPages,
}

/// The kind of form `pdf` holds ([`crate::pdf::forms::kind`]), references
/// followed as far as PDFium follows them. None where its form can't be
/// read, with a log line: that is [`Source::form`]'s to tell, and no reason
/// for the file not to open.
fn form_kind(pdf: &LazyPdf) -> FormKind {
    let Ok(catalog) = pdf.catalog() else {
        return FormKind::None;
    };
    let failed = RefCell::new(None);
    let objects = pages::OneHop {
        pdf,
        failed: &failed,
    };
    crate::pdf::forms::kind(objects, catalog).unwrap_or_else(|e| {
        log::warn!("the file's kind of form can't be read: {e}");
        FormKind::None
    })
}

impl Source {
    /// `blob` read under `limits`: its cross-reference sections, trailer,
    /// encryption, page table and kind of form. A file of no pages doesn't
    /// open, but for blank pages sheaf made with none, what a document made
    /// in memory starts from ([`memory::empty`](crate::memory::empty)), and
    /// comments read as data, which are on no page of their own
    /// ([`MemoryKind::Comments`]).
    pub(crate) fn open(blob: Blob, limits: &Limits) -> Result<Source, OpenError> {
        let pdf = LazyPdf::open(blob.bytes().clone(), blob.password(), &limits.reader)?;
        let crypt = Crypt::of(&pdf)?.map(Arc::new);
        let pageless = matches!(
            blob.kind(),
            BlobKind::Pdf {
                origin: Origin::Memory(MemoryKind::Blank | MemoryKind::Comments),
                ..
            }
        );
        let pages: Arc<[PageFacts]> = match pages::table(&pdf) {
            Err(OpenError::PageTree(PageTreeError::NoPages)) if pageless => Arc::new([]),
            pages => pages?.into(),
        };
        Ok(Source {
            form_kind: form_kind(&pdf),
            blob,
            crypt,
            pdf,
            limits: *limits,
            blocks: pages.iter().map(|_| OnceLock::new()).collect(),
            forms: DrawnForms::default(),
            marked: OnceLock::new(),
            markers: pages.iter().map(|_| OnceLock::new()).collect(),
            stream_marks: Mutex::default(),
            generators: OnceLock::new(),
            pages,
            conformance: OnceLock::new(),
            annots: OnceLock::new(),
            outline: OnceLock::new(),
            form: OnceLock::new(),
            field_fonts: Mutex::default(),
            text_fonts: Mutex::default(),
            signatures: OnceLock::new(),
            earlier_values: OnceLock::new(),
            refused: AtomicBool::new(false),
        })
    }

    pub fn id(&self) -> BlobId {
        self.blob.id()
    }

    pub fn blob(&self) -> &Blob {
        &self.blob
    }

    pub fn bytes(&self) -> &Arc<[u8]> {
        self.blob.bytes()
    }

    /// The password it was opened with, if it needed one.
    pub fn password(&self) -> Option<&str> {
        self.blob.password()
    }

    pub fn pdf(&self) -> &LazyPdf {
        &self.pdf
    }

    /// The caps it's read under.
    pub fn limits(&self) -> &Limits {
        &self.limits
    }

    /// False when the reader rebuilt the cross-reference table: such a file is
    /// never appended to.
    pub fn base_sound(&self) -> bool {
        self.pdf.base_sound()
    }

    /// Whether PDFium can't read its bytes, as an engine found when it
    /// tried them ([`Source::refuse_base`]): its pages are then all drawn
    /// from realizations, none from its base engine (M10.5 slice 13).
    /// False until an engine has failed, and for the source's life after.
    pub fn base_refused(&self) -> bool {
        self.refused.load(Ordering::Relaxed)
    }

    /// Notes that PDFium refused its bytes.
    pub fn refuse_base(&self) {
        self.refused.store(true, Ordering::Relaxed);
    }

    pub fn xref(&self) -> &XrefFacts {
        self.pdf.xref()
    }

    /// How it's encrypted, for a save to write it encrypted the same way:
    /// its filters (`StmF`, `StrF`, `EFF`), its key, its `/Encrypt` as
    /// stored and its `/ID`. None when it isn't.
    pub fn crypt(&self) -> Option<&Arc<Crypt>> {
        self.crypt.as_ref()
    }

    pub fn object(&self, id: ObjectId) -> crate::pdf::Result<Arc<Object>> {
        self.pdf.object(id)
    }

    /// Where object `id` is in the bytes. None for an object stream's
    /// member.
    pub fn raw_span(&self, id: ObjectId) -> Option<Range<usize>> {
        self.pdf.raw_span(id)
    }

    /// [`raw_span`](Self::raw_span) of an object a writer may copy as it
    /// is: None too for a stream whose `/Length` is a reference, whose
    /// bytes name the object holding its length, which the object as read
    /// doesn't, for one whose data its `/Length` doesn't fit, and for an
    /// object without its `endobj`, whose copy would be as damaged.
    pub fn raw_span_whole(&self, id: ObjectId) -> Option<Range<usize>> {
        self.pdf.raw_span_whole(id)
    }

    pub fn page_count(&self) -> u32 {
        self.pages.len() as u32
    }

    /// Page `index`, in the order PDFium numbers them.
    pub fn page(&self, index: u32) -> Option<&PageFacts> {
        self.pages.get(index as usize)
    }

    /// Page `index` as [`PageObj`]: what the pages showing it are found
    /// by.
    pub fn page_obj(&self, index: u32) -> Option<PageObj> {
        let page = self.page(index)?;
        Some(PageObj {
            blob: self.id(),
            id: page.id,
        })
    }

    /// Every page, in that order.
    pub fn pages(&self) -> &[PageFacts] {
        &self.pages
    }

    /// Every page's object, in that order: how a reader that walks pages
    /// numbers them.
    pub fn page_ids(&self) -> impl ExactSizeIterator<Item = ObjectId> + Clone + '_ {
        self.pages.iter().map(|page| page.id)
    }

    /// Page `index`'s boxes and its own `/Rotate`; past the last page, a
    /// page's with no boxes, Letter.
    pub fn geom(&self, index: u32) -> Geom {
        self.page(index)
            .map_or_else(|| Geom::read(None, None, 0), |page| page.geom)
    }

    /// Page `index`'s size as shown.
    pub fn page_size(&self, index: u32) -> PageSize {
        self.geom(index).shown()
    }

    /// Page `index`'s content classified (§13): its pagination artifacts
    /// and who drew them, sheaf's blocks, its balance. Read once, its
    /// streams without keeping them; never at open. Past the last page, a
    /// page's with nothing on it.
    pub fn blocks(&self, index: u32) -> Result<Arc<PageBlocks>, ContentError> {
        let (Some(slot), Some(page)) = (self.blocks.get(index as usize), self.page(index)) else {
            return Ok(Arc::default());
        };
        if let Some(blocks) = slot.get() {
            return Ok(blocks.clone());
        }
        let blocks = PageBlocks::read(
            &self.pdf,
            &page.contents,
            page.resources.as_deref(),
            &self.limits,
            &self.forms,
        )
        .map_err(|fault| ContentError::Read { page: index, fault })?;
        Ok(slot.get_or_init(|| Arc::new(blocks)).clone())
    }

    /// Page `index`'s text, laid out ([`page_text()`]): what the
    /// file's own page draws, nothing of sheaf's on it. Its fonts are read
    /// with the source's own, which it keeps for its pages' text, so a font
    /// they share is read once whoever reads them, and never by another
    /// source's numbers; at most [`TEXT_FONTS`] are kept. Read each time
    /// it's asked for, its streams without keeping them. Past the last
    /// page, a page's with nothing on it.
    pub fn text_page(&self, index: u32) -> Result<TextPage, PageTextError> {
        let (contents, resources) = self.page(index).map_or((&[][..], None), |page| {
            (&page.contents[..], page.resources.as_deref())
        });
        let rotation = self.geom(index).rotate;
        let fonts = self.text_fonts().clone();
        let text = page_text(
            &self.pdf,
            contents,
            resources,
            rotation,
            &self.limits,
            &fonts,
        );
        // Past the bound, the next page starts with none: another reader
        // may have let them go already, and then they aren't these.
        if fonts.len() > TEXT_FONTS {
            let mut kept = self.text_fonts();
            if Arc::ptr_eq(&kept, &fonts) {
                *kept = Arc::default();
            }
        }
        text
    }

    fn text_fonts(&self) -> std::sync::MutexGuard<'_, Arc<Fonts>> {
        (self.text_fonts.lock()).unwrap_or_else(PoisonError::into_inner)
    }

    /// How many fonts it keeps for its pages' text.
    #[cfg(test)]
    pub(crate) fn text_fonts_kept(&self) -> usize {
        self.text_fonts().len()
    }

    /// Whether page `index`'s blocks have been read.
    #[cfg(test)]
    pub(crate) fn blocks_known(&self, index: u32) -> bool {
        self.blocks
            .get(index as usize)
            .is_some_and(|slot| slot.get().is_some())
    }

    /// Whether its pages may hold sheaf's blocks and the streams that
    /// isolate them (§11.4): its catalog says what sheaf's generators are
    /// (`/SHEF_Generators`). The markers of a file without them aren't
    /// read, so the pages of every other file are written as they were. A
    /// file sheaf saved with recognized text alone has none: a page of it
    /// that something is drawn on finds its blocks by reading them
    /// ([`blocks`](Self::blocks)).
    pub fn marked(&self) -> bool {
        *self
            .marked
            .get_or_init(|| (self.pdf.catalog()).is_ok_and(|c| c.has(GENERATORS.as_bytes())))
    }

    /// The streams of page `index`'s `/Contents` that sheaf marked, by
    /// their dictionaries alone, read once, never decompressed: its
    /// generators' blocks, its recognized text's, and the streams that
    /// isolate the page's own content. None on a page of a file that isn't
    /// [`marked`](Self::marked), or past the last page; a stream that
    /// can't be read is none.
    pub fn markers(&self, index: u32) -> Markers {
        static NONE: LazyLock<Markers> = LazyLock::new(|| Arc::from([]));
        let (Some(slot), Some(page)) = (self.markers.get(index as usize), self.page(index)) else {
            return NONE.clone();
        };
        if !self.marked() {
            return NONE.clone();
        }
        slot.get_or_init(|| {
            let read = |id: ObjectId| {
                let obj = self.pdf.object_unkept(id).ok()?;
                Marker::of(&obj.as_stream()?.dict)
            };
            let mut known = (self.stream_marks.lock()).unwrap_or_else(PoisonError::into_inner);
            (page.contents.iter())
                .filter_map(|&id| Some((id, (*known.entry(id).or_insert_with(|| read(id)))?)))
                .collect()
        })
        .clone()
    }

    /// The generators its catalog and blocks say sheaf drew on it (§3.5,
    /// [`crate::generate::read`]), read once; none for a file that isn't
    /// [`marked`](Self::marked). Each that can't be read whole is passed
    /// over, with a log line.
    pub fn generators(&self) -> &Arc<[Saved]> {
        (self.generators).get_or_init(|| crate::generate::read(self).into())
    }

    /// What its pages hold beside their content: sheaf's marks and other
    /// tools' comments and links, each with its object and an id, read
    /// once (see [`crate::open::FileAnnots`]).
    pub fn annots(&self) -> &Arc<FileAnnots> {
        self.annots_counting(&NoProgress)
    }

    /// [`annots`](Self::annots), with `p` counting the pages read: all at
    /// once when they were read before.
    pub(crate) fn annots_counting(&self, p: &dyn Progress) -> &Arc<FileAnnots> {
        if let Some(annots) = self.annots.get() {
            p.inc(u64::from(self.page_count()));
            return annots;
        }
        let annots = crate::open::annots::read(self, p);
        self.annots.get_or_init(|| Arc::new(annots))
    }

    /// Its bookmarks in pre-order, read once (see [`crate::open::outline`]):
    /// what pages inserted from it bring.
    pub fn outline(&self) -> &Arc<[FlatOutlineItem]> {
        (self.outline).get_or_init(|| crate::open::outline(self).into())
    }

    /// Whether it has a form, and whether that's XFA's, by PDFium's rules,
    /// read as it opened from its catalog and the form's dictionary alone:
    /// what's known of its form before [`form`](Self::form) reads it.
    pub fn form_kind(&self) -> FormKind {
        self.form_kind
    }

    /// Its form: the field tree, the widgets on its pages and what sheaf
    /// shows about it, read once (see [`crate::forms::read`]).
    pub fn form(&self) -> &Arc<FileForm> {
        self.form.get_or_init(|| Arc::new(crate::forms::read(self)))
    }

    /// The font a text field's `/DA` font name `name` draws it in: the one
    /// its form's `/DR /Font` gives that name, read through pdf-forms
    /// (`crate::forms::appearance::read_font`), or the standard 14 font the
    /// name falls back to where `/DR` has none. Read once a name, a failure
    /// too where it would fail the same again (a font that's locked, past
    /// a reader's cap, or decompresses past its cap), so the widgets of a
    /// font that fails are refused alike and it isn't read again; at most
    /// [`FIELD_FONTS`] names are kept. A read the source's I/O failed
    /// isn't kept (`keeps`): the next asks again.
    pub fn field_font(&self, name: &[u8]) -> FieldFontRead {
        let kept = |fonts: &HashMap<Vec<u8>, FieldFontRead>| fonts.get(name).cloned();
        let lock = || (self.field_fonts.lock()).unwrap_or_else(PoisonError::into_inner);
        if let Some(read) = kept(&lock()) {
            return read;
        }
        // Read outside the lock: another thread may read it too, and the
        // first kept is what both give.
        let read = crate::forms::appearance::read_font(self, name).map(Arc::new);
        if !keeps(&read) {
            return read;
        }
        let mut fonts = lock();
        if fonts.len() >= FIELD_FONTS && !fonts.contains_key(name) {
            return read;
        }
        fonts.entry(name.to_vec()).or_insert(read).clone()
    }

    /// Its signatures, what each allows after it, and Reader's usage
    /// rights, read once (see [`crate::forms::sigs`]).
    pub fn signatures(&self) -> &Arc<Signatures> {
        (self.signatures).get_or_init(|| Arc::new(crate::forms::sigs::read(self)))
    }

    /// Whether an earlier revision of it holds field values its latest one
    /// doesn't, as `sheaf form check` finds them
    /// ([`Finding::EarlierValues`](crate::forms::Finding::EarlierValues)):
    /// what an update of the file would leave readable beside the values it
    /// writes, so a save that changes the form rewrites it (M10 slice 9).
    /// Read once, at the first ask, never at open: a parse of its bytes,
    /// with its password, and of each earlier revision, of the last 256,
    /// until one holds any. A file of one revision is none, unparsed; one
    /// that can't be read, or a revision of it that can't, holds none.
    pub fn earlier_values(&self) -> bool {
        *(self.earlier_values).get_or_init(|| {
            crate::forms::check::holds_earlier_values(self.bytes(), self.password())
        })
    }

    /// What its XMP metadata claims it conforms to: PDF/A and PDF/UA.
    pub fn conformance(&self) -> anyhow::Result<Conformance> {
        if let Some(&claims) = self.conformance.get() {
            return Ok(claims);
        }
        let claims = conformance::read(&self.pdf, &self.limits)?;
        Ok(*self.conformance.get_or_init(|| claims))
    }
}
