//! An update is downloaded to disk once, quietly, and installed when the user says so. The copy
//! survives closing the app, and the updater checks its signature before it is reused or run.

use std::fs;
use std::path::{Path, PathBuf};

use tauri::ipc::Channel;
use tauri::{AppHandle, Manager, ResourceId, Webview};
use tauri_plugin_updater::Update;

fn folder(app: &AppHandle) -> Result<PathBuf, String> {
    Ok(app.path().app_cache_dir().map_err(|e| e.to_string())?.join("updates"))
}

fn package(folder: &Path, version: &str) -> PathBuf {
    folder.join(format!("{version}.bin"))
}

/// Keep only this package, renamed into place so a half-written one is never picked up.
fn keep(folder: &Path, version: &str, bytes: &[u8]) -> std::io::Result<()> {
    let _ = fs::remove_dir_all(folder);
    fs::create_dir_all(folder)?;
    let part = folder.join("package.part");
    fs::write(&part, bytes)?;
    fs::rename(part, package(folder, version))
}

/// The package of the version now running has done its job.
pub(crate) fn drop_installed_update(app: &AppHandle) {
    if let Ok(folder) = folder(app) {
        let _ = fs::remove_file(package(&folder, &app.package_info().version.to_string()));
    }
}

/// Download the update to disk. A copy already there that still matches its signature is reused.
#[tauri::command]
pub async fn stage_update(
    webview: Webview,
    rid: ResourceId,
    progress: Channel<u8>,
) -> Result<(), String> {
    let update = webview.resources_table().get::<Update>(rid).map_err(|e| e.to_string())?;
    let folder = folder(webview.app_handle())?;
    let have = fs::read(package(&folder, &update.version));
    if have.is_ok_and(|bytes| update.verify(&bytes).is_ok()) {
        return Ok(());
    }
    let (mut got, mut said) = (0u64, 0u64);
    let bytes = update
        .download(
            |chunk, total| {
                got += chunk as u64;
                let percent = total.filter(|t| *t > 0).map_or(0, |t| (got * 100 / t).min(100));
                if percent > said {
                    said = percent;
                    let _ = progress.send(percent as u8);
                }
            },
            || {},
        )
        .await
        .map_err(|e| e.to_string())?;
    keep(&folder, &update.version, &bytes).map_err(|e| e.to_string())
}

/// Run the staged package. `install` checks the signature again before anything starts, and on
/// Windows it ends this process.
#[tauri::command]
pub async fn install_update(webview: Webview, rid: ResourceId) -> Result<(), String> {
    let update = webview.resources_table().get::<Update>(rid).map_err(|e| e.to_string())?;
    let folder = folder(webview.app_handle())?;
    let bytes = fs::read(package(&folder, &update.version)).map_err(|e| e.to_string())?;
    update.install(bytes).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_newest_package_is_kept_and_it_is_whole() {
        let root = tempfile::tempdir().unwrap();
        let updates = root.path().join("updates");
        keep(&updates, "2.101.80000", b"old").unwrap();
        keep(&updates, "2.201.80000", b"new").unwrap();
        assert_eq!(fs::read(package(&updates, "2.201.80000")).unwrap(), b"new");
        assert_eq!(fs::read_dir(&updates).unwrap().count(), 1);
    }
}
