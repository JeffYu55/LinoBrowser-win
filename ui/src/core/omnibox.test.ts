import assert from "node:assert/strict";
import test from "node:test";
import { normalizeInputToUrl, rankOmniboxCandidates } from "./omnibox.ts";
import type { HistoryCandidate, TabItem } from "./types.ts";

test("normalizeInputToUrl detects domains, localhost, and rejects search queries", () => {
  assert.equal(normalizeInputToUrl("thelino.org"), "https://thelino.org");
  assert.equal(normalizeInputToUrl("localhost:3000/test"), "http://localhost:3000/test");
  assert.equal(normalizeInputToUrl("https://example.com/a"), "https://example.com/a");
  assert.equal(normalizeInputToUrl("how to configure sing-box"), null);
});

test("rankOmniboxCandidates matches tabs and Chinese Pinyin initials", () => {
  const tabs: TabItem[] = [
    {
      id: "t1",
      spaceId: "s1",
      url: "https://github.com/the-lino/LinoBrowser",
      title: "LinoBrowser GitHub",
      type: "normal",
      sortOrder: 1,
      isFrozen: false,
      isAgentLeased: false,
    },
  ];
  const history: HistoryCandidate[] = [
    {
      url: "https://www.zhihu.com",
      title: "知乎 - 有问题就会有答案",
      visitCount: 25,
      pinyinInitials: "zh ywtjhyda",
    },
  ];

  const pinyinMatches = rankOmniboxCandidates("zh", tabs, history);
  assert.equal(pinyinMatches[0].kind, "history");
  assert.equal(pinyinMatches[0].url, "https://www.zhihu.com");

  const tabMatches = rankOmniboxCandidates("lino", tabs, history);
  assert.equal(tabMatches[0].kind, "tab");
  assert.equal(tabMatches[0].tabId, "t1");
});
