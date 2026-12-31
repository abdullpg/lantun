//! Where Lantun keeps things. The data folder holds what is the user's; whatever can be fetched or
//! built again stays on this machine, so it never roams and clearing it loses nothing.
//!
//! ```text
//! data/   db/  logs/  downloads/  covers/  plugins/  wallpaper/
//! local/  cache/{audio,stream,karaoke,player,updates,autoeq-index.md}  models/  runtime/  EBWebView/
//! ```
//!
//! Windows: data is under Roaming, local under Local. macOS and Linux have one folder for both.

use std::path::PathBuf;
use tauri::{AppHandle, Manager};

pub(crate) fn local(app: &AppHandle) -> PathBuf {
    app.path().app_local_data_dir().unwrap_or_else(|_| std::env::temp_dir())
}

pub(crate) fn cache(app: &AppHandle) -> PathBuf {
    local(app).join("cache")
}
