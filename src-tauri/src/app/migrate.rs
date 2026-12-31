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
    let copy = Connection::open(to)?;
    let columns = copy
        .prepare(
            "SELECT m.name, p.name FROM sqlite_master m, pragma_table_info(m.name) p
             WHERE m.type = 'table' AND m.name NOT LIKE 'sqlite_%'",
        )?
        .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let all = copy.unchecked_transaction()?;
    for (table, column) in columns {
        all.execute(
            &format!(
                "UPDATE \"{table}\" SET \"{column}\" = replace(\"{column}\", ?1, ?2)
                 WHERE typeof(\"{column}\") = 'text' AND instr(\"{column}\", ?1) > 0"
            ),
            [OLD_ID, NEW_ID],
        )?;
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
            copy_database(&database, &staging.join("lantun.sqlite")).map_err(io::Error::other)?;
        }
        fs::rename(&staging, new)
    });
    if done.is_err() {
        let _ = fs::remove_dir_all(&staging);
    }
    done
}

/// Copy what still needs copying, before anything opens the profile. `false`: stop here, so the app
/// never starts on an empty library while the real one sits next door.
pub(crate) fn move_profile() -> bool {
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

        let copy = rusqlite::Connection::open(new.join("lantun.sqlite")).unwrap();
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
}
