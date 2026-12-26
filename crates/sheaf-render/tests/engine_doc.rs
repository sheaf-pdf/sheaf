//! One engine type over both engines (M18 slice 28): under PDFium an
//! [`EngineDoc`] draws byte for byte what the tests' [`PdfiumEngine`] does,
//! so what is held of either is held of both; and both engines tell a file
//! that needs its password, a file they refuse and a page that isn't there
//! the same way, which the pool and the view act on.
//!
//! Needs libpdfium (`scripts/fetch-pdfium.sh`), like the app itself.

use std::sync::Arc;

use sheaf_doc::Store;
use sheaf_doc::forms::fixture::{Form, row};
use sheaf_doc::pdf::test_crypt::{CipherKind, TestEncryption};
use sheaf_doc::pdf::{Object, Stream, dictionary};
use sheaf_doc::serialize::fixture::{OWNER, USER, encrypted, form, rc4_aes_128_and_aes_256};
use sheaf_doc::store::BlobKind;
use sheaf_edit::{PageSize, Rotation};
use sheaf_image::raster::{PixelFormat, Raster};
use sheaf_render::pdfium::PdfiumEngine;
use sheaf_render::{
    Draw, EngineDoc, Job, PageIndex, Pictures, RenderEngine, is_locked, is_refused,
};

const FORMATS: [PixelFormat; 2] = [PixelFormat::Bgra, PixelFormat::Rgba];

/// Every [`Draw`].
fn every_draw() -> impl Iterator<Item = Draw> {
    [(true, true), (true, false), (false, true), (false, false)]
        .into_iter()
        .map(|(annots, forms)| Draw { annots, forms })
}

fn opened(engine: RenderEngine, bytes: &Arc<[u8]>, password: Option<&str>) -> EngineDoc {
    EngineDoc::open_segments(engine, vec![bytes.clone()], password)
        .unwrap_or_else(|e| panic!("{engine}: {e:#}"))
}

/// Whether two renders are the same: `assert_eq!` would print them.
fn same(a: &Raster, b: &Raster) -> bool {
    (a.width, a.height, a.format) == (b.width, b.height, b.format) && a.data == b.data
}

/// A Letter page with its text, a filled text field and another tool's
/// square: something for each of a [`Draw`]'s parts.
fn annotated() -> Arc<[u8]> {
    let mut f = Form::new(1);
    let field = f.text("name", 0, row(1));
    f.fill(field, "Ann");
    let look = f.pdf.add_object(Stream::new(
        dictionary! {
            "Type" => Object::name("XObject"), "Subtype" => Object::name("Form"),
            "BBox" => vec![0.into(), 0.into(), 80.into(), 80.into()],
        },
        b"0.8 0.1 0 rg 0 0 80 80 re f".to_vec(),
    ));
    let square = f.pdf.add_object(dictionary! {
        "Type" => Object::name("Annot"), "Subtype" => Object::name("Square"),
        "Rect" => vec![300.into(), 300.into(), 380.into(), 380.into()],
        "AP" => dictionary! { "N" => look },
    });
    f.set_annots(0, &[field, square]);
    f.bytes().into()
}

const LETTER: PageSize = PageSize {
    width: 612.0,
    height: 792.0,
};

/// A whole page and a tile past its corner, turned each way.
fn jobs() -> impl Iterator<Item = Job> {
    [Rotation::R0, Rotation::R90, Rotation::R180, Rotation::R270]
        .into_iter()
        .flat_map(|rotation| {
            let page = Job::Page {
                width: 400,
                rotation,
            };
            let (page_width, page_height) = match rotation.is_quarter() {
                true => (1056, 816),
                false => (816, 1056),
            };
            let tile = Job::Tile {
                page_width,
                page_height,
                x: 30,
                y: 30,
                w: 1100,
                h: 1100,
                rotation,
            };
            [page, tile]
        })
}

#[test]
fn an_engine_doc_draws_what_the_tests_pdfium_engine_does() {
    let bytes = annotated();
    let (page, typed) = (
        PageIndex(0),
        PdfiumEngine::open_bytes(bytes.clone(), None).unwrap(),
    );
    assert_eq!(typed.page_size(page).unwrap(), LETTER);
    let doc = opened(RenderEngine::Pdfium, &bytes, None);
    for job in jobs() {
        for format in FORMATS {
            let mut drawn: Vec<Raster> = Vec::new();
            for draw in every_draw() {
                let what = format!("{job:?}, {draw:?}, {format:?}");
                let got = doc.draw(page, LETTER, job, format, draw).unwrap();
                let want = typed.draw(page, LETTER, job, format, draw).unwrap();
                assert!(same(&got, &want), "{what}");
                // At the size PDFium gives the page, the same.
                let sized = typed.render_with(page, job, format, draw).unwrap();
                assert!(same(&got, &sized), "{what}, at PDFium's size");
                assert!(
                    drawn.iter().all(|d| d.data != got.data),
                    "{what}: no change"
                );
                drawn.push(got);
            }
        }
    }
    let got = doc.render_transparent(page, LETTER, 300).unwrap();
    let want = typed.render_transparent(page, LETTER, 300).unwrap();
    assert!(same(&got, &want), "transparent");
}

/// Another file's pages, drawn outside the pool ([`Pictures`]), are what the
/// engine asked for draws of them at the size sheaf reads.
#[test]
fn pictures_are_drawn_by_the_engine_they_are_asked_of() {
    let bytes = annotated();
    let job = Job::Page {
        width: 300,
        rotation: Rotation::R0,
    };
    let page = PageIndex(0);
    let pictures = RenderEngine::ALL.map(|engine| {
        let src = Store::new().open(bytes.clone(), BlobKind::stamp()).unwrap();
        let pictures = Pictures::of(src, engine).unwrap();
        assert_eq!((pictures.page_count(), pictures.page_size(0)), (1, LETTER));
        let doc = opened(engine, &bytes, None);
        let got = pictures.draw(0, job, PixelFormat::Rgba, Draw::ALL).unwrap();
        let want = (doc.draw(page, LETTER, job, PixelFormat::Rgba, Draw::ALL)).unwrap();
        assert!(same(&got, &want), "{engine}");
        let clear = pictures.transparent(0, 300).unwrap();
        let want = doc.render_transparent(page, LETTER, 300).unwrap();
        assert!(same(&clear, &want), "{engine}, transparent");
        got
    });
    // Two engines, not one twice: no two draw a page's text alike.
    assert!(!same(&pictures[0], &pictures[1]));
}

/// A picture asked for as RGBA is the one asked for as BGRA with each
/// pixel's first and third bytes changed over, to the byte, under each
/// engine and whatever is drawn: a page's text and its smoothed edges, a
/// turned tile, with and without its annotations and widgets. PDFium draws
/// BGRA and sheaf reorders it; the pure-Rust engine writes either order
/// itself, and the two must be one picture.
#[test]
fn rgba_is_bgra_reordered_to_the_byte_under_each_engine() {
    let bytes = annotated();
    for engine in RenderEngine::ALL {
        let doc = opened(engine, &bytes, None);
        for job in jobs() {
            for draw in every_draw() {
                let what = format!("{engine}: {job:?}, {draw:?}");
                let of = |format| doc.draw(PageIndex(0), LETTER, job, format, draw).unwrap();
                let (rgba, mut bgra) = (of(PixelFormat::Rgba), of(PixelFormat::Bgra));
                assert_eq!((rgba.format, bgra.format), (FORMATS[1], FORMATS[0]));
                // The other tool's square is orange, so its order shows.
                let colored = rgba.data.chunks(4).any(|px| px[0] != px[2]);
                assert!(colored || !draw.annots, "{what}: no color");
                for px in bgra.data.as_chunks_mut::<4>().0 {
                    px.swap(0, 2);
                }
                assert_eq!((rgba.width, rgba.height), (bgra.width, bgra.height));
                assert!(rgba.data == bgra.data, "{what}");
            }
        }
    }
}

/// The pure-Rust engine says a page was drawn approximately where it draws a
/// font that isn't embedded in outlines of its own, and not of a page it
/// draws as it's written; PDFium says nothing of it.
#[test]
fn an_approximated_page_is_told() {
    let text: Arc<[u8]> = annotated();
    let mut flat = Form::new(1);
    let content = (flat.pdf).add_object(Stream::new(
        dictionary! {},
        b"1 0 0 rg 0 0 300 300 re f".to_vec(),
    ));
    let page = flat.pages[0];
    flat.dict(page).set("Contents", content);
    let flat: Arc<[u8]> = flat.bytes().into();
    let job = Job::Page {
        width: 100,
        rotation: Rotation::R0,
    };
    let told = |engine, bytes| {
        let doc = opened(engine, bytes, None);
        let (page, format) = (PageIndex(0), PixelFormat::Rgba);
        let (raster, told) = doc
            .draw_telling(page, LETTER, job, format, Draw::ALL)
            .unwrap();
        let drawn = doc.draw(page, LETTER, job, format, Draw::ALL).unwrap();
        assert!(same(&raster, &drawn), "{engine}");
        told
    };
    assert!(told(RenderEngine::Rust, &text));
    assert!(!told(RenderEngine::Rust, &flat));
    assert!(!told(RenderEngine::Pdfium, &text));
}

/// A file that needs a password is locked without it and with a wrong one,
/// and opens with its user's and its owner's; one whose user password is
/// empty opens whatever it's given.
#[test]
fn a_locked_file_is_told_alike_by_both_engines() {
    let plain = form();
    for (name, state) in rc4_aes_128_and_aes_256(&plain) {
        for bytes in encrypted(&plain, &state, |_| {}).map(Arc::<[u8]>::from) {
            for engine in RenderEngine::ALL {
                for password in [None, Some("wrong")] {
                    let what = format!("{engine}: {name} with {password:?}");
                    let open = EngineDoc::open_segments(engine, vec![bytes.clone()], password);
                    let err = open.err().unwrap_or_else(|| panic!("{what} opened"));
                    assert!(is_locked(&err) && !is_refused(&err), "{what}: {err:#}");
                }
                for password in [USER, OWNER] {
                    opened(engine, &bytes, Some(password));
                }
            }
        }
    }
    let needs_none = TestEncryption::new(CipherKind::Aes256, "", OWNER);
    for bytes in encrypted(&plain, &needs_none, |_| {}).map(Arc::<[u8]>::from) {
        for engine in RenderEngine::ALL {
            for password in [None, Some(OWNER), Some("wrong")] {
                opened(engine, &bytes, password);
            }
        }
    }
}

/// A file no engine reads, and one whose security handler neither has, are
/// refused by both, whatever the password; a page past the last fails its
/// draw alone, and isn't the file's refusal.
#[test]
fn a_refused_file_is_told_alike_by_both_engines() {
    let plain = form();
    let state = TestEncryption::new(CipherKind::Aes128, USER, OWNER);
    let [handler, _] = encrypted(&plain, &state, |dict| {
        dict.set("Filter", Object::name("NoSuch.Handler"));
    });
    let files: [(&str, Arc<[u8]>); 3] = [
        ("empty", Arc::from([])),
        ("not a PDF", b"this is no PDF".as_slice().into()),
        ("another handler's", handler.into()),
    ];
    for engine in RenderEngine::ALL {
        for (name, bytes) in &files {
            for password in [None, Some(USER)] {
                let what = format!("{engine}: {name} with {password:?}");
                let open = EngineDoc::open_segments(engine, vec![bytes.clone()], password);
                let err = open.err().unwrap_or_else(|| panic!("{what} opened"));
                assert!(is_refused(&err) && !is_locked(&err), "{what}: {err:#}");
            }
        }
        let doc = opened(engine, &annotated(), None);
        let job = Job::Page {
            width: 100,
            rotation: Rotation::R0,
        };
        let draw = |page| {
            let page = PageIndex(page);
            doc.draw(page, LETTER, job, PixelFormat::Rgba, Draw::ALL)
        };
        let err = draw(1).err().expect("drew a page that isn't there");
        assert!(!is_refused(&err) && !is_locked(&err), "{engine}: {err:#}");
        draw(0).unwrap();
    }
}
