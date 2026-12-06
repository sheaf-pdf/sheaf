//! One PDFium build: the build whose API pdfium-render binds (its
//! `pdfium_*` feature, which pdfs names, the PDF family's crate sheaf binds
//! PDFium through, at the pin in Cargo.lock), the build
//! `scripts/fetch-pdfium.sh` fetches by default, and the build of the
//! library it fetched into `vendor/pdfium/<os>-<arch>/` (`BUILD=` in the
//! `VERSION` it keeps there) are one number. A move of the build is a move
//! of the family's pin and an edit of the script; this test names none.
//!
//! The library is bound as sheaf binds it, by sheaf-render's one binding
//! ([`sheaf_render::pdfium::backend`]), which in a test run takes the
//! library named here: `$PDFIUM_LIB_DIR`'s where it's set, and otherwise
//! the first on its search, the fetched one, none being in a place
//! searched before it: beside the test's binary, or under `vendor/` in
//! the test's working folder (checked here; `tests/library_search.rs`
//! holds the order). The binding refuses a library that lacks a function
//! of its API, so on every system CI runs this on, passing is also the
//! proof that the fetched library binds.
//!
//! With `$PDFIUM_LIB_DIR` set (as sheaf-render reads it,
//! [`sheaf_render::pdfium::lib_dir`]), a library chosen on purpose, the
//! library there is bound and the binding and the script are held alone.

use std::path::{Path, PathBuf};

use sheaf_doc::pdf::render::pdfium::pdfium_render::prelude::version::PdfiumApiVersion;
use sheaf_doc::pdf::render::pdfium::pdfium_render::prelude::*;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// `vendor/pdfium/<os>-<arch>`: where the script fetches the library to,
/// under the source's root, and what sheaf-render's search looks for
/// under the working folder before that.
fn vendored() -> PathBuf {
    PathBuf::from(format!(
        "vendor/pdfium/{}-{}",
        std::env::consts::OS,
        std::env::consts::ARCH
    ))
}

/// `default_build=<n>` in the script.
fn script_build() -> u32 {
    let path = root().join("scripts/fetch-pdfium.sh");
    let script = std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("reading {}: {e}", path.display()));
    let line = script
        .lines()
        .find_map(|l| l.trim().strip_prefix("default_build="))
        .unwrap_or_else(|| panic!("{} has no default_build= line", path.display()));
    line.trim()
        .parse()
        .unwrap_or_else(|e| panic!("{}: default_build={line}: {e}", path.display()))
}

/// `BUILD=<n>` in `<dir>/VERSION`.
fn fetched_build(dir: &Path) -> u32 {
    let path = dir.join("VERSION");
    let version = std::fs::read_to_string(&path).unwrap_or_else(|e| {
        panic!(
            "reading {}: {e}; an older scripts/fetch-pdfium.sh kept none: run it again",
            path.display()
        )
    });
    let line = version
        .lines()
        .find_map(|l| l.trim().strip_prefix("BUILD="))
        .unwrap_or_else(|| panic!("{} has no BUILD= line: {version:?}", path.display()));
    line.trim()
        .parse()
        .unwrap_or_else(|e| panic!("{}: BUILD={line}: {e}", path.display()))
}

/// The build of the API the binding was compiled for, from its variant's
/// name (`V<n>`).
fn binding_build(version: PdfiumApiVersion) -> u32 {
    let name = format!("{version:?}");
    name.strip_prefix('V')
        .and_then(|n| n.parse().ok())
        .unwrap_or_else(|| panic!("pdfium-render binds {name}, which names no released build"))
}

#[test]
fn the_binding_the_script_and_the_fetched_library_are_one_build() {
    let script = script_build();
    let (dir, chosen) = match sheaf_render::pdfium::lib_dir() {
        Some(dir) => (dir, true),
        None => (root().join(vendored()), false),
    };
    let fetched = (!chosen).then(|| fetched_build(&dir));

    let lib = Pdfium::pdfium_platform_library_name_at_path(&dir);
    assert!(
        lib.symlink_metadata().is_ok(),
        "{} isn't there: run scripts/fetch-pdfium.sh",
        lib.display()
    );
    if !chosen {
        // The search's places before the fetched library: the binary's
        // `lib/` and its folder, then `vendor/` under the working folder
        // (a test's is its crate's), each of which a test run leaves
        // empty. Run from the source's root, the last is the fetched
        // library's own folder.
        let exe = std::env::current_exe().expect("this binary's path");
        let beside = exe.parent().expect("its folder");
        let mut places = vec![beside.join("lib"), beside.to_path_buf()];
        let here = std::env::current_dir()
            .expect("the working folder")
            .join(vendored());
        let fetched_into = dir.canonicalize().expect("the fetched library's folder");
        if here.canonicalize().ok() != Some(fetched_into) {
            places.push(here);
        }
        for before in places {
            let there = Pdfium::pdfium_platform_library_name_at_path(&before);
            assert!(
                there.symlink_metadata().is_err(),
                "{} would be bound before {}",
                there.display(),
                lib.display()
            );
        }
    }
    let backend = sheaf_render::pdfium::backend().unwrap_or_else(|e| {
        let said = fetched.map_or_else(
            || "a library chosen by $PDFIUM_LIB_DIR".to_owned(),
            |n| format!("chromium/{n} by its VERSION"),
        );
        panic!(
            "{e:#} ({} is {said}): a library that doesn't bind isn't the build pdfium-render \
             binds (the feature pdfs names); scripts/fetch-pdfium.sh fetches chromium/{script}",
            lib.display()
        )
    });
    let binding = binding_build(backend.pdfium().bindings().version());

    assert_eq!(
        binding, script,
        "pdfium-render binds chromium/{binding}'s API (the feature pdfs names, at the PDF \
         family's pin in Cargo.lock), and scripts/fetch-pdfium.sh fetches chromium/{script}: \
         move the two together"
    );
    if let Some(fetched) = fetched {
        assert_eq!(
            fetched,
            binding,
            "{} is chromium/{fetched} by its VERSION, and pdfium-render binds \
             chromium/{binding} (the feature pdfs names): run scripts/fetch-pdfium.sh",
            dir.display()
        );
    }
}
