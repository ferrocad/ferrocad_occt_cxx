#include <cstdint>
#include <BRepAlgo_Image.hxx>
#include <BRepBuilderAPI_TransitionMode.hxx>
#include <BRepOffsetAPI_DraftAngle.hxx>
#include <gp_Dir.hxx>
#include <gp_Pln.hxx>
#include <BRepOffsetAPI_MakeEvolved.hxx>
#include <BRepOffset_MakeOffset.hxx>
#include <BRepOffsetAPI_MakeOffset.hxx>
#include <BRepOffsetAPI_MakeOffsetShape.hxx>
#include <BRepOffsetAPI_MakePipe.hxx>
#include <BRepOffsetAPI_MakePipeShell.hxx>
#include <BRepOffsetAPI_MakeThickSolid.hxx>
#include <BRepFill_ThruSectionErrorStatus.hxx>
#include <BRepOffsetAPI_ThruSections.hxx>
#include <GeomAbs_JoinType.hxx>
#include <Law_Function.hxx>
#include <Message_ProgressRange.hxx>
#include <Standard_Failure.hxx>
#include <TopTools_ListOfShape.hxx>
#include <TopoDS.hxx>
#include <TopoDS_Shape.hxx>
#include <TopoDS_Vertex.hxx>
#include <TopoDS_Wire.hxx>
#include <bindings_common.hxx>
#include <stdexcept>

// MSVC only: a
// member-function pointer to `BRepOffsetAPI_MakePipeShell::SetLaw`
// doesn't exact-match `Handle_Law_Function` (a distinct subclass of
// `opencascade::handle<Law_Function>` under MSVC) against OCCT's own
// `Handle(Law_Function)`-typed parameter. A free-function wrapper
// sidesteps the pointer-type binding.
inline void BRepOffsetAPI_MakePipeShell_SetLaw(BRepOffsetAPI_MakePipeShell &shell, const TopoDS_Shape &profile,
                                               const Handle_Law_Function &law, bool with_contact,
                                               bool with_correction) {
  shell.SetLaw(profile, law, with_contact, with_correction);
}

inline void BRepOffsetAPI_MakeOffsetShape_PerformByJoin(BRepOffsetAPI_MakeOffsetShape &self,
                                                        const TopoDS_Shape &source, double offset,
                                                        double tolerance, BRepOffset_Mode mode,
                                                        bool intersection, bool self_intersection,
                                                        GeomAbs_JoinType join) {
  try {
    self.PerformByJoin(source, offset, tolerance, mode, intersection, self_intersection, join);
  } catch (const Standard_Failure &e) {
    const char *msg = e.GetMessageString();
    throw std::runtime_error(msg ? msg : "OpenCASCADE Standard_Failure");
  }
}

inline const BRepAlgo_Image &
BRepOffsetAPI_MakeOffsetShape_OffsetEdgesFromShapes(const BRepOffsetAPI_MakeOffsetShape &self) {
  return self.MakeOffset().OffsetEdgesFromShapes();
}

// `BRepOffsetAPI_MakeEvolved` for upstream's `Shape.makeEvolved`.
inline std::unique_ptr<BRepOffsetAPI_MakeEvolved> BRepOffsetAPI_MakeEvolved_new(
    const TopoDS_Shape &spine, const TopoDS_Shape &profile, GeomAbs_JoinType join,
    bool axe_prof, bool solid, bool prof_on_spine, double tolerance) {
  return std::unique_ptr<BRepOffsetAPI_MakeEvolved>(new BRepOffsetAPI_MakeEvolved(
      spine, TopoDS::Wire(profile), join, axe_prof, solid, prof_on_spine, tolerance));
}

// --- fallible perform/build -------------------------------------------------
// `Perform`, `Build` and `MakeThickSolidByJoin` can raise `Standard_Failure`;
// deliver it through cxx's `Result` shim instead of terminating.

// Validate the result of a completed offset-family operation. `Build()`,
// `Perform()` and `MakeThickSolidByJoin()` can report success while `Shape()`
// is null (an offset that collapses every shell is one case), and a null
// result faults in `ShapeType()` downstream. `IsDone()` is checked first so a
// failed build is reported as such rather than as a null shape.
template <typename Op>
inline std::unique_ptr<TopoDS_Shape> offset_result_shape(Op &op) {
  if (!op.IsDone()) {
    throw std::runtime_error("the offset operation did not finish");
  }
  std::unique_ptr<TopoDS_Shape> shape;
  occt_guarded([&] { shape = std::make_unique<TopoDS_Shape>(op.Shape()); });
  if (shape->IsNull()) {
    throw std::runtime_error("the offset operation produced a null shape");
  }
  return shape;
}

// Perform and validate in one call, so a caller cannot skip the guard between
// `IsDone()` and `Shape()`.
inline std::unique_ptr<TopoDS_Shape>
BRepOffsetAPI_MakeOffset_perform_shape(BRepOffsetAPI_MakeOffset &op, double offset, double alt) {
  occt_guarded([&] { op.Perform(offset, alt); });
  return offset_result_shape(op);
}

inline std::unique_ptr<TopoDS_Shape> BRepOffsetAPI_ThruSections_build_shape(
    BRepOffsetAPI_ThruSections &op, const Message_ProgressRange &progress) {
  occt_guarded([&] { op.Build(progress); });
  return offset_result_shape(op);
}

// `BRepFill_ThruSectionErrorStatus` is an unscoped C++ enum, which cxx cannot
// share directly; expose its integer value and map it at the Rust seam.
inline std::int32_t BRepOffsetAPI_ThruSections_status(const BRepOffsetAPI_ThruSections &op) {
  return static_cast<std::int32_t>(op.GetStatus());
}

inline std::unique_ptr<TopoDS_Shape>
BRepOffsetAPI_MakeThickSolid_make_thick_solid_by_join_shape(
    BRepOffsetAPI_MakeThickSolid &op, const TopoDS_Shape &shape,
    const TopTools_ListOfShape &closing_faces, double offset, double tolerance,
    BRepOffset_Mode mode, bool intersection, bool self_intersection,
    GeomAbs_JoinType join, bool remove_intersecting_edges,
    const Message_ProgressRange &progress) {
  occt_guarded([&] {
    op.MakeThickSolidByJoin(shape, closing_faces, offset, tolerance, mode, intersection,
                            self_intersection, join, remove_intersecting_edges, progress);
  });
  return offset_result_shape(op);
}

// `DraftAngle` adds one face at a time and both `Add` and `Build` can raise
// (a face that does not cross the neutral plane is the ordinary refusal). Do the
// whole loop under the guard so the caller gets one `Result` shape.
inline std::unique_ptr<TopoDS_Shape> BRepOffsetAPI_DraftAngle_build_shape(
    const TopoDS_Shape &shape, const TopTools_ListOfShape &faces,
    const gp_Dir &direction, double angle, const gp_Pln &neutral,
    const Message_ProgressRange &progress) {
  std::unique_ptr<BRepOffsetAPI_DraftAngle> op;
  occt_guarded([&] { op = std::make_unique<BRepOffsetAPI_DraftAngle>(shape); });
  for (TopTools_ListIteratorOfListOfShape it(faces); it.More(); it.Next()) {
    occt_guarded([&] { op->Add(TopoDS::Face(it.Value()), direction, angle, neutral); });
  }
  occt_guarded([&] { op->Build(progress); });
  return offset_result_shape(*op);
}

inline std::unique_ptr<TopoDS_Shape>
BRepOffsetAPI_MakeOffsetShape_perform_by_join_shape(
    BRepOffsetAPI_MakeOffsetShape &op, const TopoDS_Shape &source, double offset,
    double tolerance, BRepOffset_Mode mode, bool intersection, bool self_intersection,
    GeomAbs_JoinType join) {
  occt_guarded([&] {
    op.PerformByJoin(source, offset, tolerance, mode, intersection, self_intersection, join);
  });
  return offset_result_shape(op);
}

// `MakePipeShell` is built first (the caller may then call `MakeSolid`), so the
// shape is validated separately rather than after `Build()`.
inline std::unique_ptr<TopoDS_Shape>
BRepOffsetAPI_MakePipeShell_shape(BRepOffsetAPI_MakePipeShell &op) {
  return offset_result_shape(op);
}

// `MakeSolid()` raises `StdFail_NotDone` when the pipe was not built; deliver
// that as `Err` instead of terminating.
inline bool BRepOffsetAPI_MakePipeShell_make_solid(BRepOffsetAPI_MakePipeShell &op) {
  bool ok = false;
  occt_guarded([&] { ok = op.MakeSolid(); });
  return ok;
}

// `MakeEvolved` performs in its constructor, so only the result is validated.
inline std::unique_ptr<TopoDS_Shape>
BRepOffsetAPI_MakeEvolved_shape(BRepOffsetAPI_MakeEvolved &op) {
  return offset_result_shape(op);
}
inline void BRepOffsetAPI_MakeOffset_perform(BRepOffsetAPI_MakeOffset &op, double offset,
                                             double alt) {
  occt_guarded([&] { op.Perform(offset, alt); });
}

inline void BRepOffsetAPI_MakeOffset_build(BRepOffsetAPI_MakeOffset &op,
                                           const Message_ProgressRange &progress) {
  occt_guarded([&] { op.Build(progress); });
}

inline void BRepOffsetAPI_MakePipeShell_build(BRepOffsetAPI_MakePipeShell &op,
                                              const Message_ProgressRange &progress) {
  occt_guarded([&] { op.Build(progress); });
}

inline void BRepOffsetAPI_ThruSections_build(BRepOffsetAPI_ThruSections &op,
                                             const Message_ProgressRange &progress) {
  occt_guarded([&] { op.Build(progress); });
}

inline void BRepOffsetAPI_MakeThickSolid_make_thick_solid_by_join(
    BRepOffsetAPI_MakeThickSolid &op, const TopoDS_Shape &shape,
    const TopTools_ListOfShape &closing_faces, double offset, double tolerance,
    BRepOffset_Mode mode, bool intersection, bool self_intersection,
    GeomAbs_JoinType join, bool remove_intersecting_edges,
    const Message_ProgressRange &progress) {
  occt_guarded([&] {
    op.MakeThickSolidByJoin(shape, closing_faces, offset, tolerance, mode, intersection,
                            self_intersection, join, remove_intersecting_edges, progress);
  });
}
