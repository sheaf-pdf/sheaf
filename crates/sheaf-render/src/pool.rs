//! One worker thread for every engine (M10.5 §10.3).
//!
//! An [`EnginePool`] owns the engines its requests ask for, each under a
//! key its caller chooses (sheaf-ops' `Views` uses the realizer's
//! `EngineKey`). A request names its engine, how to open it ([`Opener`])
//! and whose budget it opens in ([`Budget`]); the worker opens an engine
//! when a request first needs it, outside PDFium's lock, and closes engines
//! by these rules:
//!
//! - **Pinned** engines, those serving what each pane and the thumbnail
//!   strip show ([`EnginePool::pin`]), are the screen's, and no budget
//!   closes them.
//! - **The screen's** group and patch engines are at most
//!   [`SCREEN_ENGINES`], pinned ones included, and all its engines, base
//!   engines too, weigh at most [`SCREEN_BYTES`]; past either, the least
//!   recently used unpinned engine closes first. A base engine is outside
//!   the count but not the bytes, and grows with every page it loads
//!   (slice 2: 91 MB on the synthetic 7k after previewing every page, 338
//!   MB on the heavy): once the screen's engines weigh more than the cap
//!   with no unpinned engine left to close, the heaviest base engine
//!   heavier than [`ENGINE_BYTES`] closes, pinned or not, and opens again
//!   at its next request, whoever's request took it past.
//! - **Background** requests (OCR, blank detection, Trim White, plugins'
//!   page scans) use any open engine, leaving the screen's order
//!   alone, and otherwise open one of their own, at most
//!   [`BACKGROUND_ENGINES`], so they never close one of the screen's to
//!   make room. Their group and patch engines weigh at most
//!   [`BACKGROUND_BYTES`]; their base engines grow into what the screen's
//!   engines leave of [`SCREEN_BYTES`], and past it the heaviest heavier
//!   than [`ENGINE_BYTES`] closes, so a walk over a 7k document opens its
//!   base engine again about as often as the screen's does (not every 400
//!   pages). A screen request for one of theirs makes it the screen's.
//! - **Liveness:** an engine whose [`Opener`] says its source is gone
//!   closes at the worker's next turn.
//! - **Failures:** an engine that doesn't open isn't tried again while its
//!   source lives: its requests fail with why it didn't. An open does what
//!   it did before (a key names what its engine opens), and a damaged
//!   file's repair takes tens of milliseconds a try. An opener that asks
//!   is told when PDFium refuses its engine's bytes ([`is_refused`],
//!   [`Opener::on_refused`]), and a render that says where else its page
//!   is ([`Req::fallback`]) draws it from there instead.
//!
//! PDFium tells nothing of an engine's memory, so engines are weighed by
//! an estimate: [`OPEN_BYTES`], the bytes of the segments the engine alone
//! holds (a section, or a file of its own; not a source's bytes, which its
//! document holds), and [`PAGE_BYTES`] for each page it has loaded.
//!
//! Requests keep the old worker's ways: lower priorities run first in a
//! batch (0 previews, 1 visible tiles, 2–3 prefetch, `u8::MAX` background);
//! renders of one page of one engine by one job, drawing and format in a
//! batch render once, and each is answered with the image, whoever asked
//! (the pool is the whole process's); a render whose receivers are all
//! dropped is skipped; and an engine asked only to open
//! ([`EnginePool::open`]) opens in the order it was asked, before the
//! batch's renders. A page's text is no engine's to read (sheaf-ops'
//! `Text`), nor is a document's kind of form (`Source::form_kind`). The
//! worker blocks on its channel, and ends when the last handle is dropped.
//!
//! **Panics:** an opener, a fallback or a render that panics (a malformed
//! file) fails its own request with why, as an engine that doesn't open
//! does, and the worker goes on serving every other.

use std::collections::{HashMap, HashSet};
use std::hash::Hash;
use std::panic::AssertUnwindSafe;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, mpsc};
use std::time::Instant;

use anyhow::{Context as _, Result, anyhow};
use futures::channel::oneshot;
use sheaf_edit::PageSize;
use sheaf_image::raster::PixelFormat;

use crate::pdfium::PdfiumEngine;
use crate::{Draw, Job, PageIndex, RenderRequest, Rendered, is_refused};

/// The screen's group and patch engines at most, pinned ones included:
/// two groups for each pane of a split window and two for the thumbnail
/// strip (slice 2's count).
pub const SCREEN_ENGINES: usize = 6;

/// What the screen's engines weigh at most, its base engines included:
/// [`SCREEN_ENGINES`] at slice 2's per-engine cap, [`ENGINE_BYTES`].
pub const SCREEN_BYTES: usize = 96 << 20;

/// Background consumers' own engines at most: one for each of two walks
/// taking turns (slice 2's rule).
pub const BACKGROUND_ENGINES: usize = 2;

/// What background consumers' own engines weigh at most:
/// [`BACKGROUND_ENGINES`] at the per-engine cap.
pub const BACKGROUND_BYTES: usize = 32 << 20;

/// Slice 2's per-engine cap, which a group's engine fits with every page
/// of its group loaded. A base engine is closed for the screen's bytes
/// only once it weighs more, so one just opened again isn't closed at once.
pub const ENGINE_BYTES: usize = 16 << 20;

/// What an engine weighs open, by estimate: slice 2's scoped group engines
/// measured 0.8, 3.6 and 1.2 MB before their pages (the synthetic, heavy
/// and scanned 7k's, from 8 and 128 pages loaded), the heavy's rounded up.
pub const OPEN_BYTES: usize = 4 << 20;

/// What each page an engine has loaded adds, by estimate: slice 2's
/// scoped engines grew 15, 50 and 74 KB a page (synthetic, heavy, scanned)
/// and its base engines 13 and 50 KB; the scanned's, rounded up. A group
/// of 128 then weighs 13.4 MB, inside [`ENGINE_BYTES`].
pub const PAGE_BYTES: usize = 75 << 10;

/// What an engine opens: its segments, and the password they're read
/// with.
pub type Opened = (Vec<Arc<[u8]>>, Option<String>);

type Open = dyn Fn() -> Result<Opened> + Send + Sync;
type Alive = dyn Fn() -> bool + Send + Sync;
type Refused = dyn Fn() + Send + Sync;

/// How the pool opens an engine it hasn't got open, and tells when to
/// close it. `open` runs on the worker, and again whenever the engine has
/// been closed since; `alive` says whether what the engine shows is still
/// a document's; `refused`, when there's one, is told that PDFium refused
/// the engine's bytes ([`Opener::on_refused`]).
#[derive(Clone)]
pub struct Opener {
    open: Arc<Open>,
    alive: Arc<Alive>,
    refused: Option<Arc<Refused>>,
    base: bool,
}

impl Opener {
    /// A source's own bytes: a base engine, outside the screen's count.
    pub fn base(
        open: impl Fn() -> Result<Opened> + Send + Sync + 'static,
        alive: impl Fn() -> bool + Send + Sync + 'static,
    ) -> Opener {
        Opener {
            open: Arc::new(open),
            alive: Arc::new(alive),
            refused: None,
            base: true,
        }
    }

    /// This opener, `refused` run on the worker when PDFium refuses its
    /// engine's bytes ([`is_refused`]): at the failed open, and at each
    /// request after that's told of it, so a document whose source another
    /// one's request found refused learns it too.
    pub fn on_refused(self, refused: impl Fn() + Send + Sync + 'static) -> Opener {
        Opener {
            refused: Some(Arc::new(refused)),
            ..self
        }
    }

    /// The error a request of this opener's engine fails with, it having
    /// failed to open for `why`; telling the opener first when PDFium
    /// refused it.
    fn unopened(&self, why: Arc<anyhow::Error>) -> anyhow::Error {
        if let Some(refused) = &self.refused
            && is_refused(&why)
        {
            refused();
        }
        Unopened(why).into()
    }

    /// An overlay: a group's, or a source's view patch.
    pub fn overlay(
        open: impl Fn() -> Result<Opened> + Send + Sync + 'static,
        alive: impl Fn() -> bool + Send + Sync + 'static,
    ) -> Opener {
        Opener {
            base: false,
            ..Opener::base(open, alive)
        }
    }
}

/// Whose engines a request may open, and close to make room.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Budget {
    /// The page view's and the thumbnail strip's, and dialogs' previews.
    Screen,
    /// Walks over a document's pages: OCR, blank detection, Trim White,
    /// plugins' scans.
    Background,
}

/// An engine to use: its key, how to open it, and whose budget it opens
/// in.
#[derive(Clone)]
pub struct Target<K> {
    pub engine: K,
    pub open: Opener,
    pub budget: Budget,
}

/// Where else a render's page is, should PDFium refuse its
/// engine's bytes: an engine and the page's index there. Run on the
/// worker, once.
pub type Fallback<K> = Box<dyn FnOnce() -> Result<(Target<K>, PageIndex)> + Send>;

/// A render of a page of an engine.
pub struct Req<K> {
    pub target: Target<K>,
    pub page: PageIndex,
    /// The page's size in points as it shows in its engine, its own
    /// `/Rotate` applied, by its caller's reading of it: what a
    /// [`Job::Page`] is sized by. The same page of the same engine has one
    /// size, and so has the page `fallback` finds.
    pub size: PageSize,
    pub job: Job,
    pub draw: Draw,
    pub format: PixelFormat,
    /// Lower runs sooner within a batch: 0 previews, 1 visible tiles, 2–3
    /// prefetch, `u8::MAX` background.
    pub priority: u8,
    /// Where the page renders from, by the same job and drawing, when
    /// PDFium refuses `target`'s bytes (sheaf-ops' `Views` gives a page
    /// viewed over its source's bytes its group's, a file of its own).
    pub fallback: Option<Fallback<K>>,
}

/// Who pins engines: a pane, the thumbnail strip. Each owner's pins
/// replace its last.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Owner(u64);

/// The pool's worker, and the engines it holds. Cheap to clone; the worker
/// ends when the last clone is dropped.
pub struct EnginePool<K> {
    tx: mpsc::Sender<Msg<K>>,
}

impl<K> Clone for EnginePool<K> {
    fn clone(&self) -> Self {
        EnginePool {
            tx: self.tx.clone(),
        }
    }
}

/// Why an engine didn't open, as its requests are told: its first
/// failure, kept.
#[derive(Debug)]
struct Unopened(Arc<anyhow::Error>);

impl std::fmt::Display for Unopened {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("the engine didn't open")
    }
}

impl std::error::Error for Unopened {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(&**self.0)
    }
}

/// One failure told to each of the requests a render answered: its
/// message and what it came of.
#[derive(Debug)]
struct Shared(Arc<anyhow::Error>);

impl std::fmt::Display for Shared {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl std::error::Error for Shared {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        self.0.source()
    }
}

/// `f`'s result, a panic in it an error saying `what` panicked: one
/// malformed file fails its own request, and the worker goes on.
pub fn guarded<T>(what: &str, f: impl FnOnce() -> Result<T>) -> Result<T> {
    std::panic::catch_unwind(AssertUnwindSafe(f)).unwrap_or_else(|panic| {
        let why = (panic.downcast_ref::<&str>().copied())
            .or_else(|| panic.downcast_ref::<String>().map(String::as_str))
            .unwrap_or("no message");
        Err(anyhow!("{what} panicked: {why}"))
    })
}

/// Answers each of `replies` with `done`: the image to each, or the
/// failure, shared when there's more than one.
fn answer(mut replies: Vec<Reply>, done: Result<Rendered>) {
    match done {
        Ok(rendered) => {
            let last = replies.pop();
            for reply in replies {
                let _ = reply.send(Ok(rendered.clone()));
            }
            if let Some(last) = last {
                let _ = last.send(Ok(rendered));
            }
        }
        Err(e) if replies.len() == 1 => {
            let _ = replies.remove(0).send(Err(e));
        }
        Err(e) => {
            let why = Arc::new(e);
            for reply in replies {
                let _ = reply.send(Err(Shared(why.clone()).into()));
            }
        }
    }
}

/// Where a render's answer goes.
type Reply = oneshot::Sender<Result<Rendered>>;

/// Where a render whose engine didn't open, for `e`, draws its page
/// instead: its fallback's engine and page, the fallback run once, when
/// PDFium refused the engine's bytes; otherwise it fails, for `e`.
fn fall_back<K>(e: anyhow::Error, fallback: Option<Fallback<K>>) -> Result<(Target<K>, PageIndex)> {
    let fallback = fallback.filter(|_| is_refused(&e)).ok_or(e)?;
    guarded("a fallback", fallback)
}

enum Msg<K> {
    Render(Req<K>, Reply),
    Open(Target<K>, oneshot::Sender<Result<()>>),
    Pin(Owner, Vec<K>),
    Look(mpsc::Sender<Look<K>>),
}

/// What the worker holds: each engine, its budget and its weight; how
/// many times it has opened one; and its thread, as Linux numbers it.
struct Look<K> {
    engines: Vec<(K, Budget, usize)>,
    opened: usize,
    task: Option<u32>,
}

impl<K: Clone + Eq + Hash + Send + 'static> EnginePool<K> {
    /// Starts the worker.
    pub fn new() -> Result<Self> {
        let (tx, rx) = mpsc::channel();
        std::thread::Builder::new()
            .name("sheaf-render".into())
            .spawn(move || Worker::new().run(rx))
            .context("spawning the render thread")?;
        Ok(EnginePool { tx })
    }

    /// A new owner of pins.
    pub fn owner(&self) -> Owner {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        Owner(NEXT.fetch_add(1, Ordering::Relaxed))
    }

    /// Pins `keys` for `owner`, in place of what it pinned before: the
    /// engines serving what it shows. No keys unpins.
    pub fn pin(&self, owner: Owner, keys: Vec<K>) {
        self.send(Msg::Pin(owner, keys));
    }

    /// Queues a render. Requests for the same render of the same page
    /// queued together share it. Dropping the receiver before the worker
    /// gets to it skips the render, unless another receiver waits for it.
    pub fn render(&self, req: Req<K>) -> oneshot::Receiver<Result<Rendered>> {
        let (tx, rx) = oneshot::channel();
        self.send(Msg::Render(req, tx));
        rx
    }

    /// Opens `target`'s engine, if it isn't open, drawing nothing: that it
    /// is, or why it didn't open. With no fallback: a document asks it of
    /// its file's base engine as it opens, ahead of its first page, and is
    /// told so when PDFium refuses the file.
    pub fn open(&self, target: Target<K>) -> oneshot::Receiver<Result<()>> {
        let (tx, rx) = oneshot::channel();
        self.send(Msg::Open(target, tx));
        rx
    }

    /// How many times the worker has opened an engine, one opened again
    /// counted again.
    pub fn opened(&self) -> usize {
        self.look().opened
    }

    /// The engines open.
    pub fn open_engines(&self) -> Vec<K> {
        self.look().engines.into_iter().map(|(k, _, _)| k).collect()
    }

    /// What the engines open in `budget` weigh, by the pool's estimate.
    pub fn weighed(&self, budget: Budget) -> usize {
        (self.look().engines.into_iter())
            .filter(|&(_, b, _)| b == budget)
            .map(|(_, _, bytes)| bytes)
            .sum()
    }

    /// The worker's thread as Linux numbers it, `/proc/self/task/<n>`;
    /// None elsewhere.
    pub fn worker_task(&self) -> Option<u32> {
        self.look().task
    }

    fn look(&self) -> Look<K> {
        let (tx, rx) = mpsc::channel();
        self.send(Msg::Look(tx));
        rx.recv().unwrap_or(Look {
            engines: Vec::new(),
            opened: 0,
            task: None,
        })
    }

    fn send(&self, msg: Msg<K>) {
        if self.tx.send(msg).is_err() {
            log::error!("render thread is gone");
        }
    }
}

/// An open engine.
struct Slot {
    engine: PdfiumEngine,
    alive: Arc<Alive>,
    base: bool,
    budget: Budget,
    /// The worker's turn it was last used by its budget.
    used: u64,
    /// The pages it has loaded.
    pages: HashSet<u32>,
    /// The bytes of the segments only it holds.
    held: usize,
}

impl Slot {
    /// What it weighs, by estimate.
    fn weight(&self) -> usize {
        OPEN_BYTES + self.held + self.pages.len() * PAGE_BYTES
    }
}

struct Worker<K> {
    engines: HashMap<K, Slot>,
    /// The engines that didn't open, why, and whether their source lives.
    failed: HashMap<K, (Arc<anyhow::Error>, Arc<Alive>)>,
    pins: HashMap<Owner, Vec<K>>,
    pinned: HashSet<K>,
    /// Counts uses, for the least recently used.
    tick: u64,
    /// Engines opened, one opened again counted again.
    opened: usize,
    task: Option<u32>,
}

impl<K: Clone + Eq + Hash> Worker<K> {
    fn new() -> Worker<K> {
        Worker {
            engines: HashMap::new(),
            failed: HashMap::new(),
            pins: HashMap::new(),
            pinned: HashSet::new(),
            tick: 0,
            opened: 0,
            task: task(),
        }
    }

    fn run(mut self, rx: mpsc::Receiver<Msg<K>>) {
        while let Ok(first) = rx.recv() {
            // Drain whatever else is queued so requests for the same render
            // (two views of one file, rapid flipping) render once.
            let mut batch = vec![first];
            batch.extend(rx.try_iter());
            self.sweep();
            let mut renders: Vec<(Req<K>, Vec<Reply>)> = Vec::new();
            let mut looks = Vec::new();
            for msg in batch {
                match msg {
                    Msg::Render(req, reply) => {
                        let same = |r: &Req<K>| {
                            (r.target.engine == req.target.engine && r.page == req.page)
                                && (r.job == req.job && r.draw == req.draw)
                                && r.format == req.format
                        };
                        match renders.iter_mut().find(|(r, _)| same(r)) {
                            // One render answers both, as soon as either
                            // asks, by the newest's opener.
                            Some((r, replies)) => {
                                let priority = r.priority.min(req.priority);
                                *r = Req { priority, ..req };
                                replies.push(reply);
                            }
                            None => renders.push((req, vec![reply])),
                        }
                    }
                    Msg::Open(target, reply) => {
                        let opened = self.engine(&target).map(|_| ());
                        if opened.is_ok() {
                            self.settle(target.budget);
                        }
                        let _ = reply.send(opened);
                    }
                    Msg::Pin(owner, keys) => self.pin(owner, keys),
                    Msg::Look(reply) => looks.push(reply),
                }
            }
            renders.sort_by_key(|(r, _)| r.priority);
            for (req, mut replies) in renders {
                // The viewer drops receivers for pages that scrolled out of
                // view; don't waste the worker on them.
                replies.retain(|reply| !reply.is_canceled());
                if replies.is_empty() {
                    continue;
                }
                answer(replies, guarded("a render", || self.render(req)));
            }
            for reply in looks {
                let _ = reply.send(self.look());
            }
        }
    }

    /// `target`'s engine, opened if it isn't, and noted as used by its
    /// budget; or why it didn't open, the first time it was asked for.
    fn engine(&mut self, target: &Target<K>) -> Result<&mut Slot> {
        self.tick += 1;
        if let Some((why, _)) = self.failed.get(&target.engine) {
            return Err(target.open.unopened(why.clone()));
        }
        if !self.engines.contains_key(&target.engine) {
            let slot = match self.open(target) {
                Ok(slot) => slot,
                Err(e) => {
                    let why = Arc::new(e);
                    let alive = target.open.alive.clone();
                    self.failed
                        .insert(target.engine.clone(), (why.clone(), alive));
                    return Err(target.open.unopened(why));
                }
            };
            self.engines.insert(target.engine.clone(), slot);
            self.opened += 1;
        }
        let pinned = self.pinned.contains(&target.engine);
        let slot = (self.engines.get_mut(&target.engine)).expect("an engine just opened");
        if target.budget == Budget::Screen || pinned {
            slot.budget = Budget::Screen;
        }
        // A background request on one of the screen's engines leaves the
        // screen's order as it was.
        if slot.budget == target.budget {
            slot.used = self.tick;
        }
        // The engine lives as long as its newest user's source.
        slot.alive = target.open.alive.clone();
        Ok(slot)
    }

    /// `target`'s engine opened.
    fn open(&self, target: &Target<K>) -> Result<Slot> {
        let (segments, password) = guarded("opening the engine", || (target.open.open)())?;
        let held = (segments.iter())
            .filter(|s| Arc::strong_count(s) == 1)
            .map(|s| s.len())
            .sum();
        let engine = guarded("opening the engine", || {
            PdfiumEngine::open_segments(segments, password.as_deref())
        })?;
        Ok(Slot {
            engine,
            alive: target.open.alive.clone(),
            base: target.open.base,
            budget: target.budget,
            used: self.tick,
            pages: HashSet::new(),
            held,
        })
    }

    fn render(&mut self, mut req: Req<K>) -> Result<Rendered> {
        let slot = match self.engine(&req.target) {
            Ok(slot) => slot,
            Err(e) => {
                (req.target, req.page) = fall_back(e, req.fallback.take())?;
                self.engine(&req.target)?
            }
        };
        let t = Instant::now();
        let raster = slot
            .engine
            .draw(req.page, req.size, req.job, req.format, req.draw);
        let render_time = t.elapsed();
        slot.pages.insert(req.page.0);
        self.settle(req.target.budget);
        Ok(Rendered {
            request: RenderRequest {
                page: req.page,
                job: req.job,
            },
            raster: raster?,
            render_time,
        })
    }

    /// Closes what's past `budget`'s caps after a request of its, the
    /// least recently used unpinned engine first, and then a base engine
    /// past its bound (the module's rules).
    fn settle(&mut self, budget: Budget) {
        match budget {
            Budget::Screen => {
                while self.count(budget) > SCREEN_ENGINES && self.close_lru(budget, false) {}
                while self.weight(budget, true) > SCREEN_BYTES && self.close_lru(budget, true) {}
            }
            Budget::Background => {
                while self.count(budget) > BACKGROUND_ENGINES && self.close_lru(budget, true) {}
                while self.weight(budget, false) > BACKGROUND_BYTES && self.close_lru(budget, false)
                {
                }
                // Its base engines, in what the screen's leave.
                let left = SCREEN_BYTES.saturating_sub(self.weight(Budget::Screen, true));
                while self.weight(budget, true) - self.weight(budget, false) > left
                    && self.close_heaviest_base(budget)
                {}
            }
        }
        while self.weight(Budget::Screen, true) > SCREEN_BYTES
            && self.close_heaviest_base(Budget::Screen)
        {}
    }

    /// The engines `budget` counts: the screen's group and patch engines,
    /// or every one of the background's.
    fn count(&self, budget: Budget) -> usize {
        (self.engines.values())
            .filter(|s| s.budget == budget && !(budget == Budget::Screen && s.base))
            .count()
    }

    /// What `budget`'s engines weigh, its base engines only with `bases`.
    fn weight(&self, budget: Budget, bases: bool) -> usize {
        (self.engines.values())
            .filter(|s| s.budget == budget && (bases || !s.base))
            .map(Slot::weight)
            .sum()
    }

    /// Closes `budget`'s least recently used unpinned engine, a base
    /// engine only when `bases`: whether there was one.
    fn close_lru(&mut self, budget: Budget, bases: bool) -> bool {
        let lru = (self.engines.iter())
            .filter(|(k, s)| s.budget == budget && !self.pinned.contains(*k))
            .filter(|(_, s)| bases || !s.base)
            .min_by_key(|(_, s)| s.used)
            .map(|(k, _)| k.clone());
        lru.is_some_and(|k| self.engines.remove(&k).is_some())
    }

    /// Closes `budget`'s heaviest base engine heavier than
    /// [`ENGINE_BYTES`], pinned or not: whether there was one.
    fn close_heaviest_base(&mut self, budget: Budget) -> bool {
        let heaviest = (self.engines.iter())
            .filter(|(_, s)| s.base && s.budget == budget)
            .filter(|(_, s)| s.weight() > ENGINE_BYTES)
            .max_by_key(|(_, s)| s.weight())
            .map(|(k, _)| k.clone());
        heaviest.is_some_and(|k| self.engines.remove(&k).is_some())
    }

    fn pin(&mut self, owner: Owner, keys: Vec<K>) {
        match keys.is_empty() {
            true => self.pins.remove(&owner),
            false => self.pins.insert(owner, keys),
        };
        self.pinned = self.pins.values().flatten().cloned().collect();
        for (k, slot) in &mut self.engines {
            if self.pinned.contains(k) {
                slot.budget = Budget::Screen;
            }
        }
        self.settle(Budget::Screen);
    }

    /// Closes the engines whose source is gone, and forgets those that
    /// didn't open.
    fn sweep(&mut self) {
        self.engines.retain(|_, s| (s.alive)());
        self.failed.retain(|_, (_, alive)| alive());
    }

    fn look(&self) -> Look<K> {
        Look {
            engines: (self.engines.iter())
                .map(|(k, s)| (k.clone(), s.budget, s.weight()))
                .collect(),
            opened: self.opened,
            task: self.task,
        }
    }
}

/// The calling thread as Linux numbers it.
#[cfg(target_os = "linux")]
fn task() -> Option<u32> {
    let link = std::fs::read_link("/proc/thread-self").ok()?;
    link.file_name()?.to_str()?.parse().ok()
}

#[cfg(not(target_os = "linux"))]
fn task() -> Option<u32> {
    None
}
