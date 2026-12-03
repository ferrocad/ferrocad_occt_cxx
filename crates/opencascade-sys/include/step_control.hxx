#include <STEPControl_Reader.hxx>
#include <STEPControl_Writer.hxx>
#include <Standard_Failure.hxx>
#include <bindings_common.hxx>

#include <sstream>
#include <stdexcept>
#include <string>

// OCCT reports a failed STEP operation by throwing `Standard_Failure`. Letting
// that escape into Rust is undefined behaviour (and aborts the wasm host), so
// every entry point converts it into the `std::runtime_error` that cxx turns
// into a Rust `Result::Err`, carrying the kernel's own message.
inline void step_control_rethrow(const Standard_Failure &e) {
  const char *msg = e.GetMessageString();
  throw std::runtime_error(msg ? msg : "OpenCASCADE Standard_Failure");
}

inline IFSelect_ReturnStatus read_step(STEPControl_Reader &reader, rust::String theFileName) {
  try {
    return reader.ReadFile(theFileName.c_str());
  } catch (const Standard_Failure &e) {
    step_control_rethrow(e);
    return IFSelect_RetFail;
  }
}

inline std::unique_ptr<TopoDS_Shape> one_shape_step(const STEPControl_Reader &reader) {
  try {
    return std::unique_ptr<TopoDS_Shape>(new TopoDS_Shape(reader.OneShape()));
  } catch (const Standard_Failure &e) {
    step_control_rethrow(e);
    return nullptr;
  }
}

inline IFSelect_ReturnStatus transfer_shape(STEPControl_Writer &writer, const TopoDS_Shape &theShape) {
  try {
    return writer.Transfer(theShape, STEPControl_AsIs);
  } catch (const Standard_Failure &e) {
    step_control_rethrow(e);
    return IFSelect_RetFail;
  }
}

inline IFSelect_ReturnStatus write_step(STEPControl_Writer &writer, rust::String theFileName) {
  try {
    return writer.Write(theFileName.c_str());
  } catch (const Standard_Failure &e) {
    step_control_rethrow(e);
    return IFSelect_RetFail;
  }
}

// Memory-stream forms, so a host without a filesystem can still export/import STEP.
inline IFSelect_ReturnStatus write_step_stream(STEPControl_Writer &writer,
                                               rust::Vec<uint8_t> &out) {
  try {
    std::ostringstream stream(std::ios::out | std::ios::binary);
    const IFSelect_ReturnStatus status = writer.WriteStream(stream);
    if (status == IFSelect_RetDone) {
      const std::string bytes = stream.str();
      for (char c : bytes)
        out.push_back(static_cast<uint8_t>(c));
    }
    return status;
  } catch (const Standard_Failure &e) {
    step_control_rethrow(e);
    return IFSelect_RetFail;
  }
}

inline IFSelect_ReturnStatus read_step_stream(STEPControl_Reader &reader, rust::String name,
                                              rust::Slice<const uint8_t> data) {
  try {
    const std::string bytes(reinterpret_cast<const char *>(data.data()), data.size());
    std::istringstream stream(bytes, std::ios::in | std::ios::binary);
    return reader.ReadStream(name.c_str(), stream);
  } catch (const Standard_Failure &e) {
    step_control_rethrow(e);
    return IFSelect_RetFail;
  }
}
