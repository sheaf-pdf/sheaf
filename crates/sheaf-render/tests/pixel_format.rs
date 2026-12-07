//! Rasters come back in the byte order they're asked for: a red page is
//! B=0,G=0,R=255 as BGRA and R=255,G=0,B=0 as RGBA. And what a render
//! holds, byte for byte, where a draw is at its edges: a stamp's clear
//! pixels; a tile of a page 40,000 pixels wide; a tile 20,000 wide; and a
//! whole page of more than 2^26 pixels. Those sizes are far past what the
//! view asks, but an export at a high resolution or a zoomed-in tile asks
//! them, and PDFium draws them: whatever stands in front of it must too.
//! Past them, what the PDF family's adapter holds sheaf to (M18 slice 25):
//! a tile that overhangs its page is white past the edge, with widgets
//! and without, and a side past 65,535 pixels is refused by the family's
//! limit, where PDFium drew it before: a tile that wide, and a whole page
//! under a point wide at the width of the view's preview.
//!
//! Needs libpdfium (`scripts/fetch-pdfium.sh`), like the app itself.

use sheaf_doc::pdf::render::BackendError;
use sheaf_doc::pdf::render::raster::{Error as RasterError, LimitKind};
use sheaf_doc::pdf::{Document as Pdf, Object, Stream, dictionary};
use sheaf_edit::Rotation;
use sheaf_image::raster::{PixelFormat, Raster};
use sheaf_render::PageIndex;
use sheaf_render::pdfium::PdfiumEngine;
use sheaf_render::{Draw, Job};

fn red_page() -> Vec<u8> {
    page_drawing(b"1 0 0 rg 0 0 100 100 re f")
}

/// A page 100 pt square whose content is `content`.
fn page_drawing(content: &[u8]) -> Vec<u8> {
    page_of(100.into(), 100.into(), content)
}

/// A page `width` by `height` points whose content is `content`.
fn page_of(width: Object, height: Object, content: &[u8]) -> Vec<u8> {
    let mut pdf = Pdf::with_version("1.5");
    let pages_id = pdf.new_object_id();
    let content = pdf.add_object(Stream::new(dictionary! {}, content.to_vec()));
    let page = pdf.add_object(dictionary! {
        "Type" => Object::name("Page"), "Parent" => pages_id, "Contents" => content,
        "MediaBox" => vec![0.into(), 0.into(), width, height],
    });
    pdf.objects.insert(
        pages_id,
        dictionary! {
            "Type" => Object::name("Pages"), "Kids" => vec![page.into()], "Count" => 1,
        }
        .into(),
    );
    let catalog =
        pdf.add_object(dictionary! { "Type" => Object::name("Catalog"), "Pages" => pages_id });
    pdf.trailer.set("Root", catalog);
    let mut bytes = Vec::new();
    pdf.save_to(&mut bytes).unwrap();
    bytes
}

#[test]
fn bgra_and_rgba_are_what_they_say() {
    let engine = PdfiumEngine::open_bytes(red_page().into(), None).unwrap();
    let page = Job::Page {
        width: 20,
        rotation: Rotation::R0,
    };
    let tile = Job::Tile {
        page_width: 20,
        page_height: 20,
        x: 5,
        y: 5,
        w: 4,
        h: 4,
        rotation: Rotation::R0,
    };
    for job in [page, tile] {
        let bgra = engine.render(PageIndex(0), job, PixelFormat::Bgra).unwrap();
        assert_eq!(&bgra.data[..4], &[0, 0, 255, 255], "{job:?} as BGRA");
        let rgba = engine.render(PageIndex(0), job, PixelFormat::Rgba).unwrap();
        assert_eq!(&rgba.data[..4], &[255, 0, 0, 255], "{job:?} as RGBA");
    }
}

#[test]
fn a_transparent_render_is_rgba_and_clear_where_nothing_is_drawn() {
    // Red in the page's lower left quarter, nothing elsewhere.
    let bytes = page_drawing(b"1 0 0 rg 0 0 50 50 re f");
    let engine = PdfiumEngine::open_bytes(bytes.into(), None).unwrap();
    let stamp = engine.render_transparent(PageIndex(0), 20).unwrap();
    assert_eq!((stamp.width, stamp.height), (20, 20));
    assert_eq!(stamp.format, PixelFormat::Rgba);
    let at = |x: usize, y: usize| {
        let i = (y * 20 + x) * 4;
        [
            stamp.data[i],
            stamp.data[i + 1],
            stamp.data[i + 2],
            stamp.data[i + 3],
        ]
    };
    assert_eq!(at(4, 15), [255, 0, 0, 255], "inside the red, as RGBA");
    assert_eq!(at(15, 4)[3], 0, "outside it, clear");
    assert_eq!(at(4, 4)[3], 0);
    assert_eq!(at(15, 15)[3], 0);

    // The page view's render of the same page is white there, and opaque.
    let page = Job::Page {
        width: 20,
        rotation: Rotation::R0,
    };
    let view = engine
        .render(PageIndex(0), page, PixelFormat::Rgba)
        .unwrap();
    assert_eq!(&view.data[(4 * 20 + 15) * 4..][..4], &[255, 255, 255, 255]);
}

/// What a transparent render holds where nothing is drawn, RGBA.
const CLEAR: [u8; 4] = [255, 255, 255, 0];

#[test]
fn a_transparent_render_holds_these_bytes_where_nothing_is_drawn() {
    // Red in the page's lower left quarter, 10 px square at 20 px wide.
    let bytes = page_drawing(b"1 0 0 rg 0 0 50 50 re f");
    let engine = PdfiumEngine::open_bytes(bytes.into(), None).unwrap();
    let stamp = engine.render_transparent(PageIndex(0), 20).unwrap();
    let pixel = |x: usize, y: usize| match x < 10 && y >= 10 {
        true => [255, 0, 0, 255],
        false => CLEAR,
    };
    let expected: Vec<u8> = (0..20)
        .flat_map(|y| (0..20).flat_map(move |x| pixel(x, y)))
        .collect();
    assert_eq!((stamp.width, stamp.height), (20, 20));
    assert_eq!(stamp.data, expected);
}

/// Red where the page is left of its middle and blue right of it: every
/// pixel of a render of it is known where its middle falls between two
/// pixels.
fn halves() -> Vec<u8> {
    page_drawing(b"1 0 0 rg 0 0 50 100 re f 0 0 1 rg 50 0 50 100 re f")
}

/// A row of `n` red pixels then `n` blue, BGRA.
fn red_then_blue(n: usize) -> Vec<u8> {
    [[0, 0, 255, 255].repeat(n), [255, 0, 0, 255].repeat(n)].concat()
}

/// The two ways sheaf-render has PDFium draw a page's content: with its
/// widgets, and placed by a matrix with none.
const DRAWS: [Draw; 2] = [
    Draw::ALL,
    Draw {
        annots: true,
        forms: false,
    },
];

/// Checks `raster` is `width` by `height` and that each of its rows is
/// `row`, naming the first pixel that isn't (printed whole, a raster this
/// size would be hundreds of megabytes).
fn assert_rows(raster: &Raster, (width, height): (u32, u32), row: &[u8], what: &str) {
    assert_eq!((raster.width, raster.height), (width, height), "{what}");
    assert_eq!(raster.data.len(), row.len() * height as usize, "{what}");
    for (y, got) in raster.data.chunks_exact(row.len()).enumerate() {
        if got != row {
            let (got, want) = (got.as_chunks::<4>().0, row.as_chunks::<4>().0);
            let x = (got.iter().zip(want)).position(|(a, b)| a != b).unwrap();
            let (a, b) = (got[x], want[x]);
            panic!("{what}: pixel ({x}, {y}) is {a:?}, not {b:?}");
        }
    }
}

/// Each of [`DRAWS`] of `job` of the [`halves`] page, BGRA, checked by
/// [`assert_rows`].
fn draws_of_halves(job: Job, size: (u32, u32), row: &[u8]) {
    let engine = PdfiumEngine::open_bytes(halves().into(), None).unwrap();
    for draw in DRAWS {
        let raster = (engine.render_with(PageIndex(0), job, PixelFormat::Bgra, draw))
            .unwrap_or_else(|e| panic!("{job:?} with {draw:?}: {e:#}"));
        assert_rows(&raster, size, row, &format!("{job:?} with {draw:?}"));
    }
}

#[test]
fn a_small_tile_of_a_page_40000_pixels_wide_draws() {
    // 64 px square across the page's middle, at 20,000.
    let job = Job::Tile {
        page_width: 40_000,
        page_height: 40_000,
        x: 19_968,
        y: 20_000,
        w: 64,
        h: 64,
        rotation: Rotation::R0,
    };
    draws_of_halves(job, (64, 64), &red_then_blue(32));
}

#[test]
fn a_tile_20000_pixels_wide_draws() {
    let job = Job::Tile {
        page_width: 20_000,
        page_height: 20_000,
        x: 0,
        y: 10_000,
        w: 20_000,
        h: 16,
        rotation: Rotation::R0,
    };
    draws_of_halves(job, (20_000, 16), &red_then_blue(10_000));
}

#[test]
fn a_whole_page_of_more_than_2_to_the_26_pixels_draws() {
    // 8,200 by 8,200 is 67,240,000 pixels, 268,960,000 bytes.
    let job = Job::Page {
        width: 8_200,
        rotation: Rotation::R0,
    };
    draws_of_halves(job, (8_200, 8_200), &red_then_blue(4_100));
}

/// Every [`Draw`] the page view can ask for: with and without others'
/// annotations, with and without the form's widgets.
const EVERY_DRAW: [Draw; 4] = [
    Draw::ALL,
    Draw {
        annots: true,
        forms: false,
    },
    Draw {
        annots: false,
        forms: true,
    },
    Draw {
        annots: false,
        forms: false,
    },
];

#[test]
fn a_tile_past_the_pages_edge_is_white_there_with_widgets_and_without() {
    // The [`halves`] page drawn 100 px square, and a 20 px tile at
    // (90, 90): 10 px square of the page's corner, and 300 px past its
    // right and bottom edges. Its corner is blue turned none or a quarter,
    // red turned a half or three quarters (BGRA).
    let (blue, red) = ([255, 0, 0, 255], [0, 0, 255, 255]);
    let engine = PdfiumEngine::open_bytes(halves().into(), None).unwrap();
    for (rotation, corner) in [
        (Rotation::R0, blue),
        (Rotation::R90, blue),
        (Rotation::R180, red),
        (Rotation::R270, red),
    ] {
        let job = Job::Tile {
            page_width: 100,
            page_height: 100,
            x: 90,
            y: 90,
            w: 20,
            h: 20,
            rotation,
        };
        let expected: Vec<u8> = (0..20)
            .flat_map(|y| {
                (0..20).flat_map(move |x| if x < 10 && y < 10 { corner } else { [255; 4] })
            })
            .collect();
        for draw in EVERY_DRAW {
            let tile = (engine.render_with(PageIndex(0), job, PixelFormat::Bgra, draw))
                .unwrap_or_else(|e| panic!("{job:?} with {draw:?}: {e:#}"));
            assert_eq!((tile.width, tile.height), (20, 20), "{job:?} with {draw:?}");
            assert!(
                tile.data == expected,
                "{job:?} with {draw:?}: not the corner, then white"
            );
        }
    }
}

#[test]
fn a_tile_70000_pixels_wide_is_refused_by_the_familys_limit() {
    // A side past 65,535: pdf-raster holds every engine's bitmap to that,
    // whatever the limits it's given.
    let job = Job::Tile {
        page_width: 70_000,
        page_height: 70_000,
        x: 0,
        y: 35_000,
        w: 70_000,
        h: 4,
        rotation: Rotation::R0,
    };
    let engine = PdfiumEngine::open_bytes(halves().into(), None).unwrap();
    for draw in EVERY_DRAW {
        let Err(e) = engine.render_with(PageIndex(0), job, PixelFormat::Bgra, draw) else {
            panic!("{job:?} with {draw:?} drew");
        };
        assert!(past_a_side(&e), "{job:?} with {draw:?}: {e:#}");
    }
}

/// Whether `e` is the family's refusal of a bitmap's sides.
fn past_a_side(e: &anyhow::Error) -> bool {
    matches!(
        e.downcast_ref::<BackendError>(),
        Some(BackendError::Raster(RasterError::Limit(
            LimitKind::Dimensions
        )))
    )
}

#[test]
fn a_page_under_a_point_wide_is_refused_whole_where_its_height_passes_the_limit() {
    // A page 0.4 by 612 points. A whole page is sized by its width, and
    // a width under a point scales as a point, so it comes out `width`
    // times 612 high: no page past PDF's 14,400 points is needed to ask
    // for a side past 65,535, only a narrow one.
    let narrow = page_of(0.4.into(), 612.into(), b"1 0 0 rg 0 0 1 612 re f");
    let engine = PdfiumEngine::open_bytes(narrow.into(), None).unwrap();
    let size = engine.page_size(PageIndex(0)).unwrap();
    assert!(
        (size.width - 0.4).abs() < 1e-6 && size.height == 612.0,
        "{size:?}"
    );
    let whole = |width, rotation| Job::Page { width, rotation };
    for draw in EVERY_DRAW {
        let render = |job| engine.render_with(PageIndex(0), job, PixelFormat::Bgra, draw);
        // 100 wide is 61,200 high, inside the limit: drawn.
        let page = render(whole(100, Rotation::R0))
            .unwrap_or_else(|e| panic!("100 wide with {draw:?}: {e:#}"));
        assert_eq!((page.width, page.height), (100, 61_200), "{draw:?}");
        // The view's preview is 320 wide, so 195,840 high: refused by the
        // family's limit, where PDFium drew it before.
        let Err(e) = render(whole(320, Rotation::R0)) else {
            panic!("320 wide with {draw:?} drew");
        };
        assert!(past_a_side(&e), "320 wide with {draw:?}: {e:#}");
        // Turned a quarter the page is 612 wide, and 320 of it one high.
        let page = render(whole(320, Rotation::R90))
            .unwrap_or_else(|e| panic!("turned with {draw:?}: {e:#}"));
        assert_eq!((page.width, page.height), (320, 1), "turned, {draw:?}");
    }
    // A stamp's picture is sized the same way.
    let Err(e) = engine.render_transparent(PageIndex(0), 320) else {
        panic!("a stamp's picture 320 wide drew");
    };
    assert!(past_a_side(&e), "{e:#}");
}
