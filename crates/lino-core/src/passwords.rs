use anyhow::{anyhow, Result};
use chrono::{DateTime, Utc};
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use url::Url;
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SavedCredential {
    pub id: Uuid,
    pub space_id: Option<Uuid>,
    pub origin: String,
    pub host: String,
    pub username: String,
    pub password: String,
    pub notes: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// Encrypts secret bytes using Windows DPAPI (`CryptProtectData`) scoped to the current Windows user.
/// On non-Windows test hosts, applies a reversible local test envelope.
pub fn protect_secret(plaintext: &[u8]) -> Result<Vec<u8>> {
    #[cfg(windows)]
    {
        use std::ptr;
        use windows_sys::Win32::Security::Cryptography::{
            CryptProtectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
        };
        use windows_sys::Win32::System::Memory::LocalFree;

        let input = CRYPT_INTEGER_BLOB {
            cbData: plaintext.len() as u32,
            pbData: plaintext.as_ptr() as *mut u8,
        };
        let mut output = CRYPT_INTEGER_BLOB {
            cbData: 0,
            pbData: ptr::null_mut(),
        };
        let ok = unsafe {
            CryptProtectData(
                &input,
                ptr::null(),
                ptr::null(),
                ptr::null_mut(),
                ptr::null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut output,
            )
        };
        if ok == 0 || output.pbData.is_null() {
            return Err(anyhow!("Windows DPAPI CryptProtectData failed"));
        }
        let slice = unsafe { std::slice::from_raw_parts(output.pbData, output.cbData as usize) };
        let res = slice.to_vec();
        unsafe {
            LocalFree(output.pbData as _);
        }
        Ok(res)
    }
    #[cfg(not(windows))]
    {
        let mut out = b"LINO_TEST_ENC:".to_vec();
        out.extend(plaintext.iter().map(|b| b ^ 0x5A));
        Ok(out)
    }
}

pub fn unprotect_secret(ciphertext: &[u8]) -> Result<Vec<u8>> {
    #[cfg(windows)]
    {
        use std::ptr;
        use windows_sys::Win32::Security::Cryptography::{
            CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
        };
        use windows_sys::Win32::System::Memory::LocalFree;

        let input = CRYPT_INTEGER_BLOB {
            cbData: ciphertext.len() as u32,
            pbData: ciphertext.as_ptr() as *mut u8,
        };
        let mut output = CRYPT_INTEGER_BLOB {
            cbData: 0,
            pbData: ptr::null_mut(),
        };
        let ok = unsafe {
            CryptUnprotectData(
                &input,
                ptr::null_mut(),
                ptr::null(),
                ptr::null_mut(),
                ptr::null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut output,
            )
        };
        if ok == 0 || output.pbData.is_null() {
            return Err(anyhow!("Windows DPAPI CryptUnprotectData failed"));
        }
        let slice = unsafe { std::slice::from_raw_parts(output.pbData, output.cbData as usize) };
        let res = slice.to_vec();
        unsafe {
            LocalFree(output.pbData as _);
        }
        Ok(res)
    }
    #[cfg(not(windows))]
    {
        let body = ciphertext
            .strip_prefix(b"LINO_TEST_ENC:")
            .ok_or_else(|| anyhow!("Invalid test ciphertext envelope"))?;
        Ok(body.iter().map(|b| b ^ 0x5A).collect())
    }
}

/// RFC 4180 CSV parser/exporter compatible with Chrome, Edge, Safari, Bitwarden, and 1Password exports.
pub struct PasswordCsvCodec;

impl PasswordCsvCodec {
    fn parse_csv_rows(input: &str) -> Vec<Vec<String>> {
        let stripped = input.strip_prefix('\u{feff}').unwrap_or(input);
        let mut rows: Vec<Vec<String>> = Vec::new();
        let mut row: Vec<String> = Vec::new();
        let mut field = String::new();
        let mut in_quotes = false;
        let mut chars = stripped.chars().peekable();

        while let Some(c) = chars.next() {
            if in_quotes {
                if c == '"' {
                    if chars.peek() == Some(&'"') {
                        chars.next();
                        field.push('"');
                    } else {
                        in_quotes = false;
                    }
                } else {
                    field.push(c);
                }
            } else {
                match c {
                    '"' => in_quotes = true,
                    ',' => {
                        row.push(std::mem::take(&mut field));
                    }
                    '\r' => {
                        if chars.peek() == Some(&'\n') {
                            chars.next();
                        }
                        row.push(std::mem::take(&mut field));
                        if row.iter().any(|f| !f.trim().is_empty()) {
                            rows.push(std::mem::take(&mut row));
                        } else {
                            row.clear();
                        }
                    }
                    '\n' => {
                        row.push(std::mem::take(&mut field));
                        if row.iter().any(|f| !f.trim().is_empty()) {
                            rows.push(std::mem::take(&mut row));
                        } else {
                            row.clear();
                        }
                    }
                    _ => field.push(c),
                }
            }
        }
        if !field.is_empty() || !row.is_empty() {
            row.push(field);
            if row.iter().any(|f| !f.trim().is_empty()) {
                rows.push(row);
            }
        }
        rows
    }

    pub fn parse(csv_text: &str, space_id: Option<Uuid>) -> Result<Vec<SavedCredential>> {
        let rows = Self::parse_csv_rows(csv_text);
        if rows.len() < 2 {
            return Ok(Vec::new());
        }
        let header: Vec<String> = rows[0]
            .iter()
            .map(|h| h.trim().to_ascii_lowercase())
            .collect();

        let find_col = |names: &[&str]| -> Option<usize> {
            names
                .iter()
                .find_map(|name| header.iter().position(|h| h == name))
        };

        let url_idx = find_col(&["url", "login_uri", "origin", "website"]);
        let user_idx = find_col(&["username", "login_username", "user", "email"]);
        let pass_idx = find_col(&["password", "login_password", "pass"]);
        let note_idx = find_col(&["note", "notes"]);

        let (Some(u_col), Some(p_col)) = (url_idx, pass_idx) else {
            return Err(anyhow!("CSV must include url and password columns"));
        };

        let now = Utc::now();
        let mut creds = Vec::new();
        for r in rows.iter().skip(1) {
            let raw_url = r.get(u_col).map(|s| s.trim()).unwrap_or("");
            let password = r.get(p_col).cloned().unwrap_or_default();
            if raw_url.is_empty() || password.is_empty() {
                continue;
            }
            let normalized_url = if raw_url.contains("://") {
                raw_url.to_string()
            } else {
                format!("https://{raw_url}")
            };
            let host = Url::parse(&normalized_url)
                .ok()
                .and_then(|u| u.host_str().map(|h| h.to_ascii_lowercase()))
                .unwrap_or_else(|| raw_url.to_ascii_lowercase());
            let username = user_idx
                .and_then(|i| r.get(i))
                .map(|s| s.trim().to_string())
                .unwrap_or_default();
            let notes = note_idx
                .and_then(|i| r.get(i))
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty());

            creds.push(SavedCredential {
                id: Uuid::new_v4(),
                space_id,
                origin: normalized_url,
                host,
                username,
                password,
                notes,
                created_at: now,
                updated_at: now,
            });
        }
        Ok(creds)
    }

    pub fn export(creds: &[SavedCredential]) -> String {
        fn esc(s: &str) -> String {
            if s.contains([',', '"', '\n', '\r']) {
                format!("\"{}\"", s.replace('"', "\"\""))
            } else {
                s.to_string()
            }
        }
        let mut out = String::from("name,url,username,password,note\n");
        for c in creds {
            out.push_str(&format!(
                "{},{},{},{},{}\n",
                esc(&c.host),
                esc(&c.origin),
                esc(&c.username),
                esc(&c.password),
                esc(c.notes.as_deref().unwrap_or("")),
            ));
        }
        out
    }
}

pub struct PasswordVault {
    conn: Connection,
}

impl PasswordVault {
    pub fn init(conn: Connection) -> Result<Self> {
        conn.execute_batch(
            r#"
            CREATE TABLE IF NOT EXISTS passwords (
                id TEXT PRIMARY KEY,
                space_id TEXT,
                origin TEXT NOT NULL,
                host TEXT NOT NULL,
                username TEXT NOT NULL,
                password_blob BLOB NOT NULL,
                notes TEXT,
                created_at TEXT NOT NULL,
                updated_at TEXT NOT NULL
            );
            CREATE INDEX IF NOT EXISTS idx_passwords_host ON passwords(host, space_id);
            "#,
        )?;
        Ok(Self { conn })
    }

    pub fn save(&self, cred: &SavedCredential) -> Result<()> {
        let encrypted = protect_secret(cred.password.as_bytes())?;
        self.conn.execute(
            r#"
            INSERT INTO passwords (id, space_id, origin, host, username, password_blob, notes, created_at, updated_at)
            VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
            ON CONFLICT(id) DO UPDATE SET
                origin = excluded.origin,
                host = excluded.host,
                username = excluded.username,
                password_blob = excluded.password_blob,
                notes = excluded.notes,
                updated_at = excluded.updated_at
            "#,
            params![
                cred.id.to_string(),
                cred.space_id.map(|s| s.to_string()),
                cred.origin,
                cred.host.to_ascii_lowercase(),
                cred.username,
                encrypted,
                cred.notes,
                cred.created_at.to_rfc3339(),
                cred.updated_at.to_rfc3339(),
            ],
        )?;
        Ok(())
    }

    pub fn find_for_host(&self, host: &str, space_id: Option<Uuid>) -> Result<Vec<SavedCredential>> {
        let target = host.to_ascii_lowercase();
        let mut stmt = self.conn.prepare(
            "SELECT id, space_id, origin, host, username, password_blob, notes, created_at, updated_at
             FROM passwords WHERE host = ?1 AND (space_id IS NULL OR space_id = ?2)",
        )?;
        let sp = space_id.map(|s| s.to_string());
        let rows = stmt.query_map(params![target, sp], |row| {
            let id_s: String = row.get(0)?;
            let sp_s: Option<String> = row.get(1)?;
            let blob: Vec<u8> = row.get(5)?;
            let plain = unprotect_secret(&blob)
                .ok()
                .and_then(|b| String::from_utf8(b).ok())
                .unwrap_or_default();
            let created_s: String = row.get(7)?;
            let updated_s: String = row.get(8)?;
            Ok(SavedCredential {
                id: Uuid::parse_str(&id_s).unwrap_or_else(|_| Uuid::new_v4()),
                space_id: sp_s.and_then(|s| Uuid::parse_str(&s).ok()),
                origin: row.get(2)?,
                host: row.get(3)?,
                username: row.get(4)?,
                password: plain,
                notes: row.get(6)?,
                created_at: DateTime::parse_from_rfc3339(&created_s)
                    .map(|d| d.with_timezone(&Utc))
                    .unwrap_or_else(|_| Utc::now()),
                updated_at: DateTime::parse_from_rfc3339(&updated_s)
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
    fn dpapi_vault_roundtrip_and_csv_import_export() {
        let csv = "name,url,username,password,note\nGitHub,https://github.com/login,alice,\"p,a\"\"ss\",work key\n";
        let sp = Uuid::new_v4();
        let parsed = PasswordCsvCodec::parse(csv, Some(sp)).unwrap();
        assert_eq!(parsed.len(), 1);
        assert_eq!(parsed[0].host, "github.com");
        assert_eq!(parsed[0].password, "p,a\"ss");

        let vault = PasswordVault::init(Connection::open_in_memory().unwrap()).unwrap();
        vault.save(&parsed[0]).unwrap();

        let matches = vault.find_for_host("github.com", Some(sp)).unwrap();
        assert_eq!(matches.len(), 1);
        assert_eq!(matches[0].password, "p,a\"ss");

        let exported = PasswordCsvCodec::export(&matches);
        let reparsed = PasswordCsvCodec::parse(&exported, Some(sp)).unwrap();
        assert_eq!(reparsed[0].password, "p,a\"ss");
    }
}
