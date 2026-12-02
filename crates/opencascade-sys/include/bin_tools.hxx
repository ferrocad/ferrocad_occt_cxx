#include <BinTools.hxx>
#include <TopoDS_Shape.hxx>
#include <bindings_common.hxx>

#include <sstream>
#include <string>

inline bool write_brep_bin(const TopoDS_Shape &shape, rust::String path) {
  return BinTools::Write(shape, path.c_str());
}

inline std::unique_ptr<TopoDS_Shape> read_brep_bin(rust::String path) {
  auto shape = std::unique_ptr<TopoDS_Shape>(new TopoDS_Shape());

  if (BinTools::Read(*shape, path.c_str())) {
    return shape;
  } else {
    return std::unique_ptr<TopoDS_Shape>(nullptr);
  }
}

// Byte/stream forms (`BinTools_ShapeSet` on a memory stream), so a host without a
// filesystem can still round-trip the binary BREP format FreeCAD's
// `Shape.exportBinary`/`importBinary` use.
inline void write_brep_bin_bytes(const TopoDS_Shape &shape, rust::Vec<uint8_t> &out) {
  std::ostringstream stream(std::ios::out | std::ios::binary);
  BinTools::Write(shape, stream);
  const std::string bytes = stream.str();
  for (char c : bytes)
    out.push_back(static_cast<uint8_t>(c));
}

inline std::unique_ptr<TopoDS_Shape> read_brep_bin_bytes(rust::Slice<const uint8_t> data) {
  const std::string bytes(reinterpret_cast<const char *>(data.data()), data.size());
  std::istringstream stream(bytes, std::ios::in | std::ios::binary);
  auto shape = std::unique_ptr<TopoDS_Shape>(new TopoDS_Shape());
  BinTools::Read(*shape, stream);
  if (shape->IsNull()) {
    return std::unique_ptr<TopoDS_Shape>(nullptr);
  }
  return shape;
}
