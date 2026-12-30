#include "downloads/download_handler.h"

namespace lino {

LinoDownloadHandler::LinoDownloadHandler(
    std::string space_id,
    std::filesystem::path downloads_dir,
    EventCallback on_event)
    : space_id_(std::move(space_id)),
      downloads_dir_(std::move(downloads_dir)),
      on_event_(std::move(on_event)) {}

std::filesystem::path LinoDownloadHandler::ResolveUniquePath(const std::string& suggested_name) const {
  std::error_code ec;
  std::filesystem::create_directories(downloads_dir_, ec);
  std::string clean = suggested_name.empty() ? "download.bin" : suggested_name;
  auto base_path = downloads_dir_ / clean;
  if (!std::filesystem::exists(base_path, ec)) {
    return base_path;
  }
  const auto stem = base_path.stem().string();
  const auto ext = base_path.extension().string();
  for (int i = 1; i < 1000; ++i) {
    auto candidate = downloads_dir_ / (stem + " (" + std::to_string(i) + ")" + ext);
    if (!std::filesystem::exists(candidate, ec)) {
      return candidate;
    }
  }
  return base_path;
}

bool LinoDownloadHandler::OnBeforeDownload(
    CefRefPtr<CefBrowser> /*browser*/,
    CefRefPtr<CefDownloadItem> /*download_item*/,
    const CefString& suggested_name,
    CefRefPtr<CefBeforeDownloadCallback> callback) {
  if (!callback) return false;
  const auto dest = ResolveUniquePath(ToStdString(suggested_name));
  callback->Continue(dest.string(), false);
  return true;
}

void LinoDownloadHandler::OnDownloadUpdated(
    CefRefPtr<CefBrowser> /*browser*/,
    CefRefPtr<CefDownloadItem> item,
    CefRefPtr<CefDownloadItemCallback> callback) {
  if (!item) return;
  const uint32_t id = item->GetId();
  {
    std::lock_guard<std::mutex> lock(mu_);
    if (item->IsComplete() || item->IsCanceled()) {
      active_callbacks_.erase(id);
    } else if (callback) {
      active_callbacks_[id] = callback;
    }
  }
  if (on_event_) {
    on_event_(DownloadEvent{
        .id = id,
        .space_id = space_id_,
        .url = ToStdString(item->GetURL()),
        .full_path = ToStdString(item->GetFullPath()),
        .received_bytes = item->GetReceivedBytes(),
        .total_bytes = item->GetTotalBytes(),
        .is_complete = item->IsComplete(),
        .is_canceled = item->IsCanceled(),
    });
  }
}

bool LinoDownloadHandler::Pause(uint32_t download_id) {
  std::lock_guard<std::mutex> lock(mu_);
  auto it = active_callbacks_.find(download_id);
  if (it == active_callbacks_.end() || !it->second) return false;
  it->second->Pause();
  return true;
}

bool LinoDownloadHandler::Resume(uint32_t download_id) {
  std::lock_guard<std::mutex> lock(mu_);
  auto it = active_callbacks_.find(download_id);
  if (it == active_callbacks_.end() || !it->second) return false;
  it->second->Resume();
  return true;
}

bool LinoDownloadHandler::Cancel(uint32_t download_id) {
  std::lock_guard<std::mutex> lock(mu_);
  auto it = active_callbacks_.find(download_id);
  if (it == active_callbacks_.end() || !it->second) return false;
  it->second->Cancel();
  return true;
}

}  // namespace lino
