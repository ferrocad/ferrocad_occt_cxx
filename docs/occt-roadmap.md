# OCCT in Rust: desired state and roadmap

*Hand-written. Edit this file directly; it is not generated. This is a target
architecture and rollout plan, not a description of what ships today. Last
reviewed 2026-12-02.*

## 0. Goal and two axes

Make kernel provision boring and verifiable, keep the native `cxx` path for peak
speed, and make a **zero-C++ WASM** path the default onboarding experience.

The target is not "one backend to rule them all". It is **two orthogonal axes**:

- **Axis A — provenance:** where the OCCT bytes come from, and how that is
  verified.
- **Axis B — execution:** how Rust talks to geometry (native `cxx` or a WASM
  host).

Any execution backend should be able to consume any verified kernel provider.
That separation is what keeps the design modular.

**Default mode:** `fc-occt-wasm-host`. A plain `cargo add ferrocad_occt` should
work on Linux, macOS, and Windows without a C++ compiler. Native users explicitly
disable default features and select `fc-occt-native-*`; FerroCAD's own workspace
does exactly that.

**How to read this document:** *Current* is the state in this repository today;
*Target* is the desired architecture; *Phase* is the rollout order. Performance
numbers marked *target* or *hypothesis* must be measured before they are quoted
as results.

## 1. Constraints and non-goals

### 1.1 Native still needs C++17

Keeping `cxx` on native targets means native consumers still need a C++17
compiler (`clang++`, `g++`, or MSVC) to compile the bridge glue, **even when the
OCCT kernel itself is prebuilt**. PCH and unity builds make that compiler step
fast; they do not remove it.

"Zero-C++" therefore means **zero C++ toolchain on the consumer side**, and only
on the WASM path. The WASM artifact is still built with a C++ toolchain in CI.
Do not market native `cxx` as toolchain-free.

### 1.2 Cargo never builds OCCT

`cargo build -p ferrocad` must not invoke OCCT's CMake build. An OCCT build is a
10–30 minute, network- and toolchain-dependent operation. It belongs in an
explicit provisioning step:

- `ferrocad/occt-dist` builds and attests the native/WASM bundles;
- `fc-occt-native-source` consumes a prefix produced by an explicit
  `xtask`/CLI command, not by `build.rs`;
- a missing source prefix fails with instructions, not with a hidden build.

### 1.3 Non-goals

- Replacing `cxx` on native targets. The native path is the performance path.
- Putting a feature tree or `Part` semantics into `ferrocad_occt_cxx`.
- Native zero-C++ builds. That is a WASM-only promise.
- Building OCCT from source by default.
- A stable C ABI for every module. Add one only when a non-Rust consumer needs it.

## 2. Target architecture

![FerroCAD target architecture: modular, attested, and zero-C++ optional](occt-target-architecture.jpeg)

The diagram is the target. Two details are resolved below:

- Layer 2B is one `.wasm` for CLI/CI, but `core` plus lazy modules for the web.
- "No C++ compiler" applies to WASM consumers. Native Layer 2A still needs
  C++17 for the bridge glue.

The same layers in editable text:

```mermaid
flowchart TB
    L4["Layer 4: CAD semantics"]
    L3["Layer 3: Safe Rust API"]
    L2A["Layer 2A: Native cxx bridge"]
    L2B["Layer 2B: Zero-C++ WASM host"]
    L1["Layer 1: Provenance-verified modular kernel bundles"]

    L4 -->|"dyn GeometryBackend"| L3
    L3 --> L2A
    L3 --> L2B
    L2A -->|"direct native / FFI"| L1
    L2B -->|"Wasmtime / Web Workers"| L1
```

| Layer | Owns | Feature namespace | Current owner |
| --- | --- | --- | --- |
| **4 — CAD semantics** | Feature tree, `Part` objects, fillets, document model | application | FerroCAD document core |
| **3 — Safe Rust API** | Ownership, typed `OcctError`, documented thread contract | `fc-occt-*` selection | `ferrocad_occt` |
| **2A — Native cxx bridge** | PCH/unity `cxx`, full native speed, ~4 s target | `fc-occt-native-*` | `ferrocad_occt_cxx` |
| **2B — Zero-C++ WASM host** | Wasmtime for CLI/CI (one `.wasm`), Web Workers for browsers (core + lazy modules), no C++ compiler | `fc-occt-wasm-*` | New backend crate(s) |
| **1 — Kernel bundles** | `[core]` `[io-step]` `[io-misc]` `[hlr]`; lazy web loading; minimal link; verified providers | `fc-occt-bundle-*` | `ferrocad/occt-dist` + OS packages |

Layers 4 and 3 are pure Rust, no C++. Layers 2A/2B are the native C++17 or
zero-C++ WASM choice. Layer 1 is shared by both and is where provenance is
enforced.

## 3. Current state (the baseline to move from)

| Area | Today | Gap |
| --- | --- | --- |
| Native build | `ferrocad_occt_cxx` cxx bridge, system/conda prefix, OCCT 7.8.1/8.0.1 | No PCH/unity; 60 bridge translation units re-parse OCCT headers |
| Native kernel | OS/conda prefix; `pkg-config` only via a downstream fallback | No `pkg-config` in the sys crate; no first-party native bundles |
| WASM | `ferrocad_occt_cxx` links cadrum's prebuilt OCCT 8.0.1 kernel | Third-party tarball; no first-party bundles; no Wasmtime host |
| Provenance | Cadrum tarball or OS packages | No FerroCAD fork/dist, attestations, SBOM, or fail-closed verifier |
| Bundles | One hard-coded 25-toolkit native list, 20-toolkit wasm list | No `core` / `io-step` / `io-misc` / `hlr` split; no lazy loading |
| Backends | Native `cxx` only, plus the existing browser host | No zero-C++ CLI/CI backend behind `GeometryBackend` |
| Features | No `fc-occt-*` modes; no default `fc-occt-wasm-host` | No composable mode/bundle matrix |
| Evidence | Two integration tests, two examples | No conformance matrix across providers/backends |

For the source-level comparison that produced this baseline, see
[`occt-binding-comparison.md`](occt-binding-comparison.md).

## 4. Axis A — provenance-verified kernel provision

### 4.1 A provider contract

Define a small manifest that describes a kernel, independent of who built it:

```text
schema = 1
occt = 8.0.x
target = x86_64-unknown-linux-gnu | wasm32-unknown-unknown
abi = shared | static | wasm
cxx_std = 17
bundles = [core, io-step, io-misc, hlr]
wasm_eh = legacy | native
include = ...
lib = ...
runtime = ...
digest = sha256:...
provider = os-prefix | ferrocad-ci | source-prefix
attestation = ...
```

`ferrocad_occt_cxx`'s `build.rs`, a future `ferrocad_occt_dist` crate, and the
WASM host should all consume the same manifest. That is the first piece of
common ground to implement.

### 4.2 Providers, one trust model

| Provider | How it is found | Trust anchor | Best for |
| --- | --- | --- | --- |
| **OS distro / preinstalled prefix** (`fc-occt-native-system`) | Linux: `pkg-config` (`libocct-*`) and `OpenCASCADEConfig.cmake`. Windows/macOS: a user-managed prefix (Homebrew, vcpkg, conda, custom installer) | OS vendor signatures on Linux; the user's chosen prefix elsewhere | Linux distros, regulated environments, strict dynamic linking, users who already have OCCT |
| **FerroCAD CI** (`fc-occt-native-attested`, `fc-occt-wasm-*`) | `ferrocad/occt-dist` release assets | GitHub Artifact Attestations (SLSA Build L3 target) | Windows/macOS developers, CI, reproducible builds, default `fc-occt-wasm-host` |
| **Pinned source** (`fc-occt-native-source`) | A prefix built by an explicit `xtask`/CLI from `ferrocad/occt` at a pinned tag | Source hash + review | Air-gapped builds, custom patches, exotic targets, FerroCAD from source |

On Windows/macOS there is no universal "OS package" story. `fc-occt-native-system`
therefore means **a preinstalled prefix**, with explicit configuration:

| Variable | Purpose |
| --- | --- |
| `OpenCASCADE_DIR` | Directory containing `OpenCASCADEConfig.cmake` |
| `OCCT_INCLUDE_DIR` | Directory containing `Standard_Version.hxx` |
| `OCCT_LIB_DIR` | Directory containing `TKernel` and friends |
| `OCCT_RUNTIME_DIR` | Directory containing DLLs/dylibs for running, not just linking |
| `OCCT_ROOT` | Prefix root when the layout is conventional |
| `PATH` / `DYLD_LIBRARY_PATH` / `LD_LIBRARY_PATH` | Runtime loader path where an rpath is not available |

The build should record which provider and which paths were used. A DLL found at
runtime in a different prefix is a support problem, so the build info should make
that visible.

### 4.3 First-party fork and distribution

**Recommendation: create the OCCT fork and the distribution pipeline before the
backend work.** Every provider and backend consumes the same artifact contract;
defining it late forces rework.

Proposed repositories:

| Repository | Job |
| --- | --- |
| `ferrocad/occt` | Thin fork of `Open-Cascade-SAS/OCCT`: pinned tags, a small patch queue, `PATCHES.md`, `upstream` remote, documented rebase policy |
| `ferrocad/occt-dist` | Builds, splits, attests, and publishes native and WASM bundles from a pinned `ferrocad/occt` commit |
| `ferrocad/occt-cxx` | This bindings repository (`ferrocad_occt_cxx`) |

Keep the fork thin. Prefer upstreaming; a patch that cannot be upstreamed needs a
`PATCHES.md` entry with a removal condition. Likely patch candidates are the
WASM EH/toolchain flags, `TKFeat` inclusion, MSVC/CMake fixes, and PCH
enablement. The OCCT 8 `Handle_*` compatibility shim stays in the bindings, not
in the kernel fork.

`ferrocad/occt-dist`:

- builds OCCT 8.0.x (and a 7.8.1 compatibility lane while needed) from
  `ferrocad/occt`;
- enables `BUILD_USE_PCH=ON` and `sccache` where it helps the matrix;
- produces native and WASM artifacts from the same source revision and flags;
- splits `core` / `io-step` / `io-misc` / `hlr` archives and `.wasm` modules;
- publishes SBOMs and content hashes;
- publishes to **GitHub Releases** with `actions/attest-build-provenance` and a
  custom `actions/attest` predicate (OCCT tag, bundle, compiler, flags).

WASM distribution:

- `fc-occt-wasm-host` downloads release assets and verifies the attestation
  before use (or verifies a pinned digest from a lockfile);
- `fc-occt-wasm-web` consumes the same assets from a configurable base URL
  (GitHub Releases by default, a CDN/Pages mirror optionally);
- GitHub Releases is the provenance origin. For browsers, publish the same
  bytes to a stable CDN/Pages path with immutable content hashes; release URLs
  redirect and have CORS/caching behavior that is not a good fit for
  `instantiateStreaming`;
- browsers cannot practically verify Sigstore at runtime, so web builds verify
  at publish/CI time and pin content hashes in the app or npm manifest. Runtime
  verification is a native/CLI feature.

Fail closed:

- no silent fallback to an unverified download;
- `fc-occt-native-attested`/`fc-occt-wasm-*` require a verified artifact or an explicit
  `FERROCAD_ALLOW_UNVERIFIED=1` escape hatch for local debugging;
- offline mode verifies against a supplied bundle and never touches the network;
- `DOCS_RS=1` short-circuits the kernel fetch/build.

### 4.4 Acceptance criteria

- A clean Windows, macOS, and Linux machine can build with
  `fc-occt-native-attested` and no system OCCT.
- A clean machine can build with `fc-occt-native-system` using only a
  preinstalled prefix and the documented path variables.
- A tampered artifact fails verification and aborts the build.
- `fc-occt-native-source` consumes an explicitly built prefix and never invokes
  CMake from `build.rs`.
- Every artifact has an SBOM and a verifiable attestation.

## 5. Axis B — selectable execution backends

Both backends implement the same `ferrocad_geom::GeometryBackend` trait. The
application chooses one at startup; the document core does not care.

### 5.1 Native `cxx` (keep it)

- Keep `ferrocad_occt_cxx` as the native sys layer. Do not replace `cxx` with a
  C ABI just for uniformity.
- The C++17 compiler remains required for the bridge glue.
- PCH/unity is a build-time optimization, not an API change.

**PCH + unity plan for the bridge:**

1. Measure the current clean and incremental bridge compile time on Linux,
   macOS, and Windows, and record the compiler versions.
2. Build a shared PCH from the OCCT headers the bridge actually uses plus the
   `cxx` runtime headers (`rust/cxx.h`), per compiler.
3. Group the 60 bridge modules into 2–4 unity translation units, ordered so
   generated `cxx` symbols do not collide; keep a per-module mode for
   incremental debugging.
4. Validate ODR, symbol visibility, and debug-info quality on MSVC, Clang, and
   GCC. Do not assume one compiler's PCH flags work on another.
5. Target: warm native bridge compile in the **3–6 s** range; treat the current
   "30–60 s" figure as a hypothesis to measure, not a promise.

PCH also applies to the OCCT artifact build (`BUILD_USE_PCH=ON`), which is where
it saves the most CI time across the OS/WASM matrix.

`fc-occt-native-source` is a **provisioning mode**, not a build feature:

```sh
# explicit, cacheable, not part of cargo build
cargo xtask occt build --source ferrocad/occt --tag V8_0_1 --prefix .occt/source

# then consume the prefix
cargo build -p ferrocad --no-default-features \
  --features fc-occt-native-source,fc-occt-bundle-all
```

The `xtask` (or a small `ferrocad-occt-dist` CLI) owns CMake, PCH, patches, and
caching. `build.rs` only validates the prefix and links.

### 5.2 `fc-occt-wasm-host` — the default

A new backend crate, e.g. `ferrocad_occt_wasm_host`, loads the first-party
attested `.wasm` module through Wasmtime and implements `GeometryBackend`.
Consumers need **no C++ compiler**.

This is the default mode because it is the shortest path from `cargo add` to a
working geometry kernel on every desktop OS and on servers. The cost is real:

- Wasmtime is a large dependency and increases binary size and compile time;
- the wasm artifact must be downloaded and verified;
- CPU-bound work is slower than native `cxx`.

Mitigation: native users (including FerroCAD's workspace) set
`default-features = false` and select `fc-occt-native-*`. Document the exact
`Cargo.toml` snippets and measure the default binary size.

Positioning:

- **Good for:** CI test suites, CLI tools, lightweight parametric scripts, quick
  onboarding, sandboxed servers, cross-platform distribution.
- **Not the default for:** heavy STEP assemblies, dense tessellation,
  multi-threaded operations, and large memory footprints. Native `cxx` remains
  the performance path.
- **Expectation to validate:** WebAssembly CPU-bound workloads often run at
  roughly 50–90% of native speed (about 1.2×–2× slower), with higher baseline
  memory. Benchmark FerroCAD's own operations before quoting a number.
- **Limits to design around:** Memory64 availability, WASM threads, module
  startup/AOT compilation, and the cost of serializing shapes/meshes across the
  host boundary.

### 5.3 `fc-occt-wasm-web` — progressive loading

An `fc-occt-wasm-web` mode for browser consumers:

- `core.wasm` loads at startup for the viewport;
- `io-step.wasm` loads on the first STEP import/export;
- `io-misc.wasm` loads on IGES/STL/OBJ;
- `hlr.wasm` loads on the first drawing/HLR request;
- modules exchange serialized BRep/mesh buffers over memory, not shared
  `TopoDS_Shape` pointers;
- immutable content-hash URLs and a versioned module ABI;
- the worker boundary keeps CAD work off the main thread.

If shared in-memory shapes across lazy modules become mandatory, use a
module-splitting strategy deliberately:

- **Binaryen `wasm-split`** for a startup module plus a deferred module;
- **Emscripten `MAIN_MODULE`/`SIDE_MODULE`** if `dlopen`-style sharing is needed.

Do not start with dynamic linking. Start with separate modules and serialized
buffers; it is simpler and avoids a shared allocator contract.

### 5.4 Where lazy loading lives

The short answer: **Layer 2B owns instantiation; Layer 3 declares capabilities;
Layer 4 only supplies configuration.** Layer 4 does not need to instantiate the
kernel to configure paths.

| Layer | Responsibility |
| --- | --- |
| **1 — bundles** | Produces `core`, `io-step`, `io-misc`, `hlr` artifacts with a versioned module ABI |
| **2B — host** | `ModuleLoader` for Wasmtime and `WebWorker` for browsers: resolve a module source, verify digest/attestation, compile/instantiate on demand, cache, and route calls |
| **3 — safe API** | A `Capability` enum (`Core`, `StepIo`, `MiscIo`, `Hlr`) and `ensure_capability()` before an operation; `ferrocad_occt` knows which operations need which bundle |
| **4 — application** | `KernelConfig { module_source, cache_dir, policy }`; paths/URLs, eager vs lazy, prefetch hints. No direct instantiation |

Configuration is data, not a kernel call. A `ModuleSource` can be a filesystem
path, a URL, or bytes; capability discovery uses the manifest, not a live
instance.

Wasmtime specifics:

- share one `Engine`;
- compile/deserialize a `Module` on first use, cache an `InstancePre`;
- use Wasmtime's compilation cache for CLI/CI;
- optionally precompile at install time;
- surface a missing capability as a typed error, then retry after loading.

Web specifics:

- `WebAssembly.instantiateStreaming` on demand;
- content-hash URLs and long-lived HTTP caching;
- optional `WebAssembly.Module` caching in IndexedDB;
- the worker owns the instance; the main thread sends serialized buffers.

Cross-module shape exchange is the hard part. Start with a host-owned shape
arena keyed by opaque IDs, where each module serializes BRep/mesh data in and out.
Only move to shared linear memory (dynamic linking) if profiling proves the
serialization cost dominates.

### 5.5 Backend selection without Cargo feature traps

Cargo features are additive. Two mutually exclusive backends in one dependency
graph will unify, not switch. Use one of:

- **separate crates** (`ferrocad_occt_native`, `ferrocad_occt_wasm_host`,
  `ferrocad_occt_wasm_web`) selected by the application, with
  `ferrocad_occt` generic over `GeometryBackend`; or
- one `fc-occt-*` mode feature plus a `compile_error!` when more than one mode
  is enabled.

The crate split is cleaner for `fc-occt-wasm-host` vs `fc-occt-wasm-web`, because Wasmtime and
`wasm-bindgen` have different target dependencies.

## 6. Composition dimension — modular kernel bundles

Bundles are not a third backend choice. They are how either backend consumes a
provider: a native link subset and a set of web modules. They improve native
link lines and web startup. CLI/CI may combine the selected bundles into one
`.wasm`; web publishes them as separate files so they can load independently.
The table below is a **starting map**, not a final link closure. OCCT toolkit
dependencies are transitive; derive the real closure with link tests per target
and OCCT version.

| Bundle feature | Candidate toolkits | Use case | Loading |
| --- | --- | --- | --- |
| **`fc-occt-bundle-core`** | `TKernel`, `TKMath`, `TKBRep`, `TKTopAlgo`, `TKPrim`, `TKBO`, `TKFillet`, `TKMesh`, plus the geometry/healing closure they require | Primitives, booleans, fillets, tessellation | Startup |
| **`fc-occt-bundle-step`** | `TKDESTEP`, `TKXCAF`, `TKCAF`, `TKLCAF`, plus `TKXSBase`/`TKDE` closure | STEP import/export; heavy | Lazy (web) |
| **`fc-occt-bundle-misc`** | `TKDEIGES`, `TKDESTL`, and `TKDEOBJ` if the pinned OCCT provides it | IGES/STL/OBJ exchange | Lazy |
| **`fc-occt-bundle-hlr`** | `TKHLR` | 2D hidden-line-removal drawings | Desktop or lazy web |
| **`fc-occt-bundle-all`** | Union of the above | Compatibility and feature parity | Provider-dependent |

Notes:

- The **Loading** column is a runtime policy. Bundle features select what is
  packaged and available; disabling a bundle feature omits that module (or
  toolkit) entirely.
- `TKVCAF` is a visualization/OCAF toolkit, not a STEP requirement; do not add
  it to `fc-occt-bundle-step` without a link test that proves it is needed.
- `TKDEOBJ` may not exist in every OCCT version; treat it as conditional.
- The final bundle list should be generated from the link closure of a small
  representative API surface, not copied from a slide.

## 7. Feature matrix and defaults

All user-facing modes and bundles use the `fc-occt-` prefix. Put them on the
`ferrocad_occt` facade, not on the `ferrocad_occt_cxx` sys crate: the sys crate
is native-only and has no kernel-provider modes.

Target crate split:

| Crate | Role | Enabled by |
| --- | --- | --- |
| `ferrocad_occt` | Facade, safe API/Part semantics, feature selection | always |
| `ferrocad_occt_native` | `OcctBackend` over `ferrocad_occt_cxx` | `fc-occt-native-*` |
| `ferrocad_occt_wasm_host` | Wasmtime backend | `fc-occt-wasm-host` |
| `ferrocad_occt_wasm_web` | Web Worker backend | `fc-occt-wasm-web` |
| `ferrocad_occt_cxx` | Raw cxx bridge (native only) | native dependency |
| `ferrocad_occt_artifacts` | Manifest, download, digest/attestation verification | shared |

Today `ferrocad_occt` depends directly on `ferrocad_occt_cxx`. The target moves
that dependency into `ferrocad_occt_native`, so the default wasm-host build does
not compile C++. This is a breaking crate-layout change; do it before the first
stable release.

| Mode feature | Kernel source | C++ compiler? | Provenance | Best for |
| --- | --- | --- | --- | --- |
| **`fc-occt-wasm-host`** *(default)* | FerroCAD CI `.wasm` via Wasmtime | **No** | GitHub SLSA L3 target | Zero-toolchain onboarding, portable CLIs, sandboxed servers |
| **`fc-occt-wasm-web`** | Modular `.wasm` (`core` + lazy bundles) in the browser | **No** for JS/TS consumers | GitHub SLSA L3 target | Browser CAD with fast time-to-interactive |
| **`fc-occt-native-system`** | OS package or preinstalled prefix (`pkg-config`/CMake/paths) | Yes (PCH/unity `cxx`) | OS vendor or user prefix | Linux distros, users who already have OCCT, strict dynamic linking |
| **`fc-occt-native-attested`** | FerroCAD CI native bundles | Yes (PCH/unity `cxx`) | GitHub SLSA L3 target | Windows/macOS developers, fast CI without system OCCT |
| **`fc-occt-native-source`** | Prefix built explicitly from `ferrocad/occt` | Yes (PCH/unity `cxx`) | Source hash | Air-gapped builds, custom patches, FerroCAD from source |

Recommended feature sets:

```toml
# Default: portable, zero-C++ CLI/CI
ferrocad_occt = "0.x"

# Native, first-party attested bundles (still needs C++17 for the bridge)
ferrocad_occt = { version = "0.x", default-features = false,
                  features = ["fc-occt-native-attested", "fc-occt-bundle-all"] }

# Native, preinstalled prefix
ferrocad_occt = { version = "0.x", default-features = false,
                  features = ["fc-occt-native-system", "fc-occt-bundle-all"] }

# Native, explicitly built source prefix (see the xtask command)
ferrocad_occt = { version = "0.x", default-features = false,
                  features = ["fc-occt-native-source", "fc-occt-bundle-all"] }

# Browser, progressive loading
# Enable every bundle the app may load; the startup policy loads core only.
ferrocad_occt = { version = "0.x", default-features = false,
                  features = ["fc-occt-wasm-web", "fc-occt-bundle-core",
                              "fc-occt-bundle-step", "fc-occt-bundle-hlr"] }
```

Proposed default feature set:

```toml
[features]
default = [
  "fc-occt-wasm-host",
  "fc-occt-bundle-core",
  "fc-occt-bundle-step",
]
```

`fc-occt-bundle-step` is in the default because STEP is table stakes for a CAD
kernel. `fc-occt-wasm-web` consumers should enable every bundle they may load
(for example core, step, and hlr) and set the runtime policy to lazy: the
initial download is core only. Enabling only `fc-occt-bundle-core` means STEP
and HLR are not packaged at all. `fc-occt-bundle-all` is the
compatibility/feature-parity choice.

Cargo caveats:

- `fc-occt-wasm-host` is a **native-host** mode (Wasmtime). It is not for
  `wasm32-unknown-unknown`; browser builds must use `default-features = false`
  and `fc-occt-wasm-web`.
- Default `fc-occt-wasm-host` pulls Wasmtime. Native users must use
  `default-features = false`; document this in the first README example.
- Modes are mutually exclusive. Enforce with separate crates or
  `compile_error!`; do not rely on users to enable exactly one.
- Bundle features are additive by design; `fc-occt-bundle-all` is the union.
- Bundle features decide what exists; `KernelConfig.policy` decides what is
  instantiated at startup. Do not confuse the two in docs or tests.
- Changing the default mode later is a semver-visible change. Do it before the
  first stable release.

## 8. Rollout order

### Phase 0 — baseline and conformance

- Measure native bridge compile time (clean/incremental) on Linux, macOS,
  Windows; record compiler versions.
- Measure native and WASM artifact sizes, STEP round-trip time, tessellation
  time, and baseline memory.
- Add the conformance suite from
  [`occt-binding-comparison.md`](occt-binding-comparison.md#5-what-ferrocad_occt_cxx-should-borrow):
  box, fillet, boolean, tessellate, STEP/BRep round-trip, null handle,
  `Standard_Failure` -> `Result`.
- **Exit:** a repeatable benchmark table and a conformance suite that runs
  against the current system kernel.

### Phase 1 — `ferrocad/occt` and `ferrocad/occt-dist`

- Create the thin OCCT fork with `PATCHES.md` and an `upstream` remote.
- Build OCCT 8.0.x (and 7.8.1 compatibility lane) with `BUILD_USE_PCH=ON` on
  Linux/macOS/Windows/WASM.
- Split `core`/`io-step`/`io-misc`/`hlr` archives and `.wasm` modules; publish
  SBOMs.
- Add `actions/attest-build-provenance` and a custom `actions/attest`
  predicate; verify with `gh attestation verify`.
- Publish to GitHub Releases with content hashes.
- **Exit:** a clean machine can consume a bundle; a tampered bundle fails
  verification; the `fc-occt-wasm-host` backend can fetch the default artifact.

### Phase 2 — `fc-occt-wasm-host` default

- Implement `ferrocad_occt_wasm_host` over the attested `.wasm` module.
- Split the facade so `ferrocad_occt_cxx` is optional and only
  `ferrocad_occt_native` compiles C++.
- Make `fc-occt-wasm-host` the default feature set for `ferrocad_occt`.
- Run the conformance suite on the WASM backend.
- Benchmark against native; publish the ratio and binary size.
- **Exit:** `cargo add` + `cargo run` works without a C++ compiler on clean
  Linux/macOS/Windows, and a `wasm32` build selects `fc-occt-wasm-web` with
  default features disabled.

### Phase 3 — native providers and PCH/unity

- Add `pkg-config` discovery and runtime-path configuration for
  `fc-occt-native-system`.
- Add attested download + fail-closed verification for
  `fc-occt-native-attested`.
- Add the explicit `xtask`/CLI source provisioning and
  `fc-occt-native-source`.
- Add PCH/unity compilation for the 60 `cxx` modules.
- Emit build-info constants: OCCT version, provider, bundles, C++ standard,
  compiler, wasm EH mode.
- **Exit:** native build on all three OSes without manual OCCT; measured bridge
  compile target met or documented; FerroCAD's workspace uses
  `default-features = false` + `fc-occt-native-*`.

### Phase 4 — `fc-occt-wasm-web`

- Ship `core.wasm` for startup and lazy `io-step.wasm`/`io-misc.wasm`/
  `hlr.wasm`.
- Add the Layer 2B `ModuleLoader`/`WebWorker`, the Layer 3 `Capability` seam,
  and the Layer 4 `KernelConfig`.
- Add content-hash caching and a versioned module ABI.
- Add a serialized-buffer shape exchange and a host-owned shape arena.
- **Exit:** viewport time-to-interactive budget met; STEP import and drawings
  load on demand.

### Phase 5 — hardening

- Reproducible builds and SBOM checks in CI.
- Fuzz/sanitize the bridge boundary (null handles, foreign shapes, exceptions).
- Upstream the OCCT 8 compatibility shim and the `Standard_Failure`
  translation pattern to `bschwind/opencascade-rs`.
- Document the LGPL relinking story for each provider and backend.
- Keep the OCCT fork patch queue small and rebased.

## 9. Risks and open questions

- **Default is heavy.** `fc-occt-wasm-host` pulls Wasmtime and a wasm artifact.
  Native users must opt out; the first README example must show the exact
  feature flags. Measure binary size and compile time.
- **Default target mismatch.** `fc-occt-wasm-host` is a native-host mode, not a
  `wasm32` mode. Browser builds must disable defaults and select
  `fc-occt-wasm-web`; make this impossible to miss in the docs and CI.
- **Facade refactor.** `ferrocad_occt` currently depends directly on
  `ferrocad_occt_cxx`. Moving the native backend behind `fc-occt-native-*` is a
  breaking crate-layout change; do it before the first stable release.
- **Native is not zero-C++.** The C++17 requirement remains for the bridge glue;
  PCH/unity only reduces its cost. Communicate this precisely.
- **Attestation trust.** GitHub/Sigstore becomes part of the build trust chain.
  Pin the policy, support offline bundles, and document the escape hatch. SLSA
  level claims depend on the workflow, not just on `actions/attest`.
- **Browser attestation.** Browsers cannot practically verify Sigstore at
  runtime. Verify at publish/CI and pin hashes in the app or npm manifest.
- **PCH/unity fragility.** ODR violations, symbol collisions, compiler-specific
  flags, worse incremental builds, and higher memory use are real. Keep a
  per-module fallback and test all three compilers.
- **Wasmtime performance.** 1.2×–2× slower is an expectation, not a guarantee.
  Memory64, threads, AOT startup, and serialization may dominate. Benchmark
  FerroCAD's workloads.
- **Lazy shape exchange.** Cross-module serialization may cost more than
  expected. Start with a host-owned arena; only adopt dynamic linking if
  profiling justifies it.
- **Bundle closure.** The toolkit table is a starting point; link tests per
  target/OCCT version decide the real set. A wrong split breaks STEP or HLR in
  subtle ways.
- **Fork maintenance.** A thin patch queue is manageable; a divergent OCCT fork
  is not. Every patch needs an upstream issue and a removal condition.
- **Source provisioning.** `fc-occt-native-source` must not silently run CMake
  in `build.rs`; a missing prefix should fail with the exact `xtask` command.
- **Cargo feature unification.** Separate crates are safer than five mutually
  exclusive features in one crate.
- **LGPL.** Attestation does not change the license. Dynamic relinking, static
  linking, and a WASM combined work need a documented, reviewed position.

## 10. Success criteria

- Default: `cargo add ferrocad_occt` builds and runs a box/fillet/STEP smoke
  test on clean Linux/macOS/Windows without a C++ compiler.
- Native: `fc-occt-native-attested` or `fc-occt-native-system` builds with the
  documented feature set; measured bridge compile target met.
- Provenance: every downloaded artifact verifies against a pinned policy;
  tampering fails closed; OS/preinstalled prefixes are recorded as a provider.
- WASM web: `core` loads at startup; STEP/HLR load on demand; startup budget met.
- Semantics: the same `GeometryBackend` conformance suite passes on native and
  WASM.
- Modularity: `fc-occt-bundle-core` links and loads without STEP/HLR; bundles
  compose.
- Source: `fc-occt-native-source` consumes an explicitly built prefix and
  `cargo build` never invokes OCCT's CMake.
- Documentation: a trust-chain document, an SBOM, per-backend performance
  numbers, and the exact feature snippets for every mode.

## Appendix: references

- SLSA: <https://slsa.dev/>
- GitHub Artifact Attestations:
  <https://docs.github.com/en/actions/security-for-github-actions/using-artifact-attestations>
- `actions/attest-build-provenance`:
  <https://github.com/actions/attest-build-provenance>
- `gh attestation verify`:
  <https://cli.github.com/manual/gh_attestation_verify>
- Wasmtime: <https://wasmtime.dev/>
- Binaryen `wasm-split`: <https://github.com/WebAssembly/binaryen>
- OCCT build options (`BUILD_USE_PCH`):
  <https://github.com/Open-Cascade-SAS/OCCT>
- `cxx` / `cxx-build`: <https://cxx.rs/>
- FerroCAD's geometry seam:
  `ferrocad_geom::GeometryBackend` in the FerroCAD workspace.
