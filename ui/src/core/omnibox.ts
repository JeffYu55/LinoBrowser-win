import type { HistoryCandidate, TabItem } from "./types.ts";

export interface OmniboxResult {
  kind: "url" | "search" | "tab" | "history";
  title: string;
  url: string;
  score: number;
  tabId?: string;
}

const URL_LIKE_RE = /^(https?:\/\/|about:|lino:|file:\/\/)/i;
const HOST_LIKE_RE = /^[a-z0-9-]+(\.[a-z0-9-]+)+(:\d+)?(\/.*)?$/i;

export function normalizeInputToUrl(raw: string): string | null {
  const trimmed = raw.trim();
  if (!trimmed || /\s/.test(trimmed)) return null;
  if (URL_LIKE_RE.test(trimmed)) return trimmed;
  if (trimmed === "localhost" || trimmed.startsWith("localhost:")) {
    return `http://${trimmed}`;
  }
  if (HOST_LIKE_RE.test(trimmed)) {
    return `https://${trimmed}`;
  }
  return null;
}

export function buildSearchUrl(query: string, engine = "google"): string {
  const q = encodeURIComponent(query.trim());
  switch (engine) {
    case "bing":
      return `https://www.bing.com/search?q=${q}`;
    case "ddg":
      return `https://duckduckgo.com/?q=${q}`;
    default:
      return `https://www.google.com/search?q=${q}`;
  }
}

export function rankOmniboxCandidates(
  rawQuery: string,
  tabs: TabItem[],
  history: HistoryCandidate[],
  defaultEngine = "google"
): OmniboxResult[] {
  const q = rawQuery.trim().toLowerCase();
  if (!q) return [];

  const results: OmniboxResult[] = [];
  const directUrl = normalizeInputToUrl(rawQuery);
  if (directUrl) {
    results.push({
      kind: "url",
      title: directUrl,
      url: directUrl,
      score: 1000,
    });
  } else {
    results.push({
      kind: "search",
      title: `Search "${rawQuery.trim()}"`,
      url: buildSearchUrl(rawQuery, defaultEngine),
      score: 400,
    });
  }

  for (const tab of tabs) {
    const title = tab.title.toLowerCase();
    const url = tab.url.toLowerCase();
    if (title.includes(q) || url.includes(q)) {
      const starts = title.startsWith(q) || url.includes(`://${q}`);
      results.push({
        kind: "tab",
        title: tab.title || tab.url,
        url: tab.url,
        tabId: tab.id,
        score: starts ? 850 : 650,
      });
    }
  }

  for (const item of history) {
    const title = item.title.toLowerCase();
    const url = item.url.toLowerCase();
    const pinyin = (item.pinyinInitials ?? "").toLowerCase();
    if (title.includes(q) || url.includes(q) || (pinyin && pinyin.includes(q))) {
      const boost = Math.min(200, item.visitCount * 5);
      results.push({
        kind: "history",
        title: item.title || item.url,
        url: item.url,
        score: 500 + boost,
      });
    }
  }

  return results.sort((a, b) => b.score - a.score).slice(0, 10);
}
