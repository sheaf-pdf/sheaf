# Building

```sh
# Linux (Debian/Ubuntu) system deps for GPUI — once:
sudo apt install build-essential clang lld cmake pkg-config libfontconfig-dev \
  libwayland-dev libx11-xcb-dev libxkbcommon-x11-dev libvulkan1 libasound2-dev \
  libglib2.0-dev libssl-dev libzstd-dev xdg-desktop-portal xdg-desktop-portal-gtk


scripts/fetch-pdfium.sh          # PDFium chromium/8125 → vendor/pdfium/<os>-<arch>/
scripts/fetch-ocr-data.sh        # Tesseract language data + PaddleOCR models → vendor/ocr/
                                 #   (--uvdoc adds the curled-page model scan cleanup can use)
scripts/build-plugins.sh         # the bundled plugins (plugins/) → target/plugins/
cargo run -p sheaf-app           # the GPUI window
                                 #   (debug builds don't hand files to a running
                                 #   sheaf unless SHEAF_SINGLE_INSTANCE=1; with
                                 #   none running, they become it)
```

**PDFium is one build,** chromium/8125 from
[pdfium-binaries](https://github.com/bblanchon/pdfium-binaries): the one
whose API pdfium-render's feature binds, which `pdfs` names (the PDF
family's crate whose PDFium adapter sheaf draws through, at the pin in
`Cargo.lock`, so the build moves with the family's pin), and a library
that lacks any function of it doesn't bind. The fetch script checks each
archive's sha256 before it unpacks it, keeps the build's `VERSION` beside
the library, and puts each file in place by a rename, so a sheaf already
running keeps the library it loaded. A pull that moves the build needs
the script again: until then sheaf-render refuses the library in
`vendor/`, and its error names the file and the script. `just doctor`
says which build each `vendor/pdfium/*/` holds, and sheaf-render's
`pdfium_build` test holds the feature, the script and the fetched library
to one build.

sheaf-render looks for the library beside the executable (its `lib/`,
then its own directory: a packaged sheaf), then in
`vendor/pdfium/<os>-<arch>/` under the working directory and under the
source tree. The first of those that holds a library decides: one that
doesn't bind is an error, never passed over for another further on
(`library_search` holds this). Only where none holds a library is the
system's tried; nothing says which build that one is, so a build of sheaf
run that way may draw otherwise, and the log's `PDFium: bound …` line (at
`info`) names what was bound. `PDFIUM_LIB_DIR=<dir>` binds that
directory's library and no other. What sheaf-render binds is the
process's one PDFium: it hands the binding to the family's adapter
(`sheaf_render::pdfium::backend()`), which draws every page, and every
call into PDFium, the adapter's and sheaf's own (a page's text, the
form's type, the tests'), holds the adapter's one lock.

**Standard operations** are in the `justfile` (`cargo install just`; `just`
lists them):
- `just setup` makes a dev environment from a fresh checkout: the system
  packages (with sudo, on Debian and Ubuntu), the toolchain and targets,
  PDFium and the OCR data, the plugins, and the oracle tools
  ([docs/oracles.md](oracles.md)). `just doctor` says what's there.
- `just ci` runs what CI runs.
- `just precommit` runs what CI can't: the tests with the corpus,
  interop, the release properties, and clippy as macOS and Windows see
  sheaf-app.
- `just premerge` runs every ignored corpus tier, before a PR merges.
- `just gates` runs the 7k gates, waiting for a quiet machine first.
- `just glyph-dump <file>` writes what every corpus page shows (its
  glyphs and its text, a line a page): run before and after a change to
  what reads fonts or interprets a page, and `diff` the two files.
- `just events-dump <file>` writes what every corpus page's
  interpretation does (its summary, a checksum of every event and of
  the page written again, and whether that draws the same, a line a
  page): run before and after a change to the interpreter, or a move of
  the PDF layer's pin, and `diff` the two files.
- `just content-dump <file>` writes what every corpus page's content,
  and every form's it draws, reads as (its tokens, operators, balance,
  resource names, marked ranges and the private names heard in it, and
  for a page its blocks and what's cut and written, a line each): run
  before and after a change to what reads content, or a move of the PDF
  layer's pin, and `diff` the two files.
- `just annots-dump <file>` writes what sheaf makes of every corpus
  annotation (for each slot of a page's `/Annots`: what the open reads
  of it, through pdf-annots, and the mark it converts to; what a flatten
  reads of it; and what a save writes of that mark, its dictionary and
  its appearance, a line each): run before and after a change to what
  reads, flattens or draws annotations, or a move of the PDF layer's
  pin, and `diff` the two files.
- `just fields-dump <file>` writes every corpus text widget as sheaf
  reads it and as pdf-forms does (the plain data its appearance is made
  from, the two readings' differences, the font its `/DA` names, and
  the appearance made of it for a sample value by sheaf's path and by
  pdf-forms' own reading, and whether the two are alike, a line each,
  never a value): run before and after a change to what reads a form or
  makes a text field's appearance, or a move of the PDF layer's pin, and
  `diff` the two files.
- `just structures-dump <file>` writes what sheaf reads of every corpus
  file's common structures (its page table, labels, attachments, named
  destinations, bookmarks, layers, portfolio, form fields, document
  scripts and XMP claims, a column each, never a value, a line a file):
  run before and after a change to what reads page or name trees, text
  strings or XMP, or a move of the PDF layer's pin, and `diff` the two
  files.
- `just render-dump <file>` writes what PDFium gives of every page the
  content interpreter's tiers read, through sheaf-render's engine, whose
  pages the PDF family's PDFium adapter draws (its size, a checksum of
  its characters with their boxes, one of its text, and one of its
  pixels as the page view draws it, and on a file's first page as the
  matrix path, a stamp's transparent picture and PDFium's flatten draw
  it, and four more, turned as the file's path says: by tile, with the
  view's other draws, and in RGBA; a line a page): run before and after
  a move of PDFium's build, of pdfium-render or of the PDF layer's pin,
  or a change to how sheaf-render asks for a draw, and `diff` the two
  files.
- `just tier-pages` sets the page table beside PDFium over the scans,
  signatures and conformance suites and the pool sample: each file PDFium
  opens opens as a source, with PDFium's count of pages, each at
  PDFium's size where PDFium loads one and the table's stand-in where it
  doesn't, but for the files the test names, each held to PDFium's own
  answer (those PDFium counts past their trees, those it numbers
  otherwise, and those the source doesn't open). `forms/` is held to
  PDFium's counts and sizes in every corpus run (`source_corpus`). It's
  in `just premerge`.
- `just tier-fields` fills every corpus form's text fields through the
  model, saves, and sets each widget's appearance beside the one PDFium
  makes for the same value, inside its box; each widget that differs is
  in a class whose count the test holds. It's in `just premerge`.
  `SHEAF_FIELDS_ONLY=<corpus paths, comma-separated>` narrows it (its
  counts printed, not held), and `SHEAF_FIELDS_ROWS=<dir>` keeps each
  differing widget's two appearances and drawings. The pixel checks on
  fixtures (`cargo test -p sheaf-ops --test fields`) keep each case's
  files and drawings in `SHEAF_FIELDS_OUT=<dir>`.

Tests run under a memory cap where Linux has a user systemd
(`scripts/test-capped.sh`; `SHEAF_UNCAPPED=1` turns it off).

The Arlington tests (`crates/sheaf-ops/tests/arlington.rs`) check what
sheaf writes with the [pdf-lint](https://github.com/sheaf-pdf/pdf-lint)
CLI binary (0.2.0-rc.1 or newer), which decodes packed streams and
decrypts encrypted files natively with no external qpdf dependency.
`just setup-pdf-lint` (included in `just setup` and `just setup-oracles`)
downloads and SHA-256-verifies the release archive into
`~/.local/share/sheaf-tools/pdf-lint/pdf-lint`, and CI installs it with
`sheaf-pdf/setup-pdf-lint@v1`; set `SHEAF_PDF_LINT` to override the
binary path. `just doctor` reports the installed version, and a test run
that finds no `pdf-lint` 0.2.0+ binary fails, saying so.

**The test corpus.** The corpus tests read about 16,000 real-world and
test-suite PDFs from `../pdf-corpus` beside this checkout, or
`$SHEAF_CORPUS`, and skip without them. The PDFs aren't in this
repository: [fetch-pdf-corpus](https://github.com/sheaf-pdf/fetch-pdf-corpus)
rebuilds the corpus byte for byte from where each file was published,
checking each one's sha256:

```sh
cargo install --locked --git https://github.com/sheaf-pdf/fetch-pdf-corpus --tag v0.1.1
fetch-pdf-corpus fetch --out ../pdf-corpus        # 4.3 GB
fetch-pdf-corpus fetch --out ../pdf-corpus pool   # 1.9 GB more: the pool sample the
                                                  #   ignored corpus tiers (tier-realize,
                                                  #   tier-lexer, tier-interp and others)
                                                  #   and bench/real.py read
```

A rerun resumes, and `fetch-pdf-corpus verify --dir ../pdf-corpus`
checks a folder. `parsing/unsafe/` holds files made to break parsers:
read them as bytes, or in a process you can lose.

**Plugins.** sheaf runs WebAssembly plugins (the `plugins` feature, on by
default; `--no-default-features` leaves out wasmtime too). The bundled
plugins build for `wasm32-wasip2`, which `rust-toolchain.toml` installs;
debug builds pick them up from `target/plugins`. The API is
`sheaf:plugin` 0.4, the only one served: plugins edit with sheaf's own
ops (`sheaf_edit::Op`, as JSON) and place things in each page's own
space. A plugin call's edits are one undo step, landing when it returns
on whatever you did meanwhile that it didn't read, and taken back if it
fails. A plugin isn't told who wrote what: authors are "you", "plugin
<id>" or "other", and `<<name>>` stays as written, unless you allow it
(its manifest asks for `identity`). It is told the document's path,
which may hold your login name. Writing your own:
[`docs/plugins.md`](plugins.md).

**OCR engines and build time.** Both engines are on by default. The first
build compiles Tesseract 5 and Leptonica from source (CMake and a C++17
compiler; a few minutes, cached in `~/.tesseract-rs`) and needs network
access once. `cargo build -p sheaf-app --no-default-features` skips the
engines for a quick build (the Recognize Text dialog then says so). The
PaddleOCR engine does not link ONNX Runtime: it loads Microsoft's generic
build from `vendor/ocr/lib` (or `ocr/lib` beside a packaged binary) the
first time it is used, so the app starts on any x86-64 CPU and the
`ort` crate's AVX2-only static binaries are never involved. CI runs the
binary under `qemu -cpu Nehalem` to keep it that way.

On Linux, file dialogs use the desktop portal when available and fall back to
Zenity if the portal fails. WSLg installations without a desktop portal need
`sudo apt install zenity` for Open, Insert PDF, Save As, and export dialogs.

On Windows, install Visual Studio 2022 (or the Build Tools) with the
"Desktop development with C++" workload and a Windows 10/11 SDK, plus rustup
with the default `x86_64-pc-windows-msvc` host. No other system deps. Run the
fetch script from Git Bash; it detects the host and installs `pdfium.dll`:

```sh
bash scripts/fetch-pdfium.sh     # → vendor/pdfium/windows-x86_64/pdfium.dll
bash scripts/fetch-ocr-data.sh   # → vendor/ocr/
cargo run -p sheaf-app
```

Visual Studio ships the CMake the Tesseract build needs; run the first
build from a Developer PowerShell (or with `VSINSTALLDIR` set) so it uses
the NMake generator.

The toolchain is pinned in `rust-toolchain.toml`. It has to be new enough
for the pinned GPUI snapshot: gpui-pre publishes no `rust-version`, so Zed's
own `rust-toolchain.toml` at the snapshot's commit is the guide.

## Updating GPUI

GPUI comes from [gpui-pre](https://crates.io/crates/gpui-pre): Longbridge's
weekly crates.io snapshot of Zed main, its crates renamed `gpui-pre-*`. The
sources are Zed's at the snapshot's commit plus a few packaging edits marked
`Modified for gpui-pre`. sheaf keeps no patches against Zed and lets
gpui-pre do the snapshotting. gpui-pre doesn't follow semver, so the root
`Cargo.toml` pins one snapshot exactly, and moving to a newer one is a
deliberate review (once a milestone or so):

1. Find the newest version and the Zed commit it snapshots. Inside this
   workspace `cargo info gpui-pre` describes the locked version and shows
   the newest only as "(latest X)"; `cargo info gpui-pre@X` then ends its
   description "snapshot of zed@<rev>" (the full rev is `zed-rev` under
   `[package.metadata.gpui-pre]` in its `Cargo.toml`).
2. Bump both exact pins (`gpui-pre` and `gpui-pre-platform` share a
   version) and the rev in the comment above them.
3. Read gpui-pre's own edits: `rg -l 'Modified for gpui-pre'
   ~/.cargo/registry/src/*/gpui-pre*-<new>/` (after a `cargo fetch`), and
   read each one that is new or changed. They are where gpui-pre's code
   departs from Zed's, and they're written for gpui-kit; keep the list in
   the `Cargo.toml` comment current.
4. Keep `[patch.crates-io]` in step with Zed at that rev: the
   `[patch.crates-io]` of Zed's `Cargo.toml` for the crates GPUI uses, and
   for `xim-ctext` the xim-rs rev in Zed's `crates/gpui_linux/Cargo.toml`.
   Published crates can't carry Zed's patches, so sheaf repeats them; drop
   any that cargo warns are not used. If Zed now needs a newer Rust (its
   `rust-toolchain.toml`), move ours with it (at 0.3.16, 1.98 → 1.100).
5. Read the `Cargo.lock` diff. Besides the `gpui-pre-*` versions, expect
   only what Zed's `Cargo.toml` moved between the two revs (at 0.3.10, wgpu
   29 → 30 and taffy 0.13 → 0.15; at 0.3.11, `icu_segmenter` new and
   `metal` gone; at 0.3.14, `lyon` and its tessellation crates gone for
   `lyon_path` and `tiny-skia-path`, and Zed's `async-task` patch moved
   from its fork to upstream's main; at 0.3.16, taffy 0.15 → 0.16, `resvg`
   and `usvg` 0.46 → 0.49, `jiff` new, and `gpui-pre-collections` and the
   ztracing crates gone, `gpui-pre-d3d11` new) and what gpui-pre's published manifests resolve
   differently from Zed's build; explain anything else. Those differences
   come in four kinds:
   - crates gpui-pre takes from crates.io where Zed builds from git
     (`zed-font-kit`, `zed-xim`, `zed-scap`, `wasm_thread`, and since 0.3.10
     `wgpu`), with their own dependencies (`xim-parser`, and `dirs` 5 where
     Zed has 6);
   - exact pins (`=`) in Zed's `Cargo.toml` that gpui-pre's manifests don't
     keep: at 0.3.10 taffy's `=0.15.0` became `0.15.0`, which resolves
     0.15.1. Compare each `=` pin with the version locked;
   - crates new in Zed's `Cargo.toml`, which cargo locks at their newest
     release where Zed's `Cargo.lock` has the one Zed tested: at 0.3.11
     `icu_segmenter` 2.4.0 (other line-break data, and the rest of the icu
     family up with it) where Zed has 2.3.0. Compare each new crate with
     Zed's lock. To lock Zed's version, add it to a member's
     `[dependencies]` with an `=` pin, build, then drop the line: the lock
     keeps it.
   - crates gpui-pre takes newer than Zed and edits GPUI's sources to
     match: at 0.3.16 AccessKit 0.25 where Zed has 0.24. Zed's version
     won't build those sources, so these can't be patched back; say in the
     `Cargo.toml` comment what differs.

   Diff each against the source Zed builds, and wherever the code differs
   in behavior add a `[patch.crates-io]` to Zed's rev or tag, as for
   `xim-ctext` (and for taffy until 0.3.16). Where gpui-pre's own edits need the crates.io
   release, a patch to Zed's rev won't build (gpui-pre-wgpu is adapted to
   wgpu 30.0.1); say in the `Cargo.toml` comment what the release lacks.
   [Prior art](prior-art/rust-ecosystem.md#gpui-pre) has what each
   differed in last time. sheaf's own uses of GPUI's crates (`resvg` in
   sheaf-app's dev-dependencies, `usvg` in sheaf-plugin) move with GPUI's
   versions and features, or the lock holds two copies and a plugin's icon
   is checked by another parser than the one that draws it.
6. Run `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D
   warnings` and `cargo test --workspace`, then a UI smoke test: open a
   corpus PDF with `--timing --selftest-save out.pdf` and with
   `--selftest-annot out.pdf` (a `--script` ending in `{"quit": true}`
   closes the window), and look at the window: under both builds, the same
   view at the same window size should look the same. Put the timings in
   the bump's commit message and compare them with the last bump's (`git
   log -- Cargo.toml`). Fix what broke in the same change. Windows CI
   covers the Windows backend; macOS CI builds the macOS one and runs its
   tests, but sheaf-app's window tests are Linux-only, so a change to the
   macOS backend needs a run on a Mac.

## Packaging

```sh
scripts/package.sh               # → dist/sheaf-<version>-<os>-<arch>.tar.gz (zip on Windows)
```

The bundle is the release binaries (`sheaf` and the GUI-less `sheaf-cli`)
next to the PDFium library, the OCR data
in `ocr/` (about 25 MB of language files and models, plus the ONNX Runtime
library in `ocr/lib`), the bundled plugins in `plugins/`, the licenses, and
(on Linux) a `.desktop` entry; unpack it anywhere and run `sheaf`. The
binary looks for `libpdfium` and `ocr/` beside itself first, so no install
step is needed. Pushing a `v*` tag runs `.github/workflows/release.yml`, which builds
the Linux and Windows bundles and attaches them to a GitHub release; `ci.yml`
runs fmt, clippy, tests and a build on every push.

Versions are alpha pre-releases (`0.1.0-alpha.N`) until the app is ready for
daily use. To release, bump `version` in the root `Cargo.toml` and push the
tag `v<version>`. The workflow refuses a tag that doesn't match `Cargo.toml`
and marks tags with a `-` suffix as pre-releases.

## Optional: faster builds (sccache + mold)

The GPUI dependency tree is ~700 crates; a cold build is 10+ minutes on a
modest machine. Two tools cut iteration time substantially. Both are
configured in your **user-level** `~/.cargo/config.toml`, not in this repo, so
nothing here forces them on anyone.

**sccache** caches compiled dependency artifacts across `cargo clean`s,
toolchain bumps, and GPUI version bumps.

```sh
cargo binstall sccache        # or: cargo install sccache
```

**mold** replaces the system linker. Link time dominates incremental
rebuilds of a GPUI binary, and mold is several times faster than `ld`/`lld`.

```sh
# Linux: grab the release binary (mold isn't on crates.io)
curl -fsSL https://github.com/rui314/mold/releases/download/v3.0.0/mold-3.0.0-x86_64-linux.tar.gz \
  | tar -xz --strip-components=2 -C ~/.local/bin mold-3.0.0-x86_64-linux/bin/mold
# or: sudo apt install mold
```

Then in `~/.cargo/config.toml`:

```toml
[build]
rustc-wrapper = "sccache"

[target.x86_64-unknown-linux-gnu]
linker = "clang"
# Use an absolute path if ~/.local/bin isn't on PATH.
rustflags = ["-C", "link-arg=-fuse-ld=mold"]
```

Notes:
- Changing `rustflags` or `rustc-wrapper` invalidates every artifact; expect
  one full rebuild after setup.
- sccache can't cache incremental compiles, so the `sheaf-*` workspace crates
  always compile locally. That's fine — incremental is faster for code you're
  editing. The win is the dependency tree.
- `sccache --show-stats` to confirm hits; `sccache --zero-stats` to reset.
- On Windows, mold doesn't apply; `lld-link` (bundled with the MSVC toolchain
  via `rust-lld`) is the equivalent lever. sccache works unchanged.
