//! A page's text from the PDF family (pdf-gfx's text page, M18 slice 27)
//! beside PDFium's, as sheaf's own characters, [`PageChars`], made from
//! each: on every page `content::fixture` builds, on the form fixtures'
//! pages, on pages with recognized text sheaf wrote, and on text turned
//! up the page and upside down. The two read the same lines, the same
//! characters in them, the same way up, each character's box within
//! 1/16 pt of PDFium's on every side; or the difference is named here and
//! held:
//!
//! - [`HELD`]: lines whose text differs, each as both read it, and why.
//!   Their characters' boxes are PDFium's all the same.
//! - [`GUESSED`]: lines in a standard 14 font no program or descriptor
//!   gives the heights of. The family takes Adobe's, PDFium those of the
//!   face it draws in, the system's where it has one, each taller. Their
//!   boxes are held along the line, and to lie within PDFium's across it.
//! - [`the_family_loses_which_way_text_runs`]: two pages read otherwise
//!   altogether.
//!
//! What differs over real files is another matter: these pages are small.
//!
//! Needs libpdfium (`scripts/fetch-pdfium.sh`).

use sheaf_doc::content::Fonts;
use sheaf_doc::content::fixture::{self, FALLBACK_TEXT};
use sheaf_doc::forms::fixture as forms;
use sheaf_doc::geom::Affine;
use sheaf_doc::pdf::{Document as Pdf, Object, dictionary};
use sheaf_doc::text_layer::fixture as ocr;
use sheaf_doc::{Box2, Glyph, PageChars, Rotation};
use sheaf_render::PageIndex;
use sheaf_render::pdfium::PdfiumEngine;

/// How far apart, in points, a side of a character's box may be.
const NEAR: f32 = 1.0 / 16.0;

/// A line of a page both read, but not alike: the page, by its file and
/// its number from 0, the line from 0, what the family reads and what
/// PDFium does, and why they differ.
type HeldLine = (
    &'static str,
    usize,
    usize,
    &'static str,
    &'static str,
    &'static str,
);

const LINE_END: &str = "PDFium generates a space at the line's end";
const TOUCHING: &str = "PDFium generates a space between strings whose glyphs touch";

#[rustfmt::skip]
const HELD: &[HeldLine] = &[
    ("operators", 0, 3, "ab a", "ab a ", LINE_END),
    ("operators", 0, 20, "ab", "a b", TOUCHING),
    ("operators", 0, 21, "a bb", "a b b", TOUCHING),
    ("fonts", 0, 4, "\u{1}\u{2}", "\u{1}\u{2} ", LINE_END),
    ("fonts", 0, 6, "A A", "A A ", LINE_END),
    ("fonts", 0, 10, "\u{1}\u{a00}a", "\u{1}\u{a00} a", TOUCHING),
    ("predefined CMaps", 0, 1, "A\u{2002}A", "A A", "PDFium reads an en space as a space"),
    ("forms", 0, 0, "a b b", "b a b", "overlapping glyphs, baselines 3 pt apart: as drawn, and across"),
    ("every fact", 2, 0, "Page 3", "Page 3 ", LINE_END),
];

/// The lines whose heights are guessed: the page, as [`HELD`]'s, and its
/// lines.
const GUESSED: &[(&str, usize, &[usize])] = &[
    ("operators", 0, &[18, 19]),
    ("fonts", 0, &[0, 1, 2]),
    ("clips", 0, &[0]),
    ("every kind", 0, &[0]),
    ("every kind", 1, &[0]),
    ("kids beside", 0, &[0]),
    ("kids beside", 1, &[0]),
    ("every fact", 0, &[0]),
    ("every fact", 1, &[0]),
    ("every fact", 2, &[0, 1]),
    ("recognized text", 0, &[0]),
    ("recognized text merged", 0, &[0]),
    ("up the page", 0, &[0, 1]),
    ("upside down", 0, &[0]),
];

/// Each page of `bytes` as the family reads it.
fn family(bytes: &[u8]) -> Vec<PageChars> {
    let src = forms::source(bytes.to_vec());
    let fonts = Fonts::default();
    (0..src.page_count())
        .map(|i| src.text_page(i, &fonts).expect("its text"))
        .map(|text| PageChars::from_text_page(&text))
        .collect()
}

/// Each page of `bytes` as PDFium reads it.
fn pdfium(bytes: &[u8]) -> Vec<PageChars> {
    let engine = PdfiumEngine::open_bytes(bytes.into(), None).expect("PDFium opens it");
    (0..engine.page_count())
        .map(|i| engine.page_chars(PageIndex(i)).expect("its characters"))
        .map(|chars| PageChars::from_engine(chars.into_iter().map(|c| (c.ch, c.rect, c.angle))))
        .collect()
}

fn saved(mut pdf: Pdf) -> Vec<u8> {
    let mut bytes = Vec::new();
    pdf.save_to(&mut bytes).expect("writing the fixture");
    bytes
}

/// A Letter page drawing `content`, Helvetica its `/F1`.
fn drawing(content: &[u8]) -> Vec<u8> {
    let mut pdf = ocr::pages_drawing(&[content]);
    let page = pdf.page_iter().next().expect("one page");
    let helvetica = dictionary! {
        "Type" => Object::name("Font"),
        "Subtype" => Object::name("Type1"),
        "BaseFont" => Object::name("Helvetica"),
    };
    let fonts = dictionary! { "F1" => helvetica };
    let page = pdf.get_dictionary_mut(page).expect("its page");
    page.set("Resources", dictionary! { "Font" => fonts });
    saved(pdf)
}

/// Every file compared, by name.
fn files() -> Vec<(&'static str, Vec<u8>)> {
    let mut files: Vec<_> = (fixture::every().into_iter())
        .map(|(name, mut fixture)| (name, fixture.bytes()))
        .collect();
    let up = b"BT /F1 18 Tf 0 1 -1 0 300 200 Tm (Up the page) Tj \
        0 1 -1 0 330 200 Tm (and again) Tj ET";
    let down = b"BT /F1 18 Tf -1 0 0 -1 300 200 Tm (Upside down) Tj ET";
    files.extend([
        ("every kind", forms::every_kind().bytes()),
        ("kids beside", forms::kids_beside().bytes()),
        ("every fact", forms::every_fact().bytes()),
        ("recognized text", saved(ocr::block_page())),
        ("recognized text merged", saved(ocr::merged_page())),
        ("fallback font", fixture::fallback_page(FALLBACK_TEXT)),
        ("up the page", drawing(up)),
        ("upside down", drawing(down)),
    ]);
    files
}

/// `chars`' lines, the breaks between them left out.
fn lines(chars: &PageChars) -> Vec<Vec<&Glyph>> {
    (chars.glyphs.split(|g| g.ch == '\n'))
        .map(|line| line.iter().collect())
        .collect()
}

fn text(line: &[&Glyph]) -> String {
    line.iter().map(|g| g.ch).collect()
}

/// The boxes of `line`, as they are where its text reads upright.
fn boxes(line: &[&Glyph], upright: Rotation) -> Vec<Box2> {
    let up = Affine::upright(upright);
    let boxes = line.iter().filter_map(|g| g.rect);
    boxes.map(|r| up.apply_box(r)).collect()
}

fn near(a: f32, b: f32) -> bool {
    (a - b).abs() <= NEAR
}

/// Whether two boxes on a line are the same along it, and across it.
fn same(ours: Box2, theirs: Box2) -> (bool, bool) {
    (
        near(ours.x, theirs.x) && near(ours.right(), theirs.right()),
        near(ours.y, theirs.y) && near(ours.bottom(), theirs.bottom()),
    )
}

/// Whether `ours` lies between `theirs`' sides across the line.
fn within(ours: Box2, theirs: Box2) -> bool {
    ours.y >= theirs.y - NEAR && ours.bottom() <= theirs.bottom() + NEAR
}

/// What's wrong with page `page` of `name`: every difference that isn't
/// held, and everything held that doesn't differ.
fn compare(name: &str, page: usize, ours: &PageChars, theirs: &PageChars) -> Vec<String> {
    let at = format!("{name}, page {page}");
    if ours.upright != theirs.upright {
        return vec![format!(
            "{at}: {:?}, not {:?}",
            ours.upright, theirs.upright
        )];
    }
    let (our_lines, their_lines) = (lines(ours), lines(theirs));
    if our_lines.len() != their_lines.len() {
        let texts = (ours.text(0, ours.len()), theirs.text(0, theirs.len()));
        return vec![format!("{at}: other lines: {texts:?}")];
    }
    let mut wrong = Vec::new();
    for (n, (our, their)) in our_lines.iter().zip(&their_lines).enumerate() {
        let at = format!("{at}, line {n}");
        let held = (HELD.iter()).find(|h| (h.0, h.1, h.2) == (name, page, n));
        let read = (text(our), text(their));
        let expected = match held {
            Some(h) => (h.3.to_string(), h.4.to_string()),
            None => (read.1.clone(), read.1.clone()),
        };
        if read != expected {
            let why = held.map_or("not held", |h| h.5);
            wrong.push(format!("{at}: read {read:?}, not {expected:?} ({why})"));
            continue;
        }
        let guessed = (GUESSED.iter()).any(|g| (g.0, g.1) == (name, page) && g.2.contains(&n));
        let mut left = boxes(their, theirs.upright);
        let mut taller = false;
        for (i, b) in boxes(our, ours.upright).into_iter().enumerate() {
            // A held line's may be in another order.
            let found = left.iter().position(|&t| {
                let (along, across) = same(b, t);
                along && (across || (guessed && within(b, t)))
            });
            match found.filter(|&found| held.is_some() || found == 0) {
                Some(found) => taller |= !same(b, left.remove(found)).1,
                None => {
                    wrong.push(format!("{at}: box {i} is {b:?}, theirs {:?}", left.first()));
                    left.drain(..1.min(left.len()));
                }
            }
        }
        if !left.is_empty() {
            wrong.push(format!("{at}: PDFium alone has {left:?}"));
        }
        if guessed && !taller {
            wrong.push(format!(
                "{at}: held as guessed, and its heights are PDFium's"
            ));
        }
    }
    wrong
}

#[test]
fn a_page_s_characters_are_pdfium_s_or_held() {
    let mut wrong = Vec::new();
    let (mut pages, mut seen) = (0, Vec::new());
    for (name, bytes) in files() {
        let (ours, theirs) = (family(&bytes), pdfium(&bytes));
        assert_eq!(ours.len(), theirs.len(), "{name}'s pages");
        for (page, (ours, theirs)) in ours.iter().zip(&theirs).enumerate() {
            wrong.extend(compare(name, page, ours, theirs));
            seen.extend((0..lines(ours).len()).map(|line| (name, page, line)));
            pages += 1;
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    assert_eq!(pages, 25);
    // Nothing is held of a line there isn't.
    let held = HELD.iter().map(|h| (h.0, h.1, h.2));
    let guessed = (GUESSED.iter()).flat_map(|g| g.2.iter().map(|&line| (g.0, g.1, line)));
    for line in held.chain(guessed) {
        assert!(seen.contains(&line), "{line:?} is held, and no such line");
    }
}

/// Two pages the family reads otherwise than PDFium, held as they are:
/// text turned up the page that an `/ActualText` replaces has boxes
/// squared to the page, so it's taken for upright text, and its characters
/// split across the line, not along it (PDFium splits them so too, but
/// knows which way they run); and text of a negative size, which runs
/// backward, is read from its line's other end, a space added at each
/// character.
#[test]
fn the_family_loses_which_way_text_runs() {
    let read = |content: &[u8]| {
        let bytes = drawing(content);
        [family(&bytes), pdfium(&bytes)].map(|pages| {
            let page = &pages[0];
            (page.upright, page.text(0, page.len()))
        })
    };
    let replaced =
        read(b"/Span << /ActualText (Up) >> BDC BT /F1 18 Tf 0 1 -1 0 300 200 Tm (up) Tj ET EMC");
    assert_eq!(
        replaced,
        [
            (Rotation::R0, "Up".to_string()),
            (Rotation::R90, "U\np".to_string())
        ]
    );
    let backward = read(b"BT /F1 -18 Tf 300 200 Td (back) Tj ET");
    assert_eq!(
        backward,
        [
            (Rotation::R0, "k c a b".to_string()),
            (Rotation::R0, "bac\nk".to_string())
        ]
    );
}
