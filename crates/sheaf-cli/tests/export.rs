//! `sheaf-cli export` end to end, through the binary.
//!
//! Needs libpdfium (`scripts/fetch-pdfium.sh`), like the app itself.

use std::path::{Path, PathBuf};
use std::process::Command;

use sheaf_doc::pdf::{Document as Pdf, Object, Stream, dictionary};

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("sheaf-cli-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// A letter-size PDF whose pages say "Page 1", "Page 2", ….
fn pages_pdf(dir: &Path, n: usize) -> PathBuf {
    let mut pdf = Pdf::with_version("1.5");
    let pages_id = pdf.new_object_id();
    let font = pdf.add_object(dictionary! {
        "Type" => Object::name("Font"),
        "Subtype" => Object::name("Type1"),
        "BaseFont" => Object::name("Helvetica"),
    });
    let kids: Vec<Object> = (1..=n)
        .map(|i| {
            let content = pdf.add_object(Stream::new(
                dictionary! {},
                format!("BT /F1 24 Tf 72 700 Td (Page {i}) Tj ET").into_bytes(),
            ));
            pdf.add_object(dictionary! {
                "Type" => Object::name("Page"), "Parent" => pages_id, "Contents" => content,
                "MediaBox" => vec![0.into(), 0.into(), 612.into(), 792.into()],
                "Resources" => dictionary! { "Font" => dictionary! { "F1" => font } },
            })
            .into()
        })
        .collect();
    pdf.objects.insert(
        pages_id,
        dictionary! { "Type" => Object::name("Pages"), "Kids" => kids, "Count" => n as i64 }.into(),
    );
    let catalog =
        pdf.add_object(dictionary! { "Type" => Object::name("Catalog"), "Pages" => pages_id });
    pdf.trailer.set("Root", catalog);
    let path = dir.join("doc.pdf");
    pdf.save(&path).unwrap();
    path
}

fn sheaf(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_sheaf-cli"))
        .args(args)
        .output()
        .unwrap()
}

#[test]
fn exports_chosen_pages_as_png() {
    let dir = scratch("png");
    let pdf = pages_pdf(&dir, 3);
    let out = dir.join("out");
    let run = sheaf(&[
        "export",
        pdf.to_str().unwrap(),
        "-o",
        out.to_str().unwrap(),
        "--pages",
        "2-",
        "--dpi",
        "72",
        "-q",
    ]);
    assert!(
        run.status.success(),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
    let listed: Vec<String> = String::from_utf8(run.stdout)
        .unwrap()
        .lines()
        .map(String::from)
        .collect();
    assert_eq!(
        listed,
        vec![
            out.join("doc_Page_1.png").display().to_string(),
            out.join("doc_Page_2.png").display().to_string(),
        ]
    );
    let im = image_size(&out.join("doc_Page_1.png"));
    assert_eq!(im, (612, 792));
    // A second run refuses to overwrite without --force.
    let again = sheaf(&["export", pdf.to_str().unwrap(), "-o", out.to_str().unwrap()]);
    assert_eq!(again.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&again.stderr).contains("--force"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn exports_text_to_a_named_file() {
    let dir = scratch("text");
    let pdf = pages_pdf(&dir, 2);
    let out = dir.join("words.txt");
    let run = sheaf(&[
        "export",
        pdf.to_str().unwrap(),
        "-f",
        "txt",
        "-o",
        out.to_str().unwrap(),
    ]);
    assert!(
        run.status.success(),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
    assert_eq!(
        std::fs::read_to_string(&out).unwrap(),
        "Page 1\n\u{c}\nPage 2\n"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn bad_arguments_fail_with_2() {
    assert_eq!(sheaf(&["export"]).status.code(), Some(2));
    assert_eq!(sheaf(&["frobnicate"]).status.code(), Some(2));
    let dir = scratch("range");
    let pdf = pages_pdf(&dir, 2);
    let run = sheaf(&["export", pdf.to_str().unwrap(), "--pages", "5"]);
    assert_eq!(run.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&run.stderr).contains("out of range"));
    let _ = std::fs::remove_dir_all(&dir);
}

/// `--renderer` draws the pages in the engine it names, at the same size:
/// PDFium unless it says, whose pictures the flag's own `pdfium` gives
/// again, and the pure-Rust engine's its own (Helvetica isn't embedded, so
/// each engine has its own outlines for it). One that isn't an engine is a
/// usage error, and nothing is written.
#[test]
fn the_renderer_flag_names_the_engine() {
    let dir = scratch("renderer");
    let pdf = pages_pdf(&dir, 2);
    let export = |out: &str, flag: &[&str]| {
        let out = dir.join(out);
        let mut args = vec!["export", pdf.to_str().unwrap(), "-o", out.to_str().unwrap()];
        args.extend(["--dpi", "72", "-q"]);
        args.extend(flag);
        let run = sheaf(&args);
        let said = String::from_utf8_lossy(&run.stderr).into_owned();
        (run.status.code(), said, out)
    };
    let drawn = |out: &str, flag: &[&str]| {
        let (status, said, out) = export(out, flag);
        assert_eq!(status, Some(0), "{said}");
        [1, 2].map(|n| {
            let png = image::open(out.join(format!("doc_Page_{n}.png"))).unwrap();
            let png = png.to_rgb8();
            assert_eq!(png.dimensions(), (612, 792));
            assert!(png.pixels().any(|px| px.0 != [255; 3]), "page {n} is inked");
            png
        })
    };
    let default = drawn("default", &[]);
    assert!(default == drawn("pdfium", &["--renderer", "pdfium"]));
    assert!(default != drawn("rust", &["--renderer", "rust"]));
    let (status, said, out) = export("nope", &["--renderer", "nope"]);
    assert_eq!(status, Some(2), "{said}");
    assert!(
        said.contains("\"nope\" isn't an engine: pdfium or rust"),
        "{said}"
    );
    assert!(!out.exists());
    let _ = std::fs::remove_dir_all(&dir);
}

/// Another tool's comment whose appearance has states and none named
/// exports as the page view shows it, drawn through the print flatten:
/// its `/V`'s state, else its `/Off`, else nothing, never its first
/// (sheaf-render's `the_page_view_shows_a_comment_s_value_s_state_or_its_off`
/// pins what PDFium shows of the same file).
#[test]
fn a_comment_with_states_exports_as_the_page_view_shows_it() {
    let dir = scratch("stated");
    let (bytes, shows) = sheaf_doc::forms::fixture::stated_squares();
    let pdf = dir.join("stated.pdf");
    std::fs::write(&pdf, bytes).unwrap();
    let out = dir.join("out");
    let (p, o) = (pdf.to_str().unwrap(), out.to_str().unwrap());
    let run = sheaf(&["export", p, "-o", o, "--dpi", "72", "-q"]);
    assert!(
        run.status.success(),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
    let png = image::open(out.join("stated_Page_1.png"))
        .unwrap()
        .to_rgb8();
    assert_eq!(png.dimensions(), (612, 792));
    for (i, stated) in shows.into_iter().enumerate() {
        let [x0, y0, x1, y1] = stated.rect;
        let (x, y) = ((x0 + x1) / 2.0, 792.0 - (y0 + y1) / 2.0);
        let drawn = png.get_pixel(x as u32, y as u32).0;
        assert_eq!(drawn, stated.shows.unwrap_or([255; 3]), "row {i}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// PNG width and height from the IHDR chunk.
fn image_size(path: &Path) -> (u32, u32) {
    let b = std::fs::read(path).unwrap();
    assert_eq!(&b[1..4], b"PNG");
    let be = |o: usize| u32::from_be_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]]);
    (be(16), be(20))
}
