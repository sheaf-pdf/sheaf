//! The 7k gates (M10.5's "Tests, fixtures and gates"): what today's code
//! takes on the three 7,000-page fixtures, beside slice 2's baselines, and
//! what history costs at that scale. Every test is ignored. Run them in
//! release and one at a time, since peak RSS is the whole process's and
//! the timings would share the machine:
//!
//! ```text
//! cargo test -p sheaf-ops --release --test gate_7k -- --ignored --nocapture --test-threads=1
//! ```
//!
//! The fixtures are `bench/gen.py`'s synthetic, heavy and scanned 7k
//! (`bench/README.md`), kept in `$SHEAF_GATE_DIR`, else `target/gate-7k/`,
//! as `<kind>-7000.pdf`. One that's missing, older than gen.py or not the
//! length slice 2 measured is made again, with python3; the heavy one
//! needs DejaVuSans.ttf (gen.py's `--font`). Beside them go the copy a
//! fixture's document is opened from and saved to, and the synthetic's
//! and the heavy's AES-256 copies (`<kind>-7000-aes256.pdf`).
//!
//! Each fixture runs in processes of its own, one for the flatten and one
//! for the clean copy, and each prints a table: every row's number now,
//! slice 2's baseline ([`SYNTHETIC`], [`HEAVY`], [`SCANNED`], measured on
//! an AMD EPYC 7302P), the ratio, and the gate a later slice sets on the
//! row. Times are medians. RSS rows are Linux only (`/proc/self`) and read
//! n/a elsewhere; each measurement gives its peak and what it added to the
//! RSS it started from.
//!
//! The rows that run the writer (Rewrite, Bates' Rewrite, flatten, and
//! crop's copy until slice 15) have run up to 1.46× faster in another
//! build of this file, with nothing they run changed, and hold steady
//! within a build. That is code placement: a Rewrite of the heavy 7k is
//! mostly sheaf-doc's own loops around lopdf's load and the writer. The
//! baselines are this file's.
//! From slice 7 the Rewrite, Bates' Rewrite, the flatten and the
//! incremental save write through sheaf-doc's `serialize/` rather than
//! lopdf's writer (crop's copy went through lopdf's until slice 15), and
//! the incremental save and the flatten replace their file durably,
//! fsynced with its directory. From slice 9 the Rewrite, Bates' Rewrite
//! and the flatten are the new writer's (`materialize`), the flatten a
//! post-pass on its graph until slice 19 made it an export
//! (`FlattenAnnotations { All }` on an `ExportTx`). From slice 10 the
//! incremental save is one mark saved as the app saves it: planned, an
//! Append onto the file in place (the stamp checked again, the journal,
//! the section, four syncs), then abandoned and the file cut back to its
//! length and time, so the next run's record holds; its rows say how much
//! of it is the section, made in memory with every check it has, and how
//! much writing it in place. Beside it, with neither a baseline nor a
//! gate, the same save of a one-page form inserted, whose form check
//! reads the whole file.
//!
//! A gate is asserted from the slice that changes its path: the geometry
//! walk (slice 3), ready (4), Rewrite (9), the incremental save of one mark
//! (10), the history budget (12), realize + render of an edited page,
//! engines after 200 groups and the thumbnail strip (13), crop commit (15),
//! Bates apply and the live-token reorder (17), and the flattened export's
//! RSS (19, which can't hold: below). The rows today's code has no
//! counterpart for come with those slices; idle CPU is the app's (12, 13).
//! Slice 6's rows are every page's content classified cold
//! (`Source::blocks`), with neither a baseline nor a gate, and a Rewrite of
//! 20,000 of sheaf's marks, some of them text, beside the writer from
//! before marks were drawn through the content toolkit, with no gate; from
//! slice 6 until slice 17, which made it one op, Bates' apply classified
//! every page, cold, to find an old header to strip. Slice 7's are the
//! incremental save of one mark and the Rewrite again on an AES-256 copy of
//! the synthetic and heavy fixtures, made by lopdf beside them, with
//! neither a baseline nor a gate. Slice 8's is 1,000 mark adds on the heavy
//! 7k, whose annotations and widgets are records from then on, beside slice
//! 1's AnnotAdd and the same adds on blank pages, so an add that scans the
//! records shows. Slice 9's are the Rewrite by `materialize`, from its plan
//! and with its post-conditions, in a process of its own on the synthetic
//! and heavy fixtures, beside slice 8's writer's numbers
//! ([`WriterBaseline`], taken from that slice's build, since slice 9
//! deleted the writer), and alone in
//! `rewrites_on_the_synthetic_and_heavy_7k`; and, with neither a baseline
//! nor a gate, the opened file's record (part of ready, timed apart), and
//! on every fixture the recovery sidecar of the marked document, from slice
//! 10 an Append section, with the bytes it writes. From slice 11 every edit
//! here is ops in a transaction, committed; its rows are `Tx::check` of
//! deleting and of duplicating every page by id, which draw no id, and in
//! the history bench one transaction of 7,000 ops of one kind, lowered and
//! committed, with neither a baseline nor a gate. Slice 12's are a snapshot
//! of each fixture as opened, which planners, dialogs and plugin calls
//! read, and the crop's edit landed by value on the version its dialog
//! opened on after the user deleted a page, and an incremental save of
//! every page turned, each holding a connector of one group; in the history
//! bench, an OCR run as the app makes one, 700 flushes of 10 pages in its
//! group, each landed by value and amending its version, and an insert
//! lowered again after the user moved a page, with neither a baseline nor a
//! gate; and history kept to its budget. Slice 13's are the middle page
//! with a header and recognized text realized by a fresh realizer, its
//! section made in memory, with neither a baseline nor a gate; the same
//! page drawn through the engine pool, realized, its group engine opened
//! and rendered cold, each run a new edit ([`drawn`]); the screen's engines
//! after the first page of each of 220 groups is drawn, weighed and by the
//! RSS added; and the thumbnail strip after a crop of every page and a
//! header, every page's preview drawn through a pool of its own, two panes'
//! groups pinned, with each group's assembly in the time. Slice 14's are
//! Find over every page of the synthetic and the heavy through the text
//! service, as opened and with a header on every page, with the engines the
//! views' pool opened, none since M18 slice 27, with neither a
//! baseline nor a gate, one run each; and alone in
//! `text_walks_on_the_synthetic_and_heavy_7k`, Find Blank Pages over every
//! page and Find with a header on every page past six pinned group engines,
//! with the engines each opened. From slice 15 a crop is one op over the
//! pages' boxes, with no copy, as the Crop Pages dialog commits it: "crop
//! all pages" and "validated after a delete" time the transaction made on
//! the version the dialog opened on, the op and the commit by value, beside
//! slice 2's crop, copy and all; the row that timed the edit apart from the
//! copy is gone. Alone in `trim_white_on_the_7k`, each fixture in a process
//! of its own, with neither a baseline nor a gate, one run of Trim White
//! over every page cropped, as the app's planner trims: measured through a
//! pool of its own in the background's budget, its crops committed by
//! value, with the engines it opened, and the group engines a second walk
//! opened. Slice 16's are a watermark set on every page, the commit timed,
//! and with an image background under every page too, the Rewrite that
//! draws both and the Append onto the file as opened, and the file it
//! writes opened again, ready with both found, with neither a baseline nor
//! a gate, and the census of that Rewrite's pages ([`Census`]); and from
//! slice 16 the thumbnail strip draws a watermark on every page beside the
//! crop and the header, as the gate table's row says. Slice 17's are the
//! census of the Rewrite that draws Bates numbers on every page, and
//! proposal 8's verdict, live page numbers kept: "Page n of N" set on every
//! page and a page drawn, then saved to the work copy and every page moved
//! by one move: the Append that writes it as the app saves (a live redraw)
//! and the section it writes, in the session that saved it and on the file
//! opened again, a moved page drawn, and the move undone and one page
//! deleted, a page drawn, in the session and on the file opened again, each
//! draw realized, opened and drawn at 1024 px in a group none drew before
//! ([`LiveRow`]). From slice 17 Bates' apply is one op, which makes no copy
//! and reads no page's content. Slice 18's are recognized text set on every
//! page in one transaction on the file opened afresh, its lowering reading
//! each page's blocks cold, and the Append that writes it as the app saves,
//! with the section it writes and the census of the file it leaves: one
//! glyphless font, and one block of recognized text a page, each its own;
//! in the history bench, the first of the 7,000 `SetOcrText` lowered, every
//! blank page's blocks read cold. From slice 18 the realize gate's edited
//! page draws its recognized text as a block of its own after its isolated
//! content, before the header. So far slice 1's history bench, slice 3's
//! geometry walk, slice 4's ready, slice 5's ready on 20,000 of sheaf's
//! marks, slice 8's mark adds, slice 9's Rewrite, slice 10's incremental
//! save on the scanned 7k ([`INCREMENTAL_GATE_MS`]), slice 11's check of a
//! delete on every fixture ([`CHECK_GATE`]), slice 12's snapshot
//! ([`SNAPSHOT_GATE`]), flat pushes ([`FLAT`]) and 200 OCR versions within
//! the history budget ([`HISTORY_BUDGET`]), and slice 13's realize + open +
//! render on the synthetic and heavy ([`REALIZE_GATE_SYNTHETIC`],
//! [`REALIZE_GATE_HEAVY`]), engines after 200 groups and the thumbnail
//! strip's memory ([`SCREEN_BYTES`]) and its rate ([`STRIP_GATE`]), and
//! slice 15's crop of every page, as made and validated after a delete, on
//! every fixture ([`CROP_GATE`]), and slice 16's census of a watermark and
//! an image background on every page, on every fixture, and slice 17's
//! Bates apply on every fixture ([`BATES_GATE`]) with its Rewrite's one
//! font, and on every fixture the live-token reorder's Append within
//! [`REORDER_GATE`] and its section within [`REORDER_SECTION_MB`], and each
//! page drawn within the realize gate ([`LiveRows`]), and slice 18's census
//! of recognized text on every page, on every fixture, assert, after their
//! tables print; but the rows that miss, Greg's accepted misses
//! ([`ACCEPTED_MISSES`]), only when [`PROPOSAL_8`] is set. Slice 19's
//! flatten is Export Flattened, `FlattenAnnotations { All }`, with the open
//! measured first in its process (`open, peak RSS`), since the flatten's
//! peak is the process's: on the heavy the open alone reaches the gate, so
//! its RSS is asserted only when [`FLATTEN`] is set. Beside it, in a
//! process of its own, Export Clean Copy, whose post-condition reads every
//! page's content for sheaf's private data, and that read alone, with
//! neither a baseline nor a gate. From slice 20 the snapshot gate holds
//! for `Document::published` too, which the app publishes for plugin calls
//! at every change. M11's slice 3, pulled forward, adds the content
//! interpreter's, in a process of its own: every page of the fixture
//! interpreted, its forms drawn and each glyph laid out with its box, a
//! font cache afresh each run, with the process's peak RSS and what it
//! added, against budgets of its own ([`InterpBudget`]), asserted only
//! when [`INTERP`] is set; and beside it every page's text bag, as the
//! removal check reads text, measured with no gate.
//!
//! From M5 slice 1, alone in `scan_of_500_black_and_white_pages`, the
//! intake's memory: 500 synthetic black and white Letter pages at 300 dpi
//! scanned a page at a time, as `sheaf scan` scans them, under the photo
//! profile and the scanner's, landed in a document of no pages and
//! written whole, each with its pages a second, its peak RSS and the file
//! it writes, and what it added to the RSS asserted under
//! [`INTAKE_ADDED`] on every run, a memory gate needing no quiet machine;
//! before the intake every page was held to the end as 8-bit pixels. From
//! M5 slice 2, after each, the untitled sidecar of the document scanned,
//! written once and timed, and what one written as each batch lands would
//! write in all, in black and white and, from a sample, in color: rows
//! with no gate.
//!
//! From M5 slice 3, alone in `codes_on_a_page_with_none`, a Letter page
//! with no code read for separators on one thread (`codes::read`: its
//! patch bars, then its barcode), each row the median of
//! [`CODES_RUNS`], beside the M5 bench's times: read for sheaf's sheet and
//! patch codes at 150 dpi, sheaf-image's page of glyph-like strokes in
//! gray and in black and white and the synthetic and heavy 7k's first
//! pages drawn as separators are found (their content alone, in gray),
//! the four rows asserted within [`CODES_GATE`] when [`CODES`] is set;
//! and, measured only, the stroke page read for every symbology at 150
//! dpi in gray and at 200 in black and white, and its patch bars alone.
//! Every row first reads the page and must find nothing.
//!
//! From the object streams item's slice 2 (`plan/complete/object-streams.md`),
//! a Rewrite packs object streams when its source used them: the heavy's
//! Rewrite packs, the synthetic's, of a table file, doesn't, and the
//! Rewrite's part asserts both. Beside its rows, with no gate, the same
//! Rewrite before it packed ([`UnpackedRewrite`]).
//!
//! From M18 slice 28, alone in `drawing_rows_under_the_rust_engine`, the
//! rows that draw a page, taken with the pure-Rust engine and printed beside
//! what PDFium's are held to, with no gate: every other row that draws is
//! PDFium's.

// A test crate of its own, whose scratch files go in the temp directory
// clippy.toml bans outside tests.
#![allow(clippy::disallowed_methods)]

mod common;

use std::collections::{HashMap, HashSet};
use std::ops::ControlFlow;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use futures::StreamExt;
use futures::executor::block_on;
use image::{GrayImage, Rgb, RgbImage};
use in_progress::{Level, Progress, Unit};
use sheaf_doc::content::interp::{self, Opts, interpret};
use sheaf_doc::content::{Fonts, Marker, PageContent, text_bag};
use sheaf_doc::export::{Export, ExportFrom, Out};
use sheaf_doc::materialize::{AskAnswers, Profile, SaveInput, SaveTarget, materialize};
use sheaf_doc::open::{Facts, FileAnnot, FileAnnots, FileBody};
use sheaf_doc::pdf::{Dictionary, LazyPdf, Object, ObjectId, ReadLimits, Value, literal};
use sheaf_doc::realize::{EngineKey, GROUP, Realizer};
use sheaf_doc::serialize::fixture::{USER, object_streams_of, rc4_aes_128_and_aes_256};
use sheaf_doc::store::BlobKind;
use sheaf_doc::tx::fixture::{
    add, crop, delete, duplicate, header, insert, move_pages, ocr, rotate, set_header,
    set_watermark, watermark,
};
use sheaf_doc::{
    Actor, Annot, AnnotId, AnnotKind, Base, Blob, Box2, CommitOpts, Document, GroupKind, JobKind,
    OcrWord, PageId, Query, Snapshot, Src, Stale, Store, TextLayer, ViewInputs,
};
use sheaf_edit::{
    Anchor, BatesSpec, BlobSel, GridPos, HeaderFooterSpec, Margins, Op, PageRef, Rotation, Style,
    Turn, WatermarkContent, WatermarkSpec, Z,
};
use sheaf_image::codes::fixture::Degradation::{Dpi, Threshold};
use sheaf_image::codes::fixture::{degrade, text_page};
use sheaf_image::codes::{self, PageCodes, Symbology};
use sheaf_image::raster::PixelFormat;
use sheaf_ops::NoProgress;
use sheaf_ops::blank::{self, BlankParams};
use sheaf_ops::crop::{self, Urgency, trim_white};
use sheaf_ops::intake::{Batching, Pages, RawPage, SessionLanding, intake};
use sheaf_ops::scan;
use sheaf_ops::session::{Decided, SaveTo, Session};
use sheaf_ops::text::{Found, Text};
use sheaf_ops::views::Views;
use sheaf_render::pdfium::PdfiumEngine;
use sheaf_render::pool::{SCREEN_BYTES, SCREEN_ENGINES};
use sheaf_render::{Budget, Draw, EngineDoc, EnginePool, Job, PageIndex, RenderEngine};

/// Every fixture's pages.
const PAGES: u32 = 7000;
/// Timed runs of an operation on the whole file, and of a quicker one.
const RUNS: usize = 3;
const QUICK_RUNS: usize = 5;
/// Timed runs of the incremental save of one mark: a sync can take a
/// hundred milliseconds now and then, and the median is the gate's.
const INCREMENTAL_RUNS: usize = 9;
/// The incremental save of one mark on the scanned 7k, at most (slice 10).
const INCREMENTAL_GATE_MS: f64 = 50.0;
/// Timed runs of `Tx::check`, and what one of deleting every page may
/// take (slice 11).
const CHECK_RUNS: usize = 21;
const CHECK_GATE: Duration = Duration::from_millis(1);
/// What a snapshot of the document may take, the median of
/// [`CHECK_RUNS`] (slice 12): O(1), its state shared. What it publishes
/// for plugins (`Document::published`) is held to it too (slice 20).
const SNAPSHOT_GATE: Duration = Duration::from_micros(50);
/// Previews rendered in a row from one engine.
const FILL: u32 = 200;
/// The thumbnail strip's previews are this wide (the app's `PREVIEW_W`).
const PREVIEW_W: u32 = 320;
/// Realize + open + render of an edited page at most (slice 13), on the
/// synthetic and on the heavy. The plan had the heavy's at 1.7× its warm
/// base render, which no design that opens an engine for an edited page
/// meets (slice 2 measured its scoped open and cold render alone at 2.9×);
/// Greg accepted 25 ms in its place (2026-10-20). The row prints the ratio
/// as information.
const REALIZE_GATE_SYNTHETIC: Duration = Duration::from_millis(15);
const REALIZE_GATE_HEAVY: Duration = Duration::from_millis(25);
/// The header texts the engines gate visits every group under: 4 × 55
/// groups, past the 200 it names.
const VISITS: usize = 4;
/// What the thumbnail strip fills at least, in pages a second (slice 2's
/// rate), on the synthetic and heavy fixtures.
const STRIP_GATE: f64 = 310.0;
/// A crop of every page, made and committed as the Crop Pages dialog
/// commits it, at most (slice 15), on every fixture.
const CROP_GATE: Duration = Duration::from_millis(200);
/// Bates numbers applied to every page, one op on the file opened afresh,
/// at most (slice 17), on every fixture.
const BATES_GATE: Duration = Duration::from_millis(50);
/// Proposal 8's gate (slice 17): after a save, a reorder of every page of
/// the heavy 7k under "Page n of N" appends at most this many megabytes,
/// planned and written in at most [`REORDER_GATE`].
const REORDER_SECTION_MB: f64 = 8.0;
const REORDER_GATE: Duration = Duration::from_secs(1);
/// Set to assert the rows of proposal 8's gate and the everyday triggers
/// of a live redraw that miss ([`ACCEPTED_MISSES`]). Greg kept page
/// numbers live and accepted the misses (2026-10-22): the first page
/// drawn of a group none drew before realizes every page of it, each laid
/// out anew (on the heavy 12–20 ms of emission, 2 ms of assembly, 8–12 ms
/// of PDFium's open and 9–11 ms of its cold render), which a lead
/// window of a few pages (option A) would cut; and on the file opened
/// again the reorder's Append classifies and rebuilds every page's content
/// cold. Option A is to revisit.
const PROPOSAL_8: &str = "SHEAF_GATE_PROPOSAL_8";
/// What a missed row's gate says.
const ACCEPTED: &str = "accepted miss (Greg, 2026-10-22); option A, a lead window, to revisit";
/// Set to assert the flattened export's gate on the heavy 7k (slice 19):
/// `FlattenAnnotations { All }` at a peak RSS of at most 1.5× the file's
/// size + 200 MB, the process's peak with the document open. The open
/// alone peaks at about that (the flatten table's `open, peak RSS`), and
/// the export's Rewrite loads the file whole to copy it, so no flatten in
/// that process meets it: the row is measured, and asserted only when this
/// is set, for Greg to rule on.
const FLATTEN: &str = "SHEAF_GATE_FLATTEN";
const UNATTAINABLE: &str = "unattainable by construction (the open alone peaks near it)";
/// Set to assert the content interpreter's budgets (M11 slice 3), every
/// page of a fixture interpreted ([`interp_part`]): the plan set none, so
/// the row sets its own ([`InterpBudget`]), asserted only when this is
/// set, as the other opt-in gates are, until Greg rules on them.
const INTERP: &str = "SHEAF_GATE_INTERP";

/// What interpreting every page of a fixture may take (M11 slice 3): the
/// median time, and of the RSS either the process's peak, the source read
/// included, or on the scanned, whose source holds 474 MB of bytes, what
/// interpreting adds to it. Set from the median of five processes'
/// medians on a quiet machine (2026-10-24, after the wrap-up's speed
/// step, hayro-cmap and skrifa, which are pdf-fonts' from M18 slice 22,
/// where fonts are read): 1,018 ms and 31.2 MB on the synthetic,
/// 1,072 ms and 89.3 MB on the heavy (its 70 embedded TrueType programs
/// read each run, each glyph's box united with its outline's), 71.5 ms and
/// 0.52 MB added on the scanned. Times and peaks have about 1.6 times
/// that; the scanned's RSS added, too small for a ratio to mean much, 4
/// MB, under the 7 MB a kilobyte kept a page would add. Before the speed
/// step the scanned added 1.5–2.0 MB, however many of its pages were
/// interpreted, one or all: every interpretation picked the stock
/// Helvetica first, and reading it takes 1.3 MB once a process; now it's
/// picked only where a font is missing, and the scanned shows no text. A
/// page that did would add that again, within the 4.
struct InterpBudget {
    ms: f64,
    peak_mb: Option<f64>,
    added_mb: Option<f64>,
}

const INTERP_SYNTHETIC: InterpBudget = InterpBudget {
    ms: 1600.0,
    peak_mb: Some(48.0),
    added_mb: None,
};
const INTERP_HEAVY: InterpBudget = InterpBudget {
    ms: 1700.0,
    peak_mb: Some(140.0),
    added_mb: None,
};
const INTERP_SCANNED: InterpBudget = InterpBudget {
    ms: 115.0,
    peak_mb: None,
    added_mb: Some(4.0),
};

/// Proposal 8's rows and the everyday triggers of a live redraw (slice
/// 17's follow-up): a page drawn after "Page n of N" is set on every page,
/// unsaved; the Append of every page moved after a save, and a moved page
/// drawn; a page drawn after one is deleted after the save; and on the
/// file opened again, the same move's Append, and a page drawn after one
/// is deleted.
#[derive(Debug, Clone, Copy, PartialEq)]
enum LiveRow {
    SetDrawn,
    Reorder,
    MovedDrawn,
    DeletedDrawn,
    ReopenedReorder,
    ReopenedDeletedDrawn,
}

/// The [`LiveRow`]s that miss their gates, measured on a quiet machine
/// after slice 17's follow-up (a header laid out once a page for every
/// version, deltas without the frame): every draw on the synthetic and
/// the heavy (19–27 ms against 15, 32–42 ms against 25), and the Append
/// on the file opened again (0.89–1.11 s on the synthetic, either side of
/// 1 s, and 1.57 s on the heavy); asserted only when [`PROPOSAL_8`] is
/// set. The scanned has no realize gate, and its Appends pass (the one on
/// the file opened again in 0.89–0.97 s).
const ACCEPTED_MISSES: &[(Kind, LiveRow)] = &[
    (Kind::Synthetic, LiveRow::SetDrawn),
    (Kind::Synthetic, LiveRow::MovedDrawn),
    (Kind::Synthetic, LiveRow::DeletedDrawn),
    (Kind::Synthetic, LiveRow::ReopenedReorder),
    (Kind::Synthetic, LiveRow::ReopenedDeletedDrawn),
    (Kind::Heavy, LiveRow::SetDrawn),
    (Kind::Heavy, LiveRow::MovedDrawn),
    (Kind::Heavy, LiveRow::DeletedDrawn),
    (Kind::Heavy, LiveRow::ReopenedReorder),
    (Kind::Heavy, LiveRow::ReopenedDeletedDrawn),
];

/// The gates of `kind`'s [`LiveRow`]s: a page drawn within the fixture's
/// realize gate (none on the scanned), an Append within [`REORDER_GATE`],
/// each asserted, but the [`ACCEPTED_MISSES`] only when [`PROPOSAL_8`] is
/// set.
#[derive(Clone, Copy)]
struct LiveRows {
    kind: Kind,
}

impl LiveRows {
    fn of(kind: Kind) -> LiveRows {
        LiveRows { kind }
    }

    /// Whether `row` misses on this fixture, Greg's accepted miss.
    fn missed(self, row: LiveRow) -> bool {
        ACCEPTED_MISSES.contains(&(self.kind, row))
    }

    /// The gate a draw's row says.
    fn draw(self, row: LiveRow) -> String {
        match self.kind.realize_gate() {
            None => String::new(),
            Some(gate) => self.says(row, format!("< {} ms", gate.as_millis())),
        }
    }

    /// The gate an Append's row says.
    fn append(self, row: LiveRow) -> String {
        self.says(row, format!("≤ {} s", REORDER_GATE.as_secs()))
    }

    fn says(self, row: LiveRow, gate: String) -> String {
        match self.missed(row) {
            true => format!("{gate}, {ACCEPTED}, asserted with {PROPOSAL_8}"),
            false => format!("{gate}, asserted"),
        }
    }

    /// Whether `row` is asserted in this run.
    fn asserted(self, row: LiveRow) -> bool {
        !self.missed(row) || std::env::var_os(PROPOSAL_8).is_some()
    }

    /// `row`, a page drawn in `took`, within the fixture's realize gate.
    fn assert_draw(self, row: LiveRow, took: Duration) {
        if let Some(gate) = self.kind.realize_gate()
            && self.asserted(row)
        {
            assert!(
                took < gate,
                "{row:?}: a page took {took:?} to draw, over {gate:?}"
            );
        }
    }

    /// `row`, an Append planned and written in `took`, within
    /// [`REORDER_GATE`].
    fn assert_append(self, row: LiveRow, took: Duration) {
        if self.asserted(row) {
            assert!(
                took <= REORDER_GATE,
                "{row:?}: the Append of every page moved under \"Page n of N\" took {took:?}, \
                 over {REORDER_GATE:?}"
            );
        }
    }
}
/// The crop the crop rows make of every page: half an inch a side.
const HALF_INCH: Margins = Margins {
    top: 36.0,
    bottom: 36.0,
    left: 36.0,
    right: 36.0,
};
/// Set in the processes a fixture's gates run in (see [`run`]): the file
/// each writes once its rows are done, and which rows those are.
const OWN_PROCESS: &str = "SHEAF_GATE_FIXTURE_PROCESS";
const PART: &str = "SHEAF_GATE_PART";
/// The fixture a process of its own is for, by gen.py's name.
const KIND: &str = "SHEAF_GATE_KIND";
/// What the default policy keeps history to: 200 OCR versions at 1,000
/// pages hold no more (slice 12).
const HISTORY_BUDGET: usize = 256 << 20;
/// The pages M5 slice 1's memory gate scans, and what scanning them in
/// black and white may add to the RSS the process started from: before
/// the intake every page was held to the end, as 8-bit pixels, 4.2 GB.
const INTAKE_PAGES: u64 = 500;
const INTAKE_ADDED: u64 = 400 << 20;
/// The pages scanned in color for M5 slice 2's untitled sidecar rows,
/// whose sidecar is scaled up to [`INTAKE_PAGES`]: a batch.
const COLOR_SAMPLE: u64 = 8;
/// Set to assert M5 slice 3's gate: a Letter page with no code, read for
/// sheaf's sheet (its QR code) and patch codes at 150 dpi on one thread,
/// in at most [`CODES_GATE`], the median of [`CODES_RUNS`] (the M5 bench:
/// 44 ms for the decode, about 5 for the patches). The rows are measured
/// on every run; their times need a quiet machine.
const CODES: &str = "SHEAF_GATE_CODES";
const CODES_GATE: Duration = Duration::from_millis(60);
const CODES_RUNS: usize = 21;
/// Letter at 300 dpi, in pixels.
const LETTER_300: (u32, u32) = (2550, 3300);

/// A fixture's numbers on slice 2's code, each the median of three runs
/// of the harness: milliseconds, megabytes (MiB) and pages a second. An
/// RSS measurement has its peak (`_rss_mb`) and what it added to the RSS
/// it started from (`_added_mb`).
struct Baseline {
    walk_ms: f64,
    ready_ms: f64,
    ready_rss_mb: f64,
    ready_added_mb: f64,
    cold_render_ms: f64,
    warm_render_ms: f64,
    fill_pages_per_s: f64,
    incremental_ms: f64,
    incremental_rss_mb: f64,
    incremental_added_mb: f64,
    rewrite_ms: f64,
    rewrite_rss_mb: f64,
    rewrite_added_mb: f64,
    rewrite_out_mb: f64,
    crop_ms: f64,
    bates_apply_ms: f64,
    bates_rewrite_ms: f64,
    flatten_ms: f64,
    flatten_rss_mb: f64,
    flatten_added_mb: f64,
}

const SYNTHETIC: Baseline = Baseline {
    walk_ms: 46.6,
    ready_ms: 77.1,
    ready_rss_mb: 47.2,
    ready_added_mb: 40.4,
    cold_render_ms: 30.0,
    warm_render_ms: 5.26,
    fill_pages_per_s: 522.0,
    incremental_ms: 56.6,
    incremental_rss_mb: 61.5,
    incremental_added_mb: 35.5,
    rewrite_ms: 300.0,
    rewrite_rss_mb: 78.0,
    rewrite_added_mb: 50.5,
    rewrite_out_mb: 3.27,
    crop_ms: 445.0,
    bates_apply_ms: 114.0,
    bates_rewrite_ms: 750.0,
    flatten_ms: 336.0,
    flatten_rss_mb: 74.2,
    flatten_added_mb: 63.3,
};

const HEAVY: Baseline = Baseline {
    walk_ms: 59.4,
    ready_ms: 724.0,
    ready_rss_mb: 320.0,
    ready_added_mb: 312.0,
    cold_render_ms: 733.0,
    warm_render_ms: 4.95,
    fill_pages_per_s: 171.0,
    incremental_ms: 166.0,
    incremental_rss_mb: 374.0,
    incremental_added_mb: 216.0,
    rewrite_ms: 3082.0,
    rewrite_rss_mb: 417.0,
    rewrite_added_mb: 248.0,
    rewrite_out_mb: 17.7,
    crop_ms: 2326.0,
    bates_apply_ms: 270.0,
    bates_rewrite_ms: 3979.0,
    flatten_ms: 3489.0,
    flatten_rss_mb: 420.0,
    flatten_added_mb: 281.0,
};

const SCANNED: Baseline = Baseline {
    walk_ms: 53.0,
    ready_ms: 853.0,
    ready_rss_mb: 1011.0,
    ready_added_mb: 1005.0,
    cold_render_ms: 365.0,
    warm_render_ms: 16.5,
    fill_pages_per_s: 152.0,
    incremental_ms: 742.0,
    incremental_rss_mb: 1032.0,
    incremental_added_mb: 1004.0,
    rewrite_ms: 1201.0,
    rewrite_rss_mb: 1078.0,
    rewrite_added_mb: 1021.0,
    rewrite_out_mb: 473.0,
    crop_ms: 2256.0,
    bates_apply_ms: 428.0,
    bates_rewrite_ms: 1708.0,
    flatten_ms: 1495.0,
    flatten_rss_mb: 1057.0,
    flatten_added_mb: 1041.0,
};

/// A Rewrite of a fixture as opened on slice 8's writer (`save::rewrite`
/// at that slice's commit, 0fa5cf1), which slice 9 deleted: its time, in
/// milliseconds, and its peak and added RSS, in megabytes, on the AMD
/// EPYC 7302P, each the median of seven processes of its own, each
/// process's time the median of three runs. They come from that commit's
/// release build, its harness given a part that times the old writer as
/// [`rewrite_part`] times `materialize`, run alternately with this file's
/// part. Timed beside `materialize` in one build while both writers were
/// there, the old writer took 133 and 712 ms, so code placement (up to
/// 1.46×, slice 2) moved it under 1% here. The new writer's Rewrite is
/// held to 1.3× this time (flagged past 1.2×) and 1.5× the RSS it adds.
struct WriterBaseline {
    ms: f64,
    rss_mb: f64,
    added_mb: f64,
}

const SLICE8_REWRITE_SYNTHETIC: WriterBaseline = WriterBaseline {
    ms: 134.0,
    rss_mb: 96.5,
    added_mb: 61.7,
};

const SLICE8_REWRITE_HEAVY: WriterBaseline = WriterBaseline {
    ms: 707.0,
    rss_mb: 468.0,
    added_mb: 251.0,
};

/// The same Rewrite at 3cbb0a3, before it packed object streams (the
/// object streams plan's slice 2): its time, in milliseconds, its peak
/// and added RSS and the file it wrote, in megabytes, each the median of
/// five runs of `rewrites_on_the_synthetic_and_heavy_7k` in release on
/// the AMD EPYC 7302P, each part in a process of its own. Nothing writes
/// unpacked now, so the time without packing is this commit's, printed
/// beside the packed Rewrite with no gate. The synthetic, a table file,
/// isn't packed: its rows show the run's noise.
struct UnpackedRewrite {
    ms: f64,
    rss_mb: f64,
    added_mb: f64,
    file_mb: f64,
}

const UNPACKED_REWRITE_SYNTHETIC: UnpackedRewrite = UnpackedRewrite {
    ms: 150.0,
    rss_mb: 89.5,
    added_mb: 51.0,
    file_mb: 3.37,
};

const UNPACKED_REWRITE_HEAVY: UnpackedRewrite = UnpackedRewrite {
    ms: 774.0,
    rss_mb: 474.0,
    added_mb: 253.0,
    file_mb: 17.9,
};

/// What the gate allows `materialize`'s Rewrite beside slice 8's writer:
/// its time and the RSS it adds (M10.5 slice 9). The plan's 1.2–1.3× for
/// the time: past 1.2× is flagged, past 1.3× fails, so a check that makes
/// saves sounder can cost a little time.
const REWRITE_TIME_GATE: f64 = 1.3;
const REWRITE_TIME_FLAG: f64 = 1.2;
const REWRITE_ADDED_GATE: f64 = 1.5;

/// Slice 1's history bench on slice 2's code, in milliseconds.
struct MarksBaseline {
    add_ms: f64,
    reorder_ms: f64,
}

const MARKS_7K: MarksBaseline = MarksBaseline {
    add_ms: 0.686,
    reorder_ms: 0.945,
};

/// Ready on the history bench's document saved, its 20,000 marks sheaf's
/// own, on slice 5's code, in milliseconds: the median of three runs of
/// the harness.
const MARKS_7K_READY_MS: f64 = 499.0;

/// A Rewrite of those marks, a fifth of them FreeText and a fifth text
/// stamps, on slice 6's writer before marks were drawn through the content
/// toolkit: the median of three runs of the harness, in milliseconds, and
/// what it added to RSS, in megabytes. Much of the time was lopdf's prune
/// and renumber, which grew with the square of the objects until slice 6
/// patched them (`vendor/lopdf/SHEAF.md`).
const MARKS_7K_REWRITE_MS: f64 = 2314.0;
const MARKS_7K_REWRITE_ADDED_MB: f64 = 346.0;

/// The marks those two save, and how many of them are copies.
const SHEAF_MARKS: u32 = 20_000;
const SHEAF_COPIES: u32 = 10_000;

/// 200 OCR versions of 1,000 pages on slice 2's code: what history holds,
/// by its estimate and by RSS, in megabytes.
struct OcrBaseline {
    versions: f64,
    snapshots: f64,
    snapshot_mb: f64,
    step_mb: f64,
    rss_growth_mb: f64,
}

const OCR_200: OcrBaseline = OcrBaseline {
    versions: 201.0,
    snapshots: 2.0,
    snapshot_mb: 0.016,
    step_mb: 4076.0,
    rss_growth_mb: 4738.0,
};

#[derive(Debug, Clone, Copy, PartialEq)]
enum Kind {
    Synthetic,
    Heavy,
    Scanned,
}

impl Kind {
    /// gen.py's name for it.
    fn name(self) -> &'static str {
        match self {
            Kind::Synthetic => "synthetic",
            Kind::Heavy => "heavy",
            Kind::Scanned => "scanned",
        }
    }

    /// Slice 8's writer's Rewrite (synthetic and heavy only).
    fn slice8_rewrite(self) -> Option<&'static WriterBaseline> {
        match self {
            Kind::Synthetic => Some(&SLICE8_REWRITE_SYNTHETIC),
            Kind::Heavy => Some(&SLICE8_REWRITE_HEAVY),
            Kind::Scanned => None,
        }
    }

    /// The Rewrite before it packed object streams (synthetic and heavy
    /// only).
    fn unpacked_rewrite(self) -> Option<&'static UnpackedRewrite> {
        match self {
            Kind::Synthetic => Some(&UNPACKED_REWRITE_SYNTHETIC),
            Kind::Heavy => Some(&UNPACKED_REWRITE_HEAVY),
            Kind::Scanned => None,
        }
    }

    /// The realize + open + render gate this harness asserts (the
    /// synthetic's and the heavy's).
    fn realize_gate(self) -> Option<Duration> {
        match self {
            Kind::Synthetic => Some(REALIZE_GATE_SYNTHETIC),
            Kind::Heavy => Some(REALIZE_GATE_HEAVY),
            Kind::Scanned => None,
        }
    }

    /// Slice 2's thumbnail fill through scoped overlays, the run its
    /// verdict came from (a header, a watermark and the crop in each
    /// section, built by lopdf and not timed), in pages a second; the
    /// scanned's wasn't run.
    fn strip_pages_per_s(self) -> f64 {
        match self {
            Kind::Synthetic => 389.0,
            Kind::Heavy => 318.0,
            Kind::Scanned => f64::NAN,
        }
    }

    fn baseline(self) -> &'static Baseline {
        match self {
            Kind::Synthetic => &SYNTHETIC,
            Kind::Heavy => &HEAVY,
            Kind::Scanned => &SCANNED,
        }
    }

    fn interp_budget(self) -> &'static InterpBudget {
        match self {
            Kind::Synthetic => &INTERP_SYNTHETIC,
            Kind::Heavy => &INTERP_HEAVY,
            Kind::Scanned => &INTERP_SCANNED,
        }
    }

    /// The fixture's length in bytes when slice 2 measured it (gen.py's
    /// docstring). The heavy's depends on the font gen.py embeds.
    fn bytes(self) -> u64 {
        match self {
            Kind::Synthetic => 3_510_145,
            Kind::Heavy => 14_364_550,
            Kind::Scanned => 496_665_679,
        }
    }
}

#[test]
#[ignore = "gate: cargo test -p sheaf-ops --release --test gate_7k -- --ignored --nocapture --test-threads=1"]
fn gates_on_the_synthetic_7k() {
    run(Kind::Synthetic);
}

#[test]
#[ignore = "gate: cargo test -p sheaf-ops --release --test gate_7k -- --ignored --nocapture --test-threads=1"]
fn gates_on_the_heavy_7k() {
    run(Kind::Heavy);
}

#[test]
#[ignore = "gate: cargo test -p sheaf-ops --release --test gate_7k -- --ignored --nocapture --test-threads=1"]
fn gates_on_the_scanned_7k() {
    run(Kind::Scanned);
}

/// `kind`'s gates, in processes of their own: the test runs its binary
/// again for just itself, for every row but the flatten's, then for
/// those. The allocator keeps some of what a process freed, fragmented,
/// and later peaks would count it: a fixture's after another fixture's,
/// and the flatten's after the edits undone before it, even on the file
/// opened again. Each child writes a file once its rows are done, so a
/// filter that names no test fails rather than passing with nothing run.
fn run(kind: Kind) {
    let test = format!("gates_on_the_{}_7k", kind.name());
    let mut parts = vec!["gates", "flatten", "clean", "interp"];
    if kind != Kind::Scanned {
        parts.extend(REWRITE_PARTS);
    }
    run_parts(&test, kind, &parts);
}

/// The Rewrite's part, in a process of its own (slice 9's row): the new
/// writer beside slice 8's.
const REWRITE_PARTS: [&str; 1] = ["rewrite"];

/// Each of `parts` of `kind`'s rows in a process of its own, the binary
/// run again for `test` alone (see [`run`]); in such a process, the one
/// part it's for.
fn run_parts(test: &str, kind: Kind, parts: &[&str]) {
    if let Some(done) = std::env::var_os(OWN_PROCESS) {
        if std::env::var(KIND).is_ok_and(|k| k != kind.name()) {
            return;
        }
        match std::env::var(PART).as_deref() {
            Ok("flatten") => flatten(kind),
            Ok("clean") => clean_part(kind),
            Ok("interp") => interp_part(kind),
            Ok("rewrite") => rewrite_part(kind),
            Ok("trim") => trim_part(kind),
            Ok("rust") => rust_part(kind),
            Ok("rust-trim") => rust_trim_part(kind),
            Ok("rust-blanks") => rust_blanks_part(kind),
            _ => gates(kind),
        }
        std::fs::write(done, "").unwrap();
        return;
    }
    let exe = std::env::current_exe().unwrap();
    for &part in parts {
        let done =
            std::env::temp_dir().join(format!("sheaf-{test}-{part}-{}.done", std::process::id()));
        let status = Command::new(&exe)
            .args([test, "--exact", "--ignored", "--nocapture", "--quiet"])
            .env(OWN_PROCESS, &done)
            .env(PART, part)
            .env(KIND, kind.name())
            .status()
            .unwrap_or_else(|e| panic!("running {test} in its own process: {e}"));
        assert!(status.success(), "{test} ({part}) failed ({status})");
        assert!(
            std::fs::remove_file(&done).is_ok(),
            "{test} ran nothing in its own process: does `{test} --exact` still name it?"
        );
    }
}

/// Every row on the `kind` fixture but the flatten's, printed beside its
/// baseline. Each edit is undone after its rows, so each row edits the
/// file as opened.
fn gates(kind: Kind) {
    let path = fixture(kind);
    let dir = path.parent().expect("the fixture is in the gate directory");
    // The document is opened from a copy, so the incremental save can
    // write to its own file.
    let work = dir.join(format!("{}-{PAGES}-work.pdf", kind.name()));
    work_copy(&path, &work);
    let base = kind.baseline();
    let file_mb = mb(std::fs::metadata(&path).unwrap().len());
    let middle = PAGES / 2;
    let page = |width| Job::Page {
        width,
        rotation: Rotation::R0,
    };
    let mut rows = Vec::new();

    // The geometry walk: the cross-reference sections and the page table,
    // from bytes already interned, parsed again each run (slice 3; slice
    // 2's baseline is PDFium's page sizes).
    let bytes = sheaf_util::read_file(&path).unwrap();
    let file = || BlobKind::file(&path, None);
    let store = Store::new();
    let blob = store.intern(bytes.clone(), file()).unwrap();
    let (walk, _) = measure(RUNS, || timed(|| store.source(&blob).unwrap()).0);
    drop((blob, store));
    let walk_gate = match kind {
        Kind::Synthetic => Some(Duration::from_millis(100)),
        Kind::Heavy => Some(Duration::from_millis(250)),
        Kind::Scanned => None,
    };
    let gate = walk_gate.map_or(String::new(), |g| {
        format!("< {} ms, asserted", g.as_millis())
    });
    rows.push(Row::time("geometry walk", walk, base.walk_ms, gate));

    // Every page's content classified, as Remove Header/Footer and the
    // watermark pick their pages: each page's streams read, not kept,
    // its tokens read and its pagination artifacts found, on a source parsed afresh
    // each run, so nothing is remembered (slice 6). No baseline or gate.
    let (classify, _) = measure(RUNS, || {
        let store = Store::new();
        let blob = store.intern(bytes.clone(), file()).unwrap();
        let src = store.source(&blob).unwrap();
        timed(|| {
            for i in 0..src.page_count() {
                src.blocks(i).unwrap();
            }
        })
        .0
    });
    drop(bytes);
    rows.push(Row::time(
        "classify every page (blocks), cold",
        classify,
        f64::NAN,
        "",
    ));

    // Ready: open to edits enabled, as the app opens a file and every
    // headless caller does: the source read, the document started on its
    // pages, the facts read and the opened version made of them (slice 4).
    // The app's PDFium engine opens beside it for the first paint, and
    // isn't counted.
    let mut opened = None;
    let (ready, ready_mem) = measure(RUNS, || {
        drop(opened.take());
        let (t, o) = timed(|| sheaf_doc::open::file(&work, None).unwrap());
        opened = Some(o.doc);
        t
    });
    let mut doc = opened.expect("opened above");
    let ready_gate = (kind == Kind::Heavy).then_some(Duration::from_secs(1));
    let gate = ready_gate.map_or(String::new(), |g| format!("< {} s, asserted", g.as_secs()));
    rows.push(Row::time("ready", ready, base.ready_ms, gate));
    rows.push(Row::peak("ready", ready_mem, base.ready_rss_mb, ""));
    rows.push(Row::added("ready", ready_mem, base.ready_added_mb, ""));
    // The opened file's record, which the open synthesizes (slice 9): part
    // of ready, shown on its own.
    let primary = doc.primary().clone();
    let opened = doc.saved_record().expect("an opened file's record");
    let (file, stamp) = (opened.path.clone(), opened.stamp);
    let version = doc.current_version();
    let (record, _) = measure(QUICK_RUNS, || {
        let file = file.clone();
        timed(|| sheaf_doc::materialize::SaveRecord::opened(version, &primary, file, stamp)).0
    });
    rows.push(Row::time(
        "opened file's record (in ready)",
        record,
        f64::NAN,
        "",
    ));
    // A snapshot of the document, as a planner, a dialog or a plugin call
    // takes one, and the app at every change for plugins (slice 12): its
    // state's tables shared, not copied.
    let (snapshot, _) = measure(CHECK_RUNS, || timed(|| doc.snapshot()).0);
    rows.push(Row {
        what: "snapshot".into(),
        now: Some(snapshot.as_secs_f64() * 1e6),
        unit: "µs",
        baseline: f64::NAN,
        gate: format!("< {} µs, asserted", SNAPSHOT_GATE.as_micros()),
    });
    // What the app publishes for plugin calls at every change (slice 20): a
    // snapshot and what lowering a plugin's transaction needs.
    let (published, _) = measure(CHECK_RUNS, || timed(|| doc.published()).0);
    rows.push(Row {
        what: "published".into(),
        now: Some(published.as_secs_f64() * 1e6),
        unit: "µs",
        baseline: f64::NAN,
        gate: format!("< {} µs, asserted", SNAPSHOT_GATE.as_micros()),
    });

    // `Tx::check` of deleting every page, each named by its id, as a menu
    // asks before it offers an op (§6.3): every reference resolved and the
    // actor's capability checked, nothing lowered (slice 11). Duplicating
    // them is checked too: lowered, it would draw 7,000 page ids, and the
    // check draws none.
    let every: Vec<PageId> = doc.state().order().iter().copied().collect();
    let (delete_every, duplicate_every) = (delete(&every), duplicate(&every));
    let next = doc.ids_next();
    let tx = doc.tx(Actor::User);
    let (check, _) = measure(CHECK_RUNS, || timed(|| tx.check(&delete_every).unwrap()).0);
    let (check_duplicate, _) = measure(CHECK_RUNS, || {
        timed(|| tx.check(&duplicate_every).unwrap()).0
    });
    assert_eq!(doc.ids_next(), next, "Tx::check drew ids");
    drop((tx, delete_every, duplicate_every, every));
    rows.push(Row::time(
        "Tx::check, delete every page by id",
        check,
        f64::NAN,
        format!("< {} ms, asserted", CHECK_GATE.as_millis()),
    ));
    rows.push(Row::time(
        "Tx::check, duplicate every page by id",
        check_duplicate,
        f64::NAN,
        "no ids drawn, asserted",
    ));

    // The middle page at 1024 px: on a new engine, then again.
    let mut engine = None;
    let (cold, _) = measure(RUNS, || {
        drop(engine.take());
        let (t, e) = timed(|| {
            let e = PdfiumEngine::open_bytes(sheaf_util::read_file(&path).unwrap(), None).unwrap();
            e.render(PageIndex(middle), page(1024), PixelFormat::Bgra)
                .unwrap();
            e
        });
        engine = Some(e);
        t
    });
    let engine = engine.expect("opened above");
    let (warm, _) = measure(QUICK_RUNS, || {
        timed(|| {
            engine
                .render(PageIndex(middle), page(1024), PixelFormat::Bgra)
                .unwrap()
        })
        .0
    });
    drop(engine);
    rows.push(Row::time(
        "render 1024 px, cold (open + render)",
        cold,
        base.cold_render_ms,
        "",
    ));
    rows.push(Row::time(
        "render 1024 px, warm",
        warm,
        base.warm_render_ms,
        "",
    ));

    // The middle page with a header and recognized text, realized as the
    // screen's view of it opens its group (slice 13): its delta emitted
    // alone and its group's frame, put together as a section over the file
    // by a realizer that has seen nothing yet, its allocator made. Slice 2
    // left about 4.4 ms of the synthetic's realize + open + render gate for
    // it. No baseline.
    let middle_id = doc.page(middle as usize).unwrap();
    edit_middle(&mut doc, middle_id, 0);
    let screen = ViewInputs::screen();
    let (realize, _) = measure(QUICK_RUNS, || {
        let realizer = Realizer::new();
        timed(|| {
            let view = realizer.view(doc.state(), middle_id, &screen).unwrap();
            realizer.open(doc.state(), view.engine, &screen).unwrap()
        })
        .0
    });
    doc.undo().unwrap();
    rows.push(Row::time(
        "realize an edited page (emit + assemble), fresh",
        realize,
        f64::NAN,
        "",
    ));

    // Realize + open + render (slice 13's gate), through a pool whose
    // engines the next rows use.
    let pool = EnginePool::new(RenderEngine::Pdfium).unwrap();
    let realized = realize_open_render(&mut doc, middle, &pool);
    let realize_gate = kind.realize_gate();
    let ratio = realized.as_secs_f64() / warm.as_secs_f64();
    let gate = match realize_gate {
        Some(gate) => format!("< {} ms, asserted; ", gate.as_millis()),
        None => String::new(),
    };
    let gate = format!("{gate}{ratio:.1}× the warm render");
    rows.push(Row::time(
        "realize + open + render 1024 px, edited page",
        realized,
        f64::NAN,
        gate,
    ));

    // Engines after visiting 200 groups (slice 13), [`visit_groups`]: the
    // RSS the visits add is beyond the base engine, open above.
    let Visits {
        visited,
        heaviest: visits_heaviest,
        mem: visits_mem,
        groups_open,
    } = visit_groups(&mut doc, pool);
    rows.push(Row {
        what: format!("engines after {visited} groups, weighed at most"),
        now: Some(mb(visits_heaviest as u64)),
        unit: "MB",
        baseline: f64::NAN,
        gate: format!("≤ {} MB, asserted", SCREEN_BYTES >> 20),
    });
    rows.push(Row::added(
        &format!("engines after {visited} groups"),
        visits_mem,
        f64::NAN,
        format!("≤ {} MB, asserted", SCREEN_BYTES >> 20),
    ));
    rows.push(Row {
        what: format!("engines after {visited} groups, groups open"),
        now: Some(groups_open as f64),
        unit: "",
        baseline: f64::NAN,
        gate: format!("≤ {SCREEN_ENGINES}, asserted"),
    });

    // Find over every page through the text service (slice 14), one run
    // each, a walk taking seconds: "Draft", on no page of the file as
    // opened, every page read from its source; then with a header on every
    // page, which it finds once a page, each read from its delta's
    // objects. Neither opens an engine. No baseline or
    // gate.
    if kind != Kind::Scanned {
        for headed in [false, true] {
            if headed {
                let every = set_header(header("Draft <<1>>"), None);
                doc.commit_ops(vec![every], "header").unwrap();
            }
            let (took, hits, opened) = find_every_page(&doc, 0);
            assert_eq!(hits, if headed { PAGES as usize } else { 0 });
            let what = match headed {
                false => "Find over every page (text service), as opened",
                true => "Find over every page (text service), header on every page",
            };
            rows.push(Row::time(what, took, f64::NAN, ""));
            rows.push(Row {
                what: format!("{what}, rate"),
                now: Some(f64::from(PAGES) / took.as_secs_f64()),
                unit: "pages/s",
                baseline: f64::NAN,
                gate: String::new(),
            });
            rows.push(Row {
                what: format!("{what}, engines opened"),
                now: Some(opened as f64),
                unit: "",
                baseline: f64::NAN,
                gate: String::new(),
            });
        }
        doc.undo().unwrap();
    }

    // Previews of the pages from the middle on, as the thumbnail strip
    // renders them.
    let engine = PdfiumEngine::open_bytes(sheaf_util::read_file(&path).unwrap(), None).unwrap();
    let (fill, ()) = timed(|| {
        for i in middle..middle + FILL {
            engine
                .render(PageIndex(i), page(PREVIEW_W), PixelFormat::Bgra)
                .unwrap();
        }
    });
    drop(engine);
    rows.push(Row {
        what: format!("{FILL} previews at 320 px"),
        now: Some(f64::from(FILL) / fill.as_secs_f64()),
        unit: "pages/s",
        baseline: base.fill_pages_per_s,
        gate: String::new(),
    });

    // An incremental save of one mark, as the app saves to the file it
    // opened (slice 10): planned, an Append onto the file in place, then
    // abandoned and the file cut back. Asserted on the scanned fixture.
    doc.commit_ops(vec![add(middle_id, &square(0))], "mark")
        .unwrap();
    let gate = match kind {
        Kind::Scanned => format!("< {INCREMENTAL_GATE_MS} ms, asserted"),
        _ => String::new(),
    };
    let (incremental, incremental_rows) = incremental_rows(&mut doc, &work, Some(base), gate);
    rows.extend(incremental_rows);
    doc.undo().unwrap();

    // An incremental save that writes form keys: a one-page form inserted
    // at the end, which an Append writes with the form, so its form check
    // reads the whole file and the section (`forms::check_latest`, slice
    // 10's review). Informational: the plan gates only one mark.
    let form = dir.join("one-field-form.pdf");
    let mut f = sheaf_doc::forms::fixture::Form::new(1);
    f.text("field", 0, sheaf_doc::forms::fixture::row(0));
    std::fs::write(&form, f.bytes()).unwrap();
    let (src, _) = doc.store().read_file(&form, None).unwrap();
    let one = insert(&src, [0], "one-field-form.pdf", None);
    doc.commit_ops(vec![one], "form").unwrap();
    let (with_form, with_form_mem) = measure(RUNS, || planned_and_put_back(&mut doc, &work));
    doc.undo().unwrap();
    rows.push(Row::time(
        "incremental save, a one-page form",
        with_form,
        f64::NAN,
        "",
    ));
    rows.push(Row::added(
        "incremental save, a one-page form",
        with_form_mem,
        f64::NAN,
        "",
    ));

    // An incremental save of every page turned, each page holding a
    // connector of one group, so each page's turn takes the group into the
    // section (slice 12's review: once for the group, not once a page).
    // Informational.
    let ids: Vec<PageId> = doc.state().order().iter().copied().collect();
    let pairs = ids.as_chunks::<2>().0.iter().map(|&[a, b]| connector(a, b));
    doc.commit_ops(pairs.collect(), "connectors").unwrap();
    doc.commit_ops(vec![rotate(&ids, Turn::Quarter)], "turn")
        .unwrap();
    let (turned, _) = measure(RUNS, || planned_and_put_back(&mut doc, &work));
    doc.undo().unwrap();
    doc.undo().unwrap();
    rows.push(Row::time(
        "incremental save, all turned, a connector each",
        turned,
        f64::NAN,
        "",
    ));

    // The recovery sidecar of one mark, an Append section against the
    // file. Informational.
    doc.commit_ops(vec![add(middle_id, &square(1))], "mark")
        .unwrap();
    let input = doc.recovery_input();
    let (file, stamp) = (doc.file()).map(|(f, s)| (f.clone(), *s)).unwrap();
    let mut sidecar = 0;
    let (recovery, recovery_mem) = measure(RUNS, || {
        let (t, n) =
            timed(|| sheaf_doc::recovery::write(&input, &file, &stamp, &NoProgress).unwrap());
        sidecar = n;
        t
    });
    sheaf_doc::recovery::discard(&work);
    drop(input);
    doc.undo().unwrap();
    rows.push(Row::time(
        "recovery sidecar, one mark (Append section)",
        recovery,
        f64::NAN,
        "",
    ));
    rows.push(Row::peak("recovery sidecar", recovery_mem, f64::NAN, ""));
    rows.push(Row {
        what: "recovery sidecar written".into(),
        now: Some(sidecar as f64 / 1024.0),
        unit: "KB",
        baseline: f64::NAN,
        gate: String::new(),
    });

    // The writer, `materialize` from slice 9, beside slice 2's.
    let mut written = 0;
    let (rewrite, rewrite_mem) = measure(RUNS, || {
        let (t, bytes) = timed(|| sheaf_doc::save::rewrite(&doc).unwrap());
        written = bytes.len();
        t
    });
    // Its gate is asserted against slice 8's writer in a process of its
    // own (`rewrite_part`), where nothing run before it holds memory.
    let gate = if kind == Kind::Scanned {
        ""
    } else {
        "slice 9's: in its own process"
    };
    rows.push(Row::time("Rewrite", rewrite, base.rewrite_ms, gate));
    rows.push(Row::peak("Rewrite", rewrite_mem, base.rewrite_rss_mb, ""));
    rows.push(Row::added(
        "Rewrite",
        rewrite_mem,
        base.rewrite_added_mb,
        gate,
    ));
    rows.push(Row {
        what: "Rewrite, the file written".into(),
        now: Some(mb(written as u64)),
        unit: "MB",
        baseline: base.rewrite_out_mb,
        gate: String::new(),
    });

    // A watermark on every page, as the Watermark dialog sets it (slice
    // 16): one op over the document, laid out on each page when a save or
    // an overlay writes it, so the commit touches no page. Then with an
    // image background under every page too: the Rewrite that draws both,
    // the Append onto the file as opened, and the census of the Rewrite's
    // pages, asserted: what their resources name that the file's didn't
    // is one image, one font and one graphics state, and the pages have
    // one resources dictionary for each the file's pages had. No baseline.
    let (commit_watermark, _) = measure(QUICK_RUNS, || {
        let (t, ()) = timed(|| {
            doc.commit_ops(vec![every_watermark()], "Watermark")
                .unwrap();
        });
        doc.undo().unwrap();
        t
    });
    rows.push(Row::time(
        "watermark all pages, commit",
        commit_watermark,
        f64::NAN,
        "",
    ));
    let image = background_image(&doc);
    let ops = vec![every_watermark(), image_background(&image)];
    doc.commit_ops(ops, "Watermarks").unwrap();
    let mut watermarked_mb = 0.0;
    let (watermarked_rewrite, _) = measure(RUNS, || {
        let (t, bytes) = timed(|| sheaf_doc::save::rewrite(&doc).unwrap());
        watermarked_mb = mb(bytes.len() as u64);
        t
    });
    let written = sheaf_doc::save::rewrite(&doc).unwrap();
    // That file opened again, its watermark and background found: ready,
    // with every page's streams' dictionaries read for their markers.
    let marked = dir.join(format!("{}-{PAGES}-watermarked.pdf", kind.name()));
    std::fs::write(&marked, &written).unwrap();
    let census = Census::of(doc.primary(), written);
    let (found_ready, _) = measure(QUICK_RUNS, || {
        let (t, opened) = timed(|| sheaf_doc::open::file(&marked, None).unwrap());
        assert_eq!(opened.doc.state().generators().len(), 2, "both found");
        t
    });
    std::fs::remove_file(&marked).unwrap();
    let (watermarked_append, _) = measure(RUNS, || planned_and_put_back(&mut doc, &work));
    doc.undo().unwrap();
    drop(image);
    let what = "watermark + image background, all pages";
    rows.push(Row::time(
        &format!("{what}, Rewrite"),
        watermarked_rewrite,
        f64::NAN,
        "",
    ));
    rows.push(Row {
        what: format!("{what}, Rewrite, the file written"),
        now: Some(watermarked_mb),
        unit: "MB",
        baseline: f64::NAN,
        gate: String::new(),
    });
    rows.push(Row::time(
        &format!("{what}, Append"),
        watermarked_append,
        f64::NAN,
        "",
    ));
    rows.push(Row::time(
        &format!("{what}, ready, found again"),
        found_ready,
        f64::NAN,
        "",
    ));
    rows.extend(census.rows());

    // Crop every page by half an inch a side, as the Crop Pages dialog
    // does from slice 15: one op over every page's boxes, in a transaction
    // made on the version the dialog opened on, committed by value
    // (`Stale::Validate`). No copy is made, and no engine opens.
    let ids: Vec<PageId> = doc.state().order().iter().copied().collect();
    let half_inch = HALF_INCH;
    let (all, _) = measure(RUNS, || {
        let opened = doc.snapshot();
        let (t, ()) = timed(|| cropped(&mut doc, &opened, &ids, half_inch));
        doc.undo().unwrap();
        t
    });
    let crop_gate = format!("< {} ms, asserted", CROP_GATE.as_millis());
    rows.push(Row::time("crop all pages", all, base.crop_ms, &crop_gate));
    // The crop as its dialog lands it (slice 12): made on the version the
    // dialog opened on, and committed after the user deleted the last
    // page, by value: each slot it changes checked against the version it
    // lands on, then the post-merge check. Every page but the deleted one
    // is cropped.
    let opened = doc.snapshot();
    let last = *ids.last().expect("the fixture has pages");
    let kept = &ids[..ids.len() - 1];
    let (validated, _) = measure(RUNS, || {
        doc.commit_ops(vec![delete(&[last])], "Delete page")
            .unwrap();
        let (t, ()) = timed(|| cropped(&mut doc, &opened, kept, half_inch));
        doc.undo().unwrap();
        doc.undo().unwrap();
        t
    });
    drop(opened);
    rows.push(Row::time(
        "crop all pages, validated after a delete",
        validated,
        base.crop_ms,
        crop_gate,
    ));

    // The thumbnail strip (slice 13's gate), [`strip`].
    let Strip {
        rate: strip_rate,
        heaviest: strip_heaviest,
        mem: strip_mem,
    } = strip(&mut doc, RenderEngine::Pdfium);
    let gate = match kind {
        Kind::Scanned => String::new(),
        _ => format!("≥ {STRIP_GATE} pages/s, asserted"),
    };
    rows.push(Row {
        what: format!("thumbnail strip, crop + watermark + header, {PREVIEW_W} px"),
        now: Some(strip_rate),
        unit: "pages/s",
        baseline: kind.strip_pages_per_s(),
        gate,
    });
    let gate = match kind {
        Kind::Scanned => String::new(),
        _ => format!("≤ {} MB, asserted", SCREEN_BYTES >> 20),
    };
    rows.push(Row {
        what: "thumbnail strip, engines weighed at most".into(),
        now: Some(mb(strip_heaviest as u64)),
        unit: "MB",
        baseline: f64::NAN,
        gate,
    });
    let gate = match kind {
        Kind::Scanned => String::new(),
        _ => format!("≤ {} MB, asserted", SCREEN_BYTES >> 20),
    };
    rows.push(Row::added("thumbnail strip", strip_mem, f64::NAN, gate));

    // Bates numbers on every page, as the app applies them, and the
    // Rewrite that draws them. Each apply is a first one, on the file
    // opened afresh (untimed).
    let mut bates = header("");
    bates.texts[5] = "<<bates>>".into();
    bates.bates = Some(BatesSpec {
        prefix: "GATE".into(),
        ..Default::default()
    });
    let (apply, _) = measure(RUNS, || {
        let mut fresh = sheaf_doc::open::file(&work, None).unwrap().doc;
        let (t, ()) = timed(|| set_header_footer(&mut fresh, &bates));
        drop(fresh);
        t
    });
    set_header_footer(&mut doc, &bates);
    let (drawn, _) = measure(RUNS, || timed(|| sheaf_doc::save::rewrite(&doc).unwrap()).0);
    // What that Rewrite's pages name that the file's didn't: the header's
    // one font, which every page's block shares.
    let bates_census = Census::of(doc.primary(), sheaf_doc::save::rewrite(&doc).unwrap());
    drop(doc);
    rows.push(Row::time(
        "Bates apply, all pages",
        apply,
        base.bates_apply_ms,
        format!("< {} ms, asserted", BATES_GATE.as_millis()),
    ));
    rows.push(Row::time(
        "Bates, the Rewrite that draws it",
        drawn,
        base.bates_rewrite_ms,
        "",
    ));
    rows.push(Row {
        what: "Bates, census: fonts added".into(),
        now: Some(bates_census.fonts.len() as f64),
        unit: "",
        baseline: f64::NAN,
        gate: "1, asserted".into(),
    });

    // Recognized text on every page, as an OCR run's layers land (slice
    // 18): set on every page in one transaction, on the file opened afresh
    // (untimed), so the lowering reads each page's blocks cold to find the
    // text it holds; then the Append that writes it as the app saves, the
    // section it writes, and the census of the file it leaves: one
    // glyphless font, and one block of recognized text a page. No
    // baseline.
    let layer = Arc::new(ocr_layer(0));
    let (recognized, _) = measure(RUNS, || {
        let mut fresh = sheaf_doc::open::file(&work, None).unwrap().doc;
        let ops = every_page_recognized(&fresh, &layer);
        let (t, ()) = timed(|| {
            fresh.commit_ops(ops, "OCR").unwrap();
        });
        drop(fresh);
        t
    });
    let mut recognizing = sheaf_doc::open::file(&work, None).unwrap().doc;
    let ops = every_page_recognized(&recognizing, &layer);
    recognizing.commit_ops(ops, "OCR").unwrap();
    let mut ocr_section = 0;
    let (ocr_append, ocr_mem) = measure(RUNS, || {
        let (t, n) = planned_section(&mut recognizing, &work);
        ocr_section = n;
        t
    });
    let (_, _, appended) =
        planned_save(&mut recognizing, &work, |file| std::fs::read(file).unwrap());
    let ocr_census = Census::of(recognizing.primary(), appended);
    drop((recognizing, layer));
    let what = "recognized text, all pages";
    rows.push(Row::time(
        &format!("{what}, one Tx (blocks read cold)"),
        recognized,
        f64::NAN,
        "",
    ));
    rows.push(Row::time(
        &format!("{what}, Append"),
        ocr_append,
        f64::NAN,
        "",
    ));
    rows.push(Row::added(
        &format!("{what}, Append"),
        ocr_mem,
        f64::NAN,
        "",
    ));
    rows.push(Row {
        what: format!("{what}, the section"),
        now: Some(mb(ocr_section)),
        unit: "MB",
        baseline: f64::NAN,
        gate: String::new(),
    });
    rows.extend(ocr_census.ocr_rows());

    // Proposal 8's verdict (slice 17), live page numbers kept (Greg,
    // 2026-10-22): "Page <<1>> of <<N>>" set on every page, a page drawn
    // before any save (the first everyday trigger); saved to the work
    // copy, then the first half of the pages moved after the second by one
    // move (which keeps them in document order, so no one move reverses
    // them), which lays every page's number out again: the Append that
    // writes it as the app saves (planned, a live redraw, and written),
    // the section it writes, and a moved page drawn; and the move undone
    // and the first page deleted (the second trigger), a page drawn. Each
    // draw is at 1024 px through the engine pool, each run in a group none
    // drew before (`first_drawn`). In the session that saved it, the
    // blocks the move draws are numbered in the file already (another
    // page's before), so the section is the pages and the tree; the same
    // move on the file opened afresh, whose record knows its blocks only as
    // the file's objects, writes every block anew, and its delete is drawn
    // too.
    let mut live = sheaf_doc::open::file(&work, None).unwrap().doc;
    let mut paged = header("");
    paged.texts[4] = "Page <<1>> of <<N>>".into();
    set_header_footer(&mut live, &paged);
    let set_drawn = first_drawn(&live, RenderEngine::Pdfium);
    let how = sheaf_doc::materialize::SaveHow::Planned;
    sheaf_doc::materialize::save_with(&mut live, &work, how, &AskAnswers::default(), &NoProgress)
        .unwrap();
    let half: Vec<PageId> = (live.state().order().iter())
        .take(PAGES as usize / 2)
        .copied()
        .collect();
    live.commit_ops(vec![move_pages(&half, None)], "Move")
        .unwrap();
    let mut section = 0;
    let (reorder, reorder_mem) = measure(RUNS, || {
        let (t, n) = planned_section(&mut live, &work);
        section = n;
        t
    });
    let moved = first_drawn(&live, RenderEngine::Pdfium);
    live.undo().unwrap();
    let first = live.state().order()[0];
    live.commit_ops(vec![delete(&[first])], "Delete").unwrap();
    let deleted = first_drawn(&live, RenderEngine::Pdfium);
    drop(live);
    let mut reopened = sheaf_doc::open::file(&work, None).unwrap().doc;
    let half: Vec<PageId> = (reopened.state().order().iter())
        .take(PAGES as usize / 2)
        .copied()
        .collect();
    reopened
        .commit_ops(vec![move_pages(&half, None)], "Move")
        .unwrap();
    let mut reopened_section = 0;
    let (reopened_reorder, reopened_mem) = measure(RUNS, || {
        let (t, n) = planned_section(&mut reopened, &work);
        reopened_section = n;
        t
    });
    reopened.undo().unwrap();
    let first = reopened.state().order()[0];
    reopened
        .commit_ops(vec![delete(&[first])], "Delete")
        .unwrap();
    let reopened_deleted = first_drawn(&reopened, RenderEngine::Pdfium);
    drop(reopened);
    let what = "\"Page n of N\" on all pages";
    let moved_what = format!("{what}, all moved after a save");
    let opened_what = format!("{moved_what}, the file opened again");
    let live_rows = LiveRows::of(kind);
    rows.push(Row::time(
        &format!("{what}, set, unsaved: a page drawn 1024 px"),
        set_drawn,
        f64::NAN,
        live_rows.draw(LiveRow::SetDrawn),
    ));
    rows.push(Row::time(
        &format!("{moved_what}, Append"),
        reorder,
        f64::NAN,
        live_rows.append(LiveRow::Reorder),
    ));
    rows.push(Row::added(
        &format!("{moved_what}, Append"),
        reorder_mem,
        f64::NAN,
        "",
    ));
    rows.push(Row {
        what: format!("{moved_what}, the section"),
        now: Some(mb(section)),
        unit: "MB",
        baseline: f64::NAN,
        gate: format!("≤ {REORDER_SECTION_MB} MB, asserted"),
    });
    rows.push(Row::time(
        &format!("{moved_what}: a moved page drawn 1024 px"),
        moved,
        f64::NAN,
        live_rows.draw(LiveRow::MovedDrawn),
    ));
    rows.push(Row::time(
        &format!("{what}, one deleted after a save: a page drawn 1024 px"),
        deleted,
        f64::NAN,
        live_rows.draw(LiveRow::DeletedDrawn),
    ));
    rows.push(Row::time(
        &format!("{opened_what}, Append"),
        reopened_reorder,
        f64::NAN,
        live_rows.append(LiveRow::ReopenedReorder),
    ));
    rows.push(Row::added(
        &format!("{opened_what}, Append"),
        reopened_mem,
        f64::NAN,
        "",
    ));
    rows.push(Row {
        what: format!("{opened_what}, the section"),
        now: Some(mb(reopened_section)),
        unit: "MB",
        baseline: f64::NAN,
        gate: format!("≤ {REORDER_SECTION_MB} MB, asserted"),
    });
    rows.push(Row::time(
        &format!("{what}, one deleted, the file opened again: a page drawn 1024 px"),
        reopened_deleted,
        f64::NAN,
        live_rows.draw(LiveRow::ReopenedDeletedDrawn),
    ));

    std::fs::remove_file(&work).unwrap();
    if kind != Kind::Scanned {
        rows.extend(aes_256_rows(kind, &path));
    }

    print_table(
        &format!("{} 7k: {}, {file_mb:.1} MB", kind.name(), path.display()),
        "slice 2",
        &rows,
    );
    if let Some(gate) = walk_gate {
        assert!(
            walk < gate,
            "the geometry walk took {walk:?}, over {gate:?}"
        );
    }
    if let Some(gate) = ready_gate {
        assert!(ready < gate, "ready took {ready:?}, over {gate:?}");
    }
    assert!(
        check < CHECK_GATE,
        "Tx::check of deleting every page took {check:?}, over {CHECK_GATE:?}"
    );
    assert!(
        snapshot < SNAPSHOT_GATE,
        "a snapshot took {snapshot:?}, over {SNAPSHOT_GATE:?}"
    );
    assert!(
        published < SNAPSHOT_GATE,
        "publishing for plugins took {published:?}, over {SNAPSHOT_GATE:?}"
    );
    if kind == Kind::Scanned {
        assert!(
            ms(incremental) < INCREMENTAL_GATE_MS,
            "the incremental save of one mark took {incremental:?}, over {INCREMENTAL_GATE_MS} ms"
        );
    }
    if let Some(gate) = realize_gate {
        assert!(
            realized < gate,
            "realize + open + render took {realized:?}, over {gate:?}"
        );
    }
    census.assert();
    assert!(
        apply < BATES_GATE,
        "Bates numbers on every page took {apply:?}, over {BATES_GATE:?}"
    );
    assert_eq!(
        bates_census.fonts.len(),
        1,
        "the fonts the Bates numbers' Rewrite added"
    );
    ocr_census.assert_ocr();
    let section = section.max(reopened_section);
    assert!(
        mb(section) <= REORDER_SECTION_MB,
        "the Append of every page moved under \"Page n of N\" wrote {:.2} MB",
        mb(section)
    );
    live_rows.assert_append(LiveRow::Reorder, reorder);
    live_rows.assert_append(LiveRow::ReopenedReorder, reopened_reorder);
    live_rows.assert_draw(LiveRow::SetDrawn, set_drawn);
    live_rows.assert_draw(LiveRow::MovedDrawn, moved);
    live_rows.assert_draw(LiveRow::DeletedDrawn, deleted);
    live_rows.assert_draw(LiveRow::ReopenedDeletedDrawn, reopened_deleted);
    assert!(
        all < CROP_GATE,
        "a crop of every page took {all:?}, over {CROP_GATE:?}"
    );
    assert!(
        validated < CROP_GATE,
        "a crop of every page validated after a delete took {validated:?}, over {CROP_GATE:?}"
    );
    assert!(
        visits_heaviest <= SCREEN_BYTES,
        "the screen's engines weighed {:.1} MB visiting {visited} groups",
        mb(visits_heaviest as u64)
    );
    assert!(
        groups_open <= SCREEN_ENGINES,
        "{groups_open} group engines open after {visited} groups"
    );
    if let Some(mem) = visits_mem {
        let added = mem.peak.saturating_sub(mem.start);
        assert!(
            added <= SCREEN_BYTES as u64,
            "visiting {visited} groups added {:.1} MB",
            mb(added)
        );
    }
    if kind != Kind::Scanned {
        assert!(
            strip_rate >= STRIP_GATE,
            "the thumbnail strip filled at {strip_rate:.0} pages/s, under {STRIP_GATE}"
        );
        assert!(
            strip_heaviest <= SCREEN_BYTES,
            "the strip's engines weighed {:.1} MB",
            mb(strip_heaviest as u64)
        );
        // What the engines hold beyond the pool's estimate, as the visits'
        // row: the strip's pool opens no base engine, every page being in a
        // group.
        if let Some(mem) = strip_mem {
            let added = mem.peak.saturating_sub(mem.start);
            assert!(
                added <= SCREEN_BYTES as u64,
                "the thumbnail strip added {:.1} MB",
                mb(added)
            );
        }
    }
}

/// Find for "Draft" over every page of `doc` as the app's Find walks it
/// (slice 14): through views and a text of their own, under the screen's
/// inputs, with the engines of its first `pinned` groups drawn and pinned
/// first, as panes and the strip pin theirs. The time to its end, the
/// matches found, and the engines the views' pool opened while it walked:
/// none, as text asks no engine (M18 slice 27).
fn find_every_page(doc: &Document, pinned: usize) -> (Duration, usize, usize) {
    let pool = EnginePool::new(RenderEngine::Pdfium).unwrap();
    let views = Views::new(pool.clone());
    let keys = (0..pinned)
        .map(|g| drawn(&views, doc, doc.page(g * GROUP as usize).unwrap(), 1024))
        .collect();
    pool.pin(pool.owner(), keys);
    let before = pool.opened();
    let text = Text::new(views.realizer().clone());
    let q = Query::literal("Draft", false).unwrap();
    let walk = text.search(doc.state(), q, &ViewInputs::screen());
    let (took, told) = timed(|| block_on(walk.collect::<Vec<Found>>()));
    assert!(
        matches!(told.last(), Some(Found::Done)),
        "Find ran to its end"
    );
    let hits = (told.iter())
        .map(|found| match found {
            Found::Hits { hits, .. } => hits.len(),
            _ => 0,
        })
        .sum();
    let opened = pool.opened() - before;
    assert_eq!(opened, 0, "Find opened engines");
    (took, hits, opened)
}

/// Find for "Draft" over every page of `doc` as opened, each read from its
/// source, by a text of its own: the time to its end, and the memory over
/// it, whose end is what's resident once the walk is done and the
/// allocator's free pages are handed back, the document still held: what a
/// Find leaves a document holding, its sources' fonts among it (M18 slice
/// 27).
fn find_as_opened(doc: &Document) -> (Duration, Option<Mem>) {
    let text = Text::new(Arc::new(Realizer::new()));
    let q = Query::literal("Draft", false).unwrap();
    let ((took, told), mem) = with_mem(|| {
        let walk = text.search(doc.state(), q, &ViewInputs::screen());
        let walked = timed(|| block_on(walk.collect::<Vec<Found>>()));
        release_free_memory();
        walked
    });
    assert!(
        matches!(told.last(), Some(Found::Done)),
        "Find ran to its end"
    );
    (took, mem)
}

/// The middle page `middle` of `doc` with a header and recognized text,
/// told apart by `run`.
fn edit_middle(doc: &mut Document, middle: PageId, run: usize) {
    let mut ops = vec![set_header(
        header(&format!("Draft {run} <<1>>")),
        Some(&[middle]),
    )];
    ops.extend(ocr([(middle, Arc::new(ocr_layer(run)))]));
    doc.commit_ops(ops, "header").unwrap();
}

/// Realize + open + render (slice 13's gate), the median: page `middle` of
/// `doc` edited ([`edit_middle`]) and drawn at 1024 px as the page view
/// draws it, through `pool` with the file's base engine warm (a neighbour
/// drawn from it first), each run a new edit, so a new group engine, and a
/// realizer that has seen nothing: the view, the overlay's emission and
/// assembly on the pool's worker, the group engine's open and its first
/// render. Each edit is undone.
fn realize_open_render(doc: &mut Document, middle: u32, pool: &EnginePool<EngineKey>) -> Duration {
    let middle_id = doc.page(middle as usize).unwrap();
    let neighbour = doc.page(middle as usize + 1).unwrap();
    drawn(&Views::new(pool.clone()), doc, neighbour, 1024);
    let mut run = 0;
    let (realized, _) = measure(QUICK_RUNS, || {
        run += 1;
        edit_middle(doc, middle_id, run);
        let views = Views::new(pool.clone());
        let (t, engine) = timed(|| drawn(&views, doc, middle_id, 1024));
        assert!(
            matches!(engine, EngineKey::Group(..)),
            "the edited page drew from {engine:?}"
        );
        doc.undo().unwrap();
        t
    });
    realized
}

/// The groups [`visit_groups`] drew a page of.
struct Visits {
    visited: usize,
    /// The most the screen's engines weighed after any of them.
    heaviest: usize,
    /// The memory over them, its end with their last engines open.
    mem: Option<Mem>,
    /// The group engines open after them.
    groups_open: usize,
}

/// Every group of `doc` visited, [`VISITS`] times (slice 13): a header on
/// every page, so each renders from its group's overlay, then the first
/// page of each of the 55 groups drawn as the page view draws it, under
/// four header texts in turn: 220 group engines opened through `pool` in
/// the screen's budget, by a realizer of their own, the screen's engines
/// weighed after each. The headers are undone, and the pool ends.
fn visit_groups(doc: &mut Document, pool: EnginePool<EngineKey>) -> Visits {
    let views = Views::new(pool.clone());
    let groups = PAGES.div_ceil(GROUP) as usize;
    let mut heaviest = 0;
    let ((), mem) = with_mem(|| {
        for text in 0..VISITS {
            let every = set_header(header(&format!("Draft {text} <<1>>")), None);
            doc.commit_ops(vec![every], "header").unwrap();
            for g in 0..groups {
                let first = doc.page(g * GROUP as usize).unwrap();
                drawn(&views, doc, first, 1024);
                heaviest = heaviest.max(pool.weighed(Budget::Screen));
            }
        }
    });
    let engines = pool.open_engines();
    drop((views, pool));
    for _ in 0..VISITS {
        doc.undo().unwrap();
    }
    Visits {
        visited: VISITS * groups,
        heaviest,
        mem,
        groups_open: (engines.iter())
            .filter(|e| matches!(e, EngineKey::Group(..)))
            .count(),
    }
}

/// The thumbnail strip filled by [`strip`].
struct Strip {
    /// Pages a second.
    rate: f64,
    /// The most the screen's engines weighed after any group.
    heaviest: usize,
    /// The memory over the fill, its end with the engines still open.
    mem: Option<Mem>,
}

/// The thumbnail strip of `doc` filled by `engine` (slice 13's gate):
/// every page cropped, a watermark on every page (slice 16) and a header
/// on all of them, its blocks laid out on each (slice 17), then every
/// page's preview in order as the strip draws them, through a pool of its
/// own whose two panes pin their groups (12 and 13, 26 and 27, as slice 2
/// measured it). Each group's overlay is realized when its first page is
/// drawn, by a realizer that has seen nothing, so its assembly is in the
/// time. The screen's engines are weighed after each group. The edits are
/// undone.
fn strip(doc: &mut Document, engine: RenderEngine) -> Strip {
    let ids: Vec<PageId> = doc.state().order().iter().copied().collect();
    let snap = doc.snapshot();
    cropped(doc, &snap, &ids, HALF_INCH);
    drop(snap);
    doc.commit_ops(vec![every_watermark()], "Watermark")
        .unwrap();
    let mut paged = header("");
    paged.texts[1] = "Draft".into();
    paged.texts[4] = "Page <<1>> of <<N>>".into();
    set_header_footer(doc, &paged);
    let pool = EnginePool::new(engine).unwrap();
    let views = Views::new(pool.clone());
    for groups in [[12, 13], [26, 27]] {
        let shown = groups.map(|g| ids[g * GROUP as usize]);
        let keys = (shown.iter())
            .map(|&id| drawn(&views, doc, id, 1024))
            .collect();
        pool.pin(pool.owner(), keys);
    }
    let mut heaviest = 0;
    let ((took, ()), mem) = with_mem(|| {
        timed(|| {
            for (i, &id) in ids.iter().enumerate() {
                drawn(&views, doc, id, PREVIEW_W);
                if (i + 1) % GROUP as usize == 0 || i + 1 == ids.len() {
                    heaviest = heaviest.max(pool.weighed(Budget::Screen));
                }
            }
        })
    });
    drop((views, pool));
    for _ in 0..3 {
        doc.undo().unwrap();
    }
    Strip {
        rate: f64::from(PAGES) / took.as_secs_f64(),
        heaviest,
        mem,
    }
}

/// A page of `doc`, whose every page a live header numbers, drawn at 1024
/// px as the page view draws it, through a pool of its own once a first
/// page was: the median, each run a page in a group none drew before, by a
/// realizer that has seen nothing, so its group is realized (every page of
/// it laid out anew: set, moved or renumbered), its engine opened and the
/// page rendered cold (proposal 8's draw, and the everyday triggers').
fn first_drawn(doc: &Document, engine: RenderEngine) -> Duration {
    let pool = EnginePool::new(engine).unwrap();
    let ids: Vec<PageId> = doc.state().order().iter().copied().collect();
    drawn(&Views::new(pool.clone()), doc, ids[0], 1024);
    let mut run = 0;
    let (t, _) = measure(QUICK_RUNS, || {
        run += 1;
        let page = ids[run * 7 * GROUP as usize];
        let views = Views::new(pool.clone());
        let (t, engine) = timed(|| drawn(&views, doc, page, 1024));
        assert!(
            matches!(engine, EngineKey::Group(..)),
            "the page drew from {engine:?}"
        );
        t
    });
    t
}

/// The incremental save of one mark and the Rewrite on [`aes_256`]'s copy
/// of the `kind` fixture, opened with its password, so every object they
/// write is encrypted, an AES IV a keyed hash of the object's key (slices
/// 7 and 10). Neither has a baseline or a gate: the plain rows are what
/// they cost beside.
fn aes_256_rows(kind: Kind, fixture: &Path) -> Vec<Row> {
    let encrypted = aes_256(kind, fixture);
    let work = fixture.with_file_name(format!("{}-{PAGES}-aes256-work.pdf", kind.name()));
    work_copy(&encrypted, &work);
    let mut doc = sheaf_doc::open::file(&work, Some(USER)).unwrap().doc;
    let snap = doc.snapshot();
    assert!(snap.primary.crypt().is_some(), "the copy isn't encrypted");
    let page = doc.page(PAGES as usize / 2).unwrap();
    doc.commit_ops(vec![add(page, &square(0))], "mark").unwrap();
    let (_, mut rows) = incremental_rows(&mut doc, &work, None, String::new());
    // The file as opened, written whole.
    let from = ExportFrom {
        snap,
        cx: doc.lower_cx(Actor::User),
    };
    let answers = sheaf_doc::export::PRINT_ANSWERS;
    let (rewrite, _) = measure(RUNS, || {
        let e = Export::whole(from.clone(), Out::Bytes);
        timed(|| sheaf_doc::export::run(e, &answers, &NoProgress).unwrap()).0
    });
    drop((from, doc));
    std::fs::remove_file(&work).unwrap();
    rows.push(Row::time("Rewrite, AES-256", rewrite, f64::NAN, ""));
    rows
}

/// The incremental save's rows for `doc`, a document with one mark more
/// than its file at `work` (slice 10), beside `base`'s when it's slice 2's
/// fixture, `gate` on its time: the save as the app makes it
/// ([`planned_and_put_back`]), the median of [`INCREMENTAL_RUNS`], with its
/// peak and added RSS; then the same save's section made in memory
/// ([`section_in_memory`]), and the rest, writing it in place: the stamp
/// checked again, the journal written, the section appended, the journal
/// removed, and the four syncs of the file, the journal and their
/// directory between. The save's median time too, for the gate.
fn incremental_rows(
    doc: &mut Document,
    work: &Path,
    base: Option<&Baseline>,
    gate: String,
) -> (Duration, Vec<Row>) {
    let (saved, mem) = measure(INCREMENTAL_RUNS, || planned_and_put_back(doc, work));
    let (section, _) = measure(INCREMENTAL_RUNS, || section_in_memory(doc, work));
    let writing = saved.saturating_sub(section);
    let what = match base {
        Some(_) => "incremental save, one mark",
        None => "incremental save, one mark, AES-256",
    };
    let baseline = |b: fn(&Baseline) -> f64| base.map_or(f64::NAN, b);
    let mut rows = vec![Row::time(what, saved, baseline(|b| b.incremental_ms), gate)];
    if base.is_some() {
        rows.push(Row::peak(
            "incremental save",
            mem,
            baseline(|b| b.incremental_rss_mb),
            "",
        ));
        rows.push(Row::added(
            "incremental save",
            mem,
            baseline(|b| b.incremental_added_mb),
            "",
        ));
    }
    rows.push(Row::time("  its section, in memory", section, f64::NAN, ""));
    rows.push(Row::time(
        "  writing it in place (journal, syncs)",
        writing,
        f64::NAN,
        "",
    ));
    rows.push(Row {
        what: "  writing it in place, of the save".into(),
        now: Some(100.0 * writing.as_secs_f64() / saved.as_secs_f64()),
        unit: "%",
        baseline: f64::NAN,
        gate: String::new(),
    });
    (saved, rows)
}

/// How long one save of `doc`'s current version to `work`, its file, takes
/// as the app saves (`save_input`, `plan`, `write_file`): planned, which
/// must be an Append onto the file, and written so. The save is then
/// abandoned, and the file cut back to what it was, its time too, so its
/// record's stamp holds again.
fn planned_and_put_back(doc: &mut Document, work: &Path) -> Duration {
    planned_section(doc, work).0
}

/// [`planned_and_put_back`], and the bytes the Append wrote after the
/// file.
fn planned_section(doc: &mut Document, work: &Path) -> (Duration, u64) {
    let (t, section, ()) = planned_save(doc, work, |_| ());
    (t, section)
}

/// [`planned_section`], and what `look` makes of the file as the save
/// left it, before it's cut back.
fn planned_save<T>(
    doc: &mut Document,
    work: &Path,
    look: impl FnOnce(&Path) -> T,
) -> (Duration, u64, T) {
    use sheaf_doc::materialize::{Onto, Strategy, plan, write_file};
    let meta = std::fs::metadata(work).unwrap();
    let (len, mtime) = (meta.len(), meta.modified().unwrap());
    let v = doc.current_version();
    let (t, written) = timed(|| {
        let input = doc.save_input(v).unwrap();
        let target = doc.save_target(work);
        let plan = plan(&input, &target);
        assert_eq!(plan.strategy, Strategy::Append { onto: Onto::Saved });
        let answers = AskAnswers::default();
        write_file(&input, &plan, target, &answers, &NoProgress).unwrap()
    });
    assert!(written.wrote, "the save wrote nothing");
    assert_eq!(written.strategy, Strategy::Append { onto: Onto::Saved });
    doc.abandon_save(v);
    let section = std::fs::metadata(work).unwrap().len() - len;
    let looked = look(work);
    let file = std::fs::File::options().write(true).open(work).unwrap();
    file.set_len(len).unwrap();
    file.set_modified(mtime).unwrap();
    file.sync_all().unwrap();
    (t, section, looked)
}

/// How long the section of that save takes to make in memory, every check
/// it has included (`save_input`, `plan`, then `append::append` over the
/// file on disk, as `write_file` reads it), the save then abandoned: the
/// save of [`planned_and_put_back`] but for writing it in place.
fn section_in_memory(doc: &mut Document, work: &Path) -> Duration {
    use sheaf_doc::materialize::{append, plan, removal::Mode};
    let v = doc.current_version();
    let (t, ()) = timed(|| {
        let input = doc.save_input(v).unwrap();
        let plan = plan(&input, &doc.save_target(work));
        let file = sheaf_doc::pdf::FileBytes::new(std::fs::File::open(work).unwrap()).unwrap();
        let out = append::append(&input, &plan, Arc::new(file), Mode::Veto, &NoProgress).unwrap();
        assert!(!out.bytes.is_empty(), "the section is empty");
    });
    doc.abandon_save(v);
    t
}

/// The flatten's rows on the `kind` fixture, from the file as opened: Export
/// Flattened ([`Export::flattened`]), every annotation shown drawn into its
/// page, `FlattenAnnotations { All }`. Slice 2's baseline kept links and
/// widgets, so this flattens the heavy's 7,000 widgets beyond what it
/// covers. The open is measured first, in the same process, since the
/// flatten's peak is the process's.
fn flatten(kind: Kind) {
    let path = fixture(kind);
    let dir = path.parent().expect("the fixture is in the gate directory");
    let base = kind.baseline();
    let file_mb = mb(std::fs::metadata(&path).unwrap().len());
    let (doc, open) = with_mem(|| sheaf_doc::open::file(&path, None).unwrap().doc);
    let out = dir.join(format!("{}-flattened.pdf", kind.name()));
    let (flatten, mem) = measure(RUNS, || {
        let to = Out::File {
            path: out.clone(),
            overwrite: true,
        };
        let e = Export::flattened(doc.export_from(Actor::User), to);
        let answers = sheaf_doc::export::PRINT_ANSWERS;
        let t = timed(|| sheaf_doc::export::run(e, &answers, &NoProgress).unwrap()).0;
        std::fs::remove_file(&out).unwrap();
        t
    });
    let limit = 1.5 * file_mb + 200.0;
    let rss_gate = if kind == Kind::Heavy {
        format!("≤ {limit:.0} MB (1.5× file + 200 MB), {UNATTAINABLE}, asserted with {FLATTEN}")
    } else {
        format!("(1.5× file + 200 MB = {limit:.0} MB)")
    };
    print_table(
        &format!("{} 7k, flatten in a process of its own", kind.name()),
        "slice 2",
        &[
            Row::peak("open", open, base.ready_rss_mb, ""),
            Row::added("open", open, base.ready_added_mb, ""),
            Row::time("flatten", flatten, base.flatten_ms, ""),
            Row::peak("flatten", mem, base.flatten_rss_mb, rss_gate),
            Row::added("flatten", mem, base.flatten_added_mb, ""),
        ],
    );
    if kind == Kind::Heavy
        && std::env::var_os(FLATTEN).is_some()
        && let Some(mem) = mem
    {
        let peak = mb(mem.peak);
        assert!(
            peak <= limit,
            "the flattened export peaked at {peak:.1} MB, over 1.5× the file's {file_mb:.1} MB \
             + 200 MB ({limit:.1} MB)"
        );
    }
}

/// The clean copy's rows on the `kind` fixture, in a process of its own,
/// with neither a baseline nor a gate: Export Clean Copy
/// ([`Export::clean_copy`]) to bytes, whose post-condition reads the
/// content of every page, form and pattern of what it writes for sheaf's
/// private data (`verify::private`), and that read alone
/// (`private::found`) over the copy loaded again, where it reads too the
/// streams the writer made, which its graph holds empty.
fn clean_part(kind: Kind) {
    let path = fixture(kind);
    let doc = sheaf_doc::open::file(&path, None).unwrap().doc;
    let mut bytes = Vec::new();
    let (copy, mem) = measure(RUNS, || {
        let e = Export::clean_copy(doc.export_from(Actor::User), Out::Bytes);
        let answers = sheaf_doc::export::PRINT_ANSWERS;
        let (t, made) = timed(|| sheaf_doc::export::run(e, &answers, &NoProgress).unwrap());
        bytes = made.bytes.expect("a clean copy to bytes");
        t
    });
    let pdf = sheaf_doc::pdf::Document::load_mem(&bytes).unwrap();
    let (check, _) = measure(RUNS, || {
        let (t, found) = timed(|| sheaf_doc::private::found(&pdf));
        assert_eq!(found, []);
        t
    });
    print_table(
        &format!("{} 7k, clean copy in a process of its own", kind.name()),
        "",
        &[
            Row::time("clean copy", copy, f64::NAN, ""),
            Row::peak("clean copy", mem, f64::NAN, ""),
            Row::added("clean copy", mem, f64::NAN, ""),
            Row::time("its private data read alone", check, f64::NAN, ""),
        ],
    );
}

/// The content interpreter's rows on the `kind` fixture, in a process of
/// its own (M11 slice 3): every page's content read and interpreted, its
/// forms drawn and each glyph laid out with its box, as redaction will
/// read a page, on the source as read, each run with a font cache of its
/// own, so each reads its fonts (and their programs) afresh; its budgets
/// ([`InterpBudget`]) asserted when [`INTERP`] is set. Then every page's
/// text bag, as the removal check reads a page's streams
/// ([`text_bag`], fonts read for text), measured with no gate.
fn interp_part(kind: Kind) {
    let path = fixture(kind);
    let store = Store::new();
    let bytes = sheaf_util::read_file(&path).unwrap();
    let blob = store.intern(bytes, BlobKind::file(&path, None)).unwrap();
    let src = store.source(&blob).unwrap();
    let (pdf, lim) = (src.pdf(), src.limits());
    let (mut operators, mut glyphs) = (0, 0);
    let (time, mem) = measure(QUICK_RUNS, || {
        let fonts = Fonts::default();
        timed(|| {
            (operators, glyphs) = (0, 0);
            for page in src.pages() {
                let content = PageContent::read(pdf, &page.contents, lim).unwrap();
                let resources = page.resources.as_deref();
                let summary = interpret(
                    pdf,
                    content.concat(),
                    resources,
                    lim,
                    &fonts,
                    Opts::default(),
                    |e| {
                        if let interp::Kind::Text(show) = e.kind {
                            for g in show.glyphs() {
                                std::hint::black_box(g.quad);
                            }
                        }
                        ControlFlow::Continue(())
                    },
                )
                .unwrap();
                operators += summary.operators;
                glyphs += summary.glyphs;
            }
        })
        .0
    });
    let mut words = 0;
    let (bags, _) = measure(QUICK_RUNS, || {
        let fonts = Fonts::for_text();
        timed(|| {
            words = 0;
            for page in src.pages() {
                let content = PageContent::read(pdf, &page.contents, lim).unwrap();
                let resources = page.resources.as_deref();
                let bag = text_bag(pdf, content.concat(), resources, lim, &fonts).unwrap();
                words += bag.len();
            }
        })
        .0
    });
    let budget = kind.interp_budget();
    let gate = |mb: Option<f64>| match mb {
        Some(mb) => format!("≤ {mb} MB, asserted with {INTERP}"),
        None => String::new(),
    };
    let count = |what: &str, n: usize| Row {
        what: what.into(),
        now: Some(n as f64),
        unit: "",
        baseline: f64::NAN,
        gate: String::new(),
    };
    print_table(
        &format!(
            "{} 7k, every page interpreted in a process of its own",
            kind.name()
        ),
        "",
        &[
            Row::time(
                "every page interpreted",
                time,
                f64::NAN,
                format!("≤ {} ms, asserted with {INTERP}", budget.ms),
            ),
            Row::peak(
                "every page interpreted",
                mem,
                f64::NAN,
                gate(budget.peak_mb),
            ),
            Row::added(
                "every page interpreted",
                mem,
                f64::NAN,
                gate(budget.added_mb),
            ),
            count("operators interpreted", operators),
            count("glyphs laid out", glyphs),
            Row::time("every page's text bag", bags, f64::NAN, ""),
            count("words and hashes in the bags", words),
        ],
    );
    if std::env::var_os(INTERP).is_some() {
        assert!(
            ms(time) <= budget.ms,
            "interpreting every page took {time:?}, over the {} ms budget",
            budget.ms
        );
        if let (Some(mem), Some(most)) = (mem, budget.peak_mb) {
            let peak = mb(mem.peak);
            assert!(
                peak <= most,
                "interpreting every page peaked at {peak:.1} MB, over the {most} MB budget"
            );
        }
        if let (Some(mem), Some(most)) = (mem, budget.added_mb) {
            let added = mb(mem.peak.saturating_sub(mem.start));
            assert!(
                added <= most,
                "interpreting every page added {added:.1} MB, over the {most} MB budget"
            );
        }
    }
}

/// The Rewrite of the `kind` fixture as opened, by `materialize` from its
/// plan, its post-conditions checked, in a process of its own: its time,
/// peak and added RSS, beside slice 8's writer's ([`WriterBaseline`]),
/// asserted within [`REWRITE_TIME_GATE`] of its time, flagged past
/// [`REWRITE_TIME_FLAG`], and within [`REWRITE_ADDED_GATE`] of the RSS it
/// added (slice 9). Above it, with no gate, the same Rewrite before it
/// packed object streams ([`UnpackedRewrite`]); below, the object streams
/// it wrote, asserted some on the heavy and none on the synthetic.
fn rewrite_part(kind: Kind) {
    let path = fixture(kind);
    let doc = sheaf_doc::open::file(&path, None).unwrap().doc;
    let snap = doc.snapshot();
    let input = SaveInput::detached(&snap);
    let target = SaveTarget {
        path: path.as_path().into(),
        same_file: false,
        profile: Profile::default(),
        stamp: None,
    };
    let plan = sheaf_doc::materialize::plan(&input, &target);
    let mut written = 0;
    // As slice 8's writer was timed: its output is dropped outside the
    // time, and a save keeps the record.
    let (time, mem) = measure(RUNS, || {
        let (t, out) = timed(|| materialize(&input, &plan, target.clone(), &NoProgress).unwrap());
        written = out.bytes.len();
        t
    });
    // The object streams are counted in a Rewrite of their own: one held
    // past its run would move the RSS rows (by 4 MB on the synthetic).
    let out = materialize(&input, &plan, target.clone(), &NoProgress).unwrap();
    let pdf = LazyPdf::open(Arc::<[u8]>::from(out.bytes), None, &ReadLimits::DEFAULT).unwrap();
    let containers = object_streams_of(&pdf).len();
    let base = kind.slice8_rewrite().expect("synthetic or heavy");
    let unpacked = kind.unpacked_rewrite().expect("synthetic or heavy");
    let what = "Rewrite, materialize";
    let before = "Rewrite, before packing (3cbb0a3)";
    let time_gate = REWRITE_TIME_GATE * base.ms;
    let time_flag = REWRITE_TIME_FLAG * base.ms;
    let added_gate = REWRITE_ADDED_GATE * base.added_mb;
    let measured_before = |what: String, now: f64, unit, baseline| Row {
        what,
        now: Some(now),
        unit,
        baseline,
        gate: "none: measured at 3cbb0a3".into(),
    };
    print_table(
        &format!("{} 7k, {what} in a process of its own", kind.name()),
        "slice 8",
        &[
            measured_before(before.into(), unpacked.ms, "ms", base.ms),
            measured_before(
                format!("{before}, peak RSS"),
                unpacked.rss_mb,
                "MB",
                base.rss_mb,
            ),
            measured_before(
                format!("{before}, RSS added"),
                unpacked.added_mb,
                "MB",
                base.added_mb,
            ),
            measured_before(
                format!("{before}, the file"),
                unpacked.file_mb,
                "MB",
                f64::NAN,
            ),
            Row::time(
                what,
                time,
                base.ms,
                format!(
                    "≤ {REWRITE_TIME_GATE}× ({time_gate:.0} ms), asserted; flagged past \
                     {REWRITE_TIME_FLAG}× ({time_flag:.0} ms)"
                ),
            ),
            Row::peak(what, mem, base.rss_mb, ""),
            Row::added(
                what,
                mem,
                base.added_mb,
                format!("≤ {REWRITE_ADDED_GATE}× ({added_gate:.0} MB), asserted"),
            ),
            Row {
                what: format!("{what}, the file written"),
                now: Some(mb(written as u64)),
                unit: "MB",
                baseline: f64::NAN,
                gate: String::new(),
            },
            Row {
                what: format!("{what}, object streams"),
                now: Some(containers as f64),
                unit: "",
                baseline: f64::NAN,
                gate: "some on the heavy, none on the synthetic, asserted".into(),
            },
        ],
    );
    if ms(time) > time_flag {
        println!(
            "flag: the Rewrite took {time:?}, past {REWRITE_TIME_FLAG}× slice 8's {} ms",
            base.ms
        );
    }
    // The heavy's cross-reference section is a stream, and its objects are
    // in object streams; the synthetic's is a table, which a Rewrite
    // leaves unpacked (bench/gen.py; the object streams plan's decision 1).
    assert_eq!(
        containers > 0,
        kind == Kind::Heavy,
        "the {} Rewrite wrote {containers} object streams",
        kind.name()
    );
    assert!(
        ms(time) <= time_gate,
        "the Rewrite took {time:?}, over {REWRITE_TIME_GATE}× slice 8's {} ms",
        base.ms
    );
    if let Some(mem) = mem {
        let added = mb(mem.peak.saturating_sub(mem.start));
        assert!(
            added <= added_gate,
            "the Rewrite added {added:.1} MB, over {REWRITE_ADDED_GATE}× slice 8's {} MB",
            base.added_mb
        );
    }
}

/// The Rewrite's rows alone, the new writer's beside slice 8's, on the
/// synthetic and heavy fixtures, each in a process of its own (see
/// [`run`]): what the gate holds the new writer to.
#[test]
#[ignore = "gate: cargo test -p sheaf-ops --release --test gate_7k -- --ignored --nocapture --test-threads=1"]
fn rewrites_on_the_synthetic_and_heavy_7k() {
    for kind in [Kind::Synthetic, Kind::Heavy] {
        run_parts(
            "rewrites_on_the_synthetic_and_heavy_7k",
            kind,
            &REWRITE_PARTS,
        );
    }
}

/// Trim White over every page of each fixture, each in a process of its
/// own (see [`run`]), with neither a baseline nor a gate (slice 15).
#[test]
#[ignore = "gate: cargo test -p sheaf-ops --release --test gate_7k -- --ignored --nocapture --test-threads=1"]
fn trim_white_on_the_7k() {
    for kind in [Kind::Synthetic, Kind::Heavy, Kind::Scanned] {
        run_parts("trim_white_on_the_7k", kind, &["trim"]);
    }
}

/// [`trim_white_on_the_7k`]'s rows on the `kind` fixture ([`trim_rows`]).
fn trim_part(kind: Kind) {
    print_table(
        &format!("Trim White on the {} 7k (slice 15)", kind.name()),
        "baseline",
        &trim_rows(kind, RenderEngine::Pdfium),
    );
}

/// Trim White over every page of the `kind` fixture, as Document > Crop
/// Pages… trims them, every page cropped first: each page measured in a
/// state that crops it as its file does, drawn by `engine` under
/// `content_only` at 72 dpi through a pool of its own in the background's
/// budget, as the app's planner measures them; then its crops lowered and
/// committed by value on the version it measured. A page whose only change is its crop draws
/// from its source's base engine there, so a first walk, untimed, counts
/// the group engines it opens: a look at the pool's open engines a page,
/// a round trip to its worker each. It reads each page's facts cold, as
/// the app has by the time it trims, so the second walk, timed, is the
/// planner's alone. One run, the walk taking seconds.
fn trim_rows(kind: Kind, engine: RenderEngine) -> Vec<Row> {
    let path = fixture(kind);
    let mut doc = sheaf_doc::open::file(&path, None).unwrap().doc;
    let ids: Vec<PageId> = doc.state().order().iter().copied().collect();
    let snap = doc.snapshot();
    cropped(&mut doc, &snap, &ids, HALF_INCH);
    let snap = doc.snapshot();
    let lower = doc.lower_cx(Actor::Job(JobKind::Trim));
    let walk = |pool: &EnginePool<EngineKey>, progress: &dyn Progress| {
        let views = Views::new(pool.clone());
        let (pad, urgency) = (crop::PAD, Urgency::Background);
        let found = trim_white(&views, &snap, lower.clone(), &ids, pad, urgency, progress);
        found.unwrap()
    };
    let pool = EnginePool::new(engine).unwrap();
    let groups = GroupsOpened::new(pool.clone());
    let first = walk(&pool, &groups);
    groups.look();
    drop(pool);
    let pool = EnginePool::new(engine).unwrap();
    let (measured, found) = timed(|| walk(&pool, &NoProgress));
    assert_eq!(found, first, "the second walk finds what the first did");
    let opened = pool.opened();
    drop(pool);
    let (committed, commit) = timed(|| {
        let mut tx = Document::tx_at(&snap, lower);
        found.lower(&mut tx).unwrap();
        let opts = CommitOpts::based(snap.version, Stale::Validate, "Crop");
        doc.commit(tx, opts).unwrap()
    });
    assert!(commit.version.is_some(), "Trim White cropped nothing");
    vec![
        Row::time("Trim White, all pages, measured", measured, f64::NAN, ""),
        Row::time("Trim White, its crops committed", committed, f64::NAN, ""),
        Row::count("Trim White, pages cropped", found.crops.len()),
        Row::count("Trim White, pages left as they were", found.left.len()),
        Row::count("Trim White, engines opened", opened),
        Row::count("Trim White, group engines opened", groups.count()),
    ]
}

/// `pages` of `doc` cropped by `m`, as Document > Crop Pages crops them:
/// one op, in a transaction made on `opened`, the version the dialog
/// opened on, committed by value.
fn cropped(doc: &mut Document, opened: &Snapshot, pages: &[PageId], m: Margins) {
    let mut tx = Document::tx_at(opened, doc.lower_cx(Actor::User));
    tx.apply(crop(pages, m), &NoProgress).unwrap();
    let opts = CommitOpts::based(opened.version, Stale::Validate, "Crop");
    doc.commit(tx, opts).unwrap();
}

/// Header & Footer as the app applies it: `spec` set on every page, one
/// op, which reads no page's content (from slice 17 the headers others
/// drew are replaced as a save writes or a view draws the pages).
fn set_header_footer(doc: &mut Document, spec: &HeaderFooterSpec) {
    let set = set_header(spec.clone(), None);
    doc.commit_ops(vec![set], "Header & footer").unwrap();
}

/// A text watermark over every page, as the Watermark dialog sets one.
fn every_watermark() -> Op {
    set_watermark(watermark("DRAFT"), Z::Over, None)
}

/// A PNG interned in `doc`'s store, held while it's named: a background's
/// image, 600 by 400 pixels of a gradient.
fn background_image(doc: &Document) -> Blob {
    let rgb = image::RgbImage::from_fn(600, 400, |x, y| {
        image::Rgb([(x % 256) as u8, (y % 256) as u8, ((x + y) % 256) as u8])
    });
    let png = sheaf_image::encode::png(&rgb, 72).unwrap();
    let kind = BlobKind::image(&png).expect("a PNG is an image");
    doc.store().intern(png.into(), kind).unwrap()
}

/// `image` under every page, half its width, as translucent as
/// [`every_watermark`], so the two share a graphics state.
fn image_background(image: &Blob) -> Op {
    let spec = WatermarkSpec {
        content: WatermarkContent::Image {
            image: Some(BlobSel::Id(image.id())),
            scale: 0.5,
            opacity: 0.3,
        },
        position: GridPos::Center,
    };
    set_watermark(spec, Z::Under, None)
}

/// What a save's pages draw with that their file's didn't, page by page
/// (slice 16's census, slice 17's of Bates numbers and slice 18's of
/// recognized text): the objects their resources name under names the
/// file's pages' resources don't have, by kind, and the resources
/// dictionaries the pages have, beside how many the file's had (by the
/// object, or the dictionary written inline); and the blocks of
/// recognized text they draw (`/SHEF_Block << /K /Ocr … >>`), with how
/// many pages draw other than one.
struct Census {
    images: HashSet<ObjectId>,
    forms: HashSet<ObjectId>,
    fonts: HashSet<ObjectId>,
    states: HashSet<ObjectId>,
    properties: HashSet<ObjectId>,
    page_res: HashSet<ObjectId>,
    base_res: HashSet<String>,
    ocr: HashSet<ObjectId>,
    ocr_not_one: usize,
}

impl Census {
    /// Of `written`, a file of `file`'s pages in order (a Rewrite, or an
    /// Append onto it), sheaf drawing on every one.
    fn of(file: &Src, written: Vec<u8>) -> Census {
        let store = Store::new();
        let kind = BlobKind::file(Path::new("census.pdf"), None);
        let blob = store.intern(written.into(), kind).unwrap();
        let out = store.source(&blob).unwrap();
        assert_eq!(out.page_count(), file.page_count());
        let mut census = Census {
            images: HashSet::new(),
            forms: HashSet::new(),
            fonts: HashSet::new(),
            states: HashSet::new(),
            properties: HashSet::new(),
            page_res: HashSet::new(),
            base_res: HashSet::new(),
            ocr: HashSet::new(),
            ocr_not_one: 0,
        };
        let dict = |src: &Src, o: &Object| -> Option<Dictionary> {
            let (_, resolved) = src.pdf().dereference(o).ok()?;
            match resolved.value() {
                Value::Dict(d) => Some(d.clone()),
                _ => None,
            }
        };
        for (was, now) in file.pages().iter().zip(out.pages()) {
            let base = was.resources.as_deref();
            census.base_res.insert(match base {
                Some(o) => match o.as_reference() {
                    Some(r) => format!("ref:{r}"),
                    None => {
                        let mut buf = Vec::new();
                        sheaf_doc::pdf::write::write(&mut buf, o).unwrap();
                        format!("inline:{buf:?}")
                    }
                },
                None => "none".to_string(),
            });
            let Some(at) = now.resources.as_deref().and_then(Object::as_reference) else {
                panic!("a page a generator draws on has resources of its own");
            };
            census.page_res.insert(at);
            let recognized: Vec<ObjectId> = (now.contents.iter().copied())
                .filter(|&id| {
                    (out.pdf().get(id).ok())
                        .and_then(|o| Marker::of(&o.as_stream()?.dict))
                        .is_some_and(|m| matches!(m, Marker::Ocr(_)))
                })
                .collect();
            census.ocr_not_one += usize::from(recognized.len() != 1);
            census.ocr.extend(recognized);
            let base = base.and_then(|o| dict(file, o)).unwrap_or_default();
            let res = out.pdf().get_dictionary(at).unwrap().clone();
            for category in [b"XObject".as_slice(), b"Font", b"ExtGState", b"Properties"] {
                let names = |src: &Src, d: &Dictionary| {
                    d.get(category)
                        .and_then(|o| dict(src, o))
                        .unwrap_or_default()
                };
                let (had, has) = (names(file, &base), names(&out, &res));
                for (name, value) in has.iter().filter(|(name, _)| !had.has(name)) {
                    let Some(id) = value.as_reference() else {
                        panic!("{} is written inline", String::from_utf8_lossy(name));
                    };
                    let subtype = (out.pdf().get(id).ok())
                        .and_then(|o| o.as_stream().map(|s| s.dict.clone()))
                        .and_then(|d| {
                            d.get(b"Subtype")
                                .and_then(Object::as_name)
                                .map(<[u8]>::to_vec)
                        });
                    let set = match (category, subtype.as_deref()) {
                        (b"XObject", Some(b"Image")) => &mut census.images,
                        (b"XObject", _) => &mut census.forms,
                        (b"Font", _) => &mut census.fonts,
                        (b"ExtGState", _) => &mut census.states,
                        _ => &mut census.properties,
                    };
                    set.insert(id);
                }
            }
        }
        census
    }

    /// Its rows: what it counts, and what's asserted of it.
    fn rows(&self) -> Vec<Row> {
        let count = |what: &str, n: usize, gate: String| Row {
            what: format!("census: {what}"),
            now: Some(n as f64),
            unit: "",
            baseline: f64::NAN,
            gate,
        };
        let one = || "1, asserted".to_string();
        vec![
            count("images added", self.images.len(), one()),
            count("fonts added", self.fonts.len(), one()),
            count("graphics states added", self.states.len(), one()),
            count("forms added", self.forms.len(), "0, asserted".into()),
            count("property lists added", self.properties.len(), String::new()),
            count(
                "pages' resources dictionaries",
                self.page_res.len(),
                format!("the file's {}, asserted", self.base_res.len()),
            ),
        ]
    }

    /// One image, one font and one graphics state added to the file, no
    /// form, and a resources dictionary for each the file's pages had.
    fn assert(&self) {
        let counts = [
            self.images.len(),
            self.fonts.len(),
            self.states.len(),
            self.forms.len(),
        ];
        assert_eq!(
            counts,
            [1, 1, 1, 0],
            "the watermark's images, fonts, graphics states and forms"
        );
        assert_eq!(
            self.page_res.len(),
            self.base_res.len(),
            "a resources dictionary for each the file's pages had"
        );
    }

    /// Its rows for recognized text on every page: the font it adds, its
    /// blocks, and the property lists that name them.
    fn ocr_rows(&self) -> Vec<Row> {
        let count = |what: &str, n: usize, gate: String| Row {
            what: format!("recognized text, census: {what}"),
            now: Some(n as f64),
            unit: "",
            baseline: f64::NAN,
            gate,
        };
        vec![
            count("fonts added", self.fonts.len(), "1, asserted".into()),
            count(
                "blocks",
                self.ocr.len(),
                format!("{PAGES}, one a page, asserted"),
            ),
            count(
                "pages drawing other than one",
                self.ocr_not_one,
                "0, asserted".into(),
            ),
            count("property lists added", self.properties.len(), String::new()),
        ]
    }

    /// One font added to the file, the glyphless font every block draws
    /// with, and one block of recognized text on every page, each its own.
    fn assert_ocr(&self) {
        assert_eq!(self.fonts.len(), 1, "the fonts recognized text added");
        assert_eq!(
            self.ocr_not_one, 0,
            "pages drawing other than one block of recognized text"
        );
        assert_eq!(self.ocr.len(), PAGES as usize, "blocks of recognized text");
    }
}

/// `layer` on every page of `doc`, one `SetOcrText` a page, as an OCR
/// run's flushes set it.
fn every_page_recognized(doc: &Document, layer: &Arc<TextLayer>) -> Vec<Op> {
    let ids = doc.state().order().iter();
    ocr(ids.map(|&id| (id, layer.clone())))
}

/// Page `id` of `doc` drawn `width` wide under the screen's inputs by
/// `views`, in the screen's budget, as the page view and the thumbnail
/// strip draw it, and waited for: the engine it was drawn from.
fn drawn(views: &Views, doc: &Document, id: PageId, width: u32) -> EngineKey {
    let (st, screen) = (doc.state(), ViewInputs::screen());
    let view = views.view(st, id, &screen).unwrap();
    let job = Job::Page {
        width,
        rotation: Rotation::R0,
    }
    .turned(view.job.rotation);
    let (format, budget) = (PixelFormat::Bgra, Budget::Screen);
    let rx = (views.draw(st, id, &view, &screen, job, format, 1, budget)).unwrap();
    block_on(rx).expect("the render thread is gone").unwrap();
    view.engine
}

/// A walk's progress that notes, at each step, the group engines open in
/// its pool: each one a walk that reads one page at a time opened, since
/// the engine a page was drawn from is still open when the next begins.
struct GroupsOpened {
    pool: EnginePool<EngineKey>,
    seen: Mutex<HashSet<EngineKey>>,
}

impl GroupsOpened {
    fn new(pool: EnginePool<EngineKey>) -> Self {
        GroupsOpened {
            pool,
            seen: Mutex::default(),
        }
    }

    /// Notes the group engines open now.
    fn look(&self) {
        let open = self.pool.open_engines().into_iter();
        let groups = open.filter(|e| matches!(e, EngineKey::Group(..)));
        self.seen.lock().unwrap().extend(groups);
    }

    /// The group engines seen open.
    fn count(&self) -> usize {
        self.seen.lock().unwrap().len()
    }
}

impl Progress for GroupsOpened {
    fn set_total(&self, _: Option<u64>, _: Unit) {}
    fn set(&self, _: u64) {
        self.look();
    }
    fn inc(&self, _: u64) {
        self.look();
    }
    fn message(&self, _: Level, _: &str) {}
    fn is_cancelled(&self) -> bool {
        false
    }
    fn child(&self, _: &str, _: f64) -> Box<dyn Progress> {
        Box::new(NoProgress)
    }
}

/// Slice 14's walks over every page of the synthetic and heavy 7k, with
/// neither a baseline nor a gate: Find over the file as opened, each page
/// read from its source, with what it adds to the process's memory and
/// what it leaves held ([`find_as_opened`]); Find Blank Pages as `sheaf
/// remove-blanks` runs it, through a pool of its own in the background's
/// budget, the text of every page without annotations read;
/// and Find with a header on every page and [`SCREEN_ENGINES`] groups'
/// engines pinned, as a split window and the strip pin theirs, each page
/// read from its delta. Each with the engines its pool opened, Find none.
#[test]
#[ignore = "gate: cargo test -p sheaf-ops --release --test gate_7k -- --ignored --nocapture --test-threads=1"]
fn text_walks_on_the_synthetic_and_heavy_7k() {
    for kind in [Kind::Synthetic, Kind::Heavy] {
        let path = fixture(kind);
        // Opened for it alone, so no walk before it has read a font.
        let (opened_find, opened_mem) = {
            let doc = sheaf_doc::open::file(&path, None).unwrap().doc;
            find_as_opened(&doc)
        };
        let mut doc = sheaf_doc::open::file(&path, None).unwrap().doc;
        let blank_rows = blank_rows(&doc, RenderEngine::Pdfium);
        let every = set_header(header("Draft <<1>>"), None);
        doc.commit_ops(vec![every], "header").unwrap();
        let (find, hits, find_opened) = find_every_page(&doc, SCREEN_ENGINES);
        assert_eq!(hits, PAGES as usize);
        let find_what = format!("Find, header on every page, {SCREEN_ENGINES} groups pinned");
        let mut rows = blank_rows;
        rows.extend([
            Row::time("Find, as opened", opened_find, f64::NAN, ""),
            Row::added("Find, as opened", opened_mem, f64::NAN, ""),
            Row::held("Find, as opened", opened_mem),
            Row::time(&find_what, find, f64::NAN, ""),
            Row::count(&format!("{find_what}, engines opened"), find_opened),
        ]);
        print_table(
            &format!("text walks on the {} 7k (slice 14)", kind.name()),
            "baseline",
            &rows,
        );
    }
}

/// Find Blank Pages over every page of `doc`, as `sheaf remove-blanks`
/// runs it, through a pool of `engine`'s of its own.
fn blank_rows(doc: &Document, engine: RenderEngine) -> Vec<Row> {
    let pool = EnginePool::new(engine).unwrap();
    let views = Views::new(pool.clone());
    let snap = doc.snapshot();
    let params = BlankParams::default();
    let (took, found) = timed(|| blank::find(&snap, &views, None, params, &NoProgress));
    vec![
        Row::time("Find Blank Pages, every page", took, f64::NAN, ""),
        Row::count("Find Blank Pages, pages found", found.unwrap().len()),
        Row::count("Find Blank Pages, engines opened", pool.opened()),
    ]
}

/// The rows of the 7k gates that draw, drawn by the pure-Rust engine (M18
/// slice 28), on each fixture, each part in a process of its own (see
/// [`run`]). Each is printed beside what the same row is held to under
/// PDFium, where it's held to anything, and none is held to it: the
/// pool weighs an engine by what a PDFium one was measured at, and these
/// rows say what the pure-Rust one takes.
///
/// A record, not a gate, and longer than the gates that draw put together,
/// so it runs when it's named and a run of every gate leaves it out (`just
/// gates` skips it by name). It still fails where the pure-Rust engine
/// doesn't open or draw a fixture: there'd be no row to print.
#[test]
#[ignore = "a record, not a gate: just gates drawing_rows_under_the_rust_engine"]
fn drawing_rows_under_the_rust_engine() {
    for kind in [Kind::Synthetic, Kind::Heavy, Kind::Scanned] {
        run_parts(
            "drawing_rows_under_the_rust_engine",
            kind,
            &["rust", "rust-trim", "rust-blanks"],
        );
    }
}

/// `rows`, drawn by the pure-Rust engine on the `kind` fixture, beside
/// PDFium's limits.
fn print_rust_rows(what: &str, kind: Kind, rows: &[Row]) {
    let title = format!("{what} on the {} 7k, the pure-Rust engine", kind.name());
    print_table(&title, "PDFium's limit", rows);
}

/// [`drawing_rows_under_the_rust_engine`]'s rows of a page, of the page
/// view's engines and of the thumbnail strip, in the order `gates` takes
/// PDFium's. The first page and the middle one, each at 1024 px, are drawn
/// at the size sheaf reads of them, on a file read and opened anew, then
/// the middle one again.
fn rust_part(kind: Kind) {
    const RUST: RenderEngine = RenderEngine::Rust;
    let path = fixture(kind);
    let mut doc = sheaf_doc::open::file(&path, None).unwrap().doc;
    let middle = PAGES / 2;
    let limit_mb = mb(SCREEN_BYTES as u64);
    let mut rows = Vec::new();

    let src = doc.primary().clone();
    let render = |engine: &EngineDoc, page| {
        let job = Job::Page {
            width: 1024,
            rotation: Rotation::R0,
        };
        let size = src.page_size(page);
        (engine.draw(PageIndex(page), size, job, PixelFormat::Bgra, Draw::ALL)).unwrap()
    };
    let open = || {
        let bytes = sheaf_util::read_file(&path).unwrap();
        EngineDoc::open_segments(RUST, vec![bytes], None).unwrap()
    };
    for (what, page) in [("first", 0), ("middle", middle)] {
        let (cold, _) = measure(RUNS, || {
            let (t, engine) = timed(|| {
                let engine = open();
                render(&engine, page);
                engine
            });
            drop(engine);
            t
        });
        let what = format!("render 1024 px, cold (open + render), {what} page");
        rows.push(Row::time(&what, cold, f64::NAN, ""));
    }
    let engine = open();
    render(&engine, middle);
    let (warm, _) = measure(QUICK_RUNS, || timed(|| render(&engine, middle)).0);
    drop(engine);
    rows.push(Row::time("render 1024 px, warm", warm, f64::NAN, ""));

    // The scanned's times and strip are held to nothing under PDFium either.
    let held = |limit: f64| match kind {
        Kind::Scanned => f64::NAN,
        _ => limit,
    };
    let realize_limit = kind.realize_gate().map_or(f64::NAN, ms);
    let pool = EnginePool::new(RUST).unwrap();
    let realized = realize_open_render(&mut doc, middle, &pool);
    let what = "realize + open + render 1024 px, edited page";
    rows.push(Row::time(what, realized, f64::NAN, "").beside(realize_limit, "at most"));

    let weighed = |what: String, heaviest: usize| Row {
        what,
        now: Some(mb(heaviest as u64)),
        unit: "MB",
        baseline: f64::NAN,
        gate: String::new(),
    };
    let visits = visit_groups(&mut doc, pool);
    let what = format!("engines after {} groups", visits.visited);
    let open = Row::count(&format!("{what}, groups open"), visits.groups_open);
    rows.extend([
        weighed(format!("{what}, weighed at most"), visits.heaviest).beside(limit_mb, "at most"),
        Row::added(&what, visits.mem, f64::NAN, "").beside(limit_mb, "at most"),
        Row::held(&what, visits.mem),
        open.beside(SCREEN_ENGINES as f64, "at most"),
    ]);

    let strip = strip(&mut doc, RUST);
    let rate = Row {
        what: format!("thumbnail strip, crop + watermark + header, {PREVIEW_W} px"),
        now: Some(strip.rate),
        unit: "pages/s",
        baseline: f64::NAN,
        gate: String::new(),
    };
    let what = "thumbnail strip";
    rows.extend([
        rate.beside(held(STRIP_GATE), "at least"),
        weighed(format!("{what}, engines weighed at most"), strip.heaviest)
            .beside(held(limit_mb), "at most"),
        Row::added(what, strip.mem, f64::NAN, "").beside(held(limit_mb), "at most"),
        Row::held(what, strip.mem),
    ]);

    // "Page n of N" on every page, unsaved, as the live rows set it.
    let mut paged = header("");
    paged.texts[4] = "Page <<1>> of <<N>>".into();
    set_header_footer(&mut doc, &paged);
    let what = "\"Page n of N\" on all pages, set, unsaved: a page drawn 1024 px";
    let drawn = Row::time(what, first_drawn(&doc, RUST), f64::NAN, "");
    rows.push(drawn.beside(realize_limit, "at most, which PDFium's misses"));
    print_rust_rows("drawing", kind, &rows);
}

/// [`drawing_rows_under_the_rust_engine`]'s Trim White, with the memory
/// over the whole of it: the file opened, and both walks.
fn rust_trim_part(kind: Kind) {
    let (mut rows, mem) = with_mem(|| trim_rows(kind, RenderEngine::Rust));
    rows.push(Row::added(
        "Trim White, the file opened too",
        mem,
        f64::NAN,
        "",
    ));
    print_rust_rows("Trim White", kind, &rows);
}

/// [`drawing_rows_under_the_rust_engine`]'s Find Blank Pages, with the
/// memory over it. It draws the pages with no text, so only the scanned's.
fn rust_blanks_part(kind: Kind) {
    let doc = sheaf_doc::open::file(&fixture(kind), None).unwrap().doc;
    let (mut rows, mem) = with_mem(|| blank_rows(&doc, RenderEngine::Rust));
    rows.push(Row::added("Find Blank Pages", mem, f64::NAN, ""));
    print_rust_rows("Find Blank Pages", kind, &rows);
}

/// AddMark (slice 1's AnnotAdd) and a full reorder at 7,000 pages with
/// 20,000 marks, each a transaction committed: medians under 1 ms and 2 ms
/// (M10.5 slice 1). Beside them, with neither a baseline nor a gate, one
/// transaction of 7,000 ops of one kind, an OCR run's layer set on every
/// page, lowered and then committed as an OCR group's version, which
/// History shows as one line (slice 11), each page's blocks read as it's
/// lowered, the first run's cold (slice 18); an OCR run as the app makes
/// one ([`ocr_run`]): 700 flushes, each amending the group's version, the
/// last ones joining a version of thousands of steps; and an insert of 10
/// pages made on a version, then lowered again on the current one after
/// the user moved a page (slice 12).
#[test]
#[ignore = "gate: cargo test -p sheaf-ops --release --test gate_7k -- --ignored --nocapture --test-threads=1"]
fn history_at_7k_pages_and_20k_marks() {
    let mut d = marked(square);
    let mut adds = Vec::new();
    for i in 0..21 {
        let page = d.page(i * 333).unwrap();
        let start = Instant::now();
        d.commit_ops(vec![add(page, &square(0))], "mark").unwrap();
        adds.push(start.elapsed());
    }
    let mut reorders = Vec::new();
    for _ in 0..5 {
        // The second half before the first page: every page moves.
        let ids: Vec<PageId> = d
            .state()
            .order()
            .iter()
            .skip(PAGES as usize / 2)
            .copied()
            .collect();
        let before = Some(d.page(0).unwrap());
        let start = Instant::now();
        d.commit_ops(vec![move_pages(&ids, before)], "reorder")
            .unwrap();
        reorders.push(start.elapsed());
    }
    let layer = Arc::new(ocr_layer(0));
    let ids: Vec<PageId> = d.state().order().iter().copied().collect();
    let (mut lowered, mut committed) = (Vec::new(), Vec::new());
    for _ in 0..QUICK_RUNS {
        let ops = ocr(ids.iter().map(|&id| (id, layer.clone())));
        let mut tx = d.tx(Actor::Job(JobKind::Ocr));
        let (t, made) = timed(|| tx.apply_batch(ops, &NoProgress).unwrap());
        assert_eq!(made.len(), PAGES as usize);
        lowered.push(t);
        let g = d.begin_group(GroupKind::Ocr);
        let opts = CommitOpts {
            group: Some(g),
            ..CommitOpts::labelled("OCR")
        };
        let (t, c) = timed(|| d.commit(tx, opts).unwrap());
        d.end_group(g);
        committed.push(t);
        let line = format!("Recognize text on {PAGES} pages");
        let lines: Vec<&str> = c.lines.iter().map(|l| l.text.as_str()).collect();
        assert_eq!(lines, [line.as_str()]);
        assert_eq!(d.timeline().pop().unwrap().edits, c.lines);
        d.undo().unwrap();
    }
    let flushes = ocr_run(&mut d, &ids, &layer);
    let run: Duration = flushes.iter().sum();
    let last = median(flushes[flushes.len() - 50..].to_vec());
    let amend = median(flushes[1..].to_vec());
    // An insert planned off the UI thread on the version it began on,
    // landed after the user moved the first page to the end: lowered again
    // on the current version (`Stale::Relower`), drawing the ids it drew.
    let ten = sheaf_doc::store::blank(d.store(), 10);
    let mut relowered = Vec::new();
    for _ in 0..QUICK_RUNS {
        let planned = d.snapshot();
        let before = d.page(PAGES as usize / 2).unwrap();
        let mut tx = Document::tx_at(&planned, d.lower_cx(Actor::Job(JobKind::Insert)));
        tx.apply(insert(&ten, 0..10, "ten.pdf", Some(before)), &NoProgress)
            .unwrap();
        let drew = tx.preview().created;
        let first = d.page(0).unwrap();
        d.commit_ops(vec![move_pages(&[first], None)], "Move page 1")
            .unwrap();
        let opts = CommitOpts::based(planned.version, Stale::Relower, "Insert ten.pdf");
        let (t, c) = timed(|| d.commit(tx, opts).unwrap());
        assert_eq!(c.created, drew);
        relowered.push(t);
        d.undo().unwrap();
        d.undo().unwrap();
    }
    let (add, reorder) = (median(adds), median(reorders));
    let lowered_cold = lowered[0];
    print_table(
        "history: 7,000 pages, 20,000 marks",
        "slice 2",
        &[
            Row::time("AddMark", add, MARKS_7K.add_ms, "< 1 ms, asserted"),
            Row::time(
                "a full reorder",
                reorder,
                MARKS_7K.reorder_ms,
                "< 2 ms, asserted",
            ),
            Row::time(
                "7,000 SetOcrText in one Tx, lowered",
                median(lowered),
                f64::NAN,
                "",
            ),
            Row::time(
                "  the first, each page's blocks read cold",
                lowered_cold,
                f64::NAN,
                "",
            ),
            Row::time(
                "  committed in a group, one History line",
                median(committed),
                f64::NAN,
                "",
            ),
            Row::time("an OCR run, 700 flushes of 10 pages", run, f64::NAN, ""),
            Row::time("  a flush that amends, the median", amend, f64::NAN, ""),
            Row::time("  a flush, the last 50's median", last, f64::NAN, ""),
            Row::time(
                "an insert relowered after a move, the commit",
                median(relowered),
                f64::NAN,
                "",
            ),
        ],
    );
    assert!(add < Duration::from_millis(1), "AddMark took {add:?}");
    assert!(
        reorder < Duration::from_millis(2),
        "a full reorder took {reorder:?}"
    );
}

/// An OCR run over `ids`, as the app makes one: flushes of 10 pages,
/// each made on the version the run began on, deciding by its pages as
/// they were rendered, and landed by value in the run's group, every one
/// after the first amending its version. Each flush's time; the run is
/// undone.
fn ocr_run(d: &mut Document, ids: &[PageId], layer: &Arc<TextLayer>) -> Vec<Duration> {
    let g = d.begin_group(GroupKind::Ocr);
    let base = d.snapshot();
    let mut times = Vec::new();
    for pages in ids.chunks(10) {
        let start = Instant::now();
        let mut tx = Document::tx_at(&base, d.lower_cx(Actor::Job(JobKind::Ocr)));
        for &page in pages {
            tx.read_render(page, &ViewInputs::content_only());
        }
        let layers = ocr(pages.iter().map(|&page| (page, layer.clone())));
        tx.apply_batch(layers, &NoProgress).unwrap();
        let opts = CommitOpts {
            base: Base::At(base.version),
            stale: Stale::Validate,
            group: Some(g),
            ..CommitOpts::labelled("Recognize text")
        };
        let c = d.commit(tx, opts).unwrap();
        times.push(start.elapsed());
        assert_eq!(c.amended, times.len() > 1);
    }
    d.end_group(g);
    d.undo().unwrap();
    times
}

/// 1,000 AddMarks spread over the heavy 7k's pages, opened as the app
/// opens it, its annotations and widgets records, and the same adds on
/// 7,000 blank pages, which hold none: the heavy's median add under 1 ms,
/// and its medians, over all the adds and over the last 100, within twice
/// the blank's, so no add scans the records (M10.5 slice 8). Each add is
/// a version, and pushing one doesn't walk history (slice 12): on blank
/// pages the last 100 adds' median, with history at the policy's count
/// and weighed at every push, is within [`FLAT`] of the first 100's,
/// with none to drop (slice 8's took 6×). The baseline is slice 1's
/// AnnotAdd on blank pages.
#[test]
#[ignore = "gate: cargo test -p sheaf-ops --release --test gate_7k -- --ignored --nocapture --test-threads=1"]
fn mark_adds_on_the_heavy_7k() {
    let path = fixture(Kind::Heavy);
    let mut heavy = sheaf_doc::open::file(&path, None).unwrap().doc;
    let held = heavy.state().annot_count();
    // A scan shows only against a large table.
    assert!(held >= 20_000, "the heavy 7k holds {held} annotations");
    let heavy = Adds::on(&mut heavy);
    let blank = Adds::on(&mut blank(PAGES));
    let rows = |what: &str, adds: &Adds, gates: [&str; 2]| {
        [
            Row::time(what, adds.median, MARKS_7K.add_ms, gates[0]),
            Row::time(
                &format!("{what}, the first {ENDS}"),
                adds.first,
                MARKS_7K.add_ms,
                "",
            ),
            Row::time(
                &format!("{what}, the last {ENDS}"),
                adds.last,
                MARKS_7K.add_ms,
                gates[1],
            ),
        ]
    };
    let twice = "≤ 2× the blank's, asserted";
    let mut table = Vec::from(rows(
        &format!("AddMark, heavy ({held} held)"),
        &heavy,
        ["< 1 ms and ≤ 2× the blank's, asserted", twice],
    ));
    let flat = format!("≤ {FLAT}× the first {ENDS}'s, asserted");
    table.extend(rows("AddMark, blank (none held)", &blank, ["", &flat]));
    print_table(
        &format!("history: {ADDS} AddMarks on the heavy 7k and on 7,000 blank pages"),
        "slice 2",
        &table,
    );
    let add = heavy.median;
    assert!(add < Duration::from_millis(1), "AddMark took {add:?}");
    assert!(
        add <= blank.median * 2,
        "AddMark took {add:?} on the heavy 7k, {:?} on blank pages",
        blank.median
    );
    assert!(
        heavy.last <= blank.last * 2,
        "the last {ENDS} adds took {:?} on the heavy 7k, {:?} on blank pages",
        heavy.last,
        blank.last
    );
    assert!(
        blank.last <= blank.first.mul_f64(FLAT),
        "on blank pages the last {ENDS} adds took {:?}, the first {:?}",
        blank.last,
        blank.first
    );
}

/// The AddMarks [`mark_adds_on_the_heavy_7k`] makes on each document,
/// and how many at either end it takes a median of.
const ADDS: usize = 1000;
const ENDS: usize = 100;
/// How much more the last [`ENDS`] adds may take than the first, at most
/// (slice 12).
const FLAT: f64 = 1.5;

/// What [`ADDS`] AddMarks took: the median of all, of the first
/// [`ENDS`] and of the last.
struct Adds {
    median: Duration,
    first: Duration,
    last: Duration,
}

impl Adds {
    /// [`ADDS`] squares added to `d`, each its own version, on pages
    /// spread over the document.
    fn on(d: &mut Document) -> Adds {
        let held = d.state().annot_count();
        let step = d.state().page_count() / ADDS;
        let mut adds = Vec::with_capacity(ADDS);
        for i in 0..ADDS {
            let page = d.page(i * step).unwrap();
            let start = Instant::now();
            d.commit_ops(vec![add(page, &square(0))], "mark").unwrap();
            adds.push(start.elapsed());
        }
        assert_eq!(d.state().annot_count(), held + ADDS);
        Adds {
            first: median(adds[..ENDS].to_vec()),
            last: median(adds[ADDS - ENDS..].to_vec()),
            median: median(adds),
        }
    }
}

/// Ready on the history bench's 7,000 pages and 20,000 marks written as
/// sheaf writes them, so they're sheaf's own in the file, the last 10,000
/// copies that say the first 10,000's ids on other pages: each mark's
/// payload read and its digest checked, and the copies given new ids
/// (M10.5 slice 5). The file is written to the gate directory each run,
/// by today's writer. Under the ready gate, 1 s.
#[test]
#[ignore = "gate: cargo test -p sheaf-ops --release --test gate_7k -- --ignored --nocapture --test-threads=1"]
fn ready_at_7k_pages_and_20k_sheaf_marks() {
    let dir = gate_dir();
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join(format!("marks-{PAGES}.pdf"));
    std::fs::write(&path, sheaf_marks(square)).unwrap();
    let mut opened = None;
    let (ready, _) = measure(RUNS, || {
        drop(opened.take());
        let (t, o) = timed(|| sheaf_doc::open::file(&path, None).unwrap());
        opened = Some(o);
        t
    });
    let opened = opened.expect("opened above");
    let read = opened.doc.state().marks().count();
    assert_eq!(read, SHEAF_MARKS as usize, "every mark is sheaf's");
    assert_eq!(opened.view.renamed.len(), SHEAF_COPIES as usize);
    print_table(
        &format!(
            "ready: 7,000 pages, 20,000 sheaf marks, {:.1} MB",
            mb(std::fs::metadata(&path).unwrap().len())
        ),
        "slice 5",
        &[Row::time(
            "ready",
            ready,
            MARKS_7K_READY_MS,
            "< 1 s, asserted",
        )],
    );
    assert!(ready < Duration::from_secs(1), "ready took {ready:?}");
}

/// A Rewrite of the history bench's 7,000 pages and 20,000 marks, with
/// every fifth a FreeText and every fifth a text stamp, so the writer
/// draws text as well as squares: each mark's appearance written. The
/// baseline is slice 6's writer before marks were drawn through the
/// content toolkit; nothing is asserted.
#[test]
#[ignore = "gate: cargo test -p sheaf-ops --release --test gate_7k -- --ignored --nocapture --test-threads=1"]
fn rewrite_of_7k_pages_and_20k_sheaf_marks() {
    let d = marked(|id| match id % 5 {
        1 => free_text(id),
        2 => text_stamp(id),
        _ => square(id),
    });
    let (rewrite, mem) = measure(RUNS, || timed(|| sheaf_doc::save::rewrite(&d).unwrap()).0);
    print_table(
        "Rewrite: 7,000 pages, 20,000 sheaf marks, a fifth FreeText and a fifth text stamps",
        "slice 6",
        &[
            Row::time(
                "Rewrite, 20,000 sheaf marks",
                rewrite,
                MARKS_7K_REWRITE_MS,
                "",
            ),
            Row::added(
                "Rewrite, 20,000 sheaf marks",
                mem,
                MARKS_7K_REWRITE_ADDED_MB,
                "",
            ),
        ],
    );
}

/// The history bench: [`PAGES`] blank pages, ready, with [`SHEAF_MARKS`]
/// marks on them in turn, each `mark(id)` under an id of its own.
fn marked(mark: impl Fn(u64) -> Annot) -> Document {
    let mut annots = FileAnnots::default();
    for i in 0..SHEAF_MARKS {
        annots.pages.entry(i % PAGES).or_default().push(FileAnnot {
            object: None,
            slot: 0,
            body: FileBody::Mark {
                annot: Box::new(mark(u64::from(i) + 1)),
                held: None,
            },
        });
    }
    let store = Store::new();
    let primary = sheaf_doc::store::blank(&store, PAGES);
    let mut d = sheaf_doc::open::start(
        store,
        primary,
        "a.pdf".into(),
        None,
        sheaf_doc::history::default_policy(),
    );
    d.ready(Facts {
        annots: Arc::new(annots),
        ..Default::default()
    })
    .unwrap();
    d
}

/// The history bench's marks on [`PAGES`] blank pages, as a file: each
/// `mark(id)` as sheaf writes it, [`SHEAF_MARKS`] of them, the last
/// [`SHEAF_COPIES`] copies on other pages that say the first ones' ids,
/// as Acrobat's Insert Pages copies them.
fn sheaf_marks(mark: impl Fn(u64) -> Annot) -> Vec<u8> {
    let blank = sheaf_doc::store::blank(&Store::new(), PAGES);
    let mut pdf = sheaf_doc::pdf::Document::load_mem(blank.bytes()).unwrap();
    let pages: Vec<sheaf_doc::pdf::ObjectId> = pdf.page_iter().collect();
    let mut annots: HashMap<sheaf_doc::pdf::ObjectId, Vec<Object>> = HashMap::new();
    for i in 0..SHEAF_MARKS {
        let id = i % (SHEAF_MARKS - SHEAF_COPIES);
        let written = sheaf_doc::serialize::built::to_pdf(&mark(u64::from(id) + 1), &mut pdf);
        let main = pdf.add_object(written.main);
        let page = pages[(i % PAGES) as usize];
        annots.entry(page).or_default().push(main.into());
    }
    for (page, list) in annots {
        pdf.get_dictionary_mut(page).unwrap().set("Annots", list);
    }
    let mut bytes = Vec::new();
    pdf.save_to(&mut bytes).unwrap();
    bytes
}

/// 200 OCR runs over a 1,000-page scan, each a version: what history
/// holds, by its own estimate and by RSS, beside slice 2's. The default
/// policy keeps the estimate (snapshots, steps and undone sources) within
/// [`HISTORY_BUDGET`], pruning versions as runs come (slice 12): asserted
/// after every run.
#[test]
#[ignore = "gate: cargo test -p sheaf-ops --release --test gate_7k -- --ignored --nocapture --test-threads=1"]
fn history_of_200_ocr_versions_at_1000_pages() {
    let mut d = blank(1000);
    let ids: Vec<PageId> = d.state().order().iter().copied().collect();
    let mut most = 0;
    let ((), mem) = with_mem(|| {
        for run in 0..200 {
            let layers = ids
                .iter()
                .enumerate()
                .map(|(i, &id)| (id, Arc::new(ocr_layer(run + i))));
            d.commit_ops(ocr(layers), "OCR").unwrap();
            most = most.max(d.stats().total_bytes());
        }
    });
    let stats = d.stats();
    print_table(
        "history: 200 OCR versions of 1,000 pages, 300 words a page",
        "slice 2",
        &[
            Row {
                what: "versions".into(),
                now: Some(d.version_count() as f64),
                unit: "",
                baseline: OCR_200.versions,
                gate: String::new(),
            },
            Row {
                what: "snapshots kept".into(),
                now: Some(stats.versions as f64),
                unit: "",
                baseline: OCR_200.snapshots,
                gate: String::new(),
            },
            Row {
                what: "snapshot bytes (estimate)".into(),
                now: Some(mb(stats.snapshot_bytes.iter().sum::<usize>() as u64)),
                unit: "MB",
                baseline: OCR_200.snapshot_mb,
                gate: String::new(),
            },
            Row {
                what: "step bytes (estimate)".into(),
                now: Some(mb(stats.step_bytes as u64)),
                unit: "MB",
                baseline: OCR_200.step_mb,
                gate: String::new(),
            },
            Row {
                what: "history (estimate), the most after a run".into(),
                now: Some(mb(most as u64)),
                unit: "MB",
                baseline: OCR_200.snapshot_mb + OCR_200.step_mb,
                gate: "≤ 256 MB, asserted".into(),
            },
            Row {
                what: "RSS growth".into(),
                now: mem.map(|m| mb(m.end.saturating_sub(m.start))),
                unit: "MB",
                baseline: OCR_200.rss_growth_mb,
                gate: String::new(),
            },
        ],
    );
    assert!(
        most <= HISTORY_BUDGET,
        "history held {:.1} MB",
        mb(most as u64)
    );
}

/// M5 slice 1's memory gate: [`INTAKE_PAGES`] black and white Letter
/// pages at 300 dpi ([`letter_scan`]) scanned as `sheaf scan --mode bw`
/// scans them, under the photo profile (the command's default) and then
/// the scanner's, orientation off and no OCR: a page at a time through the
/// intake into a document of no pages, landed as the command lands them
/// ([`scan::BATCHING`]), then written whole to a file beside the fixtures.
/// Each row's peak RSS is the process's over the intake and the Rewrite;
/// what it added to the RSS it started from is asserted under
/// [`INTAKE_ADDED`] for both, after the table prints.
///
/// After each row, outside its measurement, M5 slice 2's untitled sidecar
/// of the document scanned ([`untitled_rows`]); then the same for
/// [`COLOR_SAMPLE`] pages scanned in color under the scanner profile (JPEG,
/// at the intake's quality of 80), scaled up to [`INTAKE_PAGES`]. Neither
/// is a gate: the plan names none.
#[test]
#[ignore = "gate: cargo test -p sheaf-ops --release --test gate_7k -- --ignored --nocapture --test-threads=1"]
fn scan_of_500_black_and_white_pages() {
    let mut rows = Vec::new();
    let mut added = Vec::new();
    let count = |what: String, now: f64, unit| Row {
        what,
        now: Some(now),
        unit,
        baseline: f64::NAN,
        gate: String::new(),
    };
    for profile in [scan::Profile::Photo, scan::Profile::Scanner] {
        let name = format!("{profile:?} profile").to_lowercase();
        let mut opts = profile.options();
        opts.clean.mode = sheaf_image::clean::Mode::Bw;
        opts.clean.orient = false;
        let out = gate_dir().join(format!("scan-{INTAKE_PAGES}-{profile:?}.pdf"));
        let ((took, (report, session)), mem) = with_mem(|| {
            timed(|| {
                let mut session = Session::new_empty();
                let report = scan_into(&mut session, INTAKE_PAGES, &opts);
                let to = SaveTo::File {
                    path: out.clone(),
                    append: false,
                };
                let saved = session.save(to, &AskAnswers::default(), &NoProgress);
                saved.decided().unwrap();
                (report, session)
            })
        });
        assert_eq!(report.pages as u64, INTAKE_PAGES, "{name}");
        let written = sheaf_doc::pdf::Document::load(&out).unwrap();
        assert_eq!(written.get_pages().len() as u64, INTAKE_PAGES, "{name}");
        let bytes = std::fs::metadata(&out).unwrap().len();
        std::fs::remove_file(&out).unwrap();
        let rate = report.pages as f64 / took.as_secs_f64();
        rows.extend([
            count(format!("{name}, pages"), report.pages as f64, ""),
            count(
                format!("{name}, cleaned, landed and written"),
                rate,
                "pages/s",
            ),
            Row::peak(&name, mem, f64::NAN, ""),
            Row::added(&name, mem, f64::NAN, "< 400 MB, asserted"),
            count(format!("{name}, written"), mb(bytes), "MB"),
        ]);
        rows.extend(untitled_rows(&name, &session, INTAKE_PAGES, rate));
        added.extend(mem.map(|m| (name, m.peak.saturating_sub(m.start))));
    }
    let name = "color sample".to_string();
    let mut opts = scan::Profile::Scanner.options();
    opts.clean.mode = sheaf_image::clean::Mode::Color;
    opts.clean.orient = false;
    let mut session = Session::new_empty();
    let (took, report) = timed(|| scan_into(&mut session, COLOR_SAMPLE, &opts));
    assert_eq!(report.pages as u64, COLOR_SAMPLE, "{name}");
    let rate = report.pages as f64 / took.as_secs_f64();
    rows.extend([
        count(format!("{name}, pages"), report.pages as f64, ""),
        count(format!("{name}, cleaned and landed"), rate, "pages/s"),
    ]);
    rows.extend(untitled_rows(&name, &session, COLOR_SAMPLE, rate));
    print_table(
        &format!(
            "scan: {INTAKE_PAGES} black and white Letter pages at 300 dpi, a page at a time (M5 slice 1); untitled sidecars (M5 slice 2)"
        ),
        "baseline",
        &rows,
    );
    for (name, added) in added {
        assert!(
            added < INTAKE_ADDED,
            "the {name} added {:.0} MB to the RSS",
            mb(added)
        );
    }
}

/// [`LetterScans`]' first `pages` scanned into `session` as `sheaf scan`
/// scans them: a page at a time, landed by [`scan::BATCHING`] in one
/// group.
fn scan_into(session: &mut Session, pages: u64, opts: &scan::ScanOptions) -> scan::ScanReport {
    let mut landing = SessionLanding::new(session, "Scan");
    let mut pages = LetterScans(0..pages);
    let report = intake(
        &mut pages,
        opts,
        None,
        &mut landing,
        scan::BATCHING,
        &NoProgress,
    );
    let report = report.unwrap();
    landing.finish();
    report
}

/// M5 slice 2's untitled sidecar of `session`'s document, `pages` pages
/// scanned at `rate` a second: written once whole beside the fixtures
/// (timed, then removed) and its size, and what sidecars written as each
/// batch lands would write in all over a scan of [`INTAKE_PAGES`]
/// ([`sidecars_in_all`]), in the command line's batches and in the app's
/// at that pace ([`app_batch`]). A sample of fewer pages is scaled up to
/// them by its pages' share. The app writes no sidecar while one is being
/// written, so what it writes in all is at most that.
fn untitled_rows(name: &str, session: &Session, pages: u64, rate: f64) -> Vec<Row> {
    let folder = gate_dir().join("recovery");
    let claim = sheaf_doc::recovery::claim_untitled(&folder, "Untitled scan 1").unwrap();
    let claim = claim.expect("no other claim");
    let input = session.doc.recovery_input();
    let write = || sheaf_doc::recovery::write_untitled(&input, &claim, &folder, &NoProgress);
    let (wrote, size) = timed(|| write().unwrap());
    drop(claim);
    std::fs::remove_dir_all(&folder).unwrap();
    let size = size as u64;
    let whole = size * INTAKE_PAGES / pages;
    let row = |what: String, bytes: u64| Row {
        what: format!("{name}, {what}"),
        now: Some(mb(bytes)),
        unit: "MB",
        baseline: f64::NAN,
        gate: String::new(),
    };
    let (cli, app) = (scan::BATCHING.pages as u64, app_batch(rate));
    let mut rows = vec![
        Row::time(
            &format!("{name}, untitled sidecar written"),
            wrote,
            f64::NAN,
            "",
        ),
        row("untitled sidecar".into(), size),
    ];
    if pages != INTAKE_PAGES {
        rows.push(row(format!("{INTAKE_PAGES} pages' sidecar, scaled"), whole));
    }
    rows.extend([
        row(
            format!("sidecars in all, {cli} a batch"),
            sidecars_in_all(whole, INTAKE_PAGES, cli),
        ),
        row(
            format!("the app's in all, {app} a batch"),
            sidecars_in_all(whole, INTAKE_PAGES, app),
        ),
    ]);
    rows
}

/// What untitled sidecars, one written as each batch of `batch` pages
/// lands, write in all over a scan of `pages` pages whose whole sidecar
/// is `whole` bytes: each the document so far, its pages' share of the
/// whole.
fn sidecars_in_all(whole: u64, pages: u64, batch: u64) -> u64 {
    let batches = pages.div_ceil(batch);
    (1..=batches)
        .map(|k| whole * (k * batch).min(pages) / pages)
        .sum()
}

/// The pages a batch holds in the app ([`Batching::DEFAULT`]) when they
/// come at `rate` a second: as many as come within its wait, up to its
/// count.
fn app_batch(rate: f64) -> u64 {
    let batching = Batching::DEFAULT;
    let wait = batching.wait.map_or(f64::INFINITY, |w| w.as_secs_f64());
    ((wait * rate).ceil() as u64).clamp(1, batching.pages as u64)
}

/// [`letter_scan`]'s pages of the seeds in the range, each made as the
/// intake asks for it.
struct LetterScans(std::ops::Range<u64>);

impl Pages for LetterScans {
    fn next(&mut self, _: &dyn Progress) -> anyhow::Result<Option<RawPage>> {
        Ok(self.0.next().map(|seed| RawPage {
            image: letter_scan(seed),
            name: format!("page {seed}"),
        }))
    }

    fn count(&self) -> Option<usize> {
        Some(self.0.end as usize)
    }
}

/// A Letter page scanned at 300 dpi: off-white paper with a little sensor
/// noise, lines of words of "letters" (some with ascenders), skewed by up
/// to a degree either way. The noise, the words, the lines' lengths and
/// the skew come from `seed`, so no two pages are alike, nor any two
/// batches: alike batches would be one source in the store, and measure
/// less than a scan holds.
fn letter_scan(seed: u64) -> RgbImage {
    let mut rng = fastrand::Rng::with_seed(seed);
    let (w, h) = LETTER_300;
    let mut img = RgbImage::from_fn(w, h, |_, _| {
        let v = 236 + rng.u8(0..9);
        Rgb([v, v, v.saturating_sub(4)])
    });
    // Each column of ink lower by `slope` a pixel to the right of the
    // middle: a skew, for straightening to take out.
    let slope = (rng.f32() * 2.0 - 1.0).to_radians().tan();
    for line in 0..36u32 {
        let (bottom, end) = (360 + line * 76, rng.u32(1500..2100));
        let mut x = 300;
        while x < end {
            for _ in 0..rng.u32(2..10) {
                let (lw, lh) = (rng.u32(14..30), if rng.u8(0..4) == 0 { 40 } else { 28 });
                for xx in x..x + lw {
                    let drop = ((xx as f32 - w as f32 / 2.0) * slope).round() as i32;
                    let foot = bottom.saturating_add_signed(drop);
                    for yy in foot - lh..foot {
                        img.put_pixel(xx, yy, Rgb([30, 30, 30]));
                    }
                }
                x += lw + 5;
            }
            x += rng.u32(24..40);
        }
    }
    img
}

/// M5 slice 3's gate: a Letter page with no code read as separators are
/// found (`codes::read`: its patch bars, then its barcode), on one thread,
/// each row the median of [`CODES_RUNS`] after a first read, which must
/// find nothing. Read for sheaf's sheet (QR) and patch codes, and
/// asserted within [`CODES_GATE`] when [`CODES`] is set: sheaf-image's
/// page of glyph-like strokes (`codes::fixture::text_page`, the bench's
/// kind of page) drawn at 150 dpi in gray and in black and white, and the
/// synthetic and heavy 7k's first pages, real glyphs (Helvetica, and the
/// heavy's embedded DejaVu), drawn as separators are found: their content
/// alone at 150 dpi in gray. Measured only: the stroke page read for every
/// symbology at 150 dpi in gray and at 200 in black and white (a rule's
/// 1D codes), and its patch bars alone. The baselines are the M5 bench's:
/// its text page decoded for every separator symbology at 150 dpi in
/// black and white (44 ms) and at 200 (70 ms), and its patch reader
/// (about 5 ms).
#[test]
#[ignore = "gate: cargo test -p sheaf-ops --release --test gate_7k -- --ignored --nocapture --test-threads=1"]
fn codes_on_a_page_with_none() {
    let stroke = text_page(42, None);
    let (gray, _) = degrade(&stroke, 300, &[Dpi(150)]);
    let (bw, _) = degrade(&gray, 150, &[Threshold(128)]);
    let (bw_200, _) = degrade(&stroke, 300, &[Dpi(200), Threshold(128)]);
    let (synthetic, heavy) = (content_at_150(Kind::Synthetic), content_at_150(Kind::Heavy));
    let gate = format!("≤ {} ms, asserted with {CODES}", CODES_GATE.as_millis());
    let mut rows = Vec::new();
    let mut over = Vec::new();
    for (page, image) in [
        ("stroke page, 150 dpi gray", &gray),
        ("stroke page, 150 dpi 1-bit", &bw),
        ("synthetic's page 1, 150 dpi", &synthetic),
        ("heavy's page 1, 150 dpi", &heavy),
    ] {
        let what = format!("{page}, QR + patches");
        let took = read_timed(&what, image, 150.0, &[Symbology::Qr]);
        if took > CODES_GATE {
            over.push(format!("{what}: {:.1} ms", ms(took)));
        }
        rows.push(Row::time(&what, took, 44.0, &gate));
    }
    // Measured only: every symbology, as rules read them beside sheaf's
    // sheet, and the patch bars alone (`Rxing` reads nothing for none).
    let mut measured = |what: &str, image, dpi, symbologies: &[Symbology], bench| {
        let took = read_timed(what, image, dpi, symbologies);
        rows.push(Row::time(what, took, bench, ""));
    };
    let all = &Symbology::ALL;
    measured(
        "stroke page, 150 dpi gray, all + patches",
        &gray,
        150.0,
        all,
        44.0,
    );
    measured(
        "stroke page, 200 dpi 1-bit, all + patches",
        &bw_200,
        200.0,
        all,
        70.0,
    );
    measured(
        "stroke page, 150 dpi gray, patches alone",
        &gray,
        150.0,
        &[],
        5.0,
    );
    print_table(
        "codes on a Letter page with none, one thread (M5 slice 3)",
        "bench",
        &rows,
    );
    if std::env::var_os(CODES).is_some() {
        assert!(
            over.is_empty(),
            "over {} ms: {}",
            CODES_GATE.as_millis(),
            over.join("; ")
        );
    }
}

/// [`codes::read`] of `page`, at `dpi`, for `symbologies`, which must
/// find nothing: the median of [`CODES_RUNS`] reads after that first one.
fn read_timed(what: &str, page: &GrayImage, dpi: f32, symbologies: &[Symbology]) -> Duration {
    let read = || codes::read(page, dpi, symbologies, &|_| true, &codes::Rxing);
    let nothing = PageCodes {
        patch: None,
        code: None,
    };
    assert_eq!(read(), nothing, "{what}");
    median((0..CODES_RUNS).map(|_| timed(read).0).collect())
}

/// The `kind` fixture's first page drawn as separators are found (M5
/// proposal 15): its content alone, at 150 dpi, in gray.
fn content_at_150(kind: Kind) -> GrayImage {
    let bytes = sheaf_util::read_file(&fixture(kind)).unwrap();
    let engine = PdfiumEngine::open_bytes(bytes, None).unwrap();
    common::drawn(&engine, 0, 150.0).unwrap()
}

/// The workspace's root: this crate is two below it.
fn workspace() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .expect("crates/sheaf-ops is two below the workspace")
        .to_path_buf()
}

/// The `kind` fixture, made by `bench/gen.py` when it's missing, older
/// than the generator or not [`Kind::bytes`] long. A synthetic or scanned
/// fixture gen.py makes at another length isn't slice 2's, and fails; a
/// heavy one is another font's, and only warns.
fn fixture(kind: Kind) -> PathBuf {
    let path = gate_dir().join(format!("{}-{PAGES}.pdf", kind.name()));
    let generator = workspace().join("bench/gen.py");
    let len = |p: &Path| std::fs::metadata(p).map(|m| m.len()).ok();
    let modified = |p: &Path| std::fs::metadata(p).and_then(|m| m.modified()).ok();
    let stale = match (modified(&path), modified(&generator)) {
        (Some(made), Some(changed)) => made < changed || len(&path) != Some(kind.bytes()),
        _ => true,
    };
    if stale {
        let out = Command::new("python3")
            .arg("-I")
            .arg(&generator)
            .args([kind.name(), &PAGES.to_string()])
            .arg(&path)
            .output()
            .unwrap_or_else(|e| panic!("running python3 for {}: {e}", generator.display()));
        assert!(
            out.status.success(),
            "bench/gen.py {} failed ({}):\n{}",
            kind.name(),
            out.status,
            String::from_utf8_lossy(&out.stderr)
        );
        print!("{}", String::from_utf8_lossy(&out.stdout));
    }
    let made = len(&path).unwrap();
    if made != kind.bytes() {
        let why = format!(
            "{} is {made} bytes, not the {} slice 2 measured",
            path.display(),
            kind.bytes()
        );
        assert!(
            kind == Kind::Heavy,
            "{why}: gen.py makes another fixture now; take the baselines again"
        );
        println!("warning: {why}: gen.py's --font isn't DejaVuSans.ttf, so HEAVY doesn't apply");
    }
    path
}

/// The `kind` fixture encrypted with AES-256, its user password
/// [`USER`], as `<kind>-7000-aes256.pdf` beside it: made by
/// `Document::encrypt` (then `Document::save`, which writes no object streams)
/// when it's missing or older than the fixture. A fixture with no `/ID` is
/// given one, as a file with `/Encrypt` must have.
fn aes_256(kind: Kind, fixture: &Path) -> PathBuf {
    let path = fixture.with_file_name(format!("{}-{PAGES}-aes256.pdf", kind.name()));
    let modified = |p: &Path| std::fs::metadata(p).and_then(|m| m.modified()).ok();
    if modified(&path) < modified(fixture) {
        let mut pdf = sheaf_doc::pdf::Document::load(fixture).unwrap();
        if !pdf.trailer.has(b"ID") {
            let id = literal("sheaf 7k gate id");
            pdf.trailer.set("ID", vec![id.clone(), id]);
        }
        let [.., (_, state)] = rc4_aes_128_and_aes_256(&pdf);
        pdf.encrypt(&state).unwrap();
        pdf.save(&path).unwrap();
    }
    path
}

/// `fixture` copied to `work`, for a document to be opened from and saved
/// to: synced, so a save's sync doesn't write the copy out too.
fn work_copy(fixture: &Path, work: &Path) {
    std::fs::copy(fixture, work).unwrap();
    std::fs::File::open(work).unwrap().sync_all().unwrap();
}

/// Where the fixtures go: `$SHEAF_GATE_DIR`, else `target/gate-7k/`.
fn gate_dir() -> PathBuf {
    std::env::var_os("SHEAF_GATE_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| workspace().join("target/gate-7k"))
}

/// A document of `pages` blank Letter pages, in a store of its own.
fn blank(pages: u32) -> Document {
    let store = Store::new();
    let primary = sheaf_doc::store::blank(&store, pages);
    Document::new(
        store,
        primary,
        "a.pdf".into(),
        None,
        &[],
        sheaf_doc::history::default_policy(),
    )
}

/// A connector pair labelled "1" from page `a` to page `b`: every pair is
/// of one group.
fn connector(a: PageId, b: PageId) -> Op {
    let at = |page| Anchor {
        page: PageRef::Id(page),
        rect: Box2 {
            x: 10.0,
            y: 10.0,
            w: 22.0,
            h: 22.0,
        },
    };
    Op::AddConnector {
        a: at(a),
        b: at(b),
        label: "1".into(),
        style: Style {
            color: [255, 0, 0],
            opacity: 1.0,
            stroke: 1.0,
            fill: None,
            dashed: false,
            cloudy: false,
        },
        locals: Vec::new(),
    }
}

/// A small red square, `id` 0 for the document to assign one.
fn square(id: u64) -> Annot {
    Annot {
        id: AnnotId(id),
        kind: AnnotKind::Square {
            rect: Box2 {
                x: 1.0,
                y: 1.0,
                w: 5.0,
                h: 5.0,
            },
        },
        color: [255, 0, 0],
        opacity: 1.0,
        stroke: 1.0,
        author: "t".into(),
        contents: String::new(),
        modified: String::new(),
        created: String::new(),
        fill: None,
        dashed: false,
        cloudy: false,
        turn: Rotation::R0,
        name: String::new(),
    }
}

/// A FreeText of two short lines, `id` as [`square`]'s.
fn free_text(id: u64) -> Annot {
    Annot {
        kind: AnnotKind::FreeText {
            rect: Box2 {
                x: 20.0,
                y: 20.0,
                w: 120.0,
                h: 40.0,
            },
            size: 10.0,
        },
        contents: "Checked against the ledger, see exhibit 4".into(),
        ..square(id)
    }
}

/// A text stamp, `id` as [`square`]'s.
fn text_stamp(id: u64) -> Annot {
    Annot {
        kind: AnnotKind::TextStamp {
            rect: Box2 {
                x: 200.0,
                y: 20.0,
                w: 110.0,
                h: 36.0,
            },
            text: "APPROVED\nby t".into(),
            status: false,
        },
        ..square(id)
    }
}

/// A Letter page's OCR text: 30 lines of 10 words down the page, picked
/// by `seed`.
fn ocr_layer(seed: usize) -> TextLayer {
    const WORDS: [&str; 8] = [
        "the", "witness", "said", "exhibit", "of", "page", "2024", "counsel",
    ];
    let mut words = Vec::with_capacity(300);
    let mut lines = Vec::with_capacity(30);
    for line in 0..30 {
        let first = words.len();
        for i in 0..10 {
            words.push(OcrWord {
                text: WORDS[(seed + line * 10 + i) % WORDS.len()].into(),
                rect: Box2 {
                    x: 72.0 + 46.0 * i as f32,
                    y: 708.0 - 20.0 * line as f32,
                    w: 42.0,
                    h: 12.0,
                },
                confidence: 0.9,
            });
        }
        lines.push(first..words.len());
    }
    TextLayer {
        words,
        lines,
        upright: Rotation::R0,
        engine: "gate".into(),
    }
}

/// One line of a table.
struct Row {
    what: String,
    /// None where it can't be measured here (RSS off Linux).
    now: Option<f64>,
    unit: &'static str,
    baseline: f64,
    gate: String,
}

impl Row {
    /// This row of the pure-Rust engine's beside `limit`, what PDFium's is
    /// held to, `how` (at most, at least); none where that's NaN.
    fn beside(self, limit: f64, how: &str) -> Row {
        Row {
            baseline: limit,
            gate: if limit.is_nan() { "" } else { how }.into(),
            ..self
        }
    }

    /// A count of `what`.
    fn count(what: &str, n: usize) -> Row {
        Row {
            what: what.into(),
            now: Some(n as f64),
            unit: "",
            baseline: f64::NAN,
            gate: String::new(),
        }
    }

    fn time(what: &str, now: Duration, baseline_ms: f64, gate: impl Into<String>) -> Row {
        Row {
            what: what.into(),
            now: Some(ms(now)),
            unit: "ms",
            baseline: baseline_ms,
            gate: gate.into(),
        }
    }

    /// The peak RSS over `what`.
    fn peak(what: &str, mem: Option<Mem>, baseline_mb: f64, gate: impl Into<String>) -> Row {
        Row {
            what: format!("{what}, peak RSS"),
            now: mem.map(|m| mb(m.peak)),
            unit: "MB",
            baseline: baseline_mb,
            gate: gate.into(),
        }
    }

    /// What `what` left resident past the RSS the process held when it
    /// started.
    fn held(what: &str, mem: Option<Mem>) -> Row {
        Row {
            what: format!("{what}, RSS held after"),
            now: mem.map(|m| mb(m.end.saturating_sub(m.start))),
            unit: "MB",
            baseline: f64::NAN,
            gate: String::new(),
        }
    }

    /// What `what` added to the RSS the process held when it started.
    fn added(what: &str, mem: Option<Mem>, baseline_mb: f64, gate: impl Into<String>) -> Row {
        Row {
            what: format!("{what}, RSS added"),
            now: mem.map(|m| mb(m.peak.saturating_sub(m.start))),
            unit: "MB",
            baseline: baseline_mb,
            gate: gate.into(),
        }
    }
}

/// `rows` under `title`, beside the baselines `against` names.
fn print_table(title: &str, against: &str, rows: &[Row]) {
    println!("\n{title}");
    println!(
        "  {:<44} {:>14} {:>14} {:>6}  gate",
        "", "now", against, "ratio"
    );
    for r in rows {
        let now = r.now.map_or("n/a".into(), |v| amount(v, r.unit));
        let ratio = match r.now {
            Some(v) if r.baseline > 0.0 => format!("{:.2}", v / r.baseline),
            _ => "n/a".into(),
        };
        let baseline = match r.baseline {
            b if b.is_nan() => "n/a".into(),
            b => amount(b, r.unit),
        };
        println!(
            "  {:<44} {:>14} {:>14} {:>6}  {}",
            r.what, now, baseline, ratio, r.gate
        );
    }
}

/// `v` in `unit`, to about three figures; a count (no unit) whole.
fn amount(v: f64, unit: &str) -> String {
    let digits = match v {
        _ if unit.is_empty() => 0,
        v if v < 1.0 => 3,
        v if v < 10.0 => 2,
        v if v < 100.0 => 1,
        _ => 0,
    };
    format!("{v:.digits$} {unit}").trim_end().to_string()
}

fn ms(d: Duration) -> f64 {
    d.as_secs_f64() * 1e3
}

fn mb(bytes: u64) -> f64 {
    bytes as f64 / f64::from(1 << 20)
}

/// How long `f` takes, and what it returns.
fn timed<T>(f: impl FnOnce() -> T) -> (Duration, T) {
    let start = Instant::now();
    let out = f();
    (start.elapsed(), out)
}

fn median(mut times: Vec<Duration>) -> Duration {
    times.sort();
    times[times.len() / 2]
}

/// `f` run `n` times: the median of the times it returns, and the memory
/// over its first run. `f` times what it measures itself, so it can set
/// up and clean up around it.
fn measure(n: usize, mut f: impl FnMut() -> Duration) -> (Duration, Option<Mem>) {
    let (first, mem) = with_mem(&mut f);
    let mut times = vec![first];
    times.extend((1..n).map(|_| f()));
    (median(times), mem)
}

/// The process's resident memory over a run, in bytes.
#[derive(Debug, Clone, Copy)]
struct Mem {
    start: u64,
    /// The most at any point in the run.
    peak: u64,
    end: u64,
}

/// What `f` returns, and the memory it took: the peak is `VmHWM`, reset
/// to the resident set at the start (`clear_refs` 5). None off Linux.
fn with_mem<T>(f: impl FnOnce() -> T) -> (T, Option<Mem>) {
    release_free_memory();
    let reset = std::fs::write("/proc/self/clear_refs", "5").is_ok();
    let start = status("VmRSS");
    let out = f();
    let mem = match (reset, start, status("VmHWM"), status("VmRSS")) {
        (true, Some(start), Some(peak), Some(end)) => Some(Mem { start, peak, end }),
        _ => None,
    };
    (out, mem)
}

/// Hand the allocator's free pages back to the system, so a run starts
/// from what is live. Without it, what earlier rows and tests freed stays
/// resident, and a run reuses it without its peak moving.
fn release_free_memory() {
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    {
        unsafe extern "C" {
            fn malloc_trim(pad: usize) -> std::ffi::c_int;
        }
        // SAFETY: glibc's malloc_trim only releases memory nothing holds.
        unsafe { malloc_trim(0) };
    }
}

/// A field of `/proc/self/status` given in kB, in bytes.
fn status(field: &str) -> Option<u64> {
    kb_field("/proc/self/status", field)
}

/// A field of a `/proc` file that gives it in kB, in bytes.
fn kb_field(file: &str, field: &str) -> Option<u64> {
    let text = std::fs::read_to_string(file).ok()?;
    text.lines().find_map(|line| {
        let kb = line
            .strip_prefix(field)?
            .strip_prefix(':')?
            .trim()
            .strip_suffix(" kB")?;
        kb.parse::<u64>().ok().map(|kb| kb * 1024)
    })
}
