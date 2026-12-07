#pragma once
#include "rust/cxx.h"
#include <NCollection_List.hxx>
#include <Standard_Failure.hxx>
#include <memory>
#include <stdexcept>

// Re-creates the `Handle_Class` names OCCT 8 dropped (no-op on OCCT 7.x).
// Every bridge header includes this file, so this is the single include point.
#include <occt8_handle_compat.hxx>

// Generic template constructor
template <typename T, typename... Args> std::unique_ptr<T> construct_unique(Args... args) {
  return std::unique_ptr<T>(new T(args...));
}

// Type casting
template <typename T, typename U> inline U upcast(T src) { return src; }
template <typename T, typename U> inline const U &upcast_ref(const T &src) { return src; }

// Generic List
template <typename T> std::unique_ptr<std::vector<T>> list_to_vector(const NCollection_List<T> &list) {
  return std::unique_ptr<std::vector<T>>(new std::vector<T>(list.begin(), list.end()));
}

template <typename T> const T &handle_try_deref(const opencascade::handle<T> &handle) {
  if (handle.IsNull()) {
    throw std::runtime_error("null handle dereference");
  }
  return *handle;
}

// Translate an OCCT `Standard_Failure` into `std::runtime_error` so a cxx
// `Result` shim delivers it as `Err` instead of terminating the process.
// `Standard_Failure` is not a `std::exception` on OCCT 7.x, so the generic cxx
// catch cannot see it.
inline void occt_rethrow(const Standard_Failure &failure) {
  const char *message = failure.GetMessageString();
  throw std::runtime_error(message && *message ? message : "OCCT reported a failure");
}

// Run one OCCT call and turn any exception into one the cxx `Result` shim can
// carry back to Rust.
template <typename F> inline void occt_guarded(F &&call) {
  try {
    call();
  } catch (const Standard_Failure &failure) {
    occt_rethrow(failure);
  } catch (const std::exception &) {
    throw;
  } catch (...) {
    throw std::runtime_error("unknown OCCT exception");
  }
}

// Like `construct_unique`, but a throwing constructor arrives as a cxx `Result`
// error instead of terminating through the generated `noexcept` shim. Bind the
// Rust wrapper with `#[cxx_name = "construct_unique_checked"]`.
template <typename T, typename... Args>
std::unique_ptr<T> construct_unique_checked(Args... args) {
  std::unique_ptr<T> out;
  occt_guarded([&] { out.reset(new T(args...)); });
  return out;
}
