#pragma once

#include <functional>
#include <string>

#include "cef_compat.h"

namespace lino {

struct HostBridgeActions {
  std::function<void(const std::string& tab_id, const std::string& url)> navigate;
  std::function<void(const std::string& space_id, const std::string& url)> create_tab;
  std::function<void(const std::string& tab_id)> close_tab;
  std::function<void(const std::string& tab_id)> activate_tab;
  std::function<void(const std::string& tab_id)> freeze_tab;
  std::function<void(const std::string& space_id)> switch_space;
  std::function<void(const std::string& space_id, const std::string& env_json)> update_space_env;
  std::function<void(const std::string& name, const std::string& emoji, bool ephemeral, const std::string& preset_id)> create_space;
  std::function<void(const std::string& space_id, bool purge_profile)> delete_space;
  std::function<void(const std::string& action)> window_action;
};

/// Exposes `window.linoHost.*` methods to the internal `lino://ui` React shell via CEF V8 bindings.
class JsHostBindingHandler : public CefV8Handler {
 public:
  explicit JsHostBindingHandler(HostBridgeActions actions);

  bool Execute(
      const CefString& name,
      CefRefPtr<CefV8Value> object,
      const CefV8ValueList& arguments,
      CefRefPtr<CefV8Value>& retval,
      CefString& exception) override;

 private:
  HostBridgeActions actions_;
  IMPLEMENT_REFCOUNTING(JsHostBindingHandler);
};

}  // namespace lino
