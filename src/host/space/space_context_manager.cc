#include "space/space_context_manager.h"

#include <chrono>
#include <thread>

#include "bridge/lino_core_ffi.h"
#include "tabs/tab_lifecycle_manager.h"

namespace lino {

namespace {

struct OwnedCString {
  char* ptr = nullptr;
  explicit OwnedCString(char* p) : ptr(p) {}
  ~OwnedCString() {
    if (ptr) lino_core_string_free(ptr);
  }
  OwnedCString(const OwnedCString&) = delete;
  OwnedCString& operator=(const OwnedCString&) = delete;
};

bool PurgeDirectoryWithRetry(const std::filesystem::path& dir) {
  if (dir.empty()) return false;
  std::error_code ec;
  if (!std::filesystem::exists(dir, ec)) return true;

  // On Windows, Chromium renderer/cache handles may take a few milliseconds to release
  // after CefBrowserHost::CloseBrowser(true). Retry cleanly up to 5 times.
  for (int attempt = 0; attempt < 5; ++attempt) {
    ec.clear();
    std::filesystem::remove_all(dir, ec);
    if (!ec && !std::filesystem::exists(dir, ec)) {
      return true;
    }
    std::this_thread::sleep_for(std::chrono::milliseconds(15));
  }
  return false;
}

}  // namespace

SpaceContextManager::SpaceContextManager(std::filesystem::path spaces_root_dir)
    : spaces_root_dir_(std::move(spaces_root_dir)) {}

void SpaceContextManager::SetHotEventCallback(HotEventCallback cb) {
  std::lock_guard<std::mutex> lock(mutex_);
  hot_event_cb_ = std::move(cb);
}

CefRefPtr<CefRequestContext> SpaceContextManager::GetOrCreateSpaceContext(
    const std::string& space_id,
    bool is_ephemeral,
    const std::string& env_settings_json,
    bool enable_gpc,
    bool block_fingerprinting) {
  std::lock_guard<std::mutex> lock(mutex_);
  auto it = contexts_.find(space_id);
  if (it != contexts_.end()) {
    ApplyPreferencesAndKernelConfig(
        it->second, env_settings_json, enable_gpc, block_fingerprinting);
    return it->second.request_context;
  }

  CefRequestContextSettings settings;
  SpaceRuntimeContext runtime;
  runtime.space_id = space_id;
  runtime.is_ephemeral = is_ephemeral;

  if (!is_ephemeral) {
    runtime.profile_dir = spaces_root_dir_ / space_id;
    std::error_code ec;
    std::filesystem::create_directories(runtime.profile_dir, ec);
    const auto u8_dir = runtime.profile_dir.u8string();
    SetCefStringField(
        settings.cache_path,
        std::string(reinterpret_cast<const char*>(u8_dir.data()), u8_dir.size()));
    settings.persist_session_cookies = 1;
  } else {
    SetCefStringField(settings.cache_path, "");
    settings.persist_session_cookies = 0;
  }

  runtime.request_context = CefRequestContext::CreateContext(
      settings, CefRefPtr<CefRequestContextHandler>());
  ApplyPreferencesAndKernelConfig(
      runtime, env_settings_json, enable_gpc, block_fingerprinting);

  auto [inserted, _] = contexts_.emplace(space_id, std::move(runtime));
  return inserted->second.request_context;
}

CefRefPtr<CefRequestContext> SpaceContextManager::HotCreateSpace(
    const std::string& space_id,
    bool is_ephemeral,
    const std::string& env_settings_json,
    bool enable_gpc,
    bool block_fingerprinting) {
  auto ctx = GetOrCreateSpaceContext(
      space_id, is_ephemeral, env_settings_json, enable_gpc, block_fingerprinting);
  std::string kernel_cfg;
  {
    std::lock_guard<std::mutex> lock(mutex_);
    auto it = contexts_.find(space_id);
    if (it != contexts_.end()) kernel_cfg = it->second.last_kernel_config_json;
  }
  NotifyHotEvent("created", space_id, kernel_cfg.empty() ? "{}" : kernel_cfg);
  return ctx;
}

void SpaceContextManager::ApplySpaceEnvironment(
    const std::string& space_id,
    const std::string& env_settings_json,
    bool enable_gpc,
    bool block_fingerprinting) {
  std::string kernel_cfg;
  {
    std::lock_guard<std::mutex> lock(mutex_);
    auto it = contexts_.find(space_id);
    if (it == contexts_.end()) return;
    ApplyPreferencesAndKernelConfig(
        it->second, env_settings_json, enable_gpc, block_fingerprinting);
    kernel_cfg = it->second.last_kernel_config_json;
  }
  NotifyHotEvent("updated", space_id, kernel_cfg.empty() ? "{}" : kernel_cfg);
}

SpaceHotUpdateReport SpaceContextManager::HotDeleteSpace(
    const std::string& space_id,
    TabLifecycleManager* tab_mgr,
    bool purge_disk_profile) {
  SpaceHotUpdateReport report;
  report.space_id = space_id;

  // 1. Force-close all live/frozen tabs in this Space first to drop renderer & disk file handles.
  if (tab_mgr) {
    report.closed_tabs = tab_mgr->CloseAllTabsInSpace(space_id);
  }

  // 2. Release CefRequestContext reference and capture its profile_dir before unlocking.
  std::filesystem::path dir_to_purge;
  bool is_ephemeral = false;
  {
    std::lock_guard<std::mutex> lock(mutex_);
    auto it = contexts_.find(space_id);
    if (it != contexts_.end()) {
      dir_to_purge = it->second.profile_dir;
      is_ephemeral = it->second.is_ephemeral;
      it->second.request_context = nullptr;
      contexts_.erase(it);
    } else if (purge_disk_profile) {
      dir_to_purge = spaces_root_dir_ / space_id;
    }
  }

  // 3. Purge Space profile directory from disk cleanly when requested.
  if (purge_disk_profile && !is_ephemeral && !dir_to_purge.empty()) {
    report.profile_purged = PurgeDirectoryWithRetry(dir_to_purge);
  }

  // 4. Push live `deleted` event to lino://ui so Sidebar & Tabs hot-update immediately.
  const std::string detail = "{\"closedTabs\":" + std::to_string(report.closed_tabs) +
                             ",\"profilePurged\":" + (report.profile_purged ? "true" : "false") + "}";
  NotifyHotEvent("deleted", space_id, detail);
  return report;
}

void SpaceContextManager::RemoveSpaceContext(const std::string& space_id) {
  std::lock_guard<std::mutex> lock(mutex_);
  contexts_.erase(space_id);
}

bool SpaceContextManager::HasSpaceContext(const std::string& space_id) const {
  std::lock_guard<std::mutex> lock(mutex_);
  return contexts_.find(space_id) != contexts_.end();
}

size_t SpaceContextManager::ActiveSpaceCount() const {
  std::lock_guard<std::mutex> lock(mutex_);
  return contexts_.size();
}

void SpaceContextManager::ApplyPreferencesAndKernelConfig(
    SpaceRuntimeContext& ctx,
    const std::string& env_settings_json,
    bool enable_gpc,
    bool block_fingerprinting) {
  if (!ctx.request_context) return;

  OwnedCString kernel_json(lino_core_build_kernel_config_json(
      ctx.space_id.c_str(),
      env_settings_json.c_str(),
      enable_gpc,
      block_fingerprinting));
  if (kernel_json.ptr && ctx.last_kernel_config_json != kernel_json.ptr) {
    ctx.last_kernel_config_json = kernel_json.ptr;
#if defined(LINO_CEF_STUB) || defined(LINO_PATCHED_CEF)
    ctx.request_context->SetLinoSpaceConfig(ctx.last_kernel_config_json);
#endif
  }

  OwnedCString proxy_pref_json(lino_core_ensure_space_proxy_json(
      ctx.space_id.c_str(), env_settings_json.c_str()));
  if (proxy_pref_json.ptr) {
    CefString err;
    auto proxy_val = CefParseJSON(proxy_pref_json.ptr, JSON_PARSER_RFC);
    if (proxy_val) {
      ctx.request_context->SetPreference("proxy", proxy_val, err);
    }
  }

  CefString err;
  auto webrtc_policy = CefParseJSON("\"disable_non_proxied_udp\"", JSON_PARSER_RFC);
  if (webrtc_policy) {
    ctx.request_context->SetPreference("webrtc.ip_handling_policy", webrtc_policy, err);
  }
  auto no_prefetch = CefParseJSON("2", JSON_PARSER_RFC);
  if (no_prefetch) {
    ctx.request_context->SetPreference("net.network_prediction_options", no_prefetch, err);
  }
}

void SpaceContextManager::NotifyHotEvent(
    const std::string& event_type,
    const std::string& space_id,
    const std::string& detail_json) {
  HotEventCallback cb;
  {
    std::lock_guard<std::mutex> lock(mutex_);
    cb = hot_event_cb_;
  }
  if (cb) {
    cb(event_type, space_id, detail_json);
  }
}

}  // namespace lino
