# FerroCAD WebAssembly Kernel & Host Specification (v2)

*Status: Phase 0 closed, Phase 1 released, Phase 2 in progress. Target: OCCT
8.0.x / `wasm32-unknown-unknown`. Hand-written; edit directly. Last reviewed
2026-12-03.*

This specification defines how FerroCAD builds, verifies, packages, and executes
its OpenCASCADE (OCCT) geometry kernel as WebAssembly across desktop
(`fc-occt-wasm-host`) and web (`fc-occt-wasm-web`), without requiring a C++
toolchain on consumer machines, Emscripten on the web, or WASI polyfills in the
browser.

*Scope: this spec spans the FerroCAD workspace. Documentation lives in
`ferrocad_occt_cxx/docs/`; implementation lives in
`ferrocad/crates/ferrocad_occt_wasm` and `ferrocad/crates/ferrocad_wasm`; the
artifacts come from [`ferrocad/occt-dist`](https://github.com/ferrocad/occt-dist).*

The pre-implementation spikes that shaped the decisions below are closed: the
plan is archived in [`archive/occt-wasm-spikes.md`](archive/occt-wasm-spikes.md)
and the measurements are in
[`occt-wasm-spike-results.md`](occt-wasm-spike-results.md).

> **Spike result (2026-12-02):** the legacy-EH kernel fails on Wasmtime 51, but
> Binaryen's `--translate-to-exnref` pass produces a module that passes Wasmtime
> 51, Chrome 157, and Node 25 (`40 / 1 / 3 / 1 / 40`, STEP = 12). Node 22's older
> V8 rejects the translated types. Spike #2 passed: zero imports, no SIMD in the
> cadrum archives, and structured errors for foreign-edge/null-handle cases. The
> native `exnref` + SIMD rebuild those spikes called for is now shipped by
> `occt-dist`.

## 0. Current state and terminology

"Freestanding" in this document means **the final module has zero WASI imports
and runs with an empty import object**. It does not mean OCCT was compiled
against a non-WASI libc: OCCT is built with `wasi-sdk` against
`--target=wasm32-wasip1`, and the WASI symbols the link leaves undefined are
definitions in `ferrocad_wasm`.

What exists today:

- **Kernel artifacts come from `ferrocad/occt-dist`** — releases `v8.0.1-r1`,
  `v8.0.2-r1` and `v8.0.2-r2`, built from the pinned upstream tag with
  `wasi-sdk` 33, native `exnref`, `-msimd128`, and rebuilt
  `libc++`/`libc++abi`/`libunwind`. Each release also carries native
  Linux/Windows/macOS prefixes, a `manifest.json` per target, a CycloneDX SBOM
  per artifact, and SLSA build provenance. There is no third-party prebuilt and
  no container image in the chain. **Use `v8.0.2-r2` or later**: the wasm prefix
  in the earlier tags ships a reduced `libc++` that no real C++ consumer can
  link (see §8.2).
- **Consumers fetch a pinned release, not a moving target.**
  `ferrocad/tools/wasm-prepare.sh` downloads the release asset, verifies its
  SHA-256 against the release manifest (`wasm_eh = exnref`), keeps the manifest
  beside the prefix, and exports the wasm32 toolchain (upstream `wasi-sdk` 33,
  pinned per platform by SHA-256) and link flags.
- `crates/ferrocad_wasm` defines the `wasi_snapshot_preview1` symbols the link
  leaves undefined, so the shipped module has no imports. CI enforces it with
  `tools/wasm_imports.py --check`.
- `crates/ferrocad_occt_wasm` is the kernel module: `occt_init`,
  `filleted_box_triangles`, and (behind `--features spike`) the harness exports
  `foreign_edge_error`, `safe_foreign_edge_error`, `null_handle_error`,
  `step_roundtrip_triangles`, `step_error_ptr`/`step_error_len`, and `spike_run`.
- `crates/ferrocad_shell_wasm` hosts addon bundles with `wasmi` and fuel
  metering. That is the addon host, not the OCCT kernel host.

The v2 target is a first-party freestanding module built from `occt-dist` and
linked by `ferrocad_occt_wasm`, driven on desktop by a Wasmtime worker
(§4) and in the browser by the split-worker topology (§5). `occt-dist` ships the
**linkable prefix**; the `.wasm`/`.wasm.br` are produced downstream and
published from this workspace.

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
above `ferrocad_geom::GeometryBackend`. Layer 3 has two **peer** implementations
of that trait: 3A is the native in-process backend (`ferrocad_occt`), and 3B is
the pure-Rust WASM proxy (`ferrocad_occt_wasm_host`) that loads the guest
`.wasm`. Layer 4 never knows which one it received.

| Crate | Layer / job | WASM role |
| --- | --- | --- |
| `ferrocad_core`, `ferrocad_part`, `PartEngine` | Layer 4 CAD semantics | pure Rust, no C++ |
| `ferrocad_geom` | `GeometryBackend` trait (the seam) | pure Rust |
| `ferrocad_occt` | Layer 3A native backend + geometry semantics | pure Rust; compiled into the guest for 3B |
| `ferrocad_occt_wasm_host` | Layer 3B WASM proxy (desktop) | `OcctWasmBackend` over Wasmtime; no C++ |
| `ferrocad_occt_wasm` | Sandboxed guest (bundles 3A/2/1) | `wasm32` cdylib; `alloc`/`dealloc`/`invoke` |
| `ferrocad_occt_wasm_abi` | WASM boundary wire format | shared by guest and hosts |
| `ferrocad_occt_cxx` | Layer 2 native cxx bridge | native only; compiled into the guest for 3B |
| `ferrocad_addon` | addon ABI memory convention | reused, direction reversed |
| `ferrocad_wasm` | link-time WASI stubs | retained by `install()` |
| `ferrocad_occt_dist` | manifests, download, verification | shared tooling |

The guest `.wasm` bundles its own 3A (`ferrocad_occt`), Layer 2
(`ferrocad_occt_cxx`) and Layer 1 (OCCT wasm). The 3B proxy itself links neither
C++ nor OCCT; it only writes `alloc`/`dealloc`/`invoke` requests into the
sandbox. That is why the default build is zero-C++ even though the artifact it
loads is not.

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

No third-party prebuilt binaries. `occt-dist` builds from the **pinned upstream
`Open-Cascade-SAS/OCCT` tag** (`V8_0_2` → commit `83f9abe9…`, tarball SHA-256 in
`occt.lock`) plus a tagged WASI patch queue (`scripts/prepare-occt-wasi.py`);
there is no `ferrocad/occt` fork yet, and the patch queue becomes its
`PATCHES.md` when one exists. Releases are signed with GitHub Artifact
Attestations, and consumers fail closed on the pinned SHA-256 + manifest.

The freestanding `.wasm` is not an `occt-dist` asset: it is linked downstream by
`ferrocad_occt_wasm` against the published prefix, so its provenance is the
prefix manifest plus the workspace build.

## 2. Artifact build and provenance

### 2.1 Compilation profile

| Parameter | Value | Rationale |
| --- | --- | --- |
| Final module target | `wasm32-unknown-unknown` | Module-level freestanding (zero WASI imports); runs identically on Wasmtime and browsers |
| OCCT object build | `wasi-sdk` 33 (`wasm32-wasip1`) + `ferrocad_wasm` stubs | Stubs satisfy `wasi-libc` symbols at link time, so the module needs no WASI host |
| Toolchain | Upstream `wasi-sdk` 33, SHA-256 pinned per platform | No container image; the same SDK revision OCCT was built with, so the bridge and the archives agree on ABI and EH encoding |
| C++ standard | C++17 | Required by OCCT 8.0.x |
| SIMD | `-msimd128` | The `occt-dist` prefix is built with it, so `simd128 = true` and Wasmtime's `wasm_simd` has something to run |
| Exception handling | `exnref` | Native in `occt-dist`; no post-link translation. The Binaryen `--translate-to-exnref` bridge remains only for the archived cadrum baseline |
| Signal conversion | `OCC_CONVERT_SIGNALS` is **not** defined for WASI | OCCT's `OCC_CATCH_SIGNALS` would otherwise expand to `setjmp`; WASI has no signals, and LLVM 22's SJLJ lowering miscompiles at least one caller (an invalid `br_table`). The signal path is compiled out, so no OCCT translation unit needs SJLJ. |
| CI acceleration | `BUILD_USE_PCH=ON` + stamped prefixes | Keeps the matrix cheap on OCCT patch releases (§2.4) |
| Stubs | `ferrocad_wasm` | Resolves pure-compute libc/malloc/math symbols internally; final module has **zero** host imports. New OCCT entry points may need new stubs (STEP needed `path_filestat_get`) |
| Size optimization | `--gc-sections`, `wasm-opt -Oz`, symbol strip, Brotli `-q 11` | Shrinks the payload and speeds AOT compilation |

`-msimd128` on the bridge does not retroactively vectorize C++ objects built
without it. The prefix is now built with SIMD, so the flag is no longer
aspirational — but verify it per release (§2.5).

### 2.2 Sizes and history

The historical baseline (cadrum's legacy-EH tarball) is recorded in
[`occt-wasm-spike-results.md`](occt-wasm-spike-results.md) and the archived
spike plan; it is useful for deltas, not as an acceptance target. Current facts:

| Item | Value |
| --- | --- |
| Wasm prefix tarball (`v8.0.1-r1`) | 44,727,148 B, 48 toolkits, `include/opencascade/`, `lib/libTK*.a` + `libc++`/`libc++abi`/`libunwind` |
| Native prefixes | Linux/Windows/macOS shared, 30–35 MB per tarball |
| Linked `.wasm` | Packaged default module against `v8.0.2-r2`: 15,722,444 B with `wasm-opt -Oz --strip-debug`, 3,614,043 B Brotli (`-q 11`). The spike build is ~24.5 MB raw. |
| Toolchains | `wasi-sdk` 33.0 (`LLVM 22.1.0`, `wasi-libc` 161b3195) |

The `.wasm` is **not** an `occt-dist` asset: the distribution publishes the
linkable prefix and its provenance, and the workspace links it.

### 2.3 Provenance and manifest

Every `occt-dist` release publishes, per target, the prefix tarball, a
`manifest.json`, a CycloneDX 1.6 SBOM, and SLSA build provenance
(`actions/attest-build-provenance`). The manifest is the contract consumers
verify:

```json
{
  "schema": 1,
  "kind": "wasm-prefix",
  "occt_version": "8.0.2",
  "source": { "tag": "V8_0_2", "commit": "83f9abe9…", "sha256": "4b3ecaa5…" },
  "target": "wasm32-unknown-unknown",
  "abi_version": 1,
  "toolchain": { "wasi_sdk": "33.0+m", "llvm_version": "22.1.0", "llvm_commit": "4434dabb…" },
  "modules": ["FoundationClasses", "ModelingData", "ModelingAlgorithms", "DataExchange"],
  "toolkits": ["TKernel", "TKMath", "TKBRep", "TKTopAlgo", "…"],
  "wasm_eh": "exnref",
  "simd128": true,
  "memory64": false,
  "artifacts": [{ "name": "occt-8.0.2-wasm32-unknown-unknown-exnref-abi1.tar.gz", "sha256": "…", "size": 0 }],
  "sboms": [{ "name": "sbom-occt-8.0.2-…cdx.json", "sha256": "…", "size": 0 }]
}
```

`toolkits` is enumerated from the installed prefix at package time, not
declared. Downstream `build.rs` and loaders fail closed: the pinned hash, the
manifest's `artifacts[].sha256`, and the bytes on disk must agree, and
`wasm_eh` must be `exnref`.

The linked module is a **workspace** release, not an `occt-dist` asset. It ships
the raw and Brotli modules plus its own manifest:

```json
{
  "schema": 1,
  "kind": "wasm-kernel",
  "abi_version": 1,
  "occt_version": "8.0.2",
  "target": "wasm32-unknown-unknown",
  "wasm_eh": "exnref",
  "simd128": true,
  "occt_dist": { "release": "v8.0.2-r2", "manifest_sha256": "…" },
  "artifacts": [
    { "name": "ferrocad_occt_wasm.wasm", "sha256": "…", "size": 0 },
    { "name": "ferrocad_occt_wasm.wasm.br", "sha256": "…", "size": 0 }
  ]
}
```

`ferrocad_occt_artifacts` checks the schema, ABI version, target, `wasm_eh` and
the hash/size before `OcctWasmBackend` compiles the bytes. The check is
fail-closed: a mismatch is an error, never a warning.
`tools/package-kernel.sh` builds, optimizes, compresses and writes the manifest;
the `kernel` release job attaches all three files.

### 2.4 Distribution

- `ferrocad/occt-dist` builds five targets per release (wasm32 + Linux/Windows/
  two macOS) from the pinned OCCT tag; release tags are `v<occt>-r<n>`.
- Consumers pin the **tag**, not `latest`, plus the artifact SHA-256, so a newer
  OCCT release cannot silently change what a checkout links.
- Branch CI restores stamped prefixes; release builds pass `cache: false`, so the
  tarballs they attest are compiled in that run.
- The workspace release attaches the linked kernel (`.wasm`, `.wasm.br`, and
  `manifest-kernel-…json`); the host verifies it before Wasmtime compiles it.
- For browsers, mirror the same bytes to a stable CDN/Pages path with immutable
  content hashes. GitHub Releases is the provenance origin, not necessarily the
  browser origin; release URLs redirect and do not have ideal CORS/caching
  behavior for `instantiateStreaming`.
- Browsers cannot verify Sigstore at runtime. Verify at publish/CI time and pin
  content hashes in the app or npm manifest. Runtime attestation verification is
  a native/CLI feature.

### 2.5 Linking a consumer against the prefix

The prefix is static archives, and the order and the *number of times* each
archive is requested decide whether the module links. The rules below are
encoded in `ferrocad_occt_cxx`'s wasm build script; they are recorded here
because they are not obvious and each one was a real failure:

1. **Runtime archives last, and exactly once.** After the OCCT archives, emit
   `-lc++ -lc++abi -lunwind -lc -lsetjmp -lwasi-emulated-{process-clocks,signal,mman,getpid}`
   in that order. The `wasi-emulated-*` and `setjmp` archives pair with the
   `-D_WASI_EMULATED_*` defines and live in the sysroot, not in the prefix
   (`times`, `sigaction`, `mmap`, `getpid`); `libc.a` alone does not satisfy
   them.
2. **Keep them out of the rlib.** `cargo:rustc-link-lib=static=<lib>` bundles
   the archive into the crate's rlib, where it is scanned before the OCCT
   objects that need it. Use `static:-bundle=<lib>`.
3. **Do not request `c++` twice.** `link-cplusplus` (a `cxx` dependency) emits
   its own `-lc++`; rustc deduplicates native libraries, keeping the first
   occurrence, which is the wrong position. Set `CXXSTDLIB` empty and let the
   build script own the `-lc++`.
4. **Prefix first, sysroot second, and never the sysroot's `eh/` directory.**
   `-L <prefix>/lib -L <sysroot>/lib/wasm32-wasip1`; adding `eh/` puts the
   legacy-EH `libc++abi`/`libunwind` ahead of the prefix's modern ones, which is
   exactly what the pre-spike cross image did.
5. **The prefix's `libc++` must be complete.** A reduced build (threads,
   localization or std-streams disabled) drops `ios`/`iostream`/`ostream`/
   `istream`/`locale`/`mutex`, and OCCT's `Standard_Dump` needs
   `std::stringstream`. Check with
   `llvm-nm --defined-only libc++.a | grep basic_ostream`.
6. **OCCT must not define `OCC_CONVERT_SIGNALS` for WASI.** On Unix it turns
   `OCC_CATCH_SIGNALS` into `setjmp()`/`longjmp()` calls in many TUs. WASI has no
   signals, our `OSD_signal` handlers are stubbed, and LLVM 22's SJLJ lowering
   miscompiles `BRepCheck_ParallelAnalyzer` into an invalid `br_table` that both
   Wasmtime and Binaryen reject — so the patch queue gates the definition on
   `CMAKE_SYSTEM_NAME STREQUAL "WASI"` and no OCCT TU calls `setjmp`. The probe
   still builds a `setjmp` case with `-mllvm -wasm-enable-sjlj -lsetjmp`, so the
   toolchain's support is verified for code that genuinely needs it.
7. **Compile the bridge with the same EH encoding.** The consumer's C++ flags
   need `-fwasm-exceptions -fexceptions -mllvm -wasm-use-legacy-eh=false`.
   Without the last one, any weak inline OCCT function the bridge instantiates
   (e.g. `TopoDS_Builder::MakeWire`) is emitted with legacy `try` and the whole
   module is rejected at load time.
8. **Verify, do not assume.** CI links the module and inspects it
   (`tools/wasm_imports.py --check`); the prefix's own probe uses `<sstream>`,
   `std::mutex` and `setjmp` so a regression fails at the artifact, not in a
   consumer.

Runtime note: the module is native `exnref`, so the minimum engines are Node 25+
and Chrome 157+; Node 22's V8 rejects it. Prefer Wasmtime 51 for desktop tests.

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

Every C++ entry point catches `Standard_Failure` (via native `exnref` WASM EH)
and serializes a structured error into the return buffer:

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

> **No translation step.** The `occt-dist` prefix is native `exnref`, which
> Wasmtime 51 loads directly, so the Binaryen `--translate-to-exnref` bridge is
> no longer part of the path. Node 22's V8 rejects `exnref`; the minimum is
> Node 25+/Chrome 157+, and Wasmtime 51 is the desktop test target.

### 4.1 Shared process-wide engine

FerroCAD initializes one `Arc<wasmtime::Engine>` per process, shared across OCCT
and any user plugins:

```rust
let mut config = wasmtime::Config::new();
config
    .cache_config_load_default()?   // built-in safe AOT disk cache
    .wasm_simd(true)                // matches -msimd128
    .epoch_interruption(true);      // clean cancellation and plugin timeouts
```

No manual `Module::deserialize`: rely on `cache_config_load_default()` so
Wasmtime owns cache invalidation without `unsafe`. The Component Model is **not**
enabled yet: addons stay on `wasmi` (§0.1), and `component-model` adds compile
time and binary size. Turn it on when the first WIT plugin is scheduled, in a
separate `Engine`/`Linker` from the core OCCT module. OCCT uses a Core `Linker`
with only the `ferrocad_wasm` imports; plugins use isolated linkers with explicit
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

- **Traps and panics are host errors.** A guest out-of-bounds access, stack
  overflow, `unreachable`, `proc_exit` or epoch interruption becomes a wasm trap;
  Wasmtime's guard pages and signal handler convert the native fault without
  terminating the process. A panic in a host call is caught and returned as
  `HostError::Panic`. Both are *fatal* to the instance: the worker breaks out of
  its loop, `OcctWasmBackend` retires it and advances a worker generation, and
  the next call transparently spawns a fresh instance. Shapes leased from the
  dead instance are rejected with `HostError::StaleShape` (their ids belong to
  an arena that no longer exists, and a fresh instance may reuse those ids), so
  callers must rehydrate them from the document. `Memory`/`Kernel`/`Protocol`
  errors are *not* fatal and leave the instance in service.
  Host-level faults outside the wasm regions are outside this guarantee.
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
- **Fault containment:** a guest out-of-bounds/stack-overflow/`unreachable`/
  `proc_exit` trap, an epoch interruption, or a host-call panic becomes a
  `HostError`; the process survives, the worker retires, and the next call
  starts a fresh instance. Shape handles from the discarded instance return
  `HostError::StaleShape` and must be rehydrated from the document; rehydration
  is caller-owned, not transparent. A native kernel has no such boundary; this
  is a WASM-host property.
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

## 8. Spikes (closed) and current blockers

### 8.1 Closed spikes

The pre-implementation spikes met their exit criteria on 2026-12-02 and no
longer gate implementation. The plan is archived — do not execute from it — in
[`archive/occt-wasm-spikes.md`](archive/occt-wasm-spikes.md); the measurements
are in [`occt-wasm-spike-results.md`](occt-wasm-spike-results.md).

| Spike | Outcome | Locked decision |
| --- | --- | --- |
| EH matrix | `exnref` wins; the legacy arm is browser-only (Wasmtime 51/40/35/29 reject it). Binaryen 133+ `--translate-to-exnref` was the interim desktop bridge. | `wasm_eh = exnref`, native in `occt-dist` |
| Stub and SIMD audit | Zero imports; the cadrum archives carried no SIMD (the `occt-dist` rebuild added it) | Empty import allowlist, one optimized module |

### 8.2 Blockers

**Closed in `occt-dist` `v8.0.2-r2` (2026-12-03):**

1. ✅ **Runtime completeness.** The runtimes now mirror wasi-sdk 33's own
   `wasm32-wasip1` configuration (threads/pthread API, filesystem, localization,
   ABI 2) plus the four LLVM patches wasi-sdk applies, and `libunwind` is built
   with them. `libc++.a` has the SDK's 54 members, verified by a member diff in
   `check-eh-probe.sh`; the prefix stays on the non-atomics target, so no
   `memory.atomic.*` reaches a browser.
2. ✅ **`setjmp`.** Rather than lower it, the patch queue disables
   `OCC_CONVERT_SIGNALS` for WASI (§2.5 item 6): WASI has no signals, and LLVM
   22's SJLJ pass miscompiles an OCCT TU. The archives contain zero `setjmp`
   references, and the probe keeps a `setjmp` case with `-mllvm
   -wasm-enable-sjlj -lsetjmp` to prove the toolchain still supports it.
3. ✅ **Probe coverage.** `kernel/eh_probe.cpp` exercises `<sstream>`,
   `std::mutex`, `setjmp` and SIMD; `check-eh-probe.sh` asserts the member list,
   the `ostream`/`locale`/`mutex` symbols, `try_table` without legacy `try`, no
   `memory.atomic.*`, and that all five probes return 1 under Wasmtime 51.
4. ✅ **Publisher.** `ferrocad_occt_cxx` is on crates.io (0.4.4 for this
   release; 0.4.5 adds the STEP `Result` change below), and a clean wasm build
   of `ferrocad_occt_wasm` links with zero imports.

**Closed in the workspace (2026-12-03):**

5. ✅ **STEP export and import.** `ferrocad_occt_cxx` 0.4.5 makes every STEP
   entry point return `Result<_, cxx::Exception>`, so an OCCT `Standard_Failure`
   is reported to Rust instead of escaping into `std::terminate`. That exposed
   the real failure: `Quantity_Date::Quantity_Date invalid parameters`, because
   OCCT rejects dates before 1979 and `ferrocad_wasm`'s `clock_time_get` stub
   reported the epoch. The stub now reports a fixed 2020-01-01T00:00:00Z for the
   realtime clock; `step_roundtrip_triangles` returns 12 on Wasmtime 51, Node 25
   and Chrome 157, with `spike_run` still `40 / 1 / 3 / 1 / 40`.

**Remaining:**

6. **Rehydration source.** `fc-occt-wasm-host` now exists and advertises the
   verified `.wasm`/`.wasm.br` artifact (`tools/package-kernel.sh`); the shape
   *invalidation* that follows a retired instance is implemented
   (`HostError::StaleShape`). What remains open is where rehydrated geometry
   comes from after a trap — the feature tree or a BRep cache (see §9).

## 9. Open decisions

1. **Pinned Wasmtime release and feature set** for `fc-occt-wasm-host`:
   `cranelift` + `runtime` + `cache` + `std`, `wasm_simd(true)`,
   `epoch_interruption(true)`, `cache_config_load_default()`. No
   `component-model` until WIT plugins are scheduled (§4.1). Measure the
   compile-time and binary footprint before making it the default.
2. **Addon host consolidation.** `ferrocad_shell_wasm` stays on `wasmi` unless a
   later decision moves addons to Wasmtime as well; the two hosts have different
   threat models (addons are untrusted compute, the kernel is our own build).
3. **Web payload budget.** Re-measure the single module against the real
   `occt-dist` prefix before deciding whether split bundles
   (`io-step`/`hlr` via `BinTools`) are needed at all.
4. **Cancellation and rehydration.** Epoch interruption on desktop;
   `kernelWorker.terminate()` + respawn on web, rehydrating from the feature tree
   or a BRep cache. Invalidation is implemented (`StaleShape`); only the
   *rehydration source* is still open.
5. **Where the linked `.wasm`/`.wasm.br` are published.** `occt-dist` ships the
   linkable prefix; the module is a downstream product, so its release assets
   belong to this workspace (main-repo release), not to `occt-dist`.
6. **Browser mirror and CORS.** GitHub Releases stays the provenance origin; the
   browser origin (Pages/CDN) and its immutable-cache headers are not settled.

## 10. References

FerroCAD workspace:

- [`occt-wasm-spike-results.md`](occt-wasm-spike-results.md) — measured results
- [`archive/occt-wasm-spikes.md`](archive/occt-wasm-spikes.md) — closed spike
  plan (archived)
- [`occt-roadmap.md`](occt-roadmap.md) — phased rollout and current state
- `ferrocad/tools/wasm-prepare.sh` — pinned `wasi-sdk` + `occt-dist` fetch,
  manifest verification, and the wasm32 toolchain/link flags
- `ferrocad/crates/ferrocad_addon` — addon ABI memory convention
- `ferrocad/crates/ferrocad_wasm` — link-time WASI stubs
- `ferrocad/crates/ferrocad_occt_wasm` — the kernel module and spike exports
- `ferrocad/crates/ferrocad_occt` — `GeometryBackend` implementation
- `ferrocad/crates/ferrocad_geom` — `GeometryBackend` trait
- `ferrocad/crates/ferrocad_shell_wasm` — `wasmi` addon host
- `ferrocad/docs/developer/architecture/occt-bundling.md` §8.1 — the wasm
  kernel in the main repository
- `ferrocad/docs/project/research/web-wasm-host.md` — historical measurements
  and WASI shim analysis
- `ferrocad/docs/project/research/occt-8-upgrade.md` — OCCT 8 wasm kernel
  baseline
- `ferrocad/docs/project/record/tasks/wasm-shell.md` — browser host milestones

External:

- [ferrocad/occt-dist](https://github.com/ferrocad/occt-dist) — first-party OCCT
  builds, manifests, SBOMs, attestations
- Wasmtime: <https://wasmtime.dev/>
- Binaryen / `wasm-opt`: <https://github.com/WebAssembly/binaryen>
- SLSA: <https://slsa.dev/>
- GitHub Artifact Attestations:
  <https://docs.github.com/en/actions/security-for-github-actions/using-artifact-attestations>
