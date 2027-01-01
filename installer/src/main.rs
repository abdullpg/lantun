//! LantunSetup.exe: installs, updates, repairs and removes Lantun for the person running it.
//!
//! It touches the real PC only when all of this holds: a release build, with the app packed inside,
//! and no `--sandbox`. Anything else works inside a sandbox folder.
//!
//!     LantunSetup.exe [--sandbox <folder>] [--payload <folder>] [--uninstall]
//!     LantunSetup.exe --pack <folder> --out <setup.exe>     (build step, touches nothing else)
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod engine;
mod payload;
mod system;

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use serde::{Deserialize, Serialize};
use tauri::{Emitter, Manager};

use engine::{Layout, Options, OLD_PROFILE, PROFILE};
use system::Installed;

fn arg(name: &str) -> Option<String> {
    let mut args = std::env::args().skip_while(|a| a != name);
    args.next()?;
    args.next()
}

fn flag(name: &str) -> bool {
    std::env::args().any(|a| a == name)
}

fn var(name: &str) -> PathBuf {
    std::env::var_os(name).unwrap_or_default().into()
}

struct Setup {
    /// `None` is the real PC.
    sandbox: Option<PathBuf>,
    busy: AtomicBool,
    cancel: AtomicBool,
}

fn sandbox_folder() -> Option<PathBuf> {
    if let Some(dir) = arg("--sandbox") {
        return Some(std::path::absolute(dir).expect("sandbox path"));
    }
    // an uninstall.exe left inside a sandbox must never reach the real PC
    let me = std::env::current_exe().ok();
    if let Some(root) =
        me.iter().flat_map(|p| p.ancestors()).find(|d| d.join(".lantun-sandbox").is_file())
    {
        return Some(root.to_path_buf());
    }
    // a real setup is a release build that was packed, or the uninstaller it left behind
    let try_out = cfg!(debug_assertions) || me.as_deref().and_then(payload::overlay).is_none();
    try_out.then(|| std::env::temp_dir().join("LantunSetupSandbox"))
}

/// A sandbox is a folder of its own: never one that already holds something else.
fn claim(root: &Path) -> std::io::Result<()> {
    let marker = root.join(".lantun-sandbox");
    if root.exists() && !marker.exists() && fs::read_dir(root)?.next().is_some() {
        return Err(std::io::Error::other("not an empty folder, and not a sandbox"));
    }
    fs::create_dir_all(root)?;
    fs::write(marker, "Made by LantunSetup --sandbox. Safe to delete.\n")
}

impl Setup {
    fn installed(&self) -> Option<Installed> {
        match &self.sandbox {
            Some(root) => system::Sandbox(root.clone()).installed(),
            #[cfg(windows)]
            None => system::installed(),
            #[cfg(not(windows))]
            None => None,
        }
    }

    fn default_dir(&self) -> PathBuf {
        match &self.sandbox {
            Some(root) => root.join("Local").join("Lantun"),
            None => var("LOCALAPPDATA").join("Lantun"),
        }
    }

    /// Where an install for every account goes. Not typed by anyone: only admins can write there,
    /// so nobody can swap the files other accounts run.
    fn shared_dir(&self) -> PathBuf {
        match &self.sandbox {
            Some(root) => system::Sandbox(root.clone()).program_files().join("Lantun"),
            #[cfg(windows)]
            None => system::program_files()
                .unwrap_or_else(|_| r"C:\Program Files".into())
                .join("Lantun"),
            #[cfg(not(windows))]
            None => PathBuf::new(),
        }
    }

    fn needs_admin(&self, order: &Order) -> bool {
        if order.job == "install" {
            return order.all;
        }
        self.installed().is_some_and(|i| i.machine && !i.msi)
    }

    /// Ask Windows for admin and let that copy do the job, from its own window. `false` means this
    /// process can carry on itself; "admin" that the person said no.
    fn hand_over(&self, order: &Order) -> Result<bool, String> {
        if self.sandbox.is_some() {
            // a try-out never asks Windows; LANTUN_SETUP_UAC=deny plays the "no"
            return match std::env::var("LANTUN_SETUP_UAC").as_deref() {
                Ok("deny") => Err("admin".into()),
                _ => Ok(false),
            };
        }
        #[cfg(windows)]
        if !system::elevated() {
            let mut exe = std::env::current_exe().map_err(|e| e.to_string())?;
            // the temp copy can be swapped by anyone: removing starts the admin run from the
            // uninstaller in Program Files instead
            if matches!(order.job.as_str(), "save" | "wipe") && arg("--from").is_some() {
                let kept = self.installed().and_then(|i| i.location);
                if let Some(kept) =
                    kept.map(|d| d.join(engine::UNINSTALLER)).filter(|k| k.is_file())
                {
                    exe = kept;
                }
            }
            let lang = if order.lang == "id" { "id" } else { "en" };
            // only words from this file go on the command line
            let job = JOBS.iter().find(|j| **j == order.job).ok_or("job")?;
            let mut args = format!("--go {job} --lang {lang}");
            for (add, word) in [
                (flag("/UPDATE") || flag("--update"), " /UPDATE"),
                (!order.desktop, " --no-desktop"),
                (!order.menu, " --no-menu"),
                (order.quiet, " --quiet"),
            ] {
                if add {
                    args.push_str(word);
                }
            }
            return if system::run_as_admin(&exe, &args) { Ok(true) } else { Err("admin".into()) };
        }
        Ok(false)
    }

    fn log_path(&self) -> PathBuf {
        match &self.sandbox {
            Some(root) => root.join("setup.log"),
            None => var("LOCALAPPDATA").join("Lantun").join("logs").join("setup.log"),
        }
    }

    fn layout(&self, install: PathBuf, machine: bool) -> Result<Layout, String> {
        // the profile and the folder it was copied from, unless that one is still Limusic's
        let data = |roaming: PathBuf, local: PathBuf, old: bool| {
            let ids = if old { &[PROFILE, OLD_PROFILE][..] } else { &[PROFILE] };
            ids.iter().flat_map(|id| [roaming.join(id), local.join(id)]).collect()
        };
        Ok(match &self.sandbox {
            Some(root) => {
                let shared = if machine { "Public" } else { "" };
                Layout {
                    install,
                    data: data(root.join("Roaming"), root.join("Local"), true),
                    start_menu: root.join(shared).join("StartMenu"),
                    desktop: root.join(shared).join("Desktop"),
                }
            }
            #[cfg(windows)]
            None => {
                let (start_menu, desktop) = if machine {
                    (system::common_start_menu(), system::public_desktop())
                } else {
                    (system::start_menu(), system::desktop())
                };
                Layout {
                    install,
                    // shortcut: a wipe clears the profile of the account that runs it. When a
                    // standard account borrows another's admin password, its own profile stays.
                    data: data(var("APPDATA"), var("LOCALAPPDATA"), !system::upstream()),
                    start_menu: start_menu.map_err(|e| e.to_string())?,
                    desktop: desktop.map_err(|e| e.to_string())?,
                }
            }
            #[cfg(not(windows))]
            None => return Err("Windows only".into()),
        })
    }

    /// A folder typed on the page: absolute, not a drive or a system folder, and inside the sandbox.
    fn chosen(&self, typed: &str) -> Result<PathBuf, String> {
        let dir = PathBuf::from(typed.trim());
        let plain = dir.is_absolute()
            && dir.components().count() > 2
            && !dir.components().any(|c| c == std::path::Component::ParentDir);
        // `Path::starts_with` minds case, Windows doesn't
        let under = |root: &Path| {
            let plain = |p: &Path| {
                PathBuf::from(p.to_string_lossy().trim_start_matches(r"\\?\").to_lowercase())
            };
            !root.as_os_str().is_empty() && plain(&dir).starts_with(plain(root))
        };
        let allowed = match &self.sandbox {
            Some(root) => under(root),
            None => !under(&var("SystemRoot")),
        };
        (plain && allowed).then_some(dir).ok_or_else(|| "folder".to_string())
    }

    fn log(&self, line: &str) {
        let path = self.log_path();
        let _ = fs::create_dir_all(path.parent().unwrap_or(Path::new(".")));
        if let Ok(mut file) = fs::OpenOptions::new().create(true).append(true).open(path) {
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default();
            let _ = writeln!(file, "{} {line}", now.as_secs());
        }
    }
}

/// What would be installed: the app packed inside, or (try-outs only) a folder.
fn payload_of(setup: &Setup) -> Option<Box<dyn engine::Payload>> {
    match arg("--payload") {
        Some(folder) if setup.sandbox.is_some() => Some(Box::new(payload::Folder(folder.into()))),
        _ => {
            let me = std::env::current_exe().ok()?;
            let packed = payload::overlay(&me).filter(|p| p.len > 0)?;
            Some(Box::new(payload::Packed(me, packed)))
        }
    }
}

/// Bytes the setup takes: the files, and the uninstaller kept next to them.
fn setup_size(files: &mut dyn engine::Payload) -> std::io::Result<u64> {
    let uninstaller = payload::stub(&std::env::current_exe()?)?.1;
    Ok(files.total()? + uninstaller)
}

/// Bytes free where `dir` is, or would be.
fn free_space(dir: &Path) -> Option<u64> {
    #[cfg(windows)]
    {
        use windows::core::HSTRING;
        use windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
        let there = dir.ancestors().find(|d| d.is_dir())?;
        let mut free = 0;
        unsafe {
            GetDiskFreeSpaceExW(&HSTRING::from(there.as_os_str()), Some(&mut free), None, None)
                .ok()?
        };
        Some(free)
    }
    #[cfg(not(windows))]
    {
        let _ = dir;
        None
    }
}

#[derive(Serialize)]
struct Size {
    /// Bytes this setup installs.
    new: u64,
    /// Bytes the installed app takes now.
    old: Option<u64>,
    /// Bytes free on that drive.
    free: Option<u64>,
    path: String,
}

#[derive(Serialize)]
struct Dirs {
    me: String,
    all: String,
    log: String,
}

#[derive(Serialize)]
struct Pc {
    installed: Option<Installed>,
    /// Started to remove Lantun (`--uninstall`).
    uninstall: bool,
    /// Started by the app's updater (`/UPDATE` is what Tauri's updater passes to an installer):
    /// what's new with "update" or "later", and Lantun again either way.
    update: bool,
    /// The job an admin run was started for, and the choices made before Windows was asked.
    go: Option<String>,
    lang: Option<String>,
    desktop: bool,
    menu: bool,
    quiet: bool,
    /// The folder everything happens in, when this is a try-out.
    sandbox: Option<String>,
    dirs: Dirs,
    size: Size,
}

#[tauri::command]
fn look(setup: tauri::State<Setup>) -> Pc {
    let installed = setup.installed();
    let existing = installed.as_ref().and_then(|i| i.location.clone());
    let path = existing.clone().unwrap_or_else(|| setup.default_dir());
    let size = Size {
        new: payload_of(&setup).and_then(|mut p| setup_size(p.as_mut()).ok()).unwrap_or(0),
        old: existing.as_deref().and_then(engine::installed_size),
        free: free_space(&path),
        path: path.display().to_string(),
    };
    Pc {
        installed,
        size,
        uninstall: flag("--uninstall"),
        update: flag("/UPDATE") || flag("--update"),
        // without admin `--go` means nothing, so a shortcut or a script can't start a job unasked
        go: arg("--go")
            .filter(|j| JOBS.contains(&j.as_str()) && (setup.sandbox.is_some() || is_admin())),
        lang: arg("--lang"),
        desktop: !flag("--no-desktop"),
        menu: !flag("--no-menu"),
        quiet: flag("--quiet"),
        sandbox: setup.sandbox.as_ref().map(|p| p.display().to_string()),
        dirs: Dirs {
            me: setup.default_dir().display().to_string(),
            all: setup.shared_dir().display().to_string(),
            log: setup.log_path().display().to_string(),
        },
    }
}

#[derive(Deserialize)]
struct Order {
    /// install, update, repair, back (an older version), save (remove, keep data) or wipe.
    job: String,
    dir: String,
    desktop: bool,
    menu: bool,
    /// For every account on this PC (install only; other jobs follow what is there).
    all: bool,
    /// The page's language and whether it was muted, for the admin run's window.
    lang: String,
    quiet: bool,
}

const JOBS: [&str; 6] = ["install", "update", "repair", "back", "save", "wipe"];

fn is_admin() -> bool {
    #[cfg(windows)]
    return system::elevated();
    #[cfg(not(windows))]
    false
}

#[derive(Serialize, Clone)]
struct Step {
    pct: u8,
    line: String,
}

fn work(setup: &Setup, order: &Order, emit: &dyn Fn(Step)) -> Result<(), String> {
    let found = setup.installed();
    let removing = matches!(order.job.as_str(), "save" | "wipe");
    if !removing && found.as_ref().is_some_and(|i| i.msi) {
        return Err("msi".into());
    }
    let machine = setup.needs_admin(order);
    // an uninstaller with no registry entry left still knows which folder it came from
    let existing = found
        .and_then(|i| i.location)
        .or_else(|| arg("--from").filter(|_| removing).map(PathBuf::from));
    let target = match (&existing, order.job.as_str()) {
        (Some(dir), _) if order.job != "install" => dir.clone(),
        (_, "install") if machine => setup.shared_dir(),
        (_, "install") => setup.chosen(&order.dir)?,
        _ => setup.default_dir(),
    };
    let layout = setup.layout(target, machine)?;
    let system: Box<dyn engine::System> = match &setup.sandbox {
        Some(root) => Box::new(system::Sandbox(root.clone())),
        #[cfg(windows)]
        None => Box::new(system::Real { machine }),
        #[cfg(not(windows))]
        None => return Err("Windows only".into()),
    };
    let mut last = u8::MAX;
    let mut report = |pct: u8, line: &str| {
        if pct != last {
            last = pct;
            setup.log(&format!("{pct:>3}% {line}"));
            emit(Step { pct, line: line.to_string() });
        }
    };
    setup.log(&format!("{} in {}", order.job, layout.install.display()));
    let done = if removing {
        engine::uninstall(&layout, system.as_ref(), order.job == "wipe", &mut report)
    } else {
        // on an existing install, keep the shortcuts it had, whoever made them
        let had = engine::manifest(&layout.install).unwrap_or_default().shortcuts;
        let wants = |folder: &Path, fresh: bool| {
            let link = folder.join("Lantun.lnk");
            match order.job.as_str() {
                "install" => fresh,
                // repair brings back a shortcut that went missing
                "repair" => link.exists() || had.contains(&link),
                _ => link.exists(),
            }
        };
        let options = Options {
            version: env!("LANTUN_VERSION").into(),
            desktop: wants(&layout.desktop, order.desktop),
            start_menu: wants(&layout.start_menu, order.menu),
            uninstaller: std::env::current_exe().ok(),
        };
        let mut files = payload_of(setup)
            .ok_or("nothing to install: build with LANTUN_PAYLOAD or pass --payload")?;
        // the new files sit beside the old ones until the swap
        let needed = setup_size(files.as_mut()).map_err(|e| e.to_string())?;
        if free_space(&layout.install).is_some_and(|free| free < needed + 32 * 1024 * 1024) {
            setup.log("stopped: space");
            return Err("space".into());
        }
        engine::install(
            &layout,
            files.as_mut(),
            system.as_ref(),
            &options,
            &setup.cancel,
            &mut report,
        )
    };
    done.map_err(|e| {
        let code = e.code();
        setup.log(&format!("stopped: {code}"));
        code
    })?;
    // an admin removal runs from inside the folder it empties
    #[cfg(windows)]
    if removing && machine && setup.sandbox.is_none() {
        if let Ok(me) = std::env::current_exe() {
            if me.parent() == Some(layout.install.as_path()) {
                system::retire(&me, &layout.install);
            }
        }
    }
    Ok(())
}

#[tauri::command]
async fn apply(app: tauri::AppHandle, order: Order) -> Result<bool, String> {
    let setup = app.state::<Setup>();
    if setup.busy.swap(true, Ordering::SeqCst) {
        return Err("busy".into());
    }
    setup.cancel.store(false, Ordering::SeqCst);
    let handle = app.clone();
    // `true`: an admin copy took the job over, and this window is done
    let done = tauri::async_runtime::spawn_blocking(move || {
        let setup = handle.state::<Setup>();
        if setup.needs_admin(&order) && setup.hand_over(&order)? {
            return Ok(true);
        }
        work(&setup, &order, &|step| {
            let _ = handle.emit("setup", step);
        })
        .map(|()| false)
    })
    .await;
    app.state::<Setup>().busy.store(false, Ordering::SeqCst);
    done.map_err(|e| e.to_string())?
}

#[tauri::command]
fn cancel(setup: tauri::State<Setup>) {
    setup.cancel.store(true, Ordering::SeqCst);
}

/// Start the installed app. A try-out never does: the app would open the real profile.
#[tauri::command]
fn launch(setup: tauri::State<Setup>) {
    let dir = setup.installed().and_then(|i| i.location).unwrap_or_else(|| setup.default_dir());
    if setup.sandbox.is_some() {
        setup.log("sandbox: Lantun is not started, it would use your real profile");
        return;
    }
    let exe = dir.join(engine::APP_EXE);
    // from an admin setup Lantun would start as admin too: the desktop's Explorer starts it instead
    #[cfg(windows)]
    if system::elevated() {
        if let Ok(explorer) = system::explorer() {
            let _ = std::process::Command::new(explorer).arg(exe).spawn();
        }
        return;
    }
    let _ = std::process::Command::new(exe).spawn();
}

/// The GitHub link in the header. Only a plain github.com address is handed to Windows.
fn is_repo(url: &str) -> bool {
    url.strip_prefix("https://github.com/")
        .is_some_and(|path| path.chars().all(|c| c.is_ascii_alphanumeric() || "-_./".contains(c)))
}

#[tauri::command]
fn open_repo(url: String) {
    #[cfg(windows)]
    if let (true, Ok(explorer)) = (is_repo(&url), system::explorer()) {
        let _ = std::process::Command::new(explorer).arg(url).spawn();
    }
    #[cfg(not(windows))]
    let _ = url;
}

/// The installed uninstaller can't delete itself: it carries on from a copy in the temp folder.
fn moved_to_temp(sandbox: Option<&Path>) -> bool {
    let Ok(me) = std::env::current_exe() else { return false };
    // also when double-clicked with no flag: uninstall.exe only ever uninstalls
    if me.file_name().is_none_or(|n| !n.eq_ignore_ascii_case(engine::UNINSTALLER)) {
        return false;
    }
    // an admin run stays in Program Files: a copy in temp could be swapped before it starts
    if flag("--go") && is_admin() {
        return false;
    }
    let copy = std::env::temp_dir().join("lantun-uninstall.exe");
    let mut again = std::process::Command::new(&copy);
    again.args(std::env::args_os().skip(1));
    if !flag("--uninstall") {
        again.arg("--uninstall");
    }
    if let Some(folder) = me.parent() {
        again.arg("--from").arg(folder);
    }
    // the copy is outside the sandbox folder, so it has to be told
    if let (Some(root), None) = (sandbox, arg("--sandbox")) {
        again.arg("--sandbox").arg(root);
    }
    fs::copy(&me, &copy).is_ok() && again.spawn().is_ok()
}

/// Held while this setup runs: a second one would clear the first one's staging folder.
/// `patient`: the admin copy waits for the window that started it to close.
#[cfg(windows)]
fn only_one(patient: bool) -> bool {
    use windows::Win32::Foundation::{CloseHandle, GetLastError, ERROR_ALREADY_EXISTS};
    use windows::Win32::System::Threading::CreateMutexW;
    for _ in 0..if patient { 50 } else { 1 } {
        // the winning handle is never closed: it lasts as long as the process
        match unsafe { CreateMutexW(None, false, windows::core::w!("LantunSetup")) } {
            Ok(held) if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS => {
                let _ = unsafe { CloseHandle(held) };
            }
            Ok(_) => return true,
            Err(_) => {}
        }
        if patient {
            std::thread::sleep(std::time::Duration::from_millis(200));
        }
    }
    false
}

fn main() {
    if let (Some(folder), Some(out)) = (arg("--pack"), arg("--out")) {
        let packed = std::env::current_exe()
            .and_then(|me| payload::pack(&me, Path::new(&folder), Path::new(&out)));
        if let Err(e) = &packed {
            eprintln!("pack: {e}");
        }
        std::process::exit(packed.is_err().into());
    }
    let sandbox = sandbox_folder();
    if moved_to_temp(sandbox.as_deref()) {
        return;
    }
    // after the move: the copy must not find the original still holding it
    #[cfg(windows)]
    if sandbox.is_none() && !only_one(flag("--go")) {
        return;
    }
    // running as admin, the person's own variables must not steer the WebView
    #[cfg(windows)]
    if sandbox.is_none() && system::elevated() {
        for (name, _) in std::env::vars_os() {
            if name.to_string_lossy().to_uppercase().starts_with("WEBVIEW2_") {
                std::env::remove_var(name);
            }
        }
        // and its own profile: the window that asked for admin may still hold the usual one
        if let Ok(local) = system::local_data() {
            std::env::set_var("WEBVIEW2_USER_DATA_FOLDER", local.join("com.lantun.setup-admin"));
        }
    }
    if let Some(root) = &sandbox {
        if let Err(e) = claim(root) {
            eprintln!("sandbox {}: {e}", root.display());
            std::process::exit(2);
        }
    }
    // the pages need WebView2; without it a hand-drawn screen offers to get it
    #[cfg(windows)]
    {
        let pretend = sandbox.is_some() && std::env::var_os("LANTUN_NO_WEBVIEW2").is_some();
        if pretend || tauri::webview_version().is_err() {
            let screen = if flag("--uninstall") {
                let setup = Setup {
                    sandbox: sandbox.clone(),
                    busy: AtomicBool::new(false),
                    cancel: AtomicBool::new(false),
                };
                let order = Order {
                    job: "save".into(),
                    dir: String::new(),
                    desktop: false,
                    menu: false,
                    all: false,
                    lang: arg("--lang").unwrap_or_default(),
                    quiet: true,
                };
                nowebview::Screen::Remove(Box::new(move || {
                    // handed to an admin copy, that one does the removing
                    let handed = setup.needs_admin(&order) && setup.hand_over(&order) != Ok(false);
                    !handed && work(&setup, &order, &|_| {}).is_ok()
                }))
            } else {
                nowebview::Screen::Setup
            };
            if !nowebview::show(screen, arg("--lang"), sandbox.is_some(), || {
                tauri::webview_version().is_ok()
            }) {
                return;
            }
        }
    }
    let mut context = tauri::generate_context!();
    // the opening notes sound before anyone has clicked. One window, so nothing else must match these
    let mut browser = String::from(
        "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection --autoplay-policy=no-user-gesture-required",
    );
    // a try-out window can be driven by a test (webdriver-style); the real setup never opens a port
    if let (Some(_), Some(port)) =
        (&sandbox, std::env::var("LANTUN_SETUP_PORT").ok().and_then(|p| p.parse::<u16>().ok()))
    {
        browser.push_str(&format!(" --remote-debugging-port={port}"));
    }
    context.config_mut().app.windows[0].additional_browser_args = Some(browser);
    tauri::Builder::default()
        .manage(Setup { sandbox, busy: AtomicBool::new(false), cancel: AtomicBool::new(false) })
        // closing mid-way would leave the job half done
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                if window.state::<Setup>().busy.load(Ordering::SeqCst) {
                    api.prevent_close();
                }
            }
        })
        .invoke_handler(tauri::generate_handler![look, apply, cancel, launch, open_repo])
        .run(context)
        .expect("window");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_github_is_opened() {
        assert!(is_repo("https://github.com/abdullpg/lantun"));
        for bad in
            ["file:///C:/Windows", "https://github.com.evil.example/x", "https://github.com/a b"]
        {
            assert!(!is_repo(bad), "{bad}");
        }
    }

    #[test]
    fn a_sandbox_never_takes_over_a_folder_in_use_or_lets_a_path_out() {
        let root = std::env::temp_dir().join(format!("lantun-claim-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        fs::write(root.join("somebody.txt"), "x").unwrap();
        assert!(claim(&root).is_err());
        fs::remove_file(root.join("somebody.txt")).unwrap();
        claim(&root).unwrap();
        let setup = Setup {
            sandbox: Some(root.clone()),
            busy: AtomicBool::new(false),
            cancel: AtomicBool::new(false),
        };
        assert!(setup.chosen(&root.join("Local").join("Lantun").display().to_string()).is_ok());
        for bad in [r"C:\", r"C:\Program Files\Lantun", r"relative\dir"] {
            assert!(setup.chosen(bad).is_err(), "{bad}");
        }
        assert!(setup.chosen(&root.join("..").join("out").display().to_string()).is_err());
    }
}
