//! A document's text (M10.5 §10.5, M18 slice 27): each page's characters as
//! it draws under the caller's inputs, read by the PDF family from the
//! document's own objects ([`Realizer::page_text`]), so the screen, the
//! file and the text agree, and no engine is opened or waited for. An
//! untouched page's are its source page's, whether or not an engine reads the
//! source; an edited, duplicated or cropped page's are what its
//! realization would draw, an unsaved header or recognized text where the
//! inputs draw them.
//!
//! A page's characters have their boxes in PageSpace (§5), and are kept by
//! the page's render key, the last [`CHARS_KEPT`] pages read: a page that
//! draws the same under the same inputs, in this state or another, its
//! duplicate too, is read once. Its key changes with anything it draws, so
//! an edit to it reads it again, and §10.5's cache of untouched pages by
//! source and index is this one: an untouched page's key is its base
//! page's. An untouched page's fonts are its source's, which keeps them
//! for its pages to share; an edited page's are read with it.
//!
//! **Where it's read.** [`TextService::chars`] reads on its caller's
//! thread, which may wait. [`Text::chars`] and [`Text::search`] don't
//! wait: they're answered by a thread the text starts when one of them is
//! first asked, the pages asked for first, and between them a search's (Find's,
//! Patterns'), a page a turn, in the document's order. A search keeps none
//! of what it reads. A page that doesn't read, or panics as it's read (a
//! malformed file), fails alone. The thread ends once the last clone of
//! its text is dropped, and what was asked of it is answered or no longer
//! waited for.

use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, mpsc};

use anyhow::{Context as _, Result};
use futures::channel::{mpsc as stream, oneshot};
use sheaf_doc::realize::{Realizer, ViewInputs};
use sheaf_doc::{
    DocState, PageChars, PageId, Query, RenderKey, Snapshot, TextHit, TextOpts, TextService,
};
use sheaf_util::guarded;

use crate::views::answered;

/// The pages whose characters a document's text keeps, the oldest read
/// let go first: a few screens' worth of the pages being read.
pub const CHARS_KEPT: usize = 64;

/// The pages a search reads between telling how far it has got.
const TOLD_EVERY: usize = 4;

/// One document's text. Cheap to clone; clones share what's kept, and the
/// thread that answers [`Text::chars`] and [`Text::search`].
#[derive(Clone)]
pub struct Text {
    reader: Reader,
    /// Where the thread is asked, once it's started; it ends when this is
    /// dropped.
    asks: Arc<Mutex<Option<mpsc::Sender<Ask>>>>,
}

/// What a search tells as it walks a document's pages ([`Text::search`]),
/// in their order.
#[derive(Debug)]
pub enum Found {
    /// The matches on the page at `position` in the state searched.
    Hits {
        position: usize,
        page: PageId,
        hits: Vec<TextHit>,
    },
    /// The pages at the first `n` positions are searched.
    Scanned(usize),
    /// Every page is searched.
    Done,
}

/// Pages' characters by render key, in the order they were read.
#[derive(Default)]
struct Kept {
    by: HashMap<RenderKey, Arc<PageChars>>,
    order: VecDeque<RenderKey>,
}

impl Kept {
    fn keep(&mut self, key: RenderKey, chars: Arc<PageChars>) {
        if self.by.insert(key, chars).is_some() {
            return;
        }
        self.order.push_back(key);
        while self.order.len() > CHARS_KEPT {
            if let Some(old) = self.order.pop_front() {
                self.by.remove(&old);
            }
        }
    }
}

/// What reads a document's pages, and what it has read.
#[derive(Clone)]
struct Reader {
    realizer: Arc<Realizer>,
    kept: Arc<Mutex<Kept>>,
    /// Pages whose reading panics: for the test of a page that does.
    #[cfg(test)]
    panics: Arc<Mutex<Vec<PageId>>>,
}

impl Reader {
    /// Page `page` of `st`'s characters under `inputs`, read now.
    fn read(&self, st: &DocState, page: PageId, inputs: &ViewInputs) -> Result<PageChars> {
        guarded("reading a page's text", || {
            #[cfg(test)]
            assert!(!lock(&self.panics).contains(&page), "a malformed page");
            let text = self.realizer.page_text(st, page, inputs)?;
            Ok(PageChars::from_text_page(&text))
        })
    }

    /// [`read`](Reader::read), or as it's kept; kept from now on.
    fn chars(&self, st: &DocState, page: PageId, inputs: &ViewInputs) -> Result<Arc<PageChars>> {
        let key = sheaf_doc::render_key(st, page, inputs);
        if let Some(chars) = key.and_then(|key| self.kept(key)) {
            return Ok(chars);
        }
        let chars = Arc::new(self.read(st, page, inputs)?);
        if let Some(key) = key {
            lock(&self.kept).keep(key, chars.clone());
        }
        Ok(chars)
    }

    /// The characters of a page that draws as `key` says, if they're kept.
    fn kept(&self, key: RenderKey) -> Option<Arc<PageChars>> {
        lock(&self.kept).by.get(&key).cloned()
    }
}

/// What the text's thread is asked.
enum Ask {
    Chars {
        st: DocState,
        page: PageId,
        inputs: ViewInputs,
        reply: oneshot::Sender<Result<Arc<PageChars>>>,
    },
    Search(Search),
}

/// A search under way: the state it walks, and the position it reads next.
struct Search {
    st: DocState,
    inputs: ViewInputs,
    q: Query,
    next: usize,
    tx: stream::UnboundedSender<Found>,
}

impl Search {
    /// Searches the next page, and tells what it found: whether there are
    /// more, and someone still listening. A page that doesn't read is
    /// passed over, logged.
    fn step(&mut self, reader: &Reader) -> bool {
        if self.tx.is_closed() {
            return false;
        }
        let (at, count) = (self.next, self.st.order().len());
        if let Some(page) = self.st.page_at(at) {
            let read = reader.read(&self.st, page, &self.inputs);
            match read.and_then(|chars| guarded("searching a page", || Ok(chars.find(&self.q)))) {
                Ok(hits) if hits.is_empty() => {}
                Ok(hits) => self.tell(Found::Hits {
                    position: at,
                    page,
                    hits,
                }),
                Err(e) => log::warn!("a search's page {at}: {e:#}"),
            }
        }
        self.next = (at + 1).min(count);
        let done = self.next == count;
        if done || self.next.is_multiple_of(TOLD_EVERY) {
            self.tell(Found::Scanned(self.next));
        }
        if done {
            self.tell(Found::Done);
        }
        !done
    }

    fn tell(&self, found: Found) {
        let _ = self.tx.unbounded_send(found);
    }
}

/// The text's thread: answers `asks` with what `reader` reads, each page
/// asked for before the next page of a search, and searches by turns, until
/// there's no one left to ask and nothing left to answer.
fn answer(reader: &Reader, asks: &mpsc::Receiver<Ask>) {
    let mut searches = VecDeque::new();
    loop {
        // Block only when there's no search to go on with.
        let asked = match searches.is_empty() {
            true => match asks.recv() {
                Ok(ask) => Some(ask),
                Err(_) => return,
            },
            false => asks.try_recv().ok(),
        };
        match asked {
            Some(Ask::Chars {
                st,
                page,
                inputs,
                reply,
            }) => {
                if !reply.is_canceled() {
                    let _ = reply.send(reader.chars(&st, page, &inputs));
                }
            }
            Some(Ask::Search(search)) => searches.push_back(search),
            None => {
                if let Some(mut search) = searches.pop_front()
                    && search.step(reader)
                {
                    searches.push_back(search);
                }
            }
        }
    }
}

impl Text {
    /// The text of the document `realizer` draws.
    pub fn new(realizer: Arc<Realizer>) -> Text {
        Text {
            reader: Reader {
                realizer,
                kept: Arc::default(),
                #[cfg(test)]
                panics: Arc::default(),
            },
            asks: Arc::default(),
        }
    }

    /// Page `page` of `st`'s characters as it draws under `inputs`: at
    /// once when they're kept, or once the text's thread has read them,
    /// which it doesn't when the receiver is dropped first. An error for a
    /// page `st` hasn't got, or one that doesn't read.
    pub fn chars(
        &self,
        st: &DocState,
        page: PageId,
        inputs: &ViewInputs,
    ) -> oneshot::Receiver<Result<Arc<PageChars>>> {
        if let Some(chars) = self.cached(st, page, inputs) {
            return answered(Ok(chars));
        }
        let (reply, rx) = oneshot::channel();
        let ask = Ask::Chars {
            st: st.clone(),
            page,
            inputs: inputs.clone(),
            reply,
        };
        match self.ask(ask) {
            Ok(()) => rx,
            Err(e) => answered(Err(e)),
        }
    }

    /// Page `page` of `st`'s characters as it draws under `inputs`, when
    /// they're kept: for a caller that can't wait, such as a paint.
    pub fn cached(
        &self,
        st: &DocState,
        page: PageId,
        inputs: &ViewInputs,
    ) -> Option<Arc<PageChars>> {
        (self.reader).kept(sheaf_doc::render_key(st, page, inputs)?)
    }

    /// Every match of `q` on `st`'s pages as they draw under `inputs`, page
    /// by page in `st`'s order, on the text's thread. The pages that match
    /// are told with their positions, and every few pages how far the
    /// search has got, until it's done. It holds `st` until then, or until
    /// the receiver is dropped, which ends it at its next page.
    pub fn search(
        &self,
        st: &DocState,
        q: Query,
        inputs: &ViewInputs,
    ) -> stream::UnboundedReceiver<Found> {
        let (tx, rx) = stream::unbounded();
        let search = Search {
            st: st.clone(),
            inputs: inputs.clone(),
            q,
            next: 0,
            tx,
        };
        if let Err(e) = self.ask(Ask::Search(search)) {
            log::error!("a search: {e:#}");
        }
        rx
    }

    /// Hands `ask` to the text's thread, started the first time.
    fn ask(&self, ask: Ask) -> Result<()> {
        let mut asks = lock(&self.asks);
        let tx = match &*asks {
            Some(tx) => tx,
            None => {
                let (tx, rx) = mpsc::channel();
                let reader = self.reader.clone();
                std::thread::Builder::new()
                    .name("sheaf-text".into())
                    .spawn(move || answer(&reader, &rx))
                    .context("starting the text thread")?;
                asks.insert(tx)
            }
        };
        tx.send(ask).ok().context("the text thread is gone")
    }
}

fn lock<T>(held: &Mutex<T>) -> MutexGuard<'_, T> {
    held.lock().unwrap_or_else(PoisonError::into_inner)
}

impl TextService for Text {
    /// Read on the caller's thread, or as it's kept.
    fn chars(&self, snap: &Snapshot, page: PageId, o: &TextOpts) -> Result<Arc<PageChars>> {
        self.reader.chars(&snap.state, page, &o.inputs)
    }
}

#[cfg(test)]
mod tests {
    use futures::StreamExt as _;
    use futures::executor::block_on;
    use sheaf_doc::store::BlobKind;
    use sheaf_doc::text_layer::fixture::pages_drawing;
    use sheaf_doc::{Document, Store};

    use super::*;

    /// A page whose reading panics, as a malformed file's may, fails
    /// alone: a search passes over it and finds the others' matches, the
    /// page asked for is an error that says so, on the text's thread and
    /// on its caller's, and what's asked after it is read. The thread,
    /// which nothing starts again, has gone on answering.
    #[test]
    fn a_page_that_panics_fails_alone() {
        let contents: Vec<Vec<u8>> = (0..4)
            .map(|i| format!("BT /F1 12 Tf 72 700 Td (word {i}) Tj ET").into_bytes())
            .collect();
        let contents: Vec<&[u8]> = contents.iter().map(Vec::as_slice).collect();
        let mut bytes = Vec::new();
        pages_drawing(&contents).save_to(&mut bytes).unwrap();
        let store = Store::new();
        let kind = BlobKind::file(std::path::Path::new("a.pdf"), None);
        let primary = store.open(bytes.into(), kind).unwrap();
        let policy = sheaf_doc::history::default_policy();
        let d = Document::new(store, primary, "a.pdf".into(), None, &[], policy);
        let ids: Vec<PageId> = (0..4).map(|i| d.page(i).unwrap()).collect();
        let (st, inputs) = (d.state(), ViewInputs::screen());

        let text = Text::new(Arc::new(Realizer::new()));
        *lock(&text.reader.panics) = vec![ids[1]];
        let q = Query::literal("word", false).unwrap();
        let told = block_on(text.search(st, q, &inputs).collect::<Vec<Found>>());
        let hit: Vec<usize> = (told.iter())
            .filter_map(|found| match found {
                Found::Hits { position, .. } => Some(*position),
                _ => None,
            })
            .collect();
        assert_eq!(hit, [0, 2, 3]);
        assert!(matches!(told.last(), Some(Found::Done)), "{told:?}");

        let asked = block_on(text.chars(st, ids[1], &inputs)).unwrap();
        let said = format!("{:#}", asked.unwrap_err());
        assert_eq!(said, "reading a page's text panicked: a malformed page");
        let opts = TextOpts {
            inputs: inputs.clone(),
        };
        let waited = TextService::chars(&text, &d.snapshot(), ids[1], &opts);
        assert!(format!("{:#}", waited.unwrap_err()).contains("panicked"));
        for &page in &[ids[2], ids[0]] {
            let read = block_on(text.chars(st, page, &inputs)).unwrap().unwrap();
            assert_eq!(read.words().len(), 2, "{page:?}");
        }
        // Mended, it reads: nothing was kept of the failure.
        lock(&text.reader.panics).clear();
        let read = block_on(text.chars(st, ids[1], &inputs)).unwrap().unwrap();
        assert_eq!(read.text(0, read.len()), "word 1");
    }
}
