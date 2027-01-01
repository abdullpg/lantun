//! The registry and shortcuts: the real ones, or files in a sandbox folder.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::engine::{System, APP_EXE, PROFILE, UNINSTALLER};

/// What the PC already has.
#[derive(Serialize, Deserialize, Clone, Default)]
pub struct Installed {
    /// `None` when the entry has no version the app would recognise (the MSI carries its own).
    pub version: Option<String>,
    pub location: Option<PathBuf>,
    #[serde(default)]
    pub msi: bool,
    /// Installed for every account: changing it takes admin.
    #[serde(default)]
    pub machine: bool,
}

/// The registry is outside input and the version ends up in the page: digits and dots only.
pub fn clean_version(raw: &str) -> Option<String> {
    let ok =
        !raw.is_empty() && raw.len() <= 32 && raw.chars().all(|c| c.is_ascii_digit() || c == '.');
    ok.then(|| raw.to_string())
}

/// Whether a registry value (a folder, or a command line) names `dir` or something inside it, and
/// not a neighbour that only starts the same (`Lantun-beta`).
pub fn points_into(value: &str, dir: &str) -> bool {
    let (value, dir) = (value.to_lowercase(), dir.to_lowercase());
    value.match_indices(&dir).any(|(at, _)| {
        matches!(value[at + dir.len()..].chars().next(), None | Some('\\' | '/' | '"'))
    })
}

/// A stand-in registry (`registry.json`) and shortcuts that are small text files.
pub struct Sandbox(pub PathBuf);

impl Sandbox {
    fn file(&self) -> PathBuf {
        self.0.join("registry.json")
    }
    pub fn installed(&self) -> Option<Installed> {
        let found: Installed = serde_json::from_str(&fs::read_to_string(self.file()).ok()?).ok()?;
        let machine = found.location.as_ref().is_some_and(|l| l.starts_with(self.program_files()));
        let version = found.version.as_deref().and_then(clean_version);
        Some(Installed { version, machine, ..found })
    }
    /// The stand-in for Program Files.
    pub fn program_files(&self) -> PathBuf {
        self.0.join("ProgramFiles")
    }
}

impl System for Sandbox {
    fn register(&self, install: &Path, version: &str, _size_kb: u32) -> io::Result<()> {
        let location = Some(install.into());
        let entry = Installed { version: Some(version.into()), location, ..Default::default() };
        fs::write(self.file(), serde_json::to_string_pretty(&entry).map_err(io::Error::other)?)
    }
    fn unregister(&self, _install: &Path) -> io::Result<()> {
        match fs::remove_file(self.file()) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        }
    }
    fn shortcut(&self, link: &Path, target: &Path) -> io::Result<()> {
        fs::create_dir_all(link.parent().unwrap_or(&self.0))?;
        fs::write(link, format!("shortcut to {}\n", target.display()))
    }
}

/// HKCU for one account, HKLM (with admin) for every account.
pub struct Real {
    pub machine: bool,
}

#[cfg(windows)]
mod real {
    use super::*;
    use winreg::enums::*;
    use winreg::RegKey;

    const UNINSTALL: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall";
    const CLASSES: &str = r"SOFTWARE\Classes";
    /// `limusic://` stays for the invite links already out there.
    const SCHEMES: [&str; 2] = ["lantun", "limusic"];
    const RUN: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Run";

    fn root(machine: bool) -> winreg::HKEY {
        if machine {
            HKEY_LOCAL_MACHINE
        } else {
            HKEY_CURRENT_USER
        }
    }

    fn unquote(s: String) -> String {
        s.trim().trim_matches('"').to_string()
    }

    /// An app's Uninstall entry, its key name and whether it is machine-wide. Per user first.
    fn entry_of(app: &str) -> Option<(String, RegKey, bool)> {
        for hive in [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE] {
            for view in [KEY_WOW64_64KEY, KEY_WOW64_32KEY] {
                let Ok(all) =
                    RegKey::predef(hive).open_subkey_with_flags(UNINSTALL, KEY_READ | view)
                else {
                    continue;
                };
                for name in all.enum_keys().flatten() {
                    let Ok(entry) = all.open_subkey_with_flags(&name, KEY_READ | view) else {
                        continue;
                    };
                    if entry.get_value::<String, _>("DisplayName").ok().as_deref() == Some(app) {
                        return Some((name, entry, hive == HKEY_LOCAL_MACHINE));
                    }
                }
            }
        }
        None
    }

    /// The entry Lantun's installers leave behind.
    pub fn installed() -> Option<Installed> {
        let (name, entry, machine) = entry_of("Lantun")?;
        // a product code means MSI, whose version number is not the app's
        let msi = name.starts_with('{');
        let version = (!msi)
            .then(|| entry.get_value::<String, _>("DisplayVersion").ok())
            .flatten()
            .and_then(|v| clean_version(&v));
        let location = entry
            .get_value::<String, _>("InstallLocation")
            .ok()
            .map(unquote)
            .filter(|l| !l.is_empty())
            .map(PathBuf::from);
        Some(Installed { version, location, msi, machine })
    }

    /// Whether upstream's Limusic is here too: then its links and its data stay its own.
    pub fn upstream() -> bool {
        entry_of("Limusic").is_some()
    }

    fn known(id: &windows::core::GUID) -> io::Result<PathBuf> {
        use windows::Win32::UI::Shell::{SHGetKnownFolderPath, KF_FLAG_DEFAULT};
        unsafe {
            let raw = SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None).map_err(io::Error::other)?;
            let path = raw.to_string().map_err(io::Error::other);
            windows::Win32::System::Com::CoTaskMemFree(Some(raw.0 as _));
            path.map(PathBuf::from)
        }
    }

    pub fn start_menu() -> io::Result<PathBuf> {
        known(&windows::Win32::UI::Shell::FOLDERID_Programs)
    }
    pub fn desktop() -> io::Result<PathBuf> {
        known(&windows::Win32::UI::Shell::FOLDERID_Desktop)
    }
    // Asked from Windows, not read from the environment: the user can change their own variables,
    // and an admin run must not be steered by them.
    pub fn common_start_menu() -> io::Result<PathBuf> {
        known(&windows::Win32::UI::Shell::FOLDERID_CommonPrograms)
    }
    pub fn public_desktop() -> io::Result<PathBuf> {
        known(&windows::Win32::UI::Shell::FOLDERID_PublicDesktop)
    }
    pub fn program_files() -> io::Result<PathBuf> {
        known(&windows::Win32::UI::Shell::FOLDERID_ProgramFiles)
    }
    pub fn local_data() -> io::Result<PathBuf> {
        known(&windows::Win32::UI::Shell::FOLDERID_LocalAppData)
    }
    /// A full path: a bare name is looked for beside this exe first.
    pub fn explorer() -> io::Result<PathBuf> {
        Ok(known(&windows::Win32::UI::Shell::FOLDERID_Windows)?.join("explorer.exe"))
    }

    pub fn elevated() -> bool {
        unsafe { windows::Win32::UI::Shell::IsUserAnAdmin() }.as_bool()
    }

    /// Windows asks the person for permission; `false` when they say no.
    pub fn run_as_admin(exe: &Path, args: &str) -> bool {
        use windows::core::{w, HSTRING};
        use windows::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED};
        use windows::Win32::UI::Shell::ShellExecuteW;
        use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
        let started = unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            ShellExecuteW(
                None,
                w!("runas"),
                &HSTRING::from(exe.as_os_str()),
                &HSTRING::from(args),
                None,
                SW_SHOWNORMAL,
            )
        };
        // anything up to 32 is an error code
        started.0 as usize > 32
    }

    /// A running program can't delete itself: move the uninstaller out of its folder and let
    /// Windows drop it at the next restart. Needs admin.
    pub fn retire(me: &Path, install: &Path) {
        use windows::core::HSTRING;
        use windows::Win32::Storage::FileSystem::{MoveFileExW, MOVEFILE_DELAY_UNTIL_REBOOT};
        let Ok(windows) = known(&windows::Win32::UI::Shell::FOLDERID_Windows) else { return };
        let away = windows.join("Temp").join(format!("lantun-old-{}.exe", std::process::id()));
        if fs::rename(me, &away).is_ok() {
            let _ = unsafe {
                MoveFileExW(&HSTRING::from(away.as_os_str()), None, MOVEFILE_DELAY_UNTIL_REBOOT)
            };
            let _ = fs::remove_dir(install);
        }
    }

    impl System for Real {
        fn register(&self, install: &Path, version: &str, size_kb: u32) -> io::Result<()> {
            let user = RegKey::predef(root(self.machine));
            let exe = install.join(APP_EXE).display().to_string();
            let (key, _) = user.create_subkey(format!(r"{UNINSTALL}\Lantun"))?;
            for (name, value) in [
                ("DisplayName", "Lantun".to_string()),
                ("DisplayVersion", version.to_string()),
                ("Publisher", "Lantun".to_string()),
                ("MainBinaryName", APP_EXE.to_string()),
                ("DisplayIcon", format!("\"{exe}\"")),
                ("InstallLocation", format!("\"{}\"", install.display())),
                (
                    "UninstallString",
                    format!("\"{}\" --uninstall", install.join(UNINSTALLER).display()),
                ),
            ] {
                key.set_value(name, &value)?;
            }
            key.set_value("NoModify", &1u32)?;
            key.set_value("NoRepair", &1u32)?;
            key.set_value("EstimatedSize", &size_kb)?;

            // lantun:// links open the app
            for scheme in SCHEMES.iter().filter(|s| **s == "lantun" || !upstream()) {
                let protocol = format!(r"{CLASSES}\{scheme}");
                let (key, _) = user.create_subkey(&protocol)?;
                key.set_value("", &format!("URL:{PROFILE} protocol"))?;
                key.set_value("URL Protocol", &"")?;
                user.create_subkey(format!(r"{protocol}\DefaultIcon"))?
                    .0
                    .set_value("", &format!("\"{exe}\",0"))?;
                user.create_subkey(format!(r"{protocol}\shell\open\command"))?
                    .0
                    .set_value("", &format!("\"{exe}\" \"%1\""))?;
            }
            Ok(())
        }

        /// Only entries that point at the folder being removed: another copy keeps its own.
        fn unregister(&self, install: &Path) -> io::Result<()> {
            let owner = RegKey::predef(root(self.machine));
            // starting with Windows is each account's own choice, whoever installed
            let user = RegKey::predef(HKEY_CURRENT_USER);
            let here = install.display().to_string();
            let points_here = |hive: &RegKey, key: &str, value: &str| {
                hive.open_subkey(key)
                    .and_then(|k| k.get_value::<String, _>(value))
                    .is_ok_and(|v| points_into(&v, &here))
            };
            let entry = format!(r"{UNINSTALL}\Lantun");
            if points_here(&owner, &entry, "InstallLocation") {
                owner.delete_subkey_all(&entry)?;
            }
            for scheme in SCHEMES {
                if points_here(&owner, &format!(r"{CLASSES}\{scheme}\shell\open\command"), "") {
                    owner.delete_subkey_all(format!(r"{CLASSES}\{scheme}"))?;
                }
            }
            if points_here(&user, RUN, "Lantun") {
                user.open_subkey_with_flags(RUN, KEY_SET_VALUE)?.delete_value("Lantun")?;
            }
            Ok(())
        }

        /// The id on the shortcut is what lets Windows show the app's notifications.
        fn shortcut(&self, link: &Path, target: &Path) -> io::Result<()> {
            use windows::core::{Interface, HSTRING};
            use windows::Win32::Storage::EnhancedStorage::PKEY_AppUserModel_ID;
            use windows::Win32::System::Com::StructuredStorage::PROPVARIANT;
            use windows::Win32::System::Com::{
                CoCreateInstance, CoInitializeEx, IPersistFile, CLSCTX_INPROC_SERVER,
                COINIT_APARTMENTTHREADED,
            };
            use windows::Win32::UI::Shell::PropertiesSystem::IPropertyStore;
            use windows::Win32::UI::Shell::{IShellLinkW, ShellLink};

            fs::create_dir_all(link.parent().unwrap_or(target))?;
            (|| -> windows::core::Result<()> {
                unsafe {
                    let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
                    let shell: IShellLinkW =
                        CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
                    shell.SetPath(&HSTRING::from(target.as_os_str()))?;
                    if let Some(dir) = target.parent() {
                        shell.SetWorkingDirectory(&HSTRING::from(dir.as_os_str()))?;
                    }
                    let store: IPropertyStore = shell.cast()?;
                    store.SetValue(&PKEY_AppUserModel_ID, &PROPVARIANT::from(PROFILE))?;
                    store.Commit()?;
                    shell.cast::<IPersistFile>()?.Save(&HSTRING::from(link.as_os_str()), true)
                }
            })()
            .map_err(io::Error::other)
        }
    }
}

#[cfg(windows)]
pub use real::{
    common_start_menu, desktop, elevated, explorer, installed, local_data, program_files,
    public_desktop, retire, run_as_admin, start_menu, upstream,
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn another_copy_with_a_longer_name_is_not_this_one() {
        let here = r"C:\Apps\Lantun";
        for yes in [r#""C:\Apps\Lantun""#, r#""c:\apps\lantun\lantun.exe" "%1""#, r"C:\Apps\Lantun"]
        {
            assert!(points_into(yes, here), "{yes}");
        }
        assert!(!points_into(r#""C:\Apps\Lantun-beta\lantun.exe" --hidden"#, here));
    }

    #[test]
    fn only_a_plain_version_reaches_the_page() {
        assert_eq!(clean_version("2.2912.230122").as_deref(), Some("2.2912.230122"));
        for bad in ["", "1.0 beta", "<img src=x onerror=alert(1)>"] {
            assert_eq!(clean_version(bad), None, "{bad}");
        }
    }
}
