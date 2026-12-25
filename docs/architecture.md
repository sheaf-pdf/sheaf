# Architecture

```
┌─────────────────────────────────────────────────────────┐
│  sheaf-app          GPUI application, views, commands;   │
│                     one process per user: the            │
│                     instance-handoff crate               │
├────────────────────────────┬────────────────────────────┤
│  sheaf-cli (no GUI)        │  sheaf-ops: operations     │
│  clap subcommands          │  shared by app and CLI;    │
│                            │  progress + cancel: the    │
│                            │  in-progress crate         │
├────────────────────────────┴────────────────────────────┤
│  sheaf-ui           Reusable widgets: page canvas, tile  │
│                     viewport, sidebars, command palette  │
├─────────────────────────────────────────────────────────┤
│  sheaf-render       Page → tiles, cache, background      │
│                     render pool. It draws through the    │
│                     PDF family's RenderedDoc (pdfs),     │
│                     reached through sheaf-doc's door:    │
│                     PDFium now, pdf-raster's pure-Rust   │
│                     engine to come                       │
├─────────────────────────────────────────────────────────┤
│  sheaf-doc          Document model; ops lowered in       │
│                     transactions (pages, outline,        │
│                     annots), undo/redo, planned saves.   │
│                     The pdf-* family through one door,   │
│                     sheaf_doc::pdf (pdf::render: the     │
│                     render backends and their errors)    │
├─────────────────────────────────────────────────────────┤
│  sheaf-edit         The edit vocabulary: ops, ids, refs, │
│                     specs; types and JSON, for plugins   │
│  sheaf-util         Byte helpers: checksum, file reads   │
└─────────────────────────────────────────────────────────┘
```

## Key decisions (and why)

| Decision | Choice | Rationale |
|---|---|---|
| UI framework | **GPUI** (`gpui` + `gpui_platform`, its own crates.io releases) | GPU-accelerated, retained-mode, proven in Zed. Pre-1.0 with breaking changes; pin versions ([Updating GPUI](building.md#updating-gpui)). Linux backend is wgpu (Blade was removed Feb 2026). M0's spike passed ([the spikes](../plan/complete/m00-spikes.md)); Windows' launch time is [B60](../plan/backlog/B60.md). |
| Rasterizer | **PDFium**, behind the `pdf-*` family's render backend (`pdfs`: its `RenderedDoc` trait and its PDFium adapter, over `pdfium-render`) | Chrome's engine: fast, BSD-licensed, handles encrypted files, forms, broken PDFs. sheaf-render's engine pool draws every page through the family's `RenderedDoc::render_page`, reached through the door (`sheaf_doc::pdf::render`), so the family's pure-Rust engine (`pdf-raster`) can stand beside PDFium and replace it once mature. A document's kind of form is the family's reading of its catalog by PDFium's rules (`Source::form_kind`), so no engine is asked it. |
| Document edits | **sheaf's own model and writer**, over the **`pdf-*`** crate family (`sheaf_doc::pdf`) | PDFium's write API is limited (esp. outlines). Every edit is an op (`sheaf_edit::Op`), lowered in a transaction into the document model's records, never into the file's object graph. sheaf's own emitter writes a save (`serialize/`, `materialize/`) as an incremental update or a rewrite, as the save is planned (below), delegating PDF syntax, cross-references, object streams, Flate (`zlib-rs`), and Standard security handler encryption (R2–R6) to `pdf-objects`, `pdf-structure`, `pdf-filters`, and `pdf-crypt`. Text strings are encoded and decoded in one place (`pdf::text`, on `pdf-objects`): written as their own bytes where each is printable ASCII, a tab, a line feed or a carriage return, else in UTF-16BE, and read as PDFium reads them. The common structures are `pdf-semantics`' (`pdf::semantics`): the page tree's walk by PDFium's rules, from which the page table keeps what sheaf holds of each page; name and number trees, read (labels, attachments, named destinations, the scripts a combine joins) and written (labels, a stamp collection's pages); a file's PDF/A and PDF/UA claims from its XMP; and the date a mark is made at. Content it draws is written by `pdf-content-streams`; the fonts a file's text is in are read by `pdf-fonts`, which also gives the standard 14 sheaf draws in, over `pdf-gfx`'s trait for a font text is laid out in; and a file's content is interpreted, and written again, by `pdf-gfx` (`content::interp`: what each page draws, read from sheaf's sources under sheaf's caps, which the removal check's text bags read). Another tool's annotations are read, and what a flatten draws of one, by `pdf-annots` (`pdf::annots`), which also draws the appearance of each mark whose look it has (a highlight, a square or page border, a polygon or polyline, ink, a caret, an attachment's icon, a cloud), in place; sheaf keeps the walk of a page's `/Annots` (its own marks never reach the family's reader), the mark another tool's annotation becomes, each mark's dictionary, and the layout and drawing of the rest (text marks, notes, lines, free text, its own tools), which the screen paints from too. A widget whose model changed in a way that makes its file's appearance wrong gets its appearances made by `pdf-forms` (`pdf::forms`: the `/DA` parser, the encoders, the layout, the borders, `/MK /R`, a check box's or radio button's mark, a combo box's or list box's text, a push button's captions), from plain data out of sheaf's model (`forms::appearance::Look`): a text field's or a combo box's or list box's whose value changed, and a push button's whose captions did, in the font its `/DA` names in the form's `/DR` and, for what that can't draw, the fallback font sheaf bundles; a check box's or radio button's whose state changed and whose file has no appearance of its on state, its on and `Off` states' normal and down forms in `/N` and `/D` state dictionaries, the mark in ZapfDingbats (one whose file has keeps its own, and only its `/AS` moves). Each form is bound where a mark's appearance is, under the widget's key and a part of its own (`ObjKey::AnnotPart`: `Ap`, `ApOff`, `ApDown`, `ApDownOff`, `ApRollover`), so the screen's overlay and a save draw the same forms. What a press of a check box or radio button, or a value given its field, does to each widget's state and to the value is `pdf-forms`' rules too (`pdf::forms::group`), over plain data `forms::group` fills from the model. sheaf keeps its own field reader and records, which widgets are made, the caps, a source's fonts read once, and the binding. `sheaf_doc::pdf` is the single workspace door: `LazyPdf` (`pdf-structure`) reads sources lazily under `ReadLimits` with first-parse byte spans, and `pdf::Document` loads whole graphs for a Rewrite, form checks, and stamp collections. An edited page renders from an overlay: an append section built in memory over the file's bytes, nothing written to disk or loaded again. |
| Rendering strategy | **Tiled, async, cached** | Viewport requests tiles at the current zoom; one render thread, the engine pool, renders them off the UI thread; images are cached by what the page draws (its render key) and the tile, so a reorder, a save or an edit to another page re-renders nothing, and a page shows its last image until its new one lands. Low-res preview tile first, then full-res. This is the single biggest "feels fast" lever. |
| Text / OCR | A page's text is read by the `pdf-*` family (`pdf-gfx`'s text page), laid out as PDFium's is, from the document's objects as the page draws them now, with no engine opened (`Realizer::page_text`, sheaf-ops' `Text`); PDFium's is the tests' oracle. OCR is a **core feature** behind an `OcrEngine` trait with two engines compiled in by default: **Tesseract 5** (built from source, linked statically) and **PaddleOCR PP-OCRv5** on ONNX Runtime (`oar-ocr`, with Microsoft's runtime library loaded on demand from `ocr/lib`). | Both engines are native C/C++, so OCR can't live in a WASM plugin; the trait keeps engines swappable, and plugins get OCR as a host capability. Judged on scanned tax forms, not purity. |
| Save model | Incremental update by default; Save As is a save to another file | Preserves originals, fast saves on large files (one mark on a 500 MB scan in about 21 ms). Clean rewrite available for size reduction / "Export Clean Copy". A save is an output: it writes the version on screen and records what it wrote, and the document, its undo history and what the screen shows stay as they were. sheaf plans each save: back at what the file holds, nothing is written; otherwise an incremental update, journaled so a crash mid-write is undone at the next open, unless something was removed (a page, a mark, a reply, a bookmark) or text the file already holds was replaced (a comment's text, a bookmark's title, OCR text; a regenerated page number aside), the file can't take one, or the update would leave removed text readable, when the file is rewritten whole, so what was removed or replaced isn't left in an earlier revision; the save says why. A file another program changed since sheaf opened or last saved it is never overwritten unasked: Save As…, Overwrite or Cancel, and a document recovered after a crash is checked against its file the same way. A signed or certified file keeps its signatures when what changed is within what they allow (a certification's permissions, Reader's usage rights), Save As included; otherwise sheaf asks: Append Anyway (an update that leaves the signed bytes as they were, what it removed still readable in the earlier revision), Rewrite (which breaks them) or Cancel. No save or copy carries a page it doesn't keep: links, named destinations, the open action, form fields, tags and article threads that pointed at one are dropped or pruned. |
| Undo | A tree of versions, each with the edits that made it | Every edit is an op (`sheaf_edit::Op`), lowered in a transaction into the changes it makes. A version keeps a snapshot (cheap, structure-shared) and those changes from its parent; undo, redo and jumps move between versions, an edit after undo starts a branch instead of discarding, and a trimmed snapshot is rebuilt by replaying them. An OCR run or a plugin command is one undo step, however many results it lands, and an edit planned in the background (an insert, a crop, a dialog's change) lands on whatever you did meanwhile, or tells you what it conflicts with and changes nothing. History is kept within 256 MB, the oldest versions going first. Per-document. |

## Efficiency principles

- Never render what isn't visible. Never render on the UI thread.
- Cache aggressively, bound strictly.
- Lazy-parse: open the xref and page tree, nothing else, until asked.
- No work at idle. If the window isn't focused and nothing changed, 0% CPU.
- Prefer boring data structures. Profile before optimizing.
