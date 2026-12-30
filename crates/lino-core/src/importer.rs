use std::path::{Path, PathBuf};

use anyhow::Result;
use chrono::{DateTime, TimeZone, Utc};
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum WindowsBrowserSource {
    Chrome,
    Edge,
    Brave,
    Firefox,
    BookmarksHtml,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ImportedBookmark {
    pub title: String,
    pub url: String,
    pub folder_path: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ImportedHistoryItem {
    pub title: String,
    pub url: String,
    pub visit_count: i64,
    pub last_visited_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BrowserImportBundle {
    pub bookmarks: Vec<ImportedBookmark>,
    pub history: Vec<ImportedHistoryItem>,
}

/// Returns standard Windows profile directories for Chromium-based browsers under `%LOCALAPPDATA%`.
pub fn detect_windows_chromium_profile(source: WindowsBrowserSource) -> Option<PathBuf> {
    let local_app_data = std::env::var("LOCALAPPDATA").ok()?;
    let rel = match source {
        WindowsBrowserSource::Chrome => r"Google\Chrome\User Data\Default",
        WindowsBrowserSource::Edge => r"Microsoft\Edge\User Data\Default",
        WindowsBrowserSource::Brave => r"BraveSoftware\Brave-Browser\User Data\Default",
        _ => return None,
    };
    let dir = PathBuf::from(local_app_data).join(rel);
    dir.is_dir().then_some(dir)
}

/// Converts Chromium / WebKit 1601-01-01 microsecond timestamps to UTC `DateTime`.
pub fn webkit_microseconds_to_utc(us: i64) -> DateTime<Utc> {
    // Seconds between 1601-01-01 and 1970-01-01
    const EPOCH_DIFF_SECS: i64 = 11_644_473_600;
    let unix_secs = (us / 1_000_000) - EPOCH_DIFF_SECS;
    Utc.timestamp_opt(unix_secs.max(0), 0)
        .single()
        .unwrap_or_else(Utc::now)
}

/// Recursively parses Chromium/Edge/Brave `Bookmarks` JSON into flattened folder-tagged bookmarks.
pub fn parse_chromium_bookmarks_json(raw_json: &str) -> Result<Vec<ImportedBookmark>> {
    let root: Value = serde_json::from_str(raw_json)?;
    let mut out = Vec::new();

    fn walk(node: &Value, path: &mut Vec<String>, out: &mut Vec<ImportedBookmark>) {
        let kind = node.get("type").and_then(Value::as_str).unwrap_or("");
        if kind == "url" {
            if let Some(url) = node.get("url").and_then(Value::as_str) {
                if url.starts_with("http://") || url.starts_with("https://") {
                    let title = node
                        .get("name")
                        .and_then(Value::as_str)
                        .unwrap_or(url)
                        .to_string();
                    out.push(ImportedBookmark {
                        title,
                        url: url.to_string(),
                        folder_path: path.clone(),
                    });
                }
            }
            return;
        }
        if let Some(children) = node.get("children").and_then(Value::as_array) {
            let name = node.get("name").and_then(Value::as_str).unwrap_or("");
            let pushed = !name.is_empty();
            if pushed {
                path.push(name.to_string());
            }
            for child in children {
                walk(child, path, out);
            }
            if pushed {
                path.pop();
            }
        }
    }

    if let Some(roots) = root.get("roots").and_then(Value::as_object) {
        let mut stack = Vec::new();
        for (_k, v) in roots {
            walk(v, &mut stack, &mut out);
        }
    }
    Ok(out)
}

/// Parses Netscape Bookmarks HTML (`<DT><H3>Folder</H3>`, `<DT><A HREF="...">Title</A>`).
pub fn parse_netscape_bookmarks_html(html: &str) -> Vec<ImportedBookmark> {
    let mut out = Vec::new();
    let mut folders: Vec<String> = Vec::new();

    for raw_line in html.lines() {
        let line = raw_line.trim();
        let lower = line.to_ascii_lowercase();
        if lower.contains("</dl>") {
            folders.pop();
            continue;
        }
        if let Some(h3_start) = lower.find("<h3") {
            if let Some(gt) = line[h3_start..].find('>') {
                let rest = &line[h3_start + gt + 1..];
                if let Some(end) = rest.to_ascii_lowercase().find("</h3>") {
                    folders.push(rest[..end].trim().to_string());
                }
            }
            continue;
        }
        if let Some(href_pos) = lower.find("href=\"") {
            let after_href = &line[href_pos + 6..];
            if let Some(end_quote) = after_href.find('"') {
                let url = &after_href[..end_quote];
                if url.starts_with("http://") || url.starts_with("https://") {
                    let title = after_href[end_quote..]
                        .find('>')
                        .and_then(|gt| {
                            let body = &after_href[end_quote + gt + 1..];
                            body.to_ascii_lowercase().find("</a>").map(|e| body[..e].trim())
                        })
                        .filter(|t| !t.is_empty())
                        .unwrap_or(url);
                    out.push(ImportedBookmark {
                        title: title.to_string(),
                        url: url.to_string(),
                        folder_path: folders.clone(),
                    });
                }
            }
        }
    }
    out
}

/// Reads Chromium/Edge/Brave `History` SQLite database safely by copying to a temporary snapshot first
/// (avoids Windows file-lock errors while Chrome/Edge is open).
pub fn read_chromium_history_sqlite(history_db_path: &Path, limit: usize) -> Result<Vec<ImportedHistoryItem>> {
    let tmp_copy = std::env::temp_dir().join(format!("lino-import-hist-{}.sqlite", uuid::Uuid::new_v4()));
    std::fs::copy(history_db_path, &tmp_copy)?;
    let res = (|| -> Result<Vec<ImportedHistoryItem>> {
        let conn = Connection::open(&tmp_copy)?;
        let mut stmt = conn.prepare(
            "SELECT url, title, visit_count, last_visit_time FROM urls
             WHERE url LIKE 'http%' ORDER BY last_visit_time DESC LIMIT ?1",
        )?;
        let rows = stmt.query_map([limit as i64], |row| {
            let ts: i64 = row.get(3)?;
            Ok(ImportedHistoryItem {
                url: row.get(0)?,
                title: row.get::<_, Option<String>>(1)?.unwrap_or_default(),
                visit_count: row.get(2)?,
                last_visited_at: webkit_microseconds_to_utc(ts),
            })
        })?;
        Ok(rows.filter_map(Result::ok).collect())
    })();
    let _ = std::fs::remove_file(&tmp_copy);
    res
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_chromium_json_and_netscape_html_bookmarks() {
        let chromium_json = r#"{
          "roots": {
            "bookmark_bar": {
              "name": "Bookmarks Bar",
              "type": "folder",
              "children": [
                { "name": "Dev", "type": "folder", "children": [
                  { "name": "Lino", "type": "url", "url": "https://thelino.org" }
                ]}
              ]
            }
          }
        }"#;
        let items = parse_chromium_bookmarks_json(chromium_json).unwrap();
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].folder_path, vec!["Bookmarks Bar", "Dev"]);

        let html = r#"
        <DL><p>
          <DT><H3>Pinned</H3>
          <DL><p>
            <DT><A HREF="https://github.com/the-lino/LinoBrowser">Lino Repo</A>
          </DL><p>
        </DL><p>
        "#;
        let html_items = parse_netscape_bookmarks_html(html);
        assert_eq!(html_items.len(), 1);
        assert_eq!(html_items[0].title, "Lino Repo");
        assert_eq!(html_items[0].folder_path, vec!["Pinned"]);
    }

    #[test]
    fn converts_webkit_epoch_timestamp() {
        // 2024-01-01T00:00:00Z = unix 1704067200 -> webkit = (1704067200 + 11644473600) * 1e6
        let dt = webkit_microseconds_to_utc((1_704_067_200 + 11_644_473_600) * 1_000_000);
        assert_eq!(dt.format("%Y-%m-%d").to_string(), "2024-01-01");
    }
}
