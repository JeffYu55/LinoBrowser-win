#pragma once

#include <memory>
#include <string>
#include <string_view>

#include "lino_kernel_config.h"

namespace lino::kernel {

/// Command-line switch passed from BrowserProcess to child Renderer/Utility/Worker processes
/// so every process knows its bound Space ID immediately before any V8 context initializes.
inline constexpr std::string_view kLinoSpaceIdSwitch = "lino-space-id";

/// Parses the full 14-dimension JSON emitted by `lino_core_build_kernel_config_json`.
SpaceKernelConfig ParseSpaceKernelConfigJson(std::string_view json_str);

/// Multi-tenant Space-ID keyed registry with process-level binding and RAII thread-local override.
/// Eliminates any risk of cross-Space singleton contamination in multi-Space / multi-thread hosts.
class KernelConfigRegistry {
 public:
  static KernelConfigRegistry& Instance();

  // Multi-Space keyed registration (BrowserProcess / NetworkService / Multi-context hosts)
  void UpsertSpaceConfig(SpaceKernelConfig config);
  void UpsertSpaceConfigFromJson(std::string_view json_str);
  void RemoveSpaceConfig(std::string_view space_id);
  std::shared_ptr<const SpaceKernelConfig> GetSpaceConfig(std::string_view space_id) const;
  size_t RegisteredSpaceCount() const;

  // Process-wide Space binding (Renderer / Dedicated & Service Worker processes)
  void BindProcessSpaceId(std::string space_id);
  std::string GetProcessSpaceId() const;

  // Legacy convenience wrappers (upsert + bind process Space ID)
  void SetActiveConfig(SpaceKernelConfig config);
  void SetActiveConfigFromJson(std::string_view json_str);

  /// Resolves config in strict priority order:
  ///   1. Current thread's `ScopedThreadSpaceOverride` (if active)
  ///   2. Process-bound `space_id` (`--lino-space-id=<uuid>`)
  ///   3. Default fallback config (isolation disabled)
  std::shared_ptr<const SpaceKernelConfig> GetActiveConfig() const;

 private:
  KernelConfigRegistry();
  struct Impl;
  std::unique_ptr<Impl> impl_;
};

/// RAII thread-local Space context guard for BrowserProcess / FontProxy / IO threads
/// servicing a request on behalf of a specific `BrowserContext` (`space_id`).
class ScopedThreadSpaceOverride {
 public:
  explicit ScopedThreadSpaceOverride(std::string space_id);
  ~ScopedThreadSpaceOverride();

  ScopedThreadSpaceOverride(const ScopedThreadSpaceOverride&) = delete;
  ScopedThreadSpaceOverride& operator=(const ScopedThreadSpaceOverride&) = delete;

 private:
  std::string previous_space_id_;
  bool had_previous_ = false;
};

}  // namespace lino::kernel
