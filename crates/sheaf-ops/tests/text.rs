//! A document's text (M10.5 §10.5, slice 14; M18 slice 27): each page's
//! characters, read by the PDF family from the document's objects as the
//! page draws under the caller's inputs, beside PDFium's. An
//! untouched page, an inserted file's (turned, its text read upright), a
//! duplicate, a crop and a page with recognized text and a header not yet
//! saved each have their words, the header and the recognized words only
//! under inputs that draw them, and a page edited where its content alone
//! isn't has its base page's characters where PDFium puts them. A source
//! PDFium refuses has the text the saved file has, before the refusal is
//! known and after. What a page is read from, its delta's objects, reads to
//! the bit as the bytes it's drawn from do; reading opens no engine and
//! waits for none; a page that doesn't read fails alone; and a text's
//! thread ends with it. Characters are
//! kept by render key: asked again, or of a duplicate, they're at hand,
//! and an edit reads them again. A search walks the pages in the
//! document's order and hits each where it draws, a refused source's too.
//! A plugin reads each page as the file will draw it,
//! recognized text and a header not yet saved with it, but no field's
//! value. Recognized text sheaf saved over a page whose content leaves
//! its graphics state changed stays on its words under a header set
//! later, on the screen and saved (slice 18). Over the corpus's turned or
//! offset pages, a duplicate's characters are its source page's within 1/16
//! pt, as PDFium reads its group's realization and as the text does.
//!
//! Needs libpdfium (`scripts/fetch-pdfium.sh`), like the app itself; the
//! corpus test skips without the corpus.

mod common;

use std::path::Path;
use std::sync::Arc;

use futures::StreamExt;
use futures::executor::block_on;
use sheaf_doc::forms::corpus::{Corpus, Entry, each_entry};
use sheaf_doc::geom::{Affine, Geom};
use sheaf_doc::materialize::How;
use sheaf_doc::pdf::{Document as Pdf, Object, Stream, XrefKind, dictionary};
use sheaf_doc::realize::{EngineKey, GroupKey, OcgOverride, Realizer, ViewInputs};
use sheaf_doc::serialize::fixture::revision_cut_out;
use sheaf_doc::store::BlobKind;
use sheaf_doc::text_layer::fixture as saved;
use sheaf_doc::tx::fixture as fx;
use sheaf_doc::{
    Box2, DocState, Document, OcrWord, PageChars, PageId, Query, Store, TextOpts, TextService,
};
use sheaf_edit::{Margins, Rotation};
use sheaf_image::raster::PixelFormat;
use sheaf_ops::text::{Found, Text};
use sheaf_render::pdfium::PdfiumEngine;
use sheaf_render::{Budget, Draw, Job, Opener, PageIndex, Req, Target, is_refused};

use common::{file, opened, read_apart, ready, views, written};

/// A Letter page the file turns 90°, its crop box off the origin, with
/// "Inserted upright" drawn up it: upright as the page shows.
fn turned() -> Vec<u8> {
    let mut pdf = Pdf::with_version("1.5");
    let pages = pdf.new_object_id();
    let font = dictionary! {
        "Type" => Object::name("Font"),
        "Subtype" => Object::name("Type1"),
        "BaseFont" => Object::name("Helvetica"),
    };
    let content = b"BT /F1 18 Tf 0 1 -1 0 300 200 Tm (Inserted upright) Tj ET".to_vec();
    let content = pdf.add_object(Stream::new(dictionary! {}, content));
    let page = pdf.add_object(dictionary! {
        "Type" => Object::name("Page"),
        "Parent" => pages,
        "MediaBox" => vec![0.into(), 0.into(), 612.into(), 792.into()],
        "CropBox" => vec![36.into(), 48.5.into(), 560.into(), 740.into()],
        "Rotate" => 90,
        "Resources" => dictionary! { "Font" => dictionary! { "F1" => font } },
        "Contents" => content,
    });
    pdf.objects.insert(
        pages,
        dictionary! {
            "Type" => Object::name("Pages"), "Kids" => vec![page.into()], "Count" => 1,
        }
        .into(),
    );
    let catalog =
        pdf.add_object(dictionary! { "Type" => Object::name("Catalog"), "Pages" => pages });
    pdf.trailer.set("Root", catalog);
    let mut bytes = Vec::new();
    pdf.save_to(&mut bytes).unwrap();
    bytes
}

/// Page `page` of `d`'s characters under `inputs`, through the text
/// service.
fn read(text: &Text, d: &Document, page: PageId, inputs: &ViewInputs) -> Arc<PageChars> {
    let o = TextOpts {
        inputs: inputs.clone(),
    };
    TextService::chars(text, &d.snapshot(), page, &o).unwrap()
}

/// The words of `chars`, in reading order.
fn words(chars: &PageChars) -> Vec<String> {
    chars.words().into_iter().map(|(w, ..)| w).collect()
}

/// The words of `chars`, sorted.
fn sorted(chars: &PageChars) -> Vec<String> {
    let mut words = words(chars);
    words.sort();
    words
}

/// Page `index` of `bytes`, read by PDFium.
fn pdfium_s(bytes: &[u8], index: u32) -> PageChars {
    let engine = PdfiumEngine::open_bytes(bytes.into(), None).unwrap();
    let chars = engine.page_chars(PageIndex(index)).unwrap();
    PageChars::from_engine(chars.into_iter().map(|c| (c.ch, c.rect, c.angle)))
}

/// Whether two boxes' edges are within 1/16 pt.
fn near(a: Box2, b: Box2) -> bool {
    let by = 1.0 / 16.0;
    (a.x - b.x).abs() <= by
        && (a.y - b.y).abs() <= by
        && (a.right() - b.right()).abs() <= by
        && (a.bottom() - b.bottom()).abs() <= by
}

/// Whether `a` is inside `b`, but for `by` points past any edge.
fn inside(a: Box2, b: Box2, by: f32) -> bool {
    a.x >= b.x - by
        && a.y >= b.y - by
        && a.right() <= b.right() + by
        && a.bottom() <= b.bottom() + by
}

/// Where two pages' characters first differ: in a character, its line or
/// its box by more than 1/16 pt, or in how many there are or which way
/// they read. None when they don't.
fn differ(ours: &PageChars, theirs: &PageChars) -> Option<String> {
    if (ours.len(), ours.upright) != (theirs.len(), theirs.upright) {
        return Some(format!(
            "{} characters read {:?}, theirs {} read {:?}",
            ours.len(),
            ours.upright,
            theirs.len(),
            theirs.upright
        ));
    }
    apart_at(ours, theirs, near)
}

/// [`differ`], of pages with text in a standard 14 font nothing gives the
/// heights of, as these fixtures' and sheaf's own headers are: the family
/// takes Adobe's, PDFium those of the face it draws in, each taller (M18
/// slice 27, `sheaf-render/tests/text_page.rs`'s `GUESSED`). So each such
/// character's box is PDFium's along the line, but for ink the system's
/// face draws past its advance ([`INK_PAST`]), and lies within it across
/// ([`guessed`]); and that it isn't as tall as PDFium's is held too, of
/// every one: what's held differs. The words `given`, each of which the
/// page must have, are in a font that gives its heights (recognized text's,
/// which sheaf embeds): their characters' boxes, and those of the spaces
/// drawn beside them, are PDFium's on every side, as [`differ`] holds them.
fn differ_but_heights(ours: &PageChars, theirs: &PageChars, given: &[&str]) -> Option<String> {
    let sizes = |c: &PageChars| (c.len(), c.upright);
    if sizes(ours) != sizes(theirs) {
        return differ(ours, theirs);
    }
    let mut exact = vec![false; ours.len()];
    let words = ours.words();
    for word in given {
        let found: Vec<_> = words.iter().filter(|(w, ..)| w == word).collect();
        if found.is_empty() {
            return Some(format!("no word {word:?} with its font's heights"));
        }
        for (_, (from, to), _) in found {
            exact[*from..*to].fill(true);
        }
    }
    // A space drawn beside such a word is in its font.
    let beside: Vec<usize> = (0..exact.len())
        .filter(|&i| ours.glyphs[i].ch == ' ')
        .filter(|&i| (i > 0 && exact[i - 1]) || exact.get(i + 1) == Some(&true))
        .collect();
    for i in beside {
        exact[i] = true;
    }
    let pairs = ours.glyphs.iter().zip(&theirs.glyphs).zip(exact);
    for (at, ((g, h), exact)) in pairs.enumerate() {
        let said = || Some(format!("character {at}: {g:?}, theirs {h:?}"));
        if g.ch != h.ch || g.line != h.line {
            return said();
        }
        match (g.rect, h.rect) {
            (None, None) => {}
            (Some(r), Some(s)) if exact && near(r, s) => {}
            (Some(r), Some(s)) if !exact && guessed(ours.upright, r, s) => {
                if near(r, s) {
                    return Some(format!("character {at}: its height is PDFium's, {g:?}"));
                }
            }
            _ => return said(),
        }
    }
    None
}

/// How far past a character's advance PDFium's box of it may reach along
/// the line, in heights of that box. PDFium's box is the advance joined
/// with the glyph's ink, ours the advance alone. The faces PDFium is built
/// with, which it draws the standard 14 in on a Linux with no Arial, keep
/// their ink within it here; the system's, on Windows and macOS, needn't:
/// Arial's `r` reaches 0.014 em past its own, its `f` 0.035, of a box
/// 1.117 em high.
const INK_PAST: f32 = if cfg!(target_os = "linux") {
    0.0
} else {
    1.0 / 24.0
};

/// Whether box `a` is `b` along a line that reads upright turned `by`, but
/// for ink past it ([`INK_PAST`]), and within it across.
fn guessed(by: Rotation, a: Box2, b: Box2) -> bool {
    let up = Affine::upright(by);
    let (a, b) = (up.apply_box(a), up.apply_box(b));
    let by = 1.0 / 16.0;
    let past = b.h * INK_PAST + by;
    inside(a, b, by) && a.x - b.x <= past && b.right() - a.right() <= past
}

/// The first character of two pages as long as each other that differs, in
/// itself, its line or its box, by `alike`.
fn apart_at(
    ours: &PageChars,
    theirs: &PageChars,
    alike: impl Fn(Box2, Box2) -> bool,
) -> Option<String> {
    let at = (ours.glyphs.iter().zip(&theirs.glyphs)).position(|(g, h)| {
        let boxed = match (g.rect, h.rect) {
            (Some(r), Some(s)) => alike(r, s),
            (r, s) => r.is_none() && s.is_none(),
        };
        g.ch != h.ch || g.line != h.line || !boxed
    })?;
    let (g, h) = (&ours.glyphs[at], &theirs.glyphs[at]);
    Some(format!("character {at}: {g:?}, theirs {h:?}"))
}

/// Crops `page` of `d` by a margin off each side, as Document > Crop Pages
/// does.
fn crop(d: &mut Document, page: PageId) {
    let margins = Margins {
        top: 40.0,
        right: 30.0,
        bottom: 50.0,
        left: 20.0,
    };
    common::crop(d, &[page], margins);
}

fn word(text: &str, x: f32, y: f32, w: f32) -> OcrWord {
    OcrWord {
        text: text.into(),
        rect: Box2 { x, y, w, h: 14.0 },
        confidence: 0.9,
    }
}

/// Every page's characters come from its realization (§10.5): under the
/// screen's inputs an untouched page, an inserted file's page (turned 90°,
/// its text drawn upright as it shows, so reading up PageSpace), a
/// duplicate, a crop, and a page with recognized text and a header not yet
/// saved each have their words, the recognized ones inside the words'
/// boxes. With the page's content alone, the header and the recognized
/// text aren't there, and a page realized for an edit has its base page's
/// characters as PDFium reads them, within 1/16 pt but for their heights
/// ([`differ_but_heights`]).
#[test]
fn chars_come_from_each_page_s_realization() {
    let mut d = opened(file(4, XrefKind::Table), "a.pdf", None);
    let [p0, p1, p2, p3] = [0, 1, 2, 3].map(|i| d.page(i).unwrap());
    let kind = BlobKind::file(Path::new("turned.pdf"), None);
    let inserted = d.store().open(turned().into(), kind).unwrap();
    let ops = vec![
        fx::insert(&inserted, 0..1, "turned.pdf", None),
        fx::duplicate(&[p1]),
    ];
    d.commit_ops(ops, "Insert").unwrap();
    // Words as OCR saw them on the page as it shows, upright.
    let seen = vec![
        word("Total", 300.0, 600.0, 50.0),
        word("42", 360.0, 600.0, 20.0),
    ];
    let layer = sheaf_doc::text_layer::from_engine(seen, &d.geom(p3), "test");
    let mut ops = fx::ocr([(p3, Arc::new(layer.clone()))]);
    ops.push(fx::set_header(fx::header("Draft"), Some(&[p3])));
    d.commit_ops(ops, "OCR").unwrap();
    crop(&mut d, p2);
    let st = d.state();
    let copy = (st.pages().find(|(_, def, _)| def.copy > 0)).unwrap().0;
    let turned = (st.pages())
        .find(|(_, def, _)| def.base.src.id() == inserted.id())
        .unwrap()
        .0;
    let views = views();
    let text = Text::new(views.realizer().clone());
    let (screen, content) = (ViewInputs::screen(), ViewInputs::content_only());
    let engine = |p, inputs: &ViewInputs| views.view(st, p, inputs).unwrap().engine;
    assert!(matches!(engine(p3, &screen), EngineKey::Group(..)));
    assert!(matches!(engine(copy, &content), EngineKey::Group(..)));
    assert!(matches!(engine(p3, &content), EngineKey::Base(_)));
    // The crop is its file's page, its box changed: read from its group.
    let primary = d.primary().id();
    assert_eq!(st.def(p2).unwrap().base.src.id(), primary);
    let cropped = engine(p2, &content);
    let in_group =
        matches!(cropped, EngineKey::Group(GroupKey { source, .. }, _) if source == primary);
    assert!(in_group, "{cropped:?}");
    assert!(matches!(engine(turned, &screen), EngineKey::Base(_)));

    for (page, want) in [
        (p0, "page 0"),
        (p1, "page 1"),
        (copy, "page 1"),
        (p2, "page 2"),
    ] {
        for inputs in [&screen, &content] {
            let chars = read(&text, &d, page, inputs);
            assert_eq!(
                words(&chars),
                want.split(' ').collect::<Vec<_>>(),
                "{page:?}"
            );
        }
    }
    let up = read(&text, &d, turned, &screen);
    assert_eq!(words(&up), ["Inserted", "upright"]);
    assert_eq!(up.upright, Rotation::R90);
    assert_eq!(up.rects(0, up.len()).len(), 1, "one line");

    let headed = read(&text, &d, p3, &screen);
    assert_eq!(sorted(&headed), ["3", "42", "Draft", "Total", "page"]);
    // PDFium's box for the layer's font reaches a fifth of a point above
    // a word's (its glyphs' ascent, not the font's).
    let found = headed.words();
    for w in &layer.words {
        let (_, _, r) = (found.iter().find(|(t, ..)| *t == w.text)).unwrap();
        assert!(
            inside(*r, w.rect, 0.25),
            "{}: {r:?} in {:?}",
            w.text,
            w.rect
        );
    }
    let alone = read(&text, &d, p3, &content);
    assert_eq!(words(&alone), ["page", "3"]);

    let primary = d.primary().bytes().clone();
    for (page, index) in [(copy, 1), (p2, 2), (p3, 3)] {
        let ours = read(&text, &d, page, &content);
        let theirs = pdfium_s(&primary, index);
        assert_eq!(differ_but_heights(&ours, &theirs, &[]), None, "{page:?}");
    }
}

/// A source PDFium refuses (as it does the corpus's 4422502) has its text
/// all the same: a page left alone reads as its source page without an
/// engine to refuse it, and every page, the one with a header too, reads
/// as the saved file's page does, before the refusal is known, and after,
/// when each is drawn from its group.
#[test]
fn a_refused_source_s_text_is_the_saved_file_s() {
    let bytes = revision_cut_out(file(3, XrefKind::Table));
    let refused = PdfiumEngine::open_bytes(bytes.clone().into(), None).err();
    assert!(is_refused(&refused.expect("PDFium refuses it")));
    let mut d = opened(bytes, "refused.pdf", None);
    let [p0, p1, p2] = [0, 1, 2].map(|i| d.page(i).unwrap());
    let header = fx::set_header(fx::header("Draft"), Some(&[p1]));
    d.commit_ops(vec![header], "Header").unwrap();
    let views = views();
    let screen = ViewInputs::screen();
    let saved = sheaf_doc::save::rewrite(&d).unwrap();
    for refused in [false, true] {
        if refused {
            d.primary().refuse_base();
        }
        // Nothing read before is kept.
        let text = Text::new(views.realizer().clone());
        for (at, page) in [p0, p1, p2].into_iter().enumerate() {
            let engine = views.view(d.state(), page, &screen).unwrap().engine;
            let grouped = matches!(engine, EngineKey::Group(..));
            assert_eq!(grouped, refused || page == p1, "{at}");
            let ours = read(&text, &d, page, &screen);
            assert_eq!(
                differ_but_heights(&ours, &pdfium_s(&saved, at as u32), &[]),
                None,
                "{at}"
            );
        }
        assert_eq!(words(&read(&text, &d, p0, &screen)), ["page", "0"]);
        assert_eq!(
            sorted(&read(&text, &d, p1, &screen)),
            ["1", "Draft", "page"]
        );
        let alone = read(&text, &d, p1, &ViewInputs::content_only());
        assert_eq!(words(&alone), ["page", "1"]);
        assert_eq!(
            d.primary().base_refused(),
            refused,
            "reading asks no engine"
        );
    }
}

/// What a search of `st` for `q` under `inputs` found, page by page: each
/// page's position, id and matches' text, once it's done. Every position
/// is told in order, how far the search got after each turn, and last that
/// it's done; every match lies on its page's visible box, in PageSpace.
fn searched(
    text: &Text,
    st: &DocState,
    q: Query,
    inputs: &ViewInputs,
) -> Vec<(usize, PageId, Vec<String>)> {
    let told: Vec<Found> = block_on(text.search(st, q, inputs).collect());
    let (mut pages, mut scanned) = (Vec::new(), 0);
    for found in &told {
        match found {
            Found::Hits {
                position,
                page,
                hits,
            } => {
                assert!(*position >= scanned, "{position} after {scanned}");
                assert_eq!(st.page_at(*position), Some(*page));
                let v = st.geom(*page).expect("a page").visible();
                for r in hits.iter().flat_map(|h| &h.rects) {
                    let on = r.x >= v.x0 && r.y >= v.y0 && r.right() <= v.x1 && r.bottom() <= v.y1;
                    assert!(on, "{r:?} on {v:?}");
                }
                let found = hits.iter().map(|h| h.text.clone()).collect();
                pages.push((*position, *page, found));
            }
            Found::Scanned(n) => {
                assert!(
                    *n > scanned || *n == st.order().len(),
                    "{n} after {scanned}"
                );
                scanned = *n;
            }
            Found::Done => assert_eq!(scanned, st.order().len()),
        }
    }
    assert!(matches!(told.last(), Some(Found::Done)));
    pages
}

fn literal(query: &str) -> Query {
    Query::literal(query, false).unwrap()
}

/// A search walks the document's pages in its order, each read from its
/// own realization (§10.5): Find hits an untouched page, an inserted
/// file's page turned 90°, a duplicate, a crop and a page with recognized
/// text and a header not yet saved, each at its position, its matches on
/// its visible box; a pattern finds the numbers on every page, recognized
/// ones among them; and the header and the recognized words, and a phrase
/// running from the page's own line onto theirs, are found on their page
/// under the screen's inputs, and not with the page's content alone. A
/// source PDFium refuses is searched as any other.
#[test]
fn a_search_walks_the_document_s_order() {
    let mut d = opened(file(4, XrefKind::Table), "a.pdf", None);
    let [p0, p1, p2, p3] = [0, 1, 2, 3].map(|i| d.page(i).unwrap());
    let kind = BlobKind::file(Path::new("turned.pdf"), None);
    let inserted = d.store().open(turned().into(), kind).unwrap();
    let ops = vec![
        fx::insert(&inserted, 0..1, "turned.pdf", Some(p1)),
        fx::duplicate(&[p1]),
    ];
    d.commit_ops(ops, "Insert").unwrap();
    let seen = vec![
        word("Total", 300.0, 600.0, 50.0),
        word("42", 360.0, 600.0, 20.0),
    ];
    let layer = sheaf_doc::text_layer::from_engine(seen, &d.geom(p3), "test");
    let mut ops = fx::ocr([(p3, Arc::new(layer))]);
    ops.push(fx::set_header(fx::header("Draft"), Some(&[p3])));
    d.commit_ops(ops, "OCR").unwrap();
    crop(&mut d, p2);
    let st = d.state().clone();
    let at = |page| st.order().index_of(&page).unwrap();
    let [turned, copy] = [1, 3].map(|i| st.page_at(i).unwrap());
    assert_eq!(st.def(turned).unwrap().base.src.id(), inserted.id());
    assert!(st.def(copy).unwrap().copy > 0);
    let text = Text::new(Arc::new(Realizer::new()));
    let (screen, content) = (ViewInputs::screen(), ViewInputs::content_only());

    let pages = [p0, p1, copy, p2, p3];
    let want: Vec<_> = (pages.iter())
        .map(|&p| (at(p), p, vec!["page".to_string()]))
        .collect();
    assert_eq!(searched(&text, &st, literal("PAGE"), &screen), want);
    let up = searched(&text, &st, literal("inserted UPRIGHT"), &screen);
    assert_eq!(up, [(1, turned, vec!["Inserted upright".to_string()])]);
    let numbers = Query::Pattern(Arc::new(regex::Regex::new(r"\d+").unwrap()));
    let found = searched(&text, &st, numbers.clone(), &screen);
    let want: Vec<_> = [(p0, "0"), (p1, "1"), (copy, "1"), (p2, "2")]
        .map(|(p, n)| (at(p), p, vec![n.to_string()]))
        .into_iter()
        .chain([(at(p3), p3, vec!["3".to_string(), "42".to_string()])])
        .collect();
    let mut sorted = found.clone();
    sorted.iter_mut().for_each(|(.., n)| n.sort());
    assert_eq!(sorted, want);
    // A phrase from the page's own line onto the recognized words' finds
    // them across the line break.
    for (q, word) in [
        ("draft", "Draft"),
        ("total", "Total"),
        ("3 TOTAL", "3\nTotal"),
    ] {
        let found = searched(&text, &st, literal(q), &screen);
        assert_eq!(found, [(at(p3), p3, vec![word.to_string()])]);
        assert_eq!(searched(&text, &st, literal(q), &content), []);
    }
    let alone = searched(&text, &st, numbers, &content);
    assert_eq!(alone.last(), Some(&(at(p3), p3, vec!["3".to_string()])));

    // A refused source is searched without an engine to find it out.
    let mut d = opened(
        revision_cut_out(file(3, XrefKind::Table)),
        "refused.pdf",
        None,
    );
    let p: Vec<PageId> = (0..3).map(|i| d.page(i).unwrap()).collect();
    d.commit_ops(
        vec![fx::set_header(fx::header("Draft"), Some(&[p[1]]))],
        "Header",
    )
    .unwrap();
    let st = d.state().clone();
    let text = Text::new(Arc::new(Realizer::new()));
    let found = searched(&text, &st, literal("page"), &screen);
    let want: Vec<_> = (0..3)
        .map(|i| (i, p[i], vec!["page".to_string()]))
        .collect();
    assert_eq!(found, want);
    assert!(!d.primary().base_refused());
    let found = searched(&text, &st, literal("draft"), &screen);
    assert_eq!(found, [(1, p[1], vec!["Draft".to_string()])]);
}

/// Characters are kept by render key: asked again, they're answered at
/// once, the same characters, with no query; a duplicate draws as its
/// original does and has them too. An edit to the page changes its key,
/// so it's read again, and the page beside it keeps its own; an undo back
/// to what was read finds it kept.
#[test]
fn chars_are_cached_by_render_key() {
    let mut d = opened(file(2, XrefKind::Table), "a.pdf", None);
    let [p0, p1] = [0, 1].map(|i| d.page(i).unwrap());
    let screen = ViewInputs::screen();
    let text = Text::new(Arc::new(Realizer::new()));
    let st = d.state().clone();
    assert!(text.cached(&st, p0, &screen).is_none());
    let first = block_on(text.chars(&st, p0, &screen)).unwrap().unwrap();
    let beside = block_on(text.chars(&st, p1, &screen)).unwrap().unwrap();
    let kept = text.cached(&st, p0, &screen).expect("kept");
    assert!(Arc::ptr_eq(&kept, &first));
    let mut again = text.chars(&st, p0, &screen);
    let again = again.try_recv().unwrap().expect("answered at once");
    assert!(Arc::ptr_eq(&again.unwrap(), &first));

    d.commit_ops(vec![fx::duplicate(&[p0])], "Duplicate")
        .unwrap();
    let copy = d.page(1).unwrap();
    let copied = text
        .cached(d.state(), copy, &screen)
        .expect("its original's");
    assert!(Arc::ptr_eq(&copied, &first));

    let header = fx::set_header(fx::header("Draft"), Some(&[p0]));
    d.commit_ops(vec![header], "Header").unwrap();
    let st = d.state().clone();
    assert!(text.cached(&st, p0, &screen).is_none());
    let kept = text.cached(&st, p1, &screen).expect("the page beside");
    assert!(Arc::ptr_eq(&kept, &beside));
    let edited = block_on(text.chars(&st, p0, &screen)).unwrap().unwrap();
    assert_eq!(sorted(&edited), ["0", "Draft", "page"]);
    d.undo().unwrap();
    let back = text.cached(d.state(), p0, &screen).expect("read before");
    assert!(Arc::ptr_eq(&back, &first));
}

/// Every page of `d` whose text, under any consumer's inputs, isn't to the
/// bit what sheaf's own reader and the family read from the bytes it's
/// drawn from ([`read_apart`]).
fn apart(name: &str, d: &Document) -> Vec<String> {
    let realizer = Realizer::new();
    let every = [
        ("screen", ViewInputs::screen()),
        ("plugin text", ViewInputs::plugin_text()),
        ("content", ViewInputs::content_only()),
        ("print", ViewInputs::print(true)),
    ];
    let mut out = Vec::new();
    for (at, &page) in d.state().order().iter().enumerate() {
        for (how, inputs) in &every {
            let (_, apart) = read_apart(&realizer, d.state(), page, inputs).unwrap();
            out.extend(apart.map(|a| format!("{name}, page {at}, {how}: {a}")));
        }
    }
    out
}

/// What a page is read from, its delta's objects before they're bytes,
/// reads to the bit as the bytes it's drawn from do, opened with sheaf's
/// own reader; and a page left alone reads the same from its source and
/// from its delta. On every page these tests read: pages left alone, an
/// inserted file's turned page, a duplicate, a crop, recognized text with
/// a header, a file PDFium refuses (whose groups are files of their own
/// once it's known), a filled form, the fallback font, recognized text
/// saved over an unbalanced page, and encrypted files.
#[test]
fn a_page_reads_as_the_bytes_it_s_drawn_from() {
    use sheaf_doc::content::fixture::{FALLBACK_TEXT, fallback_page};
    use sheaf_doc::forms::fixture::{Form, row};
    use sheaf_doc::serialize::fixture::{USER, encrypted, form, rc4_aes_128_and_aes_256};

    let header = |d: &mut Document, on: Option<&[PageId]>| {
        let header = fx::set_header(fx::header("Draft"), on);
        d.commit_ops(vec![header], "Header").unwrap();
    };
    let mut found = Vec::new();

    let mut d = opened(file(4, XrefKind::Stream), "a.pdf", None);
    let [p1, p2, p3] = [1, 2, 3].map(|i| d.page(i).unwrap());
    let kind = BlobKind::file(Path::new("turned.pdf"), None);
    let inserted = d.store().open(turned().into(), kind).unwrap();
    let ops = vec![
        fx::insert(&inserted, 0..1, "turned.pdf", None),
        fx::duplicate(&[p1]),
    ];
    d.commit_ops(ops, "Insert").unwrap();
    let seen = vec![word("Total", 300.0, 600.0, 50.0)];
    let layer = sheaf_doc::text_layer::from_engine(seen, &d.geom(p3), "test");
    d.commit_ops(fx::ocr([(p3, Arc::new(layer))]), "OCR")
        .unwrap();
    crop(&mut d, p2);
    header(&mut d, Some(&[p3]));
    found.extend(apart("a file edited", &d));
    // Every page of the inserted file too, turned as its file turns it.
    header(&mut d, None);
    found.extend(apart("a header on every page", &d));

    let mut d = opened(
        revision_cut_out(file(3, XrefKind::Table)),
        "refused.pdf",
        None,
    );
    let p1 = d.page(1).unwrap();
    header(&mut d, Some(&[p1]));
    found.extend(apart("a file PDFium refuses", &d));
    d.primary().refuse_base();
    found.extend(apart("a file PDFium has refused", &d));

    let mut form_file = Form::new(2);
    for page in 0..2 {
        let field = form_file.text(&format!("ssn{page}"), page, row(5));
        form_file.fill(field, "SECRET 123-45-6789");
    }
    let mut block = Vec::new();
    saved::block_page().save_to(&mut block).unwrap();
    for (name, bytes) in [
        ("a filled form", form_file.bytes()),
        ("the fallback font", fallback_page(FALLBACK_TEXT)),
        ("saved recognized text", block),
    ] {
        let mut d = opened(bytes, name, None);
        found.extend(apart(name, &d));
        header(&mut d, None);
        found.extend(apart(&format!("{name}, a header on it"), &d));
    }

    let plain = form();
    for (name, state) in rc4_aes_128_and_aes_256(&plain) {
        for bytes in encrypted(&plain, &state, |_| {}) {
            let mut d = opened(bytes, name, Some(USER));
            found.extend(apart(name, &d));
            header(&mut d, None);
            found.extend(apart(&format!("{name}, a header on it"), &d));
        }
    }
    assert!(found.is_empty(), "{found:#?}");
}

/// Reading a page and searching a document open no engine, and wait for
/// none: with the pool's worker held inside an opener, a page left alone,
/// one with a header and one of a file PDFium refuses are read, by a
/// caller that waits and one that doesn't, and every page searched. A page
/// asked for while a search is under way is read before the search ends.
#[test]
fn text_opens_no_engine_and_waits_for_none() {
    use std::sync::mpsc;
    let mut d = opened(file(2000, XrefKind::Table), "a.pdf", None);
    let [p0, p1] = [0, 1].map(|i| d.page(i).unwrap());
    let header = fx::set_header(fx::header("Draft"), Some(&[p1]));
    d.commit_ops(vec![header], "Header").unwrap();
    let views = views();
    let screen = ViewInputs::screen();
    let (entered, at) = mpsc::channel();
    let (release, held) = mpsc::channel::<()>();
    let held = std::sync::Mutex::new(held);
    let open = move || {
        entered.send(()).unwrap();
        held.lock().unwrap().recv().unwrap();
        Err(anyhow::anyhow!("never opened"))
    };
    let busy = views.pool().render(Req {
        target: Target {
            engine: EngineKey::Base(d.primary().id()),
            open: Opener::base(open, || true),
            budget: Budget::Screen,
        },
        page: PageIndex(0),
        size: d.primary().page_size(0),
        job: Job::Page {
            width: 40,
            rotation: Rotation::R0,
        },
        draw: Draw::ALL,
        format: PixelFormat::Rgba,
        priority: 0,
        fallback: None,
    });
    at.recv().unwrap();

    let text = Text::new(views.realizer().clone());
    let st = d.state().clone();
    assert_eq!(words(&read(&text, &d, p0, &screen)), ["page", "0"]);
    let headed = block_on(text.chars(&st, p1, &screen)).unwrap().unwrap();
    assert_eq!(sorted(&headed), ["1", "Draft", "page"]);
    let refused = opened(
        revision_cut_out(file(1, XrefKind::Table)),
        "refused.pdf",
        None,
    );
    let alone = refused.page(0).unwrap();
    assert_eq!(words(&read(&text, &refused, alone, &screen)), ["page", "0"]);
    // Each search's first pages are told before the page is asked for. One
    // may still end first where this thread isn't run for as long, so it's
    // tried again; were pages to wait for searches, none would do.
    let mut between = false;
    for page in 1900..1920 {
        let mut search = text.search(&st, literal("page"), &screen);
        let mut hits = 0;
        let mut count = |found: Found| match found {
            Found::Hits { hits: on, .. } => {
                hits += on.len();
                false
            }
            Found::Scanned(_) => false,
            Found::Done => true,
        };
        assert!(!count(block_on(search.next()).unwrap()));
        let asked = d.page(page).unwrap();
        let read = block_on(text.chars(&st, asked, &screen)).unwrap();
        assert_eq!(words(&read.unwrap()), ["page", &page.to_string()]);
        let mut done = false;
        while let Ok(found) = search.try_recv() {
            done |= count(found);
        }
        between |= !done;
        while !done {
            done = count(block_on(search.next()).unwrap());
        }
        assert_eq!(hits, 2000);
        if between {
            break;
        }
    }
    assert!(between, "a page asked for waited for every search to end");

    release.send(()).unwrap();
    assert!(block_on(busy).unwrap().is_err());
    assert_eq!(views.pool().opened(), 0);
    assert!(!refused.primary().base_refused());
}

/// A page that doesn't read fails alone: its contents are behind a chain
/// of references past the reader's cap, so reading it is an error, waited
/// for or not, and a search passes over it and finds the pages beside it.
#[test]
fn a_page_that_doesn_t_read_fails_alone() {
    let mut pdf = Pdf::load_mem(&file(3, XrefKind::Table)).unwrap();
    let page = pdf.page_iter().nth(1).unwrap();
    let contents = pdf.get_dictionary(page).unwrap().get(b"Contents");
    let mut chain = contents.unwrap().clone();
    for _ in 0..=sheaf_doc::source::Limits::DEFAULT.reader.max_depth {
        chain = pdf.add_object(chain).into();
    }
    pdf.get_dictionary_mut(page).unwrap().set("Contents", chain);
    let mut bytes = Vec::new();
    pdf.save_to(&mut bytes).unwrap();
    let d = opened(bytes, "chain.pdf", None);
    let (st, screen) = (d.state(), ViewInputs::screen());
    let p1 = d.page(1).unwrap();
    let text = Text::new(Arc::new(Realizer::new()));
    let o = TextOpts {
        inputs: screen.clone(),
    };
    assert!(TextService::chars(&text, &d.snapshot(), p1, &o).is_err());
    assert!(block_on(text.chars(st, p1, &screen)).unwrap().is_err());
    let told: Vec<Found> = block_on(text.search(st, literal("page"), &screen).collect());
    let hit: Vec<usize> = (told.iter())
        .filter_map(|found| match found {
            Found::Hits { position, .. } => Some(*position),
            _ => None,
        })
        .collect();
    assert_eq!(hit, [0, 2]);
    assert!(matches!(told[..], [.., Found::Scanned(3), Found::Done]));
}

/// A text's thread ends once its last clone is dropped, and lets go of what
/// it holds, a search no one waits for any more with it; but a search
/// someone still reads is finished first.
#[test]
fn a_text_s_thread_ends_with_it() {
    let d = opened(file(300, XrefKind::Table), "a.pdf", None);
    let (st, screen) = (d.state().clone(), ViewInputs::screen());
    // The thread holds the realizer for as long as it runs.
    let gone = |realizer: &std::sync::Weak<Realizer>| {
        let since = std::time::Instant::now();
        while realizer.strong_count() > 0 {
            assert!(since.elapsed().as_secs() < 30, "the thread runs on");
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    };
    let realizer = Arc::new(Realizer::new());
    let weak = Arc::downgrade(&realizer);
    let text = Text::new(realizer);
    let clone = text.clone();
    let p0 = d.page(0).unwrap();
    block_on(text.chars(&st, p0, &screen)).unwrap().unwrap();
    let mut left = text.search(&st, literal("page"), &screen);
    block_on(left.next()).unwrap();
    drop(text);
    let kept = clone.search(&st, literal("page 299"), &screen);
    drop((left, clone));
    let told: Vec<Found> = block_on(kept.collect());
    assert!(matches!(told.last(), Some(Found::Done)), "{told:?}");
    let hit = |found: &Found| matches!(found, Found::Hits { position: 299, .. });
    assert_eq!(told.iter().filter(|found| hit(found)).count(), 1);
    gone(&weak);

    let realizer = Arc::new(Realizer::new());
    let weak = Arc::downgrade(&realizer);
    let text = Text::new(realizer);
    let mut left = text.search(&st, literal("page"), &screen);
    block_on(left.next()).unwrap();
    drop((left, text));
    gone(&weak);
}

/// A page's text is what its content draws, whichever layers the inputs
/// turn off: PDFium's.
#[test]
fn a_hidden_layer_s_text_is_read() {
    use sheaf_doc::layers::LayerId;
    use sheaf_doc::pdf::literal as string;
    let mut pdf = Pdf::with_version("1.7");
    let root = pdf.new_object_id();
    let ids = ["Shown", "Hidden"].map(|name| {
        let layer = dictionary! { "Type" => Object::name("OCG"), "Name" => string(name) };
        pdf.add_object(layer)
    });
    let content = b"/OC /L0 BDC BT /F1 18 Tf 72 500 Td (shown) Tj ET EMC \
                    /OC /L1 BDC BT /F1 18 Tf 72 400 Td (hidden) Tj ET EMC";
    let content = pdf.add_object(Stream::new(dictionary! {}, content.to_vec()));
    let font = dictionary! {
        "Type" => Object::name("Font"), "Subtype" => Object::name("Type1"),
        "BaseFont" => Object::name("Helvetica"),
    };
    let page = pdf.add_object(dictionary! {
        "Type" => Object::name("Page"), "Parent" => root, "Contents" => content,
        "MediaBox" => vec![0.into(), 0.into(), 612.into(), 792.into()],
        "Resources" => dictionary! {
            "Font" => dictionary! { "F1" => font },
            "Properties" => dictionary! { "L0" => ids[0], "L1" => ids[1] },
        },
    });
    pdf.objects.insert(
        root,
        Object::from(dictionary! {
            "Type" => Object::name("Pages"), "Kids" => vec![page.into()], "Count" => 1,
        }),
    );
    let props = dictionary! {
        "OCGs" => ids.map(Object::from).to_vec(), "D" => dictionary! {},
    };
    let catalog = pdf.add_object(dictionary! {
        "Type" => Object::name("Catalog"), "Pages" => root, "OCProperties" => props,
    });
    pdf.trailer.set("Root", catalog);
    let mut bytes = Vec::new();
    pdf.save_to(&mut bytes).unwrap();
    let mut d = opened(bytes, "layers.pdf", None);
    let p0 = d.page(0).unwrap();
    let off = OcgOverride {
        off: [(d.primary().id(), [LayerId::new(ids[1])].into())].into(),
    };
    let inputs = ViewInputs {
        ocg_off: Some(Arc::new(off)),
        ..ViewInputs::screen()
    };
    let realizer = Arc::new(Realizer::new());
    let text = Text::new(realizer.clone());
    for want in [vec!["shown", "hidden"], vec!["shown", "hidden", "Draft"]] {
        let view = realizer.view(d.state(), p0, &inputs).unwrap();
        let on_group = matches!(view.engine, EngineKey::Group(..));
        assert_eq!(on_group, want.len() == 3, "{:?}", view.engine);
        let r = realizer.open(d.state(), view.engine, &inputs).unwrap();
        let theirs = pdfium_s(&r.segments.concat(), view.index);
        let ours = read(&text, &d, p0, &inputs);
        assert_eq!(words(&ours), want);
        assert_eq!(differ_but_heights(&ours, &theirs, &[]), None);
        let header = fx::set_header(fx::header("Draft"), None);
        d.commit_ops(vec![header], "Header").unwrap();
    }
}

/// A plugin's text is each page as the file will draw it (§14.3): under
/// its inputs, a page with recognized text not yet saved and one with a
/// header not yet saved have those words beside their own, read from
/// their deltas, and every page reads as the saved file's does. A source
/// PDFium refuses has a plugin's text too.
#[test]
fn plugin_text_reads_the_page_as_the_file_will_draw_it() {
    let mut d = opened(file(3, XrefKind::Table), "a.pdf", None);
    let [p0, p1, p2] = [0, 1, 2].map(|i| d.page(i).unwrap());
    let seen = vec![
        word("Total", 300.0, 600.0, 50.0),
        word("42", 360.0, 600.0, 20.0),
    ];
    let layer = sheaf_doc::text_layer::from_engine(seen, &d.geom(p0), "test");
    let mut ops = fx::ocr([(p0, Arc::new(layer))]);
    ops.push(fx::set_header(fx::header("Draft"), Some(&[p1])));
    d.commit_ops(ops, "OCR").unwrap();
    let views = views();
    let text = Text::new(views.realizer().clone());
    let plugin = ViewInputs::plugin_text();
    for page in [p0, p1] {
        let view = views.view(d.state(), page, &plugin).unwrap();
        assert!(matches!(view.engine, EngineKey::Group(..)), "{page:?}");
    }
    let recognized = read(&text, &d, p0, &plugin);
    assert_eq!(sorted(&recognized), ["0", "42", "Total", "page"]);
    let headed = read(&text, &d, p1, &plugin);
    assert_eq!(sorted(&headed), ["1", "Draft", "page"]);
    assert_eq!(words(&read(&text, &d, p2, &plugin)), ["page", "2"]);
    let saved = sheaf_doc::save::rewrite(&d).unwrap();
    // The recognized words are in the font sheaf embeds for them, which
    // gives its heights: their boxes are PDFium's on every side.
    let given: [&[&str]; 3] = [&["Total", "42"], &[], &[]];
    for (at, page) in [p0, p1, p2].into_iter().enumerate() {
        let ours = read(&text, &d, page, &plugin);
        assert_eq!(
            differ_but_heights(&ours, &pdfium_s(&saved, at as u32), given[at]),
            None,
            "{at}"
        );
    }

    let mut d = opened(
        revision_cut_out(file(2, XrefKind::Table)),
        "refused.pdf",
        None,
    );
    let [p0, p1] = [0, 1].map(|i| d.page(i).unwrap());
    let header = fx::set_header(fx::header("Draft"), Some(&[p1]));
    d.commit_ops(vec![header], "Header").unwrap();
    let text = Text::new(views.realizer().clone());
    assert_eq!(words(&read(&text, &d, p0, &plugin)), ["page", "0"]);
    let headed = read(&text, &d, p1, &plugin);
    assert_eq!(sorted(&headed), ["1", "Draft", "page"]);
}

/// A plugin's text leaves fields' values out (§14.3's privacy in API
/// 0.4): a filled field's value is drawn on its page, but the page's text
/// as a plugin reads it is the page's own, whether the page is read from
/// its file or, with a header on it, from its group, and with its widgets
/// drawn too.
#[test]
fn plugin_text_leaves_field_values_out() {
    use sheaf_doc::forms::fixture::{Form, row};
    let mut form = Form::new(2);
    let at = row(5);
    for page in 0..2 {
        let field = form.text(&format!("ssn{page}"), page, at);
        form.fill(field, "SECRET 123-45-6789");
    }
    let mut d = opened(form.bytes(), "form.pdf", None);
    let [p0, p1] = [0, 1].map(|i| d.page(i).unwrap());
    let header = fx::set_header(fx::header("Draft"), Some(&[p1]));
    d.commit_ops(vec![header], "Header").unwrap();
    let views = views();
    let text = Text::new(views.realizer().clone());
    let plugin = ViewInputs::plugin_text();
    let engine = |page| views.view(d.state(), page, &plugin).unwrap().engine;
    assert!(matches!(engine(p0), EngineKey::Base(_)));
    assert!(matches!(engine(p1), EngineKey::Group(..)));
    assert_eq!(words(&read(&text, &d, p0, &plugin)), ["Page", "1"]);
    assert_eq!(
        sorted(&read(&text, &d, p1, &plugin)),
        ["2", "Draft", "Page"]
    );
    // A widget's appearance is no text of its page's, so the page drawn
    // with its widgets, as a plugin's render draws it, reads the same.
    for page in [p0, p1] {
        let drawn = read(&text, &d, page, &ViewInputs::plugin());
        assert_eq!(drawn, read(&text, &d, page, &plugin), "{page:?}");
    }
    // The value is drawn all the same: ink in the field, at a pixel a
    // point.
    for page in [p0, p1] {
        let job = Job::Page {
            width: 612,
            rotation: Rotation::R0,
        };
        let rx = views.render(
            d.state(),
            page,
            &ViewInputs::plugin(),
            job,
            PixelFormat::Rgba,
            0,
            Budget::Background,
        );
        let raster = block_on(rx).unwrap().unwrap().raster;
        let (x0, x1) = (at[0] as u32, at[2] as u32);
        let (y0, y1) = ((792.0 - at[3]) as u32, (792.0 - at[1]) as u32);
        let inked = (y0..y1)
            .any(|y| (x0..x1).any(|x| raster.data[((y * raster.width + x) * 4) as usize] < 128));
        assert!(inked, "{page:?}: the field's value isn't drawn");
    }
}

/// A page drawn in the fallback font (M10 slice 7), its subset's codes
/// each its glyph's number in the whole program behind a `/CIDToGIDMap`
/// stream: PDFium draws it, pixel for pixel, as it draws the page with
/// the whole program embedded under `/Identity`, ink where the text is
/// and nowhere else, and reads the text back.
#[test]
fn pdfium_draws_and_reads_a_page_in_the_fallback_font() {
    use sheaf_doc::content::fixture::{
        FALLBACK_TEXT, fallback_page, subsets_hold, whole_fallback_page,
    };
    let render = |bytes: &[u8]| {
        let engine = PdfiumEngine::open_bytes(bytes.into(), None).unwrap();
        let job = Job::Page {
            width: 1224,
            rotation: Rotation::R0,
        };
        engine.render(PageIndex(0), job, PixelFormat::Rgba).unwrap()
    };
    let subset = fallback_page(FALLBACK_TEXT);
    assert_eq!(subsets_hold(&subset), FALLBACK_TEXT.chars().count());
    let drawn = render(&subset);
    let whole = render(&whole_fallback_page(FALLBACK_TEXT));
    assert_eq!((drawn.width, drawn.height), (whole.width, whole.height));
    assert!(
        drawn.data == whole.data,
        "the subset draws as the whole program"
    );
    // Two pixels a point, from the top: the line's baseline is 92 pt down,
    // its ascent 26 pt above it and its descent 7 pt below, from 72 pt in.
    let (mut inside, mut outside) = (0, 0);
    for (i, px) in drawn.data.chunks(4).enumerate() {
        let (x, y) = (i % drawn.width as usize, i / drawn.width as usize);
        let line = (2 * 70..2 * 420).contains(&x) && (2 * 60..2 * 106).contains(&y);
        match (px[..3] != [255, 255, 255], line) {
            (true, true) => inside += 1,
            (true, false) => outside += 1,
            _ => {}
        }
    }
    println!("the fallback's line: {inside} px of ink, {outside} outside");
    assert!(inside > 2000, "{inside} px of ink");
    assert_eq!(outside, 0);
    let chars = pdfium_s(&subset, 0);
    assert_eq!(
        words(&chars),
        ["\u{141}ukasz", "Nguy\u{1EC5}n", "\u{D6}l\u{E7}er"]
    );
    let read: String = chars.glyphs.iter().map(|g| g.ch).collect();
    assert_eq!(read, FALLBACK_TEXT);
}

sheaf_doc::both_ways!(
    a_saved_block_over_an_unbalanced_base_stays_in_place,
    a_saved_block_over_an_unbalanced_base_stays_in_place_appended: block_in_place
);

/// Recognized text sheaf saved over a page whose own content leaves a `q`
/// open, moved by a `cm` (`text_layer::fixture::block_page`), with a
/// header set over it: each word of the text and of the page's own is
/// where it was before, within 1/16 pt, as the screen reads the page before
/// it's saved, set beside what it read without the header, and as PDFium
/// reads it saved `how`, with the header's word beside them. The screen's
/// boxes are PDFium's too: the recognized words' on every side, their font
/// giving its heights, and the page's own, in a Helvetica that doesn't,
/// along the line and within PDFium's across ([`guessed`]), not as tall.
fn block_in_place(how: How) {
    let mut bytes = Vec::new();
    saved::block_page().save_to(&mut bytes).unwrap();
    let boxes = |chars: &PageChars| -> Vec<(String, Box2)> {
        (chars.words().into_iter())
            .map(|(word, _, at)| (word, at))
            .collect()
    };
    let was_saved = boxes(&pdfium_s(&bytes, 0));
    let mut d = opened(bytes, "block.pdf", None);
    let p0 = d.page(0).unwrap();
    let text = Text::new(Arc::new(Realizer::new()));
    let was_shown = boxes(&read(&text, &d, p0, &ViewInputs::screen()));
    for was in [&was_saved, &was_shown] {
        let said: Vec<&str> = was.iter().map(|(w, _)| w.as_str()).collect();
        assert_eq!(said, ["Body", "text", "Saved", "words"]);
    }
    for ((word, ours), (_, theirs)) in was_shown.iter().zip(&was_saved) {
        let recognized = ["Saved", "words"].contains(&word.as_str());
        let held = if recognized {
            near(*ours, *theirs)
        } else {
            guessed(Rotation::R0, *ours, *theirs) && !near(*ours, *theirs)
        };
        assert!(held, "{word} at {ours:?}, PDFium's {theirs:?}");
    }
    let header = fx::set_header(fx::header("Draft"), None);
    d.commit_ops(vec![header], "Header").unwrap();
    let screen = boxes(&read(&text, &d, p0, &ViewInputs::screen()));
    let saved = boxes(&pdfium_s(&written(&d, how), 0));
    for (read, was, now) in [
        ("the screen", was_shown, screen),
        ("saved", was_saved, saved),
    ] {
        for (word, at) in &was {
            let found = now.iter().find(|(w, _)| w == word);
            let (_, now_at) = found.unwrap_or_else(|| panic!("{how:?}, {read}: no {word}"));
            assert!(
                near(*now_at, *at),
                "{how:?}, {read}: {word} at {now_at:?}, was {at:?}"
            );
        }
        let draft = now.iter().filter(|(w, _)| w == "Draft").count();
        assert_eq!((now.len(), draft), (5, 1), "{how:?}, {read}: {now:?}");
    }
}

/// Whether a page's frame is more than the plain one, a y flip below the
/// height: its file turns it, or its visible box is off the origin.
fn moved(geom: &Geom) -> bool {
    let v = geom.visible();
    geom.rotate != Rotation::R0 || v.x0 != 0.0 || v.y0 != 0.0
}

/// How many characters with boxes a corpus file's duplicated pages have,
/// each of its pages whose frame is more than the plain one duplicated,
/// and where a duplicate's characters, read from its group's realization,
/// differ from its source page's: as PDFium reads the two, and as the
/// document's text does; or why the file couldn't be made ready and
/// duplicated. (How the family's reading of a page differs from PDFium's
/// is tier-text's to hold.) None for a file sheaf's store doesn't open, or
/// PDFium refuses.
fn realized_glyphs(corpus: &Corpus, entry: &Entry) -> Option<(usize, Vec<String>)> {
    let path = corpus.path(entry);
    let bytes: Arc<[u8]> = std::fs::read(&path).ok()?.into();
    let store = Store::new();
    let primary = store
        .open(bytes.clone(), BlobKind::file(&path, None))
        .ok()?;
    let wanted: Vec<u32> = (0..primary.page_count())
        .filter(|&i| moved(&primary.geom(i)))
        .collect();
    if wanted.is_empty() {
        return Some((0, Vec::new()));
    }
    let engine = PdfiumEngine::open_bytes(bytes, None).ok()?;
    let name = entry.path.as_str();
    let mut d = match ready(store, primary.clone(), name) {
        Ok(d) => d,
        Err(e) => return Some((0, vec![format!("opening: {e:#}")])),
    };
    let pages: Vec<PageId> = (d.state().pages())
        .filter(|(_, def, _)| wanted.contains(&def.base.index))
        .map(|(id, ..)| id)
        .collect();
    if let Err(e) = d.commit_ops(vec![fx::duplicate(&pages)], "Duplicate") {
        return Some((0, vec![format!("duplicating: {e}")]));
    }
    let realizer = Arc::new(Realizer::new());
    let text = Text::new(realizer.clone());
    let (snap, o) = (
        d.snapshot(),
        TextOpts {
            inputs: ViewInputs::screen(),
        },
    );
    // A page's characters as PDFium reads them, as they're boxed.
    let pdfium = |engine: &PdfiumEngine, index| -> anyhow::Result<PageChars> {
        let chars = engine.page_chars(PageIndex(index))?;
        let chars = chars.into_iter().map(|c| (c.ch, c.rect, c.angle));
        Ok(PageChars::from_engine(chars))
    };
    let mut group: Option<(EngineKey, PdfiumEngine)> = None;
    let mut realized = |copy| -> anyhow::Result<PageChars> {
        let view = realizer.view(&snap.state, copy, &o.inputs)?;
        if group.as_ref().is_none_or(|(key, _)| *key != view.engine) {
            let r = realizer.open(&snap.state, view.engine, &o.inputs)?;
            let engine = PdfiumEngine::open_segments(r.segments, r.password.as_deref())?;
            group = Some((view.engine, engine));
        }
        let (_, engine) = group.as_ref().expect("opened");
        pdfium(engine, view.index)
    };
    let (mut chars, mut differ_at) = (0, Vec::new());
    let copies = (snap.state.pages()).filter(|(_, def, _)| def.copy > 0);
    for (copy, def, _) in copies {
        let index = def.base.index;
        let Ok(theirs) = pdfium(&engine, index) else {
            continue;
        };
        let ours = TextService::chars(&text, &snap, copy, &o);
        let source = (primary.text_page(index)).map(|t| PageChars::from_text_page(&t));
        let compared: [(&str, anyhow::Result<PageChars>, anyhow::Result<PageChars>); 2] = [
            ("PDFium", realized(copy), Ok(theirs)),
            (
                "the text",
                ours.map(|c| (*c).clone()),
                source.map_err(Into::into),
            ),
        ];
        for (by, copied, of) in compared {
            match copied.and_then(|copied| Ok((copied, of?))) {
                Ok((copied, of)) => {
                    if by == "PDFium" {
                        chars += copied.glyphs.iter().filter(|g| g.rect.is_some()).count();
                    }
                    if let Some(how) = differ(&copied, &of) {
                        differ_at.push(format!("page {index}, {by}: {how}"));
                    }
                }
                Err(e) => differ_at.push(format!("page {index}, {by}: {e:#}")),
            }
        }
    }
    Some((chars, differ_at))
}

/// The characters [`realized_glyphs`] compares over the corpus of 4,392
/// files (slice 14): fewer is a regression, a file lost to the check,
/// unless the slice notes say why it's right.
const REALIZED_GLYPHS: (usize, usize) = (4392, 780_238);

/// A duplicate's characters, read from its group's realization, are its
/// source page's, within 1/16 pt, PDFium reading both, and so are they as
/// the document's text reads them: on every
/// corpus page whose frame is more than the plain one (slice 14's check
/// that the realization keeps PageSpace, beside sheaf-render's that the
/// engine's boxes are PDFium's).
#[test]
fn realized_glyphs_lie_within_a_sixteenth_of_a_point_of_the_source_s() {
    let Some(corpus) = Corpus::or_skip() else {
        return;
    };
    let entries = corpus.forms().unwrap();
    let outcomes = each_entry(&entries, |entry| realized_glyphs(&corpus, entry));
    let compared: usize = outcomes.iter().flatten().map(|o| o.0).sum();
    eprintln!("{} files: {compared} characters compared", entries.len());
    assert!(compared > 0, "no characters were compared");
    let (files, at_least) = REALIZED_GLYPHS;
    if entries.len() == files {
        assert!(compared >= at_least, "{compared} compared, from {at_least}");
    }
    let differ: Vec<(&str, &[String])> = (entries.iter().zip(&outcomes))
        .filter_map(|(entry, o)| {
            let found = &o.as_ref()?.1;
            (!found.is_empty()).then(|| (entry.path.as_str(), &found[..found.len().min(3)]))
        })
        .collect();
    assert!(differ.is_empty(), "{differ:#?}");
}

/// A mark of ours saying `contents`, a text box at height `y`, or a text
/// stamp saying it.
fn ours(contents: &str, y: f32, stamp: bool) -> sheaf_doc::Annot {
    use sheaf_doc::{Annot, AnnotId, AnnotKind};
    let rect = Box2 {
        x: 72.0,
        y,
        w: 220.0,
        h: 40.0,
    };
    let kind = match stamp {
        true => AnnotKind::TextStamp {
            rect,
            text: contents.into(),
            status: false,
        },
        false => AnnotKind::FreeText { rect, size: 14.0 },
    };
    Annot {
        id: AnnotId(0),
        kind,
        color: [200, 30, 30],
        opacity: 1.0,
        stroke: 1.0,
        author: "Greg".into(),
        contents: if stamp {
            String::new()
        } else {
            contents.into()
        },
        modified: "D:20261124000000".into(),
        created: String::new(),
        fill: None,
        dashed: false,
        cloudy: false,
        turn: Rotation::R0,
        name: String::new(),
    }
}

/// Text sheaf draws past what its standard 14 face has, in the fallback
/// font it bundles (M10 slice 7), is what PDFium reads back: a note, a
/// text stamp, a header and a watermark each saying "Łukasz" give it back
/// from the saved file, saved both ways, and each code is a glyph of its
/// subset; nothing is said. An Append that changes the header to a name
/// with a glyph no saved subset has gives both pages' text back, the one
/// it redrew and the one it didn't. And what each owner of a PDF built in
/// memory writes of the note gives it back: a flattened mark's page, a
/// stamp's page back from its saved appearance, and the comments gathered
/// for an exchange file, read as a page's.
#[test]
fn text_in_two_fonts_reads_back_in_pdfium() {
    use sheaf_doc::content::fixture::{listed_on_a_page, subsets_hold};
    use sheaf_doc::model::{FormRef, MarkAp, PinnedAp};
    use sheaf_edit::Z;
    use sheaf_render::pdfium::appearance_text;

    let name = "\u{141}ukasz";
    let mut doc = opened(file(2, XrefKind::Table), "a.pdf", None);
    let p0 = doc.page(0).unwrap();
    let ops = vec![
        fx::add(p0, &ours(name, 600.0, false)),
        fx::add(p0, &ours(name, 500.0, true)),
        fx::set_header(fx::header(name), None),
        fx::set_watermark(fx::watermark(name), Z::Over, None),
    ];
    let c = doc.commit_ops(ops, "two fonts").unwrap();
    assert!(c.notices.is_empty(), "{:?}", c.notices);
    for how in [How::Rewritten, How::Appended] {
        let bytes = written(&doc, how);
        assert_eq!(subsets_hold(&bytes), 6, "{how:?}");
        for (page, n) in [(0, 4), (1, 2)] {
            let text = appearance_text(&bytes, None, PageIndex(page)).unwrap();
            assert_eq!(
                text.matches(name).count(),
                n,
                "{how:?}, page {page}: {text:?}"
            );
            assert!(!text.contains('?'), "{how:?}: {text:?}");
        }
    }

    // A header on the first page and a watermark on the second, saved;
    // then the header in a glyph no saved subset has, appended: the page
    // it redrew and the one it didn't each read back.
    let mut doc = opened(file(2, XrefKind::Table), "b.pdf", None);
    let (p0, p1) = (doc.page(0).unwrap(), doc.page(1).unwrap());
    let lodz = "\u{141}\u{f3}d\u{17a}";
    let ops = vec![
        fx::set_header(fx::header(name), Some(&[p0])),
        fx::set_watermark(fx::watermark(lodz), Z::Over, Some(&[p1])),
        fx::add(p0, &ours(name, 600.0, false)),
    ];
    doc.commit_ops(ops, "set").unwrap();
    let dir = common::scratch("two-fonts");
    let path = dir.join("b.pdf");
    let (_, saved) = common::saved(&mut doc, &path, How::Rewritten);
    let renamed = format!("{name} Nguy\u{1ec5}n");
    let header = fx::set_header(fx::header(&renamed), Some(&[p0]));
    doc.commit_ops(vec![header], "header").unwrap();
    let (_, appended) = common::saved(&mut doc, &path, How::Appended);
    assert!(appended.starts_with(&saved), "an Append");
    assert_eq!(
        sheaf_doc::content::fixture::fallback_subsets(&appended).len(),
        2
    );
    subsets_hold(&appended);
    let first = appearance_text(&appended, None, PageIndex(0)).unwrap();
    assert!(
        first.contains(&renamed) && first.contains(name),
        "{first:?}"
    );
    let second = appearance_text(&appended, None, PageIndex(1)).unwrap();
    assert!(second.contains(lodz), "{second:?}");

    // What each built owner writes of the note.
    let note = ours(&renamed, 600.0, false);
    let inputs = MarkAp {
        kind: note.kind.clone(),
        color: note.color,
        opacity: note.opacity,
        stroke: note.stroke,
        contents: note.contents.clone(),
        fill: None,
        dashed: false,
        cloudy: false,
        turn: Rotation::R0,
        stamp: None,
    };
    let flattened = FormRef::Pinned(Arc::new(PinnedAp::new(inputs)));
    let flattened = flattened.to_pdf().unwrap().to_vec();
    let saved = Pdf::load_mem(&appended).unwrap();
    let first_page = saved.get_pages()[&1];
    let annots = saved.get_dictionary(first_page).unwrap().get(b"Annots");
    let ap_of = |annot: &Object| {
        let annot = saved.get_dictionary(annot.as_reference()?).ok()?;
        let n = annot.get(b"AP")?.as_dict()?.get(b"N")?.as_reference()?;
        Some(n)
    };
    let form = (annots.and_then(Object::as_array).unwrap().iter())
        .find_map(ap_of)
        .expect("the note's appearance");
    let stamp = sheaf_doc::stamp_lib::form_to_pdf(&saved, form).unwrap();
    let note_id = doc.state().marks_on(p0).next().unwrap().id;
    let comments = sheaf_doc::exchange::gather(&doc.snapshot(), &[note_id], &[]).unwrap();
    let ids: Vec<_> = comments.annots.iter().map(|&(_, id)| id).collect();
    let gathered = listed_on_a_page(&comments.src.bytes()[..], &ids);
    // A page drawing the form is read as its text (the flattening reader
    // reads nothing of a page that's one form, in any font); the comments
    // as the appearances on a page.
    let page_text =
        |bytes: &[u8]| -> String { pdfium_s(bytes, 0).glyphs.iter().map(|g| g.ch).collect() };
    let annots_text = |bytes: &[u8]| appearance_text(bytes, None, PageIndex(0)).unwrap();
    for (owner, bytes, read, want) in [
        (
            "a flattened mark's page",
            flattened,
            &page_text as &dyn Fn(&[u8]) -> String,
            renamed.as_str(),
        ),
        ("a stamp's page", stamp, &page_text, name),
        ("an exchange file's comments", gathered, &annots_text, name),
    ] {
        assert!(subsets_hold(&bytes) > 0, "{owner}");
        let text = read(&bytes);
        assert!(text.contains(want), "{owner}: {text:?}");
    }
}
