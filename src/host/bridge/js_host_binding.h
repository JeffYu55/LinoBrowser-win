#pragma once

#include <functional>
#include <string>
#include <vector>

#include "cef_compat.h"

namespace lino {

inline constexpr const char* kHostActionMessageName = "lino.host.action";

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
  std::function<void(int x, int y, int width, int height)> set_content_bounds;
  std::function<void(bool open)> set_overlay_open;
  std::function<void(const std::string& nav_cmd)> nav_action;
};

/// Exposes `window.linoHost.*` methods to the internal `lino://ui` React shell via CEF V8 bindings.
/// Supports both direct in-process callbacks (unit tests) and CEF renderer->browser IPC forwarding.
class JsHostBindingHandler : public CefV8Handler {
 public:
  explicit JsHostBindingHandler(HostBridgeActions actions);
  explicit JsHostBindingHandler(CefRefPtr<CefFrame> ipc_frame);

  bool Execute(
      const CefString& name,
      CefRefPtr<CefV8Value> object,
      const CefV8ValueList& arguments,
      CefRefPtr<CefV8Value>& retval,
      CefString& exception) override;

 private:
  bool SendIpcAction(const std::string& action_name, const std::vector<std::string>& args) const;

  HostBridgeActions actions_;
  CefRefPtr<CefFrame> ipc_frame_;
  IMPLEMENT_REFCOUNTING(JsHostBindingHandler);
};

/// Installs `window.linoHost` with all native bridge functions into the given V8 context.
void RegisterLinoHostOnWindow(
    CefRefPtr<CefV8Context> context,
    CefRefPtr<CefV8Handler> handler);

}  // namespace lino
