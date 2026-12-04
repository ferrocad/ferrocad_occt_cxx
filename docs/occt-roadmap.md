# OCCT in Rust: desired state and roadmap

*Hand-written. Edit this file directly; it is not generated. This is a target
architecture and rollout plan, not a description of what ships today. Last
reviewed 2026-12-03.*

Detailed execution model: [`occt-wasm-spec-v2.md`](occt-wasm-spec-v2.md).
Locked decisions and measurements: [`occt-wasm-spike-results.md`](occt-wasm-spike-results.md);
the closed spike plan is archived in
[`archive/occt-wasm-spikes.md`](archive/occt-wasm-spikes.md).

## 0. Goal and two axes

Make kernel provision verified and boring, keep the native `cxx` path for peak
speed, and make a **zero-C++ WASM** path the default onboarding experience.

The target is **two orthogonal axes**:

- **Axis A — provenance:** where the OCCT bytes come from, and how that is
  verified.
- **Axis B — execution:** how Rust talks to geometry (native `cxx` or a WASM
  host).

Any execution backend should consume any verified kernel provider.

**Default mode:** `fc-occt-wasm-host`. A plain `cargo add ferrocad_occt` should
work on Linux, macOS, and Windows without a C++ compiler. Native users
(including FerroCAD's workspace) disable default features and select
`fc-occt-native-*`.

**How to read this document:** *Current* is what ships today; *Target* is the
desired architecture; *Phase* is the rollout order. Performance numbers marked
*target* or *hypothesis* must be measured before they are quoted as results.

## 1. Constraints and non-goals

### 1.1 Native still needs C++17

Keeping `cxx` on native means consumers still need a C++17 compiler for the
bridge glue, even with a prebuilt OCCT. PCH/unity makes that step fast; it does
not remove it. "Zero-C++" means zero C++ toolchain on the WASM consumer side.

### 1.2 Cargo never builds OCCT

`cargo build -p ferrocad` must not invoke OCCT's CMake. OCCT builds are long,
network- and toolchain-dependent, and belong in explicit provisioning:

- `ferrocad/occt-dist` builds and attests the native/WASM artifacts;
- `fc-occt-native-source` consumes a prefix produced by an explicit
  `xtask`/CLI command;
- a missing prefix fails with instructions, not a hidden build.

### 1.3 Non-goals

- Replacing `cxx` on native targets.
- A feature tree or `Part` semantics in `ferrocad_occt_cxx`.
- Native zero-C++ builds.
- Building OCCT from source by default.
- A stable C ABI for every module; add one only when a non-Rust consumer needs it.

## 2. Target architecture

![FerroCAD target architecture: the parallel split under dyn GeometryBackend](occt-target-architecture.jpeg)

The diagram is the target. The details are resolved in the spec; the two
non-obvious points are:

- Layer 3 has two **peer** implementations behind `dyn GeometryBackend`: 3A runs
the stack in-process (native), and 3B is a pure-Rust WASM proxy that loads the
guest `.wasm` as bytes.
- The guest bundles its own copies of 3A (`ferrocad_occt`), Layer 2
  (`ferrocad_occt_cxx`) and Layer 1 (OCCT wasm), so the proxy crosses the
  boundary with `alloc`/`dealloc`/`invoke` and never links C++ itself.

Editable text version:

```mermaid
flowchart TB
    L4["Layer 4: CAD semantics (ferrocad_part, ferrocad_core)"]
    SEAM["dyn GeometryBackend"]

    subgraph Native["Native track"]
        L3A["Layer 3A: Native backend (ferrocad_occt)"]
        L2N["Layer 2: Native cxx bridge (ferrocad_occt_cxx)"]
        L1N["Layer 1: Native OCCT"]
        L3A --> L2N --> L1N
    end

    subgraph Wasm["Zero-C++ WASM track"]
        L3B["Layer 3B: WASM proxy (ferrocad_occt_wasm_host, Wasmtime worker, AOT cache, epochs)"]
        BOUNDARY["alloc / dealloc / invoke"]
        GUEST["Sandboxed guest (.wasm): 3A ferrocad_occt, 2 ferrocad_occt_cxx, 1 OCCT"]
        L3B --> BOUNDARY --> GUEST
    end

    L4 --> SEAM
    SEAM --> L3A
    SEAM --> L3B
```

| Layer | Owns | Feature namespace | Current owner |
| --- | --- | --- | --- |
| **4 — CAD semantics** | Feature tree, `Part` objects, fillets, document model | application | `ferrocad_part` · `ferrocad_core` |
| **3A — Native backend** | Ownership, typed `OcctError`, `GeometryBackend` impl in-process | `fc-occt-native-*` | `ferrocad_occt` |
| **3B — WASM proxy** | The same `GeometryBackend` as a pure-Rust client; Wasmtime worker, AOT cache, epoch cancellation | `fc-occt-wasm-host` | `ferrocad_occt_wasm_host` |
| **2 — Native cxx bridge** | PCH/unity `cxx`, full native speed, ~4 s target | `fc-occt-native-*` | `ferrocad_occt_cxx` |
| **1 — OCCT kernel** | Native providers and one freestanding WASM kernel (`-msimd128`, `ferrocad_wasm` stubs, `wasm-opt -Oz`, Brotli) | `fc-occt-bundle-*` | `ferrocad/occt-dist` + OS packages; guest `ferrocad_occt_wasm` |

Layer 4 sees only `dyn GeometryBackend`. Layers 3A and 3B are peers: 3A is the
native in-process implementation, 3B is the WASM client. The 3B guest bundles
its own 3A (`ferrocad_occt`), Layer 2 (`ferrocad_occt_cxx`) and Layer 1 (OCCT
wasm) inside the sandbox; the WASM boundary is `alloc`/`dealloc`/`invoke`.

## 3. Current state

| Area | Today | Gap |
| --- | --- | --- |
| Native build | `ferrocad_occt_cxx` cxx bridge, system/conda prefix, OCCT 7.8.1 / 8.0.x | No PCH/unity; 61 bridge translation units re-parse OCCT headers |
| Native kernel | OS/conda prefix; first-party native prefixes published by `occt-dist` | No `pkg-config` in the sys crate; no consumer verification of the attested native bundle |
| WASM kernel | `occt-dist` `v8.0.2-r2` prefix (48 toolkits, native `exnref`, `-msimd128`, complete `libc++`), fetched by `tools/wasm-prepare.sh` and verified against the pinned hash + manifest | None for the link: box, fillet, booleans, STEP/BRep round-trips and the error probes run with zero imports |
| WASM stubs | `ferrocad_wasm` defines the WASI symbols the link leaves undefined; the module has zero imports | Stub set is per-path; `tools/wasm_imports.py --check` is in CI, so a new entry point fails loudly |
| WASM host | `ferrocad_occt_wasm_host` is the Layer 3B Wasmtime proxy; `ferrocad_occt_wasm` is the guest `cdylib` | Phase 2 slice is live: box, fillet, booleans, tessellation, STEP/BRep, placement; the kernel artifact manifest/release job is wired; the facade split remains |
| Addon host | `ferrocad_shell_wasm` runs addon bundles with `wasmi` + fuel metering | Not the OCCT kernel host; Wasmtime is a new kernel-only dependency |
| Provenance | `occt-dist` releases from pinned upstream source with manifests, CycloneDX SBOMs and SLSA provenance; consumers pin tag + SHA-256 | No fail-closed attestation verifier in the consumer (hash + manifest check today); no thin `ferrocad/occt` fork yet |
| Toolchain | `wasi-sdk` 33 from upstream, SHA-256 pinned per platform, no container image | Bridge and prefix must be rebuilt together when the SDK moves |
| Bundles | One hard-coded 25-toolkit native list, 48-toolkit wasm prefix | No `fc-occt-bundle-*` selection; no optional split bundles |
| Features | No `fc-occt-*` modes | No composable mode/bundle matrix |
| Evidence | Two integration tests, two examples | No conformance matrix across providers/backends |

For the source-level comparison, see
[`occt-binding-comparison.md`](occt-binding-comparison.md).

## 4. Axis A — provenance-verified kernel provision

### 4.1 Provider contract

A kernel manifest describes the artifact once:

```text
schema = 1
occt = 8.0.x
target = x86_64-unknown-linux-gnu | wasm32-unknown-unknown
abi = shared | static | wasm
cxx_std = 17
toolkits = [...]
wasm_eh = exnref | legacy | none
simd128 = true | false
memory64 = false
include = ...
lib = ...
runtime = ...
sha256 = ...
attestation = ...
```

`ferrocad_occt_cxx`'s build script, `ferrocad_occt_artifacts`, and the WASM
loaders should consume the same manifest.

### 4.2 Providers

| Provider | How it is found | Trust anchor | Best for |
| --- | --- | --- | --- |
| **OS distro / preinstalled prefix** (`fc-occt-native-system`) | Linux: `pkg-config` and `OpenCASCADEConfig.cmake`. Windows/macOS: a user-managed prefix | OS vendor on Linux; the user's prefix elsewhere | Linux distros, regulated environments, strict dynamic linking, existing OCCT installs |
| **FerroCAD CI** (`fc-occt-native-attested`, `fc-occt-wasm-*`) | `ferrocad/occt-dist` release assets | GitHub Artifact Attestations (SLSA Build L3 target) | Windows/macOS developers, CI, reproducible builds, default wasm-host |
| **Pinned source** (`fc-occt-native-source`) | A prefix built by an explicit `xtask`/CLI from `ferrocad/occt` | Source hash + review | Air-gapped builds, custom patches, exotic targets, FerroCAD from source |

On Windows/macOS there is no universal OS package story. `fc-occt-native-system`
means a preinstalled prefix, configured with:

| Variable | Purpose |
| --- | --- |
| `OpenCASCADE_DIR` | Directory containing `OpenCASCADEConfig.cmake` |
| `OCCT_INCLUDE_DIR` | Directory containing `Standard_Version.hxx` |
| `OCCT_LIB_DIR` | Directory containing `TKernel` and friends |
| `OCCT_RUNTIME_DIR` | DLL/dylib directory for running, not just linking |
| `OCCT_ROOT` | Prefix root for a conventional layout |
| `PATH` / `DYLD_LIBRARY_PATH` / `LD_LIBRARY_PATH` | Runtime loader path where no rpath is available |

The build records which provider and paths were used.

### 4.3 First-party fork and distribution

**Do this first.** Every backend consumes the artifact contract; defining it
late forces rework.

| Repository | Job |
| --- | --- |
| `ferrocad/occt` | Thin fork of `Open-Cascade-SAS/OCCT`: pinned tags, minimal patch queue, `PATCHES.md`, `upstream` remote, rebase policy |
| `ferrocad/occt-dist` | Builds, attests, and publishes native and WASM artifacts from pinned `ferrocad/occt` commits |
| `ferrocad/occt-cxx` | This bindings repository (`ferrocad_occt_cxx`) |

Keep the fork thin; prefer upstreaming. A patch that cannot be upstreamed needs
a `PATCHES.md` entry and a removal condition. Likely candidates: WASM
EH/toolchain flags, `TKFeat`, MSVC/CMake fixes, PCH enablement. The OCCT 8
`Handle_*` shim stays in the bindings.

`ferrocad/occt-dist`:

- builds OCCT 8.0.x (and a 7.8.1 lane while needed) with `BUILD_USE_PCH=ON`;
- produces native and WASM artifacts from the same source revision;
- applies `-msimd128`, the winning EH flags, `--gc-sections`, `wasm-opt -Oz`,
  symbol stripping, and Brotli;
- publishes `.wasm`, `.wasm.br`, `manifest.json`, SBOMs, and digests;
- publishes to GitHub Releases with `actions/attest-build-provenance` and a
  custom `actions/attest` predicate.

WASM distribution:

- GitHub Releases is the provenance origin;
- browsers consume the same bytes from a stable CDN/Pages mirror with immutable
  content hashes; release URLs redirect and have CORS/caching behavior that does
  not suit `instantiateStreaming`;
- browsers cannot verify Sigstore at runtime; verify at publish/CI and pin
  hashes in the app/npm manifest;
- native/CLI loaders verify the attestation before use;
- fail closed; `FERROCAD_ALLOW_UNVERIFIED=1` is an explicit local escape hatch;
- offline mode verifies a supplied bundle; `DOCS_RS=1` short-circuits the fetch.

### 4.4 Acceptance

- Clean Linux/macOS/Windows build with `fc-occt-native-attested` and no system
  OCCT.
- `fc-occt-native-system` works with only a preinstalled prefix.
- Tampered artifacts fail verification.
- `fc-occt-native-source` consumes an explicitly built prefix; `build.rs` never
  invokes CMake.
- Every artifact has an SBOM and a verifiable attestation.

## 5. Axis B — selectable execution backends

Both backends implement `ferrocad_geom::GeometryBackend`; the application
chooses one at startup.

### 5.1 Native `cxx`

- Keep `ferrocad_occt_cxx` as the native sys layer; do not replace `cxx`.
- C++17 remains required for the bridge glue.
- PCH/unity plan:
  1. measure clean/incremental bridge time on Linux, macOS, Windows;
  2. build a shared PCH from the OCCT headers the bridge uses plus `rust/cxx.h`;
  3. group the 61 bridge modules into 2–4 unity units, avoiding symbol
     collisions; keep a per-module mode for debugging;
  4. validate ODR, symbol visibility, and debug info on MSVC/Clang/GCC;
  5. target 3–6 s warm; the current 30–60 s figure is a hypothesis to measure.
- `fc-occt-native-source` is provisioning, not a build feature:

```sh
cargo xtask occt build --source ferrocad/occt --tag V8_0_1 --prefix .occt/source
cargo build -p ferrocad --no-default-features \
  --features fc-occt-native-source,fc-occt-bundle-all
```

### 5.2 `fc-occt-wasm-host` — Layer 3B, the default

`ferrocad_occt_wasm_host` is a **peer** of the native `ferrocad_occt` backend
behind `dyn GeometryBackend`: a pure-Rust proxy that loads the first-party
freestanding `.wasm` through Wasmtime and never links C++ or OCCT. Consumers need
no C++ compiler.

- Reuses the `ferrocad_addon` allocator/`(ptr, len)` convention, direction
  reversed: host calls guest `invoke(op_id, ...)`, packed as `(ptr << 32) | len`.
- The host trait is intentionally `!Send`, worker-confined.
- Desktop: one shared `Arc<wasmtime::Engine>` with
  `cache_config_load_default()`, `wasm_simd(true)` and
  `epoch_interruption(true)`. The Component Model stays off until WIT plugins
  are scheduled; addons remain on `wasmi`.
- A dedicated OS worker thread owns the `Store`; UI threads send commands over
  channels; cancel calls `engine.increment_epoch()`.
- `StoreLimits` defaults to 32-bit memory; plugins get smaller limits and epoch
  deadlines.
- The existing addon host (`ferrocad_shell_wasm`) uses `wasmi` with fuel
  metering. The OCCT kernel host uses Wasmtime; it is a new dependency, not a
  replacement for `wasmi`. Migrating addons is a separate decision.

Dependency note: Wasmtime is Apache-2.0 with the LLVM exception and adds a
non-trivial compile-time and binary-size footprint (roughly 15–20 MB as an
estimate; measure it). Gate it behind `fc-occt-wasm-host` so
`fc-occt-native-*` and `fc-occt-wasm-web` builds never pull it.

The cost is real: Wasmtime is a large dependency and the wasm artifact must be
downloaded and verified. Native users opt out with `default-features = false`.
Measure binary size and compile time before quoting a number.

### 5.3 `fc-occt-wasm-web` — zero Wasmtime

- Split worker topology: Main thread (UI/viewport) → Document Worker (Rust host +
  `PartEngine`) → Kernel Worker (`BrowserWasmHost` + `core.wasm.br`).
- Two WASM instances: the Rust document worker and the standalone OCCT kernel.
- Cancellation is `kernelWorker.terminate()`, respawn, and rehydrate from the
  feature tree/BRep cache; the document survives.
- HTTP: `Content-Type: application/wasm`, `Content-Encoding: br`,
  `Cache-Control: public, max-age=31536000, immutable` for streaming
  compilation.
- Meshes are copied to `ArrayBuffer` and transferred zero-copy.
- WIT plugins are transpiled with `jco` and run in isolated workers.

### 5.4 Lazy loading and bundles

The default is **one optimized kernel module**. There is no cross-module lazy
loading: all enabled toolkits are in the module, and the module is instantiated
once.

The optional escape hatch, only if `TKDESTEP` or `TKHLR` pushes browser
Time-to-Interactive past budget:

- `io-step.wasm` / `hlr.wasm` are independent programs, not shared libraries;
- `io-step.wasm` reads STEP bytes and emits BinTools BRep bytes; `core.wasm`
  parses them into its arena;
- desktop uses a short-lived `Store`; web uses a temporary sub-worker, then
  terminates it;
- tradeoff: duplicated `TKernel`/`TKMath`/`TKBRep` and one BinTools round-trip.

`fc-occt-bundle-*` features select which toolkits are compiled into the module;
they do not promise a separate file. Layer 3B owns module resolution and
instantiation; Layer 3A declares capabilities; Layer 4 supplies
`KernelConfig { module_source, cache_dir, policy }` and never instantiates the
kernel just to configure paths.

### 5.5 Crate split

| Crate | Role | Enabled by |
| --- | --- | --- |
| `ferrocad_occt` | Facade + Layer 3A native backend (safe API / geometry semantics) | always; native impl behind `fc-occt-native-*` |
| `ferrocad_occt_native` | `OcctBackend` over `ferrocad_occt_cxx` | `fc-occt-native-*` |
| `ferrocad_occt_wasm_host` | Layer 3B pure-Rust WASM proxy over Wasmtime | `fc-occt-wasm-host` |
| `ferrocad_occt_wasm` | Sandboxed guest (bundles 3A/2/1), `alloc`/`dealloc`/`invoke` | WASM kernel |
| `ferrocad_occt_wasm_abi` | WASM boundary wire format | shared |
| `ferrocad_occt_wasm_web` | Layer 3B browser proxy | `fc-occt-wasm-web` |
| `ferrocad_occt_cxx` | Layer 2 native cxx bridge (native only) | native dependency |
| `ferrocad_occt_artifacts` | Manifest, download, digest/attestation verification | shared |
| `ferrocad_wasm` | Link-time WASI stubs | WASM kernel |

Layer 3A (`ferrocad_occt`) and 3B (`ferrocad_occt_wasm_host`) are peers behind
`dyn GeometryBackend`; neither can contain the other. The guest
`ferrocad_occt_wasm` bundles its own 3A (`ferrocad_occt`), Layer 2
(`ferrocad_occt_cxx`) and Layer 1 (OCCT wasm), so it is a separate artifact, not
a host crate.

Today `ferrocad_occt` depends directly on `ferrocad_occt_cxx`; the target moves
that behind `fc-occt-native-*`, so the default wasm-host build does not compile
C++. This is a breaking layout change; do it before the first stable release.

## 6. Feature matrix and defaults

All user-facing modes and bundles use `fc-occt-`.

| Mode feature | Kernel source | C++ compiler? | Best for |
| --- | --- | --- | --- |
| **`fc-occt-wasm-host`** *(default)* | FerroCAD CI `.wasm` via Wasmtime | **No** | Zero-toolchain onboarding, portable CLIs, sandboxed servers |
| **`fc-occt-wasm-web`** | Freestanding `.wasm` in the browser | **No** for JS/TS consumers | Browser CAD with streaming instantiation |
| **`fc-occt-native-system`** | OS package or preinstalled prefix | Yes (PCH/unity `cxx`) | Linux distros, existing OCCT, strict dynamic linking |
| **`fc-occt-native-attested`** | FerroCAD CI native bundles | Yes (PCH/unity `cxx`) | Windows/macOS developers, fast CI without system OCCT |
| **`fc-occt-native-source`** | Explicitly built source prefix | Yes (PCH/unity `cxx`) | Air-gapped builds, custom patches, FerroCAD from source |

Bundle features: `fc-occt-bundle-core`, `fc-occt-bundle-step`,
`fc-occt-bundle-misc`, `fc-occt-bundle-hlr`, `fc-occt-bundle-all`.

```toml
[features]
default = [
  "fc-occt-wasm-host",
  "fc-occt-bundle-core",
  "fc-occt-bundle-step",
]
```

Caveats:

- `fc-occt-wasm-host` is a **native-host** mode (Wasmtime). It is not for
  `wasm32-unknown-unknown`; browser builds use `default-features = false` and
  `fc-occt-wasm-web`.
- Native builds must disable defaults and select `fc-occt-native-*`.
- Modes are mutually exclusive; enforce with separate crates or
  `compile_error!`.
- Bundle features select packaged toolkits; they are not a loading policy.
- Changing the default mode later is semver-visible; do it before 1.0.

## 7. Rollout order

### Phase 0 — baseline, conformance, and pre-implementation spikes

*Closed 2026-12-02. The plan is archived in
[`archive/occt-wasm-spikes.md`](archive/occt-wasm-spikes.md); results in
[`occt-wasm-spike-results.md`](occt-wasm-spike-results.md).*

- Reproduce the measurements in the archived spike plan §0.
- Establish the shared `occt-conformance` suite (box, fillet, boolean,
  tessellate, STEP/BRep round-trip, error containment).
- Run **Spike #1** (EH matrix) and **Spike #2** (`ferrocad_wasm` stub & SIMD
  audit).
- **Results (2026-12-02):** Spike #2 passed (zero imports, 40 triangles,
  foreign-edge/null-handle errors contained; no SIMD in the cadrum OCCT
  archives). Spike #1's legacy arm runs in Node/Chrome but fails on Wasmtime
  51/40/35/29; Binaryen 133+ `--translate-to-exnref` produces a module that
  passes Wasmtime 51, Chrome 157, and Node 25. See
  [`occt-wasm-spike-results.md`](occt-wasm-spike-results.md).
- Locked: `wasm_eh = exnref`. The `--translate-to-exnref` bridge was the interim
  path until `occt-dist` shipped native `exnref`.
- Automated the zero-import contract: `tools/wasm_imports.py --check` in the
  `wasm` CI job reads the linked module's import/export sections (no
  `wasm-tools`/Node needed), and the spike exports are behind `--features spike`.
- **Exit (met 2026-12-02 via the exnref bridge):** a Wasmtime-loadable kernel;
  no trap on foreign-edge/null-handle cases; zero WASI imports. Node 22's older
  V8 rejects `exnref`, so the minimum browser runtime is Node 25+.

### Phase 1 — first-party `ferrocad/occt-dist`

**Released:** `v8.0.1-r1`, `v8.0.2-r1` and `v8.0.2-r2`, each with the wasm32
prefix plus Linux/Windows/macOS native prefixes, per-target manifests, CycloneDX
SBOMs, and SLSA provenance. Built from the pinned upstream tag with
`BUILD_USE_PCH=ON`, native `exnref`, `-msimd128`, and rebuilt
`libc++`/`libc++abi`/`libunwind` in the upstream `wasi-sdk` 33 — no container
image and no third-party prebuilt.

**Closed in `v8.0.2-r2`:**

- **Complete C++ runtime.** The runtimes mirror wasi-sdk 33's own
  `wasm32-wasip1` configuration (threads/pthread API, filesystem, localization,
  ABI 2) plus the four LLVM patches wasi-sdk applies; `libc++.a` has the SDK's
  54 members, asserted by a member diff in `check-eh-probe.sh`. Still on the
  non-atomics target, so no `memory.atomic.*` reaches a browser.
- **`setjmp`.** `OCC_CONVERT_SIGNALS` is not defined for WASI (WASI has no
  signals, and LLVM 22's SJLJ lowering miscompiles `BRepCheck_ParallelAnalyzer`),
  so OCCT has no `setjmp` calls and the artifact needs no SJLJ flag. The probe
  still exercises `setjmp` to prove toolchain support.
- **Probe coverage.** `<sstream>`, `std::mutex`, `setjmp`, SIMD, member list,
  `try_table` without legacy `try`, no atomics, and five Wasmtime probes.
- **Consumer.** `ferrocad_occt_cxx` 0.4.5 is on crates.io and links the prefix
  with zero imports.

**Closed after `v8.0.2-r2`:** STEP export and import. `ferrocad_occt_cxx` 0.4.5
returns OCCT failures as `Result` instead of aborting; the message exposed a
`Quantity_Date` failure because the kernel clock reported the epoch, and the
`ferrocad_wasm` clock stub now reports a fixed 2020 instant.
`step_roundtrip_triangles` returns 12 alongside the 40-triangle fillet and the
error probes.

**Remaining:** the thin OCCT fork with `PATCHES.md` and an `upstream` remote (the
39-edit queue in `scripts/prepare-occt-wasi.py` is the interim home).

**Exit:** clean-machine consumption; tampered artifact fails; zero WASI imports;
Wasmtime 51 loads and runs the kernel.

### Phase 2 — desktop `fc-occt-wasm-host` default

Unblocked by `v8.0.2-r2` (complete runtimes) and `ferrocad_occt_cxx` 0.4.5.

- Implement `OcctWasmBackend` over Wasmtime with the `!Send` worker model
  (spec §4): one process-wide `Engine`, a dedicated thread owning the `Store`,
  `epoch_interruption` for cancellation, `cache_config_load_default()` for AOT.
- Publish the linked `.wasm`/`.wasm.br` as workspace release assets, so the host
  loads an artifact instead of building one. **Live:** `tools/package-kernel.sh`
  + `ferrocad_occt_artifacts` + the `kernel` release job (`manifest-kernel-wasm32-unknown-unknown.json`).
- Split the facade so `ferrocad_occt_cxx` is optional and only
  `ferrocad_occt_native` compiles C++.
- Make `fc-occt-wasm-host` the default feature set.
- Run conformance; publish binary-size and performance numbers.
- **Exit:** `cargo add` + `cargo run` works without C++ on clean
  Linux/macOS/Windows; `wasm32` selects `fc-occt-wasm-web` with defaults off.

### Phase 3 — native `fc-occt-native-*` providers

- Add `pkg-config` and runtime-path configuration for `fc-occt-native-system`.
- Add attested verification for `fc-occt-native-attested`.
- Add the explicit `xtask` source provisioning and `fc-occt-native-source`.
- Add PCH/unity for the 61 bridge modules.
- Emit build-info constants.
- **Exit:** native builds on all three OSes; measured bridge target met or
  documented; FerroCAD uses native features explicitly.

### Phase 4 — web `fc-occt-wasm-web`

- Implement `OcctWebBackend` and the Document Worker/Kernel Worker topology.
- Add streaming instantiation, worker termination/rehydration, and zero-copy
  mesh transfer.
- Add the optional split-program bundle escape hatch only if the payload budget
  demands it.
- **Exit:** startup budget met; cancellation preserves the document.

### Phase 5 — hardening

- Reproducible builds and SBOM checks.
- CI import-allowlist gates (no undocumented or WASI imports).
- Fuzz/sanitize the bridge boundary.
- Upstream the OCCT 8 shim and `Standard_Failure` translation.
- Document LGPL relinking for each provider/backend.
- Keep the fork patch queue small.

## 8. Risks and open questions

- **Default is heavy.** `fc-occt-wasm-host` pulls Wasmtime and a wasm artifact.
  Native users must opt out; measure size and compile time.
- **Wasmtime footprint.** Estimate roughly 15–20 MB of binary/compile footprint;
  gate it behind `fc-occt-wasm-host` so native and web builds never pull it.
  Measure before quoting.
- **Default target mismatch.** `fc-occt-wasm-host` is native-host only; browser
  builds must use `fc-occt-wasm-web` with defaults off.
- **Facade refactor.** Moving `ferrocad_occt_cxx` behind native features is a
  breaking layout change; do it before 1.0.
- **EH encoding.** `exnref` is native in `occt-dist`; the Binaryen
  `--translate-to-exnref` bridge is retired. Node 22's V8 rejects `exnref`, so
  the minimum browser runtime is Node 25+; Wasmtime 51 is the desktop target.
- **Stub audit.** The current path achieves zero imports, but a new OCCT entry
  point can still pull in a new WASI symbol; `tools/wasm_imports.py --check`
  fails on it. STEP added `path_filestat_get`, and the clock stub now reports a
  fixed 2020 instant so OCCT's pre-1979 date rejection cannot fail an export.
- **SIMD.** The `v8.0.2-r2` prefix is built with `-msimd128` and the linked
  module contains `v128` instructions; per-operation speedups are still to be
  measured.
- **Brotli/streaming.** Verify `Content-Encoding: br` +
  `Content-Type: application/wasm` preserves streaming in the target browsers.
- **Browser cancellation.** `worker.terminate()` loses the kernel instance;
  rehydration must be fast and must not lose the document.
- **Trap recovery.** Guest faults are traps, not process crashes; Wasmtime's
  guard pages and signal handler keep the process alive, and a host-call panic
  is caught and returned as `HostError::Panic`. Fatality is explicit: `Trap`,
  `Panic` and `Closed` retire the worker and advance a generation counter, and
  the next call transparently spawns a fresh instance. Handles leased from the
  dead instance return `HostError::StaleShape` instead of being forwarded to the
  new arena, so a recycled id can never alias. On desktop this makes SIGSEGV in
  OCCT impossible: the fault surfaces as a recoverable wasmtime error. Remaining
  work is *rehydration* — deciding whether a stale shape is rebuilt from the
  feature tree or a BRep cache — not invalidation.
- **Payload budget.** The optimized module is ~15.6 MB with STEP, **3.6 MB
  Brotli**; browser startup time is still to be measured.
- **Fork maintenance.** Keep the patch queue thin; every patch needs an upstream
  issue and a removal condition.
- **LGPL.** Attestation does not change the license; dynamic, static, and WASM
  combined-work positions need review.
- **Cargo unification.** Separate crates are safer than mutually exclusive
  features in one crate.

## 9. Success criteria

- Default: `cargo add ferrocad_occt` builds and runs a box/fillet/STEP smoke
  test on clean Linux/macOS/Windows without a C++ compiler.
- Native: `fc-occt-native-attested` or `fc-occt-native-system` builds with the
  documented feature set; measured bridge compile target met.
- Provenance: every downloaded artifact verifies; tampering fails closed.
- WASM: final module has zero `wasi_snapshot_preview1.*` imports and runs under
  Node, Wasmtime, and headless Chrome.
- Semantics: the same `GeometryBackend` conformance suite passes on native and
  WASM.
- Source: `fc-occt-native-source` consumes an explicit prefix; `cargo build`
  never invokes OCCT's CMake.
- Documentation: trust chain, SBOM, per-backend performance, and exact feature
  snippets for every mode.

## Appendix: references

- [`occt-wasm-spec-v2.md`](occt-wasm-spec-v2.md)
- [`occt-wasm-spike-results.md`](occt-wasm-spike-results.md)
- [`archive/occt-wasm-spikes.md`](archive/occt-wasm-spikes.md) (archived)
- [`occt-binding-comparison.md`](occt-binding-comparison.md)
- `ferrocad/docs/project/research/web-wasm-host.md`
- `ferrocad/docs/project/research/occt-8-upgrade.md`
- `ferrocad/docs/project/record/tasks/wasm-shell.md`
- Wasmtime: <https://wasmtime.dev/>
- Binaryen: <https://github.com/WebAssembly/binaryen>
- GitHub Artifact Attestations:
  <https://docs.github.com/en/actions/security-for-github-actions/using-artifact-attestations>
