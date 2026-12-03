# OCCT WASM spike results — 2026-12-02

*Hand-written results record. Companion to the archived spike plan
([`archive/occt-wasm-spikes.md`](archive/occt-wasm-spikes.md)) and the live
specification ([`occt-wasm-spec-v2.md`](occt-wasm-spec-v2.md)).*

## Status

| Spike | Result | Notes |
| --- | --- | --- |
| **#2 — `ferrocad_wasm` stub & SIMD audit** | **Pass** | Zero imports, null-handle containment, no SIMD in the current kernel |
| **#1 — WASM exception-handling matrix** | **Pass (native `exnref`)** | Legacy EH fails Wasmtime. The interim `--translate-to-exnref` bridge passed; `occt-dist` `v8.0.2-r2` then shipped native `exnref` + SIMD, which runs directly on Wasmtime 51, Chrome 157, and Node 25. Node 22's older V8 rejects `exnref`. |

This was the decisive finding: the legacy-EH kernel was web-only, but a
post-link `--translate-to-exnref` pass made it loadable on Wasmtime without a
full OCCT rebuild. That bridge retired once `occt-dist` shipped a native
`exnref` + SIMD rebuild (`v8.0.2-r2`).

**Follow-up (2026-12-03):** `occt-dist` `v8.0.1-r1`/`v8.0.2-r1` shipped a native
rebuild, but their reduced `libc++` could not satisfy a consumer link (Phase 2
addendum). `v8.0.2-r2` fixes the runtimes and `setjmp`, so the bridge is retired
and the native `exnref` module links and runs directly.

## Environment

- `ferrocad` commit `baa5ca3e` plus the spike exports in the working tree.
- Prebuilt OCCT 8.0.1 for `wasm32-unknown-unknown`:
  `occt-8_0_1_rev3-wasm32_unknown_unknown` (cadrum tarball; OCCT built with
  wasi-sdk 33, `wasm32-wasip1`, legacy EH).
- Cross image: `ghcr.io/lzpel/cross-wasm32-unknown-unknown:latest`.
- Compiler: `clang version 22.1.0-wasi-sdk` (LLVM `4434dabb`).
- Node: `v22.22.1`.
- Headless Chrome: `157.0.8103.38`.
- `wasm-opt`: Binaryen `120`.
- Wasmtime: `51.0.0`, `40.0.0`, `35.0.0`, `29.0.0` (prebuilt Linux CLIs).
- Brotli: Python `brotli` module, quality 11.

## Code under test

`crates/ferrocad_occt_wasm` now:

- depends on `ferrocad_wasm`, `ferrocad_occt_cxx` and `cxx`;
- calls `ferrocad_wasm::install()` in `occt_init()`;
- exports `foreign_edge_error()` (low-level `MakeFillet::Build`),
  `safe_foreign_edge_error()` (safe backend), `null_handle_error()`, and
  `spike_run()` (one-instance sequence for CLI hosts).

`spike_run()` packs: bits 0–31 = first triangle count, 32–39 = kernel
foreign-edge code, 40–47 = safe foreign-edge code, 48–55 = null-handle code,
56–63 = triangle count after the error calls.

## Build

```sh
docker run --rm -v "$PWD":/work -w /work \
  -v "$PWD/target/wasm-cargo":/cargo-target \
  -v "$PWD/target/wasm-cargo-home":/cargo-home \
  -e OCCT_WASM_ROOT=/work/.occt-wasm/occt-8_0_1_rev3-wasm32_unknown_unknown \
  -e CARGO_HOME=/cargo-home -e CARGO_TARGET_DIR=/cargo-target \
  ghcr.io/lzpel/cross-wasm32-unknown-unknown:latest \
  cargo build -p ferrocad_occt_wasm --target wasm32-unknown-unknown --release
```

First build: 4m04s (it compiled `ferrocad_occt_cxx`, `ferrocad_occt`, and the
bridge). Incremental: 3.5s.

## Spike #2 — stub and SIMD audit: pass

### Artifact sizes

| Artifact | Bytes | Notes |
| --- | ---: | --- |
| Release `.wasm` | **14,798,409** | `target/wasm-cargo/wasm32-unknown-unknown/release/ferrocad_occt_wasm.wasm` |
| `wasm-opt -Oz --strip-debug` | **10,407,148** | −29.7% |
| Brotli `-q 11` of the optimized file | **2,711,045** | 2.59 MiB |

### Imports and runtime

`WebAssembly.Module.imports` is **empty**. The module instantiates with `{}` in
Node and headless Chrome. Wasmtime rejects it before instantiation (see the EH
results below).

| Check | Result |
| --- | --- |
| `spike_run()` / first triangles | **40** |
| Kernel foreign edge (`MakeFillet::Build`) | **1** = OCCT exception translated to `Err` |
| Safe foreign edge | **3** = `InvalidInput` rejected before OCCT |
| Null-handle dereference | **1** = structured `Err`, no trap |
| Triangles after both errors | **40** |
| Imports | **0** |

The low-level foreign-edge case is the important one: it reaches OCCT, raises
`Standard_Failure`, and the bridge returns `Err`; it does not abort or trap. The
safe backend rejects the same edge earlier as `InvalidInput`, which is why the
two codes differ.

### Brotli streaming

Headless Chrome successfully ran `spike_run()` through
`WebAssembly.instantiateStreaming(fetch('occt.wasm.br'))` when the server sent:

```http
Content-Type: application/wasm
Content-Encoding: br
Cache-Control: public, max-age=31536000, immutable
```

Result: `{triangles:40, kernel_foreign:1, safe_foreign:3, null_handle:1,
triangles_after:40}`.

### Stub classification

The final module has zero imports; the 13 WASI symbols are **exports** retained
by `ferrocad_wasm::install()`:

| Symbol | Behavior | Class |
| --- | --- | --- |
| `environ_get`, `environ_sizes_get` | empty environment | static no-op |
| `clock_time_get` | returns 0 | static stub |
| `fd_close`, `fd_fdstat_get`, `fd_fdstat_set_flags`, `fd_prestat_get`, `fd_prestat_dir_name`, `fd_read`, `fd_seek`, `fd_write`, `path_open` | `EBADF` / `ENOENT` | static stub |
| `proc_exit` | traps | static stub |

No filesystem, clock, environment, or process import reaches the host. The
box/fillet/tessellate path calls none of them.

### SIMD

- The optimized final module contains **no `v128`/SIMD instructions**.
- Representative OCCT archives contain no SIMD either:

| Archive | Objects scanned | SIMD ops |
| --- | ---: | ---: |
| `libTKMath.a` | 141 | 0 |
| `libTKBRep.a` | 111 | 0 |
| `libTKMesh.a` | 67 | 0 |
| `libTKFillet.a` | 114 | 0 |

`-msimd128` on the Rust/bridge does not vectorize the prebuilt C++ objects.
A SIMD win requires rebuilding OCCT with SIMD, which is a `ferrocad/occt-dist`
task.

## Spike #1 — EH matrix: legacy arm fails Wasmtime

### Runtime matrix

| Runtime | Legacy EH module | Error |
| --- | --- | --- |
| Node 22.22.1 | **pass** | 40 / 1 / 3 / 1 / 40 |
| Headless Chrome 157 | **pass** | same |
| Wasmtime 51.0.0 | **fail** | `legacy_exceptions feature required for try instruction` |
| Wasmtime 40.0.0 | **fail** | same (legacy option removed) |
| Wasmtime 35.0.0 | **fail** | `Unsupported feature: proposed exception handling operator Try` even with `-W legacy-exceptions=y` and `-W exceptions=y` |
| Wasmtime 29.0.0 | **fail** | exceptions proposal not enabled; no legacy option |

Wasmtime 35 is the last release with a `legacy-exceptions` switch, and it still
rejects the module. Wasmtime 40+ has no legacy switch. This is not a
configuration problem: the legacy encoding is not supported by the tested
Wasmtime line.

### Minimal C++ EH probe

A `try`/`throw`/`catch` function compiled with the pinned
`clang 22.1.0-wasi-sdk`:

- with `-fwasm-exceptions` (modern flag) and legacy off, still links
  wasi-sdk's legacy libc++abi; Wasmtime reports legacy `try` in
  `std::terminate`;
- with `-fwasm-exceptions -mllvm -wasm-use-legacy-eh=true`, reports legacy
  `try` in the user function.

The current wasi-sdk/libc++abi combination does not provide a Wasmtime-loadable
EH module. A modern-EH libc++abi (and a matching OCCT build) is required.

### Not executed

The exceptions-disabled arm was not built:

- the prebuilt tarball ships only a sparse OCCT source subset (24 `.cxx` files);
- a full OCCT + libc++abi rebuild with modern EH is a `ferrocad/occt-dist`
  Phase 1 task, not a local harness step.

A native `exnref` build was also not executed; the bridge below covers the
runtime question without rebuilding OCCT.

## Addendum — `--translate-to-exnref` bridge

The legacy module can be rewritten to modern `exnref` after linking with
Binaryen's `--translate-to-exnref`. This is the recommended interim bridge while
`ferrocad/occt-dist` builds a native `exnref` kernel.

```sh
wasm-opt -Oz --strip-debug --all-features --disable-compact-imports \
  --translate-to-exnref -o /tmp/occt-exnref.wasm \
  target/wasm-cargo/wasm32-unknown-unknown/release/ferrocad_occt_wasm.wasm
```

Binaryen 120 supports `--translate-to-exnref` but not
`--disable-compact-imports`; use **Binaryen 133+** for the full command. The 120
output passed Wasmtime but still failed Node's V8 validation.

### Runtime matrix on the translated module

| Runtime | Result | Notes |
| --- | --- | --- |
| Wasmtime 51.0.0 | **pass** | `spike_run` = `40 / 1 / 3 / 1 / 40`; STEP = 12 |
| Headless Chrome 157 | **pass** | Same, including STEP |
| Node 25.9.0 | **pass** | Same, including STEP |
| Node 22.22.1 | **fail** | `type error in branch[0] (expected (ref exn), got exnref)`; older V8 rejects the translation |

The Node 22 failure is a validator/version issue, not a Wasmtime issue: Node
25.9.0 and Chrome 157 accept the same binary. Document Node 25+ as the minimum
for the exnref bridge; Node 22 remains fine for the legacy (untranslated)
module.

### STEP round-trip and single-module payload

`step_roundtrip_triangles()` writes a box to in-memory STEP and reads it back;
it returns **12** triangles. The STEP path pulls in exactly one new WASI symbol,
`path_filestat_get`; adding a static stub in `ferrocad_wasm` restores **zero
imports**.

The STEP code is not free:

| Artifact | Without STEP | With STEP |
| --- | ---: | ---: |
| Legacy raw `.wasm` | 14,798,409 | 23,110,937 |
| Exnref `wasm-opt -Oz` (Binaryen 133) | 10,516,674 | 15,075,087 |
| Brotli `-q 11` | 2,729,426 | 3,529,763 |

Adding STEP costs about **0.80 MB Brotli** and **4.56 MB** optimized. The
single-module Brotli payload is **3.53 MB with STEP**, at the low end of the
3.5–5 MB target. Phase 2 split bundles are therefore **not required yet**; keep
measuring STEP-heavy models and browser TTI before committing to `io-step.wasm`.

## Decision

1. **Lock `wasm_eh = exnref`.** Use `--translate-to-exnref` (Binaryen 133+)
   as the interim bridge for existing legacy-EH archives; a native `exnref`
   build in `ferrocad/occt-dist` remains the Phase 1 target.
2. **`fc-occt-wasm-host` is unblocked** for Wasmtime 51 + Chrome 157 + Node 25;
   Node 22 is not supported for the translated module. The native rebuild should
   remove the V8-version caveat.
3. **Keep the import allowlist at zero.** `path_filestat_get` is now stubbed;
   every new OCCT entry point must re-run the import audit.
4. **Do not count on `-msimd128` until OCCT is rebuilt with SIMD**; the current
   archives are scalar. Set `simd128: false` until then.
5. **Keep one optimized module for now.** STEP brings the Brotli payload to
   3.53 MB, still inside the 3.5–5 MB target; defer split bundles until TTI says
   otherwise.

## Next actions

- [x] Translate the legacy module with `--translate-to-exnref` and run it on
  Wasmtime 51, Chrome 157, and Node 25.
- [x] Add the STEP round-trip export and re-measure the single-module payload.
- [x] Feature-gate the `spike_*` exports behind `--features spike` and automate
  the import/export gate: `tools/wasm_imports.py --check` runs in the `wasm` CI
  job and fails on any undocumented import or missing spike export.
- [x] Build libc++abi (and the OCCT toolkits) with modern EH in
  `ferrocad/occt-dist`. Done (`v8.0.1-r1`, `v8.0.2-r1`); `v8.0.2-r2` completes
  the runtimes — see the addendum.
- [x] Re-run `spike_run()` on Wasmtime 51 and Chrome with the rebuilt kernel.
  Done against `v8.0.2-r2`: `40 / 1 / 3 / 1 / 40` on Wasmtime 51, Node 25, and
  Chrome 157.
- [x] Measure whether OCCT with `-msimd128` produces `v128` code. Done: the
  linked module contains 51,809 `v128` instructions. Tessellation/fillet timings
  are still to be recorded separately.
- [x] The legacy kernel is web-only; it is not a fallback on the desktop path.

## Addendum — Phase 2 link audit (2026-12-03)

Phase 2 replaces the cadrum tarball with the published `occt-dist` prefix. The
bridge compiles against the released headers and the link line is now correct,
but the artifact does not link yet. Both defects are at artifact-build time:

| Symptom | Evidence | Cause |
| --- | --- | --- |
| `std::basic_ostream<…>::operator<<(double)`, `std::mutex::lock`, `std::locale` undefined | `llvm-nm --defined-only libc++.a` finds none of them; the archive has **33 members / 500 KB** (wasi-sdk's own `eh/libc++.a`: 54 / 8.7 MB) | the runtimes were built with the std-streams, threads and localization groups disabled |
| `setjmp` undefined | `libTKBO.a` alone has 12 `U setjmp`; no sysroot archive defines `setjmp` (`libsetjmp.a` defines `__wasm_setjmp`) | OCCT defines `OCC_CONVERT_SIGNALS` on Unix, so `OCC_CATCH_SIGNALS` expands to `setjmp(...)`; the objects were built without `-mllvm -wasm-enable-sjlj` |

What the consumer link needs (now encoded in `ferrocad_occt_cxx`'s wasm build
script and spec §2.5):

1. runtime archives **after** the OCCT archives:
   `-lc++ -lc++abi -lunwind -lc -lsetjmp -lwasi-emulated-{process-clocks,signal,mman,getpid}`;
2. `static:-bundle=` so they stay on the final link line instead of being copied
   into the rlib and scanned too early;
3. exactly one `-lc++` request (`CXXSTDLIB` empty; `link-cplusplus`'s early copy
   otherwise wins the dedup);
4. `-L <prefix>/lib` before the sysroot, and **without** the sysroot's `eh/`
   directory (that is the legacy-EH pair the old cross image pre-linked).

The cross image and cadrum's tarball are gone from this path: `wasi-sdk` 33 is
fetched from upstream (SHA-256 pinned per platform), the prefix comes from the
pinned `occt-dist` release (hash + manifest verified), and
`tools/wasm-prepare.sh` exports the link flags.

Consequences at the time: `ferrocad_occt_cxx` 0.4.4 stays unpublished until the
link passes locally, and `occt-dist` needed a runtime rebuild plus a probe that
exercises `<sstream>`, `std::mutex` and `setjmp`.

**Resolved in `v8.0.2-r2`:** the runtimes mirror wasi-sdk 33's `wasm32-wasip1`
configuration (54 members, std-streams/locale/mutex) and the OCCT patch queue
disables `OCC_CONVERT_SIGNALS` for WASI, so no translation unit calls `setjmp`
and the build does **not** use `-mllvm -wasm-enable-sjlj` (LLVM 22's SJLJ pass
miscompiles `BRepCheck_ParallelAnalyzer`). The probe still builds a `setjmp` case
with the flag to verify toolchain support. `ferrocad_occt_cxx` 0.4.5 links the
prefix with zero imports.

**STEP follows (2026-12-03):** with the r2 prefix, `step_roundtrip_triangles`
first terminated inside `STEPControl_Writer::Transfer`. `ferrocad_occt_cxx`
0.4.5 returns every STEP failure as `Result`, which surfaced
`Quantity_Date::Quantity_Date invalid parameters`: OCCT rejects dates before
1979 and the `ferrocad_wasm` clock stub reported the epoch. The stub now reports
a fixed 2020-01-01 timestamp, and `step_roundtrip_triangles` returns 12 with
zero imports.

## Automated contract

`tools/wasm_imports.py` reads sections 2 and 7 of the binary directly, so the
`wasm` CI job needs no `wasm-tools`, `wasm-objdump`, or Node. It asserts:

- zero imports (the allowlist is empty); and
- the presence of `occt_init`, `filleted_box_triangles`, and, for the
  `--features spike` build, `spike_run`, the two foreign-edge probes,
  `null_handle_error`, and `step_roundtrip_triangles`.

`tools/test_wasm_imports.py` covers the linter itself (a real import must fail,
a clean module must pass). The default module keeps the spike exports out; CI
builds with `--features spike` to run the gate.

## Reproduction

See [`archive/occt-wasm-spikes.md`](archive/occt-wasm-spikes.md) for the full
command set. The short version:

```sh
# build (cross image)
cargo build -p ferrocad_occt_wasm --target wasm32-unknown-unknown --release --features spike

# Node (translated module)
node -e 'const fs=require("fs"); const b=fs.readFileSync(process.argv[1]);
const m=new WebAssembly.Module(b); const e=new WebAssembly.Instance(m,{}).exports;
const p=e.spike_run(); console.log(p, Number(p&0xffffffffn));' /tmp/occt-exnref.wasm

# Wasmtime (translated module; the raw legacy module is rejected)
wasm-opt -Oz --strip-debug --all-features --disable-compact-imports \
  --translate-to-exnref -o /tmp/occt-exnref.wasm \
  target/wasm32-unknown-unknown/release/ferrocad_occt_wasm.wasm
wasmtime run -W exceptions=y --invoke spike_run /tmp/occt-exnref.wasm

# structural gate
python3 tools/wasm_imports.py --check --require-export spike_run \
  target/wasm32-unknown-unknown/release/ferrocad_occt_wasm.wasm

# size / SIMD
wasm-opt -Oz --strip-debug -o /tmp/occt-oz.wasm <wasm>
wasm-opt --print /tmp/occt-oz.wasm | grep -E 'v128|i32x4|f32x4' || echo 'no SIMD'
```

The artifacts are in `target/wasm-cargo/...` and `/tmp/spike1/`; they are not
committed.
