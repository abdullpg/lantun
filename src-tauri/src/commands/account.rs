//! Signing in and out, and switching accounts.

use super::*;

// --- auth (context/15) ---------------------------------------------------------------------

#[tauri::command]
pub async fn get_account(
    app: tauri::AppHandle,
    state: St<'_>,
) -> Result<serde_json::Value, String> {
    let mut account = state.account_snapshot();
    // The photo is a web address, which offline reads as signed out. Keep a copy beside the covers
    // and name it in a field of its own, so the local path never travels anywhere else.
    let url = account["thumbnail"].as_str().map(str::to_owned);
    if let (Some(url), Ok(dir)) = (url, app.path().app_data_dir().map(|d| d.join("covers"))) {
        use sha2::Digest;
        let name = format!("account-{:x}", sha2::Sha256::digest(url.as_bytes()));
        let file = dir.join(format!("{name}.jpg"));
        if file.is_file() {
            account["localThumbnail"] = file.to_string_lossy().into_owned().into();
        } else if state.db.get_setting("offline_mode").as_deref() != Some("true") {
            let _ = std::fs::create_dir_all(&dir);
            tauri::async_runtime::spawn(async move {
                if let Err(e) = crate::download::fetch_thumbnail(&name, &url, &dir).await {
                    tracing::debug!(error = %e, "account photo not saved for offline use");
                }
            });
        }
    }
    Ok(account)
}

#[tauri::command]
pub async fn get_account_identities(state: St<'_>) -> Result<Vec<serde_json::Value>, String> {
    state.account_identities().await
}

#[tauri::command]
pub async fn switch_account(
    state: St<'_>,
    selection_key: String,
) -> Result<serde_json::Value, String> {
    state.switch_account(&selection_key).await
}

#[tauri::command]
pub async fn sign_out(state: St<'_>) -> Result<(), String> {
    let state = state.inner().clone();
    state.sign_out().await;
    Ok(())
}

// --- saved Google accounts (multi-account, context/15) ---------------------------------------

/// Saved Google accounts for the account menu. Display fields only — cookies, delegated ids and
/// visitorData never cross the Tauri boundary.
#[tauri::command]
pub async fn get_google_accounts(state: St<'_>) -> Result<Vec<serde_json::Value>, String> {
    Ok(state.google_accounts())
}

/// Activate a saved Google account without a Google re-login. Fails if the stored cookie no
/// longer authenticates, in which case the caller should re-sign-in with that account.
#[tauri::command]
pub async fn switch_google_account(state: St<'_>, id: String) -> Result<serde_json::Value, String> {
    state.switch_google_account(&id).await
}

/// Delete a saved account. Removing the active one signs out; the others stay listed.
#[tauri::command]
pub async fn remove_google_account(state: St<'_>, id: String) -> Result<(), String> {
    state.remove_google_account(&id).await;
    Ok(())
}

/// Open the in-app Google sign-in webview (context/15 Path A). Completes asynchronously; the UI
/// hears back via `auth-changed` (success) or `login-error`. With `add_account`, the webview
/// opens Google's AddSession screen so a second account can be added even when the webview
/// already holds a Google session.
#[tauri::command]
pub async fn login_webview(state: St<'_>, add_account: Option<bool>) -> Result<(), String> {
    let state = state.inner().clone();
    let app = state.app.clone();
    crate::session::open_login(app, state, add_account.unwrap_or(false));
    Ok(())
}

// --- write actions (context/01 ✎, context/15) ----------------------------------------------

pub(super) fn require_login(state: &Arc<AppState>) -> Result<&innertube::YouTubeClient, String> {
    if !state.it.is_logged_in() {
        return Err("Sign in first to use this.".into());
    }
    metadata_client(state)
}
