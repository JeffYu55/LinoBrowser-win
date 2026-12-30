use std::path::Path;

use anyhow::Result;
use chrono::{DateTime, Utc};
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::adblock::SpacePrivacySettings;
use crate::env::SpaceEnvironmentSettings;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum TabType {
    Normal,
    Pinned,
    Fav,
}

impl TabType {
    fn as_str(&self) -> &'static str {
        match self {
            Self::Normal => "normal",
            Self::Pinned => "pinned",
            Self::Fav => "fav",
        }
    }

    fn from_str(s: &str) -> Self {
        match s {
            "pinned" => Self::Pinned,
            "fav" => Self::Fav,
            _ => Self::Normal,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SpaceRecord {
    pub id: Uuid,
    pub name: String,
    pub emoji: String,
    pub is_ephemeral: bool,
    pub created_at: DateTime<Utc>,
    pub last_accessed_at: DateTime<Utc>,
    pub env_settings: SpaceEnvironmentSettings,
    pub privacy_settings: SpacePrivacySettings,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct TabRecord {
    pub id: Uuid,
    pub space_id: Uuid,
    pub url: String,
    pub saved_url: Option<String>,
    pub title: String,
    pub tab_type: TabType,
    pub sort_order: i64,
    pub folder_id: Option<Uuid>,
    pub is_frozen: bool,
    pub created_at: DateTime<Utc>,
    pub last_accessed_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct HistoryEntry {
    pub id: i64,
    pub space_id: Uuid,
    pub url: String,
    pub title: String,
    pub visit_count: i64,
    pub last_visited_at: DateTime<Utc>,
}

pub struct LinoDatabase {
    conn: Connection,
}

impl LinoDatabase {
    pub fn open(path: &Path) -> Result<Self> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let conn = Connection::open(path)?;
        let db = Self { conn };
        db.init_schema()?;
        Ok(db)
    }

    pub fn open_in_memory() -> Result<Self> {
        let conn = Connection::open_in_memory()?;
        let db = Self { conn };
        db.init_schema()?;
        Ok(db)
    }

    fn init_schema(&self) -> Result<()> {
        self.conn.execute_batch(
            r#"
            PRAGMA journal_mode = WAL;
            PRAGMA foreign_keys = ON;

            CREATE TABLE IF NOT EXISTS spaces (
                id TEXT PRIMARY KEY,
                name TEXT NOT NULL,
                emoji TEXT NOT NULL DEFAULT '🌐',
                is_ephemeral INTEGER NOT NULL DEFAULT 0,
                created_at TEXT NOT NULL,
                last_accessed_at TEXT NOT NULL,
                env_settings_json TEXT NOT NULL,
                privacy_settings_json TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS folders (
                id TEXT PRIMARY KEY,
                space_id TEXT NOT NULL REFERENCES spaces(id) ON DELETE CASCADE,
                name TEXT NOT NULL,
                is_collapsed INTEGER NOT NULL DEFAULT 0,
                sort_order INTEGER NOT NULL DEFAULT 0
            );

            CREATE TABLE IF NOT EXISTS tabs (
                id TEXT PRIMARY KEY,
                space_id TEXT NOT NULL REFERENCES spaces(id) ON DELETE CASCADE,
                url TEXT NOT NULL,
                saved_url TEXT,
                title TEXT NOT NULL,
                tab_type TEXT NOT NULL DEFAULT 'normal',
                sort_order INTEGER NOT NULL DEFAULT 0,
                folder_id TEXT REFERENCES folders(id) ON DELETE SET NULL,
                is_frozen INTEGER NOT NULL DEFAULT 0,
                created_at TEXT NOT NULL,
                last_accessed_at TEXT NOT NULL
            );

            CREATE INDEX IF NOT EXISTS idx_tabs_space_order ON tabs(space_id, tab_type, sort_order DESC);

            CREATE TABLE IF NOT EXISTS history (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                space_id TEXT NOT NULL REFERENCES spaces(id) ON DELETE CASCADE,
                url TEXT NOT NULL,
                title TEXT NOT NULL,
                visit_count INTEGER NOT NULL DEFAULT 1,
                last_visited_at TEXT NOT NULL,
                UNIQUE(space_id, url)
            );

            CREATE INDEX IF NOT EXISTS idx_history_space_visit ON history(space_id, last_visited_at DESC);

            CREATE TABLE IF NOT EXISTS settings (
                key TEXT PRIMARY KEY,
                value_json TEXT NOT NULL
            );
            "#,
        )?;
        Ok(())
    }

    pub fn upsert_space(&self, space: &SpaceRecord) -> Result<()> {
        self.conn.execute(
            r#"
            INSERT INTO spaces (id, name, emoji, is_ephemeral, created_at, last_accessed_at, env_settings_json, privacy_settings_json)
            VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
            ON CONFLICT(id) DO UPDATE SET
                name = excluded.name,
                emoji = excluded.emoji,
                is_ephemeral = excluded.is_ephemeral,
                last_accessed_at = excluded.last_accessed_at,
                env_settings_json = excluded.env_settings_json,
                privacy_settings_json = excluded.privacy_settings_json
            "#,
            params![
                space.id.to_string(),
                space.name,
                space.emoji,
                space.is_ephemeral as i32,
                space.created_at.to_rfc3339(),
                space.last_accessed_at.to_rfc3339(),
                serde_json::to_string(&space.env_settings)?,
                serde_json::to_string(&space.privacy_settings)?,
            ],
        )?;
        Ok(())
    }

    pub fn list_spaces(&self) -> Result<Vec<SpaceRecord>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, name, emoji, is_ephemeral, created_at, last_accessed_at, env_settings_json, privacy_settings_json
             FROM spaces ORDER BY created_at ASC",
        )?;
        let rows = stmt.query_map([], |row| {
            let id_str: String = row.get(0)?;
            let created_str: String = row.get(4)?;
            let accessed_str: String = row.get(5)?;
            let env_json: String = row.get(6)?;
            let priv_json: String = row.get(7)?;
            let id = Uuid::parse_str(&id_str).unwrap_or_else(|_| Uuid::new_v4());
            Ok(SpaceRecord {
                id,
                name: row.get(1)?,
                emoji: row.get(2)?,
                is_ephemeral: row.get::<_, i32>(3)? != 0,
                created_at: DateTime::parse_from_rfc3339(&created_str)
                    .map(|d| d.with_timezone(&Utc))
                    .unwrap_or_else(|_| Utc::now()),
                last_accessed_at: DateTime::parse_from_rfc3339(&accessed_str)
                    .map(|d| d.with_timezone(&Utc))
                    .unwrap_or_else(|_| Utc::now()),
                env_settings: serde_json::from_str(&env_json)
                    .unwrap_or_else(|_| SpaceEnvironmentSettings::default_for_space(id)),
                privacy_settings: serde_json::from_str(&priv_json).unwrap_or_default(),
            })
        })?;
        Ok(rows.filter_map(Result::ok).collect())
    }

    pub fn delete_space(&self, space_id: Uuid) -> Result<()> {
        self.conn
            .execute("DELETE FROM spaces WHERE id = ?1", params![space_id.to_string()])?;
        Ok(())
    }

    pub fn upsert_tab(&self, tab: &TabRecord) -> Result<()> {
        self.conn.execute(
            r#"
            INSERT INTO tabs (id, space_id, url, saved_url, title, tab_type, sort_order, folder_id, is_frozen, created_at, last_accessed_at)
            VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)
            ON CONFLICT(id) DO UPDATE SET
                url = excluded.url,
                saved_url = excluded.saved_url,
                title = excluded.title,
                tab_type = excluded.tab_type,
                sort_order = excluded.sort_order,
                folder_id = excluded.folder_id,
                is_frozen = excluded.is_frozen,
                last_accessed_at = excluded.last_accessed_at
            "#,
            params![
                tab.id.to_string(),
                tab.space_id.to_string(),
                tab.url,
                tab.saved_url,
                tab.title,
                tab.tab_type.as_str(),
                tab.sort_order,
                tab.folder_id.map(|f| f.to_string()),
                tab.is_frozen as i32,
                tab.created_at.to_rfc3339(),
                tab.last_accessed_at.to_rfc3339(),
            ],
        )?;
        Ok(())
    }

    pub fn list_tabs(&self, space_id: Uuid) -> Result<Vec<TabRecord>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, space_id, url, saved_url, title, tab_type, sort_order, folder_id, is_frozen, created_at, last_accessed_at
             FROM tabs WHERE space_id = ?1 ORDER BY sort_order DESC, created_at DESC",
        )?;
        let rows = stmt.query_map(params![space_id.to_string()], |row| {
            let id_str: String = row.get(0)?;
            let sp_str: String = row.get(1)?;
            let tab_type_str: String = row.get(5)?;
            let folder_opt: Option<String> = row.get(7)?;
            let created_str: String = row.get(9)?;
            let accessed_str: String = row.get(10)?;
            Ok(TabRecord {
                id: Uuid::parse_str(&id_str).unwrap_or_else(|_| Uuid::new_v4()),
                space_id: Uuid::parse_str(&sp_str).unwrap_or(space_id),
                url: row.get(2)?,
                saved_url: row.get(3)?,
                title: row.get(4)?,
                tab_type: TabType::from_str(&tab_type_str),
                sort_order: row.get(6)?,
                folder_id: folder_opt.and_then(|s| Uuid::parse_str(&s).ok()),
                is_frozen: row.get::<_, i32>(8)? != 0,
                created_at: DateTime::parse_from_rfc3339(&created_str)
                    .map(|d| d.with_timezone(&Utc))
                    .unwrap_or_else(|_| Utc::now()),
                last_accessed_at: DateTime::parse_from_rfc3339(&accessed_str)
                    .map(|d| d.with_timezone(&Utc))
                    .unwrap_or_else(|_| Utc::now()),
            })
        })?;
        Ok(rows.filter_map(Result::ok).collect())
    }

    pub fn record_history(&self, space_id: Uuid, url: &str, title: &str) -> Result<()> {
        let now = Utc::now().to_rfc3339();
        self.conn.execute(
            r#"
            INSERT INTO history (space_id, url, title, visit_count, last_visited_at)
            VALUES (?1, ?2, ?3, 1, ?4)
            ON CONFLICT(space_id, url) DO UPDATE SET
                title = excluded.title,
                visit_count = history.visit_count + 1,
                last_visited_at = excluded.last_visited_at
            "#,
            params![space_id.to_string(), url, title, now],
        )?;
        Ok(())
    }

    pub fn search_history(&self, space_id: Uuid, query: &str, limit: usize) -> Result<Vec<HistoryEntry>> {
        let pattern = format!("%{}%", query.trim());
        let mut stmt = self.conn.prepare(
            "SELECT id, space_id, url, title, visit_count, last_visited_at
             FROM history WHERE space_id = ?1 AND (url LIKE ?2 OR title LIKE ?2)
             ORDER BY visit_count DESC, last_visited_at DESC LIMIT ?3",
        )?;
        let rows = stmt.query_map(params![space_id.to_string(), pattern, limit as i64], |row| {
            let sp_str: String = row.get(1)?;
            let visited_str: String = row.get(5)?;
            Ok(HistoryEntry {
                id: row.get(0)?,
                space_id: Uuid::parse_str(&sp_str).unwrap_or(space_id),
                url: row.get(2)?,
                title: row.get(3)?,
                visit_count: row.get(4)?,
                last_visited_at: DateTime::parse_from_rfc3339(&visited_str)
                    .map(|d| d.with_timezone(&Utc))
                    .unwrap_or_else(|_| Utc::now()),
            })
        })?;
        Ok(rows.filter_map(Result::ok).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn space_and_tab_crud_and_cascade_delete() {
        let db = LinoDatabase::open_in_memory().unwrap();
        let space_id = Uuid::new_v4();
        let now = Utc::now();
        let space = SpaceRecord {
            id: space_id,
            name: "Work".into(),
            emoji: "💼".into(),
            is_ephemeral: false,
            created_at: now,
            last_accessed_at: now,
            env_settings: SpaceEnvironmentSettings::default_for_space(space_id),
            privacy_settings: SpacePrivacySettings::default(),
        };
        db.upsert_space(&space).unwrap();

        let tab = TabRecord {
            id: Uuid::new_v4(),
            space_id,
            url: "https://thelino.org".into(),
            saved_url: None,
            title: "Lino".into(),
            tab_type: TabType::Normal,
            sort_order: 1,
            folder_id: None,
            is_frozen: false,
            created_at: now,
            last_accessed_at: now,
        };
        db.upsert_tab(&tab).unwrap();
        assert_eq!(db.list_tabs(space_id).unwrap().len(), 1);

        db.record_history(space_id, "https://thelino.org", "Lino Browser").unwrap();
        assert_eq!(db.search_history(space_id, "Lino", 10).unwrap().len(), 1);

        db.delete_space(space_id).unwrap();
        assert!(db.list_spaces().unwrap().is_empty());
        assert!(db.list_tabs(space_id).unwrap().is_empty());
    }
}
