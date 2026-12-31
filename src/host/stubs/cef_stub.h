#pragma once

#include <cstdint>
#include <map>
#include <memory>
#include <string>
#include <vector>

// Lightweight CEF Chrome-Runtime interface stubs used strictly for fast C++20 host unit/integration tests.
#define IMPLEMENT_REFCOUNTING(ClassName)

using CefString = std::string;

template <typename T>
using CefRefPtr = std::shared_ptr<T>;

template <typename T>
using CefRawPtr = T*;

using CefEventHandle = void*;
using WindowOpenDisposition = int;

struct CefBaseRefCounted {
  virtual ~CefBaseRefCounted() = default;
};

struct CefBrowser;

struct CefCallback : CefBaseRefCounted {
  void Continue() {}
  void Cancel() {}
};

struct CefCommandLine : CefBaseRefCounted {
  void AppendSwitch(const CefString&) {}
  void AppendSwitchWithValue(const CefString&, const CefString&) {}
};

struct CefValue : CefBaseRefCounted {};
struct CefDictionaryValue : CefBaseRefCounted {};

inline CefRefPtr<CefValue> CefParseJSON(const CefString&, int) {
  return std::make_shared<CefValue>();
}

constexpr int JSON_PARSER_RFC = 0;

enum cef_runtime_style_t {
  CEF_RUNTIME_STYLE_DEFAULT = 0,
  CEF_RUNTIME_STYLE_CHROME = 1,
  CEF_RUNTIME_STYLE_ALLOY = 2,
};

enum cef_scheme_options_t {
  CEF_SCHEME_OPTION_STANDARD = 1 << 0,
  CEF_SCHEME_OPTION_LOCAL = 1 << 1,
  CEF_SCHEME_OPTION_SECURE = 1 << 3,
  CEF_SCHEME_OPTION_CORS_ENABLED = 1 << 4,
  CEF_SCHEME_OPTION_FETCH_ENABLED = 1 << 6,
};

struct CefSchemeRegistrar {
  virtual ~CefSchemeRegistrar() = default;
  virtual bool AddCustomScheme(const CefString&, int) { return true; }
};

struct CefWindowInfo {
  cef_runtime_style_t runtime_style = CEF_RUNTIME_STYLE_CHROME;
};

struct CefPopupFeatures {};
struct CefBrowserSettings {};

struct CefRequestContextSettings {
  CefString cache_path;
  int persist_session_cookies = 1;
};

struct CefRequestContextHandler : CefBaseRefCounted {};

struct CefRequestContext : CefBaseRefCounted {
  bool SetPreference(const CefString&, CefRefPtr<CefValue>, CefString&) { return true; }
  void SetLinoSpaceConfig(const CefString&) {}

  static CefRefPtr<CefRequestContext> CreateContext(
      const CefRequestContextSettings&,
      CefRefPtr<CefRequestContextHandler>) {
    return std::make_shared<CefRequestContext>();
  }
};

struct CefListValue : CefBaseRefCounted {
  std::vector<CefString> items;
  size_t GetSize() const { return items.size(); }
  CefString GetString(size_t index) const {
    return index < items.size() ? items[index] : CefString();
  }
  bool SetString(size_t index, const CefString& value) {
    if (index >= items.size()) items.resize(index + 1);
    items[index] = value;
    return true;
  }
};

struct CefProcessMessage : CefBaseRefCounted {
  CefString name;
  CefRefPtr<CefListValue> args = std::make_shared<CefListValue>();
  CefString GetName() const { return name; }
  CefRefPtr<CefListValue> GetArgumentList() const { return args; }
  static CefRefPtr<CefProcessMessage> Create(const CefString& msg_name) {
    auto m = std::make_shared<CefProcessMessage>();
    m->name = msg_name;
    return m;
  }
};

enum CefProcessId { PID_BROWSER = 0, PID_RENDERER = 1 };

struct CefFrame : CefBaseRefCounted {
  bool IsMain() const { return true; }
  CefString GetURL() const { return ""; }
  void ExecuteJavaScript(const CefString&, const CefString&, int) {}
  void LoadURL(const CefString&) {}
  void SendProcessMessage(CefProcessId, CefRefPtr<CefProcessMessage>) {}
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
  using ReturnValue = cef_return_value_t;
  virtual ReturnValue OnBeforeResourceLoad(
      CefRefPtr<CefBrowser>, CefRefPtr<CefFrame>, CefRefPtr<CefRequest>, CefRefPtr<CefCallback>) {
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
  using WindowOpenDisposition = ::WindowOpenDisposition;
  virtual bool OnBeforePopup(
      CefRefPtr<CefBrowser>,
      CefRefPtr<CefFrame>,
      int,
      const CefString&,
      const CefString&,
      WindowOpenDisposition,
      bool,
      const CefPopupFeatures&,
      CefWindowInfo&,
      CefRefPtr<struct CefClient>&,
      CefBrowserSettings&,
      CefRefPtr<CefDictionaryValue>&,
      bool*) {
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
  using JSDialogType = cef_jsdialog_type_t;
  virtual bool OnJSDialog(
      CefRefPtr<CefBrowser>, const CefString&, JSDialogType,
      const CefString&, const CefString&, CefRefPtr<CefJSDialogCallback>, bool&) {
    return false;
  }
};

struct CefKeyboardHandler : CefBaseRefCounted {
  virtual bool OnPreKeyEvent(CefRefPtr<CefBrowser>, const CefKeyEvent&, CefEventHandle, bool*) {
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
  virtual bool OnProcessMessageReceived(
      CefRefPtr<CefBrowser>, CefRefPtr<CefFrame>, CefProcessId, CefRefPtr<CefProcessMessage>) {
    return false;
  }
};

enum cef_v8_propertyattribute_t { V8_PROPERTY_ATTRIBUTE_NONE = 0 };

struct CefV8Handler;

struct CefV8Value : CefBaseRefCounted {
  enum class Kind { String, Bool, Int, Double, Object };
  Kind kind = Kind::String;
  CefString str_val;
  bool bool_val = false;
  int int_val = 0;
  double double_val = 0.0;

  bool IsString() const { return kind == Kind::String; }
  bool IsBool() const { return kind == Kind::Bool; }
  bool IsInt() const { return kind == Kind::Int; }
  bool IsUInt() const { return false; }
  bool IsDouble() const { return kind == Kind::Double; }
  CefString GetStringValue() const { return str_val; }
  bool GetBoolValue() const { return bool_val; }
  int GetIntValue() const { return int_val; }
  uint32_t GetUIntValue() const { return static_cast<uint32_t>(int_val); }
  double GetDoubleValue() const { return double_val; }
  bool SetValue(const CefString&, CefRefPtr<CefV8Value>, cef_v8_propertyattribute_t) { return true; }

  static CefRefPtr<CefV8Value> CreateBool(bool v) {
    auto out = std::make_shared<CefV8Value>();
    out->kind = Kind::Bool;
    out->bool_val = v;
    return out;
  }
  static CefRefPtr<CefV8Value> CreateString(const CefString& s) {
    auto out = std::make_shared<CefV8Value>();
    out->kind = Kind::String;
    out->str_val = s;
    return out;
  }
  static CefRefPtr<CefV8Value> CreateInt(int v) {
    auto out = std::make_shared<CefV8Value>();
    out->kind = Kind::Int;
    out->int_val = v;
    return out;
  }
  static CefRefPtr<CefV8Value> CreateObject(void*, void*) {
    auto out = std::make_shared<CefV8Value>();
    out->kind = Kind::Object;
    return out;
  }
  static CefRefPtr<CefV8Value> CreateFunction(const CefString&, CefRefPtr<CefV8Handler>) {
    auto out = std::make_shared<CefV8Value>();
    out->kind = Kind::Object;
    return out;
  }
};

struct CefV8Context : CefBaseRefCounted {
  CefRefPtr<CefV8Value> GetGlobal() { return CefV8Value::CreateObject(nullptr, nullptr); }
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

struct CefRenderProcessHandler : CefBaseRefCounted {
  virtual void OnContextCreated(
      CefRefPtr<CefBrowser>, CefRefPtr<CefFrame>, CefRefPtr<CefV8Context>) {}
};

struct CefApp : CefBaseRefCounted {
  virtual void OnBeforeCommandLineProcessing(const CefString&, CefRefPtr<CefCommandLine>) {}
  virtual void OnRegisterCustomSchemes(CefRawPtr<CefSchemeRegistrar>) {}
  virtual CefRefPtr<CefBrowserProcessHandler> GetBrowserProcessHandler() { return nullptr; }
  virtual CefRefPtr<CefRenderProcessHandler> GetRenderProcessHandler() { return nullptr; }
};
