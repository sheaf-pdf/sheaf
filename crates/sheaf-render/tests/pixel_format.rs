//! Rasters come back in the byte order they're asked for: a red page is
//! B=0,G=0,R=255 as BGRA and R=255,G=0,B=0 as RGBA. And what a render
//! holds, byte for byte, where a draw is at its edges: a stamp's clear
//! pixels; a tile of a page 40,000 pixels wide; a tile 20,000 wide; and a
//! whole page of more than 2^26 pixels. Those sizes are far past what the
//! view asks, but an export at a high resolution or a zoomed-in tile asks
//! them, and PDFium draws them: whatever stands in front of it must too.
//! The PDF family's adapter draws 33,177,600 pixels in a call, so sheaf
//! draws a larger picture in parts, and those are held byte for byte too,
//! where they join among the rest; nothing is refused for a long side
//! alone (a tile 70,000 wide, a page under a point wide at the width of
//! the view's preview), and past the 2 GiB PDFium makes a bitmap of, it's
//! refused before anything's drawn. A tile that overhangs its page is
//! white past the edge, with widgets and without (M18 slice 25).
//!
//! Needs libpdfium (`scripts/fetch-pdfium.sh`), like the app itself.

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
    let size = engine.page_size(PageIndex(0)).unwrap();
    let stamp = engine.render_transparent(PageIndex(0), size, 20).unwrap();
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
    let size = engine.page_size(PageIndex(0)).unwrap();
    let stamp = engine.render_transparent(PageIndex(0), size, 20).unwrap();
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
fn a_tile_70000_pixels_wide_draws() {
    let job = Job::Tile {
        page_width: 70_000,
        page_height: 70_000,
        x: 0,
        y: 35_000,
        w: 70_000,
        h: 4,
        rotation: Rotation::R0,
    };
    draws_of_halves(job, (70_000, 4), &red_then_blue(35_000));
}

#[test]
fn a_page_under_a_point_wide_draws_whole_however_high_it_comes_out() {
    // A page 0.4 by 612 points. A whole page is sized by its width, and
    // a width under a point scales as a point, so it comes out `width`
    // times 612 high.
    let narrow = page_of(0.4.into(), 612.into(), b"1 0 0 rg 0 0 1 612 re f");
    let engine = PdfiumEngine::open_bytes(narrow.into(), None).unwrap();
    let size = engine.page_size(PageIndex(0)).unwrap();
    assert!(
        (size.width - 0.4).abs() < 1e-6 && size.height == 612.0,
        "{size:?}"
    );
    let whole = |width, rotation| Job::Page { width, rotation };
    for draw in EVERY_DRAW {
        let render = |job| {
            (engine.render_with(PageIndex(0), job, PixelFormat::Bgra, draw))
                .unwrap_or_else(|e| panic!("{job:?} with {draw:?}: {e:#}"))
        };
        // The view's preview is 320 wide, so 195,840 high: 62,668,800
        // pixels, drawn in two parts, red to the last row of each.
        for (width, height) in [(100, 61_200), (320, 195_840)] {
            let page = render(whole(width, Rotation::R0));
            let red = [0, 0, 255, 255].repeat(width as usize);
            assert_rows(&page, (width, height), &red, &format!("{width}, {draw:?}"));
        }
        // Turned a quarter the page is 612 wide, and 320 of it one high.
        let page = render(whole(320, Rotation::R90));
        assert_eq!((page.width, page.height), (320, 1), "turned, {draw:?}");
    }
    // A stamp's picture is sized the same way.
    let stamp = engine.render_transparent(PageIndex(0), size, 320).unwrap();
    let red = [255, 0, 0, 255].repeat(320);
    assert_rows(&stamp, (320, 195_840), &red, "a stamp's picture");
}

/// A picture drawn in parts is the picture its tiles make, each drawn
/// alone: slanted lines, a clip and a curve across where the parts join,
/// over a page 6,000 pixels square, two parts. A slanted edge's pixels are
/// a few steps of 255 off (3 at most), as PDFium rounds where a tile
/// starts; a part a pixel out of place would be 255 off.
#[test]
fn a_picture_drawn_in_parts_is_its_tiles() {
    let content = b"q 1 0 0 rg 3 w 0 0 m 100 93 l S 0 100 m 97 0 l S \
        10 40 m 30 120 70 -20 90 60 c S Q \
        q 20 10 50 70 re W n 0 0.5 0 rg 5 3 88 55 re f Q";
    let engine = PdfiumEngine::open_bytes(page_drawing(content).into(), None).unwrap();
    const SIDE: u32 = 6_000;
    for rotation in [Rotation::R0, Rotation::R90] {
        let job = Job::Page {
            width: SIDE,
            rotation,
        };
        let whole = engine.render(PageIndex(0), job, PixelFormat::Bgra).unwrap();
        assert_eq!((whole.width, whole.height), (SIDE, SIDE));
        let stride = SIDE as usize * 4;
        for y in (0..SIDE).step_by(1_000) {
            let job = Job::Tile {
                page_width: SIDE,
                page_height: SIDE,
                x: 0,
                y,
                w: SIDE,
                h: 1_000,
                rotation,
            };
            let tile = engine.render(PageIndex(0), job, PixelFormat::Bgra).unwrap();
            let rows = &whole.data[y as usize * stride..][..1_000 * stride];
            let off = (tile.data.iter().zip(rows)).map(|(a, b)| a.abs_diff(*b));
            let most = off.max().unwrap();
            assert!(most <= 3, "{rotation:?}, the rows from {y}: {most} off");
        }
    }
}

/// Past what PDFium makes a bitmap of, a picture is refused, however it's
/// shaped, before a byte of it is held.
#[test]
fn a_picture_past_2_gib_is_refused() {
    let engine = PdfiumEngine::open_bytes(halves().into(), None).unwrap();
    for (w, h) in [(23_171, 23_171), (u32::MAX, 1), (u32::MAX, u32::MAX)] {
        let job = Job::Tile {
            page_width: w,
            page_height: h,
            x: 0,
            y: 0,
            w,
            h,
            rotation: Rotation::R0,
        };
        let Err(e) = engine.render(PageIndex(0), job, PixelFormat::Bgra) else {
            panic!("{w} by {h} drew");
        };
        assert!(e.to_string().contains("larger picture"), "{e:#}");
    }
}
