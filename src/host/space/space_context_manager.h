#pragma once

#include <filesystem>
#include <functional>
#include <mutex>
#include <string>
#include <unordered_map>

#include "cef_compat.h"

namespace lino {

class TabLifecycleManager;

struct SpaceRuntimeContext {
  std::string space_id;
  bool is_ephemeral = false;
  std::filesystem::path profile_dir;
  CefRefPtr<CefRequestContext> request_context;
  std::string last_kernel_config_json;
};

struct SpaceHotUpdateReport {
  std::string space_id;
  size_t closed_tabs = 0;
  bool profile_purged = false;
};

/// Manages isolated per-Space `CefRequestContext` instances with zero-restart hot creation,
/// live environment/proxy hot reload, and full hot deletion (tab teardown + handle release + disk purge).
class SpaceContextManager {
 public:
  using HotEventCallback = std::function<void(
      const std::string& event_type,
      const std::string& space_id,
      const std::string& detail_json)>;

  explicit SpaceContextManager(std::filesystem::path spaces_root_dir);

  void SetHotEventCallback(HotEventCallback cb);

  CefRefPtr<CefRequestContext> GetOrCreateSpaceContext(
      const std::string& space_id,
      bool is_ephemeral,
      const std::string& env_settings_json,
      bool enable_gpc,
      bool block_fingerprinting);

  /// Hot-creates a brand-new isolated Space at runtime and pushes a live `created` event to UI.
  CefRefPtr<CefRequestContext> HotCreateSpace(
      const std::string& space_id,
      bool is_ephemeral,
      const std::string& env_settings_json,
      bool enable_gpc,
      bool block_fingerprinting);

  /// Hot-updates environment/fingerprint/proxy prefs for an already-live Space and emits `updated`.
  void ApplySpaceEnvironment(
      const std::string& space_id,
      const std::string& env_settings_json,
      bool enable_gpc,
      bool block_fingerprinting);

  /// Hot-deletes a live Space without restart: force-closes all Space tabs, releases CefRequestContext,
  /// retries purging its on-disk UserDataFolder cleanly, and emits a live `deleted` event to UI.
  SpaceHotUpdateReport HotDeleteSpace(
      const std::string& space_id,
      TabLifecycleManager* tab_mgr,
      bool purge_disk_profile = true);

  void RemoveSpaceContext(const std::string& space_id);
  bool HasSpaceContext(const std::string& space_id) const;
  size_t ActiveSpaceCount() const;

 private:
  void ApplyPreferencesAndKernelConfig(
      SpaceRuntimeContext& ctx,
      const std::string& env_settings_json,
      bool enable_gpc,
      bool block_fingerprinting);

  void NotifyHotEvent(
      const std::string& event_type,
      const std::string& space_id,
      const std::string& detail_json);

  std::filesystem::path spaces_root_dir_;
  mutable std::mutex mutex_;
  std::unordered_map<std::string, SpaceRuntimeContext> contexts_;
  HotEventCallback hot_event_cb_;
};

}  // namespace lino
