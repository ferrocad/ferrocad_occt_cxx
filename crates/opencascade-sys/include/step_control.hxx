#include <STEPControl_Reader.hxx>
#include <STEPControl_Writer.hxx>
#include <bindings_common.hxx>

#include <sstream>
#include <string>

inline IFSelect_ReturnStatus read_step(STEPControl_Reader &reader, rust::String theFileName) {
  return reader.ReadFile(theFileName.c_str());
}

inline std::unique_ptr<TopoDS_Shape> one_shape_step(const STEPControl_Reader &reader) {
  return std::unique_ptr<TopoDS_Shape>(new TopoDS_Shape(reader.OneShape()));
}

inline IFSelect_ReturnStatus transfer_shape(STEPControl_Writer &writer, const TopoDS_Shape &theShape) {
  return writer.Transfer(theShape, STEPControl_AsIs);
}

inline IFSelect_ReturnStatus write_step(STEPControl_Writer &writer, rust::String theFileName) {
  return writer.Write(theFileName.c_str());
}

// Memory-stream forms, so a host without a filesystem can still export/import STEP.
inline IFSelect_ReturnStatus write_step_stream(STEPControl_Writer &writer,
                                               rust::Vec<uint8_t> &out) {
  std::ostringstream stream(std::ios::out | std::ios::binary);
  const IFSelect_ReturnStatus status = writer.WriteStream(stream);
  if (status == IFSelect_RetDone) {
    const std::string bytes = stream.str();
    for (char c : bytes)
      out.push_back(static_cast<uint8_t>(c));
  }
  return status;
}

inline IFSelect_ReturnStatus read_step_stream(STEPControl_Reader &reader, rust::String name,
                                              rust::Slice<const uint8_t> data) {
  const std::string bytes(reinterpret_cast<const char *>(data.data()), data.size());
  std::istringstream stream(bytes, std::ios::in | std::ios::binary);
  return reader.ReadStream(name.c_str(), stream);
}
