# OCCT in Rust: highlighted projects

*Hand-written overview. Edit this file directly; it is not generated. The
machine-readable catalogue is [`occt-crates.json`](occt-crates.json) and
[`occt-projects.json`](occt-projects.json); the generated table is
[`occt-crates.md`](occt-crates.md). For the source-level comparison of binding
architecture, ownership, errors and WASM, see
[`occt-binding-comparison.md`](occt-binding-comparison.md). For the target
architecture and phased rollout, see [`occt-roadmap.md`](occt-roadmap.md). Last
reviewed 2026-12-02.*

Scope: Rust bindings to OpenCASCADE Technology (OCCT), including Rust/WASM and
OCCT-to-WebAssembly bindings, plus the projects that consume them. Non-WASM,
non-Rust bindings are listed in the JSON only for context. Project-local C/C++
layers that are not published for reuse are out of scope.

Popularity numbers are a snapshot from the date above. Run
`python3 tools/occt_crates.py --refresh` to update them.

## Choose a starting point

| If you want… | Start with | Why |
| --- | --- | --- |
| The fork FerroCAD builds | [`ferrocad_occt_cxx`](#1-ferrocad_occt_cxx--the-fork-this-repository-maintains) | Minimal cxx bridge to a system OCCT, 7.8.1 and 8.0.1, native and wasm |
| The upstream reference | [`bschwind/opencascade-rs`](#2-upstream-bschwindopencascade-rs) | The original cxx bindings and the source of most forks |
| A high-level Rust API | [`cadrum`](#4-cadrum--the-high-level-parametric-layer) or upstream [`opencascade`](#2-upstream-bschwindopencascade-rs) | Parametric modelling over OCCT rather than raw handles |
| Browser or WASM | [`occt-wasm`](#3-wasm-andymaiocct-wasm) | OCCT 8 compiled to WASM, with a Rust crate and an npm package |
| Just the kernel build | [`occt-sys`](#5-sys-level-users) | CMake build of OCCT as a Rust dependency |
| A minimal C ABI | [`occt-bridge`](#6-independent-and-source-only-bindings) or [`bherbruck/occt-rs`](#6-independent-and-source-only-bindings) | Small, replaceable C boundary instead of cxx |
| Historical reference | [`chijin` / ScratchCAD](#7-deprecated-and-archived) | Useful to read, not to adopt |

## 1. `ferrocad_occt_cxx` — the fork this repository maintains

**Repository:** <https://github.com/ferrocad/ferrocad_occt_cxx>
**Crate:** [`ferrocad_occt_cxx`](https://crates.io/crates/ferrocad_occt_cxx)
(package `ferrocad_occt_cxx`, library `opencascade_sys`) · **License:** LGPL-2.1

This is FerroCAD's fork of [`bschwind/opencascade-rs`](https://github.com/bschwind/opencascade-rs).
It keeps only `crates/opencascade-sys` — the low-level cxx bridge — and
deliberately contains no FerroCAD or `Part` semantics. Those live in FerroCAD's
`ferrocad_occt` crate.

What the fork changes:

- **Base:** upstream `v0.3` (`32758df`), plus the OCCT 8 compatibility work.
- **Keeps:** generic OCCT bindings, not a CAD API. The crate is reusable by any
  Rust project that wants OCCT handles, shapes, topology and file I/O.
- **Removed:** upstream's high-level `opencascade` API, viewer, KiCad parser,
  example models, the WIT `model-api` experiment, and `crates/occt-sys` with its
  OCCT git submodule and `builtin` feature.
- **Kernel strategy:** link an OCCT that already exists — a system/conda prefix
  or the prebuilt wasm kernel. It never fetches or compiles OCCT's source. This
  keeps builds fast and keeps one shared kernel on disk.
- **Versions:** OCCT **7.8.1** (the CI default) and **8.0.1**.
- **WASM:** compiles for `wasm32-unknown-unknown` against the prebuilt
  `occt-8_0_1_rev3` kernel; the `ferrocad_occt_wasm` crate is the link/run smoke
  test and `ferrocad_web` is a browser host.

**Used by:** FerroCAD, `ferrocad_occt` (the `Part` geometry backend) and
`ferrocad_part` (the downstream workbench). At the snapshot it has 0 GitHub
stars and 41 crates.io downloads — this is a focused fork, not a popularity
play.

**Why it anchors the map:** it is the fork this repository maintains and the sys
crate FerroCAD actually builds, so it is the natural starting point for the rest
of the map. It also documents the tradeoffs (shared kernel, no vendored OCCT,
wasm support) that the other sys-level entries make differently.

## 2. Upstream: `bschwind/opencascade-rs`

**Repository:** <https://github.com/bschwind/opencascade-rs> · **License:** LGPL-2.1
**Stars:** 276 · **Crates:** `opencascade`, `opencascade-sys`, `occt-sys`

The reference implementation for cxx-based OCCT bindings and the ancestor of
this fork. It ships three layers:

| Crate | Role | Notes |
| --- | --- | --- |
| [`opencascade`](https://crates.io/crates/opencascade) | High-level `Shape`/`Wire`/`Face`/`Solid` API | v0.3.0, 7,286 downloads |
| [`opencascade-sys`](https://crates.io/crates/opencascade-sys) | Low-level cxx bridge | v0.3.0, 9,687 downloads |
| [`occt-sys`](https://crates.io/crates/occt-sys) | CMake build of OCCT | v7.8.1, the kernel-build helper |

Upstream is still the most-used entry point in the catalogue by downloads. Its
wasm path is Emscripten; OCCT 8.x support is tracked in
[issue #237](https://github.com/bschwind/opencascade-rs/issues/237). The fork
family is itself a signal: `lzpel`, `TEECOM`, `jpg0`, `happyrust` and
`a-givertzman` all carry copies, and FerroCAD's fork adds the OCCT 8 work.

**Popular downstream users:**

- **[Cadara](https://github.com/maximmaxim345/cadara)** — Rust CAD app that
  repeatedly reworked `opencascade-sys`'s build process; 20 stars.
- **[Anvil](https://github.com/paramatrix-dev/anvil)** — moved to a git
  dependency on `opencascade-sys` when the published version lagged; 49 stars.
- **ParCAD** and **Oxide360** — both vendor the crates with OCCT patches; see
  [section 5](#5-sys-level-users).

## 3. WASM: `andymai/occt-wasm`

**Repository:** <https://github.com/andymai/occt-wasm> · **License:** LGPL-2.1
(wasm kernel), MIT/Apache-2.0 (tooling)
**Crate:** `occt-wasm` v8.2.1 · **npm:** `occt-wasm` v5.23.1 · **Stars:** 80

The most active browser path. OCCT **8.0.1** is compiled to WebAssembly; the same
repository publishes both the Rust crate and the npm package. For JavaScript and
TypeScript users the npm package is the normal entry point, which is why some
projects below use the package rather than the crate directly.

**Highlighted users:**

- **[brepjs](https://github.com/andymai/brepjs)** — 152 stars, Apache-2.0.
  `occt-wasm` has been the default `init()` kernel since
  [issue #1136](https://github.com/andymai/brepjs/issues/1136); the project has
  regular dependency bumps. Site: <https://brepjs.dev/>.
- **[gridfinity-layout-tool](https://github.com/andymai/gridfinity-layout-tool)**
  — 623 stars, AGPL-3.0. The largest-audience user of `occt-wasm` in the
  catalogue; tracks npm releases closely.
- **[lerouxb/cad](https://github.com/lerouxb/cad)** — 2 stars, TypeScript.
  Pins `occt-wasm` 5.22.2 and runs OCCT in a Web Worker through brepjs.
- **monstertruck** and **step-redox** — smaller Rust consumers that use
  `occt-wasm` for exact validation and STEP work. `step-redox` is archived.

For a TypeScript-native alternative, the catalogue also tracks **`occt.ts`**
(OCCT 7.9+ to WASM, LGPL-2.1, npm 2.0.0, repo
[`LAU-MARS/opencascade-ts`](https://github.com/LAU-MARS/opencascade-ts)) and its
consumer **[cadorange](https://github.com/LAU-MARS/cadorange)**. It is listed as
context because it is a WASM binding, not a Rust crate.

## 4. `cadrum` — the high-level parametric layer

**Repository:** <https://github.com/lzpel/cadrum> · **Crate:** `cadrum` v0.9.2 ·
**License:** MIT · **Stars:** 76 · **OCCT:** 8.0.1

A high-level parametric CAD layer over OCCT, written in Rust. It is the most
interesting alternative to upstream's `opencascade` API because it targets
model-building rather than raw kernel access. `chijin` was the earlier name and
is now deprecated in its favour.

> **Correction (2026-12-02):** SolidCraft is *not* a cadrum user and never was.
> It used `truck` and has since migrated to `solidcore`. An earlier revision of
> this catalogue recorded it under cadrum; that mapping and its evidence link
> have been removed.

**Highlighted users:**

- **[MusubiCAD](https://github.com/rsasaki0109/MusubiCAD)** — 9 stars.
  `modules/kernel-occt` pins `cadrum = "=0.8.5"` and adds its own cxx bridge on
  cadrum's headers.
- **[Fission 180](https://github.com/1hp-left/Fission180)** — 2 stars.
  `crates/openfusion-core` pins `cadrum = "=0.9.0"`; Windows-first Fusion-style
  app.
- **[alphastell](https://github.com/lzpel/alphastell)** — 3 stars. Stellarator
  blanket and coil design producing STEP and DAGMC B-rep solids; the README
  states it is built on cadrum.
- **mesh-organiser** — a smaller consumer tracked in the catalogue.

## 5. Sys-level users

These projects skip the high-level APIs and build directly on the low-level
crates. They are the best evidence for which sys layer is actually usable.

**`occt-sys` (the CMake kernel build):**

- **[Ductile](https://github.com/Tomakase/Ductile)** — 9 stars, Rust + gpui.
  `crates/occt-bridge` depends on `occt-sys = "0.6"` and wraps it in an in-tree
  typed layer.
- **[cadet](https://github.com/hugodrak/cadet)** — 1 star. `crates/cadet-kernel`
  depends on `occt-sys = "7.8.1"` and builds OCCT from source on the first build.
- **ParCAD** — vendors `occt-sys` (and the other bschwind crates) under
  `vendor/`, carries eight OCCT patches, and statically builds the kernel in
  `parcad-occt`.

**`opencascade-sys` (the cxx bridge):**

- **[Oxide360](https://github.com/Defanoux/Oxide360)** — 3 stars. Vendors
  `opencascade` and `opencascade-sys` with OCCT 7.9 / CMake 4 fixes.
- **[ParCAD](https://github.com/ierehon1905/parcad)** — 10 stars. Vendors the
  same crates and documents eight OCCT patches; parts are JavaScript over an
  exact B-rep kernel.
- **Cadara**, **Anvil** and **SimpleImageConverter** — direct users of the
  published crate (see [section 2](#2-upstream-bschwindopencascade-rs)).

The repeated vendoring in ParCAD and Oxide360 is a useful signal: both needed
patches that the published sys crate did not carry at the time. FerroCAD's fork
is the same pattern with a different maintenance model — fork the sys layer and
keep it generic.

## 6. Independent and source-only bindings

- **[`occt-rs`](https://github.com/occt-rs/occt-rs)** — 4 stars, AGPL-3.0,
  early. Low-level custom bindings for OCCT 7.8.0. Not the same project as
  bherbruck's `occt-rs` below; the name collision is real.
- **[`bherbruck/occt-rs`](https://github.com/bherbruck/occt-rs)** — 0 stars,
  MIT OR Apache-2.0, source-only. A seven-crate workspace (`occt-rs`/`occt`,
  `occt-kernel`, `occt-kernel-capi`, `occt-capi-sys`, `occt-geom`, `occt-mesh`,
  `occt-conformance`) with a kernel-agnostic trait layer and an OCCT C-ABI
  backend. Native and wasm targets. Every crate name returned 404 on crates.io
  on 2026-12-02.
- **`occt-bridge`** — 0 stars, source-only, from
  [`BenjaminGrandstaff/opencascade-c-bridge`](https://github.com/BenjaminGrandstaff/opencascade-c-bridge).
  A stable C ABI over OCCT with a safe Rust wrapper and a parametric layer above
  it.
- **`occt-interop`** — v0.1.0, 56 downloads, no repository link and no updates
  since 2025-11-10. Recorded as `unverified`; inspect the source before relying
  on it.

## 7. Deprecated and archived

- **`chijin`** — v0.4.2, 485 downloads. Deprecated in favour of `cadrum`; its
  crates.io repository link redirects to `lzpel/cadrum`, so its GitHub stars are
  deliberately not inherited.
- **ScratchCAD** — archived. `scratchcad-occt-sys` v0.4.0 is published, but
  `scratchcad-occt-rhai` has no crates.io release (404 on 2026-12-02) and is
  recorded as source-only. Kept as a reference for a Rhai scripting layer over
  OCCT, not as a maintained option.

## 8. WASM viewers and adjacent tools

These are not bindings, but they are useful examples of the WASM path in
production:

- **[3Dto2D](https://github.com/Misakago/3Dto2D)** — 4 stars. opencascade.js for
  exact hidden-line removal plus occt-import-js for STEP/IGES/BREP tessellation.
- **[tegos/cad-3d-viewer](https://github.com/tegos/cad-3d-viewer)** — 11 stars.
  Backend-free STEP/IGES/BREP viewer using occt-import-js and Babylon.js.
- **[cadorange](https://github.com/LAU-MARS/cadorange)** — 2 stars. Agent-native
  TypeScript CAD runtime powered by `occt.ts`.

## How to keep this current

1. Edit this file directly when you want to change the narrative or add a
   highlight. It is not generated.
2. Edit `occt-crates.json` / `occt-projects.json` when you add a crate or a
   mapping, then run:

   ```sh
   python3 tools/occt_crates.py --check
   python3 tools/occt_crates.py --markdown
   ```

3. Run `python3 tools/occt_crates.py --discover` to look for missing crates and
   repositories. Its output is a candidate list, not a curated list.
4. Run `python3 tools/occt_crates.py --refresh` to update stars, downloads and
   last-push dates. Refresh never overwrites `notes`, `evidence`, `used_by_*` or
   `confidence`.

Add a project only when a manifest, README, issue or pull request shows the
dependency. Keep the evidence link in the JSON entry so the claim stays
checkable.
