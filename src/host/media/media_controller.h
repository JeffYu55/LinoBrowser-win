#pragma once

#include <string>

#include "cef_compat.h"

namespace lino {

/// Controls media playback & Picture-in-Picture across active/background tabs for the Sidebar Floating Player.
class MediaController {
 public:
  static void TogglePlayPause(CefRefPtr<CefFrame> frame);
  static void ToggleMute(CefRefPtr<CefFrame> frame);
  static void TogglePictureInPicture(CefRefPtr<CefFrame> frame);
  static void SeekRelativeSeconds(CefRefPtr<CefFrame> frame, double delta_seconds);
};

}  // namespace lino
