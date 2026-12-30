import React, { useState } from "react";

interface OnboardingModalProps {
  open: boolean;
  onComplete: () => void;
}

const STEPS = [
  {
    title: "Welcome to Lino Browser for Windows",
    body: "Space-isolated browsing powered by our patched Chromium/CEF kernel, per-Space sing-box proxies, kernel font isolation, and built-in AI Agent.",
  },
  {
    title: "Import Your Data",
    body: "Import bookmarks, history, and CSV passwords from Google Chrome, Microsoft Edge, Brave, or Firefox into your isolated Spaces.",
  },
  {
    title: "AI Agent Ready (lino-agent v2.2)",
    body: "Connect Claude, Codex, Cursor, or Antigravity via `lino-agent.exe setup` with parallel-safe tab leases and human handoff.",
  },
];

export const OnboardingModal: React.FC<OnboardingModalProps> = ({ open, onComplete }) => {
  const [step, setStep] = useState(0);
  if (!open) return null;

  const current = STEPS[step];
  const isLast = step === STEPS.length - 1;

  return (
    <div className="fixed inset-0 z-50 bg-black/75 flex items-center justify-center p-6">
      <div className="w-full max-w-lg rounded-2xl bg-neutral-900 border border-neutral-700 p-6 space-y-5 shadow-2xl">
        <div className="text-xs text-sky-400 font-medium">
          Step {step + 1} of {STEPS.length}
        </div>
        <h1 className="text-lg font-semibold text-white">{current.title}</h1>
        <p className="text-xs leading-relaxed text-neutral-300">{current.body}</p>
        <div className="flex items-center justify-between pt-2">
          <button
            onClick={onComplete}
            className="text-xs text-neutral-400 hover:text-neutral-200"
          >
            Skip
          </button>
          <button
            onClick={() => (isLast ? onComplete() : setStep((s) => s + 1))}
            className="px-4 py-2 rounded-lg bg-sky-600 hover:bg-sky-500 text-xs font-medium text-white"
          >
            {isLast ? "Start Browsing" : "Continue →"}
          </button>
        </div>
      </div>
    </div>
  );
};
