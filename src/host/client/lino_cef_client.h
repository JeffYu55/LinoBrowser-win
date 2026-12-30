#pragma once

#include <functional>
#include <mutex>
#include <optional>
#include <string>

#include "cef_compat.h"
#include "network/lino_resource_handler.h"

namespace lino {

struct PendingJsDialog {
  std::string origin;
  std::string message;
  cef_jsdialog_type_t type = JSDIALOGTYPE_ALERT;
  CefRefPtr<CefJSDialogCallback> callback;
};

struct ClientCallbacks {
  std::function<void(const std::string& space_id, const std::string& url)> on_open_popup_tab;
  std::function<void(int browser_id, const std::string& title)> on_title_changed;
  std::function<void(int browser_id, const std::string& url)> on_url_changed;
  std::function<void(const std::string& shortcut)> on_global_shortcut;
};

/// Space-scoped CEF Client handling tab popups, AdBlock/Privacy resource interception,
/// JS dialog brokering for AI Agent automation, and Windows keyboard shortcut forwarding.
class LinoCefClient : public CefClient,
                      public CefLifeSpanHandler,
                      public CefDisplayHandler,
                      public CefLoadHandler,
                      public CefRequestHandler,
                      public CefJSDialogHandler,
                      public CefKeyboardHandler {
 public:
  LinoCefClient(
      std::string space_id,
      std::string privacy_settings_json,
      std::string accept_language,
      bool enable_gpc,
      bool strip_link_trackers,
      ClientCallbacks callbacks);

  void SetCosmeticScripts(std::string extended_css_js, std::string mark_js);
  bool ResolvePendingDialog(bool accept, const std::string& prompt_text = "");
  bool HasPendingDialog() const;

  // CefLifeSpanHandler
  bool OnBeforePopup(
      CefRefPtr<CefBrowser> browser,
      CefRefPtr<CefFrame> frame,
      const CefString& target_url,
      const CefString& target_frame_name) override;

  // CefDisplayHandler
  void OnAddressChange(
      CefRefPtr<CefBrowser> browser,
      CefRefPtr<CefFrame> frame,
      const CefString& url) override;
  void OnTitleChange(CefRefPtr<CefBrowser> browser, const CefString& title) override;

  // CefLoadHandler
  void OnLoadEnd(
      CefRefPtr<CefBrowser> browser,
      CefRefPtr<CefFrame> frame,
      int http_status_code) override;

  // CefRequestHandler
  CefRefPtr<CefResourceRequestHandler> GetResourceRequestHandler(
      CefRefPtr<CefBrowser> browser,
      CefRefPtr<CefFrame> frame,
      CefRefPtr<CefRequest> request,
      bool is_navigation,
      bool is_download,
      const CefString& request_initiator,
      bool& disable_default_handling) override;

  // CefJSDialogHandler
  bool OnJSDialog(
      CefRefPtr<CefBrowser> browser,
      const CefString& origin_url,
      cef_jsdialog_type_t dialog_type,
      const CefString& message_text,
      const CefString& default_prompt_text,
      CefRefPtr<CefJSDialogCallback> callback,
      bool& suppress_message) override;

  // CefKeyboardHandler
  bool OnPreKeyEvent(
      CefRefPtr<CefBrowser> browser,
      const CefKeyEvent& event,
      void* os_event,
      bool* is_keyboard_shortcut) override;

 private:
  std::string space_id_;
  std::string privacy_settings_json_;
  std::string accept_language_;
  bool enable_gpc_;
  bool strip_link_trackers_;
  ClientCallbacks callbacks_;
  std::string extended_css_js_;
  std::string mark_js_;

  mutable std::mutex dialog_mutex_;
  std::optional<PendingJsDialog> pending_dialog_;
};

}  // namespace lino
