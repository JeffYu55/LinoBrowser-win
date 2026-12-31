#include "window/win_frame_window.h"

#if defined(_WIN32)
#include <windows.h>
#include <dwmapi.h>
#endif

namespace lino {

#if defined(_WIN32)
namespace {

std::wstring Utf8ToWide(const std::string& utf8) {
  if (utf8.empty()) return L"Lino Browser";
  const int needed = MultiByteToWideChar(
      CP_UTF8, 0, utf8.c_str(), static_cast<int>(utf8.size()), nullptr, 0);
  if (needed <= 0) return L"Lino Browser";
  std::wstring out(static_cast<size_t>(needed), L'\0');
  MultiByteToWideChar(
      CP_UTF8, 0, utf8.c_str(), static_cast<int>(utf8.size()), out.data(), needed);
  return out;
}

struct WindowThunk {
  std::function<void(int, int)>* on_resize = nullptr;
  std::function<bool()>* on_close = nullptr;
  std::function<void()>* on_focus = nullptr;
  void** hwnd_slot = nullptr;
};

LRESULT CALLBACK LinoFrameWndProc(HWND hwnd, UINT msg, WPARAM wparam, LPARAM lparam) {
  if (msg == WM_NCCREATE) {
    auto* cs = reinterpret_cast<CREATESTRUCTW*>(lparam);
    if (cs && cs->lpCreateParams) {
      SetWindowLongPtrW(hwnd, GWLP_USERDATA, reinterpret_cast<LONG_PTR>(cs->lpCreateParams));
    }
    return DefWindowProcW(hwnd, msg, wparam, lparam);
  }

  auto* thunk = reinterpret_cast<WindowThunk*>(GetWindowLongPtrW(hwnd, GWLP_USERDATA));
  switch (msg) {
    case WM_SIZE: {
      if (thunk && thunk->on_resize && *thunk->on_resize && wparam != SIZE_MINIMIZED) {
        const int w = static_cast<int>(LOWORD(lparam));
        const int h = static_cast<int>(HIWORD(lparam));
        if (w > 0 && h > 0) {
          (*thunk->on_resize)(w, h);
        }
      }
      return 0;
    }
    case WM_SETFOCUS: {
      if (thunk && thunk->on_focus && *thunk->on_focus) {
        (*thunk->on_focus)();
      }
      return 0;
    }
    case WM_CLOSE: {
      if (thunk && thunk->on_close && *thunk->on_close) {
        if ((*thunk->on_close)()) {
          return 0;  // Deferred close handled by CEF browser teardown.
        }
      }
      DestroyWindow(hwnd);
      return 0;
    }
    case WM_NCDESTROY: {
      if (thunk && thunk->hwnd_slot) {
        *thunk->hwnd_slot = nullptr;
      }
      delete thunk;
      SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
      return DefWindowProcW(hwnd, msg, wparam, lparam);
    }
    default:
      break;
  }
  return DefWindowProcW(hwnd, msg, wparam, lparam);
}

}  // namespace
#endif

WinFrameWindow::WinFrameWindow(std::string title, WindowBounds bounds)
    : title_(std::move(title)), bounds_(bounds) {}

WinFrameWindow::~WinFrameWindow() {
#if defined(_WIN32)
  if (hwnd_) {
    DestroyWindow(static_cast<HWND>(hwnd_));
    hwnd_ = nullptr;
  }
#if !defined(LINO_CEF_STUB)
  if (bg_brush_) {
    DeleteObject(static_cast<HBRUSH>(bg_brush_));
    bg_brush_ = nullptr;
  }
#endif
#endif
}

bool WinFrameWindow::Create() {
#if defined(_WIN32)
  HINSTANCE hinst = GetModuleHandleW(nullptr);
  constexpr wchar_t kClassName[] = L"LinoBrowserMainWindow";

#if !defined(LINO_CEF_STUB)
  if (!bg_brush_) {
    bg_brush_ = CreateSolidBrush(RGB(10, 10, 10));  // Tailwind bg-neutral-950
  }
#endif

  WNDCLASSEXW wc{};
  wc.cbSize = sizeof(WNDCLASSEXW);
  wc.style = CS_HREDRAW | CS_VREDRAW;
  wc.lpfnWndProc = LinoFrameWndProc;
  wc.hInstance = hinst;
  wc.hIcon = LoadIconW(hinst, L"IDI_LINO_ICON");
  wc.hIconSm = LoadIconW(hinst, L"IDI_LINO_ICON");
  wc.hCursor = LoadCursorW(nullptr, MAKEINTRESOURCEW(32512) /* IDC_ARROW */);
  wc.hbrBackground = static_cast<HBRUSH>(bg_brush_);
  wc.lpszClassName = kClassName;
  RegisterClassExW(&wc);

  auto* thunk = new WindowThunk{&on_resize_, &on_close_, &on_focus_, &hwnd_};
  const std::wstring wide_title = Utf8ToWide(title_);

  HWND hwnd = CreateWindowExW(
      WS_EX_APPWINDOW,
      kClassName,
      wide_title.c_str(),
      WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN | WS_CLIPSIBLINGS,
      bounds_.x,
      bounds_.y,
      bounds_.width,
      bounds_.height,
      nullptr,
      nullptr,
      hinst,
      thunk);
  if (!hwnd) {
    delete thunk;
    return false;
  }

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

void WinFrameWindow::DestroyNow() {
#if defined(_WIN32)
  if (hwnd_) {
    HWND h = static_cast<HWND>(hwnd_);
    hwnd_ = nullptr;
    DestroyWindow(h);
  }
#endif
}

void WinFrameWindow::StartWindowDrag() {
#if defined(_WIN32)
  if (hwnd_) {
    ReleaseCapture();
    SendMessageW(static_cast<HWND>(hwnd_), WM_NCLBUTTONDOWN, HTCAPTION, 0);
  }
#endif
}

void WinFrameWindow::SetOnResize(std::function<void(int width, int height)> cb) {
  on_resize_ = std::move(cb);
}

void WinFrameWindow::SetOnClose(std::function<bool()> cb) {
  on_close_ = std::move(cb);
}

void WinFrameWindow::SetOnFocus(std::function<void()> cb) {
  on_focus_ = std::move(cb);
}

ClientSize WinFrameWindow::GetClientSize() const {
#if defined(_WIN32)
  if (hwnd_) {
    RECT rc{};
    if (GetClientRect(static_cast<HWND>(hwnd_), &rc)) {
      const int w = rc.right - rc.left;
      const int h = rc.bottom - rc.top;
      if (w > 0 && h > 0) {
        return ClientSize{w, h};
      }
    }
  }
#endif
  return ClientSize{bounds_.width, bounds_.height};
}

double WinFrameWindow::GetDpiScale() const {
#if defined(_WIN32)
  if (hwnd_) {
    using GetDpiForWindowFn = UINT(WINAPI*)(HWND);
    if (HMODULE user32 = GetModuleHandleW(L"user32.dll")) {
      auto fn = reinterpret_cast<GetDpiForWindowFn>(
          GetProcAddress(user32, "GetDpiForWindow"));
      if (fn) {
        const UINT dpi = fn(static_cast<HWND>(hwnd_));
        if (dpi > 0) return static_cast<double>(dpi) / 96.0;
      }
    }
#if !defined(LINO_CEF_STUB)
    if (HDC hdc = GetDC(static_cast<HWND>(hwnd_))) {
      const int dpi = GetDeviceCaps(hdc, LOGPIXELSX);
      ReleaseDC(static_cast<HWND>(hwnd_), hdc);
      if (dpi > 0) return static_cast<double>(dpi) / 96.0;
    }
#endif
  }
#endif
  return 1.0;
}

}  // namespace lino
