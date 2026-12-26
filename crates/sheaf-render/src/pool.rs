//! One worker thread that owns every open document (M10.5 §10.3).
//!
//! An [`EnginePool`] owns the engines its requests ask for, each a file open
//! in the [`RenderEngine`] the pool was started with, under a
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
//!   is told when its engine's bytes are refused ([`is_refused`],
//!   [`Opener::on_refused`]), and a render that says where else its page
//!   is ([`Req::fallback`]) draws it from there instead.
//!
//! PDFium tells nothing of an engine's memory, so engines are weighed by
//! an estimate: [`OPEN_BYTES`], the bytes of the segments the engine alone
//! holds (a section, or a file of its own; not a source's bytes, which its
//! document holds), and [`PAGE_BYTES`] for each page it has loaded. The
//! figures are PDFium's, and the pure-Rust engine is weighed by them too.
//!
//! **Threads:** the worker keeps everything the pool holds. A render is
//! three parts: it is prepared (its engine found or opened) and finished
//! (what it loaded noted, the budgets settled) on the worker, and drawn in
//! between, touching nothing of the pool's.
//!
//! - **PDFium** draws one page at a time in the whole process, so the three
//!   run one after another on the worker, and the pool is that one thread.
//! - **The pure-Rust engine** draws on as many threads as ask it to (M18
//!   slice 28), so a batch's renders are drawn on threads of their own, at
//!   most [`DRAW_THREADS`] at once, handed out in the batch's order. Every
//!   draw is on one, a batch's only one too. They end with their batch, so
//!   an idle pool is one thread here as well. An engine closed while a draw
//!   uses it lives until that draw ends.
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
//! does, and the worker goes on serving every other. A draw that panicked
//! isn't finished: its page isn't noted and no budget settled for it.

use std::collections::{HashMap, HashSet};
use std::hash::Hash;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};

use anyhow::{Context as _, Result};
use futures::channel::oneshot;
use sheaf_edit::PageSize;
use sheaf_image::raster::{PixelFormat, Raster};
use sheaf_util::guarded;

use crate::{Draw, EngineDoc, Job, PageIndex, RenderEngine, RenderRequest, Rendered, is_refused};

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

/// The most draws a pool of the pure-Rust engine has in flight at once, on
/// a machine with as many cores.
pub const DRAW_THREADS: usize = 4;

/// What an engine opens: its segments, and the password they're read
/// with.
pub type Opened = (Vec<Arc<[u8]>>, Option<String>);

type Open = dyn Fn() -> Result<Opened> + Send + Sync;
type Alive = dyn Fn() -> bool + Send + Sync;
type Refused = dyn Fn() + Send + Sync;

/// How the pool opens an engine it hasn't got open, and tells when to
/// close it. `open` runs on the worker, and again whenever the engine has
/// been closed since; `alive` says whether what the engine shows is still
/// a document's; `refused`, when there's one, is told that the engine's
/// bytes were refused ([`Opener::on_refused`]).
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

    /// This opener, `refused` run on the worker when its engine's bytes are
    /// refused ([`is_refused`]): at the failed open, and at each
    /// request after that's told of it, so a document whose source another
    /// one's request found refused learns it too.
    pub fn on_refused(self, refused: impl Fn() + Send + Sync + 'static) -> Opener {
        Opener {
            refused: Some(Arc::new(refused)),
            ..self
        }
    }

    /// The error a request of this opener's engine fails with, it having
    /// failed to open for `why`; telling the opener first when it was
    /// refused.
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

/// Where else a render's page is, should its engine's bytes
/// be refused: an engine and the page's index there. Run on the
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
    /// `target`'s bytes are refused (sheaf-ops' `Views` gives a page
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
    engine: RenderEngine,
    tx: mpsc::Sender<Msg<K>>,
}

impl<K> Clone for EnginePool<K> {
    fn clone(&self) -> Self {
        EnginePool {
            engine: self.engine,
            tx: self.tx.clone(),
        }
    }
}

impl<K> EnginePool<K> {
    /// The engine every one of its documents is open in: what it was
    /// started with. Who draws beside the pool (an export, a print, a
    /// stamp's picture) or says which engine drew asks the pool it draws
    /// through, so a program has one answer.
    pub fn engine(&self) -> RenderEngine {
        self.engine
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
/// the engine's bytes were refused; otherwise it fails, for `e`.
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
/// many times it has opened one; its thread, as Linux numbers it; how many
/// draws it has in flight at once at most; and the most it has had.
struct Look<K> {
    engines: Vec<(K, Budget, usize)>,
    opened: usize,
    task: Option<u32>,
    width: usize,
    most_drawing: usize,
}

impl<K: Clone + Eq + Hash + Send + 'static> EnginePool<K> {
    /// Starts the worker of a pool whose engines are all `engine`'s.
    pub fn new(engine: RenderEngine) -> Result<Self> {
        let (tx, rx) = mpsc::channel();
        std::thread::Builder::new()
            .name("sheaf-render".into())
            .spawn(move || Worker::new(engine).run(rx))
            .context("spawning the render thread")?;
        Ok(EnginePool { engine, tx })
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
    /// told so when the engine refuses the file.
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

    /// How many draws it has in flight at once at most: one under PDFium,
    /// and up to [`DRAW_THREADS`] under the pure-Rust engine, one a core.
    pub fn width(&self) -> usize {
        self.look().width
    }

    /// The most draws it has had in flight at once, as the worker handed
    /// them out.
    pub fn most_drawing(&self) -> usize {
        self.look().most_drawing
    }

    fn look(&self) -> Look<K> {
        let (tx, rx) = mpsc::channel();
        self.send(Msg::Look(tx));
        rx.recv().unwrap_or(Look {
            engines: Vec::new(),
            opened: 0,
            task: None,
            width: 0,
            most_drawing: 0,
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
    /// Shared with the draws using it, so one closed under a draw lives
    /// until that draw ends.
    doc: Arc<EngineDoc>,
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

/// A render prepared: the document to draw from and what of it, and what
/// finishing it needs. It draws on any thread.
struct Drawing<K> {
    engine: K,
    budget: Budget,
    doc: Arc<EngineDoc>,
    page: PageIndex,
    size: PageSize,
    job: Job,
    draw: Draw,
    format: PixelFormat,
}

/// A render drawn, or its draw's failure, to finish on the worker. It holds
/// the document no longer.
struct Drawn<K> {
    engine: K,
    budget: Budget,
    request: RenderRequest,
    /// The picture, and whether its engine says it's approximate.
    raster: Result<(Raster, bool)>,
    render_time: Duration,
}

impl<K> Drawing<K> {
    fn draw(self) -> Drawn<K> {
        let t = Instant::now();
        let raster =
            (self.doc).draw_telling(self.page, self.size, self.job, self.format, self.draw);
        Drawn {
            engine: self.engine,
            budget: self.budget,
            request: RenderRequest {
                page: self.page,
                job: self.job,
            },
            raster,
            render_time: t.elapsed(),
        }
    }
}

struct Worker<K> {
    /// What every engine is opened in.
    engine: RenderEngine,
    /// The most draws in flight at once: 1 where they run on the worker.
    width: usize,
    /// The most there have been.
    most_drawing: usize,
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

impl<K: Clone + Eq + Hash + Send + 'static> Worker<K> {
    fn new(engine: RenderEngine) -> Worker<K> {
        let width = match engine {
            RenderEngine::Pdfium => 1,
            RenderEngine::Rust => {
                std::thread::available_parallelism().map_or(1, |n| n.get().min(DRAW_THREADS))
            }
        };
        Worker {
            engine,
            width,
            most_drawing: 0,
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
                        let opened = self.slot(&target).map(|_| ());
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
            // The viewer drops receivers for pages that scrolled out of
            // view; don't waste a draw on them. Asked as each render's turn
            // comes.
            let mut waiting = renders.into_iter().filter_map(|(req, mut replies)| {
                replies.retain(|reply| !reply.is_canceled());
                (!replies.is_empty()).then_some((req, replies))
            });
            match self.engine {
                RenderEngine::Pdfium => {
                    for (req, replies) in waiting {
                        answer(replies, guarded("a render", || self.render(req)));
                    }
                }
                RenderEngine::Rust => self.render_on_threads(&mut waiting),
            }
            for reply in looks {
                let _ = reply.send(self.look());
            }
        }
    }

    /// `target`'s engine, opened if it isn't, and noted as used by its
    /// budget; or why it didn't open, the first time it was asked for.
    fn slot(&mut self, target: &Target<K>) -> Result<&mut Slot> {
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
        let doc = guarded("opening the engine", || {
            EngineDoc::open_segments(self.engine, segments, password.as_deref())
        })?;
        Ok(Slot {
            doc: Arc::new(doc),
            alive: target.open.alive.clone(),
            base: target.open.base,
            budget: target.budget,
            used: self.tick,
            pages: HashSet::new(),
            held,
        })
    }

    /// Renders `req` here, on the worker, its three parts in turn.
    fn render(&mut self, req: Req<K>) -> Result<Rendered> {
        let drawing = self.prepare(req)?;
        self.most_drawing = self.most_drawing.max(1);
        self.finish(drawing.draw())
    }

    /// Renders what's `waiting`, in its order, each drawn on a thread of its
    /// own, at most `width` of them at once, and answers each as its draw
    /// ends. The worker prepares the next while a thread is free, before it
    /// finishes one that has ended. Every thread has ended when this returns.
    fn render_on_threads(&mut self, waiting: &mut dyn Iterator<Item = (Req<K>, Vec<Reply>)>) {
        std::thread::scope(|scope| {
            let (done, ended) = mpsc::channel();
            // The threads' numbers not in use, the lowest last.
            let mut free: Vec<usize> = (1..=self.width).rev().collect();
            let mut drawing = HashMap::new();
            loop {
                while !free.is_empty()
                    && let Some((req, replies)) = waiting.next()
                {
                    let prepared = match guarded("a render", || self.prepare(req)) {
                        Ok(prepared) => prepared,
                        Err(e) => {
                            answer(replies, Err(e));
                            continue;
                        }
                    };
                    let n = free.pop().expect("a thread is free");
                    let done = done.clone();
                    let started = std::thread::Builder::new()
                        .name(format!("sheaf-render-{n}"))
                        .spawn_scoped(scope, move || {
                            let drawn = guarded("a render", || Ok(prepared.draw()));
                            let _ = done.send((n, drawn));
                        });
                    match started {
                        Ok(thread) => {
                            drawing.insert(n, (thread, replies));
                            self.most_drawing = self.most_drawing.max(drawing.len());
                        }
                        Err(e) => {
                            free.push(n);
                            let e = anyhow::Error::new(e).context("starting a draw's thread");
                            answer(replies, Err(e));
                        }
                    }
                }
                if drawing.is_empty() {
                    break;
                }
                // The worker holds a sender too, so there's one to wait on.
                let Ok((n, drawn)) = ended.recv() else { break };
                let Some((thread, replies)) = drawing.remove(&n) else {
                    continue;
                };
                // Its panic, if any, is in `drawn`.
                let _ = thread.join();
                free.push(n);
                answer(
                    replies,
                    drawn.and_then(|drawn| guarded("a render", || self.finish(drawn))),
                );
            }
        });
    }

    /// `req`'s engine, opened if it isn't, or its fallback's, and what to
    /// draw of it.
    fn prepare(&mut self, mut req: Req<K>) -> Result<Drawing<K>> {
        let slot = match self.slot(&req.target) {
            Ok(slot) => slot,
            Err(e) => {
                (req.target, req.page) = fall_back(e, req.fallback.take())?;
                self.slot(&req.target)?
            }
        };
        Ok(Drawing {
            doc: slot.doc.clone(),
            engine: req.target.engine,
            budget: req.target.budget,
            page: req.page,
            size: req.size,
            job: req.job,
            draw: req.draw,
            format: req.format,
        })
    }

    /// Notes the page a draw loaded, if its engine is still open, and
    /// settles its budget; then what was drawn. Another draw's finish may
    /// have closed the engine meanwhile. (Opened again under its key since,
    /// it's noted a page it hasn't loaded: the weights are estimates.)
    fn finish(&mut self, drawn: Drawn<K>) -> Result<Rendered> {
        if let Some(slot) = self.engines.get_mut(&drawn.engine) {
            slot.pages.insert(drawn.request.page.0);
            self.settle(drawn.budget);
        }
        let (raster, approximated) = drawn.raster?;
        Ok(Rendered {
            request: drawn.request,
            raster,
            approximated,
            render_time: drawn.render_time,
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
            width: self.width,
            most_drawing: self.most_drawing,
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

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::sync::atomic::AtomicBool;
    use std::sync::{Condvar, Mutex};

    use futures::executor::block_on;
    use sheaf_doc::forms::fixture::{Form, row};
    use sheaf_doc::pdf::render::raster::{PageGeom, Pixmap, RenderOpts, RenderSummary, Viewport};
    use sheaf_doc::pdf::render::{BackendError, RenderedDoc};
    use sheaf_edit::Rotation;

    use super::*;

    /// An engine's document that runs its closure for each page it's asked
    /// to draw, and gives a clear picture.
    struct Told<F>(F);

    impl<F: Fn(usize) + Send + Sync> RenderedDoc for Told<F> {
        fn page_count(&self) -> usize {
            usize::MAX
        }

        fn page_geom(&self, _: usize) -> Result<PageGeom, BackendError> {
            Ok(PageGeom::default())
        }

        fn render_page(
            &self,
            page: usize,
            opts: &RenderOpts,
        ) -> Result<(Pixmap, RenderSummary), BackendError> {
            (self.0)(page);
            let Viewport::Tile { w, h, .. } = opts.viewport else {
                panic!("sheaf asks for tiles");
            };
            let pixmap = Pixmap::new(w, h, opts.format).map_err(BackendError::from)?;
            Ok((pixmap, RenderSummary::unreported()))
        }
    }

    impl Worker<u32> {
        /// Has engine `key` open on [`Told`].
        fn told(&mut self, key: u32, draws: impl Fn(usize) + Send + Sync + 'static) {
            let slot = Slot {
                doc: Arc::new(EngineDoc::of(self.engine, Box::new(Told(draws)))),
                alive: Arc::new(|| true),
                base: false,
                budget: Budget::Screen,
                used: 0,
                pages: HashSet::new(),
                held: 0,
            };
            self.engines.insert(key, slot);
        }
    }

    /// A render of engine `engine`'s page `page`, opened by `open`.
    fn render(engine: u32, page: u32, open: Opener) -> Req<u32> {
        Req {
            target: Target {
                engine,
                open,
                budget: Budget::Screen,
            },
            page: PageIndex(page),
            size: PageSize {
                width: 612.0,
                height: 792.0,
            },
            job: Job::Page {
                width: 60,
                rotation: Rotation::R0,
            },
            draw: Draw::ALL,
            format: PixelFormat::Rgba,
            priority: 0,
            fallback: None,
        }
    }

    /// An opener for engines [`Worker::told`] has open.
    fn open_already() -> Opener {
        Opener::overlay(|| anyhow::bail!("it was open"), || true)
    }

    /// `worker` run over `asked`, one batch of renders, on this thread:
    /// each one's answer, and what the worker held after.
    fn batch(
        worker: Worker<u32>,
        asked: impl IntoIterator<Item = Req<u32>>,
    ) -> (Vec<Result<Rendered>>, Look<u32>) {
        let (tx, rx) = mpsc::channel();
        let answers: Vec<_> = (asked.into_iter())
            .map(|req| {
                let (reply, answer) = oneshot::channel();
                tx.send(Msg::Render(req, reply)).unwrap();
                answer
            })
            .collect();
        let (reply, look) = mpsc::channel();
        tx.send(Msg::Look(reply)).unwrap();
        drop(tx);
        worker.run(rx);
        let answers = (answers.into_iter())
            .map(|answer| block_on(answer).expect("every render is answered"))
            .collect();
        (answers, look.recv().unwrap())
    }

    /// An engine closed between a render's prepare and its finish (its
    /// source gone, or another draw's finish past a budget) is drawn from
    /// all the same, and answers as it would have; it lets go of its bytes
    /// when the draw ends, and finishing leaves the pool as it is.
    #[test]
    fn an_engine_closed_mid_draw_still_answers() {
        for engine in RenderEngine::ALL {
            let mut form = Form::new(1);
            let field = form.text("name", 0, row(1));
            form.fill(field, "Ann");
            let bytes: Arc<[u8]> = form.bytes().into();
            let gone = Arc::new(AtomicBool::new(false));
            let opener = || {
                let (bytes, gone) = (Arc::downgrade(&bytes), gone.clone());
                Opener::overlay(
                    move || Ok((vec![bytes.upgrade().expect("the test's")], None)),
                    move || !gone.load(Ordering::SeqCst),
                )
            };
            let mut worker = Worker::new(engine);
            let want = worker.render(render(0, 0, opener())).unwrap().raster;
            assert_eq!(worker.engines[&0].pages.len(), 1);

            let drawing = worker.prepare(render(0, 0, opener())).unwrap();
            gone.store(true, Ordering::SeqCst);
            worker.sweep();
            assert!(worker.engines.is_empty(), "{engine}: it closed");
            assert!(Arc::strong_count(&bytes) > 1, "{engine}: the draw has it");
            let drawn = drawing.draw();
            assert_eq!(Arc::strong_count(&bytes), 1, "{engine}: the draw let go");
            let rendered = worker.finish(drawn).unwrap();
            assert!(rendered.raster.data == want.data, "{engine}: drawn alike");
            assert_eq!(rendered.request.page, PageIndex(0));
            assert!(worker.engines.is_empty(), "{engine}");
        }
    }

    /// A draw that panics answers its own request with why, and the rest of
    /// its batch is drawn, by its engine too; its page isn't noted.
    #[test]
    fn a_draw_that_panics_fails_alone_and_its_batch_goes_on() {
        for engine in RenderEngine::ALL {
            let mut worker = Worker::new(engine);
            worker.told(0, |page| assert_ne!(page, 1, "a malformed page"));
            let asked = (0..12).map(|page| render(0, page, open_already()));
            let (answers, look) = batch(worker, asked);
            for (page, answer) in answers.into_iter().enumerate() {
                match answer {
                    Ok(rendered) => {
                        assert_ne!(page, 1, "{engine}");
                        assert_eq!(rendered.request.page, PageIndex(page as u32));
                    }
                    Err(e) => {
                        assert_eq!(page, 1, "{engine}: {e:#}");
                        assert!(format!("{e:#}").contains("a malformed page"), "{e:#}");
                    }
                }
            }
            let weight = OPEN_BYTES + 11 * PAGE_BYTES;
            assert_eq!(look.engines, [(0, Budget::Screen, weight)], "{engine}");
        }
    }

    /// Under the pure-Rust engine `width` draws of a batch are under way at
    /// once, each on a thread named for it, and none on the worker's: each
    /// draw here waits until that many are. Under PDFium a batch is drawn on
    /// the worker's own thread.
    #[test]
    fn a_batch_is_drawn_on_threads_of_its_own_under_the_rust_engine_alone() {
        let named = || std::thread::current().name().map(str::to_string);
        for engine in RenderEngine::ALL {
            let mut worker = Worker::new(engine);
            let width = worker.width;
            let seen = Arc::new((Mutex::new(Vec::new()), Condvar::new()));
            let said = seen.clone();
            worker.told(0, move |_| {
                let (seen, changed) = &*said;
                let mut seen = seen.lock().unwrap();
                seen.push(named());
                changed.notify_all();
                let wait = Duration::from_secs(20);
                let (seen, late) = changed
                    .wait_timeout_while(seen, wait, |seen| seen.len() < width)
                    .unwrap();
                drop(seen);
                assert!(!late.timed_out(), "the draws take turns");
            });
            let asked = (0..width as u32).map(|page| render(0, page, open_already()));
            let (answers, look) = batch(worker, asked);
            for answer in answers {
                answer.unwrap();
            }
            assert_eq!((look.width, look.most_drawing), (width, width));
            let seen = seen.0.lock().unwrap();
            match engine {
                RenderEngine::Pdfium => assert_eq!(*seen, [named()]),
                RenderEngine::Rust => {
                    let want = (1..=width).map(|n| Some(format!("sheaf-render-{n}")));
                    assert_eq!(
                        seen.iter().cloned().collect::<BTreeSet<_>>(),
                        want.collect()
                    );
                }
            }
        }
    }
}
