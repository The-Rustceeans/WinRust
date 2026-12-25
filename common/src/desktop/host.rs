//! Desktop window topology, WinRust desktop discovery, wallpaper host lookup and z-order helpers.
use std::{collections::HashSet, ptr};
use windows_sys::{
    core::BOOL,
    Win32::{
        Foundation::{HWND, LPARAM},
        UI::WindowsAndMessaging::{
            EnumWindows, FindWindowExW, GW_HWNDNEXT, GetClassNameW, GetPropW, GetWindow, GetWindowTextW,
            GetWindowThreadProcessId, HWND_BOTTOM, HWND_MESSAGE, PostMessageW, RegisterWindowMessageW,
            SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SetWindowPos,
        },
    },
};

pub const DESKTOP_PROP: &str = "WinRustDesktop";
pub const RAISED_DESKTOP_BUILD: u32 = 26100;

/// How Windows arranges the desktop and wallpaper host (`WorkerW`) layers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DesktopTopology {
    ClassicWorkerW,
    Raised,
}

pub fn desktop_topology_for_build(build: u32) -> DesktopTopology {
    if build >= RAISED_DESKTOP_BUILD { DesktopTopology::Raised } else { DesktopTopology::ClassicWorkerW }
}

pub fn desktop_topology() -> DesktopTopology {
    desktop_topology_for_build(crate::windows_build())
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

fn exe_basename(path: &str) -> &str {
    path.rsplit(['\\', '/']).next().unwrap_or(path)
}

pub fn is_winrust_desktop_title(title: &str) -> bool {
    title == "rs-desktop"
}

pub fn is_winrust_desktop_exe(path: &str) -> bool {
    exe_basename(path).eq_ignore_ascii_case("rust-explorer.exe")
}

pub fn is_shell_app_runtime_exe(path: &str) -> bool {
    exe_basename(path).eq_ignore_ascii_case("ShellAppRuntime.exe")
}

pub fn is_live_wallpaper_exe(name: &str) -> bool {
    let base = exe_basename(name);
    ["wallpaper64.exe", "wallpaper32.exe", "lively.exe"].iter().any(|k| base.eq_ignore_ascii_case(k))
}

/// The desktop itself (Explorer's, or the rust-explorer one, which also registers as "Progman") must never be minimized.
pub(super) fn is_desktop(h: HWND) -> bool {
    let mut cls = [0u16; 32];
    let n = unsafe { GetClassNameW(h, cls.as_mut_ptr(), cls.len() as i32) } as usize;
    is_desktop_class(&String::from_utf16_lossy(&cls[..n]))
}

pub(super) fn is_desktop_class(c: &str) -> bool {
    matches!(c, "Progman" | "WorkerW")
}

fn window_pid(h: HWND) -> u32 {
    let mut pid = 0u32;
    unsafe { GetWindowThreadProcessId(h, &mut pid) };
    pid
}

fn window_title(h: HWND) -> String {
    let mut buf = [0u16; 128];
    let n = unsafe { GetWindowTextW(h, buf.as_mut_ptr(), buf.len() as i32) }.max(0) as usize;
    String::from_utf16_lossy(&buf[..n])
}

fn window_exe_path(h: HWND) -> Option<String> {
    let pid = window_pid(h);
    (pid != 0).then(|| crate::proc::exe_path(pid)).flatten()
}

/// Finds the WinRust desktop window (`Progman` marked by property, title or executable).
pub fn find_winrust_desktop() -> HWND {
    let progman = wide("Progman");
    let prop = wide(DESKTOP_PROP);
    let mut cur: HWND = ptr::null_mut();
    loop {
        cur = unsafe { FindWindowExW(ptr::null_mut(), cur, progman.as_ptr(), ptr::null()) };
        if cur.is_null() {
            return ptr::null_mut();
        }
        let marked = unsafe { !GetPropW(cur, prop.as_ptr()).is_null() };
        if marked || is_winrust_desktop_title(&window_title(cur)) || window_exe_path(cur).is_some_and(|p| is_winrust_desktop_exe(&p)) {
            return cur;
        }
    }
}

/// Finds the `WorkerW` wallpaper host for `progman` (Windows 11 24H2+ raised child first, else classic sibling after `SHELLDLL_DefView`).
pub fn find_wallpaper_host(progman: HWND) -> HWND {
    if progman.is_null() {
        return ptr::null_mut();
    }
    let workerw = wide("WorkerW");
    let child = unsafe { FindWindowExW(progman, ptr::null_mut(), workerw.as_ptr(), ptr::null()) };
    if !child.is_null() {
        return child;
    }
    struct Search<'a> {
        defview: &'a [u16],
        workerw: &'a [u16],
        found: HWND,
    }
    unsafe extern "system" fn cb(top: HWND, lp: LPARAM) -> BOOL {
        let s = unsafe { &mut *(lp as *mut Search<'_>) };
        let dv = unsafe { FindWindowExW(top, ptr::null_mut(), s.defview.as_ptr(), ptr::null()) };
        if !dv.is_null() {
            let ww = unsafe { FindWindowExW(ptr::null_mut(), top, s.workerw.as_ptr(), ptr::null()) };
            if !ww.is_null() {
                s.found = ww;
                return 0;
            }
        }
        1
    }
    let defview = wide("SHELLDLL_DefView");
    let mut search = Search { defview: &defview, workerw: &workerw, found: ptr::null_mut() };
    unsafe { EnumWindows(Some(cb), &mut search as *mut _ as LPARAM) };
    search.found
}

/// True when `upper` sits above `lower` in z-order.
pub fn is_window_above(upper: HWND, lower: HWND) -> bool {
    if upper.is_null() || lower.is_null() || upper == lower {
        return false;
    }
    let mut cur = upper;
    for _ in 0..4096 {
        cur = unsafe { GetWindow(cur, GW_HWNDNEXT) };
        if cur.is_null() {
            return false;
        }
        if cur == lower {
            return true;
        }
    }
    false
}

/// Pushes any `ShellAppRuntime.exe` `Progman` window sitting above `anchor` down to the bottom of z-order.
pub fn sink_shell_app_runtime_below(anchor: HWND) {
    if anchor.is_null() {
        return;
    }
    let progman = wide("Progman");
    let mut targets = Vec::new();
    let mut cur: HWND = ptr::null_mut();
    loop {
        cur = unsafe { FindWindowExW(ptr::null_mut(), cur, progman.as_ptr(), ptr::null()) };
        if cur.is_null() {
            break;
        }
        if cur != anchor
            && window_exe_path(cur).is_some_and(|p| is_shell_app_runtime_exe(&p))
            && is_window_above(cur, anchor)
        {
            targets.push(cur);
        }
    }
    for h in targets {
        unsafe { SetWindowPos(h, HWND_BOTTOM, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE) };
    }
}

/// Posts `TaskbarCreated` to every top-level and message-only window belonging to a running live-wallpaper app.
pub fn notify_wallpaper_apps_shell_ready() -> usize {
    let msg = unsafe { RegisterWindowMessageW(wide("TaskbarCreated").as_ptr()) };
    if msg == 0 {
        return 0;
    }
    let pids: HashSet<u32> = crate::proc::list().into_iter().filter(|(_, n)| is_live_wallpaper_exe(n)).map(|(p, _)| p).collect();
    if pids.is_empty() {
        return 0;
    }
    struct Notify<'a> {
        pids: &'a HashSet<u32>,
        msg: u32,
        count: usize,
    }
    unsafe extern "system" fn cb(h: HWND, lp: LPARAM) -> BOOL {
        let n = unsafe { &mut *(lp as *mut Notify<'_>) };
        if n.pids.contains(&window_pid(h)) && unsafe { PostMessageW(h, n.msg, 0, 0) } != 0 {
            n.count += 1;
        }
        1
    }
    let mut state = Notify { pids: &pids, msg, count: 0 };
    unsafe { EnumWindows(Some(cb), &mut state as *mut _ as LPARAM) };
    let mut cur: HWND = ptr::null_mut();
    loop {
        cur = unsafe { FindWindowExW(HWND_MESSAGE, cur, ptr::null(), ptr::null()) };
        if cur.is_null() {
            break;
        }
        if pids.contains(&window_pid(cur)) && unsafe { PostMessageW(cur, msg, 0, 0) } != 0 {
            state.count += 1;
        }
    }
    state.count
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DestroyWindow, HWND_TOP, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_POPUP,
    };

    #[test]
    fn topology_matches_windows_build() {
        assert_eq!(desktop_topology_for_build(0), DesktopTopology::ClassicWorkerW);
        assert_eq!(desktop_topology_for_build(19045), DesktopTopology::ClassicWorkerW);
        assert_eq!(desktop_topology_for_build(22631), DesktopTopology::ClassicWorkerW);
        assert_eq!(desktop_topology_for_build(26099), DesktopTopology::ClassicWorkerW);
        assert_eq!(desktop_topology_for_build(26100), DesktopTopology::Raised);
        assert_eq!(desktop_topology_for_build(26200), DesktopTopology::Raised);
        assert_eq!(desktop_topology_for_build(26300), DesktopTopology::Raised);
    }

    #[test]
    fn winrust_desktop_title_and_exe_matchers() {
        assert!(is_winrust_desktop_title("rs-desktop"));
        assert!(!is_winrust_desktop_title("RS-Desktop"));
        assert!(!is_winrust_desktop_title("rs-desktop "));
        assert!(!is_winrust_desktop_title("Program Manager"));
        assert!(!is_winrust_desktop_title(""));

        assert!(is_winrust_desktop_exe("rust-explorer.exe"));
        assert!(is_winrust_desktop_exe("RUST-EXPLORER.EXE"));
        assert!(is_winrust_desktop_exe(r"C:\Program Files\rust-explorer\rust-explorer.exe"));
        assert!(is_winrust_desktop_exe("C:/Program Files/rust-explorer/Rust-Explorer.Exe"));
        assert!(!is_winrust_desktop_exe(r"C:\Program Files\rust-explorer\not-rust-explorer.exe"));
        assert!(!is_winrust_desktop_exe("rust-explorer.exe.bak"));
        assert!(!is_winrust_desktop_exe("explorer.exe"));
        assert!(!is_winrust_desktop_exe(""));
    }

    #[test]
    fn shell_app_runtime_and_live_wallpaper_exe_matchers() {
        assert!(is_shell_app_runtime_exe("ShellAppRuntime.exe"));
        assert!(is_shell_app_runtime_exe("shellappruntime.exe"));
        assert!(is_shell_app_runtime_exe(r"C:\Windows\SystemApps\ShellAppRuntime\ShellAppRuntime.exe"));
        assert!(is_shell_app_runtime_exe("C:/Windows/ShellAppRuntime.EXE"));
        assert!(!is_shell_app_runtime_exe(r"C:\Windows\not-ShellAppRuntime.exe"));
        assert!(!is_shell_app_runtime_exe("ShellAppRuntime.exe.bak"));
        assert!(!is_shell_app_runtime_exe(""));

        assert!(is_live_wallpaper_exe("wallpaper64.exe"));
        assert!(is_live_wallpaper_exe("WALLPAPER32.EXE"));
        assert!(is_live_wallpaper_exe("Lively.exe"));
        assert!(is_live_wallpaper_exe(r"C:\Program Files (x86)\Steam\steamapps\common\wallpaper_engine\wallpaper64.exe"));
        assert!(is_live_wallpaper_exe("D:/Apps/Lively/lively.exe"));
        assert!(!is_live_wallpaper_exe("wallpaper64.exe.bak"));
        assert!(!is_live_wallpaper_exe("not-wallpaper64.exe"));
        assert!(!is_live_wallpaper_exe("rs-wallpaper.exe"));
        assert!(!is_live_wallpaper_exe(""));
    }

    struct TestWindow(HWND);

    impl TestWindow {
        fn hidden_static() -> Self {
            let cls = wide("STATIC");
            let h = unsafe {
                CreateWindowExW(
                    WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
                    cls.as_ptr(),
                    ptr::null(),
                    WS_POPUP,
                    -32000,
                    -32000,
                    1,
                    1,
                    ptr::null_mut(),
                    ptr::null_mut(),
                    ptr::null_mut(),
                    ptr::null(),
                )
            };
            assert!(!h.is_null(), "CreateWindowExW failed");
            Self(h)
        }
    }

    impl Drop for TestWindow {
        fn drop(&mut self) {
            if !self.0.is_null() {
                unsafe { DestroyWindow(self.0) };
            }
        }
    }

    #[test]
    fn is_window_above_reflects_z_order() {
        let a = TestWindow::hidden_static();
        let b = TestWindow::hidden_static();
        let flags = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE;

        unsafe {
            assert_ne!(SetWindowPos(a.0, HWND_TOP, 0, 0, 0, 0, flags), 0);
            assert_ne!(SetWindowPos(b.0, a.0, 0, 0, 0, 0, flags), 0);
        }
        assert!(is_window_above(a.0, b.0));
        assert!(!is_window_above(b.0, a.0));
        assert!(!is_window_above(a.0, a.0));
        assert!(!is_window_above(ptr::null_mut(), b.0));
        assert!(!is_window_above(a.0, ptr::null_mut()));

        unsafe {
            assert_ne!(SetWindowPos(a.0, b.0, 0, 0, 0, 0, flags), 0);
        }
        assert!(is_window_above(b.0, a.0));
        assert!(!is_window_above(a.0, b.0));
    }
}
