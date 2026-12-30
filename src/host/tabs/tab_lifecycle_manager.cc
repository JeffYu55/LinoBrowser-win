#include "tabs/tab_lifecycle_manager.h"

namespace lino {

void TabLifecycleManager::RegisterTab(ManagedTab tab) {
  auto id = tab.tab_id;
  tabs_[id] = std::move(tab);
}

void TabLifecycleManager::ActivateTab(const std::string& tab_id) {
  auto it = tabs_.find(tab_id);
  if (it == tabs_.end()) return;
  it->second.last_accessed = std::chrono::steady_clock::now();
  it->second.state = TabFreezeState::Active;
  if (it->second.browser) {
    it->second.browser->GetHost()->WasHidden(false);
  }
}

void TabLifecycleManager::FreezeTab(const std::string& tab_id) {
  auto it = tabs_.find(tab_id);
  if (it == tabs_.end()) return;
  if (it->second.is_agent_leased) return;
  it->second.state = TabFreezeState::Frozen;
  if (it->second.browser) {
    it->second.browser->GetHost()->WasHidden(true);
  }
}

void TabLifecycleManager::DiscardTab(const std::string& tab_id) {
  auto it = tabs_.find(tab_id);
  if (it == tabs_.end()) return;
  if (it->second.is_agent_leased) return;
  if (it->second.browser) {
    it->second.browser->GetHost()->CloseBrowser(true);
    it->second.browser.reset();
  }
  it->second.state = TabFreezeState::Discarded;
}

void TabLifecycleManager::SweepIdleTabs(
    std::chrono::seconds normal_idle_limit,
    std::chrono::seconds pinned_idle_limit) {
  const auto now = std::chrono::steady_clock::now();
  for (auto& [id, tab] : tabs_) {
    if (tab.state != TabFreezeState::Active || tab.is_agent_leased) continue;
    const auto limit = tab.is_pinned_or_fav ? pinned_idle_limit : normal_idle_limit;
    if (now - tab.last_accessed >= limit) {
      FreezeTab(id);
    }
  }
}

TabFreezeState TabLifecycleManager::StateOf(const std::string& tab_id) const {
  auto it = tabs_.find(tab_id);
  if (it == tabs_.end()) return TabFreezeState::Discarded;
  return it->second.state;
}

}  // namespace lino
