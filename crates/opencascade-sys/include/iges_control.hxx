#include <IGESControl_Reader.hxx>
#include <IGESControl_Writer.hxx>
#include <TopoDS_Shape.hxx>
#include <bindings_common.hxx>

#include <sstream>
#include <string>

inline IFSelect_ReturnStatus read_iges(IGESControl_Reader &reader, rust::String theFileName) {
  return reader.ReadFile(theFileName.c_str());
}

inline std::unique_ptr<TopoDS_Shape> one_shape_iges(const IGESControl_Reader &reader) {
  return std::unique_ptr<TopoDS_Shape>(new TopoDS_Shape(reader.OneShape()));
}

inline bool write_iges(IGESControl_Writer &writer, rust::String theFileName) {
  return writer.Write(theFileName.c_str());
}

// Memory-stream forms, so a host without a filesystem can still export/import IGES.
inline bool write_iges_stream(IGESControl_Writer &writer, rust::Vec<uint8_t> &out) {
  std::ostringstream stream(std::ios::out | std::ios::binary);
  if (!writer.Write(stream))
    return false;
  const std::string bytes = stream.str();
  for (char c : bytes)
    out.push_back(static_cast<uint8_t>(c));
  return true;
}

inline IFSelect_ReturnStatus read_iges_stream(IGESControl_Reader &reader, rust::String name,
                                              rust::Slice<const uint8_t> data) {
  const std::string bytes(reinterpret_cast<const char *>(data.data()), data.size());
  std::istringstream stream(bytes, std::ios::in | std::ios::binary);
  return reader.ReadStream(name.c_str(), stream);
}
