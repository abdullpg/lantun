//! Lantun's profile used to live under Limusic's id. The first start under its own id copies it over.
//! The old folder is left as it was, so an older build (or Limusic itself) still finds everything.

use std::path::{Path, PathBuf};
use std::{fs, io};

pub(crate) const OLD_ID: &str = "com.limusic.desktop";
pub(crate) const NEW_ID: &str = "com.lantun.desktop";

/// The profile folders that still need copying, as (old, new).
pub(crate) fn pending() -> Vec<(PathBuf, PathBuf)> {
    let mut roots: Vec<PathBuf> =
        [dirs::data_dir(), dirs::data_local_dir(), dirs::config_dir(), dirs::cache_dir()]
            .into_iter()
            .flatten()
            .collect();
    // where the macOS webview keeps the page's own preferences
    #[cfg(target_os = "macos")]
    roots.extend(dirs::home_dir().map(|h| h.join("Library/WebKit")));
    roots.sort();
    roots.dedup();
    roots
        .iter()
        .map(|r| (r.join(OLD_ID), r.join(NEW_ID)))
        .filter(|(old, new)| old.is_dir() && !new.exists())
        .collect()
}

fn copy_tree(from: &Path, to: &Path) -> io::Result<()> {
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let name = entry.file_name();
        let text = name.to_string_lossy();
        // the database is copied through SQLite, and old logs stay with the old app
        if text.starts_with("limusic.sqlite") || text.starts_with("limusic.log") {
            continue;
        }
        let kind = entry.file_type()?;
        if kind.is_dir() {
            copy_tree(&entry.path(), &to.join(&name))?;
        } else if kind.is_file() {
            fs::copy(entry.path(), to.join(&name))?;
        }
    }
    Ok(())
}

/// A consistent snapshot (even with a write-ahead log beside it), with the file paths it holds
/// pointed at the new folder.
fn copy_database(from: &Path, to: &Path) -> rusqlite::Result<()> {
    use rusqlite::{Connection, OpenFlags};
    Connection::open_with_flags(from, OpenFlags::SQLITE_OPEN_READ_WRITE)?
        .execute("VACUUM INTO ?1", [to.to_string_lossy()])?;
    repoint(&Connection::open(to)?, OLD_ID, NEW_ID)
}

/// Replace `from` with `to` in every text the database holds, including paths stored inside JSON,
/// where each Windows backslash is doubled.
fn repoint(db: &rusqlite::Connection, from: &str, to: &str) -> rusqlite::Result<()> {
    let columns = db
        .prepare(
            "SELECT m.name, p.name FROM sqlite_master m, pragma_table_info(m.name) p
             WHERE m.type = 'table' AND m.name NOT LIKE 'sqlite_%'",
        )?
        .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let all = db.unchecked_transaction()?;
    let quoted = |path: &str| path.replace('\\', "\\\\");
    for (table, column) in columns {
        for (from, to) in [(from.to_owned(), to.to_owned()), (quoted(from), quoted(to))] {
            all.execute(
                &format!(
                    "UPDATE \"{table}\" SET \"{column}\" = replace(\"{column}\", ?1, ?2)
                     WHERE typeof(\"{column}\") = 'text' AND instr(\"{column}\", ?1) > 0"
                ),
                [from, to],
            )?;
        }
    }
    all.commit()
}

/// All or nothing: built beside the new folder and renamed into place at the end.
pub(crate) fn copy_profile(old: &Path, new: &Path) -> io::Result<()> {
    let mut name = new.file_name().unwrap_or_default().to_os_string();
    name.push(".moving");
    let staging = new.with_file_name(name);
    let _ = fs::remove_dir_all(&staging); // only ever our own leftover
    let done = copy_tree(old, &staging).and_then(|()| {
        let database = old.join("limusic.sqlite");
        if database.exists() {
            fs::create_dir_all(staging.join("db"))?;
            copy_database(&database, &staging.join("db").join("lantun.sqlite"))
                .map_err(io::Error::other)?;
        }
        fs::rename(&staging, new)
    });
    if done.is_err() {
        let _ = fs::remove_dir_all(&staging);
    }
    done
}

/// Move what can be rebuilt out of the copied data folder into its place in the local one
/// (`paths.rs`). Renames only, so it is instant, and whatever fails is tried again next start.
pub(crate) fn tidy(data: &Path, local: &Path) {
    let cache = local.join("cache");
    let (kept, moved) = (data.join("audio-longcache"), cache.join("audio"));
    let database = data.join("db").join("lantun.sqlite");
    // The rows first: if the move then fails, the next start finds the folder still to be moved.
    // Done once, marked by a file; it also repairs a profile 3.101.724 moved while leaving the
    // paths inside JSON behind.
    let done = data.join("db").join(".cache-paths");
    let mut rows = true;
    if database.exists() && !done.exists() && kept.is_dir() != moved.exists() {
        rows = rusqlite::Connection::open(&database)
            .and_then(|db| repoint(&db, &kept.to_string_lossy(), &moved.to_string_lossy()))
            .map_err(|e| eprintln!("repointing the audio cache failed: {e}"))
            .is_ok();
        if rows {
            let _ = fs::write(&done, "");
        }
    }
    for (from, to) in [
        (kept, moved),
        (data.join("karaoke-cache"), cache.join("karaoke")),
        (data.join("cipher_cache"), cache.join("player")),
        (data.join("models"), local.join("models")),
        (data.join("runtime"), local.join("runtime")),
        (local.join("autoeq-index.md"), cache.join("autoeq-index.md")),
        (local.join("updates"), cache.join("updates")),
        // `account_crypto` looks for its fallback key beside the database.
        (data.join(".account_key"), data.join("db").join(".account_key")),
    ] {
        if !from.exists() || to.exists() || (!rows && from.ends_with("audio-longcache")) {
            continue;
        }
        // shortcut: a rename cannot cross drives (a redirected Roaming folder); the old cache then
        // just stays where it is and a new one fills up. Copy across if that is ever reported.
        let parent = to.parent().map_or(Ok(()), fs::create_dir_all);
        if let Err(e) = parent.and_then(|()| fs::rename(&from, &to)) {
            eprintln!("moving {} failed: {e}", from.display());
        }
    }
    let _ = fs::remove_dir_all(data.join("audio-cache")); // mpv's buffer, only ever throwaway
}

/// Copy what still needs copying, before anything opens the profile. `false`: stop here, so the app
/// never starts on an empty library while the real one sits next door.
pub(crate) fn move_profile() -> bool {
    let done = copy_pending();
    if done {
        if let (Some(data), Some(local)) = (dirs::data_dir(), dirs::data_local_dir()) {
            tidy(&data.join(NEW_ID), &local.join(NEW_ID));
        }
    }
    done
}

fn copy_pending() -> bool {
    let todo = pending();
    if todo.is_empty() {
        return true;
    }
    let job = move || {
        todo.iter().all(|(old, new)| {
            copy_profile(old, new)
                .map_err(|e| eprintln!("copying {} failed: {e}", old.display()))
                .is_ok()
        })
    };
    #[cfg(windows)]
    return nowebview::show(nowebview::Screen::Move(Box::new(job)), None, false, || true);
    #[cfg(not(windows))]
    job()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_profile_is_copied_with_its_paths_and_the_old_one_stays() {
        let root = tempfile::tempdir().unwrap();
        let (old, new) = (root.path().join(OLD_ID), root.path().join(NEW_ID));
        fs::create_dir_all(old.join("downloads")).unwrap();
        fs::write(old.join("downloads").join("a.webm"), "song").unwrap();
        fs::write(old.join("limusic.log"), "old log").unwrap();
        let db = rusqlite::Connection::open(old.join("limusic.sqlite")).unwrap();
        db.pragma_update(None, "journal_mode", "WAL").unwrap();
        db.execute_batch("CREATE TABLE downloads (file_path TEXT, size INTEGER)").unwrap();
        let path = old.join("downloads").join("a.webm").display().to_string();
        db.execute("INSERT INTO downloads VALUES (?1, 4)", [&path]).unwrap();

        // the old app is still holding its database open
        copy_profile(&old, &new).unwrap();

        let copy = rusqlite::Connection::open(new.join("db").join("lantun.sqlite")).unwrap();
        let moved: String =
            copy.query_row("SELECT file_path FROM downloads", [], |r| r.get(0)).unwrap();
        assert_eq!(moved, path.replace(OLD_ID, NEW_ID));
        assert_eq!(fs::read_to_string(&moved).unwrap(), "song");
        assert!(!new.join("limusic.sqlite").exists() && !new.join("limusic.log").exists());
        let kept: String =
            db.query_row("SELECT file_path FROM downloads", [], |r| r.get(0)).unwrap();
        assert_eq!(kept, path, "the old library is not rewritten");
        assert_eq!(fs::read_to_string(old.join("downloads").join("a.webm")).unwrap(), "song");
        assert!(!root.path().join(format!("{NEW_ID}.moving")).exists());
    }

    #[test]
    fn a_profile_already_moved_gets_the_paths_inside_its_json_repaired() {
        let root = tempfile::tempdir().unwrap();
        let (data, local) = (root.path().join("data"), root.path().join("local"));
        let moved = local.join("cache").join("audio");
        fs::create_dir_all(&moved).unwrap();
        fs::create_dir_all(data.join("db")).unwrap();
        let old = data.join("audio-longcache").join("a.jpg");
        let database = data.join("db").join("lantun.sqlite");
        let db = rusqlite::Connection::open(&database).unwrap();
        db.execute_batch("CREATE TABLE listen_songs (song_json TEXT)").unwrap();
        let json = serde_json::json!({ "thumbnail": old }).to_string();
        db.execute("INSERT INTO listen_songs VALUES (?1)", [&json]).unwrap();
        drop(db);

        tidy(&data, &local);

        let db = rusqlite::Connection::open(&database).unwrap();
        let json: String =
            db.query_row("SELECT song_json FROM listen_songs", [], |r| r.get(0)).unwrap();
        let song: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(Path::new(song["thumbnail"].as_str().unwrap()), moved.join("a.jpg"));
    }

    #[test]
    fn the_caches_leave_the_data_folder_and_their_rows_follow() {
        let root = tempfile::tempdir().unwrap();
        let (data, local) = (root.path().join("data"), root.path().join("local"));
        let song = data.join("audio-longcache").join("a.webm");
        for dir in ["audio-longcache", "audio-cache", "models", "db", "downloads"] {
            fs::create_dir_all(data.join(dir)).unwrap();
        }
        fs::write(&song, "song").unwrap();
        fs::write(data.join("models").join("m.onnx"), "model").unwrap();
        fs::write(data.join(".account_key"), "key").unwrap();
        let database = data.join("db").join("lantun.sqlite");
        let db = rusqlite::Connection::open(&database).unwrap();
        db.execute_batch("CREATE TABLE audio_cache (file_path TEXT)").unwrap();
        db.execute("INSERT INTO audio_cache VALUES (?1)", [song.to_string_lossy()]).unwrap();
        drop(db);

        tidy(&data, &local);
        tidy(&data, &local); // the next start changes nothing

        let db = rusqlite::Connection::open(&database).unwrap();
        let path: String =
            db.query_row("SELECT file_path FROM audio_cache", [], |r| r.get(0)).unwrap();
        assert_eq!(Path::new(&path), local.join("cache").join("audio").join("a.webm"));
        assert_eq!(fs::read_to_string(path).unwrap(), "song");
        assert!(local.join("models").join("m.onnx").is_file());
        assert!(
            data.join("db").join(".account_key").is_file(),
            "the key stays beside the database"
        );
        assert!(data.join("downloads").is_dir());
        for gone in ["audio-longcache", "audio-cache", "models"] {
            assert!(!data.join(gone).exists(), "{gone}");
        }
    }
}
