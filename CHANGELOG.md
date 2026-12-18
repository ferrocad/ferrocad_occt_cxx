# Changelog

## v0.5.6 (unreleased)

**Loft controls and status for `BRepOffsetAPI_ThruSections`.** The ruled
constructor overload `BRepOffsetAPI_ThruSections_new_ruled(is_solid, ruled, pres3d)`
is bridged alongside `SetSmoothing`, `SetMaxDegree`, `SetMutableInput`,
`IsMutableInput` and `GetStatus` (`BRepFill_ThruSectionErrorStatus`). This lets
the backend build ruled lofts, keep caller wires immutable, and report OCCT's
own trim/section failure status instead of a generic not-done.

## v0.5.5 (unreleased)

**`BRepOffsetAPI_ThruSections::AddVertex` is bridged.** Upstream `makeLoft`
accepts a vertex section, which is how a loft ends in an apex (a cone-like
solid); the binding could only add wires. `tests/offsets.rs` lofts a triangle to
a vertex and checks the pyramid volume.

## v0.5.4 (unreleased)

**`BRepOffsetAPI_DraftAngle` is bridged.** A checked
`BRepOffsetAPI_DraftAngle_build_shape(shape, faces, direction, angle, neutral, progress)`
constructs the operator, adds each face, builds and validates the result under
`occt_guarded`; `Add` and `Build` both raise for an ordinary refusal (a face that
does not cross the neutral plane), and were otherwise unreachable through the
`noexcept` shim. This is the general partial draft: tilt some side faces of an
arbitrary body, not only a whole straight prism. `tests/offsets.rs` drafts a
cylinder wall into a cone.

## v0.5.3 (unreleased)

**The Gauss-Kronrod volume overload is bridged.**
`BRepGProp::VolumePropertiesGK` shares its C++ name across two overloads; the
shape one is now bound as
`VolumePropertiesGKProps(shape, props, eps, only_closed, use_span, cg_flag, i_flag, skip_shared) -> f64`.
Its `use_span` flag splits a B-spline face at its knots before integrating.

The v0.5.2 adaptive `Eps` overload is not enough on its own: its error
estimator is driven by the mass and can report convergence while the value is
still percent-level wrong on a swept B-spline solid. A wavy B-spline sheet
extruded 3 mm has a true volume of exactly 189 (3 × the projected 7 × 9
footprint); fixed order said 190.404, `VolumeProperties(…, Eps)` said 191.759
while claiming a 1e-15 error, and `VolumePropertiesGK(…, use_span = true)` says
189.0000000000. The same call is *faster* here than the adaptive one. Computing
the centre of mass or inertia through GK (`cg_flag`/`i_flag`) is much slower, so
callers that only need the volume should leave both false.

## v0.5.2 (unreleased)

**The adaptive Gauss property overloads are bridged.** The fixed-order
`SurfaceProperties`/`VolumeProperties` calls integrate each face's trimming
boundary with one quadrature rule. When that boundary turns sharply the rule can
be badly wrong even for a correct solid — two near-tangent cylinders are the
classic case, where a common's volume came out ~4.5e-4 high. The two `Eps`
overloads now have bindings, sharing the C++ name through `#[cxx_name]`:

- `BRepGProp::SurfacePropertiesEps(shape, props, eps, skip_shared) -> f64`
- `BRepGProp::VolumePropertiesEps(shape, props, eps, only_closed, skip_shared) -> f64`

Each returns the relative error the adaptive integration reached. With
`eps = 1e-5` the bicylinder's volume and area match closed form to ~1e-10
relative, where the fixed-order call was out by ~1e-4. `tests/properties.rs`
pins both results. Additive: the fixed-order bindings stay.

## v0.5.1 (unreleased)

**The offset-family builders return a validated shape.** `Build`, `Perform`,
`MakeThickSolidByJoin` and `PerformByJoin` can raise `Standard_Failure`, and
OCCT can report `IsDone()` with a **null** `Shape()` (an offset that collapses
every shell). Callers had to pair `IsDone()` and `Shape().IsNull()` by hand and
still risked a `ShapeType()` fault on the null they missed
(ferrocad/ferrocad#82). Each operation now has one checked twin that performs
under `occt_guarded`, requires `IsDone()` and rejects a null shape:

- `BRepOffsetAPI_MakeOffset_perform_shape`
- `BRepOffsetAPI_MakeOffsetShape_perform_by_join_shape`
- `BRepOffsetAPI_MakeThickSolid_make_thick_solid_by_join_shape`
- `BRepOffsetAPI_ThruSections_build_shape`
- `BRepOffsetAPI_MakePipeShell_shape` and
  `BRepOffsetAPI_MakePipeShell_make_solid` (the pipe is built first, then
  optionally closed into a solid, so the shape is validated separately)
- `BRepOffsetAPI_MakeEvolved_shape` (the constructor performs)
- `tests/offsets.rs` pins a valid thick solid, a collapsed plate offset that
  must be `Err` rather than a null, and a valid planar offset.

Additive: the existing `_perform`/`_build` twins stay.

## v0.5.0 (unreleased)

**The primitive builders are fallible.** `BRepPrimAPI_Make*` raises
`Standard_Failure` for degenerate input (negative box dimensions, a zero
radius/height, a zero-length prism vector), which used to terminate through the
`noexcept` cxx shim before `IsDone()` could report it
(ferrocad/ferrocad#40, ferrocad/ferrocad#79).

- `BRepPrimAPI_MakeBox_new`, `..._MakeCylinder_new`, `..._MakeSphere_new`,
  `..._MakeCone_new`, `..._MakeRevol_new`, `..._MakePrism_new` and
  `..._MakeTorus_new` now return `Result<UniquePtr<...>>` via the shared
  `construct_unique_checked` helper.
- `Shape()` is replaced by `BRepPrimAPI_Make*_shape`, which builds under the
  guard, requires `IsDone()` and returns `Err` for a null shape. OCCT can report
  a done build with a null `Shape()` (an on-axis revolve is one case), and the
  null then faults in `ShapeType()` downstream.
- `tests/primitives.rs` pins the degenerate cases and the checked build path.

**Breaking:** the constructor return types changed and `Shape()` was renamed.

## v0.4.8 (unreleased)

**The remaining build/perform entry points are fallible.** The same
`Standard_Failure`/`noexcept` hazard as the fillet `Build` is closed for the
calls `ferrocad_occt` reaches, with one checked twin each:

- `BRepAlgoAPI_Cut_build`, `BRepAlgoAPI_Fuse_build`,
  `BRepAlgoAPI_Common_build`, `BRepAlgoAPI_Section_build`
- `BRepOffsetAPI_MakeOffset_perform`, `..._MakeOffset_build`,
  `..._MakePipeShell_build`, `..._ThruSections_build`,
  `..._MakeThickSolid_make_thick_solid_by_join`
- `GeomAPI_Interpolate_perform`
- `HLRAppli_ReflectLines_perform`

The shared `occt_guarded` helper in `bindings_common.hxx` does the translation,
so new wrappers need no per-module catch block.

## v0.4.7 (2026-12-07)

**The two-radius `BRepFilletAPI_MakeFillet::Add` is fallible.**
`BRepFilletAPI_MakeFillet_add_edge_two_radius_checked` catches
`Standard_Failure` the way the single-radius `_checked` twin does, so a
variable fillet whose radius law OCCT refuses returns `Err` instead of
aborting through the `noexcept` cxx shim:

- `BRepFilletAPI_MakeFillet_add_edge_two_radius_checked`

`ferrocad_occt::surface_ops::fillet_variable` now uses it for the unequal-radius
branch (and the already-checked single-radius twin for the equal branch).

## v0.4.6 (2026-12-05)

**wasm: HLR is now available.** `TKHLR` ships in the `occt-dist` wasm prefix, so
it joins the wasm link set (`OCCT_WASM_LIBS`), and the `hlr_appli` bridge
(`HLRAppli_ReflectLines`, i.e. `Shape.reflectLines` / hidden-line removal) is
built for `wasm32` as well as native. The module is no longer `cfg`-gated off for
wasm.

This unblocks `GeometryBackend::reflect_lines` over FerroCAD's sandboxed wasm OCCT
kernel; previously it was desktop-only.

**wasm: IGES export is now available.** `TKDEIGES` also ships in the wasm prefix
and is now linked, so `IGESControl_Writer` (`GeometryBackend::iges_bytes`, i.e.
`Shape.exportIges`) works over the guest. IGES **import** remains file-only:
OCCT's `IGESSelect_WorkLibrary` implements `ReadFile` but not `ReadStream` (unlike
STEP's), so `from_iges_bytes` keeps its temp-file staging on native and cannot run
where there is no filesystem.

## v0.4.5 (2026-12-03)

**Breaking:** the STEP bridge is now fallible. OCCT signals a failed STEP
operation with `Standard_Failure`, which used to escape into Rust and abort the
process (on wasm, `std::terminate`). Every STEP entry point catches it and
returns a `Result<_, cxx::Exception>` carrying the kernel's message:

- `step_control::read_step`
- `step_control::TransferRoots`
- `step_control::one_shape_step`
- `step_control::transfer_shape`
- `step_control::write_step`
- `step_control::write_step_stream`
- `step_control::read_step_stream`

Callers now receive `Err` with `what()` set to the OCCT message (for example
`Quantity_Date::Quantity_Date invalid parameters` from a host clock that reports
the epoch) instead of the host terminating. The `IFSelect_ReturnStatus` values are unchanged, so a
successful call still reports its status as before.

## v0.4.4 (2026-12-03)

**Breaking for wasm builds:** the wasm kernel must now be a FerroCAD
[`occt-dist`](https://github.com/ferrocad/occt-dist) prefix. The previous prebuilt
tarball is no longer supported.

The prefix ships the modern-EH `libc++`, `libc++abi` and `libunwind` it was built
with, so `wasm_runtime_libs` links those by name (`-lc++ -lc++abi -lunwind`, in
dependency order) plus wasi-libc's `c` from the sysroot. A prefix without them
fails with a message instead of falling through to a sysroot's legacy-EH
archives, which would silently produce a module that Wasmtime rejects.

`detect_wasm`'s guidance now points at `tools/wasm-prepare.sh` (which downloads
a pinned, manifest-verified `occt-dist` release). `TKFeat` is part of that
prefix; a prefix built without ModelingAlgorithms still warns rather than
failing at link time with an unexplained symbol.

## v0.4.3 (2026-12-02)

Adds `Geom_Surface` periodicity getters and the first batch of
`Geom_BSplineSurface` editing shims used by FerroCAD's Part surfaces. The
mutators take `Pin<&mut Handle_Geom_BSplineSurface>` so the surface is edited in
place, and translate `Standard_Failure` into `Result<...>`.

Periodicity getters (plain `&Handle_Geom_Surface`):

* `Geom_Surface_IsUPeriodic(surface)`
* `Geom_Surface_IsVPeriodic(surface)`
* `Geom_Surface_UPeriod(surface)`
* `Geom_Surface_VPeriod(surface)`

`Geom_BSplineSurface` mutators:

* `HandleGeomBSplineSurface_IncreaseDegree(surface, u_degree, v_degree)`
* `HandleGeomBSplineSurface_IncreaseUMultiplicity(surface, u_index, m)`
* `HandleGeomBSplineSurface_IncreaseUMultiplicity_range(surface, from_index, to_index, m)`
  (same C++ symbol name, 3-argument overload resolved by arity)
* `HandleGeomBSplineSurface_IncreaseVMultiplicity(surface, v_index, m)`
* `HandleGeomBSplineSurface_IncreaseVMultiplicity_range(surface, from_index, to_index, m)`
  (same C++ symbol name, 3-argument overload resolved by arity)
* `HandleGeomBSplineSurface_IncrementUMultiplicity(surface, from_index, to_index, step)`
* `HandleGeomBSplineSurface_IncrementVMultiplicity(surface, from_index, to_index, step)`
* `HandleGeomBSplineSurface_InsertUKnots(surface, knots, multiplicities, tolerance, add)`
* `HandleGeomBSplineSurface_InsertVKnots(surface, knots, multiplicities, tolerance, add)`
* `HandleGeomBSplineSurface_RemoveUKnot(surface, index, m, tolerance) -> Result<bool>`
* `HandleGeomBSplineSurface_RemoveVKnot(surface, index, m, tolerance) -> Result<bool>`
* `HandleGeomBSplineSurface_SetPoleRow(surface, u_index, poles, weights)`
* `HandleGeomBSplineSurface_SetPoleRow_no_weights(surface, u_index, poles)`
  (same C++ symbol name, 3-argument overload resolved by arity)
* `HandleGeomBSplineSurface_SetWeightRow(surface, u_index, weights)`
* `HandleGeomBSplineSurface_ExchangeUV(surface)`
* `HandleGeomBSplineSurface_Segment(surface, u1, u2, v1, v2, u_tolerance, v_tolerance)`

`Geom_BSplineSurface` and `Geom_Surface` live in **TKG3d**, which both the
native and prebuilt wasm OCCT 8.0.1 images already link, so no OCCT rebuild is
needed for this release.

## v0.4.2 (2026-12-02)

Adds the B-spline curve editing shims used by FerroCAD's Part curves. All six
wrap existing `Geom_BSplineCurve` mutators, take `Pin<&mut Handle_Geom_BSplineCurve>`
so the curve is edited in place, and translate `Standard_Failure` into
`Result<()>`:

* `HandleGeomBSplineCurve_IncreaseDegree(curve, degree)`
* `HandleGeomBSplineCurve_IncreaseMultiplicity(curve, index, m)` (2-argument
  overload)
* `HandleGeomBSplineCurve_IncreaseMultiplicity(curve, from_index, to_index, m)`
  (3-argument overload; exposed in Rust as
  `HandleGeomBSplineCurve_IncreaseMultiplicity_range`, same C++ symbol
  resolved by arity)
* `HandleGeomBSplineCurve_IncrementMultiplicity(curve, from_index, to_index, mult_increment)`
* `HandleGeomBSplineCurve_InsertKnots(curve, knots, multiplicities, tolerance, add)`
* `HandleGeomBSplineCurve_SetKnot(curve, index, value, multiplicity)`

`Geom_BSplineCurve` lives in **TKG3d**, which both the native and prebuilt wasm
OCCT 8.0.1 images already link, so no OCCT rebuild is needed for this release.

## v0.3 (2026-08-22)

(sorry this is basically a paste of auto-generated github release notes)

* Update occt-sys to version 0.3 by @bschwind in https://github.com/bschwind/opencascade-rs/pull/125
* Using installed version OpenCASCADE by @katyo in https://github.com/bschwind/opencascade-rs/pull/87
* Small fixups by @bschwind in https://github.com/bschwind/opencascade-rs/pull/128
* Support creating wires out of unordered edges by @bschwind in https://github.com/bschwind/opencascade-rs/pull/131
* Make tolerance of meshing operations configurable by @julianschuler in https://github.com/bschwind/opencascade-rs/pull/121
* Variable Fillets by @bschwind in https://github.com/bschwind/opencascade-rs/pull/130
* Add creating wire from ordered points by @julianschuler in https://github.com/bschwind/opencascade-rs/pull/134
* Support loading a STEP file from the viewer app args by @bschwind in https://github.com/bschwind/opencascade-rs/pull/133
* Add an edge_type() function to Edge by @bschwind in https://github.com/bschwind/opencascade-rs/pull/138
* Add example: turners's cube by @mkovaxx in https://github.com/bschwind/opencascade-rs/pull/139
* Add a surface_area() function to Face by @bschwind in https://github.com/bschwind/opencascade-rs/pull/140
* Add Shell::loft(wires) and underlying machinery by @mkovaxx in https://github.com/bschwind/opencascade-rs/pull/142
* More Primitive Shapes by @bschwind in https://github.com/bschwind/opencascade-rs/pull/141
* Extend Shape::faces_along_ray to return a LineFaceHitPoint with more info by @mkovaxx in https://github.com/bschwind/opencascade-rs/pull/147
* Re-add the intersect function by @bschwind in https://github.com/bschwind/opencascade-rs/pull/150
* Offset for Face and Wire by @mkovaxx in https://github.com/bschwind/opencascade-rs/pull/145
* Update simple-game/wgpu all those dependencies by @bschwind in https://github.com/bschwind/opencascade-rs/pull/154
* Sweep Faces and Wires along a path by @mkovaxx in https://github.com/bschwind/opencascade-rs/pull/155
* Support pan, rotate and zoom camera operations by @skywhale in https://github.com/bschwind/opencascade-rs/pull/108
* Add BRepBuilderAPI_MakeShapeOnMesh by @DSchroer in https://github.com/bschwind/opencascade-rs/pull/156
* Add the beginning of a very simplistic kicad board file parser by @bschwind in https://github.com/bschwind/opencascade-rs/pull/94
* Add make solid and shell constructors by @DSchroer in https://github.com/bschwind/opencascade-rs/pull/157
* Rerun build script if env var changes by @DSchroer in https://github.com/bschwind/opencascade-rs/pull/158
* fix: double free segfault when using Handle_Poly_Triangulation_ctor by @DSchroer in https://github.com/bschwind/opencascade-rs/pull/159
* fix: emscripten unable to find OCCT by @DSchroer in https://github.com/bschwind/opencascade-rs/pull/161
* Fix the problem that the windows-gnu environment failed to find wrapper.hxx by @yk0n9 in https://github.com/bschwind/opencascade-rs/pull/113
* Toggle hidden-line drawing with the X key in the viewer app by @bschwind in https://github.com/bschwind/opencascade-rs/pull/162
* Add a cable bracket example by @bschwind in https://github.com/bschwind/opencascade-rs/pull/167
* feat: write example model to STEP or STL file & refactor by @mkovaxx in https://github.com/bschwind/opencascade-rs/pull/174
* feat: variable radius pipe by @mkovaxx in https://github.com/bschwind/opencascade-rs/pull/175
* First pass at using wit-bindgen/wasmtime and WIT interfaces by @bschwind in https://github.com/bschwind/opencascade-rs/pull/173
* feat: construct Edge as B-spline interpolating points by @mkovaxx in https://github.com/bschwind/opencascade-rs/pull/177
* feat: gtransform API by @DSchroer in https://github.com/bschwind/opencascade-rs/pull/181
* Add a bracket for flat ethernet cables by @bschwind in https://github.com/bschwind/opencascade-rs/pull/168
* Zotac ZBOX Mount by @bschwind in https://github.com/bschwind/opencascade-rs/pull/169
* fix: allow cross compilation under builtin flag v2 by @fidoriel in https://github.com/bschwind/opencascade-rs/pull/185
* Keyboard Case V2 by @bschwind in https://github.com/bschwind/opencascade-rs/pull/170
* Add iges import and export by @fidoriel in https://github.com/bschwind/opencascade-rs/pull/186
* Update occt sys to 0.6 by @fidoriel in https://github.com/bschwind/opencascade-rs/pull/190
* Documentation: Link to OpenCascade website by @schubart in https://github.com/bschwind/opencascade-rs/pull/192
* Construct edge as a Bezier curve from control points by @mkovaxx in https://github.com/bschwind/opencascade-rs/pull/191
* More boolean ops for Face and CompoundFace by @mkovaxx in https://github.com/bschwind/opencascade-rs/pull/195
* Handle name conflict to fix Windows build by @bschwind in https://github.com/bschwind/opencascade-rs/pull/196
* Ability to cast a Face to a CompoundFace by @mkovaxx in https://github.com/bschwind/opencascade-rs/pull/197
* Small wgpu update by @bschwind in https://github.com/bschwind/opencascade-rs/pull/198
* [kicad-parser] Refactor data types by @mkovaxx in https://github.com/bschwind/opencascade-rs/pull/200
* Reduce Render Passes by @bschwind in https://github.com/bschwind/opencascade-rs/pull/203
* Render instanced line segments instead of line strips by @bschwind in https://github.com/bschwind/opencascade-rs/pull/204
* Update dependencies used for WASM execution by @bschwind in https://github.com/bschwind/opencascade-rs/pull/208
* Add section API by @tymokvo in https://github.com/bschwind/opencascade-rs/pull/207
* Add bounding box support by @tymokvo in https://github.com/bschwind/opencascade-rs/pull/212
* feat: `Shape::empty()` by @mkovaxx in https://github.com/bschwind/opencascade-rs/pull/215
* Add gp_Dir.Transform to opencascade-sys by @gmorenz in https://github.com/bschwind/opencascade-rs/pull/210
* Add BRep I/O support (Text and Binary) by @lzpel in https://github.com/bschwind/opencascade-rs/pull/218
* Split C++ bridge into multiple files by @bschwind in https://github.com/bschwind/opencascade-rs/pull/199
* Add translate/rotate/scale/mirror transform operations to Shape by @torusJKL in https://github.com/bschwind/opencascade-rs/pull/224
* Add safe downcasts from Shape to Wire/Face/Solid by @torusJKL in https://github.com/bschwind/opencascade-rs/pull/225
* Write multiple shapes to one STEP file by @torusJKL in https://github.com/bschwind/opencascade-rs/pull/226
* Expose BRepBuilderAPI_MakeFace::Add for faces with holes by @torusJKL in https://github.com/bschwind/opencascade-rs/pull/227
* Add a basic under-the-desk power brick bracket example by @bschwind in https://github.com/bschwind/opencascade-rs/pull/229

## v0.2 (2023-08-16)

The current version existing on crates.io when this CHANGELOG file was created. This version contains hand-written bindings to the C++ code, and the bindings were mostly made as they were needed, so many things are missing. You can create basic primitives and do things like chamfer/fillet edges, perform boolean operations on shapes, and export STL or STEP files.

There is a viewer app which lets you view your generated 3D model in a basic way, and there is a (very limited) WebAssembly hot reloading "engine" which lets you write model code and see it update when you save.
