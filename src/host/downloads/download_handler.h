#pragma once

#include <cstdint>
#include <filesystem>
#include <functional>
#include <mutex>
#include <string>
#include <unordered_map>

#include "cef_compat.h"

namespace lino {

struct DownloadEvent {
  uint32_t id = 0;
  std::string space_id;
  std::string url;
  std::string full_path;
  int64_t received_bytes = 0;
  int64_t total_bytes = 0;
  bool is_complete = false;
  bool is_canceled = false;
};

/// Space-scoped CefDownloadHandler managing destination resolution, progress events, and pause/resume/cancel.
class LinoDownloadHandler : public CefDownloadHandler {
 public:
  using EventCallback = std::function<void(const DownloadEvent&)>;

  LinoDownloadHandler(
      std::string space_id,
      std::filesystem::path downloads_dir,
      EventCallback on_event);

  bool OnBeforeDownload(
      CefRefPtr<CefBrowser> browser,
      CefRefPtr<CefDownloadItem> download_item,
      const CefString& suggested_name,
      CefRefPtr<CefBeforeDownloadCallback> callback) override;

  void OnDownloadUpdated(
      CefRefPtr<CefBrowser> browser,
      CefRefPtr<CefDownloadItem> download_item,
      CefRefPtr<CefDownloadItemCallback> callback) override;

  bool Pause(uint32_t download_id);
  bool Resume(uint32_t download_id);
  bool Cancel(uint32_t download_id);

 private:
  std::filesystem::path ResolveUniquePath(const std::string& suggested_name) const;

  std::string space_id_;
  std::filesystem::path downloads_dir_;
  EventCallback on_event_;
  std::mutex mu_;
  std::unordered_map<uint32_t, CefRefPtr<CefDownloadItemCallback>> active_callbacks_;
  IMPLEMENT_REFCOUNTING(LinoDownloadHandler);
};

}  // namespace lino
