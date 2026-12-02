# FerroCAD WebAssembly Kernel & Host Specification (v2)

*Status: Spike #2 pass; Spike #1 exnref bridge pass (Wasmtime 51, Chrome 157,
Node 25; Node 22 V8 rejects it). Target: OCCT 8.0.x /
`wasm32-unknown-unknown`. Hand-written; edit directly. Last reviewed
2026-12-02.*

This specification defines how FerroCAD builds, verifies, packages, and executes
its OpenCASCADE (OCCT) geometry kernel as WebAssembly across desktop
(`fc-occt-wasm-host`) and web (`fc-occt-wasm-web`), without requiring a C++
toolchain on consumer machines, Emscripten on the web, or WASI polyfills in the
browser.

*Scope: this spec spans the FerroCAD workspace. Documentation lives in
`ferrocad_occt_cxx/docs/`; implementation lives in
`ferrocad/crates/ferrocad_occt_wasm` and `ferrocad/crates/ferrocad_wasm`.*

The blocking implementation decisions are in
[`occt-wasm-spikes.md`](occt-wasm-spikes.md); measured results are in
[`occt-wasm-spike-results.md`](occt-wasm-spike-results.md). Do not commit the
CI matrix or the crate code until both spikes have a recorded winner.

> **Spike result (2026-12-02):** the legacy-EH kernel fails on Wasmtime 51, but
> Binaryen's `--translate-to-exnref` pass produces a module that passes Wasmtime
> 51, Chrome 157, and Node 25 (`40 / 1 / 3 / 1 / 40`, STEP = 12). Node 22's older
> V8 rejects the translated types. Spike #2 passed: zero imports, no SIMD in the
> current archives, and structured errors for foreign-edge/null-handle cases.
> A native `exnref` + SIMD rebuild of OCCT and libc++abi is still Phase 1 work.

## 0. Current state and terminology

"Freestanding" in this document means **the final module has zero WASI imports
and runs with an empty import object**. It does not necessarily mean OCCT was
compiled against a non-WASI libc. Today:

- OCCT is cadrum's prebuilt 8.0.1 archive built with wasi-sdk 33 as
  `wasm32-wasip1`, with legacy wasm EH. The interim desktop path is the
  `--translate-to-exnref` post-link pass (Binaryen 133+).
- `crates/ferrocad_wasm` defines the `wasi_snapshot_preview1` symbols the link
  leaves undefined (13 for the core path, plus `path_filestat_get` for STEP), so
  the shipped module has no imports.
- `crates/ferrocad_occt_wasm` is a `cdylib` smoke test (`occt_init`,
  `filleted_box_triangles`), not yet the `OcctWasmBackend` / `OcctWebBackend`.
- `crates/ferrocad_shell_wasm` hosts addon bundles with `wasmi` and fuel
  metering. That is the addon host, not the OCCT kernel host.

The v2 target is a first-party freestanding module built from
`ferrocad/occt-dist`. Spike #2 decides whether the existing link-time stubs are
the final mechanism or whether a different libc/exception strategy is needed.

### 0.1 Host distinction: `wasmi` today, Wasmtime for the kernel

`ferrocad_shell_wasm` hosts user addons with **`wasmi`** and fuel metering. That
is the addon host, not the OCCT kernel host.

Wasmtime is a **new dependency for the kernel host, not a replacement for
`wasmi`**: `ferrocad_occt_wasm` introduces `wasmtime` only on desktop
(`#[cfg(not(target_arch = "wasm32"))]`), for native JIT/AOT speed, `wasm_simd`,
`epoch_interruption`, built-in AOT caching, and optional Component Model
support. `ferrocad_shell_wasm` remains on `wasmi` unless a later decision
consolidates both hosts.

Dependency note: Wasmtime is Apache-2.0 with the LLVM exception, and adds a
non-trivial compile-time and binary-size footprint (roughly 15–20 MB as an
estimate; measure it). It must be gated behind `fc-occt-wasm-host` so
`fc-occt-native-*` and `fc-occt-wasm-web` builds never pull it.

## 1. Design constraints and crate boundaries

### 1.1 Layering invariance

`ferrocad_core` (Layer 4) and `ferrocad_part` / `PartEngine` stay 100% pure Rust
above `ferrocad_geom::GeometryBackend`. `ferrocad_occt` (Layer 3) implements
`GeometryBackend`. `ferrocad_occt_wasm` is the crate home for the WASM backend
implementations (`OcctWasmBackend`, `OcctWebBackend`).

| Crate | Layer / job | WASM role |
| --- | --- | --- |
| `ferrocad_core`, `ferrocad_part`, `PartEngine` | Layer 4 CAD semantics | pure Rust, no C++ |
| `ferrocad_geom` | `GeometryBackend` trait | pure Rust |
| `ferrocad_occt` | Layer 3 safe API / Part semantics | pure Rust |
| `ferrocad_occt_wasm` | WASM backends | `OcctWasmBackend` / `OcctWebBackend` |
| `ferrocad_occt_cxx` | Layer 2A native cxx bridge | native only |
| `ferrocad_addon` | addon ABI memory convention | reused, direction reversed |
| `ferrocad_wasm` | link-time WASI stubs | retained by `install()` |
| `ferrocad_occt_dist` | manifests, download, verification | shared tooling |

### 1.2 Single freestanding WASM target

The final artifact is a bare `wasm32-unknown-unknown` module. OCCT objects may
still be built with `wasi-sdk` (`wasm32-wasip1`) and linked through
`ferrocad_wasm` stubs; the shipped module has no WASI runtime imports and no
Emscripten JS glue. It must instantiate with `{}` (or only the
manifest-documented imports) on Wasmtime and in a browser.

### 1.3 Zero Wasmtime in the browser

`wasmtime` is compiled only for `#[cfg(not(target_arch = "wasm32"))]`. Browser
builds execute natively on V8 / SpiderMonkey / JavaScriptCore. Do not put
`wasmtime` in a dependency graph that is compiled for `wasm32`.

### 1.4 Memory contract reuse, call direction reversed

The kernel boundary reuses `ferrocad_addon`'s `(ptr, len)` and packed-u64
conventions and its allocator, not its guest-imports-host `ferrocad.call`
direction. The kernel boundary runs in the opposite direction: **host calls
guest** (`invoke(op_id, req_ptr, req_len)`), with the guest exporting
`alloc`/`dealloc`.

`ferrocad_addon` today provides `alloc`, `dealloc`, `respond`, `read`, and the
`ferrocad.call` import. The kernel ABI reuses the first four conventions and
adds `invoke`; it does not use `ferrocad.call`.

### 1.5 First-party provenance

No third-party prebuilt binaries. Official `.wasm` artifacts are built from
pinned `ferrocad/occt` source hashes in FerroCAD CI and signed with GitHub
Artifact Attestations. Runtime loaders fail closed on a policy mismatch.

## 2. Artifact build and provenance

### 2.1 Compilation profile

| Parameter | Value | Rationale |
| --- | --- | --- |
| Final module target | `wasm32-unknown-unknown` | Module-level freestanding (zero WASI imports); runs identically on Wasmtime and browsers |
| OCCT object build | `wasi-sdk` (`wasm32-wasip1`) + `ferrocad_wasm` stubs | Proven path; stubs satisfy `wasi-libc` symbols at link time |
| Toolchain | Digest-pinned LLVM + wasm-opt cross image | Prevents silent ABI/EH encoding drift between CI builds |
| C++ standard | C++17 | Required by OCCT 8.0.x |
| SIMD | `-msimd128` | Enables 128-bit WASM SIMD for the bridge/Rust side; the current OCCT archives contain no SIMD, so `simd128` is **false** until the `ferrocad/occt-dist` rebuild |
| Exception handling | `exnref` | Native `exnref` in the Phase 1 rebuild; `--translate-to-exnref` (Binaryen 133+) is the interim bridge for existing legacy archives |
| CI acceleration | `BUILD_USE_PCH=ON` + `sccache` | Keeps the OS/WASM matrix cheap on OCCT patch releases |
| Stubs | `ferrocad_wasm` | Resolves pure-compute libc/malloc/math symbols internally; final module has **zero** host imports. New OCCT entry points may need new stubs (STEP needed `path_filestat_get`) |
| Size optimization | `--gc-sections`, `wasm-opt -Oz`, symbol strip, Brotli `-q 11` | Shrinks the payload and speeds AOT compilation |

`-msimd128` on the bridge does not retroactively vectorize C++ objects built
without it. The spike records whether the OCCT archives contain SIMD and whether
enabling Wasmtime SIMD changes anything.

### 2.2 Baseline measurements

These measurements come from the current prebuilt wasm32-wasip1 kernel, not the
v2 freestanding rebuild. They are the baseline for the spikes, not acceptance
targets.

| Artifact | Bytes | Notes |
| --- | ---: | --- |
| debug `cdylib` | 39,299,928 | ~21 MB of DWARF |
| release `cdylib` | 14,791,735 | 3m50s in the container |
| release + `wasm-opt -Oz --strip-debug` | 10,402,652 | returns 40 triangles |
| 13-WASI-stub shim + `wasm-opt -Oz` | 10,387,989 | zero imports; returns 40 |
| shim + wasm-bindgen (`--target web`) | 13,468,796 | `_bg.wasm`; only `wbg` imports |

Current facts from the research record:

- 13 `wasi_snapshot_preview1` imports; the box → fillet → tessellate path makes
  **zero** calls to them.
- 61 cxx bridge translation units; `wasm32` checks took 2m40s and 2m48s.
- `wasm-opt` is not in the cross image; binaryen 120 was installed separately.
- Brotli transfer size was not measured offline.

References: `ferrocad/docs/project/research/web-wasm-host.md` §5 and §9,
`ferrocad/docs/project/research/occt-8-upgrade.md` §2.2, and
`ferrocad/docs/project/record/tasks/wasm-shell.md`.

### 2.3 Provenance and manifest

Every release publishes the `.wasm`, `.wasm.br`, a Sigstore attestation bundle
(`actions/attest`), and a machine-readable `manifest.json`:

```json
{
  "occt_version": "8.0.1",
  "target": "wasm32-unknown-unknown",
  "abi_version": 1,
  "simd128": false,
  "wasm_eh": "exnref",
  "memory64": false,
  "toolkits": [
    "TKernel", "TKMath", "TKBRep", "TKTopAlgo", "TKPrim",
    "TKBO", "TKFillet", "TKMesh", "TKDESTEP"
  ],
  "sha256_wasm": "<hex>",
  "sha256_br": "<hex>"
}
```

Downstream `build.rs` and runtime loaders must fail closed if the attestation
does not match FerroCAD's pinned repository and workflow identity. The toolkit
list is illustrative; the final list is the link closure selected by the bundle
features.

### 2.4 Distribution

- Native and WASM artifacts are produced by `ferrocad/occt-dist` from pinned
  `ferrocad/occt` tags.
- Publish to GitHub Releases with `actions/attest-build-provenance` plus a
  custom `actions/attest` predicate (OCCT tag, toolkits, compiler, flags).
- For browsers, mirror the same bytes to a stable CDN/Pages path with immutable
  content hashes. GitHub Releases is the provenance origin, not necessarily the
  browser origin; release URLs redirect and do not have ideal CORS/caching
  behavior for `instantiateStreaming`.
- Browsers cannot verify Sigstore at runtime. Verify at publish/CI time and pin
  content hashes in the app or npm manifest. Runtime attestation verification is
  a native/CLI feature.

## 3. Module ABI and memory contract

### 3.1 Lifecycle and initialization

Every freshly instantiated instance must invoke the exported
`__wasm_call_ctors()` exactly once before any geometry operation. Dropping a
Wasmtime `Store` (desktop) or terminating the Kernel Web Worker (web) reclaims
the C++ heap and linear memory in one operation.

### 3.2 Host-calls-guest transport

The guest exports:

```text
alloc(len: u32) -> u32
dealloc(ptr: u32, len: u32)
invoke(op_id: u32, req_ptr: u32, req_len: u32) -> u64   // (ptr << 32) | len
```

The response is a packed `u64` in the guest's memory, matching
`ferrocad_addon`'s byte-packing convention. The host copies it out and calls
`dealloc`.

### 3.3 No borrowed linear memory

Host code must never retain a Rust slice or a JS `Uint8Array` view across a WASM
call: `memory.grow` invalidates the base pointer. All reads and writes copy
across the boundary.

### 3.4 Opaque shape arena

`TopoDS_Shape` objects never leave WASM linear memory. The guest maintains an
arena indexed by `ShapeId(u32)`. Dropping a Rust `ShapeHandle` enqueues
`drop_shape(id)`.

### 3.5 Exception containment

Every C++ entry point catches `Standard_Failure` (via WASM EH or the Spike #1
fallback shim) and serializes a structured error into the return buffer:

```text
OcctError { operation, kind, message, occt_class }
```

An uncaught C++ exception must never trap the host. The conformance suite checks
a foreign edge passed to `MakeFillet::Build` and a null-handle dereference.

### 3.6 Host trait is intentionally `!Send`

Browser `js_sys::WebAssembly::Instance` handles are `!Send` and `!Sync`, so the
internal host trait is not bounded on `Send`. Cross-thread communication happens
above it via channels or `postMessage`.

```rust
/// Worker-confined WASM module runner (intentionally `!Send`).
/// Cross-thread communication happens above this trait via channels / postMessage.
pub trait WasmModuleHost {
    fn alloc(&mut self, len: u32) -> Result<u32, HostError>;
    fn dealloc(&mut self, ptr: u32, len: u32);
    fn write_bytes(&mut self, ptr: u32, data: &[u8]) -> Result<(), HostError>;
    fn read_bytes(&self, ptr: u32, len: u32) -> Result<Vec<u8>, HostError>;
    fn invoke(&mut self, op_id: u32, req_ptr: u32, req_len: u32) -> Result<(u32, u32), HostError>;
}
```

## 4. Desktop execution model (`fc-occt-wasm-host` via Wasmtime)

> **Bridge, not a permanent split:** the current OCCT 8.0.1 kernel uses legacy
> EH and Wasmtime rejects it. Use Binaryen 133+ `--translate-to-exnref` as the
> interim desktop bridge; the native `exnref` rebuild from Phase 1 remains the
> target. Node 22's V8 rejects the translated types; Node 25+ passes.

### 4.1 Shared process-wide engine

FerroCAD initializes one `Arc<wasmtime::Engine>` per process, shared across OCCT
and any user plugins:

```rust
let mut config = wasmtime::Config::new();
config
    .cache_config_load_default()?   // built-in safe AOT disk cache
    .wasm_simd(true)                // matches -msimd128
    .epoch_interruption(true)       // clean cancellation and plugin timeouts
    .component_model(true);         // WIT plugins alongside core OCCT modules
```

No manual `Module::deserialize`: rely on `cache_config_load_default()` so
Wasmtime owns cache invalidation without `unsafe`. OCCT uses a Core `Linker` with
only the `ferrocad_wasm` imports. Plugins use isolated linkers with explicit
capability grants.

### 4.2 Dedicated worker thread ownership

`wasmtime::Store` is owned exclusively by a dedicated OS worker thread:

```text
UI / app threads
  ├─ GeometryCommand over mpsc ──► OCCT worker thread
  │                                  ├─ owns Store<OcctState> + Instance
  │                                  ├─ runs WasmtimeHost::invoke()
  │                                  └─ replies via oneshot
  └─ Cancel calls engine.increment_epoch() (interrupts a hung fillet/boolean)
```

- Default 32-bit linear memory caps at 4 GB; configure `StoreLimits` per
  document.
- Desktop-only Memory64 builds may lift that limit later; the web spec stays
  32-bit.
- Third-party plugins run in separate Stores with strict `StoreLimits` (for
  example 64–256 MB) and mandatory epoch deadlines.
- The existing addon host (`ferrocad_shell_wasm`) uses `wasmi` with fuel
  metering. That is a separate host; the OCCT kernel host uses Wasmtime. Decide
  later whether addons migrate to Wasmtime.

## 5. Web execution model (`fc-occt-wasm-web`, zero Wasmtime)

### 5.1 Split worker topology

Browsers have no `epoch_interruption`; the only way to abort a hung OCCT boolean
or fillet is `worker.terminate()`. To make cancellation safe, the OCCT kernel
runs in its own Kernel Worker, isolated from the Document Core:

```text
Browser main thread (UI + GPUI WebGL2/WebGPU viewport)
  ├─ renders UI and meshes (zero-copy Transferable ArrayBuffers)
  └─ postMessage ──► Document Worker (Rust → wasm32: ferrocad_core + PartEngine)
                       │  owns feature tree, parameters, document state
                       └─ MessageChannel ──► Kernel Worker
                                               ├─ BrowserWasmHost (!Send)
                                               └─ instantiates core.wasm.br
```

Cancellation: the Document Worker calls `kernelWorker.terminate()`, spawns a
fresh Kernel Worker (fast from the browser's HTTP/compiled cache), and
rehydrates only the shapes it needs from the feature tree or BRep cache. The
document is never lost.

Two WASM instances: the browser runs the Rust host app/document worker and the
standalone OCCT kernel module separately, unlike today's statically linked
71 MB cdylib.

### 5.2 HTTP delivery and streaming instantiation

Serve `.wasm.br` with all three headers:

```http
Content-Type: application/wasm
Content-Encoding: br
Cache-Control: public, max-age=31536000, immutable
```

Transparent HTTP Brotli decoding preserves streaming compilation only when
`Content-Type: application/wasm` is present. Meshes returned from
`BrowserWasmHost` are copied into an `ArrayBuffer` and transferred via
`postMessage(buffer, [buffer])` (zero-copy transfer). WIT plugins are transpiled
at publish time via `jco transpile` and run in isolated Web Workers.

## 6. Bundle strategy

Separate WASM instances have separate linear memories and C++ heaps, so
`TopoDS_Shape*` pointers cannot cross module boundaries.

### 6.1 Phase 1 (default): one optimized kernel module

Compile all enabled OCCT toolkits into one standalone freestanding `.wasm`
kernel module, instantiated separately from the Rust host app, then apply
`--gc-sections`, `wasm-opt -Oz`, symbol stripping, and Brotli `-q 11`.

Advantages: no TKernel/TKBRep duplication, no BRep serialization overhead, one
`__wasm_call_ctors` call.

### 6.2 Phase 2 (optional escape hatch): independent program bundles

Only if `TKDESTEP` or `TKHLR` pushes initial browser Time-to-Interactive past the
payload budget:

- split `io-step.wasm.br` and `hlr.wasm.br` as independent programs, not shared
  libraries;
- contract: `io-step.wasm` reads STEP bytes and emits OCCT BinTools BRep bytes;
  `core.wasm` parses those bytes into its active shape arena;
- lifecycle: on desktop, a short-lived Store dropped immediately after import;
  on web, a temporary sub-worker using the §5.1 pattern, terminated after
  import;
- accepted tradeoff: each secondary bundle statically duplicates
  TKernel/TKMath/TKBRep and incurs one BinTools serialize/parse round-trip per
  import.

The `fc-occt-bundle-*` features select which toolkits are compiled into the
module(s). They are not a promise that every bundle is a separate file.

Measured payload with STEP: **3.53 MB Brotli** (15.08 MB `wasm-opt -Oz`),
compared with 2.73 MB Brotli without STEP. That is still inside the 3.5–5 MB
target, so Phase 2 split bundles are **not required yet**; keep STEP-heavy TTI
measurements before committing to `io-step.wasm`.

## 7. Conformance and acceptance gates

Every release of the freestanding WASM kernel must pass `occt-conformance` on
both `fc-occt-wasm-host` (Wasmtime) and `fc-occt-wasm-web` (headless Chrome):

- **Primitives and tessellation:** six-face box, exact 12-triangle tessellation.
- **Modeling:** fillet, chamfer, boolean fuse/cut on valid solids.
- **Stream I/O:** in-memory STEP (`ReadStream`/`WriteStream`) and BRep
  (`BinTools`) round-trips with zero filesystem access.
- **Error containment:** foreign edge passed to `MakeFillet::Build` and a
  null-handle dereference return structured `Err(OcctError)` without trapping.
- **Cancellation:** Wasmtime `engine.increment_epoch()` aborts a hung operation;
  web `kernelWorker.terminate()` aborts, respawns, and preserves Document Core
  state.
- **Payload budget:** CI tracks and enforces the maximum compressed `.wasm.br`
  size per release.
- **Imports:** final module has zero `wasi_snapshot_preview1.*` imports. New
  OCCT entry points must re-run the audit; `tools/wasm_imports.py --check` (in
  the `wasm` CI job) fails on any undocumented import or missing spike export,
  and a new symbol is stubbed in `ferrocad_wasm` (the STEP path added
  `path_filestat_get`).

## 8. Blocking pre-implementation spikes

Before committing CI or crate code:

- **Spike #1 — WASM exception handling matrix:** `exnref` vs legacy EH vs
  disabled + shims; build, link, run on the pinned Wasmtime and headless Chrome;
  lock `manifest.json`'s `wasm_eh`.
- **Spike #2 — `ferrocad_wasm` stub audit:** classify every stubbed symbol as
  static pure-compute/allocator versus host import; drive the final module to
  zero WASI imports; document the allowed imports.

See [`occt-wasm-spikes.md`](occt-wasm-spikes.md) for the matrix, commands,
measurements, acceptance criteria, and deliverables.

**Outcome (2026-12-02):** Spike #2 passed. Spike #1's legacy arm is browser-only;
Binaryen 133+ `--translate-to-exnref` passes Wasmtime 51, Chrome 157, and Node
25, while Node 22's older V8 rejects the translated types. A native `exnref` +
SIMD rebuild remains Phase 1 work. See
[`occt-wasm-spike-results.md`](occt-wasm-spike-results.md) for sizes, commands,
and the exact errors.

## 9. Open decisions

1. **EH encoding (resolved):** `wasm_eh = exnref`. Use Binaryen 133+
   `--translate-to-exnref` as the interim bridge for legacy archives; complete
   the native libc++abi/OCCT rebuild in Phase 1 to remove the Node 22 caveat.
2. **SIMD (resolved for the current kernel):** the prebuilt OCCT archives
   contain no SIMD; `simd128 = false`. Rebuild with `-msimd128` in
   `ferrocad/occt-dist` before claiming a SIMD win.
3. **Imports (resolved):** the final module has zero host imports. Keep the
   allowlist empty; stub new WASI symbols (STEP added `path_filestat_get`).
4. Node 22 support for the translated module is not required; document Node 25+
   as the minimum for `fc-occt-wasm-host` across Node and Chrome.
5. Pinned Wasmtime version and whether addons migrate from `wasmi` to Wasmtime.
6. Web payload budget: the single module with STEP is 3.53 MB Brotli; defer split
   bundles until TTI says otherwise.
7. Cancellation and rehydration semantics for the Kernel Worker.
8. `wasm-opt` version: use Binaryen **133+** for `--disable-compact-imports` and
   the working `--translate-to-exnref` output.
9. Brotli tooling and reproducible compression settings.

## 10. References

FerroCAD workspace:

- [`occt-wasm-spike-results.md`](occt-wasm-spike-results.md) — measured results
- `ferrocad/crates/ferrocad_addon` — addon ABI memory convention
- `ferrocad/crates/ferrocad_wasm` — link-time WASI stubs
- `ferrocad/crates/ferrocad_occt_wasm` — current cdylib smoke test
- `ferrocad/crates/ferrocad_occt` — `GeometryBackend` implementation
- `ferrocad/crates/ferrocad_geom` — `GeometryBackend` trait
- `ferrocad/crates/ferrocad_shell_wasm` — current `wasmi` addon host
- `ferrocad/docs/project/research/web-wasm-host.md` — measurements and WASI
  shim analysis
- `ferrocad/docs/project/research/occt-8-upgrade.md` — OCCT 8 wasm kernel
  baseline
- `ferrocad/docs/project/record/tasks/wasm-shell.md` — browser host milestones

External:

- Wasmtime: <https://wasmtime.dev/>
- Binaryen / `wasm-opt`: <https://github.com/WebAssembly/binaryen>
- SLSA: <https://slsa.dev/>
- GitHub Artifact Attestations:
  <https://docs.github.com/en/actions/security-for-github-actions/using-artifact-attestations>
