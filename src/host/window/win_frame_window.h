#pragma once

#include <cstdint>
#include <string>

namespace lino {

struct WindowBounds {
  int x = 120;
  int y = 80;
  int width = 1360;
  int height = 860;
};

/// Win32 frameless host window with DWM Dark Mode, Windows 11 Mica backdrop, and Aero Snap support.
class WinFrameWindow {
 public:
  explicit WinFrameWindow(std::string title, WindowBounds bounds = {});
  bool Create();
  void Show();
  void Minimize();
  void ToggleMaximize();
  void Close();

  void* NativeHandle() const { return hwnd_; }

 private:
  std::string title_;
  WindowBounds bounds_;
  void* hwnd_ = nullptr;
};

}  // namespace lino
