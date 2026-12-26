//! M18 slices 1 and 13's guard:
//! 1. `lopdf` is gone from every `.rs` file in `crates/` (including inside
//!    `sheaf_doc::pdf`).
//! 2. Every crate in the workspace reaches the `pdf-*` family crates through
//!    `sheaf_doc::pdf` (`crates/sheaf-doc/src/pdf/`). No `.rs` file outside
//!    that door may name `pdf_tokenizer`, `pdf_objects`, `pdf_filters`,
//!    `pdf_crypt`, `pdf_structure`, `pdf_content_streams`, `pdf_fonts`,
//!    `pdf_gfx`, `pdf_annots` (M18 slice 24), `pdf_forms` (M10 slice 6),
//!    `pdf_semantics` (M18 slice 21), `pdfs`, `pdf_raster`, `pdf_images`
//!    (M18 slice 25) or `pdf_raster_oracle` (M18 slice 28) in a `use`, path
//!    or macro body.
//!
//! `pdfs` is also a word, the plural a PDF editor's code gives a local
//! or a field. So it's a hit only where it's the crate: in a `use` or an
//! `extern crate`, or leading a path of two or more segments
//! (`pdfs::Pdf`), in code or in a macro's body. A `pdfs` alone is a
//! value.

use std::path::{Path, PathBuf};

use proc_macro2::{Spacing, TokenStream, TokenTree};
use syn::visit::{self, Visit};
use syn::{Ident, UseTree};

const DOOR_FILE: &str = "sheaf-doc/src/pdf.rs";
const DOOR_DIR: &str = "sheaf-doc/src/pdf/";

const GONE: &[&str] = &["lopdf"];

const DOOR_ONLY: &[&str] = &[
    "pdf_tokenizer",
    "pdf_objects",
    "pdf_filters",
    "pdf_crypt",
    "pdf_structure",
    "pdf_content_streams",
    "pdf_fonts",
    "pdf_gfx",
    "pdf_annots",
    "pdf_forms",
    "pdf_semantics",
    "pdfs",
    "pdf_raster",
    "pdf_images",
    "pdf_raster_oracle",
];

#[test]
fn only_the_door_names_the_pdf_layer_crates() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("crates/ parent");
    let mut files = Vec::new();
    rust_files(crates, crates, &mut files);
    assert!(files.len() > 200, "walked the workspace's crates");

    let mut hits = Vec::new();
    for rel in files {
        let shown = shown(&rel);
        let in_door = shown == DOOR_FILE || shown.starts_with(DOOR_DIR);
        let full = crates.join(&rel);
        let src = std::fs::read_to_string(&full).unwrap_or_else(|e| panic!("{shown}: {e}"));
        let file = syn::parse_file(&src).unwrap_or_else(|e| panic!("{shown}: {e}"));
        let banned: &[&str] = if in_door { GONE } else { ALL_BANNED };
        let mut scan = Scan::new(banned);
        scan.visit_file(&file);
        for (line, name) in scan.lines {
            hits.push(format!("crates/{shown}:{line} ({name})"));
        }
    }
    assert!(
        hits.is_empty(),
        "lopdf is retired, and files outside sheaf_doc::pdf must reach PDF-layer crates \
         through `sheaf_doc::pdf` (or `crate::pdf` in sheaf-doc):\n{}",
        hits.join("\n")
    );
}

const ALL_BANNED: &[&str] = &[
    "lopdf",
    "pdf_tokenizer",
    "pdf_objects",
    "pdf_filters",
    "pdf_crypt",
    "pdf_structure",
    "pdf_content_streams",
    "pdf_fonts",
    "pdf_gfx",
    "pdf_annots",
    "pdf_forms",
    "pdf_semantics",
    "pdfs",
    "pdf_raster",
    "pdf_images",
    "pdf_raster_oracle",
];

/// Of the banned names, the ones that are words too: a hit only as a
/// crate is named (the file's doc), not as an identifier alone.
const WORDS: &[&str] = &["pdfs"];

#[test]
fn a_probe_catches_uses_paths_and_macros_but_not_strings() {
    let src = r#"
use lopdf::Object;
use crate::pdf::Dictionary;
fn f() -> pdf_structure::Result<()> {
    let _s = "lopdf::Object and pdf_objects::Dict in a string are fine";
    let _d = pdf_objects::dict! { "K" => 1 };
    Ok(())
}
"#;
    let file = syn::parse_file(src).unwrap();
    let mut scan = Scan::new(ALL_BANNED);
    scan.visit_file(&file);
    let lines: Vec<usize> = scan.lines.into_iter().map(|(l, _)| l).collect();
    assert_eq!(lines, [2, 4, 6]);
    assert_eq!(DOOR_ONLY.len() + GONE.len(), ALL_BANNED.len());
}

#[test]
fn a_probe_takes_pdfs_for_the_crate_only_where_it_names_one() {
    let src = r#"
use pdfs::Pdf;
use pdfs as family;
extern crate pdfs;
use crate::library::pdfs;
fn f(pdfs: Vec<Vec<u8>>, held: Held) -> usize {
    let n = match list() {
        Ok(pdfs) => pdfs,
        Err(_) => return held.pdfs.len(),
    };
    log::info!("{} files", pdfs.len());
    let _first = vec![pdfs];
    let _doc = pdfs::Pdf::open(n);
    let _made = make!(pdfs::raster::Limits::DEFAULT);
    let _kept = ::pdfs::BackendError::Locked;
    let pdf_objects = 1;
    pdf_objects
}
"#;
    let file = syn::parse_file(src).unwrap();
    let mut scan = Scan::new(ALL_BANNED);
    scan.visit_file(&file);
    let hits: Vec<(usize, &str)> = scan.lines.into_iter().collect();
    // The crate, each way it's named; a module of sheaf's own with the
    // name, in a `use`, counts (the scan can't tell it from a re-export
    // of the crate). Not the parameter, the binding and its use, the
    // field, or the value in a macro. A name that isn't a word is a hit
    // alone, as it always was.
    assert_eq!(
        hits,
        [
            (2, "pdfs"),
            (3, "pdfs"),
            (4, "pdfs"),
            (5, "pdfs"),
            (13, "pdfs"),
            (14, "pdfs"),
            (15, "pdfs"),
            (17, "pdf_objects"),
        ]
    );
    assert!(WORDS.iter().all(|word| DOOR_ONLY.contains(word)));
}

fn rust_files(root: &Path, dir: &Path, out: &mut Vec<PathBuf>) {
    let mut entries: Vec<_> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    entries.sort();
    for path in entries {
        if path.is_dir() {
            if path.file_name().is_some_and(|n| n == "target") {
                continue;
            }
            rust_files(root, &path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path.strip_prefix(root).unwrap().to_path_buf());
        }
    }
}

fn shown(path: &Path) -> String {
    let parts: Vec<_> = path.iter().map(|c| c.to_string_lossy()).collect();
    parts.join("/")
}

struct Scan<'b> {
    banned: &'b [&'static str],
    lines: std::collections::BTreeSet<(usize, &'static str)>,
}

impl<'b> Scan<'b> {
    fn new(banned: &'b [&'static str]) -> Self {
        Self {
            banned,
            lines: std::collections::BTreeSet::new(),
        }
    }

    /// `ident` where a crate is named: a hit if it's banned.
    fn check(&mut self, ident: &Ident) {
        self.check_as(ident, true);
    }

    /// `ident`, a hit if it's banned; one of [`WORDS`] only where
    /// `names_a_crate` (a `use`, an `extern crate`, or more of a path
    /// after it).
    fn check_as(&mut self, ident: &Ident, names_a_crate: bool) {
        for &banned in self.banned {
            if ident == banned && (names_a_crate || !WORDS.contains(&banned)) {
                self.lines.insert((ident.span().start().line, banned));
            }
        }
    }

    fn tokens(&mut self, stream: TokenStream) {
        let mut tokens = stream.into_iter().peekable();
        while let Some(tt) = tokens.next() {
            match tt {
                TokenTree::Ident(i) => {
                    // More of a path after it: `::`, its first colon
                    // joined to its second.
                    let leads = matches!(
                        tokens.peek(),
                        Some(TokenTree::Punct(p))
                            if p.as_char() == ':' && p.spacing() == Spacing::Joint
                    );
                    self.check_as(&i, leads);
                }
                TokenTree::Group(g) => self.tokens(g.stream()),
                _ => {}
            }
        }
    }
}

impl<'ast> Visit<'ast> for Scan<'_> {
    fn visit_path(&mut self, p: &'ast syn::Path) {
        if let Some(first) = p.segments.first() {
            self.check_as(&first.ident, p.segments.len() > 1);
        }
        visit::visit_path(self, p);
    }

    fn visit_use_tree(&mut self, tree: &'ast UseTree) {
        match tree {
            UseTree::Path(p) => self.check(&p.ident),
            UseTree::Name(n) => self.check(&n.ident),
            UseTree::Rename(r) => self.check(&r.ident),
            _ => {}
        }
        visit::visit_use_tree(self, tree);
    }

    fn visit_item_extern_crate(&mut self, item: &'ast syn::ItemExternCrate) {
        self.check(&item.ident);
        visit::visit_item_extern_crate(self, item);
    }

    fn visit_macro(&mut self, m: &'ast syn::Macro) {
        self.tokens(m.tokens.clone());
        visit::visit_macro(self, m);
    }
}
