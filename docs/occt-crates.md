# OCCT in Rust: crate and project map

Generated from `docs/occt-crates.json` and `docs/occt-projects.json` on 2026-12-02. Edit the JSON, not this file.

Curated, not exhaustive. Numeric popularity fields are null until tools/occt_crates.py --refresh is run; absence of a crate means not yet found, not proven not to exist.

For a hand-written, curated tour of the highlighted bindings and projects, see [`occt-highlights.md`](occt-highlights.md).

## Crates and repositories

| Crate | Layer | Binding | OCCT | Status | GitHub stars | crates.io downloads | Used by |
| --- | --- | --- | --- | --- | ---: | ---: | --- |
| [opencascade](https://crates.io/crates/opencascade) | high-level-safe-api | cxx | 7.8.1 | active | 276 | 7,286 | opencascade-rs, oxide360, parcad |
| [opencascade-sys](https://crates.io/crates/opencascade-sys) | low-level-bindings | cxx | 7.8.1 | active | 276 | 9,687 | opencascade, opencascade-rs, anvil, cadara, simple-image-converter, oxide360, parcad |
| [occt-sys](https://crates.io/crates/occt-sys) | kernel-build | cmake | 7.8.1 | active | 0 | - | opencascade-sys, opencascade-rs, ductile, cadet, parcad |
| [occt-rs](https://github.com/occt-rs/occt-rs) | low-level-bindings | custom | 7.8.0 | early | 4 | - |  |
| [occt-wasm](https://crates.io/crates/occt-wasm) | wasm-binding | wasm | 8.0.1 | active | 80 | 1,285 | brepjs, gridfinity-layout-tool, monstertruck, step-redox, lerouxb-cad |
| [cadrum](https://crates.io/crates/cadrum) | high-level-parametric-cad | custom-cxx-bridge | 8.0.1 | active | 76 | - | mesh-organiser, musubicad, fission180, alphastell |
| [chijin](https://crates.io/crates/chijin) | low-level-bindings | custom-cxx-bridge | 7.9 | deprecated | - | 485 |  |
| [occt-interop](https://crates.io/crates/occt-interop) | interop | unknown |  | unverified | - | 56 |  |
| [ferrocad_occt_cxx](https://crates.io/crates/ferrocad_occt_cxx) | low-level-bindings | cxx | 7.8.1, 8.0.1 | active | 0 | 41 | ferrocad_occt, ferrocad |
| [ferrocad_occt](https://crates.io/crates/ferrocad_occt) | geometry-backend | cxx | 7.8+, 8.0.1 | active | 9 | 108 | ferrocad |
| [opencascade-kicad-parser](https://crates.io/crates/opencascade-kicad-parser) | file-parser | none |  | active | 276 | 1,767 | opencascade-rs |
| [ferrocad_part](https://crates.io/crates/ferrocad_part) | downstream-workbench | cxx | 7.8+, 8.0.1 | active | 9 | 89 | ferrocad |
| [scratchcad-occt-sys](https://crates.io/crates/scratchcad-occt-sys) | low-level-bindings | custom-cxx-bridge | 7.8.1 | archived | 4 | 102 | scratchcad-occt-rhai, scratchcad |
| [scratchcad-occt-rhai](https://github.com/scratchcad/scratchcad) | scripting-api | rhai | 7.8.1 | source-only | 4 | - | scratchcad |
| [occt-rs (bherbruck)](https://github.com/bherbruck/occt-rs) | high-level-safe-api | c-abi |  | early | 0 | - |  |
| [occt-bridge](https://github.com/BenjaminGrandstaff/opencascade-c-bridge) | low-level-bindings | c-abi |  | early | 0 | - |  |

### Forks and source repositories

| Repository | Kind | Status | Crates | Evidence |
| --- | --- | --- | --- | --- |
| [opencascade-rs](https://github.com/bschwind/opencascade-rs) | upstream-monorepo | active | opencascade, opencascade-sys, occt-sys | https://github.com/bschwind/opencascade-rs |
| [occt-rs](https://github.com/occt-rs/occt-rs) | independent-binding-repo | early | occt-rs | https://github.com/occt-rs/occt-rs |
| [occt-wasm](https://github.com/andymai/occt-wasm) | wasm-binding-monorepo | active | occt-wasm | https://github.com/andymai/occt-wasm |
| [ferrocad_occt_cxx](https://github.com/ferrocad/ferrocad_occt_cxx) | fork | active-fork | ferrocad_occt_cxx | https://github.com/ferrocad/ferrocad_occt_cxx |
| [opencascade-rs (lzpel fork)](https://github.com/lzpel/opencascade-rs) | fork | active-fork |  | https://github.com/lzpel/opencascade-rs/pull/1 |
| [opencascade-rs (TEECOM fork)](https://github.com/TEECOM/opencascade-rs) | fork | active-fork |  | https://github.com/TEECOM/opencascade-rs/pull/9 |
| [opencascade-rs (jpg0 fork)](https://github.com/jpg0/opencascade-rs) | fork | active-fork |  | https://github.com/jpg0/opencascade-rs/pull/1 |
| [occt-sys](https://github.com/tonarino/occt-sys) | kernel-build-helper | dormant | occt-sys | https://github.com/tonarino/occt-sys/pull/1 |
| [scratchcad-occt-rs](https://github.com/scratchcad/scratchcad-occt-rs) | predecessor-repository | archived |  | https://github.com/scratchcad/scratchcad/pull/39 |
| [scratchcad](https://github.com/scratchcad/scratchcad) | application-monorepo | archived | scratchcad-occt-sys, scratchcad-occt-rhai | https://github.com/scratchcad/scratchcad/pull/39 |
| [cadrum](https://github.com/lzpel/cadrum) | high-level-cad-repository | active | cadrum | https://github.com/openjournals/joss-reviews/issues/11355 |
| [opencascade-wasm32-unknown-unknown-example](https://github.com/lzpel/opencascade-wasm32-unknown-unknown-example) | wasm-example | active |  | https://github.com/lzpel/opencascade-wasm32-unknown-unknown-example/issues/1 |
| [opencascade-rs (happyrust fork)](https://github.com/happyrust/occt-rs) | fork | active-fork | opencascade, opencascade-sys, occt-sys | https://github.com/happyrust/occt-rs |
| [opencascade-rs (a-givertzman fork)](https://github.com/a-givertzman/opencascade-rs) | fork | dormant | opencascade, opencascade-sys, occt-sys | https://github.com/a-givertzman/opencascade-rs |

## Downstream projects

| Project | Language | Uses | Confidence | Evidence |
| --- | --- | --- | --- | --- |
| [FerroCAD](https://github.com/ferrocad/ferrocad) | Rust, Python | ferrocad_occt_cxx, ferrocad_occt, ferrocad_part | documented | https://github.com/ferrocad/ferrocad/tree/main/crates/ferrocad_occt |
| [opencascade-rs viewer and examples](https://github.com/bschwind/opencascade-rs) | Rust | opencascade, opencascade-sys, occt-sys, opencascade-kicad-parser | documented | https://github.com/bschwind/opencascade-rs |
| [brepjs](https://github.com/andymai/brepjs) | TypeScript, JavaScript | occt-wasm | documented | https://brepjs.dev/ |
| [gridfinity-layout-tool](https://github.com/andymai/gridfinity-layout-tool) | TypeScript, JavaScript | occt-wasm | observed | https://github.com/andymai/gridfinity-layout-tool/pull/5243 |
| [monstertruck](https://github.com/codeandsolder/monstertruck) | Rust | occt-wasm | observed | https://github.com/codeandsolder/monstertruck/pull/156 |
| [step-redox](https://github.com/codeandsolder/step-redox) | Rust | occt-wasm | observed | https://github.com/codeandsolder/step-redox/pull/110 |
| [mesh-organiser](https://github.com/Tanguille/mesh-organiser) | Rust | cadrum | observed | https://github.com/Tanguille/mesh-organiser/pull/208 |
| [ScratchCAD](https://github.com/scratchcad/scratchcad) | Rust, Rhai | scratchcad-occt-sys, scratchcad-occt-rhai | documented | https://github.com/scratchcad/scratchcad/pull/39 |
| [Cadara](https://github.com/maximmaxim345/cadara) | Rust | opencascade-sys | observed | https://github.com/maximmaxim345/cadara/pull/95 |
| [Anvil](https://github.com/paramatrix-dev/anvil) | Rust | opencascade-sys | observed | https://github.com/paramatrix-dev/anvil/pull/13 |
| [SimpleImageConverter](https://github.com/BelongaGezza/SimpleImageConverter) | Rust | opencascade-sys | observed | https://github.com/BelongaGezza/SimpleImageConverter/pull/22 |
| [Ductile](https://github.com/Tomakase/Ductile) | Rust | occt-sys | documented | https://github.com/Tomakase/Ductile/blob/main/crates/occt-bridge/Cargo.toml |
| [MusubiCAD](https://github.com/rsasaki0109/MusubiCAD) | Rust | cadrum | documented | https://github.com/rsasaki0109/MusubiCAD/blob/main/modules/kernel-occt/Cargo.toml |
| [Fission 180](https://github.com/1hp-left/Fission180) | Rust | cadrum | documented | https://github.com/1hp-left/Fission180/blob/main/crates/openfusion-core/Cargo.toml |
| [cadet](https://github.com/hugodrak/cadet) | Rust | occt-sys | documented | https://github.com/hugodrak/cadet/blob/main/crates/cadet-kernel/Cargo.toml |
| [ParCAD](https://github.com/ierehon1905/parcad) | Rust, JavaScript | opencascade, opencascade-sys, occt-sys | documented | https://github.com/ierehon1905/parcad/blob/main/vendor/occt-sys/Cargo.toml |
| [Oxide360](https://github.com/Defanoux/Oxide360) | Rust | opencascade, opencascade-sys | documented | https://github.com/Defanoux/Oxide360/blob/main/Cargo.toml |
| [cad (lerouxb)](https://github.com/lerouxb/cad) | TypeScript | occt-wasm | documented | https://github.com/lerouxb/cad/blob/main/package.json |
| [alphastell](https://github.com/lzpel/alphastell) | Rust | cadrum | documented | https://github.com/lzpel/alphastell |
| [cadorange](https://github.com/LAU-MARS/cadorange) | TypeScript | occt.ts | documented | https://github.com/LAU-MARS/cadorange |
| [3Dto2D](https://github.com/Misakago/3Dto2D) | JavaScript | opencascade.js, occt-import-js | documented | https://github.com/Misakago/3Dto2D/blob/main/package.json |
| [cad-3d-viewer (tegos)](https://github.com/tegos/cad-3d-viewer) | TypeScript | occt-import-js | documented | https://github.com/tegos/cad-3d-viewer |

## Watchlist

Projects that use OCCT but whose binding or crate was not identified.

| Project | Language | OCCT usage | Confidence | Evidence |
| --- | --- | --- | --- | --- |
| [tscad](https://github.com/LukasHechenberger/tscad) | Rust | unmapped | observed | https://github.com/LukasHechenberger/tscad/issues/77 |
| [OpenChuckCAM](https://github.com/OpenChuckCAM/OpenChuckCAM) |  | in-house-wrapper | observed | https://github.com/OpenChuckCAM/OpenChuckCAM/pull/4 |
| [qoob3d](https://github.com/COQOON-labs/qoob3d) |  | unmapped | observed | https://github.com/COQOON-labs/qoob3d/pull/2 |
| [rCAD](https://github.com/JonasMerrell/cad-rust-app) | Rust | unmapped | inferred | https://github.com/JonasMerrell/cad-rust-app/pull/141 |
| [OpenFusionCAD](https://github.com/cyborgroid/OpenFusionCAD) | Rust, C# | unmapped | inferred | https://github.com/cyborgroid/OpenFusionCAD/issues/1 |
| [tridi](https://github.com/rccnroll/tridi) | Rust, Python | unmapped | inferred | https://github.com/rccnroll/tridi/pull/13 |
| [cndt](https://github.com/zitlem/cndt) |  | direct-or-unmapped | observed | https://github.com/zitlem/cndt/issues/2 |
| [Mittens](https://github.com/DonSqualo/Mittens) |  | unmapped | inferred | https://github.com/DonSqualo/Mittens/issues/18 |
| [cadcore](https://github.com/YATSKOVSKYI/cadcore) |  | unmapped | inferred | https://github.com/YATSKOVSKYI/cadcore/issues/2 |
| [stepv](https://github.com/vig-os/stepv) |  | unmapped | observed | https://github.com/vig-os/stepv/issues/1 |
| [NexSolid-Kernal](https://github.com/BrixLabs-Admin/NexSolid-Kernal) |  | unmapped | inferred | https://github.com/BrixLabs-Admin/NexSolid-Kernal/issues/13 |
| [ShapeCraft](https://github.com/jackharvest/shapecraft) | Rust | in-house-wrapper | documented | https://github.com/jackharvest/shapecraft |
| [Limo-CAD](https://github.com/limo-cad/Limo-CAD) | Rust | in-house-wrapper | documented | https://github.com/limo-cad/Limo-CAD |
| [QymCAD](https://github.com/QymIs-Tech/QymCAD) | Rust | in-house-wrapper | documented | https://github.com/QymIs-Tech/QymCAD/issues/309 |
| [BuilderCraft](https://github.com/cameronprops/BuilderCraft) |  | unmapped | inferred | https://github.com/cameronprops/BuilderCraft/issues/26 |

## Non-Rust bindings (context)

| Binding | Language | Status | Repository |
| --- | --- | --- | --- |
| pythonocc-core | Python | active | https://github.com/tpaviot/pythonocc-core |
| OCP | Python | active | https://github.com/CadQuery/OCP |
| opencascade.js | JavaScript/TypeScript | active | https://github.com/ocscripts/opencascade.js |
| occt-import-js | JavaScript/TypeScript | active | https://github.com/kovacsv/occt-import-js |
| occt.ts | TypeScript | active | https://github.com/LAU-MARS/opencascade-ts |

## Refresh

```sh
python3 tools/occt_crates.py --check
GITHUB_TOKEN=... python3 tools/occt_crates.py --refresh
python3 tools/occt_crates.py --discover
python3 tools/occt_crates.py --markdown
```
