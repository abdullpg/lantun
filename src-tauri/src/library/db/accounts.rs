//! Sign-in state and saved accounts.

use super::*;

impl Db {
    /// Persist the canonical selected identity and its two legacy projections atomically. Older
    /// releases still read `data_sync_id` / `account_json`; keeping all three in one transaction
    /// prevents a restart from pairing one channel's request delegation with another's display.
    pub fn set_auth_identity(
        &self,
        session_cookie: &str,
        selected_json: &str,
        data_sync_id: Option<&str>,
        account_json: &str,
    ) -> rusqlite::Result<()> {
        let mut conn = self.0.lock().unwrap();
        let tx = conn.transaction()?;
        tx.execute(
            "INSERT INTO settings(key, value) VALUES('session_cookie', ?1)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            [Self::encode_setting("session_cookie", session_cookie)],
        )?;
        tx.execute(
            "INSERT INTO settings(key, value) VALUES('selected_identity_json', ?1)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            [Self::encode_setting("selected_identity_json", selected_json)],
        )?;
        if let Some(id) = data_sync_id {
            tx.execute(
                "INSERT INTO settings(key, value) VALUES('data_sync_id', ?1)
                 ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                [Self::encode_setting("data_sync_id", id)],
            )?;
        } else {
            tx.execute("DELETE FROM settings WHERE key = 'data_sync_id'", [])?;
        }
        tx.execute(
            "INSERT INTO settings(key, value) VALUES('account_json', ?1)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            [account_json],
        )?;
        tx.execute("DELETE FROM settings WHERE key = 'account_selection_pending'", [])?;
        tx.commit()
    }

    /// Persist an authenticated cookie while deliberately leaving the account unfinished. Keeping
    /// the marker and removal of stale identity projections in the same transaction means a crash
    /// during the required picker cannot restart into YouTube's default channel silently.
    pub fn set_pending_auth_selection(
        &self,
        session_cookie: &str,
        account_id: Option<&str>,
    ) -> rusqlite::Result<()> {
        let mut conn = self.0.lock().unwrap();
        let tx = conn.transaction()?;
        tx.execute(
            "INSERT INTO settings(key, value) VALUES('session_cookie', ?1)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            [Self::encode_setting("session_cookie", session_cookie)],
        )?;
        for key in ["selected_identity_json", "data_sync_id", "account_json"] {
            tx.execute("DELETE FROM settings WHERE key = ?1", [key])?;
        }
        tx.execute(
            "INSERT INTO settings(key, value) VALUES('account_selection_pending', 'true')
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            [],
        )?;
        if let Some(id) = account_id {
            tx.execute(
                "INSERT INTO settings(key, value) VALUES('active_account', ?1)
                 ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                [id],
            )?;
        }
        tx.commit()
    }

    /// Name the Google account on the selected identity, for one saved before it carried the id.
    /// The setting is stored encrypted, so it goes through `get_setting` and back.
    pub fn set_google_id(&self, google_id: &str) {
        let Some(mut identity) = self
            .get_setting("selected_identity_json")
            .and_then(|json| serde_json::from_str::<serde_json::Value>(&json).ok())
            .filter(|v| v.is_object())
        else {
            return;
        };
        identity["google_id"] = google_id.into();
        self.set_setting("selected_identity_json", &identity.to_string());
    }

    pub fn clear_auth_identity(&self) -> rusqlite::Result<()> {
        let mut conn = self.0.lock().unwrap();
        let tx = conn.transaction()?;
        for key in
            ["selected_identity_json", "data_sync_id", "account_json", "account_selection_pending"]
        {
            tx.execute("DELETE FROM settings WHERE key = ?1", [key])?;
        }
        tx.commit()
    }

    // --- saved Google accounts (multi-account) ------------------------------------------------

    /// Insert or refresh a saved account. `added_at` is deliberately not updated on conflict: a
    /// re-login refreshes the cookie and identity, not the account's place in the list order.
    ///
    /// The id follows the SAPISID, which Google mints anew on every fresh sign-in, so signing back
    /// into an expired account arrives under a new id (#801). Any other row with the same email is
    /// that account's dead session: it is replaced, and its place in the list is kept.
    ///
    /// YouTube leaves the email out for some accounts (#1062), so rows of the same Google account
    /// count too, by the `google_id` their identity carries. That column is encrypted, so the match
    /// happens here rather than in SQL. A brand channel's id is never the proof: two Google
    /// accounts can manage the same one.
    pub fn upsert_account(&self, account: &StoredAccount) -> rusqlite::Result<()> {
        let field = |json: Option<&str>, key: &str| {
            serde_json::from_str::<serde_json::Value>(json?)
                .ok()?
                .get(key)?
                .as_str()
                .filter(|value| !value.is_empty())
                .map(str::to_owned)
        };
        let email = field(account.account_json.as_deref(), "email").map(|e| e.to_lowercase());
        let google_id = field(account.selected_identity_json.as_deref(), "google_id");
        let dead: Vec<(String, i64)> = self
            .list_accounts()
            .into_iter()
            .filter(|row| row.id != account.id)
            .filter(|row| {
                let same_email = email.is_some()
                    && field(row.account_json.as_deref(), "email").map(|e| e.to_lowercase())
                        == email;
                // a row saved before ids were kept: on an own channel `data_sync_id` is the account
                let same_google = google_id.is_some()
                    && (field(row.selected_identity_json.as_deref(), "google_id") == google_id
                        || row.data_sync_id == google_id);
                same_email || same_google
            })
            .map(|row| (row.id, row.added_at))
            .collect();
        let mut conn = self.0.lock().unwrap();
        let tx = conn.transaction()?;
        let mut added_at = account.added_at;
        if let Some(older) = dead.iter().map(|(_, at)| *at).min() {
            added_at = added_at.min(older);
            for (id, _) in &dead {
                tx.execute("DELETE FROM accounts WHERE id = ?1", [id])?;
            }
            // The surviving row may predate the stale one (an earlier upsert), so move it up.
            tx.execute(
                "UPDATE accounts SET added_at = MIN(added_at, ?2) WHERE id = ?1",
                rusqlite::params![account.id, older],
            )?;
        }
        tx.execute(
            "INSERT INTO accounts(id, session_cookie, data_sync_id, selected_identity_json, \
             account_json, visitor_data, added_at) \
             VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7) \
             ON CONFLICT(id) DO UPDATE SET \
                session_cookie = excluded.session_cookie, \
                data_sync_id = excluded.data_sync_id, \
                selected_identity_json = excluded.selected_identity_json, \
                account_json = excluded.account_json, \
                visitor_data = excluded.visitor_data",
            rusqlite::params![
                account.id,
                crate::account_crypto::encrypt(&account.session_cookie),
                account.data_sync_id.as_deref().map(crate::account_crypto::encrypt),
                account.selected_identity_json.as_deref().map(crate::account_crypto::encrypt),
                account.account_json,
                account.visitor_data.as_deref().map(crate::account_crypto::encrypt),
                added_at
            ],
        )?;
        tx.commit()
    }

    /// Saved accounts, oldest first. No raw auth material leaves this function's callers except
    /// back into the transport; the UI only ever sees display fields plus the opaque id.
    pub fn list_accounts(&self) -> Vec<StoredAccount> {
        let conn = self.0.lock().unwrap();
        let mut out = Vec::new();
        if let Ok(mut stmt) = conn.prepare(
            "SELECT id, session_cookie, data_sync_id, selected_identity_json, account_json, \
             visitor_data, added_at FROM accounts ORDER BY added_at, id",
        ) {
            if let Ok(rows) = stmt.query_map([], |r| {
                Ok(StoredAccount {
                    id: r.get(0)?,
                    session_cookie: crate::account_crypto::decrypt(&r.get::<_, String>(1)?)
                        .unwrap_or_default(),
                    data_sync_id: r
                        .get::<_, Option<String>>(2)?
                        .and_then(|v| crate::account_crypto::decrypt(&v)),
                    selected_identity_json: r
                        .get::<_, Option<String>>(3)?
                        .and_then(|v| crate::account_crypto::decrypt(&v)),
                    account_json: r.get(4)?,
                    visitor_data: r
                        .get::<_, Option<String>>(5)?
                        .and_then(|v| crate::account_crypto::decrypt(&v)),
                    added_at: r.get(6)?,
                })
            }) {
                out.extend(rows.flatten());
            }
        }
        out
    }

    /// One saved account by id, or `None` when it isn't saved.
    pub fn get_account(&self, id: &str) -> Option<StoredAccount> {
        let conn = self.0.lock().unwrap();
        conn.query_row(
            "SELECT id, session_cookie, data_sync_id, selected_identity_json, account_json, \
             visitor_data, added_at FROM accounts WHERE id = ?1",
            [id],
            |r| {
                Ok(StoredAccount {
                    id: r.get(0)?,
                    session_cookie: crate::account_crypto::decrypt(&r.get::<_, String>(1)?)
                        .unwrap_or_default(),
                    data_sync_id: r
                        .get::<_, Option<String>>(2)?
                        .and_then(|v| crate::account_crypto::decrypt(&v)),
                    selected_identity_json: r
                        .get::<_, Option<String>>(3)?
                        .and_then(|v| crate::account_crypto::decrypt(&v)),
                    account_json: r.get(4)?,
                    visitor_data: r
                        .get::<_, Option<String>>(5)?
                        .and_then(|v| crate::account_crypto::decrypt(&v)),
                    added_at: r.get(6)?,
                })
            },
        )
        .ok()
    }

    /// Write a rotated cookie jar into one account's row, leaving its identity fields alone.
    /// Nothing happens when the row is gone (the account was removed while a request was in
    /// flight), which is what should happen.
    pub fn update_account_cookie(&self, id: &str, session_cookie: &str) {
        let conn = self.0.lock().unwrap();
        let _ = conn.execute(
            "UPDATE accounts SET session_cookie = ?1 WHERE id = ?2",
            [crate::account_crypto::encrypt(session_cookie), id.to_owned()],
        );
    }

    /// Delete a saved account row. Whether removing it signs the app out is the caller's decision
    /// (see `AppState::remove_google_account`), not this row's.
    pub fn remove_account(&self, id: &str) {
        let conn = self.0.lock().unwrap();
        let _ = conn.execute("DELETE FROM accounts WHERE id = ?1", [id]);
    }

    /// Write a saved account's fields into the active-account `settings` projections and flip the
    /// `active_account` pointer, atomically (used when switching to a saved account), so a crash
    /// mid-switch can't restart into projections for one account and a pointer for another.
    /// Clears `account_selection_pending`: a completed account needs no channel pick.
    pub fn restore_account(&self, account: &StoredAccount) -> rusqlite::Result<()> {
        let mut conn = self.0.lock().unwrap();
        let tx = conn.transaction()?;
        tx.execute(
            "INSERT INTO settings(key, value) VALUES('session_cookie', ?1)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            [Self::encode_setting("session_cookie", &account.session_cookie)],
        )?;
        for (key, value) in [
            ("data_sync_id", account.data_sync_id.as_deref()),
            ("selected_identity_json", account.selected_identity_json.as_deref()),
            ("account_json", account.account_json.as_deref()),
            ("visitor_data", account.visitor_data.as_deref()),
        ] {
            match value {
                Some(value) => {
                    tx.execute(
                        "INSERT INTO settings(key, value) VALUES(?1, ?2)
                         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                        [key, &Self::encode_setting(key, value)],
                    )?;
                }
                None => {
                    tx.execute("DELETE FROM settings WHERE key = ?1", [key])?;
                }
            }
        }
        tx.execute(
            "INSERT INTO settings(key, value) VALUES('active_account', ?1)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            [&account.id],
        )?;
        tx.execute("DELETE FROM settings WHERE key = 'account_selection_pending'", [])?;
        tx.commit()
    }
}
