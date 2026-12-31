#pragma once

#include <string>
#include <utility>

#if defined(LINO_CEF_STUB)
#include "stubs/cef_stub.h"

namespace lino {

template <typename T, typename... Args>
inline CefRefPtr<T> MakeCefObject(Args&&... args) {
  return std::make_shared<T>(std::forward<Args>(args)...);
}

inline std::string ToStdString(const CefString& s) {
  return s;
}

inline void SetCefStringField(CefString& dst, const std::string& val) {
  dst = val;
}

}  // namespace lino
#else
#include "include/cef_app.h"
#include "include/cef_browser.h"
#include "include/cef_callback.h"
#include "include/cef_client.h"
#include "include/cef_command_line.h"
#include "include/cef_download_handler.h"
#include "include/cef_parser.h"
#include "include/cef_process_message.h"
#include "include/cef_render_process_handler.h"
#include "include/cef_request_context.h"
#include "include/cef_request_context_handler.h"
#include "include/cef_resource_handler.h"
#include "include/cef_resource_request_handler.h"
#include "include/cef_scheme.h"
#include "include/cef_task.h"
#include "include/cef_v8.h"
#include "include/wrapper/cef_helpers.h"
#include "include/wrapper/cef_stream_resource_handler.h"

namespace lino {

template <typename T, typename... Args>
inline CefRefPtr<T> MakeCefObject(Args&&... args) {
  return CefRefPtr<T>(new T(std::forward<Args>(args)...));
}

inline std::string ToStdString(const CefString& s) {
  return s.ToString();
}

inline void SetCefStringField(cef_string_t& dst, const std::string& val) {
  CefString tmp(&dst);
  tmp = val;
}

}  // namespace lino
#endif
