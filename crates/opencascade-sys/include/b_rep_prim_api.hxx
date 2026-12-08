#include <BRepPrimAPI_MakeBox.hxx>
#include <BRepPrimAPI_MakeCone.hxx>
#include <BRepPrimAPI_MakeCylinder.hxx>
#include <BRepPrimAPI_MakePrism.hxx>
#include <BRepPrimAPI_MakeRevol.hxx>
#include <BRepPrimAPI_MakeSphere.hxx>
#include <BRepPrimAPI_MakeTorus.hxx>
#include <Message_ProgressRange.hxx>
#include <TopoDS_Shape.hxx>
#include <Standard_Failure.hxx>
#include <bindings_common.hxx>
#include <stdexcept>

inline std::unique_ptr<BRepPrimAPI_MakeCylinder>
BRepPrimAPI_MakeCylinder_angle(const gp_Ax2 &coord_system, double radius, double height,
                               double angle) {
  try {
    return std::unique_ptr<BRepPrimAPI_MakeCylinder>(
        new BRepPrimAPI_MakeCylinder(coord_system, radius, height, angle));
  } catch (const Standard_Failure &e) {
    const char *msg = e.GetMessageString();
    throw std::runtime_error(msg ? msg : "OpenCASCADE Standard_Failure");
  }
}

inline std::unique_ptr<BRepPrimAPI_MakeSphere>
BRepPrimAPI_MakeSphere_full(const gp_Ax2 &axis, double r, double angle1, double angle2,
                            double angle3) {
  try {
    return std::unique_ptr<BRepPrimAPI_MakeSphere>(
        new BRepPrimAPI_MakeSphere(axis, r, angle1, angle2, angle3));
  } catch (const Standard_Failure &e) {
    const char *msg = e.GetMessageString();
    throw std::runtime_error(msg ? msg : "OpenCASCADE Standard_Failure");
  }
}

// Build a primitive and return a validated copy of its shape. `Build()` can
// throw (caught by `occt_guarded`), `IsDone()` can stay false, and OCCT can
// report a done build with a null `Shape()` (a revolve whose profile lies on
// its axis is one such case); a null shape used to fault on the next
// `ShapeType()` call, which is what downstream saw as SIGSEGV.
template <typename Op>
inline std::unique_ptr<TopoDS_Shape> prim_shape(Op &op) {
  occt_guarded([&] { op.Build(Message_ProgressRange()); });
  if (!op.IsDone()) {
    throw std::runtime_error("the primitive build did not finish");
  }
  std::unique_ptr<TopoDS_Shape> shape;
  occt_guarded([&] { shape = std::make_unique<TopoDS_Shape>(op.Shape()); });
  if (shape->IsNull()) {
    throw std::runtime_error("the primitive build produced a null shape");
  }
  return shape;
}
inline std::unique_ptr<TopoDS_Shape> BRepPrimAPI_MakePrism_shape(BRepPrimAPI_MakePrism &op) {
  return prim_shape(op);
}
inline std::unique_ptr<TopoDS_Shape> BRepPrimAPI_MakeRevol_shape(BRepPrimAPI_MakeRevol &op) {
  return prim_shape(op);
}
inline std::unique_ptr<TopoDS_Shape> BRepPrimAPI_MakeCylinder_shape(BRepPrimAPI_MakeCylinder &op) {
  return prim_shape(op);
}
inline std::unique_ptr<TopoDS_Shape> BRepPrimAPI_MakeBox_shape(BRepPrimAPI_MakeBox &op) {
  return prim_shape(op);
}
inline std::unique_ptr<TopoDS_Shape> BRepPrimAPI_MakeSphere_shape(BRepPrimAPI_MakeSphere &op) {
  return prim_shape(op);
}
inline std::unique_ptr<TopoDS_Shape> BRepPrimAPI_MakeCone_shape(BRepPrimAPI_MakeCone &op) {
  return prim_shape(op);
}
inline std::unique_ptr<TopoDS_Shape> BRepPrimAPI_MakeTorus_shape(BRepPrimAPI_MakeTorus &op) {
  return prim_shape(op);
}
