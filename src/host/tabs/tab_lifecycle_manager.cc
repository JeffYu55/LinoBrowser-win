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
    it->second.browser = nullptr;
  }
  it->second.state = TabFreezeState::Discarded;
}

bool TabLifecycleManager::CloseTab(const std::string& tab_id) {
  auto it = tabs_.find(tab_id);
  if (it == tabs_.end()) return false;
  if (it->second.browser) {
    it->second.browser->GetHost()->CloseBrowser(true);
    it->second.browser = nullptr;
  }
  tabs_.erase(it);
  return true;
}

size_t TabLifecycleManager::CloseAllTabsInSpace(const std::string& space_id) {
  size_t closed = 0;
  for (auto it = tabs_.begin(); it != tabs_.end();) {
    if (it->second.space_id == space_id) {
      if (it->second.browser) {
        it->second.browser->GetHost()->CloseBrowser(true);
        it->second.browser = nullptr;
      }
      it = tabs_.erase(it);
      ++closed;
    } else {
      ++it;
    }
  }
  return closed;
}

size_t TabLifecycleManager::TabCountInSpace(const std::string& space_id) const {
  size_t count = 0;
  for (const auto& [_, tab] : tabs_) {
    if (tab.space_id == space_id) ++count;
  }
  return count;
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

ManagedTab* TabLifecycleManager::FindTab(const std::string& tab_id) {
  auto it = tabs_.find(tab_id);
  return it != tabs_.end() ? &it->second : nullptr;
}

ManagedTab* TabLifecycleManager::FindTabByBrowserId(int browser_id) {
  for (auto& [_, tab] : tabs_) {
    if (tab.browser && tab.browser->GetIdentifier() == browser_id) {
      return &tab;
    }
  }
  return nullptr;
}

void TabLifecycleManager::AttachBrowser(const std::string& tab_id, CefRefPtr<CefBrowser> browser) {
  auto it = tabs_.find(tab_id);
  if (it != tabs_.end()) {
    it->second.browser = std::move(browser);
  }
}

void TabLifecycleManager::DetachBrowser(int browser_id) {
  for (auto& [_, tab] : tabs_) {
    if (tab.browser && tab.browser->GetIdentifier() == browser_id) {
      tab.browser = nullptr;
    }
  }
}

std::string TabLifecycleManager::FirstTabInSpace(const std::string& space_id) const {
  for (const auto& [id, tab] : tabs_) {
    if (tab.space_id == space_id) return id;
  }
  return "";
}

std::vector<CefRefPtr<CefBrowser>> TabLifecycleManager::AllLiveBrowsers() const {
  std::vector<CefRefPtr<CefBrowser>> out;
  for (const auto& [_, tab] : tabs_) {
    if (tab.browser) out.push_back(tab.browser);
  }
  return out;
}

TabFreezeState TabLifecycleManager::StateOf(const std::string& tab_id) const {
  auto it = tabs_.find(tab_id);
  if (it == tabs_.end()) return TabFreezeState::Discarded;
  return it->second.state;
}

}  // namespace lino
