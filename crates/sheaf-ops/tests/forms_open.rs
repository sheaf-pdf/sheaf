//! A form opens into the document model as the app opens it (M10 slice
//! 2): its fields, and their widgets on the pages. A damaged field tree
//! opens with no fields, and the file still opens. PDFium's form type
//! agrees with the class sheaf reads, and is the kind a source reads as it
//! opens (M18 slice 27). A hybrid-reference file opens and
//! saves as its newest revision, a Rewrite of it as a file whose
//! cross-references are a stream alone, packed into object streams.
//!
//! Needs libpdfium (`scripts/fetch-pdfium.sh`), like the app itself.

// A test crate of its own, whose scratch files go in the temp directory
// clippy.toml bans outside tests.
#![allow(clippy::disallowed_methods)]

use std::path::{Path, PathBuf};

use sheaf_doc::forms::FormClass;
use sheaf_doc::forms::fixture::{Form, every_kind, hybrid_reference, hybrid_update, row};
use sheaf_doc::materialize::{How, StrategyKind};
use sheaf_doc::pdf::forms::FormKind;
use sheaf_doc::pdf::{Object, ObjectId, XrefKind, dictionary, literal};
use sheaf_doc::serialize::fixture::object_streams_of;
use sheaf_doc::tx::fixture::rotate;
use sheaf_doc::{Document, Store};
use sheaf_edit::Turn;
use sheaf_render::pdfium::PdfiumEngine;

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("sheaf-forms-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn write(dir: &Path, name: &str, form: &mut Form) -> PathBuf {
    let path = dir.join(name);
    std::fs::write(&path, form.bytes()).unwrap();
    path
}

/// `path` opened as the app opens it.
fn open(path: &Path) -> Document {
    sheaf_doc::open::file(path, None).unwrap().doc
}

/// What `path` says about itself when it opens, read from its source.
fn facts_of(path: &Path) -> sheaf_doc::open::Facts {
    let (info, _) = Store::new().read_file(path, None).unwrap();
    sheaf_doc::open::finish(&info, &sheaf_ops::NoProgress)
}

/// `path`'s kind of form as its source reads it, which is what PDFium
/// says it is.
fn kind_of(path: &Path) -> FormKind {
    let (src, _) = Store::new().read_file(path, None).unwrap();
    let engine = PdfiumEngine::open_bytes(src.bytes().clone(), None).unwrap();
    assert_eq!(src.form_kind(), engine.form_type(), "{}", path.display());
    src.form_kind()
}

/// A field tree that loops: `a`'s kid is `b`, whose kid is `a`.
fn cyclic() -> Form {
    let mut f = Form::new(1);
    f.text("ok", 0, row(0));
    let a = f.pdf.add_object(dictionary! { "T" => literal("a") });
    let b = f
        .pdf
        .add_object(dictionary! { "T" => literal("b"), "Kids" => vec![Object::from(a)] });
    f.dict(a).set("Kids", vec![Object::from(b)]);
    f.dict(a).set("Parent", b);
    f.dict(b).set("Parent", a);
    let mut fields = f.fields();
    fields.push(a);
    f.set_fields(&fields);
    f
}

/// A field that's its own kid and parent.
fn own_parent() -> Form {
    let mut f = Form::new(1);
    let a = f.text("a", 0, row(0));
    f.dict(a).set("Kids", vec![Object::from(a)]);
    f.dict(a).set("Parent", a);
    f
}

/// A field 10,000 parents deep.
fn deep() -> Form {
    let mut f = Form::new(1);
    let mut below = f.text("leaf", 0, row(0));
    for i in 0..10_000 {
        let up = f.pdf.add_object(dictionary! {
            "T" => literal(format!("n{i}")),
            "Kids" => vec![Object::from(below)],
        });
        f.dict(below).set("Parent", up);
        below = up;
    }
    f.set_fields(&[below]);
    f
}

/// A source's kind of form is PDFium's where the file's own rules would
/// say otherwise: an `/XFA` that is `null` or names no object counts, a
/// `/NeedsRendering` behind a reference doesn't, and an `/AcroForm` behind
/// more references than PDFium follows is none.
#[test]
fn a_form_s_kind_is_pdfium_s_on_a_damaged_catalog() {
    let dir = scratch("kind");
    let with = |change: &dyn Fn(&mut Form)| {
        let mut f = every_kind();
        change(&mut f);
        f
    };
    // The form behind `n` references.
    let chained = |f: &mut Form, n: usize| {
        let mut at = f.acroform;
        for _ in 1..n {
            at = f.pdf.add_object(Object::from(at));
        }
        f.dict(f.catalog).set("AcroForm", at);
    };
    for (name, mut form, kind) in [
        (
            "null-xfa.pdf",
            with(&|f| f.dict(f.acroform).set("XFA", Object::null())),
            FormKind::XfaForeground,
        ),
        (
            "dangling-xfa.pdf",
            with(&|f| f.dict(f.acroform).set("XFA", ObjectId::new(9000, 0))),
            FormKind::XfaForeground,
        ),
        (
            "rendering-by-reference.pdf",
            with(&|f| {
                f.xfa();
                let yes = f.pdf.add_object(Object::from(true));
                f.dict(f.catalog).set("NeedsRendering", yes);
            }),
            FormKind::XfaForeground,
        ),
        (
            "rendering-alone.pdf",
            with(&|f| f.dict(f.catalog).set("NeedsRendering", true)),
            FormKind::AcroForm,
        ),
        (
            "two-references.pdf",
            with(&|f| chained(f, 2)),
            FormKind::AcroForm,
        ),
        (
            "three-references.pdf",
            with(&|f| chained(f, 3)),
            FormKind::None,
        ),
        (
            "no-dictionary.pdf",
            with(&|f| f.dict(f.catalog).set("AcroForm", 7)),
            FormKind::None,
        ),
    ] {
        assert_eq!(kind_of(&write(&dir, name, &mut form)), kind, "{name}");
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn forms_open_into_the_model() {
    let dir = scratch("open");
    let path = write(&dir, "every-kind.pdf", &mut every_kind());
    let doc = open(&path);
    let st = doc.state();
    assert_eq!(st.terminals().count(), 9);
    let on_page: Vec<usize> = st
        .order()
        .iter()
        .map(|&p| st.widgets_on(p).count())
        .collect();
    assert_eq!(on_page, [6, 4]);
    let facts = facts_of(&path);
    assert_eq!(facts.form.facts.class, FormClass::AcroForm);
    assert_eq!(kind_of(&path), FormKind::AcroForm);

    // PDFium tells hybrid and XFA-only forms apart as sheaf does.
    let mut hybrid = every_kind();
    hybrid.xfa();
    let mut only = every_kind();
    only.xfa_only();
    let mut none = Form::new(1);
    none.dict(none.catalog).remove(b"AcroForm");
    for (name, form, class, kind) in [
        (
            "hybrid.pdf",
            hybrid,
            FormClass::Hybrid,
            FormKind::XfaForeground,
        ),
        ("xfa-only.pdf", only, FormClass::XfaOnly, FormKind::XfaFull),
        ("none.pdf", none, FormClass::None, FormKind::None),
    ] {
        let path = write(&dir, name, &mut { form });
        let facts = facts_of(&path);
        assert_eq!(facts.form.facts.class, class, "{name}");
        assert_eq!(kind_of(&path), kind, "{name}");
    }

    // A damaged tree: the file opens, with no fields to fill.
    for (name, mut form, why) in [
        ("cyclic.pdf", cyclic(), "its own ancestor"),
        ("own-parent.pdf", own_parent(), "its own ancestor"),
        ("deep.pdf", deep(), "more than 32 deep"),
    ] {
        let path = write(&dir, name, &mut form);
        let doc = open(&path);
        assert_eq!(doc.page_count(), 1, "{name}");
        assert_eq!(doc.state().field_count(), 0, "{name}");
        let widgets = doc.state().annots().filter(|(_, a)| a.widget().is_some());
        assert_eq!(widgets.count(), 0, "{name}");
        let facts = facts_of(&path).form.facts.clone();
        let damaged = facts.damaged.clone().unwrap_or_default();
        assert!(damaged.contains(why), "{name}: {damaged:?}");
        assert!(!facts.is_fillable());
        assert!(facts.to_string().ends_with("so not fillable"), "{facts}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

sheaf_doc::both_ways!(
    a_hybrid_reference_update_opens_and_saves_whole,
    a_hybrid_reference_update_opens_and_saves_whole_appended: hybrid_saves_whole
);

fn hybrid_saves_whole(how: How) {
    // The update's catalog and fields are only in its /XRefStm, and
    // `city` only in the first section's. A save that read either
    // revision alone would drop some of them.
    let dir = scratch(&format!("hybrid-{how:?}"));
    let path = dir.join("hybrid.pdf");
    std::fs::write(&path, hybrid_update(&hybrid_reference())).unwrap();
    let names = |path: &Path| -> Vec<String> {
        let doc = open(path);
        let st = doc.state();
        (st.terminals())
            .map(|(id, _, _)| st.full_name(id).unwrap())
            .collect()
    };
    assert_eq!(names(&path), ["name", "city", "sig"]);

    let rotated = |path: &Path| -> Document {
        let mut doc = open(path);
        let page = doc.state().order()[0];
        let turn = rotate(&[page], Turn::Quarter);
        doc.commit_ops(vec![turn], "rotate").unwrap();
        doc
    };
    // Saved as another file by a Rewrite: its table, there for readers
    // older than PDF 1.5, goes, and what it wrote is packed.
    let copy = dir.join("copy.pdf");
    let report = How::Rewritten.save(&mut rotated(&path), &copy);
    assert_eq!(report.strategy, Some(StrategyKind::Rewrite));
    assert_eq!(names(&copy), ["name", "city", "sig"]);
    let (src, _) = Store::new().read_file(&copy, None).unwrap();
    let xref = src.pdf().xref();
    assert!(xref.kind == XrefKind::Stream && !xref.hybrid, "{xref:?}");
    assert!(!object_streams_of(src.pdf()).is_empty());
    // Saved in place.
    let report = how.save(&mut rotated(&path), &path);
    assert_eq!(report.strategy, Some(how.strategy()));
    assert_eq!(names(&path), ["name", "city", "sig"]);
    let _ = std::fs::remove_dir_all(&dir);
}
