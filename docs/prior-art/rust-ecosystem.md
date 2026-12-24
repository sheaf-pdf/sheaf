# Prior art: Rust and GPUI ecosystem

Our reviews of the crates sheaf could build on or borrow from. Collected
2026-10-13 from `docs/gpui-kit-eval.md`, `todos/eval-gpui-kit.md`,
`todos/table-extraction.md` (folded in below), and an earlier gpui-pdf /
pdfplumber review that was only in a chat transcript until now.

Updated 2026-10-23 by the build-or-adopt audit: the facts below that had
changed, and rows for more PDF crates. Its verdicts, need by need for
every milestone and the backlog (fonts and text, signatures and
cryptography, redaction geometry, image codecs, conformance, and the
app's infrastructure), are in
[plan/research/build-or-adopt/README.md](../../plan/research/build-or-adopt/README.md).

## Summary

| Crate | What it is | Verdict |
|---|---|---|
| **gpui** (Zed) | The UI framework sheaf uses: its own crates.io releases since 2026-12-11 (`=0.3.0`, zed@`344bcda` plus eight commits) | Stay on it. Since 2026-10-17, no patches against it and no fork: Zed takes little beyond bug fixes, so a patch would be ours to rebase forever. Send bug fixes upstream as PRs, now to zed-industries/gpui. |
| **gpui-pre** | Longbridge's weekly crates.io snapshot of Zed's gpui: near-verbatim, its few packaging edits marked `Modified for gpui-pre` | **Adopted 2026-10-17, left 2026-12-11** at `=0.3.16` (zed@`344bcda`) for GPUI's own releases: Zed's tree no longer has GPUI to snapshot. |
| **gpui-ce** | Community fork moving away from Zed (Parley text system, animation) | Watch it. Re-check around 2027-04. |
| **gpui-kit** (formerly gpui-component) | Longbridge's component library: 75+ components, AccessKit | **Don't adopt; borrow selectively.** Spike measured and documented in [../gpui-kit-eval.md](../gpui-kit-eval.md). |
| **gpui-pdf** | A small PDF *viewer* component on hayro, split out of the Zorite app | **Don't adopt; borrow** `forms.rs` (MIT) when forms work starts. |
| **pdfium-render** | PDFium bindings; sheaf's renderer today | Keep. Expose PDFium's progressive (pausable) render API. |
| **hayro** | Pure-Rust PDF renderer, in parts (syntax, interpret, CMaps, image decoders) | An oracle, not an engine (`plan/complete/m10.5-edit-api/README.md`); re-check the renderer at M14's kickoff. Its parts are taken one by one: hayro-cmap for M11's content interpreter, and its image decoders proposed for M11's redaction. |
| **lopdf** | Object-level PDF read/write; sheaf's object layer | Vendored and patched (`vendor/lopdf/SHEAF.md`); sheaf writes through its own serializer (`sheaf-doc/src/serialize/`). Long term, in-house what sheaf uses and drop it (backlog F13); fixes go upstream meanwhile. |
| **pdfplumber** (Rust port) | Python pdfplumber port; tables are close to the original, words aren't | Take only `pdfplumber-core`'s table finder, fed from PDFium. Benchmark and plan [below](#table-extraction-via-pdfplumber-core). |
| **mupdf-rs** | MuPDF bindings | **AGPL. Don't use.** Copy the display-list *idea* only. |

## GPUI distributions

### gpui and Zed

- All Zed crates sheaf depends on are **Apache-2.0**. Zed's GPL covers only the
  editor crates. Forking is legally fine; it means keeping the license and
  notices and not using the "Zed" name.
- The last crates.io release of `gpui` is 0.2.2 (2025-10-22). It predates Zed's
  split into per-platform crates, and `gpui_platform`, `gpui_linux` and the other
  platform crates were never published. Zed declined to publish release notes
  (zed#42771).
- Zed is still developing gpui. In the six months before 2026-10:
  - about 280 commits to core gpui, down about 30% year over year;
  - backend commits roughly tripled: about 72 Linux, 83 macOS, 59 Windows and 41
    GPU renderer.
- That work follows Zed's needs. 118 gpui PRs from outside contributors are
  still open, and features Zed doesn't need get closed as "not planned". Zed
  said in late 2025 that it was putting "major brakes" on gpui work for 2026.
- **Decision (2026-10-17):** no patches against Zed and no fork of gpui.
  Zed is very unlikely to take anything but bug fixes, so a patch would be
  ours to rebase forever. sheaf takes GPUI from gpui-pre (below), pinned to
  one snapshot; bug fixes we need go to Zed as PRs and reach sheaf with a
  later snapshot. This replaces the 2026-10-13 plan: a git dependency on the
  pinned Zed commit, with fixes carried on a `sheaf/gpui` branch of a
  `zed-industries/zed` fork, rebased once per milestone. **Since
  2026-12-11** sheaf takes GPUI's own releases instead of gpui-pre (next),
  with the same rule: no patches against GPUI.

### gpui's own releases

- Zed moved GPUI out of its tree into
  [zed-industries/gpui](https://github.com/zed-industries/gpui) on
  2026-12-09 (Zed #68052). Its crates' history came along, and Zed now
  builds GPUI from that repository by git rev. 0.3.0 went to crates.io the
  same day, published by Zed's pipeline: `gpui`, `gpui_platform`,
  `gpui-macros`, the platform backends renamed `gpui_platform_linux`,
  `_macos`, `_windows`, `_web`, `_ios` and `_apple`, the renderers
  `gpui_renderer_wgpu` and `gpui_renderer_d3d11`, and the helpers
  (`gpui_scheduler`, `gpui_util`, `gpui_sum_tree`, `gpui_refineable`,
  `gpui_http_client`, `gpui_shared_string`), each pinning the others with
  `=`.
- It is pre-1.0 and says so: a release can break, and it publishes no
  `rust-version` and tracks the latest stable Rust. Every change an
  application could notice gets a line in `RELEASE_NOTES.md` (a breaking
  one with how to migrate), whose **Unreleased** section is the next
  release. No release cadence is promised.
- Its own workspace builds with no `[patch]`: the fixes in Zed's forks are
  "Optional Dependency Patches" in its README, for an application to take
  or leave. Its `Cargo.lock` is what its CI tests.
- **sheaf uses it since 2026-12-11** (`gpui = { version = "=0.3.0" }`, and
  `gpui_platform` beside it), in place of gpui-pre: Zed's tree no longer
  has GPUI for gpui-pre to snapshot, and 0.3.0 was nearly the commit sheaf
  had. Of the README's patches sheaf takes `calloop` and `khronos-egl`
  (Linux) and `windows-capture` (screen capture, off).
- **The switch to 0.3.0** (zed@`344bcda`, which sheaf had through gpui-pre
  0.3.16, plus eight Zed commits to 2026-12-09 and about 30 of the new
  repository's own, nearly all packaging, CI and docs) needed no source
  changes in sheaf and one test change:
  - Zed's commits: wgpu and Naga from their 31.0.1 releases in place of
    Zed's git wgpu (#67966). 31.0.1 has gfx-rs/wgpu#10230, the Vulkan
    surface-teardown panic fix sheaf shipped without on 29.0.4 and 30.0.1.
    A glyph cache per window (#67917). Caps on images read from files
    (128 MiB) and URLs (32 MiB, 60 s; #68008); sheaf hands GPUI decoded
    images, so none applies. On Wayland the input method's active preedit
    segment is highlighted and the cursor moves to it (#67417), and
    compositor-assigned layer-shell sizes are kept (#61368); on macOS an
    input method's composition ends on a mouse down (#67975), and on Windows
    Arabic combining marks are placed right (#67972).
  - The repository's: the crate renames above (#284), macro output that
    names gpui by absolute path (#286), and the `ZED_*` environment
    variables GPUI reads renamed `GPUI_*` (#28); sheaf sets and documents
    none of them.
  - The lock: AccessKit back to 0.24 (`accesskit_unix` 0.22), as Zed
    builds, where gpui-pre's edits needed 0.25; GPUI's main has 0.25 for
    its next release (#336). `zed-xim` 0.3.0 depends on `zed-xim-ctext`
    0.3.0, whose source is that of Zed's xim-rs fork at `16f35a2` file for
    file, so sheaf's `xim-ctext` patch went and the X11 input-method panics
    it fixed stay fixed. `zed-font-kit` 0.3.0 asks for `dirs` 6, so the
    `windows-sys` 0.48 tree went. async-task 4.8.0 (2026-12-03) has the
    waker identity fix (smol-rs/async-task#108) that Zed's patch took from
    upstream's main, so that patch went; so did Zed's async-process patch
    (adopting a child process by PID on macOS, for Zed), which isn't among
    the README's. icu_segmenter and its family moved to GPUI's locked 2.4.0
    (other line-break data than 2.3.0's). The Linux backend brings `ashpd`
    0.14 and `oo7` 0.7 on `zbus` 6, beside the AccessKit bridge's `zbus` 5,
    as GPUI's own lock has.
  - async-task 4.8.0 also frees a detached task that nothing can wake,
    where 4.7 leaked it and everything it held. One sheaf-app test kept a
    view alive that way; it holds it with `mem::forget` now. Nothing else
    in sheaf does.

### gpui-pre

- **History:** sheaf took GPUI from gpui-pre from 2026-10-17 to 2026-12-11
  ([above](#gpuis-own-releases)). What follows is as of its last bump,
  0.3.16.

- Longbridge (huacnlee) publishes a **near-verbatim** snapshot of Zed main to
  crates.io about weekly, renamed `gpui-pre-*` (19 crates, one-to-one with
  Zed's). About 137k downloads in its first month.
- Its edits to Zed's sources are marked `// Modified for gpui-pre`. At 0.3.16
  there are five, the four of 0.3.10 to 0.3.14 and one new, and every other
  source file of the crates sheaf builds matches zed@`344bcda`:
  - `actions!` derives `$crate::Action` instead of `gpui::Action`.
  - Every proc-macro entry point in gpui-pre-macros passes its output through
    `gpui_pre_facade_paths::rewrite` ("Injected by gpui-kit's
    script/bump-gpui.ts"). On each expansion it looks up `gpui-kit` with
    `proc_macro_crate::crate_name`, and when the calling crate depends on
    gpui-kit it rewrites the `gpui::` and `gpui_platform::` paths in the
    generated code to `gpui_kit::` and `gpui_kit::platform::`.
  - gpui-pre-apple's `build.rs` reads copies of gpui sources under
    `vendor/gpui` (the same as Zed's at the rev).
  - Since 0.3.10, gpui-pre-wgpu builds against crates.io's wgpu 30.0.1, not
    Zed's git wgpu: `wgpu_context.rs` and `wgpu_atlas.rs` drop
    `default_queue` from the device descriptor, and `wgpu_renderer.rs`
    calls `is_srgb()` for the git rev's `has_srgb_suffix()` (the same test
    in 30.0.1).
  - Since 0.3.16, GPUI builds against AccessKit 0.25 where Zed has 0.24:
    `window.rs` and `window/a11y.rs` name the tree's root `TreeInfo` (0.24's
    `Tree`). The behavior that differs is in the AccessKit crates
    ([below](#gpui-pre)).

  None of them changes sheaf today. Adding gpui-kit as a dependency
  ([below](#gpui-kit)) would turn on the macro path rewrite in each crate
  that adds it. Later snapshots can change these edits, so each bump reads
  them (`docs/building.md`, "Updating GPUI").
- It can't carry patches. Its 0.3.9 release is exactly the Zed commit sheaf
  had pinned, which made the switch free.
- **sheaf uses it since 2026-10-17** (`gpui = { package = "gpui-pre",
  version = "=0.3.16" }` since 2026-12-10; 0.3.14 from 2026-11-27, 0.3.11 from 2026-11-06, 0.3.10 from 2026-10-27, 0.3.9
  before), because sheaf
  keeps no patches against Zed. It
  doesn't follow semver; bumping the exact pin is a deliberate review with a
  compatibility check (`docs/building.md`, "Updating GPUI"). The switch needed no source
  changes: the Linux build graph stayed at 665 crates (`cargo tree -p
  sheaf-app -e normal`, unique name and version), and the lockfile grew by 9
  (a `windows-sys` 0.48 tree, below).
- **The 0.3.10 bump** (2026-10-27, 202 Zed commits) needed two source
  changes in sheaf-app. `ScrollWheelEvent` became `ScrollEvent` (Zed
  #65805). Keystroke parsing takes the host OS (Zed #65970):
  `KeyBinding::load` takes `cx` instead of a keyboard mapper, and
  `Keystroke::parse` takes only `&'static str`, so the script runner parses
  with `parse_with_os`. sheaf binds no `secondary-` keys, so no binding
  changed meaning.
- **The 0.3.11 bump** (2026-11-06, 85 Zed commits, 30 of them in the GPUI
  crates) needed no source changes. Text now wraps at UAX #14 line breaks
  (Zed #64624) through a new dependency, `icu_segmenter`, which sheaf's
  lock holds at Zed's 2.3.0 (below). GPUI's Metal shaders now need macOS 12
  (Zed #65994). The rest: frame pacing and the animation clock, deferred
  window-close cleanup, Wayland activation requests, an arena soundness fix.
- **The 0.3.14 bump** (2026-11-27; 281 Zed commits past 0.3.11, 50 of them
  in the GPUI crates; 0.3.12, zed@`d2a4fb6`, and 0.3.13, zed@`125ca86`,
  were skipped) needed one source change:
  every `Element` now gets `IntoElement` from a blanket impl (Zed #64864),
  so sheaf-ui's two hand-written impls went. The renderer was reworked
  (Zed #66806 to #66812, #66898, #66902): primitives are clipped on the
  CPU, opaque quads go front to back through a depth buffer, paths are
  built with `lyon_path` and `tiny-skia-path` in place of lyon's
  tessellator, and shadows use Levien's approximation (a shadow differs by
  a level or two per channel). Zed's `async-task` patch now points at
  upstream's main (smol-rs/async-task#108, a waker identity fix). The rest:
  keystrokes matched before context predicates (same results), new windows
  placed on the active window's display, subscriptions kept for entities a
  reused cached view or a deferred draw reads, Wayland frame callbacks
  timed from receipt, glyph mark offsets in the cosmic-text layout, an
  empty content mask kept empty when snapped to device pixels, and on
  Windows the clipboard's line endings normalized.
- **The 0.3.16 bump** (2026-12-10; zed@`344bcda`, 60 commits in the GPUI
  crates past 0.3.14; 0.3.15, zed@`a36d485`, was skipped) needed one
  source change: window creation is asynchronous (Zed #66285).
  `open_window` gives a task, and GPUI makes the window on a later turn of
  the event loop, so a window asked for isn't in `cx.windows()` until then.
  sheaf's `open_workspace` returns that task, and a list of the windows
  still coming (by file) keeps the cascade, quitting with the last window,
  and one view per file right when two launches hand over the same file in
  one turn. Zed moved to Rust 1.100 (#67115), and sheaf with it. GPUI's
  `resvg` and `usvg` went to 0.49 (an SVG filter crash, #67423), and sheaf's
  two uses of them with it; usvg 0.49 reads `.svgz` only with its `svgz`
  feature, which GPUI turns on. taffy went to 0.16 (#67771). The rest:
  sprite atlas leaks for images and animations fixed (#67659), layout nodes
  and measured layouts kept between frames (#67222, #67223), a panic on
  out-of-memory surface configuration (#67655), GL without storage buffers
  falling back to textures (#67323), X11 file drops placed right under
  display scaling (#66866), grapheme clusters kept whole when text is
  truncated (#66282), the desktop font scale read on Linux (#66828).
- Switching to it is free at build time (measured in the gpui-kit spike: clean
  release build 210 s → 211 s, binary unchanged, startup unchanged).
- The cost is the lock-in. Every crate built on gpui-pre (gpui-kit, gpui-pdf)
  needs your app on **the same** gpui-pre version, so their release schedule
  becomes yours. Carrying our own gpui patch would mean forking all 19
  `gpui-pre-*` crates at that version and `[patch.crates-io]`-ing them, and
  redoing it on every upgrade.
- Its published manifests take crates.io releases where Zed builds from git.
  At 0.3.16 as since 0.3.10, each compared with the source at Zed's rev:
  - `zed-font-kit`: same source, but asks for `dirs` 5 where Zed's rev has
    6, which brings `dirs-sys` 0.4, `redox_users` 0.4 and a `windows-sys`
    0.48 tree into the lockfile. dirs' Linux code is the same in 5 and 6,
    and dirs-sys 0.4 and 0.5 differ only in Windows code. font-kit is only
    in the Linux build, so nothing compiles that `windows-sys`.
  - `zed-xim`: same source. Its `xim-parser` comes from crates.io as 0.2.2
    instead of Zed's fork at 0.2.1; the two differ only in lint fixes
    (`repeat_n`, an elided lifetime). Its `xim-ctext` differed in behavior,
    so sheaf patches it (next bullet).
  - `zed-scap` and `wasm_thread`: not built for sheaf.
  - `wgpu` (since 0.3.10): Zed builds gfx-rs/wgpu from git (`3b3506e`,
    since 0.3.11 `cddb2f5`, since 0.3.16 `40f4aac`) for gfx-rs/wgpu#10230,
    a Vulkan panic on surface teardown ("Trying to destroy a
    SwapchainAcquireSemaphore that is still in use by a SurfaceTexture")
    that 29.0.4 and 30.0.1 both have; `cddb2f5` adds #10348, a WebGL resize
    fix sheaf doesn't need, and `40f4aac` #10507, WebGPU's premultiplied
    alpha. 30.0.2 (2026-11-12) doesn't have #10230; 31.0.0 (2026-12-04)
    does, but it is a major release and gpui-pre-wgpu's sources are
    adapted to 30.0.1, so sheaf's lock stays at 30.0.1. A patch to Zed's
    rev wouldn't build either. **Not patched:** sheaf ships 30.0.1 without
    the fix, as it shipped 29.0.4. gpui-pre asks for `^30.0.1`, so a 30.x
    release with the fix would arrive with `cargo update -p wgpu`, and a
    gpui-pre on wgpu 31 brings it; check wgpu's releases on each bump.
  - AccessKit (since 0.3.16): Zed's manifest and lock have `accesskit` 0.24
    (`accesskit_unix` 0.22, the AT-SPI bridge on Linux; `accesskit_macos`
    0.26, `accesskit_windows` 0.34); gpui-pre's manifests ask for 0.25
    (`accesskit_unix` 0.24, `_macos` 0.27, `_windows` 0.35) and edit GPUI
    to match, which brings `phf` 0.14 too. **Not patched:** gpui-pre's
    sources need 0.25, so Zed's 0.24 won't build. Screen readers see
    sheaf's windows through AccessKit 0.25's bridges, not those Zed ships.
- **Patched to parity: `xim-ctext`.** The crates.io `zed-xim` resolves
  `xim-ctext` 0.3.0 (2022), not Zed's fork of it at xim-rs `16f35a2` (the
  rev in Zed's `crates/gpui_linux/Cargo.toml`). zed-xim offers the input
  method only COMPOUND_TEXT and `expect`s the decode of every commit and
  preedit, and 0.3.0 fails on most of what libX11 produces. The common case
  is plain Latin-1: é, ñ or ü arrive as bare bytes with no escape, which
  0.3.0 runs through `String::from_utf8`. It also rejects every ESC-designated
  ISO-8859 part (€, Ł, Ω), GB2312 and KS C 5601 (so every Chinese and Korean
  preedit update), and repeats text in longer Japanese strings. Each failure
  panics sheaf under X11 whenever an XIM server is running: one dead-key or
  Compose é through ibus (`XMODIFIERS=@im=ibus`) is enough. Wayland input
  (text-input-v3) doesn't go through it. The fork decodes all of these
  (unescaped bytes default to Latin-1), so sheaf's `[patch.crates-io]`
  takes `xim-ctext` from `zed-industries/xim-rs` at Zed's rev: Zed's own
  build, not a sheaf patch. Upstream `xim-ctext` 0.4 has the fork's
  decoding (and also handles `ESC ( B` after a GB2312 part, which the fork
  doesn't), so once a zed-xim release depends on it, a bug fix Zed could
  take, the patch can go.
- **Locked to parity: `taffy`** (patched from 0.3.10 to 0.3.14). Zed's
  `Cargo.toml` pinned `taffy = "=0.15.0"`; gpui-pre's manifest asked for
  `0.15.0`, which resolved 0.15.1 (released 2026-10-25), about 500 lines of
  other layout (relative offsets in block and float layout, container
  baselines, grid and flexbox details), so sheaf's `[patch.crates-io]` took
  taffy's `v0.15.0` tag. Since 0.3.16 Zed pins `=0.16.1` and gpui-pre asks
  for `0.16.1`, which resolves 0.16.1, the newest release: the patch went,
  and sheaf's lock holds 0.16.1. A taffy 0.16.2 would come in with a
  `cargo update`, so that needs the same review. Zed's other `=` pins in
  sheaf's lock (the objc2 crates) resolve as Zed's; gpui-pre relaxes hot
  reload's dioxus and subsecond pins too, but that feature is off.
- **Locked to parity: `icu_segmenter`** (since 0.3.11). GPUI wraps text
  with it since Zed #64624; Zed's `Cargo.toml` asks for `2.3.0` and Zed's
  lock has 2.3.0. A crate new to sheaf's lock resolves its newest release,
  2.4.0, whose line, word, grapheme and sentence break data and line-break
  code all differ from 2.3.0's, and which takes the rest of the icu family
  (`url` uses it, through `idna`) to 2.4. sheaf's lock holds 2.3.0
  instead, so the icu family stays where it was. Zed's lock still has 2.3.0
  at 0.3.16.

### gpui-ce

- The community fork, with about five core maintainers.
- It is **deliberately diverging** from Zed: it replaced the text system with
  Parley and adds animation features. It syncs with Zed only occasionally, in
  large merges.
- Governance and licensing are informal; its website wrongly says
  "MIT OR Apache".
- Sources: <https://github.com/gpui-ce/gpui-ce>,
  <https://github.com/gpui-ce/gpui-ce/discussions/318>.
- **Verdict:** worth watching, not adopting. Re-check about six months after
  2026-10-12, alongside gpui-kit.

### gpui-kit

Full results: [../gpui-kit-eval.md](../gpui-kit-eval.md) (spike branch
`spike/gpui-kit`, never merged).

- Longbridge's component library (`longbridge/gpui-kit`, formerly
  `gpui-component`). 17k stars, Apache-2.0 code, CC BY 4.0 docs. Longbridge
  ships it in their desktop app. 75+ components, AccessKit, headless UI tests.
  Weekly 0.x releases with breaking changes.
- Pins an **exact** gpui-pre (`=0.3.9` in kit 0.7.3). Depending on it also
  turns on gpui-pre's macro path rewrite in that crate ([above](#gpui-pre)).
- Measured cost (baseline → six spike steps): clean release build +45%, peak
  build RSS +0.8 GB, incremental release build +27%, binary +24% (+8.9 MB), +66
  crates in the Linux graph (lsp-types, html5ever, ropey, a reqwest fork… none
  used by sheaf). Startup unchanged.
- Measured gain: about 1,420 fewer lines in sheaf-app, mostly the text input
  and text area, which also gain undo/redo, word movement, a context menu and
  IME work.
- 15 behavior gaps needed sheaf glue, mostly focus and key dispatch (Enter and
  Escape propagate, radios aren't arrow-navigable, palette dispatch from the
  wrong focus). The tree has **no drag-and-drop**, which blocked the outline
  panel.
- **Verdict:** don't depend on it. Port its `undo_manager.rs` and `movement.rs`
  ideas into our text widgets (Apache-2.0, with attribution), and keep the
  headless `#[gpui::test]` approach for our own widgets. Re-check if kit adds
  finer feature gates and drops the exact gpui-pre pin.

## gpui-pdf

Reviewed at 0.6.1 (2026-09-22) from the crates.io source.

- **What:** MIT-licensed, about 4,600 lines in four files (`lib.rs` 2,887,
  `forms.rs` 810, `text.rs` 574, `outline.rs` 318). Split out of **Zorite**
  (`packetThrower/zorite`, an app that is itself GPL-3.0-or-later). Two
  releases, 47 downloads total at review time. Its README: "Early, but solid
  for scroll-to-read viewing."
- **Two ways to use it:** a finished `PdfView` entity, or the low-level
  functions `parse`, `page_dims`, `render_page` and `keep_window` (which pages
  are near the viewport).
- **Rendering:** pure Rust via **hayro 0.7**, no native libraries, no system
  fonts. **Whole pages, never tiles.** Every page gets a correctly sized slot up
  front, only pages near the viewport are rasterized, and pages that leave are
  freed from CPU *and* the GPU atlas. Off-thread load, parse and render. DPI ×
  zoom × a host-supplied quality multiplier.
- **Zoom:** the old bitmap stays on screen, stretched, until the sharp one is
  ready, so the page never blanks.
- **Passwords:** a "locked" state plus an event; the host draws its own
  password prompt and calls `unlock`. RC4, AES-128 and AES-256 via hayro.
- **Outline and links:** read-only TOC panel; internal and external links.
- **`markup` feature:** a text layer extracted by a custom hayro `Device`
  (`text.rs`); quote-anchored highlights the *host* stores and the viewer
  locates and draws; drag-to-create with a color picker.
- **`search` feature:** a browser-style find bar.
- **`forms` feature (lopdf):** fixes display of filled AcroForms
  (checkbox/radio appearances resolved through `/AS`, and valued text fields
  with no appearance, the `NeedAppearances` case, get a synthesized one).
  Filling: a click emits `FieldClicked` with bounds, the host seats its own
  input, `set_form_value` writes the value and regenerates the appearance, and
  `replace_bytes` swaps the document without blanking.
- **gpui version:** depends on `gpui-pre` 0.3; your app must resolve to the
  same version.

### Compared with sheaf (2026-10)

| Area | gpui-pdf | sheaf |
|---|---|---|
| Scope | Viewer component | Editor aiming at Acrobat Pro + PDFlyer parity |
| Renderer | hayro only | PDFium behind the `Renderer` trait; hayro planned |
| Render strategy | Whole pages near the viewport | Tiles, LRU cache by (page, zoom, tile), low-res preview first |
| Thumbnails, multiple documents | No | Yes |
| Outline | Read-only | Full bookmark editing, move pages with bookmarks |
| Page organization | None | Reorder, rotate, delete, extract, insert with bookmark merging |
| Annotations | Host-stored highlights, nothing written to the PDF | Real PDF annotations incl. tickmarks, connectors, calc tape, comments panel, flatten, clean copy |
| Search | Plain find bar | Progressive find plus regex Patterns |
| OCR | None | Tesseract and PaddleOCR, text layer written on save |
| Saving | lopdf full rewrite (forms only) | Incremental save, undo/redo, crash recovery |
| **Forms** | **Display and filling work** | Not started |
| Passwords | Locked state + host prompt | Prompt on open; saves come out unencrypted |
| Native dependencies | None | libpdfium, Tesseract, ONNX Runtime |

### What to take

1. **Don't adopt.** It covers roughly sheaf's M1 viewer with less in each area,
   it replaces the tile pipeline sheaf is betting on for speed, and it pins
   gpui-pre to its own release schedule.
2. **Borrow `forms.rs`** (MIT) when forms work starts. It solves
   checkbox/radio appearance resolution and no-appearance text fields on
   lopdf, the same object layer sheaf uses, and is a reference for
   regenerating a field appearance after filling.
3. **`text.rs`** shows text extraction can work on hayro without PDFium. Useful
   evidence for a hayro `Renderer` backend.
4. **Host-owned inputs** (password prompt, form field editor) fit sheaf's
   declarative plugin UI.
5. It says nothing about hayro on 1,000-page scanned binders. No benchmarks.

Sources: [docs.rs/gpui-pdf](https://docs.rs/gpui-pdf),
[crates.io/crates/gpui-pdf](https://crates.io/crates/gpui-pdf),
[github.com/packetThrower/zorite](https://github.com/packetThrower/zorite).

## PDF crates

| Crate | License | Does well | Use for | Weaknesses |
|---|---|---|---|---|
| **pdfium-render** ([docs](https://docs.rs/crate/pdfium-render/latest)) | MIT OR Apache-2.0 (PDFium is BSD-3). Not to be confused with the GPL-3 `pdfium` crate. | Wraps almost all of PDFium: render pages or page regions, text and image extraction, forms, annotations, page objects, save. | sheaf's renderer, through the PDF family's `pdfs` and its PDFium adapter since M18 slice 25 (0.9.6, the latest, 2026-11-21, pinned exactly by `pdfs`; the PDFium binary is pinned at chromium/8125, and bblanchon's latest build is chromium/8179, 2026-11-23). Check whether PDFium's progressive `FPDF_RenderPageBitmap_Start` / `_Continue` / `NeedToPauseNow` API is exposed, and add raw FFI if not. | **PDFium isn't thread-safe.** The `thread_safe` feature is a global mutex with no speed benefit, std's (not fair), taken a call at a time: 0.9.6 takes it in all 478 of its calls, where 0.9.4 left 185 out (`FPDFDOC_InitFormFillEnvironment` among them). sheaf holds one fair lock across each engine call all the same (M10 slice 1's note, recounted in M18 slice 26): the PDF family's adapter's since M18 slice 25 (`PdfiumBackend::lock`, which a thread may take again), sheaf-render's own `pdfium::lock` before. Real parallelism means separate processes (as Chrome does). sheaf draws every document on one worker thread for the process. |
| **hayro** ([GitHub](https://github.com/LaurenzV/hayro)) | MIT OR Apache-2.0 (GitHub reads Apache-2.0) | Pure-Rust interpreter and renderer, 0.8.0 (2026-10-04), very active. Split into syntax, interpret, svg, cmap and write crates plus JPX, JBIG2 and CCITT decoders. `#![forbid(unsafe)]` per crate, but the decoders' default `simd` feature uses `fearless_simd`, and `hayro` itself depends on `fearless_simd` and `pic-scale`. Fonts go through skrifa since 2026-04 (hayro-font dropped); hayro-cmap bundles the predefined CMaps of ISO 32000-1 Table 118 plus four Adobe-\*-UCS2 maps. Passes 1,400+ PDFs from the pdf.js and PDFBox regression suites. Used by Typst (typst-svg, typst-render, typst-library) and, for its decoders, pdf_oxide. | A correctness cross-check against PDFium: an oracle (hayro-interpret, backlog F17), not an engine. Its parts as libraries: hayro-cmap for M11's content interpreter, and the CCITT, JBIG2 and JPEG 2000 decoders proposed for M11's image redaction. A second renderer only once it matures. | README still "experimental, work-in-progress". No knockout groups, no non-embedded CID fonts. Performance "has not been a focus at all so far but will become a priority". hayro-syntax now decrypts with a password (`Pdf::new_with_password`), so the old "encryption gaps" need rechecking; its crypto is hand-rolled. MSRV 1.92. |
| **lopdf** ([crates.io](https://crates.io/crates/lopdf)) | MIT | Object-level read/write: merging, splitting, object surgery. 0.46.0 (2026-10-21), pure Rust, `forbid(unsafe_code)`; upstream is active again (about 25 PRs merged 2026-10-12 to 23). | sheaf's object model, parser and encryption, vendored at `39492cb` and patched (`vendor/lopdf/SHEAF.md`: `LazyPdf`, f64 reals, caps, encryption). Backlog F13 brings what sheaf uses in-house. | Loads eagerly (the `Document`; sheaf's `LazyPdf` is the patch). Reals are f32 (`Object::Real(f32)` in 0.46.0). No rendering. |
| **mupdf-rs** (`mupdf`) | **AGPL-3.0** (commercial license from Artifex) | Fast; MuPDF's display lists are interpreted once and replayed at any transform or clip from any thread. | Nothing directly. The display-list pattern is worth copying. | AGPL rules it out for sheaf. |
| **pdf-rs** (`pdf`, [GitHub](https://github.com/pdf-rs/pdf)) | MIT | Typed, lazy-ish object reader, 0.10.0 (2026-03-02), one active maintainer. Sibling `pdf_render` tried GPU rasterization via Pathfinder. | Ideas for typed object access; prior art for GPU PDF raster. | Reals are f32 (`Primitive::Number(f32)`). Writing is "still experimental" (README). Its README rejects pull requests written with AI, so sheaf couldn't send fixes. Renderer immature (unverified). |
| **krilla** ([GitHub](https://github.com/LaurenzV/krilla)) | MIT OR Apache-2.0 | High-level PDF *writing* on `pdf-writer`, 0.8.2 (2026-06-04): paths, gradients, glyphs, images, font subsetting (on skrifa and subsetter, which renumbers glyphs), tagging, PDF/A-1 to 4 and PDF/UA-1. | A reference, not a writer: sheaf writes through one serializer, its own (M10.5). Its per-clause PDF/A and PDF/UA tables (`configure/PDF_A1.md`…`PDF_A4.md`, `PDF_UA1.md`), `validate.rs`, its CI checks against veraPDF and the Arlington model, and its CC0 ICC profiles, for M14 and M17. | Writes new files; doesn't edit existing ones. Numbers are f32 (pdf-writer's). Encryption and signatures are out of scope. |
| **typst-pdf** | Apache-2.0 (0.15.1) | Typst 0.14 (Oct 2025) rebuilt PDF export on krilla, with an accessibility and tagging focus; 0.15.1 builds on krilla. | Evidence krilla holds up in production. | Export only. |
| **hayro-syntax** ([crates.io](https://crates.io/crates/hayro-syntax)) | Apache-2.0 OR MIT | 0.8.0 (2026-10-04). A lazy, zero-copy reader: every xref form, xref and object streams, repair of broken tables, every filter, decryption with a password. `no_std` with alloc; no `unsafe` unless its `unsafe` feature is on. | The design model for F13's lazy parsing, and a second reader in a corpus test (backlog F23). Its `filter/*.rs` is the reference for PDF image quirks. | Borrowed, read-only objects ("you cannot directly use it to manipulate PDF files"). Needs the whole file as one slice. Hand-rolled crypto. `Filter::apply` is crate-private. |
| **pdf_oxide** ([crates.io](https://crates.io/crates/pdf_oxide)) | MIT OR Apache-2.0 on crates.io (its README says MIT; GitHub detects Apache-2.0) | 0.3.78 (2026-09-08): a whole PDF stack, with PAdES signing, sanitizing, PDF/A, PDF/UA and PDF/X validators, FDF, and a structure reader; its image decoders include hayro-jbig2 and hayro-jpeg2000. 83 releases in 11 months, one author. | Prior art only. | Dictionaries are `HashMap`s, so key order is lost. Its own parser and object model can't sit on sheaf's serializer. Its PDF/A validation is shallow next to veraPDF's. |
| **oxidize-pdf** ([crates.io](https://crates.io/crates/oxidize-pdf)) | MIT now; 16 releases were GPL-3.0 and 20 AGPL-3.0 | 5.5.1 (2026-10-23); 119 releases in 15 months, majors 1 to 5. | Nothing. | Its own claims: PDF/A validation is "Basic functionality … not independent certification", and no PDF/UA claim. |
| **qpdf** (qpdf-rs, [crates.io](https://crates.io/crates/qpdf)) | Bindings MIT/Apache-2.0; qpdf Apache-2.0 | 0.3.7 (2026-09-27), building qpdf 12.4.2. qpdf's repair is the best of the lot, and it writes linearized files and object streams. | qpdf as a command-line oracle in tests (`--check`, `--json`, `--check-linearization`), and its `QPDF_linearization.cc` as M14's reference. Not linked. | FFI to C++ on three OSes, unsafe throughout, no wasm (backlog F12 plans a separate build). |
| **pdf-writer** ([crates.io](https://crates.io/crates/pdf-writer)) | MIT OR Apache-2.0 | 0.15.0 (2026-05-27), Typst's: typed step-by-step writers, xref streams, `forbid(unsafe)`. `hayro-write` 0.8.0 ("an internal crate") turns existing pages into XObjects for it. | Key names for M14 and M17 (`structure.rs`, `attributes.rs`). Not as sheaf's writer. | Numbers are f32 (`push_float(f32)`). No object-stream builder found. New files only. |
| **xmp-writer** ([crates.io](https://crates.io/crates/xmp-writer)) | MIT OR Apache-2.0 | 0.3.3 (2026-04-21), Typst's: fresh XMP packets with PDF/A and PDF/UA ids, Producer and ModifyDate. No dependencies, no `unsafe`. | A checklist of schema coverage, or M11's fresh packet (build-or-adopt.md, D12). | Write-only: it can't update an existing packet. |

## Text and table extraction (pdfplumber)

- Python **pdfplumber** sits on **pdfminer.six** (character extraction, font and
  encoding handling) and uses pypdfium2 only to draw debug images. Its value
  is the layer on top: every glyph, line and rectangle as a plain object;
  tunable word and line grouping (`x_tolerance`, `y_tolerance`,
  `layout=True`); spatial filters (`crop`, `within_bbox`, `dedupe_chars`);
  table detection from ruling lines or text alignment (the Nurminen/Tabula
  approach); and a visual debugger. It's slow: pure Python, often 100 ms to
  over a second per page.
- **For getting characters out, PDFium is as good as pdfminer.six** and usually
  better on damaged files, and one to two orders of magnitude faster. sheaf
  already reads PDFium characters with `loose_bounds` and builds words in
  `sheaf-doc/src/text_layer.rs`.
- **What Rust lacks is the layer on top.** Candidates read: the Rust
  `pdfplumber` port (developer0hye, Apache-2.0, alpha; its own scorecard puts
  tables at 271/321 exact against Python pdfplumber 0.11.10 but words at
  4/288), `pdfsink-rs` (claims about 250× faster than pdfplumber on tables; our
  benchmark below found it buggy and, in text mode, slower than Python), and
  `pdfni`.
- **Plan:** take only `pdfplumber-core`'s `TableFinder`, feed it PDFium
  characters and edges built from PDFium path objects, and keep PDFium as the
  only parser. Details below. Also worth building: configurable word grouping,
  and a debug overlay of character and word boxes (cheap, since sheaf already
  draws over pages).
- Other engines for text: lopdf / pdf-extract are weak on unusual encodings and
  CID fonts; MuPDF's "stext" is excellent but AGPL.

Sources: [pdfplumber (Rust) on docs.rs](https://docs.rs/pdfplumber),
[pdfsink-rs](https://docs.rs/crate/pdfsink-rs/0.2.8),
[pdfni](https://docs.rs/crate/pdfni/0.2.0),
[pdfminer.six 20251229](https://newreleases.io/project/github/pdfminer/pdfminer.six/release/20251229).

## Table extraction via `pdfplumber-core`

Status: note only, nothing built. Researched 2026-10-13 against `pdfplumber` 0.4.1
(`developer0hye/pdfplumber-rs`, Apache-2.0, alpha, single author).

### Why
Workpapers are full of tables (trial balances, schedules, tax forms). "Export table to
CSV / copy as tab-separated" is a natural feature, and table detection is the one part of
the Rust pdfplumber port that is close to Python pdfplumber: its own v0.3.0 scorecard has
tables at 271/321 exact against pdfplumber 0.11.10. Its text and word grouping are not
close (words 4/288, search 4/304), so we take **only the table finder** and keep PDFium
for character extraction.

### Interop: what it needs and where we'd get it
`pdfplumber-core` has no parser dependency (only `regex`, `unicode-bidi`,
`unicode-normalization`, optional `serde`). Everything below is plain public structs.
Its coordinates are PDF points with a **top-left origin** (`x0, top, x1, bottom`).

- **Entry point:** `table::TableFinder::new_with_words(edges, words, settings)`, plus
  `.with_page_bbox(bbox)`, then `.find_tables()`. `find_tables_debug()` returns the
  intermediate edges, intersections and cells, which is handy for an overlay.
- **Cell text:** `table::extract_text_for_cells(&mut cells, &chars)` needs `Vec<Char>`.
- **Inputs to build from sheaf:**
  - **`Char`.** We need `text`, `bbox`, `fontname`, `size`, `upright` and `direction`.
    PDFium chars already give us these (`sheaf-render/src/lib.rs` reads `loose_bounds`
    around line 423). Other fields (`advance`, `doctop`, colours, `ctm`, `char_code`,
    `mcid`, `tag`) can be best-effort or default.
  - **`Word`.** This is `text` + `bbox` + `doctop` + `direction` + `chars`. It's only
    used by the Stream (text-alignment) strategy. We could build it from
    `sheaf_doc::TextLayer` words, or use `pdfplumber-core`'s own `words` module on our
    `Char`s.
  - **`Edge`.** This is `x0, top, x1, bottom, orientation, source`. The helpers
    `edges::derive_edges(&[Line], &[Rect], &[Curve])` and `edge_from_line` /
    `edges_from_rect` build them from shapes. **This is the new work:** sheaf doesn't
    extract vector geometry today. Walk PDFium page objects (path objects → segments
    and rectangles, with the stroke width), flip y to top-left, and apply page rotation.
- **OCR'd scans** have no ruling lines in vector form, so only Stream works there,
  using OCR words. Lattice on scans would need line detection on the raster (later, if
  ever).

### Baseline: pdfplumber-rs vs pdfsink-rs (2026-10-13)
Python `pdfplumber` 0.11.10 is the reference. Every library runs its own parser and
`extract_tables` per page, with defaults otherwise. The corpus is 34 PDFs: 26 table
fixtures from pdfplumber's test suite and 8 current IRS forms (1040, 941, 1120, 1120-S,
1065 K-1, 4562, W-2, 8949). That's 163 pages. A cell matches when it's equal after
collapsing whitespace, compared by position in the grid.

| Library | Strategy | Tables found / ref | Exact tables | Cell agreement | Files failed | Time (Python) |
|---|---|---|---|---|---|---|
| `pdfplumber` 0.4.1 | lines | 235 / 235 | **235** | **100.0%** | 0 | 1.6 s (19.4 s) |
| `pdfsink-rs` 0.2.20 | lines | 227 / 235 | 186 | 86.7% | 1 | 2.7 s (19.3 s) |
| `pdfplumber` 0.4.1 | text | 158 / 158 | **150** | **99.9%** | 0 | 4.3 s (32.3 s) |
| `pdfsink-rs` 0.2.20 | text | 155 / 158 | 80 | 61.7% | 2 | 61.8 s (30.7 s) |

- **pdfplumber-rs** matches Python's table grid every time. Its 8 inexact text-mode
  tables differ only in which cell gets a glyph sitting on a boundary (`'nsactio'` vs
  `'nsaction'`). It's about 8–12× faster than Python. The IRS forms are not in its own
  test corpus and were also exact.
- **pdfsink-rs** has real bugs:
  - it drops a column (senate-expenditures);
  - it mis-decodes text (`AMOUNT($)` comes out as `AMOUNT260`);
  - it merges separate 1040 boxes into one giant cell;
  - it fails to parse `issue-1181.pdf` ("invalid file trailer");
  - it hangs for more than 300 s on the rotated NICS page in text mode;
  - text mode is 2× *slower* than Python.

  Drop it from consideration.
- **What this doesn't test:**
  - Lattice on real scans.
  - Non-default settings.
  - Feeding `pdfplumber-core` from **PDFium** chars and edges (the actual integration).
    The next spike should compare that path against `pdfplumber`'s own parser on this
    same corpus.
- The harness lives in `/tmp/tblcmp`, which isn't kept:
  - `harness/` is a Rust bin that runs either crate in lines or text mode;
  - `scripts/ref.py` runs Python;
  - `scripts/score.py` scores the results;
  - `corpus/` has the PDFs.

  Move it under `scripts/` if we pick this up.

### Open questions
- Depend on the crate (alpha, breaking 0.x releases, one maintainer), or vendor
  `table.rs` + `edges.rs` + the types they touch (about 6k LOC with license notice)?
  Leaning toward depending, pinned, behind a feature, then deciding after a trial.
- Check that the published `pdfplumber-core` has no hidden coupling to
  `pdfplumber-parse` through `Char` field semantics (e.g. `doctop`, `upright`).

### Rough plan (when picked up)
1. Spike: PDFium path objects → `Edge`; PDFium chars → `Char`; run `TableFinder` on 5–10
   real workpaper pages; eyeball the results with a `find_tables_debug` overlay drawn by
   `markup_tools`.
2. If good: "Select table → Copy as TSV / Export CSV" command, using Lattice by default
   and Stream as a fallback, with per-axis strategy in an advanced popover.
3. Wire it as a host capability so plugins can call it (see [`plan/complete/m06-plugins.md`](../../plan/complete/m06-plugins.md)).
