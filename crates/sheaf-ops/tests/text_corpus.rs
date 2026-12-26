//! A page's text from the PDF family (pdf-gfx's text page, M18 slice 27)
//! beside PDFium's, over every page of the files the content interpreter's
//! tiers read (`just tier-interp`: every form, the pool's sample, every
//! scan and the conformance suites' files that claim PDF/UA). What differs
//! is classed and counted, and every count is held exactly, by set, in
//! [`HELD`]: one that moves either way fails, so what a change to the
//! family's layout mends is written down with it, and so is what it
//! breaks. A panic is held by nothing: there is none.
//!
//! Both are read as sheaf reads them: PDFium's `\r` is dropped, and its
//! U+0002, a hyphen it takes a word over a line's end by, is `-`, as the
//! family has it. *Ink* is every character but whitespace; a character is
//! *drawn* if it has a box, else the engine added it.
//!
//! # A page's class
//!
//! The first that fits ([`Class`]):
//!
//! - `pdfium-unread`: PDFium doesn't open its file, or doesn't read it;
//! - `unread`: the family doesn't, counted by why (`unread:<why>`);
//! - `empty`: neither has a character of it;
//! - `same`: the same text;
//! - `line-ends`: the same but for whitespace at its lines' ends;
//! - `breaks`: the same words, its lines broken elsewhere, or its words
//!   apart by other whitespace;
//! - `spaces`: the same ink in the same order, in other words;
//! - `order`: the same ink, in another order;
//! - `chars`: other ink.
//!
//! # The counts
//!
//! Over the pages both read whose ink is the same in the same order (the
//! classes up to `spaces`), where each character of ink has its other:
//!
//! - `ink`: the characters set side by side;
//! - `space:pdfium-drawn`, `space:pdfium-generated`: a space between two
//!   characters only PDFium has, that the file draws, or that it adds;
//!   `space:family`: only the family has;
//! - `break:pdfium`, `break:family`: a line break between two characters
//!   where the other has nothing, but after a line-end hyphen;
//! - `hyphen:both`, `hyphen:pdfium`, `hyphen:family`: hyphens both, or one,
//!   take a word over a line's end by;
//! - `box:along`, `box:height`: characters whose boxes are over [`NEAR`]
//!   apart at a side along the line, or at none along it but one across
//!   it; `angle`: over a degree apart.
//!
//! On a page of `order` or `chars` none of these is counted, so one that
//! leaves those classes brings its own with it: `ink` says how many
//! characters they are of.
//!
//! Over every page both read, whatever their order: `ink:pdfium` and
//! `ink:family`, characters of ink one has more of than the other, and
//! `fffd:pdfium` and `fffd:family`, U+FFFD alike, apart from them.
//!
//! What sheaf makes of each ([`PageChars`], which finds its own lines),
//! over every page both read: `view:same`, the same text, `view:words`,
//! the same words, or `view:other`; and `view:upright`, pages that read
//! upright another way.
//!
//! And what the product decides by a page's text, over every page, one an
//! engine doesn't read having no text of it, each asked of the product's
//! own code and counted where the two answer otherwise:
//!
//! - `text:pdfium`, `text:family`: pages with any text at all
//!   ([`PageChars::text_len`] over 0) by one alone;
//! - `ocr:pdfium`, `ocr:family`: pages OCR passes over as having text
//!   already (`sheaf_ocr::job::HAS_TEXT_MIN_CHARS` of them) by one alone;
//! - `says:content-pdfium`, `says:content-family`: pages Find Blank Pages
//!   takes for content by their text (`sheaf_ops::blank::text_says`) by
//!   one alone; `says:blank-pdfium`, `says:blank-family`: pages that say
//!   they're left blank, alike.
//!
//! And of the family's text alone, over every page it reads: `rect:other`,
//! pages whose text in a rectangle that holds every character
//! (`TextPage::text_in_rect`, an export's text of what a page shows)
//! isn't the page's text.
//!
//! `files` and `pages` are what's read, and `file:` lines what doesn't
//! open: `file:pdfium` in PDFium alone (the family's table is sheaf's own,
//! so its pages are `unread:unopened`), `file:family` in sheaf alone,
//! `file:neither`; and `file:pages`, files of another number of pages,
//! whose pages past the fewer are `unread:no-page` or `pdfium-unread`.
//!
//! # Running it
//!
//! PDFium reads every file on one thread, in their paths' order, since
//! what it says of a character's box can turn on what the process read or
//! drew before; the family's pages are read beside it, a file a thread. So two
//! runs over the same code and library count and write the same.
//!
//! - `SHEAF_TEXT_DUMP=<file>` ([`DUMP`]) also writes a line a page: its
//!   path, number from 1, set, class, view, whose text it has, each side's
//!   characters (their number, and a checksum of each one's code point,
//!   box and angle), and its counts that aren't 0; and a line a file that
//!   doesn't open.
//! - `SHEAF_TEXT_ONLY=<corpus paths, comma-separated>` ([`ONLY`]) reads
//!   those alone, prints their lines, where each page first differs
//!   and the ink each side has more of, and holds nothing.
//! - `SHEAF_TEXT_WRITE_HELD=1` ([`WRITE_HELD`]) writes [`HELD`] from what
//!   a whole run counts.
//! - `SHEAF_TEXT_COMPARE=<a>,<b>` ([`COMPARE`]), for the other ignored
//!   test, are two runs' dumps: it lists the pages that got worse from `a`
//!   to `b`.
//!
//! ```sh
//! just tier-text
//! SHEAF_TEXT_DUMP=$PWD/target/text.tsv just tier-text
//! just text-compare target/before.tsv target/after.tsv
//! ```
//!
//! In release, about three minutes. It skips where there's no corpus (see
//! `sheaf_doc::forms::corpus`), and needs libpdfium
//! (`scripts/fetch-pdfium.sh`).

use std::collections::{BTreeMap, BTreeSet};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;
use std::sync::{Arc, Mutex, mpsc};
use std::time::Instant;

use sheaf_doc::content::interp::GfxError;
use sheaf_doc::content::{ContentFault, PageTextError};
use sheaf_doc::forms::corpus::Corpus;
use sheaf_doc::pdf::gfx::{Rect, TextPage};
use sheaf_doc::store::{BlobKind, Store};
use sheaf_doc::{Box2, PageChars};
use sheaf_ocr::job::HAS_TEXT_MIN_CHARS;
use sheaf_ops::blank::{Says, text_says};
use sheaf_render::PageIndex;
use sheaf_render::pdfium::PdfiumEngine;

/// How far apart, in points, a side of a character's box may be.
const NEAR: f32 = 1.0 / 16.0;

/// The counts, held: a line a count ([`COUNTS`]), a column a set
/// ([`SETS`]), after the lines of `#` that say what they are.
const HELD: &str = "tests/text_corpus_held.tsv";

/// Set, a whole run writes [`HELD`] from what it counts.
const WRITE_HELD: &str = "SHEAF_TEXT_WRITE_HELD";

/// Where a run's lines go, if anywhere: an absolute path.
const DUMP: &str = "SHEAF_TEXT_DUMP";

/// Corpus paths, comma-separated, to read alone.
const ONLY: &str = "SHEAF_TEXT_ONLY";

/// Two runs' dumps, comma apart, for [`text_compare`].
const COMPARE: &str = "SHEAF_TEXT_COMPARE";

/// The sets of files read, each file under the first that names it.
const SETS: [&str; 4] = ["forms", "pool sample", "scans", "PDF/UA"];

/// Every count there is, in [`HELD`]'s order.
const COUNTS: &[&str] = &[
    "files",
    "file:pdfium",
    "file:family",
    "file:neither",
    "file:pages",
    "pages",
    "class:same",
    "class:empty",
    "class:line-ends",
    "class:breaks",
    "class:spaces",
    "class:order",
    "class:chars",
    "class:unread",
    "class:pdfium-unread",
    "unread:unopened",
    "unread:no-page",
    "unread:stream",
    "unread:too-large",
    "unread:syntax",
    "unread:resources",
    "unread:content",
    "unread:form-stream",
    "unread:limit",
    "unread:budget",
    "unread:not-finite",
    "unread:unreadable",
    "unread:other",
    "view:same",
    "view:words",
    "view:other",
    "view:upright",
    "text:pdfium",
    "text:family",
    "ocr:pdfium",
    "ocr:family",
    "says:content-pdfium",
    "says:content-family",
    "says:blank-pdfium",
    "says:blank-family",
    "rect:other",
    "ink",
    "space:pdfium-drawn",
    "space:pdfium-generated",
    "space:family",
    "break:pdfium",
    "break:family",
    "hyphen:both",
    "hyphen:pdfium",
    "hyphen:family",
    "ink:pdfium",
    "ink:family",
    "fffd:pdfium",
    "fffd:family",
    "box:along",
    "box:height",
    "angle",
];

/// How a page's two texts compare: the file's doc says what each is. From
/// the best to the worst, as [`worse`] orders them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Class {
    Same,
    Empty,
    LineEnds,
    Breaks,
    Spaces,
    Order,
    Chars,
    Unread,
    PdfiumUnread,
}

impl Class {
    const ALL: [Class; 9] = [
        Class::Same,
        Class::Empty,
        Class::LineEnds,
        Class::Breaks,
        Class::Spaces,
        Class::Order,
        Class::Chars,
        Class::Unread,
        Class::PdfiumUnread,
    ];

    /// Its count's name.
    fn count(self) -> &'static str {
        match self {
            Class::Same => "class:same",
            Class::Empty => "class:empty",
            Class::LineEnds => "class:line-ends",
            Class::Breaks => "class:breaks",
            Class::Spaces => "class:spaces",
            Class::Order => "class:order",
            Class::Chars => "class:chars",
            Class::Unread => "class:unread",
            Class::PdfiumUnread => "class:pdfium-unread",
        }
    }
}

/// `name` of a count without what kind it is: `class:same`'s `same`.
fn word(name: &str) -> &str {
    name.split_once(':').map_or(name, |(_, word)| word)
}

type Counts = BTreeMap<&'static str, u64>;

fn add(counts: &mut Counts, name: &'static str, n: usize) {
    assert!(COUNTS.contains(&name), "{name} isn't one of COUNTS");
    *counts.entry(name).or_default() += n as u64;
}

/// A character of a page, as either engine gives it.
#[derive(Debug, Clone, Copy)]
struct Ch {
    ch: char,
    /// None for one the engine added.
    rect: Option<Box2>,
    /// Degrees counter-clockwise.
    angle: f32,
    /// The family takes a word over a line's end by it.
    soft: bool,
}

/// The hyphen PDFium takes a word over a line's end by.
const HYPHEN: char = '\u{2}';

impl Ch {
    /// The character, that hyphen read as one.
    fn read(self) -> char {
        if self.ch == HYPHEN { '-' } else { self.ch }
    }

    fn is_ink(self) -> bool {
        !self.ch.is_whitespace()
    }
}

/// Why the family doesn't read a page, as one of [`COUNTS`].
fn unread(e: &PageTextError) -> &'static str {
    let e = match e {
        PageTextError::Content(ContentFault::Stream { .. }) => return "unread:stream",
        PageTextError::Content(ContentFault::TooLarge(_)) => return "unread:too-large",
        PageTextError::Content(ContentFault::Syntax { .. }) => return "unread:syntax",
        PageTextError::Content(ContentFault::Resources(_)) => return "unread:resources",
        PageTextError::Gfx(e) => e,
    };
    match e {
        GfxError::Content { .. } => "unread:content",
        GfxError::FormStream { .. } => "unread:form-stream",
        GfxError::Limit(_) => "unread:limit",
        GfxError::Budget(_) => "unread:budget",
        GfxError::NotFinite => "unread:not-finite",
        GfxError::Unreadable(_) => "unread:unreadable",
        _ => "unread:other",
    }
}

/// A page as an engine reads it.
struct Side {
    chars: Vec<Ch>,
    /// What sheaf makes of it.
    page: PageChars,
    /// Whether its text in a rectangle that holds all of it is its text:
    /// the family's to answer.
    whole: bool,
}

/// What the product decides of a page by its text alone, as its own code
/// decides it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Decided {
    /// It has text at all.
    text: bool,
    /// OCR passes over it, as a page that has text already.
    ocr: bool,
    /// What Find Blank Pages takes its text to say.
    says: Says,
}

impl Decided {
    /// Of a page with no text, as one that isn't read is.
    const NOTHING: Decided = Decided {
        text: false,
        ocr: false,
        says: Says::Nothing,
    };
}

impl Side {
    /// From PDFium's characters.
    fn pdfium(chars: Vec<Ch>) -> Side {
        let page = PageChars::from_engine(chars.iter().map(|c| (c.ch, c.rect, c.angle)));
        let whole = true;
        Side { chars, page, whole }
    }

    /// What the product decides of it: OCR's check of its characters, as
    /// `Views` counts them for it, and Find Blank Pages' of its text, as
    /// `blank::find` reads it.
    fn decided(&self) -> Decided {
        let len = self.page.text_len();
        Decided {
            text: len > 0,
            ocr: len >= HAS_TEXT_MIN_CHARS,
            says: text_says(&self.page.text(0, self.page.len())),
        }
    }

    /// From the family's text page.
    fn family(text: &TextPage) -> Side {
        let chars = (text.chars().iter())
            .map(|c| {
                let b = c.quad.bounds();
                let [from, to, ..] = c.quad.0;
                let angle = (to.y - from.y).atan2(to.x - from.x).to_degrees();
                Ch {
                    ch: c.ch,
                    rect: (!c.generated).then_some(Box2 {
                        x: b.x0,
                        y: b.y0,
                        w: b.x1 - b.x0,
                        h: b.y1 - b.y0,
                    }),
                    angle: angle.rem_euclid(360.0),
                    soft: c.soft_hyphen,
                }
            })
            .collect();
        let page = PageChars::from_text_page(text);
        let everywhere = Rect::new(f32::MIN, f32::MIN, f32::MAX, f32::MAX);
        let whole = text.text_in_rect(everywhere) == text.text();
        Side { chars, page, whole }
    }

    /// Its text as the engine lays it out.
    fn text(&self) -> String {
        (self.chars.iter().map(|c| c.read()))
            .filter(|c| *c != '\r')
            .collect()
    }

    /// Its text as sheaf reads it.
    fn view(&self) -> String {
        let text = self.page.text(0, self.page.len());
        text.replace(HYPHEN, "-")
    }

    fn ink(&self) -> Vec<Ch> {
        self.chars.iter().copied().filter(|c| c.is_ink()).collect()
    }

    /// How many characters it has, and a checksum of what each is and
    /// where.
    fn sum(&self) -> String {
        let mut sum = sheaf_util::Checksum::new();
        for c in &self.chars {
            sum.write(&u32::from(c.ch).to_le_bytes());
            match c.rect {
                Some(r) => {
                    sum.write(&[1]);
                    for v in [r.x, r.y, r.w, r.h] {
                        sum.write(&v.to_bits().to_le_bytes());
                    }
                }
                None => sum.write(&[0]),
            }
            sum.write(&c.angle.to_bits().to_le_bytes());
        }
        format!("{}:{:032x}", self.chars.len(), sum.finish())
    }
}

/// What's between two characters of ink.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Sep {
    Nothing,
    Space,
    Break,
}

/// What's before each character of ink of `chars`, and whether any of it is
/// drawn.
fn seps(chars: &[Ch]) -> Vec<(Sep, bool)> {
    let mut out = Vec::new();
    let mut before = (Sep::Nothing, false);
    for c in chars {
        if c.is_ink() {
            out.push(std::mem::replace(&mut before, (Sep::Nothing, false)));
            continue;
        }
        let sep = match c.ch {
            '\n' | '\r' => Sep::Break,
            _ => Sep::Space,
        };
        before = (before.0.max(sep), before.1 || c.rect.is_some());
    }
    out
}

/// How a page's two texts compare.
struct Page {
    class: Class,
    /// Its counts, its class's and its view's among them.
    counts: Counts,
    /// The ink each side has more of, by character.
    more: [BTreeMap<char, u64>; 2],
}

impl Page {
    /// Which of its counts are of `kind` (`view:`), but [`UPRIGHT`]: `-`
    /// for none.
    fn of(&self, kind: &str) -> &'static str {
        (self.counts.keys())
            .find(|name| name.starts_with(kind) && **name != UPRIGHT)
            .map_or("-", |name| word(name))
    }
}

/// The count of pages that read upright another way.
const UPRIGHT: &str = "view:upright";

/// The class of two texts, by `theirs` and `ours`.
fn class(theirs: &Side, ours: &Side) -> Class {
    if theirs.chars.is_empty() && ours.chars.is_empty() {
        return Class::Empty;
    }
    let (their_text, our_text) = (theirs.text(), ours.text());
    if their_text == our_text {
        return Class::Same;
    }
    let ink = |side: &Side| -> Vec<char> { side.ink().iter().map(|c| c.read()).collect() };
    let (mut their_ink, mut our_ink) = (ink(theirs), ink(ours));
    if their_ink == our_ink {
        let trimmed = |text: &str| -> Vec<String> {
            text.lines().map(|l| l.trim_end().to_string()).collect()
        };
        if trimmed(&their_text) == trimmed(&our_text) {
            return Class::LineEnds;
        }
        if (their_text.split_whitespace()).eq(our_text.split_whitespace()) {
            return Class::Breaks;
        }
        return Class::Spaces;
    }
    their_ink.sort_unstable();
    our_ink.sort_unstable();
    if their_ink == our_ink {
        Class::Order
    } else {
        Class::Chars
    }
}

/// How the text PDFium reads of a page and the family's compare, None
/// where it's not read (the family's `Err` why, one of [`COUNTS`]).
fn compare(theirs: Option<&Side>, ours: Result<&Side, &'static str>) -> Page {
    let mut counts = Counts::new();
    let mut more = [BTreeMap::new(), BTreeMap::new()];
    add(&mut counts, "pages", 1);
    let decided = |side: Option<&Side>| side.map_or(Decided::NOTHING, Side::decided);
    let (pdfium, family) = (decided(theirs), decided(ours.ok()));
    let asked = [
        (pdfium.text, family.text, ["text:pdfium", "text:family"]),
        (pdfium.ocr, family.ocr, ["ocr:pdfium", "ocr:family"]),
        (
            pdfium.says == Says::Content,
            family.says == Says::Content,
            ["says:content-pdfium", "says:content-family"],
        ),
        (
            pdfium.says == Says::IntentionallyBlank,
            family.says == Says::IntentionallyBlank,
            ["says:blank-pdfium", "says:blank-family"],
        ),
    ];
    for (pdfium, family, [by_pdfium, by_family]) in asked {
        match (pdfium, family) {
            (true, false) => add(&mut counts, by_pdfium, 1),
            (false, true) => add(&mut counts, by_family, 1),
            _ => {}
        }
    }
    if ours.is_ok_and(|ours| !ours.whole) {
        add(&mut counts, "rect:other", 1);
    }
    let class = match (theirs, ours) {
        (None, _) => Class::PdfiumUnread,
        (_, Err(why)) => {
            add(&mut counts, why, 1);
            Class::Unread
        }
        (Some(theirs), Ok(ours)) => {
            let class = class(theirs, ours);
            if class <= Class::Spaces {
                beside(&mut counts, theirs, ours);
            }
            more = more_of(&mut counts, theirs, ours);
            let (their_view, our_view) = (theirs.view(), ours.view());
            let view = if their_view == our_view {
                "view:same"
            } else if (their_view.split_whitespace()).eq(our_view.split_whitespace()) {
                "view:words"
            } else {
                "view:other"
            };
            add(&mut counts, view, 1);
            if theirs.page.upright != ours.page.upright {
                add(&mut counts, UPRIGHT, 1);
            }
            class
        }
    };
    add(&mut counts, class.count(), 1);
    Page {
        class,
        counts,
        more,
    }
}

/// The counts of a page whose ink is the same in the same order: what's
/// between each two characters, and where each is.
fn beside(counts: &mut Counts, theirs: &Side, ours: &Side) {
    let (their_ink, our_ink) = (theirs.ink(), ours.ink());
    let (their_seps, our_seps) = (seps(&theirs.chars), seps(&ours.chars));
    let mut over = false;
    for (i, (t, o)) in their_ink.iter().zip(&our_ink).enumerate() {
        // What's before the page's first is between nothing.
        if i > 0 {
            let ((their_sep, drawn), (our_sep, _)) = (their_seps[i], our_seps[i]);
            match (their_sep, our_sep) {
                (Sep::Space, Sep::Nothing) if drawn => add(counts, "space:pdfium-drawn", 1),
                (Sep::Space, Sep::Nothing) => add(counts, "space:pdfium-generated", 1),
                (Sep::Nothing, Sep::Space) => add(counts, "space:family", 1),
                (Sep::Break, Sep::Nothing) if !over => add(counts, "break:pdfium", 1),
                (Sep::Nothing, Sep::Break) if !over => add(counts, "break:family", 1),
                _ => {}
            }
        }
        // PDFium's U+0002 where the family has it too is the file's own.
        let hyphens = (t.ch == HYPHEN && o.ch == '-', o.soft);
        match hyphens {
            (true, true) => add(counts, "hyphen:both", 1),
            (true, false) => add(counts, "hyphen:pdfium", 1),
            (false, true) => add(counts, "hyphen:family", 1),
            (false, false) => {}
        }
        over = hyphens.0 || hyphens.1;
        let (Some(their_box), Some(our_box)) = (t.rect, o.rect) else {
            continue;
        };
        // A side that isn't a number is near none.
        let near = |a: f32, b: f32| (a - b).abs() <= NEAR;
        let x = near(their_box.x, our_box.x) && near(their_box.right(), our_box.right());
        let y = near(their_box.y, our_box.y) && near(their_box.bottom(), our_box.bottom());
        let up_the_page = (t.angle / 90.0).round() as i32 % 2 == 1;
        let (along, across) = if up_the_page { (y, x) } else { (x, y) };
        if !along {
            add(counts, "box:along", 1);
        } else if !across {
            add(counts, "box:height", 1);
        }
        let turned = (t.angle - o.angle).abs();
        if turned.min(360.0 - turned) > 1.0 {
            add(counts, "angle", 1);
        }
    }
    add(counts, "ink", their_ink.len());
}

/// The ink each side has more of than the other, counted.
fn more_of(counts: &mut Counts, theirs: &Side, ours: &Side) -> [BTreeMap<char, u64>; 2] {
    let mut by_char: BTreeMap<char, i64> = BTreeMap::new();
    for (side, n) in [(theirs, 1), (ours, -1)] {
        for c in side.ink() {
            *by_char.entry(c.read()).or_default() += n;
        }
    }
    let mut more = [BTreeMap::new(), BTreeMap::new()];
    for (c, n) in by_char.into_iter().filter(|(_, n)| *n != 0) {
        let name = match (n > 0, c) {
            (true, '\u{fffd}') => "fffd:pdfium",
            (true, _) => "ink:pdfium",
            (false, '\u{fffd}') => "fffd:family",
            (false, _) => "ink:family",
        };
        add(counts, name, n.unsigned_abs() as usize);
        more[usize::from(n < 0)].insert(c, n.unsigned_abs());
    }
    more
}

/// The `n` characters of `more` there are most of, and how many of each.
fn most_of(more: &BTreeMap<char, u64>, n: usize) -> String {
    let mut most: Vec<(u64, char)> = more.iter().map(|(c, n)| (*n, *c)).collect();
    most.sort_unstable_by(|a, b| b.cmp(a));
    let most: Vec<String> = (most.iter().take(n))
        .map(|(n, c)| format!("{c:?} (U+{:04X}) {n}", u32::from(*c)))
        .collect();
    most.join(", ")
}

/// What one side reads where it first differs from the other, and that.
fn first_difference(theirs: &str, ours: &str) -> Option<String> {
    let (t, o): (Vec<char>, Vec<char>) = (theirs.chars().collect(), ours.chars().collect());
    let at = (t.iter().zip(&o))
        .position(|(t, o)| t != o)
        .or((t.len() != o.len()).then_some(t.len().min(o.len())))?;
    let around = |text: &[char]| -> String {
        text[at.saturating_sub(40)..text.len().min(at + 40)]
            .iter()
            .collect()
    };
    Some(format!(
        "at {at}: PDFium {:?}, the family {:?}",
        around(&t),
        around(&o)
    ))
}

/// Every file read, by path, and its set: tier-interp's (content_interp.rs's
/// `picks`), narrowed by [`ONLY`].
fn picks(corpus: &Corpus) -> BTreeMap<String, &'static str> {
    let list = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../bench/pool-sample.txt");
    let pool = std::fs::read_to_string(list).expect("bench/pool-sample.txt");
    let pool = pool.lines().map(str::trim).filter(|l| !l.is_empty());
    let [forms_set, pool_set, scans_set, ua_set] = SETS;
    let forms = (corpus.forms().unwrap().into_iter()).map(|e| (e.path, forms_set));
    let pool = pool.map(|path| (path.to_string(), pool_set));
    let scans = (corpus.scans().unwrap().into_iter()).map(|e| (e.path, scans_set));
    let ua = (corpus.conformance().unwrap().into_iter())
        .filter(|e| e.column("claims").contains("PDF/UA"))
        .map(|e| (e.path, ua_set));
    let mut picks = BTreeMap::new();
    for (path, set) in forms.chain(pool).chain(scans).chain(ua) {
        picks.entry(path).or_insert(set);
    }
    let Ok(only) = std::env::var(ONLY) else {
        return picks;
    };
    let named: BTreeSet<&str> = (only.split(',').map(str::trim))
        .filter(|p| !p.is_empty())
        .collect();
    assert!(!named.is_empty(), "{ONLY} is set but names no file");
    picks.retain(|path, _| named.contains(path.as_str()));
    assert_eq!(
        picks.len(),
        named.len(),
        "{ONLY} names a file the tier doesn't read: {only}"
    );
    picks
}

/// A file PDFium has read: its bytes, and each page's characters (None
/// where PDFium doesn't read it), or why it doesn't open it.
struct Read {
    index: usize,
    bytes: Arc<[u8]>,
    theirs: Result<Vec<Option<Vec<Ch>>>, String>,
}

/// Every page of `bytes` as PDFium reads it.
fn pdfium_pages(bytes: Arc<[u8]>) -> Result<Vec<Option<Vec<Ch>>>, String> {
    let engine = PdfiumEngine::open_bytes(bytes, None).map_err(|e| format!("{e:#}"))?;
    let pages = (0..engine.page_count()).map(|i| {
        let chars = engine.page_chars(PageIndex(i)).ok()?;
        let read = chars.into_iter().map(|c| Ch {
            ch: c.ch,
            rect: c.rect,
            angle: c.angle,
            soft: false,
        });
        Some(read.collect())
    });
    Ok(pages.collect())
}

/// What a file came to.
#[derive(Default)]
struct File {
    counts: Counts,
    more: [BTreeMap<char, u64>; 2],
    /// Its dump's lines.
    lines: Vec<String>,
    /// Where each page first differs, and the ink each side has more of, for
    /// a narrowed run.
    differences: Vec<String>,
    panics: Vec<String>,
}

impl File {
    fn merge(&mut self, page: &Page) {
        for (name, n) in &page.counts {
            *self.counts.entry(name).or_default() += n;
        }
        for (all, more) in self.more.iter_mut().zip(&page.more) {
            for (c, n) in more {
                *all.entry(*c).or_default() += n;
            }
        }
    }
}

/// What `panic` said.
fn said(panic: Box<dyn std::any::Any + Send>) -> String {
    (panic.downcast_ref::<&str>().map(|s| s.to_string()))
        .or_else(|| panic.downcast_ref::<String>().cloned())
        .unwrap_or_else(|| "a panic".into())
}

/// The file at `path`, of `set`, as the family reads it beside `read`,
/// PDFium's reading.
fn file(path: &str, set: &str, read: Read) -> File {
    let mut out = File::default();
    add(&mut out.counts, "files", 1);
    let kind = BlobKind::file(Path::new(path), None);
    let opened = catch_unwind(AssertUnwindSafe(|| Store::new().open(read.bytes, kind)));
    let src = match opened {
        Ok(Ok(src)) => Ok(src),
        Ok(Err(e)) => Err(format!("{e:#}")),
        Err(panic) => {
            let said = said(panic);
            out.panics.push(format!("{path}: opening it: {said}"));
            Err(said)
        }
    };
    let one_line = |said: &str| said.replace(['\n', '\t'], " ");
    let unopened = match (&read.theirs, &src) {
        (Ok(_), Ok(_)) => None,
        (Ok(_), Err(e)) => Some(("file:pdfium", format!("sheaf: {}", one_line(e)))),
        (Err(e), Ok(_)) => Some(("file:family", format!("PDFium: {}", one_line(e)))),
        (Err(e), Err(ours)) => Some((
            "file:neither",
            format!("PDFium: {}; sheaf: {}", one_line(e), one_line(ours)),
        )),
    };
    if let Some((name, why)) = unopened {
        add(&mut out.counts, name, 1);
        out.lines
            .push(format!("{path}\t-\t{set}\topens:{}\t{why}", word(name)));
    }
    let their_pages = read.theirs.as_ref().map(Vec::len).ok();
    let our_pages = src.as_ref().map(|src| src.page_count() as usize).ok();
    if let (Some(theirs), Some(ours)) = (their_pages, our_pages)
        && theirs != ours
    {
        add(&mut out.counts, "file:pages", 1);
        out.lines.push(format!(
            "{path}\t-\t{set}\tpages\tPDFium: {theirs}; sheaf: {ours}"
        ));
    }
    let mut theirs = read.theirs.unwrap_or_default().into_iter();
    for i in 0..their_pages.max(our_pages).unwrap_or(0) {
        let theirs = theirs.next().flatten().map(Side::pdfium);
        let compared = catch_unwind(AssertUnwindSafe(|| {
            let ours = match &src {
                Err(_) => Err("unread:unopened"),
                Ok(_) if Some(i) >= our_pages => Err("unread:no-page"),
                Ok(src) => (src.text_page(i as u32))
                    .map(|text| Side::family(&text))
                    .map_err(|e| unread(&e)),
            };
            let page = compare(theirs.as_ref(), ours.as_ref().map_err(|why| *why));
            (ours, page)
        }));
        let (ours, page) = match compared {
            Ok(compared) => compared,
            Err(panic) => {
                let said = said(panic);
                out.panics.push(format!("{path} page {}: {said}", i + 1));
                continue;
            }
        };
        let ours = ours.ok();
        let has = |side: &Option<Side>| side.as_ref().is_some_and(|s| s.page.text_len() > 0);
        let text = match (has(&theirs), has(&ours)) {
            (true, true) => "both",
            (true, false) => "pdfium",
            (false, true) => "family",
            (false, false) => "none",
        };
        let sum = |side: &Option<Side>| side.as_ref().map_or("-".to_string(), Side::sum);
        let mut line = format!(
            "{path}\t{}\t{set}\t{}\t{}\t{text}\t{}\t{}",
            i + 1,
            word(page.class.count()),
            page.of("view:"),
            sum(&theirs),
            sum(&ours)
        );
        // The rest of its counts: what no column has said.
        let told = |name: &str| {
            let kinds = ["class:", "view:", "text:"];
            name == "pages" || (name != UPRIGHT && kinds.iter().any(|k| name.starts_with(k)))
        };
        for name in COUNTS.iter().filter(|name| !told(name)) {
            if let Some(n) = page.counts.get(name).filter(|n| **n > 0) {
                line += &format!("\t{name}={n}");
            }
        }
        out.lines.push(line);
        if let (Some(theirs), Some(ours)) = (&theirs, &ours) {
            let texts = [
                ("text", theirs.text(), ours.text()),
                ("as sheaf reads it", theirs.view(), ours.view()),
            ];
            for (what, theirs, ours) in texts {
                if let Some(d) = first_difference(&theirs, &ours) {
                    let at = format!("{path} page {}, {what}, {d}", i + 1);
                    out.differences.push(at);
                }
            }
            for (side, more) in ["PDFium", "the family"].iter().zip(&page.more) {
                if !more.is_empty() {
                    let most = most_of(more, 12);
                    let at = format!("{path} page {}, ink {side} has more of: {most}", i + 1);
                    out.differences.push(at);
                }
            }
        }
        out.merge(&page);
    }
    out
}

/// Every file of `picks`, in their order: PDFium's reading on this thread,
/// one after another, the family's a file a thread.
fn read_all(corpus: &Corpus, picks: &BTreeMap<String, &'static str>) -> Vec<File> {
    let files: Vec<(&str, &str)> = picks.iter().map(|(p, set)| (p.as_str(), *set)).collect();
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get().min(16));
    // As many files wait, read by PDFium, as are being read.
    let (send, receive) = mpsc::sync_channel::<Read>(threads);
    let receive = Mutex::new(receive);
    let out = Mutex::new(BTreeMap::new());
    std::thread::scope(|s| {
        for _ in 0..threads {
            s.spawn(|| {
                loop {
                    let next = receive.lock().unwrap().recv();
                    let Ok(read) = next else { break };
                    let index = read.index;
                    let (path, set) = files[index];
                    let file = file(path, set, read);
                    out.lock().unwrap().insert(index, file);
                }
            });
        }
        for (index, (path, _)) in files.iter().enumerate() {
            let bytes: Arc<[u8]> = std::fs::read(corpus.root.join(path))
                .unwrap_or_else(|e| panic!("{path}: {e}"))
                .into();
            let theirs = pdfium_pages(bytes.clone());
            let read = Read {
                index,
                bytes,
                theirs,
            };
            send.send(read).expect("the threads read on");
        }
        drop(send);
    });
    let out = out.into_inner().unwrap();
    assert_eq!(out.len(), files.len(), "every file is read");
    out.into_values().collect()
}

/// The counts by set, a line a count and a column a set.
fn table(counts: &BTreeMap<&str, Counts>) -> String {
    let mut out = format!("count\t{}\n", SETS.join("\t"));
    for name in COUNTS {
        let n = SETS.map(|set| {
            let n = counts.get(set).and_then(|c| c.get(name)).copied();
            n.unwrap_or(0).to_string()
        });
        out += &format!("{name}\t{}\n", n.join("\t"));
    }
    out
}

/// The lines of `held` that aren't its comment.
fn uncommented(held: &str) -> impl Iterator<Item = &str> {
    held.lines().filter(|l| !l.starts_with('#'))
}

/// Each line of `now`, a [`table`], that isn't `held`'s, and each of
/// `held`'s that is no more.
fn moved(held: &str, now: &str) -> Vec<String> {
    let rows = |text: &str| -> BTreeMap<String, String> {
        (uncommented(text).filter_map(|l| l.split_once('\t')))
            .map(|(name, n)| (name.to_string(), n.to_string()))
            .collect()
    };
    let (held, now) = (rows(held), rows(now));
    let names: BTreeSet<&String> = held.keys().chain(now.keys()).collect();
    (names.into_iter())
        .filter(|name| held.get(*name) != now.get(*name))
        .map(|name| {
            let of = |rows: &BTreeMap<String, String>| {
                rows.get(name)
                    .map_or("nothing".into(), |n| n.replace('\t', " "))
            };
            format!("{name}: {}, held {}", of(&now), of(&held))
        })
        .collect()
}

/// The text of every page the tier reads, from the family beside PDFium's:
/// each difference in a class whose count [`HELD`] holds, by set, and no
/// panic.
#[test]
#[ignore = "corpus tier: just tier-text"]
fn every_page_s_text_beside_pdfium_s() {
    let Some(corpus) = Corpus::or_skip() else {
        return;
    };
    let narrowed = std::env::var_os(ONLY).is_some();
    let write_held = std::env::var_os(WRITE_HELD).is_some();
    assert!(!(narrowed && write_held), "{WRITE_HELD} with {ONLY}");
    let dump = std::env::var_os(DUMP);
    if let Some(dump) = &dump {
        let whole = Path::new(dump).is_absolute();
        assert!(whole, "{DUMP}={} isn't an absolute path", dump.display());
    }
    let picks = picks(&corpus);
    let started = Instant::now();
    let files = read_all(&corpus, &picks);
    eprintln!(
        "tier-text: {} files in {:.0} s",
        files.len(),
        started.elapsed().as_secs_f64()
    );

    let mut counts: BTreeMap<&str, Counts> = BTreeMap::new();
    let mut more = [BTreeMap::new(), BTreeMap::new()];
    for (set, file) in picks.values().zip(&files) {
        let of_set = counts.entry(set).or_default();
        for (name, n) in &file.counts {
            *of_set.entry(name).or_default() += n;
        }
        for (all, more) in more.iter_mut().zip(&file.more) {
            for (c, n) in more {
                *all.entry(*c).or_default() += n;
            }
        }
    }
    if let Some(dump) = &dump {
        let lines = files.iter().flat_map(|f| &f.lines);
        let text: String = lines.map(|l| format!("{l}\n")).collect();
        std::fs::write(dump, text).unwrap_or_else(|e| panic!("{}: {e}", dump.display()));
    }
    if narrowed {
        for file in &files {
            for line in file.lines.iter().chain(&file.differences) {
                eprintln!("tier-text: {line}");
            }
        }
    }
    for (side, more) in ["PDFium", "the family"].iter().zip(&more) {
        let most = most_of(more, 30);
        eprintln!("tier-text: ink {side} has more of, the most of it: {most}");
    }
    eprintln!(
        "tier-text: {:<24}{:>12}  {}",
        "count",
        "all",
        SETS.join(", ")
    );
    for name in COUNTS {
        let n = SETS.map(|set| {
            let n = counts.get(set).and_then(|c| c.get(name));
            n.copied().unwrap_or(0)
        });
        let all: u64 = n.iter().sum();
        eprintln!("tier-text: {name:<24}{all:>12}  {n:?}");
    }

    let panics: Vec<&String> = files.iter().flat_map(|f| &f.panics).collect();
    assert!(panics.is_empty(), "panics: {panics:#?}");
    if narrowed {
        eprintln!("tier-text: narrowed by {ONLY}: its counts are printed, not held");
        return;
    }
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(HELD);
    let held = std::fs::read_to_string(&path).expect("the counts held");
    let now = table(&counts);
    if write_held {
        let comment = held.lines().take_while(|l| l.starts_with('#'));
        let comment: String = comment.map(|l| format!("{l}\n")).collect();
        std::fs::write(&path, comment + &now).expect("writing the counts");
        eprintln!("tier-text: {HELD} written");
        return;
    }
    let moved = moved(&held, &now);
    assert!(
        moved.is_empty(),
        "counts moved ({}):\n{}",
        SETS.join(", "),
        moved.join("\n")
    );
}

/// A page of a dump: its class, view, and whose text it has.
type Dumped<'a> = (Class, &'a str, &'a str);

/// A dump's pages, by file and number. A file's own line is none.
fn dumped(dump: &str) -> BTreeMap<(&str, u32), Dumped<'_>> {
    (dump.lines())
        .filter_map(|line| {
            let columns: Vec<&str> = line.split('\t').collect();
            let [path, page, _, class, rest @ ..] = &columns[..] else {
                panic!("not a line of a dump: {line:?}");
            };
            if *page == "-" {
                return None;
            }
            let [view, text, ..] = rest else {
                panic!("not a page's line of a dump: {line:?}");
            };
            let page: u32 = page.parse().expect("a page's number");
            let class = (Class::ALL.into_iter())
                .find(|c| word(c.count()) == *class)
                .unwrap_or_else(|| panic!("{class} is no class: {line:?}"));
            Some(((*path, page), (class, *view, *text)))
        })
        .collect()
}

/// The pages both dumps have that got worse from `before` to `after`, a
/// line each, what did said: a worse class; the same words as sheaf reads
/// it, and now others; or text by both, and now by PDFium alone. And how
/// many pages each has that the other hasn't.
fn worse(before: &str, after: &str) -> (Vec<String>, [usize; 2]) {
    let (before, after) = (dumped(before), dumped(after));
    let alone = |a: &BTreeMap<_, _>, b: &BTreeMap<_, _>| {
        a.keys().filter(|page| !b.contains_key(*page)).count()
    };
    let lines = (before.iter()).filter_map(|(page, a)| {
        let b = after.get(page)?;
        let mut said = Vec::new();
        if b.0 > a.0 {
            let [a, b] = [a.0, b.0].map(|class| word(class.count()));
            said.push(format!("class {a} > {b}"));
        }
        if b.1 == "other" && matches!(a.1, "same" | "words") {
            said.push(format!("view {} > {}", a.1, b.1));
        }
        if (a.2, b.2) == ("both", "pdfium") {
            said.push(format!("text {} > {}", a.2, b.2));
        }
        (!said.is_empty()).then(|| format!("{}\t{}\t{}", page.0, page.1, said.join("\t")))
    });
    (
        lines.collect(),
        [alone(&before, &after), alone(&after, &before)],
    )
}

/// The pages that got worse between two runs' dumps ([`COMPARE`]), each
/// after `worse` and a tab, which `just text-compare` cuts off.
#[test]
#[ignore = "lists what got worse between two dumps: just text-compare"]
fn text_compare() {
    let named = std::env::var(COMPARE).unwrap_or_else(|_| panic!("{COMPARE} isn't set"));
    let (a, b) = (named.split_once(',')).unwrap_or_else(|| panic!("{COMPARE}: two files"));
    let read = |path: &str| std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{path}: {e}"));
    let (lines, alone) = worse(&read(a), &read(b));
    println!();
    for line in &lines {
        println!("worse\t{line}");
    }
    eprintln!(
        "text-compare: {} pages got worse; {} pages only in {a}, {} only in {b}",
        lines.len(),
        alone[0],
        alone[1]
    );
}

/// `text` as an engine gives it, each character 10 pt wide on a line 20 pt
/// under the last, a separator boxless where `added`.
fn side(text: &str, added: bool) -> Side {
    let (mut x, mut y) = (0.0, 700.0);
    let mut chars = Vec::new();
    for ch in text.chars() {
        let rect = Box2 {
            x,
            y,
            w: 10.0,
            h: 12.0,
        };
        x += 10.0;
        if ch == '\n' {
            (x, y) = (0.0, y - 20.0);
        }
        chars.push(Ch {
            ch,
            rect: (ch != '\n' && !(added && ch == ' ')).then_some(rect),
            angle: 0.0,
            soft: false,
        });
    }
    Side::pdfium(chars)
}

/// The counts of a page, but those every page has.
fn counted(page: &Page) -> Vec<(&'static str, u64)> {
    (page.counts.iter())
        .filter(|(name, _)| !matches!(**name, "pages" | "ink"))
        .map(|(name, n)| (*name, *n))
        .collect()
}

#[test]
fn a_page_is_in_the_first_class_that_fits() {
    let of = |theirs: &str, ours: &str| compare(Some(&side(theirs, true)), Ok(&side(ours, true)));
    let classes = [
        ("", "", Class::Empty),
        ("a b\nc", "a b\nc", Class::Same),
        ("a b\r\nc", "a b\nc", Class::Same),
        ("co\u{2}\nop", "co-\nop", Class::Same),
        ("a b \nc", "a b\nc", Class::LineEnds),
        ("a\nb c", "a b\nc", Class::Breaks),
        ("a b", "ab", Class::Spaces),
        ("a b", "b a", Class::Order),
        ("a b", "a c", Class::Chars),
        ("a", "", Class::Chars),
    ];
    for (theirs, ours, class) in classes {
        assert_eq!(of(theirs, ours).class, class, "{theirs:?}, {ours:?}");
    }
    let text = side("a", true);
    let unread = compare(Some(&text), Err("unread:stream"));
    assert_eq!(
        counted(&unread),
        [
            ("class:unread", 1),
            ("text:pdfium", 1),
            ("unread:stream", 1)
        ]
    );
    // PDFium's not reading it comes first, and what the family has is
    // still said.
    assert_eq!(
        counted(&compare(None, Ok(&text))),
        [("class:pdfium-unread", 1), ("text:family", 1)]
    );
    assert_eq!(
        compare(None, Err("unread:stream")).class,
        Class::PdfiumUnread
    );
}

/// What the product decides by a page's text is asked of its own code,
/// and counted where the two texts have it decide otherwise: a page of 19
/// characters by one and 21 by the other has text by both, and OCR passes
/// over it by one alone; Find Blank Pages takes two letters for nothing and
/// three for content, and a page that says it's left blank for that.
#[test]
fn what_the_product_decides_otherwise_is_counted() {
    let decided = |theirs: &str, ours: &str| -> Vec<(&'static str, u64)> {
        let page = compare(Some(&side(theirs, true)), Ok(&side(ours, true)));
        let kinds = ["text:", "ocr:", "says:", "rect:"];
        (counted(&page).into_iter())
            .filter(|(name, _)| kinds.iter().any(|kind| name.starts_with(kind)))
            .collect()
    };
    let (short, long) = ("0123456789 012345678", "0123456789 01234567890");
    let of = |text: &str| side(text, true).page.text_len();
    assert_eq!((of(short), of(long)), (19, 21));
    assert_eq!(HAS_TEXT_MIN_CHARS, 20);
    assert_eq!(decided(long, short), [("ocr:pdfium", 1)]);
    assert_eq!(decided(short, long), [("ocr:family", 1)]);
    assert_eq!(decided(long, long), []);
    assert_eq!(decided("ab", "abc"), [("says:content-family", 1)]);
    assert_eq!(decided("abc", "ab"), [("says:content-pdfium", 1)]);
    let (blank, not) = (
        "this page intentionally left blank",
        "this page was left quite empty",
    );
    assert_eq!(
        decided(blank, not),
        [("says:blank-pdfium", 1), ("says:content-family", 1)]
    );
    assert_eq!(
        decided(not, blank),
        [("says:blank-family", 1), ("says:content-pdfium", 1)]
    );
    assert_eq!(
        decided("abc", ""),
        [("says:content-pdfium", 1), ("text:pdfium", 1)]
    );
    // A page an engine doesn't read has no text of it.
    let read = side(long, true);
    let by_family = counted(&compare(None, Ok(&read)));
    assert!(by_family.contains(&("ocr:family", 1)), "{by_family:?}");
    assert!(by_family.contains(&("says:content-family", 1)));
    // The family's text in a rectangle that holds it all, where it isn't
    // its text.
    let mut cut = side("abc", true);
    cut.whole = false;
    let other = counted(&compare(Some(&side("abc", true)), Ok(&cut)));
    assert!(other.contains(&("rect:other", 1)), "{other:?}");
}

#[test]
fn what_differs_is_counted() {
    let of = |theirs: &Side, ours: &Side| counted(&compare(Some(theirs), Ok(ours)));
    let spaces = [("class:spaces", 1), ("view:other", 1)];
    let with = |more: &[(&'static str, u64)]| {
        let mut all = [&spaces[..], more].concat();
        all.sort_unstable();
        all
    };
    // The space between, and not the one at a line's end. The characters
    // after it are elsewhere.
    let (drawn, added) = (side("a b", false), side("a b", true));
    let none = side("ab", true);
    let off = ("box:along", 1);
    assert_eq!(of(&drawn, &none), with(&[("space:pdfium-drawn", 1), off]));
    assert_eq!(
        of(&added, &none),
        with(&[("space:pdfium-generated", 1), off])
    );
    assert_eq!(of(&none, &drawn), with(&[("space:family", 1), off]));
    let ends = compare(Some(&side("a \nb", true)), Ok(&side("a\nb", true)));
    assert_eq!(counted(&ends), [("class:line-ends", 1), ("view:words", 1)]);
    assert_eq!(ends.counts["ink"], 2);

    // A word over a line's end, and a break after no hyphen: sheaf finds
    // the lines itself either way.
    let mut soft = side("co-\nop", true);
    soft.chars[2].soft = true;
    let mut joined = side("co\u{2}\nop", true);
    joined.chars.remove(3);
    let joined = Side::pdfium(joined.chars);
    let hyphened = compare(Some(&joined), Ok(&soft));
    assert_eq!(
        counted(&hyphened),
        [("class:spaces", 1), ("hyphen:both", 1), ("view:same", 1)]
    );
    let mut unbroken = side("co\nop", true);
    unbroken.chars.remove(2);
    let unbroken = Side::pdfium(unbroken.chars);
    assert_eq!(
        of(&unbroken, &side("co\nop", true)),
        [("break:family", 1), ("class:spaces", 1), ("view:same", 1)]
    );

    // Where a character is: along its line, across it, and by its turn.
    let base = side("ab", true);
    let moved = |by: fn(&mut Ch)| {
        let mut chars = base.chars.clone();
        by(&mut chars[1]);
        Side::pdfium(chars)
    };
    let same = |more: (&'static str, u64)| {
        let mut all = vec![("class:same", 1), ("view:same", 1), more];
        all.sort_unstable();
        all
    };
    let wider = moved(|c| c.rect.as_mut().unwrap().w += 0.1);
    assert_eq!(of(&base, &wider), same(("box:along", 1)));
    let taller = moved(|c| c.rect.as_mut().unwrap().h += 0.1);
    assert_eq!(of(&base, &taller), same(("box:height", 1)));
    let nowhere = moved(|c| c.rect.as_mut().unwrap().h = f32::NAN);
    // Sheaf puts what's nowhere on a line of its own.
    assert!(of(&base, &nowhere).contains(&("box:height", 1)));
    assert_eq!(of(&base, &moved(|c| c.angle = 358.5)), same(("angle", 1)));
    let near = moved(|c| c.angle = 359.5);
    assert_eq!(of(&base, &near), [("class:same", 1), ("view:same", 1)]);
    let up = |side: &Side| {
        let turned = side.chars.iter().map(|c| Ch { angle: 90.0, ..*c });
        Side::pdfium(turned.collect())
    };
    let along: Vec<_> = of(&up(&base), &up(&taller));
    assert!(along.contains(&("box:along", 1)), "{along:?}");

    // The ink one side has more of.
    let page = compare(
        Some(&side("aab\u{2}", true)),
        Ok(&side("abc-\u{fffd}", true)),
    );
    assert_eq!(
        counted(&page),
        [
            ("class:chars", 1),
            ("fffd:family", 1),
            ("ink:family", 1),
            ("ink:pdfium", 1),
            ("view:other", 1)
        ]
    );
    assert_eq!(page.more[0], BTreeMap::from([('a', 1)]));
}

#[test]
fn a_count_that_moves_either_way_is_told() {
    let counts = |same: u64| {
        let of_set = Counts::from([("pages", 5), ("class:same", same)]);
        table(&BTreeMap::from([("scans", of_set)]))
    };
    let held = format!("# a comment\n{}", counts(3));
    assert_eq!(moved(&held, &counts(3)), [] as [String; 0]);
    for same in [2, 4] {
        assert_eq!(
            moved(&held, &counts(same)),
            [format!("class:same: 0 0 {same} 0, held 0 0 3 0")]
        );
    }
    let gone = "count\tforms\tpool sample\tscans\tPDF/UA\nold\t1\t0\t0\t0\n";
    assert_eq!(moved(gone, &counts(3)).len(), COUNTS.len() + 1);
    // The committed one has every count, and nothing else.
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(HELD);
    let committed = std::fs::read_to_string(path).expect("the counts held");
    let names: Vec<&str> = (uncommented(&committed).skip(1))
        .filter_map(|l| l.split('\t').next())
        .collect();
    assert_eq!(names, COUNTS);
}

#[test]
fn the_pages_that_got_worse_are_listed() {
    let page = |n: u32, class: &str, view: &str, text: &str| {
        format!("f.pdf\t{n}\tforms\t{class}\t{view}\t{text}\t1:0\t1:0\tink=1\n")
    };
    let file = "g.pdf\t-\tforms\topens:neither\tPDFium: no; sheaf: no\n".to_string();
    let before = [
        file.clone(),
        page(1, "spaces", "words", "both"),
        page(2, "spaces", "other", "both"),
        page(3, "same", "same", "both"),
        page(4, "chars", "other", "both"),
        page(5, "same", "same", "both"),
        page(6, "line-ends", "words", "both"),
    ];
    let after = [
        file,
        page(1, "spaces", "other", "both"),
        page(2, "breaks", "same", "both"),
        page(3, "order", "other", "both"),
        page(4, "chars", "other", "pdfium"),
        page(6, "line-ends", "same", "both"),
        page(7, "same", "same", "both"),
        page(8, "same", "same", "both"),
    ];
    let (lines, alone) = worse(&before.concat(), &after.concat());
    assert_eq!(
        lines,
        [
            "f.pdf\t1\tview words > other",
            "f.pdf\t3\tclass same > order\tview same > other",
            "f.pdf\t4\ttext both > pdfium",
        ]
    );
    assert_eq!(alone, [1, 2]);
}
