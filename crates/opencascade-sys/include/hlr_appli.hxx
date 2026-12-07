#include <HLRAppli_ReflectLines.hxx>
#include <HLRBRep_TypeOfResultingEdge.hxx>
#include <TopoDS_Shape.hxx>
#include <bindings_common.hxx>

#include <memory>

// `HLRAppli_ReflectLines` for upstream's `Shape.reflectLines`. The class returns
// `TopoDS_Shape` by value, which cxx cannot hand back for an opaque type, so the
// two getters are wrapped in a `unique_ptr`.
inline std::unique_ptr<HLRAppli_ReflectLines>
construct_hlr_appli(const TopoDS_Shape &shape) {
  return std::unique_ptr<HLRAppli_ReflectLines>(new HLRAppli_ReflectLines(shape));
}

inline std::unique_ptr<TopoDS_Shape> hlr_get_result(const HLRAppli_ReflectLines &reflect) {
  return std::unique_ptr<TopoDS_Shape>(new TopoDS_Shape(reflect.GetResult()));
}

inline std::unique_ptr<TopoDS_Shape>
hlr_get_compound_of_3d_edges(const HLRAppli_ReflectLines &reflect,
                             HLRBRep_TypeOfResultingEdge type, bool visible, bool in_3d) {
  return std::unique_ptr<TopoDS_Shape>(
      new TopoDS_Shape(reflect.GetCompoundOf3dEdges(type, visible, in_3d)));
}

// `Perform` computes the hidden-line projection and can raise; deliver it as
// `Result::Err` instead of aborting.
inline void HLRAppli_ReflectLines_perform(HLRAppli_ReflectLines &op) {
  occt_guarded([&] { op.Perform(); });
}
