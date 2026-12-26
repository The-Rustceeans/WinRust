use super::*;
use super::rules::{back_to_own_window, left_for_real};
use windows_sys::Win32::Graphics::Dwm::DWMWA_CLOAKED;

/// How long `fg` has held the front, when it is an ordinary shown window of another program than `w`.
unsafe fn front_of_another_program(w: HWND, fg: HWND) -> Option<u64> {
    let now = now_ms();
    let (was, since) = FS_FRONT.get();
    let since = if was == fg as isize {
        since
    } else {
        FS_FRONT.set((fg as isize, now));
        now
    };
    let (mut mine, mut theirs) = (0u32, 0u32);
    GetWindowThreadProcessId(w, &mut mine);
    GetWindowThreadProcessId(fg, &mut theirs);
    (!fg.is_null() && IsWindowVisible(fg) != 0 && IsIconic(fg) == 0 && theirs != mine).then(|| now.saturating_sub(since))
}

/// True when the foreground window covers whole the monitor of the bar (game, F11 video, presentation).
/// A maximized window does not: the bar's reserved strip keeps it below the bar.
pub(crate) unsafe fn fullscreen_now(bar: HWND) -> bool {
    fullscreen_monitors(bar).iter().any(|&m| m == crate::barmon::rect())
}

/// Working on another screen leaves a fullscreen game in place, but Alt+Esc can lower it without minimizing it.
pub(crate) fn keeps_fullscreen(is_fg: bool, fg_is_desktop: bool, fg_on_its_monitor: bool, covered: bool) -> bool {
    is_fg || (!covered && (fg_is_desktop || !fg_on_its_monitor))
}

unsafe fn desktop_class(w: HWND) -> bool {
    let mut cls = [0u16; 16];
    let n = GetClassNameW(w, cls.as_mut_ptr(), 16).max(0) as usize;
    matches!(String::from_utf16_lossy(&cls[..n]).as_str(), "Progman" | "WorkerW")
}

fn counts_as_cover(
    desktop_class: bool, owned_by_held: bool, same_process_as_bar: bool,
    ex: u32, held_topmost: bool, width: i32, height: i32,
) -> bool {
    if desktop_class {
        return width > 0 && height > 0;
    }
    // Overlays can stay above the game even when it hasn't moved in the Z-order.
    !owned_by_held && !same_process_as_bar
        && (ex & WS_EX_TOPMOST == 0 || held_topmost)
        && ex & (WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT) == 0
        && width >= 32 && height >= 32
}

unsafe fn covered_on_monitor(w: HWND, bar: HWND, monitor: RECT) -> bool {
    let bar_pid = tray::window_pid(bar);
    let held_topmost = GetWindowLongW(w, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST != 0;
    let mut seen = std::collections::HashSet::from([w]); // the Z-order can change during the walk
    let mut above = w;
    loop {
        above = GetWindow(above, GW_HWNDPREV);
        if above.is_null() || !seen.insert(above) {
            return false;
        }
        if above == bar || second::is_bar(above) || IsWindowVisible(above) == 0 || IsIconic(above) != 0 {
            continue;
        }
        let mut cloaked = 0u32;
        DwmGetWindowAttribute(above, DWMWA_CLOAKED as u32, &mut cloaked as *mut _ as *mut _, 4);
        // Use the visible frame so a resize border on the next screen does not count.
        let mut overlap: RECT = zeroed();
        if cloaked != 0 || IntersectRect(&mut overlap, &snap::frame(above), &monitor) == 0 {
            continue;
        }
        let owned = GetWindow(above, GW_OWNER) == w || GetAncestor(above, GA_ROOTOWNER) == w;
        let ex = GetWindowLongW(above, GWL_EXSTYLE) as u32;
        let same_process_as_bar = bar_pid != 0 && tray::window_pid(above) == bar_pid;
        if counts_as_cover(desktop_class(above), owned, same_process_as_bar, ex, held_topmost,
            overlap.right - overlap.left, overlap.bottom - overlap.top) {
            return true;
        }
    }
}

/// Every monitor a fullscreen window covers: the foreground one's, and those of windows seen fullscreen that still are.
pub(crate) unsafe fn fullscreen_monitors(bar: HWND) -> Vec<[i32; 4]> {
    thread_local!(static HELD: RefCell<Vec<isize>> = const { RefCell::new(Vec::new()) });
    let now = fg_covers(bar);
    let fg = GetForegroundWindow();
    let desktop = fg.is_null() || fg == GetShellWindow() || desktop_class(fg);
    let fg_mon = MonitorFromWindow(fg, MONITOR_DEFAULTTONEAREST);
    let mut found: Vec<[i32; 4]> = now.iter().map(|m| [m.left, m.top, m.right, m.bottom]).collect();
    HELD.with_borrow_mut(|held| {
        if now.is_some() && !fg.is_null() && !held.contains(&(fg as isize)) {
            held.push(fg as isize);
        }
        held.retain(|&h| {
            let w = h as HWND;
            let mut cloaked = 0u32;
            if IsWindow(w) == 0 || IsWindowVisible(w) == 0 || IsIconic(w) != 0 {
                return false;
            }
            DwmGetWindowAttribute(w, DWMWA_CLOAKED as u32, &mut cloaked as *mut _ as *mut _, 4);
            let mon = MonitorFromWindow(w, MONITOR_DEFAULTTONEAREST);
            let mut mi: MONITORINFO = zeroed();
            mi.cbSize = size_of::<MONITORINFO>() as u32;
            if GetMonitorInfoW(mon, &mut mi) == 0 { return false; }
            let m = mi.rcMonitor;
            let keep = cloaked == 0 && window_covers_monitor(w, m, GetWindowLongW(w, GWL_STYLE) as u32, IsZoomed(w) != 0)
                && keeps_fullscreen(w == fg, desktop, mon == fg_mon,
                    w != fg && (desktop || mon != fg_mon) && covered_on_monitor(w, bar, m));
            if keep {
                found.push([m.left, m.top, m.right, m.bottom]);
            }
            keep
        });
    });
    found
}

/// A borderless overlay without `WS_EX_APPWINDOW` is a screen-capture overlay rather than a fullscreen
/// game or video: either a topmost tool/layered/DirectComposition (`WS_EX_NOREDIRECTIONBITMAP`) window
/// (including Chromium/Electron overlays like QQ's), or a non-activatable tool backdrop (`WS_EX_TOOLWINDOW
/// | WS_EX_NOACTIVATE`, which some capture tools show before promoting it to topmost).
fn is_capture_overlay(ex: u32) -> bool {
    if ex & WS_EX_APPWINDOW != 0 {
        return false;
    }
    (ex & WS_EX_TOPMOST != 0 && ex & (WS_EX_TOOLWINDOW | WS_EX_LAYERED | WS_EX_NOREDIRECTIONBITMAP) != 0)
        || (ex & WS_EX_TOOLWINDOW != 0 && ex & WS_EX_NOACTIVATE != 0)
}

/// The monitor the foreground window covers whole, if it covers one.
pub(super) unsafe fn fg_covers(bar: HWND) -> Option<RECT> {
    let fg = GetForegroundWindow();
    if fg.is_null() || fg == bar || IsWindowVisible(fg) == 0 {
        return None;
    }
    let mut mi: MONITORINFO = zeroed();
    mi.cbSize = size_of::<MONITORINFO>() as u32;
    if GetMonitorInfoW(MonitorFromWindow(fg, MONITOR_DEFAULTTONEAREST), &mut mi) == 0 { return None; }
    let m = mi.rcMonitor;
    // A fullscreen game brought back with Alt+Tab gets the foreground while still minimized and only then switches the screen
    // over: if the bar stayed on top then, the game lost fullscreen again. The window that was fullscreen counts as such
    // while it comes back, and so does any Direct3D game Windows itself reports as fullscreen.
    let mut quns = 0;
    if windows_sys::Win32::UI::Shell::SHQueryUserNotificationState(&mut quns) >= 0 && quns == 3 {
        return Some(m); // QUNS_RUNNING_D3D_FULL_SCREEN
    }
    if IsIconic(fg) != 0 {
        return (fg as isize == FS_WND.get()).then_some(m);
    }
    let mut cls = [0u16; 64];
    let n = GetClassNameW(fg, cls.as_mut_ptr(), 64).max(0) as usize;
    if matches!(String::from_utf16_lossy(&cls[..n]).as_str(), "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd" | "RustExplorer" | "WinRustClip" | "WinRustBarSettings") {
        return None; // the desktop itself is full size (rs-shell's desktop is a rust-explorer window; a file manager is never "fullscreen")
    }
    // a maximized window that fills the screen under the macOS dock is an app, not a game: the dock decides for itself.
    // Not one that dropped its whole frame, though: that is a browser's video or a player gone full screen
    let style = GetWindowLongW(fg, GWL_STYLE) as u32;
    let zoomed = IsZoomed(fg) != 0;
    let fs = window_covers_monitor(fg, m, style, zoomed) && !(zoomed && mac_dock() && mac::floats() && !bare(style));
    // Screen-capture tools keep their own full-screen overlay (topmost, borderless, usually a tool window) up while
    // the selection is made: the bar sliding away under it flickered (#224) and, for overlays held for the whole
    // capture, the bar sat the capture out and only came back ~1.5 s after it. Keep the bar in place for them.
    // Known exes first (portable builds rename the exe, so Sniplite is matched by its file-name prefix), then any
    // borderless topmost tool/layered/DirectComposition window: a fullscreen game or video is none of these while covering the screen.
    let exe = if fs { exe_of(fg).to_lowercase() } else { String::new() };
    let file = exe.rsplit('\\').next().unwrap_or("");
    let capture = file.starts_with("sniplite")
        || [
            "snippingtool.exe", "screenclippinghost.exe", "snipaste.exe", "pixpin.exe", "fscapture.exe",
            "greenshot.exe", "sharex.exe", "screentogif.exe", "flameshot.exe", "winshuncapture.exe",
            "picpick.exe",
        ].contains(&file);
    let exs = GetWindowLongW(fg, GWL_EXSTYLE) as u32;
    // QQ's screenshot overlay and its layers: topmost, no taskbar button, styles change while selecting (#2566)
    let qq_shot = file == "qq.exe"
        && exs & WS_EX_TOPMOST != 0 && exs & WS_EX_APPWINDOW == 0
        && (exs & (WS_EX_TOOLWINDOW | WS_EX_LAYERED) != 0
            || !GetWindow(fg, GW_OWNER).is_null() || exs & 0x0020_0000 != 0 || style & WS_CAPTION != WS_CAPTION);
    if capture || is_capture_overlay(exs) || qq_shot {
        return None;
    }
    if fs {
        FS_WND.set(fg as isize);
    }
    fs.then_some(m)
}

/// A game switching into fullscreen leaves the screen without any foreground window for a moment, again and again until it
/// settles: the bar must not come back in that moment (it would land on top and knock the game out of fullscreen, which then
/// tries again, in a loop). So the bar returns only once fullscreen has been gone for 1.5 s without a break.
pub(super) unsafe fn fs_settled(now_fs: bool) -> bool {
    if now_fs {
        FS_OFF.set(0);
        return true;
    }
    if !FULLSCREEN.load(Relaxed) {
        return false;
    }
    if now_ms().saturating_sub(FS_LEFT.get()) < 1500 {
        FS_OFF.set(0);
        return false;
    }
    // the same window back with a frame (video left fullscreen) or gone: no game switching, no wait (#269)
    let w = FS_WND.get() as HWND;
    let fg = GetForegroundWindow();
    if !w.is_null() && (IsWindow(w) == 0 || (fg == w && IsIconic(w) == 0 && !bare(GetWindowLongW(w, GWL_STYLE) as u32))) {
        FS_OFF.set(0);
        return false;
    }
    // minimized or hidden, and another program's window has held the front for a moment: the user left it, no waiting (a
    // game that only switches modes keeps its window shown)
    let w_hidden = !w.is_null() && IsWindowVisible(w) == 0;
    let front = front_of_another_program(w, fg);
    if !w.is_null() && left_for_real(IsIconic(w) != 0 || w_hidden, front.is_some(), front.unwrap_or(0)) {
        FS_OFF.set(0);
        return false;
    }
    // Telegram's viewer hides and its chat window takes the front back inside the same process (#2003): no waiting
    if w_hidden && !fg.is_null() && fg != w {
        let (mut mine, mut theirs) = (0u32, 0u32);
        GetWindowThreadProcessId(w, &mut mine);
        GetWindowThreadProcessId(fg, &mut theirs);
        if mine != 0 && mine == theirs {
            let fg_ex = GetWindowLongW(fg, GWL_EXSTYLE) as u32;
            let tool = fg_ex & WS_EX_TOOLWINDOW != 0 && fg_ex & WS_EX_APPWINDOW == 0;
            if !tool && back_to_own_window(w_hidden, true, IsWindowVisible(fg) != 0, IsIconic(fg) != 0, covers_own_monitor(fg)) {
                FS_OFF.set(0);
                return false;
            }
        }
    }
    let now = now_ms();
    if FS_OFF.get() == 0 {
        FS_OFF.set(now);
    }
    if now.saturating_sub(FS_OFF.get()) < 1500 {
        return true;
    }
    FS_OFF.set(0);
    false
}

/// A window with no frame left at all, neither a title nor a sizing border. Maximized and as big as the monitor it is
/// an app in full screen: Chromium browsers and some players stay "maximized" when their video takes the screen,
/// and they take off both. An app that is frameless by design keeps the sizing border while it is merely maximized.
pub(crate) fn bare(style: u32) -> bool {
    style & WS_CAPTION != WS_CAPTION && style & WS_THICKFRAME == 0
}

/// Does `w` cover whole the monitor it is on (a fullscreen game, video or viewer)?
/// Fails closed (returns true) if monitor info cannot be queried during a display mode switch.
unsafe fn covers_own_monitor(w: HWND) -> bool {
    let mut mi: MONITORINFO = zeroed();
    mi.cbSize = size_of::<MONITORINFO>() as u32;
    if GetMonitorInfoW(MonitorFromWindow(w, MONITOR_DEFAULTTONEAREST), &mut mi) == 0 { return true; }
    window_covers_monitor(w, mi.rcMonitor, GetWindowLongW(w, GWL_STYLE) as u32, IsZoomed(w) != 0)
}

unsafe fn window_covers_monitor(w: HWND, monitor: RECT, style: u32, zoomed: bool) -> bool {
    if zoomed && !bare(style) {
        return false;
    }
    let mut outer: RECT = zeroed();
    if GetWindowRect(w, &mut outer) == 0 {
        return false;
    }
    covers_monitor(outer, monitor, style & WS_CAPTION == WS_CAPTION, zoomed, || {
        let mut client: RECT = zeroed();
        let mut origin = POINT { x: 0, y: 0 };
        if GetClientRect(w, &mut client) == 0 || ClientToScreen(w, &mut origin) == 0 {
            return None;
        }
        Some(RECT { left: origin.x, top: origin.y, right: origin.x + client.right, bottom: origin.y + client.bottom })
    })
}

/// A framed maximized window overhangs the monitor (#88), and a non-zoomed framed window filling `rcWork == rcMonitor`
/// under auto-hide has Win10 DWM side borders (`-7`/`-8`) with its title bar still on screen. A windowed game that
/// pushed its title bar above the screen overhangs the top more than the sides (`top_over > left_over`) and its client
/// area itself covers the monitor.
pub(crate) fn covers_monitor(outer: RECT, monitor: RECT, caption: bool, zoomed: bool, client: impl FnOnce() -> Option<RECT>) -> bool {
    let covers = |r: RECT| r.left <= monitor.left && r.top <= monitor.top && r.right >= monitor.right && r.bottom >= monitor.bottom;
    if !covers(outer) || (caption && zoomed) {
        return false;
    }
    if caption {
        let left_over = (monitor.left - outer.left).max(0);
        let top_over = (monitor.top - outer.top).max(0);
        if left_over > 1 || top_over > 1 {
            return top_over > left_over && client().is_some_and(covers);
        }
        return client().is_none_or(covers);
    }
    true
}

#[cfg(test)]
mod cover_tests {
    use super::*;

    #[test]
    fn topmost_overlay_only_counts_over_a_topmost_game() {
        assert!(!counts_as_cover(false, false, false, WS_EX_TOPMOST, false, 800, 600));
        assert!(counts_as_cover(false, false, false, WS_EX_TOPMOST, true, 800, 600));
    }

    #[test]
    fn game_popups_and_bar_windows_do_not_count() {
        assert!(!counts_as_cover(false, true, false, 0, false, 800, 600));
        assert!(!counts_as_cover(false, false, true, 0, false, 800, 600));
    }

    #[test]
    fn passive_windows_do_not_count() {
        for ex in [WS_EX_TOOLWINDOW, WS_EX_NOACTIVATE, WS_EX_TRANSPARENT] {
            assert!(!counts_as_cover(false, false, false, ex, false, 800, 600), "style {ex:#x}");
        }
    }

    #[test]
    fn ordinary_windows_need_at_least_32_pixels_on_both_axes() {
        assert!(!counts_as_cover(false, false, false, 0, false, 1, 1));
        assert!(!counts_as_cover(false, false, false, 0, false, 31, 600));
        assert!(!counts_as_cover(false, false, false, 0, false, 800, 31));
        assert!(counts_as_cover(false, false, false, 0, false, 32, 32));
    }

    #[test]
    fn progman_and_workerw_count_for_any_positive_overlap() {
        assert!(counts_as_cover(true, true, true, WS_EX_TOOLWINDOW | WS_EX_TOPMOST, false, 1, 1));
        assert!(!counts_as_cover(true, false, false, 0, false, 0, 600));
        assert!(!counts_as_cover(true, false, false, 0, false, 800, 0));
    }

    #[test]
    fn capture_overlay_matches_tool_layered_and_directcomp_topmost_windows() {
        assert!(is_capture_overlay(WS_EX_TOPMOST | WS_EX_TOOLWINDOW));
        assert!(is_capture_overlay(WS_EX_TOPMOST | WS_EX_LAYERED));
        assert!(is_capture_overlay(WS_EX_TOPMOST | WS_EX_NOREDIRECTIONBITMAP));
        assert!(is_capture_overlay(WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE));
        // Normal Chromium/Electron/UWP windows are not topmost while fullscreen.
        assert!(!is_capture_overlay(WS_EX_NOREDIRECTIONBITMAP));
        assert!(!is_capture_overlay(WS_EX_NOREDIRECTIONBITMAP | WS_EX_WINDOWEDGE));
        // Explicit app windows and plain topmost games still count as fullscreen.
        assert!(!is_capture_overlay(WS_EX_TOPMOST | WS_EX_APPWINDOW | WS_EX_NOREDIRECTIONBITMAP));
        assert!(!is_capture_overlay(WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_APPWINDOW));
        assert!(!is_capture_overlay(WS_EX_TOPMOST));
        assert!(!is_capture_overlay(WS_EX_TOOLWINDOW));
    }

    #[test]
    fn framed_non_zoomed_desktop_windows_under_autohide_are_not_fullscreen() {
        let m = RECT { left: 0, top: 0, right: 1920, bottom: 1080 };
        let win10_max = RECT { left: -8, top: -8, right: 1928, bottom: 1088 };
        let win10_tiled = RECT { left: -7, top: 0, right: 1927, bottom: 1087 };
        // Non-zoomed Chromium/Electron/UWP window with Win10 DWM borders filling rcWork == rcMonitor.
        assert!(!covers_monitor(win10_max, m, true, false, || Some(m)));
        assert!(!covers_monitor(win10_tiled, m, true, false, || Some(m)));
        // Ordinary framed window sized flush to the monitor still has a non-client title bar.
        assert!(!covers_monitor(m, m, true, false, || Some(RECT { left: 8, top: 31, right: 1912, bottom: 1072 })));
        // Windowed game pushing its title bar above the screen (top_over > left_over) still counts.
        let framed_game = RECT { left: -8, top: -31, right: 1928, bottom: 1088 };
        assert!(covers_monitor(framed_game, m, true, false, || Some(m)));
        // Negative multi-monitor coordinates behave identically.
        let left_mon = RECT { left: -1920, top: 0, right: 0, bottom: 1080 };
        assert!(!covers_monitor(RECT { left: -1928, top: -8, right: 8, bottom: 1088 }, left_mon, true, false, || Some(left_mon)));
        assert!(covers_monitor(RECT { left: -1928, top: -31, right: 8, bottom: 1088 }, left_mon, true, false, || Some(left_mon)));
    }
}

