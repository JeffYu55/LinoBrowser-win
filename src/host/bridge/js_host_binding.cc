#include "bridge/js_host_binding.h"

#include <array>
#include <cmath>
#include <cstdlib>

#include "bridge/lino_core_ffi.h"

namespace lino {

JsHostBindingHandler::JsHostBindingHandler(HostBridgeActions actions)
    : actions_(std::move(actions)) {}

JsHostBindingHandler::JsHostBindingHandler(CefRefPtr<CefFrame> ipc_frame)
    : ipc_frame_(std::move(ipc_frame)) {}

bool JsHostBindingHandler::SendIpcAction(
    const std::string& action_name,
    const std::vector<std::string>& args) const {
  if (!ipc_frame_) return false;
  auto msg = CefProcessMessage::Create(kHostActionMessageName);
  auto list = msg->GetArgumentList();
  list->SetString(0, action_name);
  for (size_t i = 0; i < args.size(); ++i) {
    list->SetString(i + 1, args[i]);
  }
  ipc_frame_->SendProcessMessage(PID_BROWSER, msg);
  return true;
}

bool JsHostBindingHandler::Execute(
    const CefString& name,
    CefRefPtr<CefV8Value> /*object*/,
    const CefV8ValueList& arguments,
    CefRefPtr<CefV8Value>& retval,
    CefString& /*exception*/) {
  const std::string fn = ToStdString(name);

  auto arg_str = [&](size_t idx) -> std::string {
    if (idx >= arguments.size() || !arguments[idx]) return "";
    const auto& v = arguments[idx];
    if (v->IsString()) return ToStdString(v->GetStringValue());
    if (v->IsBool()) return v->GetBoolValue() ? "true" : "false";
    if (v->IsInt()) return std::to_string(v->GetIntValue());
    if (v->IsUInt()) return std::to_string(v->GetUIntValue());
    if (v->IsDouble()) return std::to_string(static_cast<long long>(std::llround(v->GetDoubleValue())));
    return "";
  };

  auto arg_bool = [&](size_t idx, bool fallback) -> bool {
    if (idx >= arguments.size() || !arguments[idx]) return fallback;
    const auto& v = arguments[idx];
    if (v->IsBool()) return v->GetBoolValue();
    if (v->IsString()) {
      const std::string s = ToStdString(v->GetStringValue());
      if (s == "true" || s == "1") return true;
      if (s == "false" || s == "0") return false;
    }
    if (v->IsInt()) return v->GetIntValue() != 0;
    return fallback;
  };

  auto arg_int = [&](size_t idx, int fallback = 0) -> int {
    if (idx >= arguments.size() || !arguments[idx]) return fallback;
    const auto& v = arguments[idx];
    if (v->IsInt()) return v->GetIntValue();
    if (v->IsUInt()) return static_cast<int>(v->GetUIntValue());
    if (v->IsDouble()) return static_cast<int>(std::lround(v->GetDoubleValue()));
    if (v->IsString()) return std::atoi(ToStdString(v->GetStringValue()).c_str());
    return fallback;
  };

  // Pure stateless Rust FFI helpers (safe to execute directly in either browser or renderer process).
  if (fn == "parseProxySubscription") {
    char* json = lino_core_parse_proxy_subscription_json(arg_str(0).c_str());
    std::string out = json ? json : "[]";
    if (json) lino_core_string_free(json);
    retval = CefV8Value::CreateString(out);
    return true;
  }
  if (fn == "parseUserscriptMeta") {
    char* json = lino_core_parse_userscript_meta_json(arg_str(0).c_str());
    std::string out = json ? json : "null";
    if (json) lino_core_string_free(json);
    retval = CefV8Value::CreateString(out);
    return true;
  }
  if (fn == "importBookmarksHtml") {
    char* json = lino_core_import_bookmarks_html_json(arg_str(0).c_str());
    std::string out = json ? json : "[]";
    if (json) lino_core_string_free(json);
    retval = CefV8Value::CreateString(out);
    return true;
  }
  if (fn == "importPasswordsCsv") {
    char* json = lino_core_import_passwords_csv_json(arg_str(0).c_str());
    std::string out = json ? json : "[]";
    if (json) lino_core_string_free(json);
    retval = CefV8Value::CreateString(out);
    return true;
  }
  if (fn == "rotateFpSeed") {
    const uint32_t seed = lino_core_rotate_fp_seed();
    retval = CefV8Value::CreateString(std::to_string(seed));
    return true;
  }

  // Renderer IPC mode: forward stateful browser/host operations to the Browser process.
  if (ipc_frame_) {
    if (fn == "navigate") {
      retval = CefV8Value::CreateBool(SendIpcAction(fn, {arg_str(0), arg_str(1)}));
      return true;
    }
    if (fn == "createTab") {
      retval = CefV8Value::CreateBool(SendIpcAction(fn, {arg_str(0), arg_str(1), arg_str(2)}));
      return true;
    }
    if (fn == "closeTab" || fn == "activateTab" || fn == "freezeTab" ||
        fn == "switchSpace" || fn == "windowAction") {
      retval = CefV8Value::CreateBool(SendIpcAction(fn, {arg_str(0)}));
      return true;
    }
    if (fn == "updateSpaceEnv") {
      retval = CefV8Value::CreateBool(SendIpcAction(fn, {arg_str(0), arg_str(1)}));
      return true;
    }
    if (fn == "createSpace") {
      const bool ephemeral = arg_bool(2, false);
      SendIpcAction(fn, {arg_str(0), arg_str(1), ephemeral ? "true" : "false", arg_str(3)});
      retval = CefV8Value::CreateString("{}");
      return true;
    }
    if (fn == "deleteSpace") {
      const bool purge = arg_bool(1, true);
      retval = CefV8Value::CreateBool(
          SendIpcAction(fn, {arg_str(0), purge ? "true" : "false"}));
      return true;
    }
    if (fn == "setContentBounds") {
      retval = CefV8Value::CreateBool(SendIpcAction(
          fn,
          {std::to_string(arg_int(0)),
           std::to_string(arg_int(1)),
           std::to_string(arg_int(2)),
           std::to_string(arg_int(3))}));
      return true;
    }
    if (fn == "setOverlayOpen") {
      const bool open = arg_bool(0, false);
      retval = CefV8Value::CreateBool(SendIpcAction(fn, {open ? "true" : "false"}));
      return true;
    }
    if (fn == "goBack" || fn == "goForward" || fn == "reload") {
      retval = CefV8Value::CreateBool(SendIpcAction("navAction", {fn}));
      return true;
    }
    return false;
  }

  // Direct in-process callback mode (used in host integration tests).
  if (fn == "navigate" && actions_.navigate) {
    actions_.navigate(arg_str(0), arg_str(1));
    retval = CefV8Value::CreateBool(true);
    return true;
  }
  if (fn == "createTab" && actions_.create_tab) {
    actions_.create_tab(arg_str(0), arg_str(1));
    retval = CefV8Value::CreateBool(true);
    return true;
  }
  if (fn == "closeTab" && actions_.close_tab) {
    actions_.close_tab(arg_str(0));
    retval = CefV8Value::CreateBool(true);
    return true;
  }
  if (fn == "activateTab" && actions_.activate_tab) {
    actions_.activate_tab(arg_str(0));
    retval = CefV8Value::CreateBool(true);
    return true;
  }
  if (fn == "freezeTab" && actions_.freeze_tab) {
    actions_.freeze_tab(arg_str(0));
    retval = CefV8Value::CreateBool(true);
    return true;
  }
  if (fn == "switchSpace" && actions_.switch_space) {
    actions_.switch_space(arg_str(0));
    retval = CefV8Value::CreateBool(true);
    return true;
  }
  if (fn == "updateSpaceEnv" && actions_.update_space_env) {
    actions_.update_space_env(arg_str(0), arg_str(1));
    retval = CefV8Value::CreateBool(true);
    return true;
  }
  if (fn == "windowAction" && actions_.window_action) {
    actions_.window_action(arg_str(0));
    retval = CefV8Value::CreateBool(true);
    return true;
  }
  if (fn == "setContentBounds" && actions_.set_content_bounds) {
    actions_.set_content_bounds(arg_int(0), arg_int(1), arg_int(2), arg_int(3));
    retval = CefV8Value::CreateBool(true);
    return true;
  }
  if (fn == "setOverlayOpen" && actions_.set_overlay_open) {
    actions_.set_overlay_open(arg_bool(0, false));
    retval = CefV8Value::CreateBool(true);
    return true;
  }
  if ((fn == "goBack" || fn == "goForward" || fn == "reload") && actions_.nav_action) {
    actions_.nav_action(fn);
    retval = CefV8Value::CreateBool(true);
    return true;
  }
  if (fn == "createSpace") {
    const std::string sp_name = arg_str(0);
    const std::string emoji = arg_str(1);
    const bool ephemeral = arg_bool(2, false);
    const std::string preset_id = arg_str(3);
    char* ev_json = lino_core_create_space_json(
        sp_name.c_str(), emoji.c_str(), ephemeral, preset_id.c_str());
    if (actions_.create_space) {
      actions_.create_space(sp_name, emoji, ephemeral, preset_id);
    }
    std::string out = ev_json ? ev_json : "{}";
    if (ev_json) lino_core_string_free(ev_json);
    retval = CefV8Value::CreateString(out);
    return true;
  }
  if (fn == "deleteSpace") {
    const std::string space_id = arg_str(0);
    const bool purge = arg_bool(1, true);
    const bool ok = lino_core_delete_space(space_id.c_str(), purge);
    if (actions_.delete_space) {
      actions_.delete_space(space_id, purge);
    }
    retval = CefV8Value::CreateBool(ok);
    return true;
  }

  return false;
}

void RegisterLinoHostOnWindow(
    CefRefPtr<CefV8Context> context,
    CefRefPtr<CefV8Handler> handler) {
  if (!context || !handler) return;
  CefRefPtr<CefV8Value> global = context->GetGlobal();
  if (!global) return;

  CefRefPtr<CefV8Value> host_obj = CefV8Value::CreateObject(nullptr, nullptr);
  static constexpr std::array<const char*, 20> kMethods = {
      "navigate",
      "createTab",
      "closeTab",
      "activateTab",
      "freezeTab",
      "switchSpace",
      "updateSpaceEnv",
      "createSpace",
      "deleteSpace",
      "windowAction",
      "setContentBounds",
      "setOverlayOpen",
      "goBack",
      "goForward",
      "reload",
      "parseProxySubscription",
      "parseUserscriptMeta",
      "importBookmarksHtml",
      "importPasswordsCsv",
      "rotateFpSeed",
  };
  for (const char* method : kMethods) {
    host_obj->SetValue(
        method,
        CefV8Value::CreateFunction(method, handler),
        V8_PROPERTY_ATTRIBUTE_NONE);
  }
  global->SetValue("linoHost", host_obj, V8_PROPERTY_ATTRIBUTE_NONE);
}

}  // namespace lino
