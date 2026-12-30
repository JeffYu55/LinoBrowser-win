import React from "react";
import type { DownloadItemView } from "../core/types.ts";

interface DownloadsWidgetProps {
  downloads: DownloadItemView[];
}

export const DownloadsWidget: React.FC<DownloadsWidgetProps> = ({ downloads }) => {
  if (downloads.length === 0) return null;
  const latest = downloads[0];

  return (
    <div className="rounded-xl bg-neutral-800/80 border border-neutral-700/70 px-2.5 py-2 text-xs space-y-1">
      <div className="flex items-center justify-between text-neutral-200">
        <span className="truncate font-medium">⬇ {latest.fileName}</span>
        <span className="text-[10px] text-neutral-400">{Math.round(latest.progress * 100)}%</span>
      </div>
      <div className="h-1 w-full rounded-full bg-neutral-700 overflow-hidden">
        <div
          className="h-full bg-sky-400 transition-all"
          style={{ width: `${Math.round(latest.progress * 100)}%` }}
        />
      </div>
    </div>
  );
};
