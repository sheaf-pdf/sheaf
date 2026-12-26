# Configuration

sheaf keeps what you choose in the platform config directory:
`~/.config/sheaf` on Linux, `%APPDATA%\sheaf` on Windows (which roams with
your profile), `~/Library/Application Support/sheaf` on macOS. What it
remembers for itself goes in a local state directory: `~/.local/state/sheaf`,
`%LOCALAPPDATA%\sheaf\state`, `~/Library/Application Support/sheaf/state`.
`SHEAF_CONFIG_DIR` overrides both (state goes in its `state/`).

- `settings.toml` — your preferences, edited by hand; there's no settings
  view yet. Edit > Open Settings File opens it, writing one with every
  setting explained if there isn't one. sheaf only reads it, again whenever a
  window comes forward (`[render]` only as it starts); a mistake shows in a
  banner with its line, and only that setting falls back to its default.
  - `[identity]`: `name` (the author of your comments and marks; your user
    name otherwise) and `initials`.
  - `[ocr]`: what the Recognize Text dialog doesn't choose:
    `tessdata_dir` for your own Tesseract data, `det`, `rec`, `dict`,
    `textline_ori` and `doc_ori` for your own PaddleOCR models, `psm`, and
    `use_doc_orientation`.
  - `[stamps]`: `size` (how tall a stamp goes down, in points; 40), and
    `date_format` and `time_format` for dynamic stamps (strftime codes;
    `%m/%d/%Y` and `%-I:%M %p`).
  - `[render]`: `engine`, what draws the pages: `"pdfium"` (the default) or
    `"rust"`. See [The engine that draws](#the-engine-that-draws).
  - `[plugins.<id>]`: a plugin's own settings, whatever it documents; only
    that plugin reads them (as JSON, through API 0.4). A key its manifest
    doesn't name is pointed out in Plugins → Manage Plugins….
- `state.json` (state directory) — written by the app: window placement,
  dock layout (which panels sit where, tab order, sizes, open state), and
  each dialog's last choices, among them the OCR engine, `dpi`, language and
  scope; recent stamps; the comment CSV's columns; the last measuring scale;
  each markup tool's color (`tool_colors`, by tool: `"strikeout": [0, 0, 0]`).
  Safe to delete; a copy that doesn't parse is set aside as
  `state.json.bad`. Only the sheaf that owns the instance writes it.
- `recent.json` (state directory) — File > Open Recent.
- `recovery/` (state directory) — the crash-recovery sidecars of documents
  no file holds yet (see Crash recovery, below), with an empty lock file
  for each one open and `.lock`. Deleting one loses its unsaved pages.
- `patterns.json` — the Patterns panel's presets, seeded from the built-ins on
  first run. Edit, delete, or add them from the panel (right-click a chip;
  "+ Save…" stores the current pattern) or by hand.
- `stamps/` — your stamp collections, a PDF each with a stamp per page
  (an Acrobat custom-stamp file is the same shape), and `favorites.json`.
  Recent stamps are in `state.json`.
- `marks.json` — extra tickmark sets and stamps for the markup toolbar:
  `{ "tickmarks": [{ "name": "Audit", "marks": ["Σ", "◊"] }], "stamps": ["PBC"] }`.
- `plugins/` — installed plugins, one folder each (see
  [`docs/plugins.md`](plugins.md)); `plugins.json` records which are
  turned off and what each may access; `plugin-data/<id>/` holds each
  plugin's storage and the `settings.json` you can give it. Manage them from
  Plugins → Manage Plugins….
- `toolbar.json` — the toolbar's buttons and where it sits, written when you
  customize or move it (View > Customize Toolbar…, or drag its grip to an
  edge or over the page). Items are command ids as the palette shows them,
  `"separator"`, the `"toolbar::Colors"` and `"toolbar::Tickmarks"` widgets,
  or `["plugin::Run", { "plugin": "<id>", "command": "<id>" }]`. A plugin's
  buttons hide while it's off and come back with it.

```json
{ "toolbars": [{ "name": "Main", "dock": "top",
    "items": ["docview::Save", "separator", "tools::ToolHighlight", "toolbar::Colors"] }] }
```

- `keymap.json` — your key bindings, loaded after the defaults so they win.
  Zed's format: a list of `{ "context", "bindings" }` entries. Actions are
  named as the command palette (Ctrl+Shift+K) shows them; `null` unbinds.

```json
[
  { "context": "DocView", "bindings": { "ctrl-shift-k": "tools::ToolTick", "f9": null } },
  { "bindings": { "ctrl-shift-p": "workspace::CommandPalette" } }
]
```

Contexts: `DocView` (the page view), `Outline`, `Comments`, `Palette`,
`OcrDialog`, `PluginForm`, `PluginManager`, `TextInput`, `Workspace` (anywhere in the window), or none for global.
Plugin commands are `plugin::Run` with `{ "plugin": "<id>", "command": "<id>" }`.
Bad entries are reported on stderr at startup and skipped.

**Crash recovery.** A few seconds after each edit, sheaf writes the edits
since the file was saved to `<name>.pdf.sheaf-recovery` next to the file:
an update to the file, encrypted when the file is (a password-protected
file's too), about a kilobyte for a mark on a 500 MB scan. The file
itself is never touched until you save. If sheaf didn't exit cleanly, the
next open offers to recover, as long as the file is still the one the
sidecar was written against, and the recovered document's first save
checks the file again and appends the recovered edits with its own, or
rewrites the file when they removed or replaced text it holds. When no
update can follow the file (it can't take one, or the edits need what a
save pruned from it), the sidecar holds the whole document instead, and
its first save is a rewrite. Saving, or choosing Don't Save, removes the
sidecar. A document no file holds yet (Create from Scans makes one)
keeps its sidecar, the whole document, in the state directory's
`recovery/` (see Configuration), its write started as each batch of
pages comes in (or as soon as the write before it ends), so a crash
mid-scan loses at most the pages that came in since the last write
finished; the next launch offers each one back. Every sheaf keeps its
own untitled documents' sidecars there, a second one started beside a
running sheaf too, each claimed by its name while the document is open,
so none is offered back while its sheaf still runs.

## The engine that draws

```toml
[render]
engine = "rust"
```

sheaf draws with **PDFium**, Chrome's engine, unless this names the other
one: `"rust"`, an engine written in Rust (`pdf-raster`, of the `pdf-*`
crates sheaf reads files with), which is there to be tried and compared. The
engine draws the page view, thumbnails, print preview, the dialogs'
previews, exported pictures, stamps' pictures and, on Windows, what's
printed; on Linux and macOS CUPS draws a print. sheaf reads the setting as
it starts, so a change takes effect the next time it does. The command line
reads no settings: there it's [`--renderer`](cli.md).

**Some commands read the pages as pictures,** and what they find and write
comes from the engine's drawing too:

- **Find Blank Pages** judges a page with no text by its picture.
- **Trim White** crops each page to what its picture shows.
- **Recognize Text** reads the text off the picture, and so does a plugin
  that asks for a page's picture.

So with the Rust engine these can come out differently, wherever it draws a
page differently (below).

What the Rust engine doesn't draw as the file asks:

- **Fonts a file doesn't embed** are drawn in simple outlines of its own,
  which cover Latin letters and ZapfDingbats' marks: the text is in its
  place and readable, but not in its typeface, and other scripts and the
  Symbol font aren't covered.
- **Transparency groups** that are knockout, not isolated, or in a color
  space other than sRGB are drawn as isolated sRGB groups, so blended colors
  can differ.
- **Mesh gradients** of Coons or tensor patches (shading types 6 and 7) are
  left out, but for their background color.
- **Overprint, transfer curves and halftones** aren't modeled.
- **Form fields** whose file has no appearance for them, where none can be
  made, are left blank.
- **Tiling patterns** draw their cell at most 2,048 pixels a side, so a
  large cell zoomed in is soft.
- **A page that needs too much** isn't drawn at all: a page has 2 GB of
  memory and a set amount of work to be drawn with.
- **Lines and shapes thinner than a pixel** are drawn as pale as the share
  of the pixel they cover, where PDFium draws a line at least a pixel wide.
  Zoomed out, a drawing of fine lines is faint. It's how the engine draws,
  not something it leaves out, so it doesn't count as approximate (next).

The engine says when it drew a page approximately: a font, a transparency
group, a mesh gradient or a tiling cell as above, or a picture or a damaged
part of the page it left out. **Find Blank Pages never finds such a page
blank,** whatever its picture shows, since what's missing may be all that's
on it. Trim White and Recognize Text take the picture as it is, so a crop
can leave out what the engine didn't draw (a crop hides it, and removes
nothing).

**Thin lines can make a page blank to Find Blank Pages.** It judges pages 60
pixels to the inch, where a line a quarter of a point wide covers a fifth of
a pixel: too pale to count as ink. A page with nothing on it but such lines
(a plan, a ruled form with no text) is found blank with the Rust engine and
is content with PDFium. Look before removing what it finds. Trim White, at
72 pixels to the inch, can miss a line under about a sixth of a point, and
crop into a drawing made of such lines.

It draws up to four pages or tiles at once, each on a thread of its own,
where PDFium draws one at a time. sheaf bounds the documents it keeps open
by what they take in PDFium, so with the Rust engine it can use more memory.
The text of a page (selecting, finding, exporting it) is read by neither
engine, so it's the same under both; text Recognize Text reads off a
picture isn't.
