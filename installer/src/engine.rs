//! Install and remove. Every path and every system call is handed in, so the same code runs against
//! the real PC or against a sandbox folder.
//!
//! The two promises: a failed or cancelled install leaves what was there before, and removing only
//! deletes what the manifest says was installed (plus the two profile folders, when asked).

use std::fs;
use std::io::{self, Read, Write};
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use serde::{Deserialize, Serialize};

pub const APP_EXE: &str = "lantun.exe";
pub const UNINSTALLER: &str = "uninstall.exe";
pub const PROFILE: &str = "com.lantun.desktop";
/// Where the profile lived before; the app copies it over and leaves it.
pub const OLD_PROFILE: &str = "com.limusic.desktop";
pub const MANIFEST: &str = "install-manifest.json";
const STAGING: &str = ".setup-staging";
const BACKUP: &str = ".setup-backup";

pub struct Layout {
    pub install: PathBuf,
    /// The app's profile folders, deleted only on a wipe.
    pub data: Vec<PathBuf>,
    pub start_menu: PathBuf,
    pub desktop: PathBuf,
}

pub trait System {
    fn register(&self, install: &Path, version: &str, size_kb: u32) -> io::Result<()>;
    fn unregister(&self, install: &Path) -> io::Result<()>;
    fn shortcut(&self, link: &Path, target: &Path) -> io::Result<()>;
}

/// The files to install, streamed one at a time.
pub trait Payload {
    /// Bytes of all files together, for the progress bar.
    fn total(&mut self) -> io::Result<u64>;
    fn files(
        &mut self,
        each: &mut dyn FnMut(&str, &mut dyn Read) -> Result<(), Fail>,
    ) -> Result<(), Fail>;
}

#[derive(Serialize, Deserialize, Default)]
pub struct Manifest {
    pub version: String,
    pub files: Vec<String>,
    pub shortcuts: Vec<PathBuf>,
}

pub struct Options {
    pub version: String,
    pub desktop: bool,
    pub start_menu: bool,
    /// This setup, to be kept as the uninstaller.
    pub uninstaller: Option<PathBuf>,
}

#[derive(Debug)]
pub enum Fail {
    /// Lantun is open.
    Running,
    /// The folder holds other things.
    Foreign,
    /// Installed by something that left no manifest, so nothing here knows what to delete.
    Unmanaged,
    Cancelled,
    BadPath(String),
    Io(io::Error),
}

impl From<io::Error> for Fail {
    fn from(e: io::Error) -> Self {
        Fail::Io(e)
    }
}

impl Fail {
    /// A short code the page turns into its own words, or the system's message.
    pub fn code(&self) -> String {
        match self {
            Fail::Running => "running".into(),
            Fail::Foreign => "foreign".into(),
            Fail::Unmanaged => "unmanaged".into(),
            Fail::Cancelled => "cancelled".into(),
            Fail::BadPath(p) => format!("bad path: {p}"),
            Fail::Io(e) => e.to_string(),
        }
    }
}

pub type Report<'a> = &'a mut dyn FnMut(u8, &str);

pub fn manifest(install: &Path) -> Option<Manifest> {
    serde_json::from_str(&fs::read_to_string(install.join(MANIFEST)).ok()?).ok()
}

/// Bytes the installed app takes: the manifest's files, or everything but logs for an install
/// that has none (the old installers).
pub fn installed_size(dir: &Path) -> Option<u64> {
    fn all(dir: &Path) -> u64 {
        let Ok(entries) = fs::read_dir(dir) else { return 0 };
        entries
            .flatten()
            .filter(|e| e.file_name() != "logs")
            .map(|e| match e.metadata() {
                Ok(m) if m.is_dir() => all(&e.path()),
                Ok(m) => m.len(),
                Err(_) => 0,
            })
            .sum()
    }
    if let Some(m) = manifest(dir) {
        let size = |f: &String| inside(f).ok().and_then(|f| fs::metadata(dir.join(f)).ok());
        return Some(m.files.iter().filter_map(size).map(|m| m.len()).sum());
    }
    dir.join(APP_EXE).exists().then(|| all(dir))
}

/// A file path that stays inside the install folder.
fn inside(rel: &str) -> Result<PathBuf, Fail> {
    let path = Path::new(rel);
    // NTFS ignores case, so these checks must too
    let ours =
        |n: &std::ffi::OsStr| n.eq_ignore_ascii_case(STAGING) || n.eq_ignore_ascii_case(BACKUP);
    let ok = !rel.is_empty()
        && !rel.contains(':')
        && path.components().all(|c| matches!(c, Component::Normal(n) if !ours(n)));
    ok.then(|| path.to_path_buf()).ok_or_else(|| Fail::BadPath(rel.to_owned()))
}

/// Only an empty folder, or one Lantun already lives in, may be installed to.
fn check_target(dir: &Path) -> Result<(), Fail> {
    if !dir.exists() || dir.join(MANIFEST).exists() || dir.join(APP_EXE).exists() {
        return Ok(());
    }
    for entry in fs::read_dir(dir)? {
        let name = entry?.file_name();
        if name != "logs" && name != STAGING && name != BACKUP {
            return Err(Fail::Foreign);
        }
    }
    Ok(())
}

/// Windows refuses write access to a running program, with a sharing violation. Any other refusal
/// (read-only, someone else's folder) is reported as itself, not as "close Lantun".
fn check_closed(dir: &Path) -> Result<(), Fail> {
    const SHARING_VIOLATION: i32 = 32;
    match fs::OpenOptions::new().write(true).open(dir.join(APP_EXE)) {
        Ok(_) => Ok(()),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(e) if e.raw_os_error() == Some(SHARING_VIOLATION) => Err(Fail::Running),
        Err(e) => Err(e.into()),
    }
}

/// Drop the folders a removed file leaves empty, up to (not including) `top`.
fn prune(file: &Path, top: &Path) {
    let mut dir = file.parent();
    while let Some(d) = dir.filter(|d| *d != top && d.starts_with(top)) {
        if fs::remove_dir(d).is_err() {
            break;
        }
        dir = d.parent();
    }
}

fn our_link(layout: &Layout, link: &Path) -> bool {
    link.file_name().is_some_and(|n| n == "Lantun.lnk")
        && link.parent().is_some_and(|p| p == layout.start_menu || p == layout.desktop)
}

/// Write every file into the staging folder. Nothing the user has is touched yet.
fn stage(
    staging: &Path,
    payload: &mut dyn Payload,
    uninstaller: Option<&Path>,
    cancel: &AtomicBool,
    report: Report,
) -> Result<(Vec<String>, u64), Fail> {
    let uninstaller = uninstaller.map(crate::payload::stub).transpose()?;
    let total = (payload.total()? + uninstaller.as_ref().map_or(0, |u| u.1)).max(1);
    let (mut names, mut done) = (Vec::new(), 0u64);
    let mut buffer = vec![0u8; 256 * 1024];
    let mut write = |name: &str, from: &mut dyn Read| -> Result<(), Fail> {
        let to = staging.join(inside(name)?);
        fs::create_dir_all(to.parent().unwrap_or(staging))?;
        let mut file = fs::File::create(&to)?;
        report((done * 90 / total).min(90) as u8, name);
        loop {
            if cancel.load(Ordering::Relaxed) {
                return Err(Fail::Cancelled);
            }
            let n = from.read(&mut buffer)?;
            if n == 0 {
                break;
            }
            file.write_all(&buffer[..n])?;
            done += n as u64;
            report((done * 90 / total).min(90) as u8, name);
        }
        names.push(name.replace('\\', "/"));
        Ok(())
    };
    payload.files(&mut write)?;
    if let Some((mut stub, _)) = uninstaller {
        write(UNINSTALLER, &mut stub)?;
    }
    Ok((names, done))
}

/// Move the staged files into place, keeping what they replace; put it all back on any failure.
fn swap(dir: &Path, staging: &Path, backup: &Path, names: &[String]) -> Result<(), Fail> {
    let mut placed: Vec<(PathBuf, Option<PathBuf>)> = Vec::new();
    let result = names.iter().try_for_each(|name| -> io::Result<()> {
        let (to, keep) = (dir.join(name), backup.join(name));
        fs::create_dir_all(to.parent().unwrap_or(dir))?;
        let old = if to.exists() {
            fs::create_dir_all(keep.parent().unwrap_or(backup))?;
            fs::rename(&to, &keep)?;
            Some(keep)
        } else {
            None
        };
        placed.push((to.clone(), old));
        fs::rename(staging.join(name), &to)
    });
    if result.is_err() {
        for (to, old) in placed.into_iter().rev() {
            let _ = fs::remove_file(&to);
            match old {
                Some(old) => drop(fs::rename(old, &to)),
                // an empty folder left behind would make a retry refuse this one as foreign
                None => prune(&to, dir),
            }
        }
    }
    Ok(result?)
}

pub fn install(
    layout: &Layout,
    payload: &mut dyn Payload,
    system: &dyn System,
    options: &Options,
    cancel: &AtomicBool,
    report: Report,
) -> Result<(), Fail> {
    let dir = &layout.install;
    check_target(dir)?;
    check_closed(dir)?;
    let (staging, backup) = (dir.join(STAGING), dir.join(BACKUP));
    let _ = fs::remove_dir_all(&staging);
    let _ = fs::remove_dir_all(&backup);
    let before = manifest(dir).unwrap_or_default();
    let existed = dir.exists();

    let swapped = stage(&staging, payload, options.uninstaller.as_deref(), cancel, report)
        .and_then(|(names, bytes)| swap(dir, &staging, &backup, &names).map(|()| (names, bytes)));
    let _ = fs::remove_dir_all(&staging);
    let (files, bytes) = match swapped {
        Ok(done) => done,
        Err(e) => {
            let _ = fs::remove_dir_all(&backup);
            if !existed {
                let _ = fs::remove_dir(dir);
            }
            return Err(e);
        }
    };
    // what the last version had and this one doesn't (a change of case is the same file)
    let kept = |old: &String| files.iter().any(|f| f.eq_ignore_ascii_case(old));
    for old in before.files.iter().filter(|f| !kept(f)) {
        if let Ok(rel) = inside(old) {
            let path = dir.join(rel);
            let _ = fs::remove_file(&path);
            prune(&path, dir);
        }
    }
    // a running uninstaller can't be deleted, only moved: what stays is cleared next time
    let _ = fs::remove_dir_all(&backup);

    // from here the new version is in place, so say so before anything else can fail
    let mut written =
        Manifest { version: options.version.clone(), files, shortcuts: before.shortcuts.clone() };
    save_manifest(dir, &written)?;

    report(94, "shortcuts");
    let exe = dir.join(APP_EXE);
    let mut shortcuts = Vec::new();
    for (wanted, folder) in
        [(options.start_menu, &layout.start_menu), (options.desktop, &layout.desktop)]
    {
        let link = folder.join("Lantun.lnk");
        if wanted {
            // a redirected desktop must not fail an install that is otherwise done
            match system.shortcut(&link, &exe) {
                Ok(()) => shortcuts.push(link),
                Err(e) => report(94, &format!("shortcut skipped: {e}")),
            }
        } else if before.shortcuts.contains(&link) && our_link(layout, &link) {
            let _ = fs::remove_file(&link);
        }
    }
    written.shortcuts = shortcuts;
    save_manifest(dir, &written)?;
    report(97, "registry");
    system.register(dir, &options.version, (bytes / 1024) as u32)?;
    report(100, "done");
    Ok(())
}

/// Written beside and renamed over, so a crash never leaves half a manifest.
fn save_manifest(dir: &Path, manifest: &Manifest) -> io::Result<()> {
    let draft = dir.join(format!("{MANIFEST}.new"));
    fs::write(&draft, serde_json::to_string_pretty(manifest).map_err(io::Error::other)?)?;
    fs::rename(draft, dir.join(MANIFEST))
}

pub fn uninstall(
    layout: &Layout,
    system: &dyn System,
    wipe: bool,
    report: Report,
) -> Result<(), Fail> {
    let dir = &layout.install;
    let installed = manifest(dir).ok_or(Fail::Unmanaged)?;
    check_closed(dir)?;
    let total = installed.files.len().max(1);
    for (i, name) in installed.files.iter().enumerate() {
        let path = dir.join(inside(name)?);
        report((i * 70 / total) as u8, name);
        match fs::remove_file(&path) {
            Ok(()) => prune(&path, dir),
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            // running from the install folder: it can't delete itself, the rest still goes
            Err(_) if name == UNINSTALLER => {}
            Err(e) => return Err(e.into()),
        }
    }
    report(75, "shortcuts");
    for link in installed.shortcuts.iter().filter(|l| our_link(layout, l)) {
        let _ = fs::remove_file(link);
    }
    if wipe {
        for data in &layout.data {
            // nothing but profile folders, whatever the layout says
            if data.file_name().is_some_and(|n| n == PROFILE || n == OLD_PROFILE) && data.exists() {
                report(80, "profile");
                fs::remove_dir_all(data)?;
            }
        }
    }
    // after the profile: if that failed, Windows still lists Lantun and removing can be run again
    report(90, "registry");
    system.unregister(dir)?;
    let _ = fs::remove_dir_all(dir.join(STAGING));
    let _ = fs::remove_dir_all(dir.join(BACKUP));
    // last, so an interrupted removal can be run again
    fs::remove_file(dir.join(MANIFEST))?;
    let _ = fs::remove_dir(dir);
    report(100, "done");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    #[derive(Default)]
    struct Fake(RefCell<Vec<String>>);
    impl System for Fake {
        fn register(&self, _: &Path, version: &str, _: u32) -> io::Result<()> {
            self.0.borrow_mut().push(format!("register {version}"));
            Ok(())
        }
        fn unregister(&self, _: &Path) -> io::Result<()> {
            self.0.borrow_mut().push("unregister".into());
            Ok(())
        }
        fn shortcut(&self, link: &Path, _: &Path) -> io::Result<()> {
            fs::create_dir_all(link.parent().unwrap())?;
            fs::write(link, "link")
        }
    }

    struct Files(Vec<(&'static str, &'static str)>);
    impl Payload for Files {
        fn total(&mut self) -> io::Result<u64> {
            Ok(self.0.iter().map(|f| f.1.len() as u64).sum())
        }
        fn files(
            &mut self,
            each: &mut dyn FnMut(&str, &mut dyn Read) -> Result<(), Fail>,
        ) -> Result<(), Fail> {
            self.0.iter().try_for_each(|(name, body)| each(name, &mut body.as_bytes()))
        }
    }

    fn sandbox(name: &str) -> Layout {
        let root =
            std::env::temp_dir().join(format!("lantun-engine-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        Layout {
            install: root.join("app"),
            data: vec![root.join("roaming").join(PROFILE), root.join("local").join("not-ours")],
            start_menu: root.join("menu"),
            desktop: root.join("desktop"),
        }
    }

    fn run(
        layout: &Layout,
        files: Vec<(&'static str, &'static str)>,
        version: &str,
    ) -> Result<(), Fail> {
        let options =
            Options { version: version.into(), desktop: true, start_menu: true, uninstaller: None };
        install(
            layout,
            &mut Files(files),
            &Fake::default(),
            &options,
            &AtomicBool::new(false),
            &mut |_, _| {},
        )
    }

    fn read(path: PathBuf) -> String {
        fs::read_to_string(path).unwrap_or_default()
    }

    #[test]
    fn an_update_replaces_adds_and_drops_stale_files() {
        let l = sandbox("update");
        run(&l, vec![(APP_EXE, "v1"), ("vc/old.dll", "old")], "1").unwrap();
        fs::write(l.install.join("mine.txt"), "keep").unwrap();
        run(&l, vec![(APP_EXE, "v2"), ("new.dll", "new")], "2").unwrap();
        assert_eq!(read(l.install.join(APP_EXE)), "v2");
        assert_eq!(read(l.install.join("new.dll")), "new");
        assert!(!l.install.join("vc").exists(), "the stale file and its folder are gone");
        assert_eq!(read(l.install.join("mine.txt")), "keep");
        assert_eq!(manifest(&l.install).unwrap().version, "2");
        assert!(!l.install.join(STAGING).exists() && !l.install.join(BACKUP).exists());
        assert!(l.desktop.join("Lantun.lnk").exists());
    }

    #[test]
    fn a_failed_swap_puts_the_old_version_back() {
        let l = sandbox("rollback");
        run(&l, vec![(APP_EXE, "v1"), ("block", "a file")], "1").unwrap();
        // "block" is a file, so nothing can be placed under it
        assert!(run(&l, vec![(APP_EXE, "v2"), ("block/inner", "x")], "2").is_err());
        assert_eq!(read(l.install.join(APP_EXE)), "v1");
        assert_eq!(read(l.install.join("block")), "a file");
        assert_eq!(manifest(&l.install).unwrap().version, "1");
    }

    #[test]
    fn a_renamed_case_is_not_a_stale_file() {
        let l = sandbox("case");
        run(&l, vec![(APP_EXE, "v1"), ("Loader.dll", "v1")], "1").unwrap();
        run(&l, vec![(APP_EXE, "v2"), ("loader.dll", "v2")], "2").unwrap();
        assert_eq!(read(l.install.join("loader.dll")), "v2");
    }

    #[test]
    fn a_failed_first_install_can_be_tried_again() {
        let l = sandbox("retry");
        // a file listed twice can only be moved once, so the swap fails after placing it
        assert!(run(&l, vec![("vc/a", "x"), ("vc/a", "x"), (APP_EXE, "v1")], "1").is_err());
        assert!(!l.install.exists(), "no empty folder is left to be refused as foreign");
        run(&l, vec![(APP_EXE, "v1")], "1").unwrap();
    }

    #[cfg(windows)]
    #[test]
    fn a_running_program_is_told_apart_from_a_refused_one() {
        let me = std::env::current_exe().unwrap();
        let error = fs::OpenOptions::new().write(true).open(me).unwrap_err();
        assert_eq!(error.raw_os_error(), Some(32), "what check_closed reads as running");
    }

    #[test]
    fn cancel_changes_nothing() {
        let l = sandbox("cancel");
        run(&l, vec![(APP_EXE, "v1")], "1").unwrap();
        let options =
            Options { version: "2".into(), desktop: false, start_menu: false, uninstaller: None };
        let got = install(
            &l,
            &mut Files(vec![(APP_EXE, "v2")]),
            &Fake::default(),
            &options,
            &AtomicBool::new(true),
            &mut |_, _| {},
        );
        assert!(matches!(got, Err(Fail::Cancelled)));
        assert_eq!(read(l.install.join(APP_EXE)), "v1");
    }

    #[test]
    fn a_folder_with_other_things_in_it_is_refused() {
        let l = sandbox("foreign");
        fs::create_dir_all(&l.install).unwrap();
        fs::write(l.install.join("thesis.docx"), "years of work").unwrap();
        assert!(matches!(run(&l, vec![(APP_EXE, "v1")], "1"), Err(Fail::Foreign)));
        assert_eq!(read(l.install.join("thesis.docx")), "years of work");
    }

    #[test]
    fn the_installed_size_counts_only_what_was_installed() {
        let l = sandbox("size");
        assert_eq!(installed_size(&l.install), None);
        run(&l, vec![(APP_EXE, "1234"), ("vc/a.dll", "12")], "1").unwrap();
        fs::write(l.install.join("mine.bin"), "not counted").unwrap();
        assert_eq!(installed_size(&l.install), Some(6));
        // an old installer left no manifest: the folder, minus logs
        fs::remove_file(l.install.join(MANIFEST)).unwrap();
        fs::create_dir_all(l.install.join("logs")).unwrap();
        fs::write(l.install.join("logs").join("x.log"), "a long log").unwrap();
        assert_eq!(installed_size(&l.install), Some(6 + "not counted".len() as u64));
    }

    #[test]
    fn paths_that_leave_the_folder_are_refused() {
        for bad in ["../x", "a/../../x", "C:/x", "/x", "", ".setup-staging/x"] {
            assert!(inside(bad).is_err(), "{bad}");
        }
        assert!(inside("vcruntime/msvcp140.dll").is_ok());
    }

    #[test]
    fn removing_takes_only_what_was_installed() {
        let l = sandbox("remove");
        run(&l, vec![(APP_EXE, "v1"), ("vc/a.dll", "a")], "1").unwrap();
        fs::write(l.install.join("mine.txt"), "keep").unwrap();
        for data in &l.data {
            fs::create_dir_all(data).unwrap();
            fs::write(data.join("db"), "library").unwrap();
        }
        let system = Fake::default();
        uninstall(&l, &system, false, &mut |_, _| {}).unwrap();
        assert!(!l.install.join(APP_EXE).exists() && !l.install.join("vc").exists());
        assert_eq!(read(l.install.join("mine.txt")), "keep");
        assert!(!l.desktop.join("Lantun.lnk").exists());
        assert!(l.data[0].join("db").exists(), "data stays unless wiped");
        assert_eq!(*system.0.borrow(), ["unregister"]);
    }

    #[test]
    fn a_wipe_deletes_the_profile_and_nothing_else() {
        let l = sandbox("wipe");
        run(&l, vec![(APP_EXE, "v1")], "1").unwrap();
        for data in &l.data {
            fs::create_dir_all(data).unwrap();
        }
        uninstall(&l, &Fake::default(), true, &mut |_, _| {}).unwrap();
        assert!(!l.data[0].exists(), "the profile is gone");
        assert!(l.data[1].exists(), "a folder that isn't the profile is left alone");
        assert!(matches!(
            uninstall(&l, &Fake::default(), true, &mut |_, _| {}),
            Err(Fail::Unmanaged)
        ));
    }
}
