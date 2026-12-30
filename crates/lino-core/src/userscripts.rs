use serde::{Deserialize, Serialize};
use url::Url;
use uuid::Uuid;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "kebab-case")]
pub enum UserscriptRunAt {
    DocumentStart,
    #[default]
    DocumentEnd,
    DocumentIdle,
}

impl UserscriptRunAt {
    pub fn from_directive(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "document-start" => Self::DocumentStart,
            "document-idle" => Self::DocumentIdle,
            _ => Self::DocumentEnd,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct UserscriptMetadata {
    pub name: String,
    pub namespace: Option<String>,
    pub version: Option<String>,
    pub description: Option<String>,
    pub author: Option<String>,
    pub icon_url: Option<String>,
    pub download_url: Option<String>,
    pub update_url: Option<String>,
    pub matches: Vec<String>,
    pub includes: Vec<String>,
    pub excludes: Vec<String>,
    pub run_at: UserscriptRunAt,
    pub grants: Vec<String>,
    pub requires: Vec<String>,
    pub connects: Vec<String>,
    pub no_frames: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct InstalledUserscript {
    pub id: Uuid,
    pub space_id: Option<Uuid>,
    pub enabled: bool,
    pub metadata: UserscriptMetadata,
    pub source: String,
}

pub fn has_userscript_header(source: &str) -> bool {
    let stripped = source.strip_prefix('\u{feff}').unwrap_or(source);
    let mut saw_start = false;
    for raw in stripped.lines() {
        let trimmed = raw.trim();
        if !saw_start {
            if trimmed == "// ==UserScript==" {
                saw_start = true;
            }
        } else if trimmed == "// ==/UserScript==" {
            return true;
        }
    }
    false
}

pub fn parse_metadata(source: &str, fallback_name: &str) -> UserscriptMetadata {
    let stripped = source.strip_prefix('\u{feff}').unwrap_or(source);
    let mut in_block = false;
    let mut meta = UserscriptMetadata {
        name: String::new(),
        namespace: None,
        version: None,
        description: None,
        author: None,
        icon_url: None,
        download_url: None,
        update_url: None,
        matches: Vec::new(),
        includes: Vec::new(),
        excludes: Vec::new(),
        run_at: UserscriptRunAt::DocumentEnd,
        grants: Vec::new(),
        requires: Vec::new(),
        connects: Vec::new(),
        no_frames: false,
    };

    for raw in stripped.lines() {
        let trimmed = raw.trim();
        if !in_block {
            if trimmed == "// ==UserScript==" {
                in_block = true;
            }
            continue;
        }
        if trimmed == "// ==/UserScript==" {
            break;
        }
        let Some(after_slashes) = trimmed.strip_prefix("//") else {
            continue;
        };
        let body = after_slashes.trim();
        let Some(directive) = body.strip_prefix('@') else {
            continue;
        };

        let (key_raw, value_raw) = match directive.find(|c: char| c == ' ' || c == '\t') {
            Some(idx) => (&directive[..idx], directive[idx..].trim()),
            None => (directive, ""),
        };
        let key = key_raw.to_ascii_lowercase();
        let val = value_raw.to_string();

        match key.as_str() {
            "name" if meta.name.is_empty() && !val.is_empty() => meta.name = val,
            "namespace" if meta.namespace.is_none() && !val.is_empty() => meta.namespace = Some(val),
            "version" if meta.version.is_none() && !val.is_empty() => meta.version = Some(val),
            "description" if meta.description.is_none() && !val.is_empty() => meta.description = Some(val),
            "author" if meta.author.is_none() && !val.is_empty() => meta.author = Some(val),
            "icon" | "iconurl" | "defaulticon" if meta.icon_url.is_none() && !val.is_empty() => {
                meta.icon_url = Some(val)
            }
            "downloadurl" if meta.download_url.is_none() && !val.is_empty() => meta.download_url = Some(val),
            "updateurl" if meta.update_url.is_none() && !val.is_empty() => meta.update_url = Some(val),
            "match" if !val.is_empty() => meta.matches.push(val),
            "include" if !val.is_empty() => meta.includes.push(val),
            "exclude" | "exclude-match" if !val.is_empty() => meta.excludes.push(val),
            "run-at" if !val.is_empty() => meta.run_at = UserscriptRunAt::from_directive(&val),
            "grant" if !val.is_empty() => meta.grants.push(val),
            "require" if !val.is_empty() => meta.requires.push(val),
            "connect" if !val.is_empty() => meta.connects.push(val),
            "noframes" => meta.no_frames = true,
            _ => {}
        }
    }

    if meta.name.is_empty() {
        meta.name = fallback_name.to_string();
    }
    meta
}

fn glob_match(pattern: &str, text: &str) -> bool {
    let p: Vec<char> = pattern.chars().collect();
    let t: Vec<char> = text.chars().collect();
    let (mut pi, mut ti) = (0usize, 0usize);
    let (mut star_pi, mut star_ti) = (None, 0usize);

    while ti < t.len() {
        if pi < p.len() && (p[pi] == '?' || p[pi] == t[ti]) {
            pi += 1;
            ti += 1;
        } else if pi < p.len() && p[pi] == '*' {
            star_pi = Some(pi);
            star_ti = ti;
            pi += 1;
        } else if let Some(sp) = star_pi {
            pi = sp + 1;
            star_ti += 1;
            ti = star_ti;
        } else {
            return false;
        }
    }
    while pi < p.len() && p[pi] == '*' {
        pi += 1;
    }
    pi == p.len()
}

pub fn match_pattern(pattern: &str, raw_url: &str) -> bool {
    if pattern == "<all_urls>" || pattern == "*" {
        return raw_url.starts_with("http://") || raw_url.starts_with("https://");
    }
    let Ok(url) = Url::parse(raw_url) else {
        return false;
    };
    if let Some((scheme_pat, rest)) = pattern.split_once("://") {
        let scheme_ok = match scheme_pat {
            "*" => url.scheme() == "http" || url.scheme() == "https",
            s => s.eq_ignore_ascii_case(url.scheme()),
        };
        if !scheme_ok {
            return false;
        }
        let (host_pat, path_pat) = match rest.find('/') {
            Some(idx) => (&rest[..idx], &rest[idx..]),
            None => (rest, "/*"),
        };
        let host = url.host_str().unwrap_or("");
        let host_ok = if host_pat == "*" {
            true
        } else if let Some(suffix) = host_pat.strip_prefix("*.") {
            host.eq_ignore_ascii_case(suffix)
                || host.to_ascii_lowercase().ends_with(&format!(".{}", suffix.to_ascii_lowercase()))
        } else {
            host.eq_ignore_ascii_case(host_pat)
        };
        if !host_ok {
            return false;
        }
        let mut full_path = url.path().to_string();
        if let Some(q) = url.query() {
            full_path.push('?');
            full_path.push_str(q);
        }
        return glob_match(path_pat, &full_path);
    }
    glob_match(pattern, raw_url)
}

impl InstalledUserscript {
    pub fn should_run_on(&self, url: &str, is_main_frame: bool) -> bool {
        if !self.enabled {
            return false;
        }
        if self.metadata.no_frames && !is_main_frame {
            return false;
        }
        if self.metadata.excludes.iter().any(|p| match_pattern(p, url)) {
            return false;
        }
        if self.metadata.matches.is_empty() && self.metadata.includes.is_empty() {
            return false;
        }
        self.metadata.matches.iter().any(|p| match_pattern(p, url))
            || self.metadata.includes.iter().any(|p| match_pattern(p, url))
    }

    /// Wraps the userscript with a GM_* compatibility runtime (GM_info, GM_getValue/setValue, GM_addStyle, GM_xmlhttpRequest).
    pub fn build_runtime_js(&self, stored_values_json: &str) -> String {
        let info_json = serde_json::to_string(&self.metadata).unwrap_or_else(|_| "{}".into());
        format!(
            r#"(function() {{
  'use strict';
  const __store = Object.assign(Object.create(null), {stored_values_json});
  const GM_info = {{ script: {info_json}, scriptHandler: 'Lino Userscripts', version: '1.7.7' }};
  const GM_getValue = (k, d) => (Object.prototype.hasOwnProperty.call(__store, k) ? __store[k] : d);
  const GM_setValue = (k, v) => {{ __store[k] = v; window.__linoGmBridge?.setValue?.('{id}', k, JSON.stringify(v)); }};
  const GM_deleteValue = (k) => {{ delete __store[k]; window.__linoGmBridge?.deleteValue?.('{id}', k); }};
  const GM_listValues = () => Object.keys(__store);
  const GM_addStyle = (css) => {{
    const s = document.createElement('style');
    s.textContent = css;
    (document.head || document.documentElement).appendChild(s);
    return s;
  }};
  const GM_xmlhttpRequest = (details) => window.__linoGmBridge?.xhr?.('{id}', details);
  const GM = {{
    info: GM_info,
    getValue: async (k, d) => GM_getValue(k, d),
    setValue: async (k, v) => GM_setValue(k, v),
    deleteValue: async (k) => GM_deleteValue(k),
    listValues: async () => GM_listValues(),
    addStyle: GM_addStyle,
    xmlHttpRequest: GM_xmlhttpRequest,
  }};
  {source}
}})();"#,
            id = self.id,
            source = self.source,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_header_and_matches_urls() {
        let src = r#"
// ==UserScript==
// @name        GitHub Enhancer
// @namespace   https://thelino.org
// @version     1.2.0
// @match       https://*.github.com/*
// @exclude     https://gist.github.com/*
// @run-at      document-start
// @grant       GM_addStyle
// @noframes
// ==/UserScript==
console.log("hi");
"#;
        assert!(has_userscript_header(src));
        let meta = parse_metadata(src, "Fallback");
        assert_eq!(meta.name, "GitHub Enhancer");
        assert_eq!(meta.run_at, UserscriptRunAt::DocumentStart);
        assert!(meta.no_frames);

        let script = InstalledUserscript {
            id: Uuid::new_v4(),
            space_id: None,
            enabled: true,
            metadata: meta,
            source: src.into(),
        };
        assert!(script.should_run_on("https://github.com/the-lino/LinoBrowser", true));
        assert!(!script.should_run_on("https://gist.github.com/foo", true));
        assert!(!script.should_run_on("https://github.com/the-lino/LinoBrowser", false));
        assert!(script.build_runtime_js("{}").contains("GM_addStyle"));
    }
}
