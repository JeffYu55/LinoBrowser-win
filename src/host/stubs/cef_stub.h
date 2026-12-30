#pragma once

#include <cstdint>
#include <map>
#include <memory>
#include <string>
#include <vector>

// Lightweight CEF Chrome-Runtime interface stubs used strictly for non-Windows C++20 syntax checks.
using CefString = std::string;

template <typename T>
using CefRefPtr = std::shared_ptr<T>;

struct CefBaseRefCounted {
  virtual ~CefBaseRefCounted() = default;
};

struct CefBrowser;

struct CefCommandLine : CefBaseRefCounted {
  void AppendSwitch(const CefString&) {}
  void AppendSwitchWithValue(const CefString&, const CefString&) {}
};

struct CefValue : CefBaseRefCounted {};

inline CefRefPtr<CefValue> CefParseJSON(const CefString&, int) {
  return std::make_shared<CefValue>();
}

constexpr int JSON_PARSER_RFC = 0;

enum cef_runtime_style_t {
  CEF_RUNTIME_STYLE_DEFAULT = 0,
  CEF_RUNTIME_STYLE_CHROME = 1,
  CEF_RUNTIME_STYLE_ALLOY = 2,
};

struct CefWindowInfo {
  cef_runtime_style_t runtime_style = CEF_RUNTIME_STYLE_CHROME;
};

struct CefRequestContextSettings {
  CefString cache_path;
  bool persist_session_cookies = true;
};

struct CefExtension : CefBaseRefCounted {
  CefString GetIdentifier() const { return ""; }
};

struct CefExtensionHandler : CefBaseRefCounted {
  virtual void OnExtensionLoaded(CefRefPtr<CefExtension>) {}
  virtual void OnExtensionLoadFailed(int) {}
};

struct CefRequestContext : CefBaseRefCounted {
  bool SetPreference(const CefString&, CefRefPtr<CefValue>, CefString&) { return true; }
  void LoadExtension(const CefString&, CefRefPtr<CefValue>, CefRefPtr<CefExtensionHandler>) {}
  void SetLinoSpaceConfig(const CefString&) {}

  static CefRefPtr<CefRequestContext> CreateContext(const CefRequestContextSettings&, void*) {
    return std::make_shared<CefRequestContext>();
  }
};

struct CefFrame : CefBaseRefCounted {
  bool IsMain() const { return true; }
  CefString GetURL() const { return ""; }
  void ExecuteJavaScript(const CefString&, const CefString&, int) {}
};

struct CefBrowserHost : CefBaseRefCounted {
  void WasHidden(bool) {}
  void CloseBrowser(bool) {}
  void NotifyMoveOrResizeStarted() {}
  void SetZoomLevel(double) {}
  double GetZoomLevel() const { return 0.0; }
};

struct CefDownloadItem : CefBaseRefCounted {
  uint32_t GetId() const { return 1; }
  CefString GetURL() const { return ""; }
  CefString GetFullPath() const { return ""; }
  int64_t GetReceivedBytes() const { return 0; }
  int64_t GetTotalBytes() const { return 0; }
  bool IsComplete() const { return false; }
  bool IsCanceled() const { return false; }
  bool IsInProgress() const { return true; }
};

struct CefBeforeDownloadCallback : CefBaseRefCounted {
  void Continue(const CefString&, bool) {}
};

struct CefDownloadItemCallback : CefBaseRefCounted {
  void Cancel() {}
  void Pause() {}
  void Resume() {}
};

struct CefDownloadHandler : CefBaseRefCounted {
  virtual bool OnBeforeDownload(
      CefRefPtr<CefBrowser>, CefRefPtr<CefDownloadItem>, const CefString&,
      CefRefPtr<CefBeforeDownloadCallback>) {
    return false;
  }
  virtual void OnDownloadUpdated(
      CefRefPtr<CefBrowser>, CefRefPtr<CefDownloadItem>, CefRefPtr<CefDownloadItemCallback>) {}
};

struct CefBrowser : CefBaseRefCounted {
  int GetIdentifier() const { return 1; }
  CefRefPtr<CefFrame> GetMainFrame() { return std::make_shared<CefFrame>(); }
  CefRefPtr<CefBrowserHost> GetHost() { return std::make_shared<CefBrowserHost>(); }
};

struct CefRequest : CefBaseRefCounted {
  using HeaderMap = std::multimap<CefString, CefString>;
  CefString GetURL() const { return ""; }
  void SetURL(const CefString&) {}
  CefString GetFirstPartyForCookies() const { return ""; }
  int GetResourceType() const { return 0; }
  void GetHeaderMap(HeaderMap&) const {}
  void SetHeaderMap(const HeaderMap&) {}
};

enum cef_return_value_t { RV_CONTINUE = 1, RV_CANCEL = 0 };
enum cef_jsdialog_type_t { JSDIALOGTYPE_ALERT = 0, JSDIALOGTYPE_CONFIRM = 1, JSDIALOGTYPE_PROMPT = 2 };
enum cef_key_event_type_t { KEYEVENT_RAWKEYDOWN = 0, KEYEVENT_KEYDOWN = 1, KEYEVENT_KEYUP = 2 };

struct CefKeyEvent {
  cef_key_event_type_t type = KEYEVENT_RAWKEYDOWN;
  uint32_t modifiers = 0;
  int windows_key_code = 0;
};

constexpr uint32_t EVENTFLAG_CONTROL_DOWN = 1 << 2;
constexpr uint32_t EVENTFLAG_SHIFT_DOWN = 1 << 1;

struct CefJSDialogCallback : CefBaseRefCounted {
  void Continue(bool, const CefString&) {}
};

struct CefResourceRequestHandler : CefBaseRefCounted {
  virtual cef_return_value_t OnBeforeResourceLoad(
      CefRefPtr<CefBrowser>, CefRefPtr<CefFrame>, CefRefPtr<CefRequest>, void*) {
    return RV_CONTINUE;
  }
};

struct CefRequestHandler : CefBaseRefCounted {
  virtual CefRefPtr<CefResourceRequestHandler> GetResourceRequestHandler(
      CefRefPtr<CefBrowser>, CefRefPtr<CefFrame>, CefRefPtr<CefRequest>, bool, bool, const CefString&, bool&) {
    return nullptr;
  }
};

struct CefLifeSpanHandler : CefBaseRefCounted {
  virtual bool OnBeforePopup(CefRefPtr<CefBrowser>, CefRefPtr<CefFrame>, const CefString&, const CefString&) {
    return false;
  }
  virtual void OnAfterCreated(CefRefPtr<CefBrowser>) {}
  virtual void OnBeforeClose(CefRefPtr<CefBrowser>) {}
};

struct CefDisplayHandler : CefBaseRefCounted {
  virtual void OnAddressChange(CefRefPtr<CefBrowser>, CefRefPtr<CefFrame>, const CefString&) {}
  virtual void OnTitleChange(CefRefPtr<CefBrowser>, const CefString&) {}
};

struct CefLoadHandler : CefBaseRefCounted {
  virtual void OnLoadEnd(CefRefPtr<CefBrowser>, CefRefPtr<CefFrame>, int) {}
};

struct CefJSDialogHandler : CefBaseRefCounted {
  virtual bool OnJSDialog(
      CefRefPtr<CefBrowser>, const CefString&, cef_jsdialog_type_t,
      const CefString&, const CefString&, CefRefPtr<CefJSDialogCallback>, bool&) {
    return false;
  }
};

struct CefKeyboardHandler : CefBaseRefCounted {
  virtual bool OnPreKeyEvent(CefRefPtr<CefBrowser>, const CefKeyEvent&, void*, bool*) {
    return false;
  }
};

struct CefClient : CefBaseRefCounted {
  virtual CefRefPtr<CefLifeSpanHandler> GetLifeSpanHandler() { return nullptr; }
  virtual CefRefPtr<CefDisplayHandler> GetDisplayHandler() { return nullptr; }
  virtual CefRefPtr<CefLoadHandler> GetLoadHandler() { return nullptr; }
  virtual CefRefPtr<CefRequestHandler> GetRequestHandler() { return nullptr; }
  virtual CefRefPtr<CefJSDialogHandler> GetJSDialogHandler() { return nullptr; }
  virtual CefRefPtr<CefKeyboardHandler> GetKeyboardHandler() { return nullptr; }
};

struct CefV8Value : CefBaseRefCounted {
  bool IsString() const { return true; }
  CefString GetStringValue() const { return ""; }
  static CefRefPtr<CefV8Value> CreateBool(bool) { return std::make_shared<CefV8Value>(); }
  static CefRefPtr<CefV8Value> CreateString(const CefString&) { return std::make_shared<CefV8Value>(); }
};

using CefV8ValueList = std::vector<CefRefPtr<CefV8Value>>;

struct CefV8Handler : CefBaseRefCounted {
  virtual bool Execute(
      const CefString&, CefRefPtr<CefV8Value>, const CefV8ValueList&,
      CefRefPtr<CefV8Value>&, CefString&) = 0;
};

struct CefBrowserProcessHandler : CefBaseRefCounted {
  virtual void OnContextInitialized() {}
};

struct CefApp : CefBaseRefCounted {
  virtual void OnBeforeCommandLineProcessing(const CefString&, CefRefPtr<CefCommandLine>) {}
  virtual CefRefPtr<CefBrowserProcessHandler> GetBrowserProcessHandler() { return nullptr; }
};
