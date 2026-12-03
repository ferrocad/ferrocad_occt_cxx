# OCCT WASM: pre-implementation spike plan

> **Archived 2026-12-03.** Both spikes closed on 2026-12-02 and the decisions
> they existed to make are locked (`wasm_eh = exnref`, empty import allowlist,
> one optimized module). This file is kept unchanged as the record of what was
> planned and why; the measurements are in
> [`../occt-wasm-spike-results.md`](../occt-wasm-spike-results.md), and the
> current work is tracked in
> [`../occt-wasm-spec-v2.md`](../occt-wasm-spec-v2.md) §8 and
> [`../occt-roadmap.md`](../occt-roadmap.md) §7. Do not execute from this file.

*Status when archived: Spike #2 pass; Spike #1 exnref bridge pass, native rebuild
pending. Companion to [`occt-wasm-spec-v2.md`](../occt-wasm-spec-v2.md).
Hand-written; edit directly. Last reviewed 2026-12-02.*

**Result (2026-12-02):** Spike #2 passes (zero imports, no SIMD, contained
errors). Spike #1's legacy arm fails on Wasmtime, but Binaryen 133+
`--translate-to-exnref` produces a module that passes Wasmtime 51, Chrome 157,
and Node 25 (`40 / 1 / 3 / 1 / 40`, STEP = 12). Node 22's older V8 rejects the
translated types. Full measurements:
[`../occt-wasm-spike-results.md`](../occt-wasm-spike-results.md).

These two spikes are **blocking**. The exnref bridge unblocks the Wasmtime host;
the native `exnref`/SIMD rebuild is still Phase 1 work. Do not lock
`wasm_eh = legacy` or ship the untranslated legacy module as
`fc-occt-wasm-host`.

## 0. What already works (baseline, not a spike)

The current wasm32 path is a useful baseline, but it uses cadrum's prebuilt
OCCT 8.0.1 (`wasm32-wasip1`, legacy EH) and a `cdylib` smoke test. It is not the
v2 freestanding rebuild.

| Fact | Value | Source |
| --- | --- | --- |
| Debug `cdylib` | 39,299,928 B | `ferrocad/docs/project/research/web-wasm-host.md` §9 |
| Release `cdylib` | 14,791,735 B | same |
| Release + `wasm-opt -Oz --strip-debug` | 10,402,652 B | same |
| 13-WASI-stub shim + `wasm-opt -Oz` | 10,387,989 B, zero imports | same |
| Box → fillet → tessellate | 40 triangles | same |
| WASI imports | 13 `wasi_snapshot_preview1.*` | same §5 |
| WASI calls on that path | 0 | same §5 |
| cxx bridge translation units | 61 | `occt-8-upgrade.md` §2.2 |
| `wasm32` checks | 2m40s / 2m48s | same |
| Cross image | `ghcr.io/lzpel/cross-wasm32-unknown-unknown` | `occt-8-upgrade.md` §2.2 |
| `wasm-opt` | not in the cross image; binaryen 120 installed separately | `web-wasm-host.md` §9 |
| `wasm-bindgen` / `wasm-pack` | absent from the cross image | same |
| Brotli size | not measured offline; `brotli` CLI unavailable in the earlier environment | same |

The spikes must reproduce this table with the v2 toolchain before changing it.

## 1. Spike #1 — WASM exception handling matrix (timebox: 2–3 days)

### 1.1 Question

Which wasm exception-handling encoding should the freestanding OCCT 8.0.x kernel
use, and does it work on the pinned Wasmtime and headless Chrome with the pinned
LLVM, wasm-opt, and `ferrocad_wasm` stubs?

This is blocking because it decides:

- the OCCT build flags and the bridge flags;
- `manifest.json`'s `wasm_eh` field;
- whether `Standard_Failure` can be translated into a structured `Err` without
  trapping;
- the minimum Wasmtime/browser versions;
- whether `wasm-opt` accepts the module.

### 1.2 Matrix

| Arm | Candidate flags | What it proves | Main risk |
| --- | --- | --- | --- |
| **A — exnref** | Modern wasm EH (`-fwasm-exceptions`, legacy EH off) | Forward-looking, non-deprecated path | LLVM/wasm-opt/Wasmtime/browser support may lag |
| **B — legacy EH** | `-fwasm-exceptions -mllvm -wasm-use-legacy-eh=true` | Current known-working path | Deprecating in LLVM/wasm-opt; pinning risk |
| **C — disabled + shims** | `-fno-exceptions` / `-fignore-exceptions` plus explicit error-return wrappers | No EH runtime; smallest/most portable | OCCT throws internally; shims may be invasive or incomplete |

Exact flag spellings and `wasm-opt` feature flags are part of the spike; record
the winning command line, not just the family name.

### 1.3 Test case

Build a minimal `ferrocad_occt_wasm` variant that exports:

```text
occt_init()                 // once, runs __wasm_call_ctors
filleted_box_triangles()    // returns 40 on success, 0 on error
foreign_edge_error()        // MakeFillet::Build with an edge from another shape
null_handle_error()         // dereference a null handle
```

Each arm must:

1. build and link for `wasm32-unknown-unknown`;
2. pass `wasm-validate` / `WebAssembly.Module` parsing;
3. run `occt_init()` and return 40 triangles;
4. turn the foreign edge and null handle into a structured `OcctError`—not a
   trap, abort, or `proc_exit`;
5. still return 40 triangles from `filleted_box_triangles()` after the two error
   calls, proving the instance stays healthy;
6. report its imports and exports;
7. survive `wasm-opt -Oz` with the pinned binaryen (including
   `--enable-exception-handling` / `--enable-reference-types` where the chosen
   arm requires them);
8. run under the pinned Wasmtime and headless Chrome/Node harness.

### 1.4 Measurements to record

| Metric | Why |
| --- | --- |
| Build/link success and wall time | CI cost |
| Compiler and linker warnings (especially deprecation) | Pinning risk |
| Raw, `wasm-opt -Oz`, and Brotli sizes | Payload budget |
| Import list | Zero-WASI goal |
| Wasmtime version and instantiation result | Desktop support |
| Chrome/Node version and instantiation result | Web support |
| Foreign-edge result | Error containment |
| Null-handle result | Error containment |
| Hung-operation cancellation behavior | Runtime model |
| `wasm-opt` flags/version that accepted the module | Reproducibility |

### 1.5 Suggested harness

Use the existing cross image and kernel root:

```sh
docker run --rm -v "$PWD":/work -w /work \
  -e OCCT_WASM_ROOT=/work/.occt-wasm/occt-8_0_1_rev3-wasm32_unknown_unknown \
  ghcr.io/lzpel/cross-wasm32-unknown-unknown \
  cargo build -p ferrocad_occt_wasm --target wasm32-unknown-unknown --locked \
    --release
```

Then, per arm:

```sh
wasm-tools print target/wasm32-unknown-unknown/release/ferrocad_occt_wasm.wasm \
  | grep -E '\(import|\(export'
wasm-tools dump target/wasm32-unknown-unknown/release/ferrocad_occt_wasm.wasm \
  > /tmp/occt-dump.txt
wasm-opt -Oz --strip-debug -o /tmp/occt-oz.wasm \
  target/wasm32-unknown-unknown/release/ferrocad_occt_wasm.wasm
brotli -q 11 -o /tmp/occt-oz.wasm.br /tmp/occt-oz.wasm
```

Use three runners:

- **Node** — instantiate with `{}` and call the three exports; assert 40 and
  structured errors.
- **Wasmtime** — a small Rust or CLI runner with the pinned version and `Config`
  flags; assert the same, plus `increment_epoch()` cancellation on a long
  operation.
- **Headless Chrome** — `instantiateStreaming` from a local HTTP server that
  sends `Content-Type: application/wasm`, `Content-Encoding: br`, and an
  immutable cache header; assert the same.

### 1.6 Acceptance

- One arm wins on both Wasmtime and headless Chrome.
- The winning arm has no deprecation-blocking warning from the pinned
  LLVM/wasm-opt.
- `manifest.json` records `wasm_eh` and the exact toolchain.
- Foreign-edge and null-handle cases return structured errors without trapping.
- The winner is documented in `occt-wasm-spec-v2.md` and a short research note.

If no arm passes, stop and revisit the kernel build strategy; do not paper over a
trap with a host-side catch.

## 2. Spike #2 — `ferrocad_wasm` stub & SIMD audit (timebox: 2 days)

### 2.1 Question

Which symbols must stay statically linked inside the freestanding kernel, and
which become explicit host imports? Can the final module have zero
`wasi_snapshot_preview1.*` imports and only the documented `abort`/`log` imports?

This is blocking because it decides the `ferrocad_wasm` API, the host `Linker`,
the browser import object, and the "no WASI polyfill" claim.

### 2.2 Inputs

- `crates/ferrocad_wasm` — current 13 link-time stubs.
- `crates/ferrocad_occt_wasm` — current `cdylib` smoke test.
- `crates/ferrocad_addon` — memory convention, not the kernel call direction.
- OCCT 8.0.x artifacts and the pinned wasi-sdk/LLVM toolchain.
- `ferrocad/docs/project/research/web-wasm-host.md` §5 and §9.

### 2.3 Method

1. Build the minimal kernel with the current stubs and no extra imports.
2. Extract the import list with `wasm-tools print`, `wasm-objdump -x`, or
   `WebAssembly.Module.imports`.
3. Classify every symbol into:
   - **static** — pure compute, allocator, math, memory; stays inside the module;
   - **host** — abort, log, time, environment, filesystem, process exit; becomes
     an explicit import with a documented contract;
   - **remove** — not reached on the supported path and safe to drop.
4. For each host symbol, define the exact behavior. The current stubs use
   `EBADF`/`ENOENT` for files, an empty environment, zero for `clock_time_get`,
   and a trap for `proc_exit`.
5. Rebuild and repeat until the import list is stable and contains no
   `wasi_snapshot_preview1.*` entries.
6. Add a CI assertion that fails if a WASI import appears or if an
   undocumented import is added.
7. Re-run the box → fillet → tessellate smoke test and the conformance cases.

### 2.4 Measurements to record

| Metric | Why |
| --- | --- |
| Import list before/after | The core acceptance gate |
| Stub count and retained symbols | `ferrocad_wasm::install()` contract |
| Raw/optimized/Brotli size | Stub code cost |
| Behavior of file/time/env/exit stubs | No hidden filesystem or clock dependence |
| Link failures for new OCCT entry points | Coverage risk |
| Whether OCCT objects contain SIMD | Determines whether `-msimd128` helps |
| Whether `wasm-opt` changes the import list | Toolchain interaction |

### 2.5 Acceptance

- The final module has **zero** `wasi_snapshot_preview1.*` imports.
- Only the documented imports remain (target: `abort`/`log`; anything else needs
  a manifest entry and a host implementation).
- `ferrocad_wasm::install()` retains every stub the link needs; removing it
  reintroduces the imports.
- The box/fillet path still returns 40 triangles under Node, Wasmtime, and
  headless Chrome.
- File APIs report `EBADF`/`ENOENT`; no code path silently opens a file.
- CI fails on a new undocumented import.
- The classification table and final stub set are checked in.

### 2.6 Deliverables

- A classification table in `ferrocad/docs/project/research/ferrocad-wasm-stubs.md`
  (or an equivalent note in this repository).
- Updated `crates/ferrocad_wasm` and its README/contract comments.
- A CI test that inspects the final module's imports:
  `tools/wasm_imports.py --check` in the `wasm` job (zero imports, documented
  exports), with `tools/test_wasm_imports.py` covering the linter.
- A note in `occt-wasm-spec-v2.md` resolving whether a non-WASI libc build is
  required (expected: no; the link-time stubs are the mechanism, unless a new
  OCCT entry point makes them untenable).

## 3. Shared harness and artifacts

### 3.1 Kernel exports

Extend the smoke test with the two error exports before running Spike #1; keep
the existing exports for the baseline:

```text
occt_init
filleted_box_triangles
foreign_edge_error
null_handle_error
```

### 3.2 Runners

| Runner | What it proves |
| --- | --- |
| Node 22 (`WebAssembly` + empty imports) | Module is genuinely freestanding |
| Wasmtime (pinned) | Desktop host, epoch cancellation, SIMD |
| Headless Chrome | Web host, streaming instantiation, worker isolation |

### 3.3 Artifact naming

Use one naming scheme across the spikes and `ferrocad/occt-dist`:

```text
occt-8.0.x-wasm32-unknown-unknown-<eh>-<abi>.wasm
occt-8.0.x-wasm32-unknown-unknown-<eh>-<abi>.wasm.br
```

Keep the raw, optimized, and Brotli files plus their SHA-256 digests.

## 4. Order, timebox, and exit

| Order | Spike | Timebox | Exit |
| --- | --- | --- | --- |
| 1 | EH matrix | 3 working days | Winning arm, manifest field, no traps |
| 2 | Stub audit | 2 working days | Zero WASI imports, CI assertion, documented imports |

Run Spike #1 first: the EH choice changes the object files and therefore the
import list that Spike #2 audits.

**2026-12-02 outcome:** Spike #2 met its exit, including the CI import gate
(`tools/wasm_imports.py --check`, plus the `--features spike` export check).
Spike #1's legacy arm is browser-only; the Binaryen 133+ `--translate-to-exnref`
bridge passes Wasmtime 51, Chrome 157, and Node 25, with Node 22 as a V8 caveat.
The native libc++abi/OCCT `exnref` rebuild remains Phase 1 work. See the results
document.

## 5. Decision log

Record one row per spike in the PR or a `docs/project/record/` note:

| Date | Spike | Arm/result | Evidence | Decision | Follow-up |
| --- | --- | --- | --- | --- | --- |
| 2026-12-02 | EH matrix | Legacy EH: Node 22 / Chrome 157 pass; Wasmtime 51/40/35/29 fail | `legacy_exceptions feature required for try instruction`; Wasmtime 35's `-W legacy-exceptions` still rejects the module | Not usable for the desktop host | Legacy kernel stays web-only |
| 2026-12-02 | EH matrix | Exnref via Binaryen 133+ `--translate-to-exnref`: Wasmtime 51, Chrome 157, Node 25 pass | `spike_run` = `40 / 1 / 3 / 1 / 40`; Node 22 fails `expected (ref exn), got exnref` | `wasm_eh = exnref`; the bridge is the interim desktop path | Native exnref + SIMD rebuild in Phase 1 |
| 2026-12-02 | Stub audit | Zero imports; 13 WASI symbols are exports | `WebAssembly.Module.imports` empty; STEP pulls `path_filestat_get`, now stubbed | Empty import allowlist; keep `ferrocad_wasm::install()` | CI gate: `tools/wasm_imports.py --check` in the `wasm` job |

## 6. References

- [`occt-wasm-spec-v2.md`](../occt-wasm-spec-v2.md) — the target specification.
- [`occt-wasm-spike-results.md`](../occt-wasm-spike-results.md) — measured
  baseline, stub/SIMD audit, and the Wasmtime/legacy-EH finding.
- `ferrocad/docs/project/research/web-wasm-host.md` — sizes, imports, WASI shim.
- `ferrocad/docs/project/research/occt-8-upgrade.md` — OCCT 8 wasm baseline.
- `ferrocad/docs/project/record/tasks/wasm-shell.md` — browser host milestones.
- `ferrocad/crates/ferrocad_wasm` — current stubs.
- `ferrocad/crates/ferrocad_occt_wasm` — current smoke test.
- `ferrocad/crates/ferrocad_addon` — memory contract precedent.
- `ferrocad/crates/ferrocad_shell_wasm` — current `wasmi` addon host.
- Wasmtime: <https://wasmtime.dev/>
- Binaryen: <https://github.com/WebAssembly/binaryen>
