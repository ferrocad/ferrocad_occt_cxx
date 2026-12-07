#include <BRepAlgo_Image.hxx>
#include <BRepBuilderAPI_TransitionMode.hxx>
#include <BRepOffsetAPI_MakeEvolved.hxx>
#include <BRepOffset_MakeOffset.hxx>
#include <BRepOffsetAPI_MakeOffset.hxx>
#include <BRepOffsetAPI_MakeOffsetShape.hxx>
#include <BRepOffsetAPI_MakePipe.hxx>
#include <BRepOffsetAPI_MakePipeShell.hxx>
#include <BRepOffsetAPI_MakeThickSolid.hxx>
#include <BRepOffsetAPI_ThruSections.hxx>
#include <GeomAbs_JoinType.hxx>
#include <Law_Function.hxx>
#include <Message_ProgressRange.hxx>
#include <Standard_Failure.hxx>
#include <TopTools_ListOfShape.hxx>
#include <TopoDS.hxx>
#include <TopoDS_Shape.hxx>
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
