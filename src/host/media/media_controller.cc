#include "media/media_controller.h"

namespace lino {

namespace {

constexpr const char* kSelectActiveMediaJs =
    "const m = Array.from(document.querySelectorAll('video,audio'))"
    ".find(el => !el.paused && !el.ended) || document.querySelector('video,audio');";

}  // namespace

void MediaController::TogglePlayPause(CefRefPtr<CefFrame> frame) {
  if (!frame) return;
  const std::string js = std::string("(function(){") + kSelectActiveMediaJs +
                         "if(!m)return; m.paused ? m.play() : m.pause();})();";
  frame->ExecuteJavaScript(js, "lino://internal/media-control", 0);
}

void MediaController::ToggleMute(CefRefPtr<CefFrame> frame) {
  if (!frame) return;
  const std::string js = std::string("(function(){") + kSelectActiveMediaJs +
                         "if(!m)return; m.muted = !m.muted;})();";
  frame->ExecuteJavaScript(js, "lino://internal/media-control", 0);
}

void MediaController::TogglePictureInPicture(CefRefPtr<CefFrame> frame) {
  if (!frame) return;
  const std::string js =
      "(function(){"
      "if(document.pictureInPictureElement){document.exitPictureInPicture();return;}"
      "const v = Array.from(document.querySelectorAll('video')).find(el => !el.paused) || document.querySelector('video');"
      "if(v && v.requestPictureInPicture){v.requestPictureInPicture().catch(()=>{});}"
      "})();";
  frame->ExecuteJavaScript(js, "lino://internal/media-pip", 0);
}

void MediaController::SeekRelativeSeconds(CefRefPtr<CefFrame> frame, double delta_seconds) {
  if (!frame) return;
  const std::string js = std::string("(function(){") + kSelectActiveMediaJs +
                         "if(!m)return; m.currentTime = Math.max(0, m.currentTime + (" +
                         std::to_string(delta_seconds) + "));})();";
  frame->ExecuteJavaScript(js, "lino://internal/media-seek", 0);
}

}  // namespace lino
