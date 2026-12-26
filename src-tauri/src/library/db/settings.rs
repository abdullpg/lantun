//! The key/value `settings` table, with encryption for the protected ones.

use super::*;

impl Db {
    // --- settings ---------------------------------------------------------------------------

    pub(super) const PROTECTED_SETTINGS: [&'static str; 9] = [
        "session_cookie",
        "visitor_data",
        "data_sync_id",
        "selected_identity_json",
        "listenbrainz_token",
        "lastfm_session_key",
        "limusic_token",
        "potoken_session",
        "groq_api_key",
    ];

    pub(super) fn protected_setting(key: &str) -> bool {
        Self::PROTECTED_SETTINGS.contains(&key)
    }

    pub(crate) fn encode_setting(key: &str, value: &str) -> String {
        if Self::protected_setting(key) {
            crate::account_crypto::encrypt(value)
        } else {
            value.to_owned()
        }
    }

    pub(crate) fn decode_setting(key: &str, value: String) -> Option<String> {
        if Self::protected_setting(key) {
            crate::account_crypto::decrypt(&value)
        } else {
            Some(value)
        }
    }

    pub fn get_setting(&self, key: &str) -> Option<String> {
        self.try_get_setting(key).ok().flatten()
    }

    pub fn set_setting(&self, key: &str, value: &str) {
        let _ = self.try_set_setting(key, value);
    }

    pub fn try_get_setting(&self, key: &str) -> rusqlite::Result<Option<String>> {
        let conn = self.0.lock().unwrap();
        Ok(conn
            .query_row("SELECT value FROM settings WHERE key = ?1", [key], |r| r.get(0))
            .optional()?
            .and_then(|value| Self::decode_setting(key, value)))
    }

    pub fn try_set_setting(&self, key: &str, value: &str) -> rusqlite::Result<()> {
        let conn = self.0.lock().unwrap();
        conn.execute(
            "INSERT INTO settings(key, value) VALUES(?1, ?2)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            [key, &Self::encode_setting(key, value)],
        )?;
        Ok(())
    }

    /// Every setting whose key starts with `prefix`, as `(key, value)`.
    pub fn settings_with_prefix(&self, prefix: &str) -> Vec<(String, String)> {
        let conn = self.0.lock().unwrap();
        let Ok(mut stmt) =
            conn.prepare("SELECT key, value FROM settings WHERE substr(key, 1, length(?1)) = ?1")
        else {
            return Vec::new();
        };
        stmt.query_map([prefix], |r| Ok((r.get(0)?, r.get(1)?)))
            .map(|rows| rows.flatten().collect())
            .unwrap_or_default()
    }

    pub fn delete_setting(&self, key: &str) {
        let conn = self.0.lock().unwrap();
        let _ = conn.execute("DELETE FROM settings WHERE key = ?1", [key]);
    }

    pub fn all_settings(&self) -> Vec<(String, String)> {
        let conn = self.0.lock().unwrap();
        let mut out = Vec::new();
        if let Ok(mut stmt) = conn.prepare("SELECT key, value FROM settings") {
            if let Ok(rows) = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?))) {
                out.extend(rows.flatten());
            }
        }
        out
    }
}
