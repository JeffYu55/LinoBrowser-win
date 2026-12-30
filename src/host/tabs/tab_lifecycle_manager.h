#pragma once

#include <chrono>
#include <string>
#include <unordered_map>

#include "cef_compat.h"

namespace lino {

enum class TabFreezeState {
  Active,
  Frozen,
  Discarded,
};

struct ManagedTab {
  std::string tab_id;
  std::string space_id;
  std::string url;
  std::string title;
  bool is_pinned_or_fav = false;
  bool is_agent_leased = false;
  TabFreezeState state = TabFreezeState::Active;
  std::chrono::steady_clock::time_point last_accessed = std::chrono::steady_clock::now();
  CefRefPtr<CefBrowser> browser;
};

/// Three-state tab lifecycle controller mirroring macOS TabManager's TabMemoryPolicy.
class TabLifecycleManager {
 public:
  void RegisterTab(ManagedTab tab);
  void ActivateTab(const std::string& tab_id);
  void FreezeTab(const std::string& tab_id);
  void DiscardTab(const std::string& tab_id);
  size_t CloseAllTabsInSpace(const std::string& space_id);
  size_t TabCountInSpace(const std::string& space_id) const;
  void SweepIdleTabs(std::chrono::seconds normal_idle_limit, std::chrono::seconds pinned_idle_limit);

  TabFreezeState StateOf(const std::string& tab_id) const;

 private:
  std::unordered_map<std::string, ManagedTab> tabs_;
};

}  // namespace lino
