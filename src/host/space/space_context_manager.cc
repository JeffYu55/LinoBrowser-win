#include "space/space_context_manager.h"

#include "bridge/lino_core_ffi.h"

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

}  // namespace

SpaceContextManager::SpaceContextManager(std::filesystem::path spaces_root_dir)
    : spaces_root_dir_(std::move(spaces_root_dir)) {}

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
    settings.cache_path = runtime.profile_dir.string();
    settings.persist_session_cookies = true;
  } else {
    // Empty cache_path creates a pure in-memory isolated profile for ephemeral Spaces.
    settings.cache_path = "";
    settings.persist_session_cookies = false;
  }

  runtime.request_context = CefRequestContext::CreateContext(settings, nullptr);
  ApplyPreferencesAndKernelConfig(
      runtime, env_settings_json, enable_gpc, block_fingerprinting);

  auto [inserted, _] = contexts_.emplace(space_id, std::move(runtime));
  return inserted->second.request_context;
}

void SpaceContextManager::ApplySpaceEnvironment(
    const std::string& space_id,
    const std::string& env_settings_json,
    bool enable_gpc,
    bool block_fingerprinting) {
  std::lock_guard<std::mutex> lock(mutex_);
  auto it = contexts_.find(space_id);
  if (it == contexts_.end()) return;
  ApplyPreferencesAndKernelConfig(
      it->second, env_settings_json, enable_gpc, block_fingerprinting);
}

void SpaceContextManager::RemoveSpaceContext(const std::string& space_id) {
  std::lock_guard<std::mutex> lock(mutex_);
  contexts_.erase(space_id);
}

void SpaceContextManager::ApplyPreferencesAndKernelConfig(
    SpaceRuntimeContext& ctx,
    const std::string& env_settings_json,
    bool enable_gpc,
    bool block_fingerprinting) {
  if (!ctx.request_context) return;

  // 1. Push patched Chromium/CEF kernel fingerprint, font allowlist, timezone & Client Hints config.
  OwnedCString kernel_json(lino_core_build_kernel_config_json(
      ctx.space_id.c_str(),
      env_settings_json.c_str(),
      enable_gpc,
      block_fingerprinting));
  if (kernel_json.ptr && ctx.last_kernel_config_json != kernel_json.ptr) {
    ctx.last_kernel_config_json = kernel_json.ptr;
    ctx.request_context->SetLinoSpaceConfig(ctx.last_kernel_config_json);
  }

  // 2. Ensure per-Space sing-box sidecar is running and update Chromium proxy preference (or Fail-Closed).
  OwnedCString proxy_pref_json(lino_core_ensure_space_proxy_json(
      ctx.space_id.c_str(), env_settings_json.c_str()));
  if (proxy_pref_json.ptr) {
    CefString err;
    auto proxy_val = CefParseJSON(proxy_pref_json.ptr, JSON_PARSER_RFC);
    if (proxy_val) {
      ctx.request_context->SetPreference("proxy", proxy_val, err);
    }
  }

  // 3. Enforce kernel-level WebRTC non-proxied UDP blocking & DNS prefetch disabling.
  CefString err;
  auto webrtc_policy = CefParseJSON("\"disable_non_proxied_udp\"", JSON_PARSER_RFC);
  if (webrtc_policy) {
    ctx.request_context->SetPreference("webrtc.ip_handling_policy", webrtc_policy, err);
  }
  auto no_prefetch = CefParseJSON("2", JSON_PARSER_RFC);  // NETWORK_PREDICTION_NEVER
  if (no_prefetch) {
    ctx.request_context->SetPreference("net.network_prediction_options", no_prefetch, err);
  }
}

}  // namespace lino
