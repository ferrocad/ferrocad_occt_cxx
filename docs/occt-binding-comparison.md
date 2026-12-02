# OCCT bindings in Rust: architecture, tradeoffs, and common ground

*Hand-written. Edit this file directly; it is not generated. Source-level
comparison, not a benchmark. Last reviewed 2026-12-02.*

This document asks a narrower question than the catalogue: **how are the Rust
OCCT bindings actually built, what does each one optimize for, where is
`ferrocad_occt_cxx` strong, and what should it borrow?** Popularity is not the
subject; architecture is.

The scope is Rust bindings and Rust/WASM bindings. `occt.ts`, `opencascade.js`
and `occt-import-js` appear only where they clarify the WASM boundary.

For the target architecture and rollout plan that follows from this comparison,
see [`occt-roadmap.md`](occt-roadmap.md).

## Sources inspected

| Project | Revision | What was read |
| --- | --- | --- |
| [`ferrocad_occt_cxx`](https://github.com/ferrocad/ferrocad_occt_cxx) | `e13fd6a` | `build.rs`, `include/`, `src/`, tests, examples |
| [`bschwind/opencascade-rs`](https://github.com/bschwind/opencascade-rs) | `3b6d77b` | workspace, `opencascade-sys`, `occt-sys`, high-level API |
| [`lzpel/cadrum`](https://github.com/lzpel/cadrum) | `c0873f5` | `build.rs`, `src/ffi.rs`, `src/occt/`, `src/traits.rs` |
| [`andymai/occt-wasm`](https://github.com/andymai/occt-wasm) | `523bb3a` | crate, embedded wasm, host/kernel, TS facade |
| [`bherbruck/occt-rs`](https://github.com/bherbruck/occt-rs) | `12630ee` | kernel traits, C ABI sys, conformance crate |
| [`occt-rs/occt-rs`](https://github.com/occt-rs/occt-rs) | `e2da606` | `occt-sys`, safe API, OCAF |
| [`BenjaminGrandstaff/opencascade-c-bridge`](https://github.com/BenjaminGrandstaff/opencascade-c-bridge) | `db1f077` | C ABI, safe Rust wrapper, diagnostics |

## 1. Four layers, often confused

Most comparisons mix up four different jobs:

1. **Kernel provision** — where OCCT comes from: a system prefix, a prebuilt
   tarball, or a source build.
2. **ABI bridge** — how Rust crosses into C++: `cxx`, a hand-written C ABI, or
   a WebAssembly host boundary.
3. **Safe Rust API** — ownership, lifetimes, errors, and a stable surface over
   the raw handles.
4. **CAD semantics** — what a fillet, a feature tree, a `Part` object, or a
   document means.

`ferrocad_occt_cxx` deliberately does **only layer 2**. FerroCAD's
`ferrocad_occt` does layer 3 and the FreeCAD/`Part` semantics of layer 4, and
contains no C++. Upstream's `opencascade` and `cadrum` bundle layers 2–3 (and
some of 4). `occt-wasm` and `bherbruck/occt-rs` move the boundary somewhere
else entirely.

Keeping the layers separate is the main reason the fork is reusable. A binding
that mixes layer 2 with a feature tree cannot be reused by an application with a
different feature model. That is the design bet behind `ferrocad_occt_cxx`.

## 2. `ferrocad_occt_cxx` in depth

### 2.1 Shape of the crate

- Package `ferrocad_occt_cxx`, library `opencascade_sys`; the library name is
  kept for downstream `use opencascade_sys` paths.
- Dependencies: `cxx` only. Build dependencies: `cmake`, `cxx-build`. **No
  Cargo features.** There is no `builtin`, no `source`, no `vendored` switch.
- About 60 bridge modules under `src/`, each paired with a header under
  `include/`; roughly 10k lines of Rust plus C++ bridge code.
- Tests: `topology.rs` (exploration, predicates, failure translation) and
  `triangulation.rs` (mesh iteration). Examples: `bottle.rs`, `simple.rs`.

That is a small, auditable surface. It is not trying to be a CAD library.

### 2.2 Kernel discovery and linking

`build.rs` uses the `cmake` crate to run OCCT's `OpenCASCADEConfig.cmake`
probe, then reads `share/occ_info.txt` for the version, include directory,
library directory, and whether the build is shared. It honors
`OpenCASCADE_DIR`, `OCCT_INCLUDE_DIR`, `CASROOT`, `OCCT_ROOT` and
`DEP_OCCT_ROOT`. The supported range is OCCT **7.8 and later 7.x**, or **any
8.x**; 6.x and 9.x are rejected.

Two details are better than most bindings:

- **Versioned SONAME linking.** On Linux, when the prefix contains
  `libTKernel.so.8.0`, the build emits
  `cargo:rustc-link-lib=dylib:+verbatim=libTKernel.so.8.0` instead of `-lTKernel`.
  That stops a distro's OCCT 7.9 in an earlier `-L` path from shadowing the
  prefix that was actually probed. This is a concrete, reproducible fix for a
  real failure mode.
- **No hidden kernel build.** There is no in-tree OCCT source, no git submodule,
  and no `builtin` feature. The crate links an OCCT that already exists. That is
  why a `cargo build` of the bindings is fast and why swapping kernels is a
  contained change.

The native link list is 25 toolkits. The wasm list is 20 and comes from
cadrum's prebuilt headless kernel. Both lists are hard-coded; there is no
feature-gated subset.

### 2.3 OCCT 7/8 compatibility is a real contribution

OCCT 8 removed roughly 1,970 `DEFINE_STANDARD_HANDLE` declarations, turned
`class TopoDS` into `namespace TopoDS`, and changed some NCollection signatures.
A bridge written against 7.8 does not compile against 8.0 without help. The fork
adds `include/occt8_handle_compat.hxx`:

- aliases `Handle_Class` to `opencascade::handle<Class>` for the classes the
  bridge names;
- replaces member-pointer bindings such as `TopoDS::Vertex` with free wrappers
  that compile as both a 7.x class and an 8.x namespace;
- adds `list_size()` returning `int`, because `NCollection_List::Size()` changed
  from `Standard_Integer` to `size_t`;
- keeps the bridge on C++17, which OCCT 8 requires.

This is exactly the kind of compatibility work that should be upstreamed. It is
also evidence that the fork is not merely a rename: it carries the OCCT 8
migration for the sys layer.

### 2.4 Ownership and ABI

The bridge uses three ownership forms:

- `UniquePtr<T>` for owned C++ objects (builders, shapes, collections);
- `&T` for borrowed views, often tied to the lifetime of the builder or shape;
- `opencascade::handle<T>` as an opaque cxx type for OCCT's intrusive
  refcounted handles.

`bindings_common.hxx` provides `construct_unique<T>(...)`, `upcast`,
`upcast_ref`, `list_to_vector`, and `handle_try_deref`, which throws on a null
handle instead of dereferencing it. `TopoDS_Shape_t_shape_ptr` exposes the
underlying `TShape` pointer for identity/hashing.

Threading is asserted, not negotiated. The crate has `unsafe impl Send` for
`TopoDS_Shape` and the other shape types, `TopExp_Explorer`, `MakeWire`, and
`MakeChamfer`, and no `Sync`. That is a reasonable "move between threads, do not
share" contract, but it is not documented as a contract and there is no test
that exercises concurrent use.

### 2.5 Error handling: the right idea, partially applied

OCCT 7's `Standard_Failure` does **not** derive from `std::exception`. Letting it
cross a cxx `noexcept` boundary aborts the process. The fork handles this
explicitly in e.g. `b_rep_fillet_api.hxx`: it catches `Standard_Failure`,
rethrows it as `std::runtime_error`, and exposes `_build` / `_checked` variants
that cxx maps to `Result<(), cxx::Exception>`. `tests/topology.rs` proves that a
foreign edge passed to `MakeFillet::Build` returns `Err` with OCCT's message
instead of terminating.

That is the correct pattern. The limitation is coverage: only the calls known to
throw have checked variants. Many OCCT APIs return `bool`/`IsDone`/status enums
and are still exposed raw, so the caller must check both `Result` and `IsDone`.
There is no structured error enum carrying operation, OCCT exception class, and
input index.

### 2.6 I/O and WASM

- STEP has both file and memory-stream forms (`ReadStream`/`WriteStream`), which
  is essential for hosts without a filesystem.
- BRep and STL are exposed; HLR is desktop-only because the prebuilt wasm kernel
  does not carry `TKHLR`.
- The wasm path uses cadrum's `occt-8_0_1_rev3` kernel, links static archives,
  matches the legacy wasm-EH encoding, and expects `libTKFeat.a` to be added
  separately because cadrum's tarball prunes `TKFeat`.
- The bindings themselves do not call wasm constructors. The consumer must run
  `__wasm_call_ctors` (cadrum documents the same requirement).

### 2.7 Why it is a strong sys layer

- **It is boring in the right way.** No feature tree, no viewer, no KiCad
  parser, no OCAF document model. That is what makes it reusable.
- **Fast iteration.** No OCCT build means a bindings build is bridge compilation
  only; the kernel is shared and updated independently.
- **Two OCCT majors.** 7.8 and 8.0 are supported through the same bridge, with
  the compatibility shim and version checks.
- **Native and wasm.** Same API surface, different link list.
- **cxx ergonomics.** `UniquePtr`, references, and `Result` are much safer than a
  raw C ABI, without a generator.
- **A clean seam for FerroCAD.** `ferrocad_occt` implements
  `ferrocad_geom::GeometryBackend` over this crate; the document core talks to
  `dyn GeometryBackend`, and the application installs `OcctBackend` at startup.
  The sys layer has no reason to know about `Part`.

### 2.8 Where it is thin

These are the honest limits, and they define the borrowing list:

- **Manual coverage.** The bridge list in `build.rs` is hand-maintained, with a
  `TODO` to iterate the `src/` directory. Adding a module means editing the
  list; coverage is whatever someone wrote.
- **Monolithic linking.** All 25 native toolkits are linked even if an
  application uses only primitives and STEP. No `minimal`/`full` features.
- **Coarse errors.** `Result<(), cxx::Exception>` plus `IsDone` is workable but
  not a domain error model.
- **Informal threading.** `unsafe impl Send` is an assertion; there is no
  `Session` or kernel handle that serializes calls, and no `Sync`.
- **No conformance matrix.** Two integration tests and two examples are useful
  but do not prove behaviour across OCCT 7.8/8.0, native/wasm, or fillet/boolean
  edge cases.
- **System dependency.** No prebuilt native kernel and no source build. That is
  a deliberate tradeoff, but it makes CI and onboarding depend on a correct
  prefix.
- **No stable ABI for non-Rust callers.** cxx is a Rust-to-C++ bridge, not a
  language-neutral C ABI.
- **Sparse discoverability.** No `docs.rs` metadata, no build-info constants,
  and the README is mostly upstream's.

## 3. The alternatives

### 3.1 Upstream `bschwind/opencascade-rs`

**Architecture:** three crates. `opencascade-sys` is the same cxx bridge;
`occt-sys` is an optional CMake build of OCCT from a submodule with patches;
`opencascade` is a high-level API with a `thiserror` `Error` enum, a viewer, a
KiCad parser, and example models. `builtin` is a default feature, so a plain
build compiles OCCT.

**Strong at:** being a complete reference; the high-level API and examples are
the best on-ramp for a Rust CAD app; `occt-sys` gives a reproducible kernel
build; typed errors at the high-level layer.

**Thin at:** the same monolithic sys layer; C++11 in upstream's build (OCCT 8
needs C++17); Emscripten wasm rather than the newer wasm32-unknown-unknown path;
the kernel build is slow and coupled to the crate.

**Borrow:** the high-level examples and the typed `Error` pattern belong above
the sys layer, not in it. FerroCAD already keeps them out.

### 3.2 `cadrum`

**Architecture:** one crate, high-level parametric API, `cxx` bridge in
`src/ffi.rs`. `build.rs` downloads a per-target prebuilt OCCT tarball, verifies
the install layout, and statically links 20 toolkits. A `source` feature builds
OCCT from upstream instead; `pure` selects a non-OCCT backend; `png` adds raster
output.

**Strong at:** distribution. `cargo build` needs no system OCCT install, and the
README advertises no C++ toolchain setup for native targets; wasm uses the same
prebuilt kernel; the README documents the targets and the wasm constructor
requirement. This is the best answer in the catalogue to "how do I ship a single
binary?"

**Thin at:** error handling is often `unwrap_or_else(|e| panic!(...))` in the
high-level methods; the API is opinionated (a CAD model builder, not a generic
binding); prebuilt tarballs are a supply-chain and cache-invalidation concern
(`BUILD_REVISION`); static linking has LGPL implications.

**Borrow:** prebuilt kernel distribution, a `source` escape hatch, `DOCS_RS`
short-circuiting, per-target tarball naming, and the constructor-init
documentation. Do not borrow the panic-on-error style for a sys crate.

### 3.3 `occt-wasm`

**Architecture:** not a cxx binding. The crate embeds a brotli-compressed
`occt-wasm.wasm.br` and runs it under `wasmtime`; a generated host layer
(`kernel_generated.rs`) maps Rust calls to the wasm ABI. The npm package exposes
the same wasm to TypeScript with branded `ShapeHandle` types, arena handles, a
`Web Worker`, and `Symbol.dispose`.

**Strong at:** zero C++ toolchain for consumers; a small (~4.5 MB brotli)
browser payload; a deliberate API boundary with structured `OcctErrorCode`
errors; deterministic cleanup; an explicit scope that excludes visualization,
IGES, and most HLR. The Rust crate also runs on native targets through wasmtime,
so server and CLI code can use the same kernel.

**Thin at:** it is a host runtime, not a native sys binding; performance and
memory are wasm-time costs; the wasm ABI is a generated contract that must be
kept in sync; the browser build requires SIMD, tail calls, and wasm exceptions.

**Borrow:** arena handles for the JS/host boundary, structured error codes,
generated bindings, a size budget, and the "the kernel is a replaceable module"
packaging. These are directly useful if `ferrocad_occt_cxx` ever targets a
non-Rust host.

### 3.4 `bherbruck/occt-rs`

**Architecture:** the most explicit layering in the catalogue:

| Crate | Job |
| --- | --- |
| `occt-rs` (`occt`) | public idiomatic API |
| `occt-kernel` | traits, errors, kinds; **no FFI** |
| `occt-kernel-capi` | OCCT backend |
| `occt-capi-sys` | C ABI module and raw bindings |
| `occt-conformance` | behaviour tests any kernel must pass |
| `occt-math`, `occt-geom`, `occt-mesh` | pure value types |

**Strong at:** a kernel-agnostic contract; a replaceable C ABI; a conformance
suite; an `Error` enum (`InvalidInput`, `WrongKind`, `Operation`, `Cancelled`,
`Unavailable`, `Io`); `Shape: Send + Sync` with a kernel that serializes calls;
a documented licensing checklist for shipping the LGPL module separately; wasm
via an Emscripten module loaded at runtime.

**Thin at:** early and unpublished; the OCCT download/build is ~8 minutes; the
wasm module is ~24 MB (7.2 MB gzip); the C ABI adds a layer and boilerplate.

**Borrow:** the kernel/backend/conformance split, the error taxonomy, the
thread contract, and the "separate replaceable module" licensing stance. This is
the closest thing to a reference architecture for where the ecosystem should go.

### 3.5 `occt-rs/occt-rs`

**Architecture:** `occt-sys` (cxx, dynamic OCCT via `pkg-config` or `OCCT_DIR`)
plus `occt-rs` (safe API). AGPL-3.0-only, dynamic linking mandatory, 13
toolkits. It exposes OCAF: documents, labels, attributes, commands, and
topological naming.

**Strong at:** OCAF and persistent topological naming, which no other Rust
binding in the catalogue covers this deeply; `pkg-config` discovery; a narrow
toolkit list.

**Thin at:** AGPL and a CLA with a proprietary-relicensing clause are blockers
for many; early; no static linking by design; small API coverage.

**Borrow:** `pkg-config` as a first-class discovery path, the narrow toolkit
list, and the OCAF/topological-naming surface as a design reference. Do not
borrow the license.

### 3.6 `occt-bridge` (`opencascade-c-bridge`)

**Architecture:** a versioned C ABI (currently **86**) with opaque sessions and
integer shape handles, plus a dependency-free safe Rust wrapper. C++ objects
never cross the ABI. On top sits a parametric document engine, but the binding
layer is usable on its own.

**Strong at:** ABI discipline. Exact version match, session-scoped handles,
caller-owned diagnostic buffers, exception containment at every C entry point,
per-call validation, structured failure diagnostics with OCCT's own codes and
the offending subshape, operation history, and a large C/Rust/Node/Python test
suite. The Rust wrapper is MIT while OCCT remains LGPL.

**Thin at:** it is a large engine, not a small binding; the C ABI is more
boilerplate than cxx; the safe wrapper links a dynamic `occt_bridge` library
built by the project's CMake, not a published system package.

**Borrow:** the diagnostics model, the session/handle discipline, the
"exception containment at every entry point" rule, and the ABI version stamp.
Even if `ferrocad_occt_cxx` stays cxx-only, these are the right semantics to
expose.

### 3.7 Deprecated and archived

`chijin` is the earlier name of cadrum and is deprecated. ScratchCAD's
`scratchcad-occt-sys` is published but archived, and
`scratchcad-occt-rhai` has no crates.io release. They are useful history, not
current choices.

## 4. Comparison matrix

| Binding | Boundary | Kernel delivery | API level | WASM | Error model | License |
| --- | --- | --- | --- | --- | --- | --- |
| `ferrocad_occt_cxx` | cxx | system/prebuilt | sys | prebuilt kernel | `Result` + `IsDone` | LGPL-2.1 |
| `opencascade-sys` / `opencascade` | cxx | system or `occt-sys` | sys + high | Emscripten | typed `Error` at high level | LGPL-2.1 |
| `cadrum` | cxx | prebuilt tarball or source | high | prebuilt wasm | `Error` + panics | MIT wrapper |
| `occt-wasm` | wasm host | embedded wasm | high | yes | `OcctErrorCode` | MIT/Apache + LGPL wasm |
| `bherbruck/occt-rs` | C ABI | download/build | high + traits | Emscripten | `Error` enum | MIT/Apache wrapper |
| `occt-rs/occt-rs` | cxx | system, dynamic | sys + OCAF | no | `OcctError` | AGPL-3.0 |
| `occt-bridge` | C ABI | CMake build | low + engine | no | structured diagnostics | MIT wrapper |

## 5. What `ferrocad_occt_cxx` should borrow

Ordered by value per unit of risk. None of these changes the sys-only design.

### P0 — do these first

1. **A conformance suite.** Borrow the idea from
   `bherbruck/occt-rs`'s `occt-conformance`. The suite should run the same
   assertions against OCCT 7.8 and 8.0, native and wasm: six-face box, twelve
   triangles per box tessellation, fillet/chamfer, boolean, STEP round-trip,
   BRep round-trip, null-handle behaviour, and the `Standard_Failure` ->
   `Result` path. Make it a crate or a `tests/` matrix so downstreams can run
   it against their own kernel prefix.

2. **Feature-gated toolkit linking.** Start from cadrum's 20-toolkit list and
   `occt-rs/occt-rs`'s 13 native toolkits. A `minimal` feature for
   primitives/booleans/tessellation/STEP and a `full` default would shrink link
   lines, make wasm parity explicit, and let `ferrocad_occt` request only what
   it uses. Emit the selected set as build metadata.

3. **A real error type.** Replace "`Result<(), cxx::Exception>` plus `IsDone`"
   with `OcctError { operation, kind, message, occt_class }` at the safe layer,
   while keeping raw cxx `Result` available. Map it to
   `ferrocad_geom::FailureKind` in `ferrocad_occt`, as that crate already does
   for `GeomError`. Add checked variants systematically rather than only where a
   crash was reported.

4. **A documented thread contract.** Keep `Send` only where it is proven; no
   `Sync` unless the kernel is serialized. State whether builders are
   thread-affine, whether shapes can be moved, and whether a kernel handle
   serializes calls. `bherbruck/occt-rs` calls this out explicitly; `occt-bridge`
   uses sessions. A one-page `docs/threading.md` plus tests would remove the
   guesswork.

### P1 — high value, more work

5. **Build-info constants.** Export `OCC_VERSION_COMPLETE`, the selected
   toolkit set, the wasm/native mode, and the EH encoding as `const`s or
   `cargo:rustc-env` values. `ferrocad_occt` already reads the version from the
   headers; make the sys crate the single source of truth.

6. **Code-generated bridge registration.** The `build.rs` list is manual and
   already carries a `TODO` to walk `src/`. A small manifest or a directory walk
   would prevent "module exists but is not compiled" bugs. `occt-wasm`'s
   `kernel_generated.rs` is the extreme version of this; a build-time walk is
   enough here.

7. **A prebuilt native kernel option.** Not the default — the shared system
   kernel is the right default for FerroCAD — but a `prebuilt` feature or a
   documented tarball would make CI and Windows onboarding reproducible without
   adopting cadrum's whole build. Mirror cadrum's per-target naming and cache
   key.

8. **Memory-stream I/O everywhere.** STEP already has it. Add BRep, STL, and
   IGES stream forms so wasm and no-filesystem hosts do not need a temporary
   file. `occt-bridge` and `occt-wasm` both treat this as a first-class path.

9. **Discovery beyond CMake.** Add `pkg-config` (as `occt-rs/occt-rs` does) and,
   if practical, vcpkg/Conan hints. CMake config is good for conda and custom
   prefixes; `pkg-config` is what distro packages provide.

### P2 — only if the boundary grows

10. **A C ABI facade.** `occt-bridge` shows the value: versioned ABI, opaque
    handles, diagnostics. But cxx is the better Rust API, and a second boundary
    is a maintenance cost. Add it only when a non-Rust consumer (Python, C#,
    Swift) needs the same kernel.
11. **Session/arena handles for a host boundary.** `occt-wasm`'s arena `u32`
    handles and `occt-bridge`'s integer handles are the right shape for JS or
    C consumers. Keep Rust on `UniquePtr`/references.
12. **Benchmarks and size budgets.** Track bridge compile time, wasm size, and
    STEP round-trip time per OCCT version. `occt-wasm` enforces a payload
    budget; cadrum has scaling benchmarks.

## 6. What is common ground

The bindings disagree about API and packaging, but they already share almost
everything that matters at the kernel boundary.

### 6.1 A kernel-provider contract

Every binding needs the same facts: OCCT version, include dir, library dir,
shared/static, toolkit set, C++ standard, EH encoding, and whether the kernel is
native or wasm. Today each `build.rs` invents its own discovery order. A small
shared manifest (or a `occt-build-info` crate) could describe a kernel once:

```text
version = 8.0.1
abi = shared
toolkits = [TKernel, TKMath, TKBRep, ...]
cxx_std = 17
wasm_eh = legacy
include = ...
lib = ...
```

`ferrocad_occt_cxx`, cadrum, and bherbruck's `occt-capi-sys` could all consume
it. That is the single highest-leverage common ground.

### 6.2 A shared conformance suite

The second is behaviour. A conformance suite is binding-independent: it only
needs a small adapter (`make_box`, `fillet`, `fuse`, `tessellate`, `write_step`,
`read_step`, `area`, `volume`). `bherbruck/occt-rs` already has the crate shape;
FerroCAD could contribute the OCCT 7.8/8.0 and native/wasm matrix, plus the
`Standard_Failure` translation case.

This is also the best way to make the fork authoritative: publish the suite,
not just the bindings.

### 6.3 A shared error taxonomy

`bherbruck/occt-rs` (`InvalidInput`, `WrongKind`, `Operation`, `Cancelled`,
`Unavailable`, `Io`) and `occt-bridge` (diagnostics with OCCT codes and the
offending subshape) converge on the same categories. A small shared enum plus
"operation, message, OCCT class, input index" is enough for every binding to
expose; high-level crates can add their own variants.

### 6.4 A shared ownership vocabulary

All of them distinguish owned objects, borrowed views, and refcounted handles.
The names differ (`UniquePtr`/`handle`, `ShapeHandle`/arena, `Shape`/session
handle), but the rules are the same:

- owned values are released deterministically;
- handles are scoped to a session/kernel;
- a null handle is an error, not a dereference;
- crossing threads is explicit, and concurrent kernel calls may serialize.

Documenting this once, and testing it, would make the bindings easier to compare
and to port between.

### 6.5 A shared WASM kernel

`occt-wasm`, cadrum, and `ferrocad_occt_cxx` already converge on a prebuilt
OCCT 8.0.1 wasm kernel (cadrum's tarball is the common ancestor). The differences
are packaging and EH flags, not geometry. Sharing the tarball, the legacy-EH
recipe, the `TKFeat` patch, and the constructor-init requirement would remove
three separate build stories. The browser bindings (`occt.ts`,
`opencascade.js`, `occt-import-js`) are downstream of the same problem: a
reproducible OCCT wasm build.

### 6.6 A shared OCCT 8 compatibility shim

The fork's `occt8_handle_compat.hxx`, the `TopoDS` free wrappers, the
NCollection `Size` wrapper, and the C++17 requirement are not FerroCAD-specific.
They should go upstream to `bschwind/opencascade-rs` (and be offered to the
other cxx bindings) rather than living only in this fork. That is the clearest
piece of common ground to contribute back.

## 7. Recommendation

Keep `ferrocad_occt_cxx` as a **sys-only cxx binding**. Do not turn it into a
second cadrum or upstream `opencascade`: the value is that `ferrocad_occt` can
own the Part semantics and the document model without a C++ layer.

Then do the P0 items in this order:

1. conformance suite (native/wasm, 7.8/8.0);
2. feature-gated toolkits;
3. typed errors + systematic checked calls;
4. a written thread contract.

Those four turn "a good fork" into "a reference sys layer". The P1 items
(build info, codegen, prebuilt option, stream I/O, `pkg-config`) make it pleasant
to adopt. The P2 items are only worth it if a non-Rust consumer appears.

The strategic opportunity is not to win the high-level API race. It is to make
the **kernel-provision + ABI + conformance** layer boring and shared, and let
`cadrum`, upstream `opencascade`, `bherbruck/occt-rs`, and FerroCAD's
`ferrocad_occt` compete above it.

## Appendix: exact files worth reading

- `ferrocad_occt_cxx`: `crates/opencascade-sys/build.rs`,
  `include/bindings_common.hxx`, `include/occt8_handle_compat.hxx`,
  `include/b_rep_fillet_api.hxx`, `include/step_control.hxx`,
  `tests/topology.rs`.
- upstream: `crates/opencascade-sys/build.rs`, `crates/occt-sys/build.rs`,
  `crates/opencascade/src/lib.rs`.
- cadrum: `build.rs`, `src/ffi.rs`, `src/occt/`, `src/common/error.rs`.
- occt-wasm: `crate/Cargo.toml`, `crate/src/kernel.rs`,
  `crate/src/kernel_generated.rs`, `ts/`.
- bherbruck: `crates/occt-kernel/src/lib.rs`,
  `crates/occt-capi-sys/build.rs`, `crates/occt-conformance/`,
  `docs/LICENSING.md`.
- occt-rs: `crates/occt-sys/build.rs`, `crates/occt-rs/src/ocaf/`.
- occt-bridge: `include/occt_bridge.h`, `rust/occt-bridge/`,
  `docs/DRAWINGS.md`, `tests/c_api_test.c`.
