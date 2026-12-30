#pragma once

#include <filesystem>
#include <mutex>
#include <string>
#include <unordered_map>

#include "cef_compat.h"

namespace lino {

struct SpaceRuntimeContext {
  std::string space_id;
  bool is_ephemeral = false;
  std::filesystem::path profile_dir;
  CefRefPtr<CefRequestContext> request_context;
  std::string last_kernel_config_json;
};

/// Manages isolated per-Space `CefRequestContext` instances (independent UserDataFolder,
/// patched kernel fingerprint/font config, WebRTC/DNS prefs, and per-Space sing-box proxy).
class SpaceContextManager {
 public:
  explicit SpaceContextManager(std::filesystem::path spaces_root_dir);

  CefRefPtr<CefRequestContext> GetOrCreateSpaceContext(
      const std::string& space_id,
      bool is_ephemeral,
      const std::string& env_settings_json,
      bool enable_gpc,
      bool block_fingerprinting);

  void ApplySpaceEnvironment(
      const std::string& space_id,
      const std::string& env_settings_json,
      bool enable_gpc,
      bool block_fingerprinting);

  void RemoveSpaceContext(const std::string& space_id);

 private:
  void ApplyPreferencesAndKernelConfig(
      SpaceRuntimeContext& ctx,
      const std::string& env_settings_json,
      bool enable_gpc,
      bool block_fingerprinting);

  std::filesystem::path spaces_root_dir_;
  std::mutex mutex_;
  std::unordered_map<std::string, SpaceRuntimeContext> contexts_;
};

}  // namespace lino
