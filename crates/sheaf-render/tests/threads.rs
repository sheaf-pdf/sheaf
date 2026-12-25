//! Documents open, size and draw from several threads at once, as the
//! app's render worker does beside the threads that open an engine of
//! their own (a print, an export, a scan for blank pages). PDFium parsing
//! on two threads at once leaves its parser broken for the rest of the
//! process: most loads failed with `FormatError` (M10 slice 1's note).
//! pdfium-render 0.9.4's `thread_safe` lock left some calls out (one of
//! them in every load); one lock held across every use of PDFium fixed
//! it: sheaf-render's own until M18 slice 25, and since then the PDF
//! family's adapter's (`PdfiumBackend::lock`), which the adapter's calls
//! and sheaf's own on PDFium both hold, and which this test now
//! exercises. pdfium-render 0.9.6 locks every call. With sheaf-render's
//! lock made to exclude nothing, this test failed every run under 0.9.4
//! and passed ten runs of ten under 0.9.6 (M18 slice 26), which shows no
//! failure, not that none is left; a lock across every use stays, and
//! the note on `sheaf_render::pdfium::backend` says why.
//!
//! The pure-Rust engine holds no lock (M18 slice 28), so its documents open
//! and draw with no turns taken, and one document of its draws on several
//! threads at once, as the pool asks it to: each page must come out as one
//! thread drawing them in turn has it.
//!
//! The documents are forms built in code, and some of the forms in Greg's
//! corpus when it's there (see `sheaf_doc::forms::corpus`).
//!
//! Needs libpdfium (`scripts/fetch-pdfium.sh`), like the app itself.

use std::sync::{Arc, Barrier, Mutex};

use sheaf_doc::forms::corpus::Corpus;
use sheaf_doc::forms::fixture::{self, Form};
use sheaf_edit::{PageSize, Rotation};
use sheaf_image::raster::PixelFormat;
use sheaf_render::pdfium::{PdfiumEngine, render_appearances};
use sheaf_render::{Draw, EngineDoc, Job, PageIndex, RenderEngine};

const THREADS: usize = 8;

/// Times each thread uses the forms built here: on two cores, one round
/// is over too soon for the threads to overlap much. (On one they hardly
/// overlap at all, and the test can't catch the bug.)
const ROUNDS: usize = 4;

/// Corpus forms used at most, so the test takes a second or two: the
/// threads take turns in PDFium.
const FROM_CORPUS: usize = 16;

/// What a page is drawn at where it isn't PDFium's to size.
const LETTER: PageSize = PageSize {
    width: 612.0,
    height: 792.0,
};

type Docs = Vec<(String, Arc<[u8]>)>;

/// Forms of a few sizes and kinds.
fn fixtures() -> Docs {
    let mut out = vec![("every kind".into(), fixture::every_kind().bytes())];
    let mut hybrid = fixture::every_kind();
    hybrid.xfa();
    out.push(("hybrid".into(), hybrid.bytes()));
    for pages in [1, 4, 12] {
        let mut form = Form::new(pages);
        for page in 0..pages {
            for i in 0..20 {
                let name = format!("p{page}.f{i}");
                if i % 4 == 3 {
                    form.check_box(&name, page, fixture::row(i), i % 8 == 3);
                } else {
                    let id = form.text(&name, page, fixture::row(i));
                    form.fill(id, &name);
                }
            }
        }
        out.push((format!("{pages} pages"), form.bytes()));
    }
    out.into_iter().map(|(name, b)| (name, b.into())).collect()
}

/// Up to [`FROM_CORPUS`] of the corpus's forms, from across it, but none
/// of the SafeDocs sample; and only those that open and draw from one
/// thread, since the corpus keeps damaged files too.
fn corpus(engine: RenderEngine) -> Docs {
    let Some(corpus) = Corpus::find() else {
        return Vec::new();
    };
    let entries: Vec<_> = corpus
        .forms()
        .unwrap()
        .into_iter()
        .filter(|e| !e.path.starts_with("forms/safedocs/"))
        .collect();
    entries
        .iter()
        .step_by(entries.len().div_ceil(FROM_CORPUS).max(1))
        .filter_map(|e| {
            Some((
                e.path.clone(),
                Arc::from(std::fs::read(corpus.path(e)).ok()?),
            ))
        })
        .filter(|(_, bytes)| use_document(engine, bytes, true).is_ok())
        .collect()
}

/// What the app does with a document: open it, size its pages and read
/// the first page's text; and if `draw`, draw that page, as the page view
/// does and as a viewer of appearances only does. The pure-Rust engine is
/// asked for the drawing alone: sheaf reads the rest for itself.
fn use_document(engine: RenderEngine, bytes: &Arc<[u8]>, draw: bool) -> anyhow::Result<()> {
    if engine == RenderEngine::Rust {
        let doc = EngineDoc::open_segments(engine, vec![bytes.clone()], None)?;
        if draw {
            let page = Job::Page {
                width: 40,
                rotation: Rotation::R0,
            };
            doc.draw(PageIndex(0), LETTER, page, PixelFormat::Bgra, Draw::ALL)?;
        }
        return Ok(());
    }
    let engine = PdfiumEngine::open_bytes(bytes.clone(), None)?;
    for i in 0..engine.page_count() {
        engine.page_size(PageIndex(i))?;
    }
    engine.page_text(PageIndex(0))?;
    if draw {
        engine.render_page(PageIndex(0), 40, PixelFormat::Bgra)?;
        render_appearances(bytes, None, PageIndex(0), 40)?;
    }
    Ok(())
}

#[test]
fn documents_open_from_several_threads() {
    open_from_several_threads(RenderEngine::Pdfium);
}

#[test]
fn rust_documents_open_from_several_threads() {
    open_from_several_threads(RenderEngine::Rust);
}

fn open_from_several_threads(engine: RenderEngine) {
    let mut docs = fixtures();
    let built = docs.len();
    let found = corpus(engine);
    eprintln!("{built} forms built here, {} from the corpus", found.len());
    docs.extend(found);
    // Which documents each thread uses, in turn: the built ones ROUNDS
    // times, those from the corpus once.
    let uses: Vec<usize> = (0..ROUNDS)
        .flat_map(|_| 0..built)
        .chain(built..docs.len())
        .collect();

    let failed = Mutex::new(Vec::new());
    std::thread::scope(|s| {
        for t in 0..THREADS {
            let (docs, uses, failed) = (&docs, &uses, &failed);
            s.spawn(move || {
                // Each thread starts at a different one, and draws an
                // eighth of them.
                for &i in uses.iter().cycle().skip(t).take(uses.len()) {
                    let (name, bytes) = &docs[i];
                    if let Err(e) = use_document(engine, bytes, i % THREADS == t) {
                        failed.lock().unwrap().push(format!("{name}: {e:#}"));
                    }
                }
            });
        }
    });
    let failed = failed.into_inner().unwrap();
    assert!(
        failed.is_empty(),
        "{} of {} failed, first {:#?}",
        failed.len(),
        uses.len() * THREADS,
        &failed[..failed.len().min(5)]
    );

    // And the engine still opens them from one thread.
    for (name, bytes) in &docs {
        use_document(engine, bytes, false).unwrap_or_else(|e| panic!("{name}: {e:#}"));
    }
}

/// Pages of the pure-Rust engine's documents drawn at once.
const PAGES: u32 = 12;

/// One document of the pure-Rust engine, drawn first by several threads at
/// once, each every page from a different one on, whole and a turned tile:
/// every render holds the bytes another opening of it gives one thread
/// drawing in turn. Each round's document is a fresh one, so the threads
/// meet over what a first draw reads and keeps (its fonts among them).
#[test]
fn one_rust_document_draws_alike_from_several_threads_at_once() {
    let mut form = Form::new(PAGES as usize);
    for page in 0..PAGES as usize {
        for i in 0..12 {
            let id = form.text(&format!("p{page}.f{i}"), page, fixture::row(i));
            form.fill(id, &format!("page {page}, field {i}"));
        }
    }
    let bytes: Arc<[u8]> = form.bytes().into();
    let open = || EngineDoc::open_segments(RenderEngine::Rust, vec![bytes.clone()], None).unwrap();
    let draw = |doc: &EngineDoc, page: u32| {
        let whole = Job::Page {
            width: 300,
            rotation: Rotation::R0,
        };
        let tile = Job::Tile {
            page_width: 1584,
            page_height: 1224,
            x: 200,
            y: 100,
            w: 512,
            h: 512,
            rotation: Rotation::R90,
        };
        [whole, tile].map(|job| {
            let format = PixelFormat::Bgra;
            (doc.draw(PageIndex(page), LETTER, job, format, Draw::ALL))
                .unwrap()
                .data
        })
    };
    let alone = open();
    let want: Vec<_> = (0..PAGES).map(|page| draw(&alone, page)).collect();
    // The pages differ, so a page drawn for another would show.
    for (i, a) in want.iter().enumerate() {
        assert!(want[..i].iter().all(|b| a != b), "page {i} is another's");
    }
    for round in 0..ROUNDS {
        let doc = open();
        let start = Barrier::new(THREADS);
        std::thread::scope(|s| {
            for t in 0..THREADS as u32 {
                let (doc, start, want, draw) = (&doc, &start, &want, &draw);
                s.spawn(move || {
                    start.wait();
                    for page in (0..PAGES).map(|i| (i + t) % PAGES) {
                        assert!(
                            draw(doc, page) == want[page as usize],
                            "round {round}, thread {t}: page {page} isn't as it draws alone"
                        );
                    }
                });
            }
        });
    }
}
