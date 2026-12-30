import React from "react";
import type { ActiveMediaView } from "../core/types.ts";

interface FloatingMediaPlayerProps {
  media: ActiveMediaView | null;
  onTogglePlay: () => void;
  onToggleMute: () => void;
  onTogglePiP: () => void;
}

export const FloatingMediaPlayer: React.FC<FloatingMediaPlayerProps> = ({
  media,
  onTogglePlay,
  onToggleMute,
  onTogglePiP,
}) => {
  if (!media) return null;

  return (
    <div className="rounded-xl bg-neutral-800/90 border border-neutral-700/80 px-2.5 py-2 flex items-center justify-between gap-2 text-xs">
      <div className="min-w-0">
        <div className="text-[10px] uppercase tracking-wider text-emerald-400">Now Playing</div>
        <div className="text-neutral-100 truncate font-medium">{media.title}</div>
      </div>
      <div className="flex items-center gap-1 shrink-0">
        <button
          onClick={onTogglePlay}
          className="px-1.5 py-1 rounded bg-neutral-700 hover:bg-neutral-600 text-white"
          title="Play / Pause"
        >
          {media.isPlaying ? "⏸" : "▶"}
        </button>
        <button
          onClick={onToggleMute}
          className="px-1.5 py-1 rounded bg-neutral-700 hover:bg-neutral-600 text-neutral-200"
          title="Mute / Unmute"
        >
          {media.isMuted ? "🔇" : "🔊"}
        </button>
        <button
          onClick={onTogglePiP}
          className="px-1.5 py-1 rounded bg-neutral-700 hover:bg-neutral-600 text-neutral-200"
          title="Picture-in-Picture"
        >
          ⧉
        </button>
      </div>
    </div>
  );
};
