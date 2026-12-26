//! Startup guards for `overlay()`: one watchdog per session, and the elevated topbar started through its task.

use crate::shell::{bar_up, find_exe, log, wide};
use crate::{NO_WINDOW, quiet};
use std::os::windows::process::CommandExt;
use windows_sys::Win32::{
    Foundation::HWND,
    UI::WindowsAndMessaging::{FindWindowW, IsWindowVisible, SendMessageTimeoutW, SMTO_ABORTIFHUNG, SMTO_ERRORONEXIT, WM_NULL},
};

pub(crate) fn desktop_window() -> HWND {
    unsafe { FindWindowW(wide("Progman").as_ptr(), wide("rs-desktop").as_ptr()) }
}

/// A hidden Progman counts as present for respawn, but not for ending Explorer (#3356).
/// rust-explorer creates it before loading the desktop and only shows it after WM_CREATE.
#[derive(Default)]
pub(crate) struct Handoff {
    desktop: isize,
    stable: u8,
}

impl Handoff {
    pub(crate) fn ready(&mut self) -> bool {
        let h = desktop_window();
        let visible = !h.is_null() && bar_up() && unsafe { IsWindowVisible(h) != 0 };
        self.observe(h as isize, visible, || unsafe {
            // Bound the probe so a stalled desktop cannot stall the topbar watchdog too.
            SendMessageTimeoutW(h, WM_NULL, 0, 0, SMTO_ABORTIFHUNG | SMTO_ERRORONEXIT, 250, std::ptr::null_mut()) != 0
        })
    }

    fn observe(&mut self, desktop: isize, visible: bool, responds: impl FnOnce() -> bool) -> bool {
        if desktop != self.desktop {
            self.desktop = desktop;
            self.stable = 0;
        }
        self.stable = if visible && responds() { self.stable.saturating_add(1) } else { 0 };
        self.stable >= 3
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

#[cfg(test)]
mod tests {
    use super::Handoff;

    #[test]
    fn hidden_desktop_never_counts_and_is_not_probed() {
        let mut handoff = Handoff::default();
        for _ in 0..4 {
            assert!(!handoff.observe(1, false, || panic!("hidden desktop probed")));
        }
        assert!(!handoff.observe(1, true, || true));
        assert!(!handoff.observe(1, true, || true));
        assert!(handoff.observe(1, true, || true));
    }

    #[test]
    fn timeout_lost_visibility_or_replacement_resets_the_streak() {
        for (window, visible, responds) in [(1, true, false), (1, false, true), (2, true, true)] {
            let mut handoff = Handoff::default();
            assert!(!handoff.observe(1, true, || true));
            assert!(!handoff.observe(1, true, || true));
            assert!(!handoff.observe(window, visible, || responds));
            // Only a new, ready window counts the third poll as its first success.
            if window == 1 { assert!(!handoff.observe(window, true, || true)); }
            assert!(!handoff.observe(window, true, || true));
            assert!(handoff.observe(window, true, || true));
        }
    }
}
