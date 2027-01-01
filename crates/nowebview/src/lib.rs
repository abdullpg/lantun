//! The screen for a PC without WebView2. The setup's pages and Lantun itself are drawn by it, so
//! this one is drawn by hand with GDI: our own look, no web view, no system dialog. The two buttons
//! are real Windows buttons (painted by us), so Tab, Enter, Esc and screen readers work.
#![cfg(windows)]

use std::cell::RefCell;
use std::path::Path;

use windows::core::{w, HSTRING, PCWSTR};
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Globalization::GetUserDefaultUILanguage;
use windows::Win32::Graphics::Dwm::{
    DwmSetWindowAttribute, DWMWA_BORDER_COLOR, DWMWA_COLOR_NONE, DWMWA_WINDOW_CORNER_PREFERENCE,
    DWMWCP_ROUND,
};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Security::WinTrust::*;
use windows::Win32::System::Com::Urlmon::URLDownloadToFileW;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::{DRAWITEMSTRUCT, ODS_FOCUS, ODS_SELECTED};
use windows::Win32::UI::HiDpi::{
    GetDpiForSystem, SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{EnableWindow, SetFocus};
use windows::Win32::UI::WindowsAndMessaging::*;

/// Microsoft's own small downloader for the WebView2 runtime.
const BOOTSTRAPPER: &str = "https://go.microsoft.com/fwlink/p/?LinkId=2124703";

const PRIMARY: i32 = 1; // IDOK: what Enter presses
const CLOSE: i32 = 2; // IDCANCEL: what Esc presses

const DOWNLOADING: usize = 1;
const INSTALLING: usize = 2;
const FAILED: usize = 3;
const CHECKED: usize = 4;
const DONE: usize = 5;

/// What the primary button does when the setup was started to remove Lantun.
pub type Remove = Box<dyn FnOnce() -> bool + Send>;

/// Who is asking.
pub enum Screen {
    Setup,
    Remove(Remove),
    App,
    /// The same card for the one-time copy of the old profile: starts by itself and, when the job
    /// succeeds, closes by itself.
    Move(Remove),
}

fn move_words(indonesian: bool) -> Words {
    if indonesian {
        Words {
            title: "Lantun: mindahin datamu",
            head: "Bentar, mindahin barangmu.",
            body: "Lantun sekarang punya folder sendiri. Koleksi, unduhan, dan setelanmu lagi disalin ke sana. Folder lama gak diapa-apain.",
            go: "Sabar ya",
            close: "Tutup",
            status: ["Lagi disalin...", "", "Gagal nyalin. Tutup Lantun atau Limusic (cek tray) dan pastiin disknya masih lega, terus buka Lantun lagi.", "", "Beres."],
        }
    } else {
        Words {
            title: "Lantun: moving your stuff",
            head: "One sec, moving your stuff.",
            body: "Lantun has its own folder now. Your library, downloads and settings are being copied into it. The old folder is left exactly as it is.",
            go: "Hang on",
            close: "Close",
            status: ["Copying...", "", "Couldn't copy. Close Lantun or Limusic (check the tray) and make sure the disk has room, then open Lantun again.", "", "Done."],
        }
    }
}

struct Words {
    title: &'static str,
    head: &'static str,
    body: &'static str,
    go: &'static str,
    close: &'static str,
    status: [&'static str; 5],
}

/// The app says it a little differently from its setup.
fn app_words(indonesian: bool) -> Words {
    let setup = words(indonesian, false);
    if indonesian {
        Words {
            title: "Lantun butuh WebView2",
            body: "Tampilan Lantun digambar pakai Microsoft WebView2, dan di PC ini gak ada (mungkin baru aja kehapus). Ambil dari Microsoft (gratis, sekitar semenit), abis itu Lantun langsung kebuka.",
            ..setup
        }
    } else {
        Words {
            title: "Lantun needs WebView2",
            body: "Lantun draws its whole screen with Microsoft WebView2, and this PC doesn't have it (maybe it just got removed). Grab it from Microsoft (free, about a minute) and Lantun opens right after.",
            ..setup
        }
    }
}

fn words(indonesian: bool, removing: bool) -> Words {
    match (indonesian, removing) {
        (false, false) => Words {
            title: "Lantun Setup: this PC needs WebView2",
            head: "Hold up, one thing's missing.",
            body: "Lantun draws its whole screen with Microsoft WebView2, and this PC doesn't have it. Without it nothing opens: you'd just sit there, stuck. Grab it from Microsoft (free, about a minute) and we're good.",
            go: "Get WebView2",
            close: "Nah, close",
            status: [
                "Pulling it from Microsoft...",
                "Putting it in...",
                "That didn't go through. Check your internet and try again.",
                "Sandbox: downloaded and signature checked. Not installing it.",
                "Done.",
            ],
        },
        (true, false) => Words {
            title: "Lantun Setup: PC ini butuh WebView2",
            head: "Eh bentar, ada yang kurang.",
            body: "Tampilan Lantun digambar pakai Microsoft WebView2, dan PC ini belum punya. Tanpa itu gak bakal kebuka, kamu cuma bakal bengong nungguin. Ambil dari Microsoft (gratis, sekitar semenit) terus gas.",
            go: "Pasang WebView2",
            close: "Gak dulu",
            status: [
                "Lagi ditarik dari Microsoft...",
                "Lagi dipasang...",
                "Gagal nih. Cek internetnya, terus coba lagi.",
                "Sandbox: udah diunduh dan tanda tangannya dicek. Gak dipasang.",
                "Beres.",
            ],
        },
        (false, true) => Words {
            title: "Lantun Setup: remove Lantun",
            head: "Breaking up?",
            body: "WebView2 isn't on this PC, so here's the short version: this removes the app and its shortcuts. Your library, playlists and settings stay where they are.",
            go: "Remove Lantun",
            close: "Keep it",
            status: ["Removing...", "", "Couldn't remove it. Close Lantun and try again.", "", "Gone. No hard feelings."],
        },
        (true, true) => Words {
            title: "Lantun Setup: copot Lantun",
            head: "Mau udahan?",
            body: "WebView2 gak ada di PC ini, jadi versi singkatnya aja: aplikasi dan pintasannya dihapus. Koleksi, playlist, dan setelanmu tetap ada.",
            go: "Copot Lantun",
            close: "Gak jadi",
            status: ["Lagi dihapus...", "", "Gagal dihapus. Tutup Lantun terus coba lagi.", "", "Udah kehapus. Makasih ya."],
        },
    }
}

struct State {
    words: Words,
    status: usize,
    sandbox: bool,
    remove: Option<Remove>,
    removing: bool,
    /// The job starts without a click and the card closes when it succeeds.
    auto: bool,
    /// Whether WebView2 is there now.
    check: fn() -> bool,
    busy: bool,
    installed: bool,
    scale: f32,
}

thread_local! {
    static STATE: RefCell<Option<State>> = const { RefCell::new(None) };
}

fn rgb(hex: u32) -> COLORREF {
    COLORREF((hex & 0xff) << 16 | (hex & 0xff00) | hex >> 16)
}

const BG: u32 = 0x0d1514;
const CORAL: u32 = 0xff6f59;
const CREAM: u32 = 0xfff4e4;
const SOFT: u32 = 0xc9c4ba;
const INK: u32 = 0x14211f;

/// Shapes are drawn four times as big and scaled down, which smooths their edges; text is not.
unsafe fn smooth(dc: HDC, area: RECT, draw: impl FnOnce(HDC)) {
    let (w, h) = (area.right - area.left, area.bottom - area.top);
    let big = CreateCompatibleDC(Some(dc));
    let bitmap = CreateCompatibleBitmap(dc, w * 4, h * 4);
    let old = SelectObject(big, bitmap.into());
    SelectObject(big, GetStockObject(NULL_PEN));
    draw(big);
    SetStretchBltMode(dc, HALFTONE);
    let _ = SetBrushOrgEx(dc, 0, 0, None);
    let _ = StretchBlt(dc, area.left, area.top, w, h, Some(big), 0, 0, w * 4, h * 4, SRCCOPY);
    SelectObject(big, old);
    let _ = DeleteObject(bitmap.into());
    let _ = DeleteDC(big);
}

unsafe fn fill(dc: HDC, colour: u32, draw: impl FnOnce()) {
    let brush = CreateSolidBrush(rgb(colour));
    let old = SelectObject(dc, brush.into());
    draw();
    SelectObject(dc, old);
    let _ = DeleteObject(brush.into());
}

/// The mark from `ui/src/lib/assets/favicon.svg` (a 200x200 drawing), `side` pixels wide.
unsafe fn logo(dc: HDC, side: i32) {
    let p = |x: f32, y: f32| POINT {
        x: (x * side as f32 / 200.0) as i32,
        y: (y * side as f32 / 200.0) as i32,
    };
    let shape = |start: POINT, curves: &[&[POINT]]| {
        let _ = BeginPath(dc);
        let _ = MoveToEx(dc, start.x, start.y, None);
        for part in curves {
            if part.len() == 1 {
                let _ = LineTo(dc, part[0].x, part[0].y);
            } else {
                let _ = PolyBezierTo(dc, part);
            }
        }
        let _ = CloseFigure(dc);
        let _ = EndPath(dc);
        let _ = FillPath(dc);
    };
    fill(dc, CORAL, || {
        shape(
            p(100., 2.),
            &[&[
                p(172., 2.),
                p(198., 28.),
                p(198., 100.),
                p(198., 172.),
                p(172., 198.),
                p(100., 198.),
                p(28., 198.),
                p(2., 172.),
                p(2., 100.),
                p(2., 28.),
                p(28., 2.),
                p(100., 2.),
            ]],
        )
    });
    fill(dc, CREAM, || {
        shape(
            p(50., 44.),
            &[
                &[p(50., 30.), p(92., 24.), p(95., 42.)],
                &[p(104., 108.)],
                &[
                    p(106., 122.),
                    p(116., 123.),
                    p(132., 119.),
                    p(160., 113.),
                    p(180., 126.),
                    p(178., 146.),
                    p(176., 170.),
                    p(146., 172.),
                    p(108., 171.),
                    p(66., 170.),
                    p(48., 162.),
                    p(48., 132.),
                ],
            ],
        )
    });
    let oval = |x: f32, y: f32, rx: f32, ry: f32| {
        let (a, b) = (p(x - rx, y - ry), p(x + rx, y + ry));
        let _ = Ellipse(dc, a.x, a.y, b.x, b.y);
    };
    fill(dc, INK, || oval(146., 70., 23., 23.));
    fill(dc, CREAM, || oval(139., 62., 7., 5.));
}

unsafe fn text(
    dc: HDC,
    s: &str,
    area: RECT,
    size: i32,
    bold: bool,
    colour: u32,
    flags: DRAW_TEXT_FORMAT,
) {
    let font = CreateFontW(
        -size,
        0,
        0,
        0,
        if bold { 700 } else { 400 },
        0,
        0,
        0,
        DEFAULT_CHARSET,
        OUT_DEFAULT_PRECIS,
        CLIP_DEFAULT_PRECIS,
        CLEARTYPE_QUALITY,
        0,
        w!("Segoe UI"),
    );
    let old = SelectObject(dc, font.into());
    SetTextColor(dc, rgb(colour));
    SetBkMode(dc, TRANSPARENT);
    let mut wide: Vec<u16> = s.encode_utf16().collect();
    let mut area = area;
    DrawTextW(dc, &mut wide, &mut area, flags | DT_NOPREFIX);
    SelectObject(dc, old);
    let _ = DeleteObject(font.into());
}

unsafe fn paint(hwnd: HWND) {
    let mut ps = PAINTSTRUCT::default();
    let screen = BeginPaint(hwnd, &mut ps);
    let mut all = RECT::default();
    let _ = GetClientRect(hwnd, &mut all);
    let dc = CreateCompatibleDC(Some(screen));
    let bitmap = CreateCompatibleBitmap(screen, all.right, all.bottom);
    let old = SelectObject(dc, bitmap.into());
    STATE.with_borrow(|state| {
        let Some(state) = state else { return };
        let px = |n: i32| (n as f32 * state.scale) as i32;
        let area = |x: i32, y: i32, w: i32, h: i32| RECT {
            left: px(x),
            top: px(y),
            right: px(x + w),
            bottom: px(y + h),
        };
        fill(dc, BG, || {
            let _ = PatBlt(dc, 0, 0, all.right, all.bottom, PATCOPY);
        });
        smooth(dc, area(56, 44, 92, 92), |big| {
            fill(big, BG, || {
                let _ = PatBlt(big, 0, 0, px(92) * 4, px(92) * 4, PATCOPY);
            });
            logo(big, px(92) * 4);
        });
        text(dc, state.words.head, area(56, 156, 540, 46), px(32), true, CREAM, DT_SINGLELINE);
        text(dc, state.words.body, area(56, 208, 528, 86), px(16), false, SOFT, DT_WORDBREAK);
        if state.status > 0 {
            text(
                dc,
                state.words.status[state.status - 1],
                area(56, 294, 528, 40),
                px(14),
                true,
                CORAL,
                DT_WORDBREAK,
            );
        }
    });
    let _ = BitBlt(screen, 0, 0, all.right, all.bottom, Some(dc), 0, 0, SRCCOPY);
    SelectObject(dc, old);
    let _ = DeleteObject(bitmap.into());
    let _ = DeleteDC(dc);
    let _ = EndPaint(hwnd, &ps);
}

unsafe fn button(item: &DRAWITEMSTRUCT) {
    let (area, dc) = (item.rcItem, item.hDC);
    let primary = item.CtlID == PRIMARY as u32;
    let pressed = item.itemState.0 & ODS_SELECTED.0 != 0;
    let focused = item.itemState.0 & ODS_FOCUS.0 != 0;
    let (w, h) = (area.right - area.left, area.bottom - area.top);
    smooth(dc, area, |big| {
        let pill = |colour: u32, inset: i32| {
            fill(big, colour, || {
                let _ = RoundRect(
                    big,
                    inset,
                    inset,
                    w * 4 - inset,
                    h * 4 - inset,
                    h * 4 - inset * 2,
                    h * 4 - inset * 2,
                );
            });
        };
        fill(big, BG, || {
            let _ = PatBlt(big, 0, 0, w * 4, h * 4, PATCOPY);
        });
        // the ring that shows where the keyboard is
        if focused {
            pill(CORAL, 0);
            pill(BG, 8);
        }
        let face = match (primary, pressed) {
            (true, false) => CREAM,
            (true, true) => SOFT,
            (false, false) => 0x1c2726,
            (false, true) => 0x2a3735,
        };
        pill(face, 16);
    });
    let mut label = [0u16; 64];
    let n = GetWindowTextW(item.hwndItem, &mut label) as usize;
    let disabled =
        !windows::Win32::UI::Input::KeyboardAndMouse::IsWindowEnabled(item.hwndItem).as_bool();
    let colour = match (primary, disabled) {
        (_, true) => 0x6b7674,
        (true, false) => INK,
        (false, false) => CREAM,
    };
    let size = STATE.with_borrow(|s| s.as_ref().map_or(16, |s| (16.0 * s.scale) as i32));
    text(
        dc,
        &String::from_utf16_lossy(&label[..n]),
        area,
        size,
        true,
        colour,
        DT_SINGLELINE | DT_CENTER | DT_VCENTER,
    );
}

/// Whether Windows accepts the file's Authenticode signature.
fn signed(path: &Path) -> bool {
    let wide = HSTRING::from(path.as_os_str());
    let mut file = WINTRUST_FILE_INFO {
        cbStruct: size_of::<WINTRUST_FILE_INFO>() as u32,
        pcwszFilePath: PCWSTR(wide.as_ptr()),
        ..Default::default()
    };
    let mut data = WINTRUST_DATA {
        cbStruct: size_of::<WINTRUST_DATA>() as u32,
        dwUIChoice: WTD_UI_NONE,
        fdwRevocationChecks: WTD_REVOKE_NONE,
        dwUnionChoice: WTD_CHOICE_FILE,
        Anonymous: WINTRUST_DATA_0 { pFile: &mut file },
        dwStateAction: WTD_STATEACTION_VERIFY,
        ..Default::default()
    };
    let mut action = WINTRUST_ACTION_GENERIC_VERIFY_V2;
    unsafe {
        let ok = WinVerifyTrust(HWND::default(), &mut action, &mut data as *mut _ as *mut _) == 0;
        data.dwStateAction = WTD_STATEACTION_CLOSE;
        WinVerifyTrust(HWND::default(), &mut action, &mut data as *mut _ as *mut _);
        ok
    }
}

/// Download, check and run Microsoft's installer. A sandbox stops after the check.
// shortcut: trusts HTTPS to microsoft.com plus any valid signature, without comparing the signer's
// name; add that if the download ever moves off Microsoft's own address.
fn get_runtime(sandbox: bool, check: fn() -> bool, say: &dyn Fn(usize)) -> Option<()> {
    let folder = std::env::temp_dir().join(format!("lantun-webview2-{}", std::process::id()));
    std::fs::create_dir_all(&folder).ok()?;
    let file = folder.join("MicrosoftEdgeWebview2Setup.exe");
    say(DOWNLOADING);
    let downloaded = unsafe {
        URLDownloadToFileW(
            None,
            &HSTRING::from(BOOTSTRAPPER),
            &HSTRING::from(file.as_os_str()),
            0,
            None,
        )
    };
    // a failed or partial download goes the same way out, so the folder is always removed
    let result = if downloaded.is_err() || !signed(&file) {
        None
    } else if sandbox {
        say(CHECKED);
        Some(())
    } else {
        say(INSTALLING);
        let ran = std::process::Command::new(&file).args(["/silent", "/install"]).status();
        (ran.is_ok_and(|s| s.success()) && check()).then(|| say(DONE))
    };
    let _ = std::fs::remove_dir_all(&folder);
    result
}

unsafe fn pressed(hwnd: HWND) {
    let Some((sandbox, check, removing, remove)) = STATE.with_borrow_mut(|s| {
        let s = s.as_mut().filter(|s| !s.busy)?;
        s.busy = true;
        Some((s.sandbox, s.check, s.removing, s.remove.take()))
    }) else {
        return;
    };
    for id in [PRIMARY, CLOSE] {
        if let Ok(b) = GetDlgItem(Some(hwnd), id) {
            let _ = EnableWindow(b, false);
        }
    }
    let target = hwnd.0 as isize;
    std::thread::spawn(move || {
        let say = |status: usize| unsafe {
            let _ = PostMessageW(Some(HWND(target as *mut _)), WM_APP, WPARAM(status), LPARAM(0));
        };
        if removing {
            say(DOWNLOADING); // the first status line: "Removing..."
                              // a panic must still end in a status, or the window stays busy and can't be closed
            let done = remove.is_some_and(|r| {
                std::panic::catch_unwind(std::panic::AssertUnwindSafe(r)).unwrap_or(false)
            });
            say(if done { DONE } else { FAILED });
        } else if get_runtime(sandbox, check, &say).is_none() {
            say(FAILED);
        }
    });
}

/// A status from the worker thread.
unsafe fn update(hwnd: HWND, status: usize) {
    let close_now = STATE.with_borrow_mut(|s| {
        let Some(s) = s else { return false };
        s.status = status;
        s.busy = matches!(status, DOWNLOADING | INSTALLING);
        // "carry on": WebView2 is there now, or the copy the app was waiting for is done
        s.installed = status == DONE && (!s.removing || s.auto);
        s.installed
    });
    let _ = InvalidateRect(Some(hwnd), None, false);
    if close_now {
        let _ = DestroyWindow(hwnd);
        return;
    }
    // a finished job leaves only the way out; a failed one can be tried again
    let free = !matches!(status, DOWNLOADING | INSTALLING);
    let again = status == FAILED && STATE.with_borrow(|s| s.as_ref().is_some_and(|s| !s.removing));
    for (id, on) in [(PRIMARY, again), (CLOSE, free)] {
        if let Ok(b) = GetDlgItem(Some(hwnd), id) {
            let _ = EnableWindow(b, on);
            if on && id == CLOSE {
                let _ = SetFocus(Some(b));
            }
        }
    }
    // the copy can't be retried from here, so a greyed out "Hang on" would only mislead
    if status == FAILED && STATE.with_borrow(|s| s.as_ref().is_some_and(|s| s.auto)) {
        let px =
            |n: i32| STATE.with_borrow(|s| s.as_ref().map_or(n, |s| (n as f32 * s.scale) as i32));
        if let Ok(b) = GetDlgItem(Some(hwnd), PRIMARY) {
            let _ = ShowWindow(b, SW_HIDE);
        }
        if let Ok(b) = GetDlgItem(Some(hwnd), CLOSE) {
            let _ = SetWindowPos(b, None, px(56), px(336), 0, 0, SWP_NOSIZE | SWP_NOZORDER);
        }
    }
}

unsafe extern "system" fn procedure(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let busy = || STATE.with_borrow(|s| s.as_ref().is_some_and(|s| s.busy));
    match message {
        WM_PAINT => paint(hwnd),
        WM_ERASEBKGND => return LRESULT(1),
        WM_DRAWITEM => button(&*(lparam.0 as *const DRAWITEMSTRUCT)),
        WM_COMMAND if wparam.0 as i32 & 0xffff == PRIMARY => pressed(hwnd),
        WM_COMMAND if wparam.0 as i32 & 0xffff == CLOSE && !busy() => {
            let _ = DestroyWindow(hwnd);
        }
        WM_APP => update(hwnd, wparam.0),
        // there is no title bar: the whole card drags the window
        WM_NCHITTEST => {
            let hit = DefWindowProcW(hwnd, message, wparam, lparam);
            return if hit.0 == HTCLIENT as isize { LRESULT(HTCAPTION as isize) } else { hit };
        }
        WM_CLOSE if busy() => {}
        WM_DESTROY => PostQuitMessage(0),
        _ => return DefWindowProcW(hwnd, message, wparam, lparam),
    }
    LRESULT(0)
}

/// Show the screen until it is closed. `true` means WebView2 is now installed: carry on.
/// `check` asks whether it is there; a `sandbox` downloads and checks it but never installs.
pub fn show(screen: Screen, language: Option<String>, sandbox: bool, check: fn() -> bool) -> bool {
    let indonesian = match language.as_deref() {
        Some(l) => l == "id",
        None => unsafe { GetUserDefaultUILanguage() & 0x3ff == 0x21 },
    };
    let auto = matches!(screen, Screen::Move(_));
    let (words, remove) = match screen {
        Screen::Setup => (words(indonesian, false), None),
        Screen::App => (app_words(indonesian), None),
        Screen::Remove(job) => (words(indonesian, true), Some(job)),
        Screen::Move(job) => (move_words(indonesian), Some(job)),
    };
    let removing = remove.is_some();
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let scale = GetDpiForSystem() as f32 / 96.0;
        let px = |n: i32| (n as f32 * scale) as i32;
        let (title, go, close) =
            (HSTRING::from(words.title), HSTRING::from(words.go), HSTRING::from(words.close));
        STATE.set(Some(State {
            words,
            status: 0,
            sandbox,
            remove,
            removing,
            auto,
            check,
            busy: false,
            installed: false,
            scale,
        }));

        let instance = GetModuleHandleW(None).ok().map(Into::into);
        let class = w!("LantunSetupNoWebView2");
        RegisterClassW(&WNDCLASSW {
            lpfnWndProc: Some(procedure),
            hInstance: instance.unwrap_or_default(),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            lpszClassName: class,
            ..Default::default()
        });
        let (w, h) = (px(640), px(420));
        let (x, y) =
            ((GetSystemMetrics(SM_CXSCREEN) - w) / 2, (GetSystemMetrics(SM_CYSCREEN) - h) / 2);
        let Ok(hwnd) = CreateWindowExW(
            WS_EX_APPWINDOW,
            class,
            &title,
            WS_POPUP | WS_CLIPCHILDREN,
            x,
            y,
            w,
            h,
            None,
            None,
            instance,
            None,
        ) else {
            return false;
        };
        let round = DWMWCP_ROUND;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            &round as *const _ as *const _,
            size_of_val(&round) as u32,
        );
        // and without the thin line Windows 11 draws around it
        let no_border = DWMWA_COLOR_NONE;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_BORDER_COLOR,
            &no_border as *const _ as *const _,
            size_of_val(&no_border) as u32,
        );
        let style = WS_CHILD | WS_VISIBLE | WS_TABSTOP | WINDOW_STYLE(BS_OWNERDRAW as u32);
        let mut first = None;
        for (id, label, left, width) in [(PRIMARY, &go, 56, 216), (CLOSE, &close, 280, 148)] {
            let made = CreateWindowExW(
                Default::default(),
                w!("BUTTON"),
                label,
                style,
                px(left),
                px(336),
                px(width),
                px(52),
                Some(hwnd),
                Some(HMENU(id as usize as *mut _)),
                instance,
                None,
            );
            first = first.or(made.ok());
        }
        let _ = ShowWindow(hwnd, SW_SHOW);
        let _ = SetForegroundWindow(hwnd);
        if let Some(b) = first {
            let _ = SetFocus(Some(b));
        }
        if auto {
            pressed(hwnd);
        }
        let mut message = MSG::default();
        while GetMessageW(&mut message, None, 0, 0).as_bool() {
            if !IsDialogMessageW(hwnd, &message).as_bool() {
                let _ = TranslateMessage(&message);
                DispatchMessageW(&message);
            }
        }
    }
    STATE.take().is_some_and(|s| s.installed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_unsigned_download_is_refused() {
        let file = std::env::temp_dir().join(format!("lantun-unsigned-{}.exe", std::process::id()));
        std::fs::write(&file, b"MZ not really a program").unwrap();
        assert!(!signed(&file));
        let _ = std::fs::remove_file(file);
    }
}
