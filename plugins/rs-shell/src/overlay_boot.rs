//! Startup guards for `overlay()`: one watchdog per session, elevated topbar launch, and desktop/wallpaper readiness.

use crate::shell::{bar_up, find_exe, log, wide};
use crate::{NO_WINDOW, quiet};
use std::{
    os::windows::process::CommandExt,
    thread,
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::HWND,
    UI::WindowsAndMessaging::{SMTO_ABORTIFHUNG, SendMessageTimeoutW},
};

/// Finds `rust-explorer`'s desktop `Progman` window (by `WinRustDesktop` property, title, or owning exe).
pub(crate) fn desktop_hwnd() -> HWND {
    winrust_common::desktop::find_winrust_desktop()
}

pub(crate) fn desktop_up() -> bool {
    !desktop_hwnd().is_null()
}

/// Keeps `ShellAppRuntime.exe`'s `Progman` below both our desktop `Progman` and its `WorkerW` wallpaper host.
pub(crate) fn sink_app_runtime_below_desktop() {
    let desktop = desktop_hwnd();
    if desktop.is_null() { return; }
    winrust_common::desktop::sink_shell_app_runtime_below(desktop);
    let host = winrust_common::desktop::find_wallpaper_host(desktop);
    if !host.is_null() {
        winrust_common::desktop::sink_shell_app_runtime_below(host);
    }
}

/// Pre-creates our `WorkerW` wallpaper host (`0x052C`) and sinks `ShellAppRuntime` below our desktop + host.
pub(crate) fn prepare_desktop_for_wallpapers() {
    let progman = desktop_hwnd();
    if progman.is_null() { return; }
    let mut res: usize = 0;
    unsafe { SendMessageTimeoutW(progman, 0x052C, 0xD, 1, SMTO_ABORTIFHUNG, 1000, &mut res) };
    winrust_common::desktop::sink_shell_app_runtime_below(progman);
    let host = winrust_common::desktop::find_wallpaper_host(progman);
    if !host.is_null() {
        winrust_common::desktop::sink_shell_app_runtime_below(host);
    }
}

/// After spawning `ShellAppRuntime.exe`, poll briefly until its `Progman` appears and sink it below our desktop.
pub(crate) fn sink_app_runtime_soon() {
    thread::spawn(|| {
        for _ in 0..20 {
            thread::sleep(Duration::from_millis(250));
            sink_app_runtime_below_desktop();
        }
    });
}

/// Posts `TaskbarCreated` to already-running live-wallpaper apps so they re-attach cleanly after shell handoff (#1232).
pub(crate) fn notify_running_wallpapers() {
    let n = winrust_common::desktop::notify_wallpaper_apps_shell_ready();
    if n > 0 {
        log(&format!("notified running live wallpaper windows: {n}"));
    }
}

/// Waits up to `max` for our desktop `Progman` to appear, then prepares its `WorkerW` and z-order for wallpapers.
pub(crate) fn wait_for_desktop_ready(max: Duration) {
    let deadline = Instant::now() + max;
    loop {
        if desktop_up() {
            prepare_desktop_for_wallpapers();
            return;
        }
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() { return; }
        thread::sleep(left.min(Duration::from_millis(150)));
    }
}

/// One overlay per session: started fast from the user's Run key at logon, while the "rs-overlay" scheduled task
/// (LogonTrigger can lag by 30-60 s) and manual restarts would otherwise run a second watchdog over the same desktop.
pub(crate) fn claim_overlay_singleton() -> bool {
    use std::sync::OnceLock;
    use windows_sys::Win32::{
        Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, GetLastError},
        System::Threading::CreateMutexW,
    };
    static HELD: OnceLock<isize> = OnceLock::new();
    if HELD.get().is_some() { return true; }
    unsafe {
        let h = CreateMutexW(std::ptr::null(), 1, wide("Local\\WinRustRsShellOverlay").as_ptr());
        if h.is_null() { return true; } // cannot create mutex: never block the shell itself from starting
        if GetLastError() == ERROR_ALREADY_EXISTS {
            CloseHandle(h);
            return false;
        }
        let _ = HELD.set(h as isize); // keep the mutex handle open for the life of this process
        true
    }
}

/// Starts the elevated topbar via its registered scheduled task. `rs-shell` runs non-elevated (from HKCU Run), and a
/// non-elevated `rs-shell` can trigger the user's HighestAvailable task without a UAC prompt (verified on this system).
pub(crate) fn start_topbar_fast() {
    if bar_up() { return; }
    let task_ok = quiet("schtasks.exe").args(["/Run", "/TN", "topbar"]).creation_flags(NO_WINDOW).status().map(|s| s.success()).unwrap_or(false);
    log(&format!("topbar scheduled task run -> {task_ok}"));
    if !task_ok && !bar_up() {
        log(&format!("topbar spawn -> {:?}", quiet(find_exe("topbar.exe")).spawn().map(|_| ())));
    }
}
