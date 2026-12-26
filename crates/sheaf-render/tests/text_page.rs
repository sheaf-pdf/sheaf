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
//!   boxes are held along the line, but for ink the system's face draws
//!   past its advance ([`INK_PAST`]), and to lie within PDFium's across it.
//! - [`pdfium_s_boxes_break_lines_the_family_reads_whole`]: two pages read
//!   otherwise altogether.
//!
//! [`spaces_and_lines_are_pdfium_s`], [`characters_are_pdfium_s`] and
//! [`a_turned_page_is_read_as_it_s_shown`] set the text itself beside
//! PDFium's, on a page for each rule that says where a space or a line's
//! end goes, what a character is and which comes first;
//! [`what_the_family_reads_better_is_held`] has the ones the family's
//! isn't PDFium's for on purpose.
//!
//! What differs over real files is another matter: these pages are small.
//!
//! Needs libpdfium (`scripts/fetch-pdfium.sh`).

use sheaf_doc::content::fixture::{self, FALLBACK_TEXT};
use sheaf_doc::forms::fixture as forms;
use sheaf_doc::geom::Affine;
use sheaf_doc::pdf::{Dictionary, Document as Pdf, Object, Stream, dictionary};
use sheaf_doc::text_layer::fixture as ocr;
use sheaf_doc::{Box2, Glyph, PageChars, Rotation};
use sheaf_render::PageIndex;
use sheaf_render::pdfium::PdfiumEngine;

/// How far apart, in points, a side of a character's box may be.
const NEAR: f32 = 1.0 / 16.0;

/// How far past a character's advance PDFium's box of it may reach along a
/// [`GUESSED`] line, in heights of that box. PDFium's box is the advance
/// joined with the glyph's ink, the family's the advance alone. The faces
/// PDFium is built with, which it draws the standard 14 in on a Linux with
/// no Arial, keep their ink within it here; the system's, on Windows and
/// macOS, needn't: Arial's `r` reaches 0.014 em past its own, its `f`
/// 0.035, of a box 1.117 em high.
const INK_PAST: f32 = if cfg!(target_os = "linux") {
    0.0
} else {
    1.0 / 24.0
};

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
    ("forms", 0, 0, "ba b", "b a b", "PDFium generates a space between glyphs that overlap, their baselines 3 pt apart"),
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
    (0..src.page_count())
        .map(|i| src.text_page(i).expect("its text"))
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

/// A Letter page drawing `content`, Helvetica its `/F1` (with Adobe's
/// `/Widths` and no descriptor: its heights are guessed), and its `/F2` a
/// Type0 font of codes of two bytes, its space, code 3, 200 wide and every
/// other glyph 1000, and its `/F3` Helvetica with a `/ToUnicode` that says
/// its digits are, from 1, a ligature of f and i, a Hebrew alef and bet, a
/// shin with its dot, a soft hyphen, a character past U+FFFF, and an Arabic
/// ligature of lam and alef.
fn drawing(content: &[u8]) -> Vec<u8> {
    drawing_turned(content, 0)
}

/// [`drawing`]'s page, its `/Rotate` `degrees`.
fn drawing_turned(content: &[u8], degrees: i64) -> Vec<u8> {
    let mut pdf = ocr::pages_drawing(&[content]);
    let page = pdf.page_iter().next().expect("one page");
    // With Adobe's `/Widths`, so that it's laid out the same along the
    // line wherever PDFium draws it: without them PDFium takes the widths,
    // as it does the heights, from the face it draws in, the system's where
    // the system has one, and a gap set at a threshold here turns on them.
    let helvetica = fixture::standard_14("Type1", "Helvetica");
    let to_unicode = pdf.add_object(Stream::new(
        dictionary! {},
        b"1 begincodespacerange <0000> <FFFF> endcodespacerange\n\
          2 beginbfchar <0003> <0020> <0004> <0061> endbfchar"
            .to_vec(),
    ));
    let descendant = pdf.add_object(dictionary! {
        "Type" => Object::name("Font"),
        "Subtype" => Object::name("CIDFontType2"),
        "BaseFont" => Object::name("Wide"),
        "CIDSystemInfo" => dictionary! {
            "Registry" => Object::text("Adobe"),
            "Ordering" => Object::text("Identity"),
            "Supplement" => 0,
        },
        "DW" => 1000,
        "W" => vec![3.into(), vec![200.into()].into()],
    });
    let wide = dictionary! {
        "Type" => Object::name("Font"),
        "Subtype" => Object::name("Type0"),
        "BaseFont" => Object::name("Wide"),
        "Encoding" => Object::name("Identity-H"),
        "DescendantFonts" => vec![descendant.into()],
        "ToUnicode" => to_unicode,
    };
    let mut mapped = helvetica.clone();
    let to_unicode = pdf.add_object(Stream::new(
        dictionary! {},
        b"1 begincodespacerange <00> <FF> endcodespacerange\n\
          7 beginbfchar <31> <FB01> <32> <05D0> <33> <05D1> <34> <FB2A> \
          <35> <00AD> <36> <D835DEFD> <37> <FEFB> endbfchar"
            .to_vec(),
    ));
    mapped.set("ToUnicode", to_unicode);
    let fonts = dictionary! { "F1" => helvetica, "F2" => wide, "F3" => mapped };
    let page = pdf.get_dictionary_mut(page).expect("its page");
    page.set("Rotate", degrees);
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

/// Whether `ours`, on a [`GUESSED`] line, is `theirs` along it but for ink
/// past it ([`INK_PAST`]), and lies between its sides across it.
fn within(ours: Box2, theirs: Box2) -> bool {
    let past = -NEAR..=theirs.h * INK_PAST + NEAR;
    past.contains(&(ours.x - theirs.x))
        && past.contains(&(theirs.right() - ours.right()))
        && ours.y >= theirs.y - NEAR
        && ours.bottom() <= theirs.bottom() + NEAR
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
                (along && across) || (guessed && within(b, t))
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
/// text turned up the page that an `/ActualText` replaces, whose
/// characters PDFium splits across the line, not along it, so each is on a
/// line of its own; and text of a negative size, which runs backward, whose
/// last letter the box PDFium gives it puts on another line, where it has
/// ink past its advance: in the face PDFium is built with, and not in
/// Arial, which it draws in on Windows and macOS ([`INK_PAST`]).
#[test]
fn pdfium_s_boxes_break_lines_the_family_reads_whole() {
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
            (Rotation::R90, "Up".to_string()),
            (Rotation::R90, "U\np".to_string())
        ]
    );
    let backward = read(b"BT /F1 -18 Tf 300 200 Td (back) Tj ET");
    let theirs = if cfg!(target_os = "linux") {
        "bac\nk"
    } else {
        "back"
    };
    assert_eq!(
        backward,
        [
            (Rotation::R0, "back".to_string()),
            (Rotation::R0, theirs.to_string())
        ]
    );
}

/// [`drawing`]'s page with `streams` its `/Contents`, in their order, and
/// `forms` its form XObjects, by name.
fn drawing_streams(streams: Vec<Stream>, forms: &[(&str, &[u8])]) -> Vec<u8> {
    let mut pdf = Pdf::load_mem(&drawing(b"")).expect("the fixture");
    let page = pdf.page_iter().next().expect("one page");
    let streams: Vec<Object> = (streams.into_iter())
        .map(|stream| pdf.add_object(stream).into())
        .collect();
    let mut xobjects = Dictionary::new();
    for (name, content) in forms {
        let form = dictionary! {
            "Type" => Object::name("XObject"),
            "Subtype" => Object::name("Form"),
            "BBox" => vec![0.into(), 0.into(), 612.into(), 792.into()],
        };
        let form = pdf.add_object(Stream::new(form, content.to_vec()));
        xobjects.set(*name, form);
    }
    let page = pdf.get_dictionary_mut(page).expect("its page");
    page.set("Contents", streams);
    let resources = page.get_mut(b"Resources").and_then(Object::as_dict_mut);
    resources.expect("its resources").set("XObject", xobjects);
    saved(pdf)
}

/// A stream drawing `text` from `y` up the page.
fn drawn(text: &str, y: i32) -> Stream {
    let content = format!("BT /F1 18 Tf 72 {y} Td ({text}) Tj ET ");
    Stream::new(dictionary! {}, content.into_bytes())
}

/// A page is read past a content stream that doesn't decode, as PDFium
/// reads it: its others have their text, and one with no other has none.
#[test]
fn a_stream_that_doesn_t_decode_draws_nothing() {
    let broken = || {
        let flate = dictionary! { "Filter" => Object::name("FlateDecode") };
        Stream::new(flate, b"no zlib".to_vec())
    };
    let several = vec![drawn("one", 500), broken(), drawn("two", 400)];
    let several = drawing_streams(several, &[]);
    let alone = drawing_streams(vec![broken()], &[]);
    for (bytes, want) in [(several, "one\ntwo"), (alone, "")] {
        for read in [family(&bytes), pdfium(&bytes)] {
            assert_eq!(read[0].text(0, read[0].len()), want);
        }
    }
}

/// Content the file leaves open (a string, a hex string, an array or an
/// inline image that doesn't end, as a stream cut short has, or one
/// damaged where it still inflates) is read as far as it lexes, as PDFium
/// reads it: the page has the text drawn before it, in whichever of its
/// streams, and none after, the open string taking the rest; and a form
/// left open ends alone, what's drawn after it read. So one such string
/// doesn't cost a page its text, nor an export its document.
#[test]
fn content_left_open_is_read_as_far_as_it_lexes() {
    let stream = |content: &[u8]| Stream::new(dictionary! {}, content.to_vec());
    let open = "BT /F1 18 Tf 72 600 Td";
    let one = |rest: &str| {
        let cut = stream(format!("{open} {rest}").as_bytes());
        drawing_streams(vec![drawn("kept", 700), cut], &[])
    };
    let junk = [
        &b"\xff\xfe\x00\x9c ]] >> ) q\x01 "[..],
        b"BT /F1 18 Tf 72 500 Td (still) Tj ET (open and (nested) on",
    ]
    .concat();
    let form = b"BT /F1 18 Tf 72 500 Td (in the form) Tj ET BT (cut";
    let pages = [
        (one("(cut off mid str"), "kept"),
        (one("<48656c6c"), "kept"),
        (one("[(lost) 20 (too) Tj"), "kept"),
        (one("ET BI /W 1 /H 1 /BPC 8 /CS /G ID x"), "kept"),
        // A string the second stream leaves open takes the third with it.
        (
            drawing_streams(
                vec![
                    drawn("kept", 700),
                    stream(format!("{open} (cut off mid str").as_bytes()),
                    drawn("third", 400),
                ],
                &[],
            ),
            "kept",
        ),
        // Bytes that are no content, then text, then a string left open.
        (
            drawing_streams(vec![drawn("kept", 700), stream(&junk)], &[]),
            "kept\nstill",
        ),
        (
            drawing_streams(
                vec![drawn("kept", 700), stream(b"/Fm1 Do "), drawn("after", 300)],
                &[("Fm1", form)],
            ),
            "kept\nin the form\nafter",
        ),
    ];
    for (at, (bytes, want)) in pages.iter().enumerate() {
        let [ours, theirs] = [family(bytes), pdfium(bytes)];
        assert_eq!(theirs[0].text(0, theirs[0].len()), *want, "PDFium, {at}");
        assert_eq!(ours[0].text(0, ours[0].len()), *want, "the family, {at}");
    }
}

/// A page for each rule by which PDFium puts spaces and line ends between
/// what's drawn, and the order it reads it in: the family's text is
/// PDFium's, but that it ends a line with a line feed alone, and keeps a
/// broken word's hyphen and line end, which it leaves out when asked to.
#[test]
fn spaces_and_lines_are_pdfium_s() {
    let pages: &[(&str, &str)] = &[
        // A TJ is judged whole: its Tc, taken back by every number, is no
        // gap, and a string of a space alone is a space of it.
        (
            "50 700 Td 3 Tc [(a) 250 (b) 250 ( ) 250 (c) 250 (d)] TJ",
            "ab cd",
        ),
        ("50 700 Td [(half) -139 ( ) -140 (space)] TJ", "half space"),
        // Letters set apart are one word; a wider gap among them is a space.
        ("50 700 Td 6 Tc (spaced) Tj", "spaced"),
        ("50 700 Td 6 Tc [(sp) -500 (aced)] TJ", "sp aced"),
        // Within a TJ a gap of half the font's space is a space.
        ("50 700 Td [(two) -300 (words)] TJ", "two words"),
        ("50 700 Td [(half) -139 (a) -138 (space)] TJ", "half aspace"),
        (
            "/F2 12 Tf 50 700 Td [<0004> -100 <0004> -99 <0004>] TJ",
            "a aa",
        ),
        // Between operators the widths of the glyphs beside the gap say.
        ("50 700 Td (one) Tj 40 0 Td (two) Tj", "one two"),
        ("50 700 Td (one) Tj 20.5 0 Td (word) Tj", "oneword"),
        // A space shown alone is read where the gap is one, but where its
        // strokes give it a size.
        ("50 700 Td (one) Tj ( ) Tj (two) Tj", "one two"),
        ("50 700 Td (one) Tj ( ) Tj 20.02 0 Td (two) Tj", "onetwo"),
        (
            "50 700 Td 2 Tr (one) Tj ( ) Tj 20.02 0 Td (two) Tj",
            "one two",
        ),
        ("50 700 Td (one) Tj ( ) Tj 0 -14 Td (two) Tj", "one\ntwo"),
        // Text drawn again is read once.
        ("50 700 Td (bold) Tj 0.3 0 Td (bold) Tj", "bold"),
        // What's level is read across the page, however it's turned.
        ("90 700 Td (world) Tj -40 0 Td (hello) Tj", "hello world"),
        (
            "/F1 6 Tf .85 0 0 1 300 78.75 Tm (by 3) Tj 1.13 0 0 1 78 80.25 Tm (it is) Tj",
            "it is by 3",
        ),
        (
            "/F1 6.5 Tf 30 20 Td (RULES) Tj /F1 5 Tf 0 1 -1 0 22 18 Tm (up) Tj",
            "up\nRULES",
        ),
        ("/F1 -18 Tf 300 200 Td (back) Tj", "back"),
        // What of an /ActualText doesn't print is a space, or nothing.
        (
            "50 700 Td (D.) Tj /Span << /ActualText <FEFF00090007> >> BDC \
             [( ) -500 ( )] TJ EMC (Over) Tj",
            "D. Over",
        ),
        (
            "50 700 Td (4.) Tj /Span << /ActualText <FEFF20030007> >> BDC \
             [( ) -500 ( )] TJ EMC (Over) Tj",
            "4.\u{2003} Over",
        ),
        // A word broken at a soft hyphen is whole, a space after it or not.
        ("50 700 Td (par\\255) Tj 0 -14 Td (ty) Tj", "party"),
        ("50 700 Td (par\\255 ) Tj 0 -14 Td (ty) Tj", "party"),
    ];
    for (content, expected) in pages {
        let bytes = drawing(format!("BT /F1 12 Tf {content} ET").as_bytes());
        let engine = PdfiumEngine::open_bytes(bytes.as_slice().into(), None).expect("it opens");
        let theirs = engine.page_chars(PageIndex(0)).expect("its characters");
        let theirs: String = theirs.iter().map(|c| c.ch).collect();
        let theirs = theirs.replace("\r\n", "\n").replace('\u{2}', "");
        assert_eq!(theirs, *expected, "PDFium: {content}");
        let src = forms::source(bytes);
        let ours = src.text_page(0).expect("its text");
        assert_eq!(ours.text_dehyphenated(), *expected, "the family: {content}");
    }
}

/// The family's text and PDFium's of the page drawing `content`, turned
/// `degrees`.
fn both(content: &str, degrees: i64) -> [String; 2] {
    let bytes = drawing_turned(content.as_bytes(), degrees);
    let engine = PdfiumEngine::open_bytes(bytes.as_slice().into(), None).expect("it opens");
    let theirs = engine.page_chars(PageIndex(0)).expect("its characters");
    let theirs: String = theirs.iter().map(|c| c.ch).collect();
    let src = forms::source(bytes);
    let ours = src.text_page(0).expect("its text");
    [ours.text().to_string(), theirs.replace("\r\n", "\n")]
}

/// What a page's text has for what its fonts say, the family's PDFium's:
/// presentation forms as their letters, WinAnsi's second hyphen, and text
/// written right to left in the order it's read, its brackets turned about
/// and an `/ActualText` as it is.
#[test]
fn characters_are_pdfium_s() {
    let pages: &[(&str, &str)] = &[
        ("(of1ce) Tj", "office"),
        ("(4) Tj", "\u{5E9}\u{5C1}"),
        ("(7) Tj", "\u{644}\u{627}"),
        ("(6) Tj", "\u{1D6FD}"),
        ("/F1 12 Tf (well\\255known) Tj", "well-known"),
        ("(par5ty) Tj", "par\u{AD}ty"),
        ("(32) Tj", "\u{5D0}\u{5D1}"),
        ("(\\(32\\)) Tj", "(\u{5D0}\u{5D1})"),
        ("([32]) Tj", "[\u{5D0}\u{5D1}]"),
        ("(32 ab 23) Tj", "\u{5D1}\u{5D0} ab \u{5D0}\u{5D1}"),
        ("(ab 32 cd) Tj", "ab \u{5D0}\u{5D1} cd"),
        (
            "/Span << /ActualText <FEFF05D005D1> >> BDC (ab) Tj EMC",
            "\u{5D0}\u{5D1}",
        ),
    ];
    for (content, expected) in pages {
        let read = both(&format!("BT /F3 12 Tf 50 700 Td {content} ET"), 0);
        assert_eq!(read, [*expected; 2], "{content}");
    }
}

/// Where the family's text is another than PDFium's on purpose, held as
/// both read it: brackets a font says are the ones they're read as, which
/// PDFium turns about all the same, so they close before they open; and
/// quotation marks, which it turns about too, and which aren't the other of
/// their pair however they're read; and an `/ActualText`'s letters and
/// brackets, whose order it takes for the one they're seen in.
#[test]
fn what_the_family_reads_better_is_held() {
    let pages: &[(&str, &str, &str)] = &[
        ("(\\)32\\() Tj", "(\u{5D0}\u{5D1})", ")\u{5D0}\u{5D1}("),
        (
            "(3\\2232) Tj",
            "\u{5D0}\u{201C}\u{5D1}",
            "\u{5D0}\u{201D}\u{5D1}",
        ),
        (
            "/Span << /ActualText <FEFF05D0002805D10029> >> BDC (ab) Tj EMC",
            "\u{5D0}(\u{5D1})",
            "(\u{5D1})\u{5D0}",
        ),
    ];
    for (content, ours, theirs) in pages {
        let read = both(&format!("BT /F3 12 Tf 50 700 Td {content} ET"), 0);
        assert_eq!(read, [*ours, *theirs], "{content}");
    }
}

/// What's level across the page as it's shown, its `/Rotate` applied, is
/// read in order across it, whichever way most of its text runs.
#[test]
fn a_turned_page_is_read_as_it_s_shown() {
    let content = "BT /F1 12 Tf 0 1 -1 0 300 260 Tm (world) Tj \
        0 1 -1 0 300 220 Tm (hello) Tj \
        1 0 0 1 50 700 Tm (a line of text that runs along the page) Tj ET";
    let rest = "\na line of text that runs along the page";
    for (degrees, first) in [(0, "world hello"), (90, "hello world")] {
        assert_eq!(
            both(content, degrees),
            [first; 2].map(|t| format!("{t}{rest}"))
        );
    }
}
