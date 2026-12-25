use crate::autostart::{autostart, launch};
use crate::overlay::{start_app_runtime, start_shell_explorer};
use crate::restarts::Restarts;
use crate::{NO_WINDOW, quiet};
use std::{os::windows::process::CommandExt, path::{Path, PathBuf}, ptr, thread, time::{Duration, Instant}};
use windows_sys::{
    core::BOOL,
    Win32::{
        Foundation::{HWND, LPARAM, RECT},
        UI::{Input::KeyboardAndMouse::{MOD_NOREPEAT, RegisterHotKey}, WindowsAndMessaging::*},
    },
};

pub(crate) fn wide(s: &str) -> Vec<u16> { s.encode_utf16().chain([0]).collect() }

pub(crate) fn dir() -> PathBuf { std::env::current_exe().ok().and_then(|e| e.parent().map(|p| p.to_path_buf())).unwrap_or_default() }

fn program_files() -> PathBuf {
    PathBuf::from(std::env::var("ProgramFiles").unwrap_or_else(|_| r"C:\Program Files".into()))
}

/// An exe next to us, else the one the topbar plugin installed (the rust-explorer plugin keeps only its own files in its folder).
pub(crate) fn find_exe(name: &str) -> PathBuf {
    let own = dir().join(name);
    if own.exists() { return own; }
    program_files().join("topbar").join(name)
}

/// Finds `rust-explorer.exe` next to `rs-shell.exe`, else in its Program Files folder, else in topbar's folder.
pub(crate) fn find_explorer(own_dir: &Path, program_files: &Path) -> Option<PathBuf> {
    [
        own_dir.join("rust-explorer.exe"),
        program_files.join("rust-explorer").join("rust-explorer.exe"),
        program_files.join("topbar").join("rust-explorer.exe"),
    ]
    .into_iter()
    .find(|p| p.is_file())
}

pub(crate) fn find_explorer_exe() -> Option<PathBuf> {
    find_explorer(&dir(), &program_files())
}

pub(crate) fn bar_up() -> bool { unsafe { !FindWindowW(wide("topbar").as_ptr(), std::ptr::null()).is_null() } }

/// Explorer is not the shell, so the dialogs it normally places (Windows' "How do you want to open this file?" chooser,
/// Properties, ...) can be created at (0,0) or off the monitor and get clipped (#191). Pull a shown top-level window back
/// inside its monitor when it sticks out. Small windows only, so a maximized or full-screen one is never touched.
unsafe fn keep_inside(h: HWND) {
    use windows_sys::Win32::Graphics::Gdi::{GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST, MONITOR_DEFAULTTONULL};
    unsafe {
        if h.is_null() || IsWindowVisible(h) == 0 || IsIconic(h) != 0 || IsZoomed(h) != 0 { return; }
        if GetAncestor(h, GA_ROOT) != h { return; } // top-level only: a child's rectangle is relative to its parent
        let mut r: RECT = std::mem::zeroed();
        if GetWindowRect(h, &mut r) == 0 || r.right <= r.left || r.bottom <= r.top { return; }
        // not on any monitor at all = parked there on purpose; a tool or no-activate window (bars, popups sliding in) is no dialog
        if MonitorFromWindow(h, MONITOR_DEFAULTTONULL).is_null() { return; }
        if GetWindowLongW(h, GWL_EXSTYLE) as u32 & (WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE) != 0 { return; }
        let mut mi: MONITORINFO = std::mem::zeroed();
        mi.cbSize = size_of::<MONITORINFO>() as u32;
        if GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), &mut mi) == 0 { return; }
        let a = mi.rcWork;
        if r.right - r.left > a.right - a.left || r.bottom - r.top > a.bottom - a.top { return; } // bigger than the screen: not a stray dialog
        let x = r.left.min(a.right - (r.right - r.left)).max(a.left);
        let y = r.top.min(a.bottom - (r.bottom - r.top)).max(a.top);
        if (x, y) != (r.left, r.top) {
            SetWindowPos(h, ptr::null_mut(), x, y, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
        }
    }
}

/// Keeps stray dialogs on screen for sessions without Explorer. A WinEvent hook, not a poll: nothing runs until a window
/// shows, and only that window is looked at. Installed on its own thread, which pumps the messages the hook needs.
pub(crate) fn watch_stray_windows() {
    use windows_sys::Win32::UI::Accessibility::SetWinEventHook;
    unsafe extern "system" fn on_show(_hook: *mut std::ffi::c_void, _event: u32, h: HWND, id_object: i32, id_child: i32, _thread: u32, _time: u32) {
        if id_object == OBJID_WINDOW && id_child == CHILDID_SELF as i32 { unsafe { keep_inside(h) }; }
    }
    thread::spawn(|| unsafe {
        SetWinEventHook(EVENT_OBJECT_SHOW, EVENT_OBJECT_SHOW, ptr::null_mut(), Some(on_show), 0, 0, WINEVENT_OUTOFCONTEXT);
        let mut m: MSG = std::mem::zeroed();
        while winrust_common::msg::next(&mut m) { TranslateMessage(&m); DispatchMessageW(&m); }
    });
}

/// A minimized window left on screen (or minimized before the hide setting was applied) shows as a caption stub on
/// the desktop: park it where Windows itself parks hidden minimized windows.
unsafe extern "system" fn park(h: HWND, _: LPARAM) -> BOOL {
    unsafe {
        if IsWindowVisible(h) != 0 && IsIconic(h) != 0 {
            let mut r: RECT = std::mem::zeroed();
            GetWindowRect(h, &mut r);
            if r.left > -30000 { SetWindowPos(h, ptr::null_mut(), -32000, -32000, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE); }
        }
        1
    }
}

/// HKCU\Control Panel\Desktop\WallPaper through the registry API: `reg query` prints in the OEM code page, which garbled
/// non-ASCII paths (a Cyrillic user name), and REG_EXPAND_SZ came back unexpanded.
/// Shell mode only: without explorer's transcoder the system desktop paints only BMP. Next to Explorer (`--overlay`) the
/// system wallpaper is never touched: Explorer shows the original itself.
pub(crate) fn set_wallpaper() {
    let Some(path) = winrust_common::wallpaper::bmp(false) else { return };
    unsafe { SystemParametersInfoW(0x14, 0, wide(&path.to_string_lossy()).as_ptr() as _, 0) }; // SPI_SETDESKWALLPAPER
}

/// Appends a line to %LOCALAPPDATA%\rs-shell\log.txt: a shell has no console, so this is the only way to see what it did.
pub(crate) fn log(msg: &str) {
    use std::io::Write;
    let Ok(base) = std::env::var("LOCALAPPDATA") else { return };
    let dir = PathBuf::from(base).join("rs-shell");
    let _ = std::fs::create_dir_all(&dir);
    let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(dir.join("log.txt")) { let _ = writeln!(f, "[{t}] {msg}"); }
}

pub(crate) fn run_shell() {
    unsafe { windows_sys::Win32::System::Console::FreeConsole() };
    log("start");
    start_app_runtime();
    watch_stray_windows(); // Explorer is gone here: keep its dialogs (the "open this file" chooser) on screen (#191)
    // without explorer a minimized window is drawn as a little caption stub on the desktop (apps started with
    // --minimized left grey rectangles over the icons): hide them, the bar lists the windows anyway
    let mut mm = MINIMIZEDMETRICS { cbSize: size_of::<MINIMIZEDMETRICS>() as u32, iWidth: 0, iHorzGap: 0, iVertGap: 0, iArrange: ARW_HIDE };
    unsafe { SystemParametersInfoW(SPI_SETMINIMIZEDMETRICS, mm.cbSize, &mut mm as *mut _ as _, 0) };
    // the desktop is blank without explorer: repaint the user's wallpaper (again below, once the session has settled)
    thread::spawn(set_wallpaper); // the first conversion takes a second or two; do not hold up autostart
    // the desktop first: with no explorer the screen stays black until it is up
    let desktop = find_explorer_exe().unwrap_or_else(|| dir().join("rust-explorer.exe"));
    let desktop_up = crate::overlay_boot::desktop_up;
    log(&format!("desktop exe {} exists={} up={}", desktop.display(), desktop.exists(), desktop_up()));
    if desktop.exists() && !desktop_up() { let ok = winrust_common::launch::executable_args(&desktop, &["--desktop"]); log(&format!("desktop spawn (user token) -> {ok}")); }
    if desktop.exists() || desktop_up() { crate::overlay_boot::wait_for_desktop_ready(Duration::from_secs(3)); }
    let list = autostart();
    log(&format!("autostart: {} entries", list.len()));
    for c in list { launch(&c); }
    crate::runonce::start_hkcu_run_once(true);
    thread::sleep(Duration::from_secs(4)); // topbar may already have been started by its own Run entry
    set_wallpaper();
    // no bar yet (its logon task is gone in user mode): start it and its hotkey helper from our folder, with our normal rights
    if !bar_up() { log(&format!("topbar spawn -> {:?}", quiet(find_exe("topbar.exe")).spawn().map(|_| ()))); }
    let hotkeys = find_exe("reshell.exe"); // lives in topbar's folder, not ours
    if hotkeys.exists() { log(&format!("reshell spawn -> {:?}", quiet(&hotkeys).spawn().map(|_| ()))); }
    // the supervisor runs on its own thread; this one owns the hotkeys (RegisterHotKey needs the thread's message loop)
    thread::spawn(supervise);
    hotkey_loop();
}

/// Nothing the system accepted for a hotkey slot yet (a packed shortcut is at most 0x000F_FFFF: `Shortcut::pack` keeps
/// 4 bits of modifiers and 16 of virtual key).
pub(crate) const NEVER_APPLIED: u32 = u32::MAX;

/// Whether a hotkey slot whose last *accepted* shortcut is `applied` must try `want` again (`false` = the system already
/// holds that shortcut). `applied` is what `RegisterHotKey` accepted, never merely what was requested: when the overlay
/// starts next to an Explorer that is still the shell, Explorer holds Win+D and Win+E, so `RegisterHotKey` fails with
/// ERROR_HOTKEY_ALREADY_REGISTERED (1409, seen on Windows 11 26300). The overlay ends Explorer shortly after, so the 30 s
/// timer has to try again instead of treating the failed call as done (#1829).
pub(crate) fn wants_hotkey(applied: u32, want: u32) -> bool {
    applied != want
}

/// The state to keep after one try: the shortcut the system accepted (`ok`), else the one applied before, so the next
/// tick retries. A disabled shortcut needs no `RegisterHotKey` call and counts as accepted.
pub(crate) fn hotkey_applied(applied: u32, want: u32, ok: bool) -> u32 {
    if ok { want } else { applied }
}

/// Show desktop (default Win+D) and the file manager (Win+E) for sessions where Explorer is not the shell; the keys are the
/// configurable ones (rust-shortcuts) and follow a change at once. Never returns.
pub(crate) fn hotkey_loop() {
    use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
    use winrust_common::shortcuts::{self as sc, Action};
    use windows_sys::Win32::{Foundation::{LPARAM, WPARAM, HWND as H}, System::LibraryLoader::GetModuleHandleW, UI::Input::KeyboardAndMouse::UnregisterHotKey};
    // what the system accepted per slot, not what was asked for: a failed RegisterHotKey stays pending and is retried on the
    // 30 s timer (once per slot per tick, no faster) until Explorer has let go of Win+D / Win+E
    static APPLIED: [AtomicU32; 2] = [const { AtomicU32::new(NEVER_APPLIED) }; 2];
    unsafe extern "system" fn proc(h: H, m: u32, w: WPARAM, l: LPARAM) -> isize {
        if m == winrust_common::shortcuts::msg() || m == WM_TIMER {
            winrust_common::shortcuts::reload();
            unsafe { sync(h) };
            return 0;
        }
        unsafe { DefWindowProcW(h, m, w, l) }
    }
    unsafe fn sync(h: H) {
        for (idx, (id, a)) in [(1, Action::ShellShowDesktop), (2, Action::ShellOpenFiles)].into_iter().enumerate() {
            let s = sc::get(a);
            let want = s.pack();
            let applied = APPLIED[idx].load(Relaxed);
            if !wants_hotkey(applied, want) {
                continue;
            }
            unsafe { UnregisterHotKey(h, id) };
            // a disabled shortcut needs no call; one still held elsewhere (Explorer while it is the shell) fails and is retried
            let ok = s.is_none() || unsafe { RegisterHotKey(h, id, s.mods | MOD_NOREPEAT, s.vk) } != 0;
            APPLIED[idx].store(hotkey_applied(applied, want, ok), Relaxed);
        }
    }
    unsafe {
        // a top-level window of our own: only those get the "shortcuts changed" broadcast
        let hi = GetModuleHandleW(ptr::null());
        let cls: Vec<u16> = "rs_shell_msg\0".encode_utf16().collect();
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc), hInstance: hi, lpszClassName: cls.as_ptr(), ..std::mem::zeroed() });
        let win = CreateWindowExW(WS_EX_TOOLWINDOW, cls.as_ptr(), ptr::null(), WS_POPUP, 0, 0, 0, 0, ptr::null_mut(), ptr::null_mut(), hi, ptr::null());
        winrust_common::shortcuts::allow_broadcast(win as _);
        SetTimer(win, 1, 30_000, None);
        sync(win);
        let mut m: MSG = std::mem::zeroed();
        while winrust_common::msg::next(&mut m) {
            match (m.message == WM_HOTKEY).then_some(m.wParam) {
                Some(1) => winrust_common::desktop::toggle_shortcut(), // primary-only when the user opted in
                Some(2) => {
                    let fm = find_explorer_exe().unwrap_or_else(|| "explorer.exe".into());
                    let _ = quiet(fm).spawn();
                }
                _ => { TranslateMessage(&m); DispatchMessageW(&m); }
            }
        }
    }
}

/// Keeps topbar alive; if it will not stay up, hands the session to explorer.exe and ends the shell.
pub(crate) fn supervise() {
    let (mut bar, mut misses) = (Restarts::new(Instant::now()), 0);
    loop {
        unsafe { EnumWindows(Some(park), 0) };
        if bar_up() { misses = 0; } else { misses += 1; }
        if misses >= 6 { // ~6 s: the loop ticks every second now
            if !bar.allow(Instant::now()) {
                log("shell: topbar keeps dying, system shell restored");
                // topbar will not stay up: hand the session to explorer so the user is never left with nothing
                let _ = quiet(find_exe("topbar.exe")).arg("--restore").creation_flags(NO_WINDOW).status();
                start_shell_explorer(); // ends ShellAppRuntime first, or Explorer never takes the desktop
                std::process::exit(0);
            }
            log(&format!("topbar respawn -> {:?}", quiet(find_exe("topbar.exe")).spawn().map(|_| ())));
            misses = 0;
        }
        thread::sleep(Duration::from_secs(1));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use winrust_common::shortcuts::{Action, NONE};

    #[test]
    fn a_hotkey_explorer_still_holds_is_retried_until_it_takes() {
        let win_e = Action::ShellOpenFiles.default().pack();
        let mut applied = NEVER_APPLIED;
        // overlay start while Explorer is the shell and holds Win+E: RegisterHotKey fails with error 1409
        assert!(wants_hotkey(applied, win_e));
        applied = hotkey_applied(applied, win_e, false);
        assert_eq!(applied, NEVER_APPLIED, "a failed call must not be remembered as applied");
        // every 30 s tick keeps trying while Explorer runs ...
        for _ in 0..3 {
            assert!(wants_hotkey(applied, win_e), "still pending");
            applied = hotkey_applied(applied, win_e, false);
        }
        // ... and once Explorer has ended, the next tick registers it and the slot then stays quiet
        assert!(wants_hotkey(applied, win_e));
        applied = hotkey_applied(applied, win_e, true);
        assert!(!wants_hotkey(applied, win_e));
        // a shortcut the user changes is tried at once
        let win_d = Action::ShellShowDesktop.default().pack();
        assert!(wants_hotkey(applied, win_d));
        // turning it off unregisters without a RegisterHotKey call (ok) and is not retried
        let off = NONE.pack();
        assert!(wants_hotkey(applied, off));
        applied = hotkey_applied(applied, off, true);
        assert!(!wants_hotkey(applied, off));
        // turning it back on is tried again
        assert!(wants_hotkey(applied, win_e));
        // a shortcut another program now owns keeps its pending state instead of being dropped
        assert_eq!(hotkey_applied(win_e, win_d, false), win_e);
        assert!(wants_hotkey(hotkey_applied(win_e, win_d, false), win_d));
    }
}
