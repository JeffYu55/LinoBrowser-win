#include "window/win_frame_window.h"

#if defined(_WIN32)
#include <windows.h>
#include <dwmapi.h>
#endif

namespace lino {

WinFrameWindow::WinFrameWindow(std::string title, WindowBounds bounds)
    : title_(std::move(title)), bounds_(bounds) {}

bool WinFrameWindow::Create() {
#if defined(_WIN32)
  HINSTANCE hinst = GetModuleHandleW(nullptr);
  constexpr wchar_t kClassName[] = L"LinoBrowserMainWindow";

  WNDCLASSEXW wc{};
  wc.cbSize = sizeof(WNDCLASSEXW);
  wc.style = CS_HREDRAW | CS_VREDRAW;
  wc.lpfnWndProc = DefWindowProcW;
  wc.hInstance = hinst;
  wc.hCursor = LoadCursorW(nullptr, MAKEINTRESOURCEW(32512) /* IDC_ARROW */);
  wc.lpszClassName = kClassName;
  RegisterClassExW(&wc);

  HWND hwnd = CreateWindowExW(
      WS_EX_APPWINDOW,
      kClassName,
      L"Lino Browser",
      WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN | WS_CLIPSIBLINGS,
      bounds_.x,
      bounds_.y,
      bounds_.width,
      bounds_.height,
      nullptr,
      nullptr,
      hinst,
      nullptr);
  if (!hwnd) return false;

  // Enable Windows 11 dark title bar & Mica backdrop where supported.
  const BOOL dark = TRUE;
  DwmSetWindowAttribute(hwnd, 20 /* DWMWA_USE_IMMERSIVE_DARK_MODE */, &dark, sizeof(dark));
  const int mica = 2 /* DWMSBT_MAINWINDOW */;
  DwmSetWindowAttribute(hwnd, 38 /* DWMWA_SYSTEMBACKDROP_TYPE */, &mica, sizeof(mica));

  hwnd_ = hwnd;
  return true;
#else
  return true;
#endif
}

void WinFrameWindow::Show() {
#if defined(_WIN32)
  if (hwnd_) {
    ShowWindow(static_cast<HWND>(hwnd_), SW_SHOW);
    UpdateWindow(static_cast<HWND>(hwnd_));
  }
#endif
}

void WinFrameWindow::Minimize() {
#if defined(_WIN32)
  if (hwnd_) ShowWindow(static_cast<HWND>(hwnd_), SW_MINIMIZE);
#endif
}

void WinFrameWindow::ToggleMaximize() {
#if defined(_WIN32)
  if (!hwnd_) return;
  HWND h = static_cast<HWND>(hwnd_);
  ShowWindow(h, IsZoomed(h) ? SW_RESTORE : SW_MAXIMIZE);
#endif
}

void WinFrameWindow::Close() {
#if defined(_WIN32)
  if (hwnd_) PostMessageW(static_cast<HWND>(hwnd_), WM_CLOSE, 0, 0);
#endif
}

}  // namespace lino
