#include "client/lino_cef_client.h"

#include "bridge/js_host_binding.h"

namespace lino {

LinoCefClient::LinoCefClient(
    std::string space_id,
    std::string privacy_settings_json,
    std::string accept_language,
    bool enable_gpc,
    bool strip_link_trackers,
    ClientCallbacks callbacks)
    : space_id_(std::move(space_id)),
      privacy_settings_json_(std::move(privacy_settings_json)),
      accept_language_(std::move(accept_language)),
      enable_gpc_(enable_gpc),
      strip_link_trackers_(strip_link_trackers),
      callbacks_(std::move(callbacks)) {}

void LinoCefClient::SetCosmeticScripts(std::string extended_css_js, std::string mark_js) {
  extended_css_js_ = std::move(extended_css_js);
  mark_js_ = std::move(mark_js);
}

bool LinoCefClient::OnProcessMessageReceived(
    CefRefPtr<CefBrowser> /*browser*/,
    CefRefPtr<CefFrame> /*frame*/,
    CefProcessId /*source_process*/,
    CefRefPtr<CefProcessMessage> message) {
  if (!message || ToStdString(message->GetName()) != kHostActionMessageName) {
    return false;
  }
  auto list = message->GetArgumentList();
  if (!list || list->GetSize() == 0 || !callbacks_.on_host_action) {
    return false;
  }
  const std::string action = ToStdString(list->GetString(0));
  std::vector<std::string> args;
  args.reserve(list->GetSize() - 1);
  for (size_t i = 1; i < list->GetSize(); ++i) {
    args.push_back(ToStdString(list->GetString(i)));
  }
  callbacks_.on_host_action(action, args);
  return true;
}

void LinoCefClient::OnAfterCreated(CefRefPtr<CefBrowser> browser) {
  if (browser && callbacks_.on_after_created) {
    callbacks_.on_after_created(std::move(browser));
  }
}

bool LinoCefClient::OnBeforePopup(
    CefRefPtr<CefBrowser> /*browser*/,
    CefRefPtr<CefFrame> /*frame*/,
    int /*popup_id*/,
    const CefString& target_url,
    const CefString& /*target_frame_name*/,
    CefLifeSpanHandler::WindowOpenDisposition /*target_disposition*/,
    bool /*user_gesture*/,
    const CefPopupFeatures& /*popupFeatures*/,
    CefWindowInfo& /*windowInfo*/,
    CefRefPtr<CefClient>& /*client*/,
    CefBrowserSettings& /*settings*/,
    CefRefPtr<CefDictionaryValue>& /*extra_info*/,
    bool* /*no_javascript_access*/) {
  // Route target="_blank" and window.open into a new tab inside the SAME isolated Space.
  const std::string url = ToStdString(target_url);
  if (callbacks_.on_open_popup_tab && !url.empty()) {
    callbacks_.on_open_popup_tab(space_id_, url);
    return true;
  }
  return false;
}

void LinoCefClient::OnBeforeClose(CefRefPtr<CefBrowser> browser) {
  if (browser && callbacks_.on_browser_closed) {
    callbacks_.on_browser_closed(browser->GetIdentifier());
  }
}

void LinoCefClient::OnAddressChange(
    CefRefPtr<CefBrowser> browser,
    CefRefPtr<CefFrame> frame,
    const CefString& url) {
  if (browser && frame && frame->IsMain() && callbacks_.on_url_changed) {
    callbacks_.on_url_changed(browser->GetIdentifier(), ToStdString(url));
  }
}

void LinoCefClient::OnTitleChange(CefRefPtr<CefBrowser> browser, const CefString& title) {
  if (browser && callbacks_.on_title_changed) {
    callbacks_.on_title_changed(browser->GetIdentifier(), ToStdString(title));
  }
}

void LinoCefClient::OnLoadEnd(
    CefRefPtr<CefBrowser> /*browser*/,
    CefRefPtr<CefFrame> frame,
    int /*http_status_code*/) {
  if (!frame || !frame->IsMain()) return;
  if (!extended_css_js_.empty()) {
    frame->ExecuteJavaScript(extended_css_js_, "lino://internal/extended-css.min.js", 0);
  }
  if (!mark_js_.empty()) {
    frame->ExecuteJavaScript(mark_js_, "lino://internal/mark.js", 0);
  }
}

CefRefPtr<CefResourceRequestHandler> LinoCefClient::GetResourceRequestHandler(
    CefRefPtr<CefBrowser> /*browser*/,
    CefRefPtr<CefFrame> /*frame*/,
    CefRefPtr<CefRequest> /*request*/,
    bool /*is_navigation*/,
    bool /*is_download*/,
    const CefString& /*request_initiator*/,
    bool& /*disable_default_handling*/) {
  if (space_id_ == "__ui__") {
    return nullptr;
  }
  return MakeCefObject<LinoResourceRequestHandler>(
      privacy_settings_json_, accept_language_, enable_gpc_, strip_link_trackers_);
}

bool LinoCefClient::OnJSDialog(
    CefRefPtr<CefBrowser> /*browser*/,
    const CefString& origin_url,
    JSDialogType dialog_type,
    const CefString& message_text,
    const CefString& /*default_prompt_text*/,
    CefRefPtr<CefJSDialogCallback> callback,
    bool& suppress_message) {
  std::lock_guard<std::mutex> lock(dialog_mutex_);
  pending_dialog_ = PendingJsDialog{
      .origin = ToStdString(origin_url),
      .message = ToStdString(message_text),
      .type = dialog_type,
      .callback = std::move(callback),
  };
  suppress_message = false;
  return true;  // Brokered asynchronously by UI or `lino-agent dialog accept|dismiss`.
}

bool LinoCefClient::ResolvePendingDialog(bool accept, const std::string& prompt_text) {
  std::lock_guard<std::mutex> lock(dialog_mutex_);
  if (!pending_dialog_ || !pending_dialog_->callback) return false;
  pending_dialog_->callback->Continue(accept, prompt_text);
  pending_dialog_.reset();
  return true;
}

bool LinoCefClient::HasPendingDialog() const {
  std::lock_guard<std::mutex> lock(dialog_mutex_);
  return pending_dialog_.has_value();
}

bool LinoCefClient::OnPreKeyEvent(
    CefRefPtr<CefBrowser> /*browser*/,
    const CefKeyEvent& event,
    CefEventHandle /*os_event*/,
    bool* is_keyboard_shortcut) {
  if (event.type != KEYEVENT_RAWKEYDOWN && event.type != KEYEVENT_KEYDOWN) {
    return false;
  }
  const bool ctrl = (event.modifiers & EVENTFLAG_CONTROL_DOWN) != 0;
  const bool shift = (event.modifiers & EVENTFLAG_SHIFT_DOWN) != 0;
  if (!ctrl || !callbacks_.on_global_shortcut) return false;

  std::string action;
  switch (event.windows_key_code) {
    case 'T': action = shift ? "reopen_closed_tab" : "new_tab"; break;
    case 'W': action = "close_tab"; break;
    case 'L': action = "open_omnibox"; break;
    case 'F': action = "find_in_page"; break;
    case 'B': action = "toggle_sidebar"; break;
    default: return false;
  }

  if (is_keyboard_shortcut) *is_keyboard_shortcut = true;
  callbacks_.on_global_shortcut(action);
  return true;
}

}  // namespace lino
