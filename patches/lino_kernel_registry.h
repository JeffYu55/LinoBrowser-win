#pragma once

#include <memory>
#include <string>
#include <string_view>

#include "lino_kernel_config.h"

namespace lino::kernel {

/// Parses the JSON emitted by `lino_core_build_kernel_config_json` into SpaceKernelConfig.
SpaceKernelConfig ParseSpaceKernelConfigJson(std::string_view json_str);

/// Process-wide / renderer-scoped registry holding the active SpaceKernelConfig
/// for O(1) lookup inside DirectWrite, Blink Canvas/Audio/WebGL, and Worker threads.
class KernelConfigRegistry {
 public:
  static KernelConfigRegistry& Instance();

  void SetActiveConfig(SpaceKernelConfig config);
  void SetActiveConfigFromJson(std::string_view json_str);
  std::shared_ptr<const SpaceKernelConfig> GetActiveConfig() const;

 private:
  KernelConfigRegistry();
  struct Impl;
  std::unique_ptr<Impl> impl_;
};

}  // namespace lino::kernel
