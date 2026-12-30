#include "bridge/js_host_binding.h"

#include "bridge/lino_core_ffi.h"

namespace lino {

JsHostBindingHandler::JsHostBindingHandler(HostBridgeActions actions)
    : actions_(std::move(actions)) {}

bool JsHostBindingHandler::Execute(
    const CefString& name,
    CefRefPtr<CefV8Value> /*object*/,
    const CefV8ValueList& arguments,
    CefRefPtr<CefV8Value>& retval,
    CefString& /*exception*/) {
  auto arg_str = [&](size_t idx) -> std::string {
    if (idx < arguments.size() && arguments[idx] && arguments[idx]->IsString()) {
      return arguments[idx]->GetStringValue();
    }
    return "";
  };

  if (name == "navigate" && actions_.navigate) {
    actions_.navigate(arg_str(0), arg_str(1));
    retval = CefV8Value::CreateBool(true);
    return true;
  }
  if (name == "createTab" && actions_.create_tab) {
    actions_.create_tab(arg_str(0), arg_str(1));
    retval = CefV8Value::CreateBool(true);
    return true;
  }
  if (name == "closeTab" && actions_.close_tab) {
    actions_.close_tab(arg_str(0));
    retval = CefV8Value::CreateBool(true);
    return true;
  }
  if (name == "activateTab" && actions_.activate_tab) {
    actions_.activate_tab(arg_str(0));
    retval = CefV8Value::CreateBool(true);
    return true;
  }
  if (name == "freezeTab" && actions_.freeze_tab) {
    actions_.freeze_tab(arg_str(0));
    retval = CefV8Value::CreateBool(true);
    return true;
  }
  if (name == "switchSpace" && actions_.switch_space) {
    actions_.switch_space(arg_str(0));
    retval = CefV8Value::CreateBool(true);
    return true;
  }
  if (name == "updateSpaceEnv" && actions_.update_space_env) {
    actions_.update_space_env(arg_str(0), arg_str(1));
    retval = CefV8Value::CreateBool(true);
    return true;
  }
  if (name == "windowAction" && actions_.window_action) {
    actions_.window_action(arg_str(0));
    retval = CefV8Value::CreateBool(true);
    return true;
  }
  if (name == "parseProxySubscription") {
    char* json = lino_core_parse_proxy_subscription_json(arg_str(0).c_str());
    std::string out = json ? json : "[]";
    if (json) lino_core_string_free(json);
    retval = CefV8Value::CreateString(out);
    return true;
  }
  if (name == "parseUserscriptMeta") {
    char* json = lino_core_parse_userscript_meta_json(arg_str(0).c_str());
    std::string out = json ? json : "null";
    if (json) lino_core_string_free(json);
    retval = CefV8Value::CreateString(out);
    return true;
  }
  if (name == "importBookmarksHtml") {
    char* json = lino_core_import_bookmarks_html_json(arg_str(0).c_str());
    std::string out = json ? json : "[]";
    if (json) lino_core_string_free(json);
    retval = CefV8Value::CreateString(out);
    return true;
  }
  if (name == "importPasswordsCsv") {
    char* json = lino_core_import_passwords_csv_json(arg_str(0).c_str());
    std::string out = json ? json : "[]";
    if (json) lino_core_string_free(json);
    retval = CefV8Value::CreateString(out);
    return true;
  }
  if (name == "rotateFpSeed") {
    const uint32_t seed = lino_core_rotate_fp_seed();
    retval = CefV8Value::CreateString(std::to_string(seed));
    return true;
  }

  return false;
}

}  // namespace lino
