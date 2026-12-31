#pragma once

#include <cstdint>
#include <functional>
#include <string>

namespace lino {

struct WindowBounds {
  int x = 120;
  int y = 80;
  int width = 1360;
  int height = 860;
};

struct ClientSize {
  int width = 1360;
  int height = 860;
};

/// Win32 host window with DWM Dark Mode, Windows 11 Mica backdrop, resize/close callbacks,
/// and dark background brush to eliminate white flash while hosting CEF child browsers.
class WinFrameWindow {
 public:
  explicit WinFrameWindow(std::string title, WindowBounds bounds = {});
  ~WinFrameWindow();

  bool Create();
  void Show();
  void Minimize();
  void ToggleMaximize();
  void Close();
  void DestroyNow();
  void StartWindowDrag();

  void SetOnResize(std::function<void(int width, int height)> cb);
  void SetOnClose(std::function<bool()> cb);
  void SetOnFocus(std::function<void()> cb);

  ClientSize GetClientSize() const;
  double GetDpiScale() const;

  void* NativeHandle() const { return hwnd_; }

 private:
  std::string title_;
  WindowBounds bounds_;
  void* hwnd_ = nullptr;
  void* bg_brush_ = nullptr;
  std::function<void(int width, int height)> on_resize_;
  std::function<bool()> on_close_;
  std::function<void()> on_focus_;
};

}  // namespace lino
