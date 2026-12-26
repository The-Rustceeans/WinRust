//! Auto-hide visibility, popup-busy checks, and countdown rules.

use super::*;
use crate::workarea::Edge;

/// Signals that keep an auto-hidden bar visible and pause/clear its hide countdown.
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub(crate) struct KeepOpen {
    pub(crate) pointer_over_bar: bool,
    pub(crate) pointer_over_popup: bool,
    pub(crate) flyout_open: bool,       // Start, Quick, Cal, Wifi, Bt, Menu, Tools
    pub(crate) tray_overflow_open: bool, // Hidden tray icons overflow (TRAYFLY)
    pub(crate) tray_menu_open: bool,    // Classic #32768 menu (tray / shell context menu)
    pub(crate) preview_open: bool,      // Taskbar window previews (PVWND)
    pub(crate) switcher_open: bool,     // Task View / Alt+Tab grid (SWWND)
    pub(crate) settings_open: bool,     // Bar Settings window
    pub(crate) dragging: bool,          // Active taskbar button or tray icon drag
}

impl KeepOpen {
    pub(crate) fn any(self) -> bool {
        self.pointer_over_bar
            || self.pointer_over_popup
            || self.flyout_open
            || self.tray_overflow_open
            || self.tray_menu_open
            || self.preview_open
            || self.switcher_open
            || self.settings_open
            || self.dragging
    }
}

/// Countdown state for one auto-hidden bar (primary or secondary).
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub(crate) struct AutoHideState {
    pub(crate) last_kept: u64,
    pub(crate) was_kept: bool,
}

impl AutoHideState {
    pub(crate) const fn new() -> Self {
        Self { last_kept: 0, was_kept: false }
    }

    /// Marks the bar as actively kept open at `now` (e.g. when a popup opens or closes).
    pub(crate) fn keep_awake(&mut self, now: u64) {
        self.last_kept = now;
        self.was_kept = true;
    }

    /// Updates the primary bar's auto-hide state and reports whether it should hide now.
    /// While `keep_open` is true, the timer is paused/cleared (even when `delay == 0`).
    /// When `keep_open` drops from true to false, the countdown starts fresh from `now`.
    pub(crate) fn should_hide(&mut self, fs: bool, hides: bool, keep_open: bool, now: u64, delay: u64) -> bool {
        if fs || !hides || keep_open {
            self.last_kept = now;
            self.was_kept = true;
            return false;
        }
        if self.was_kept {
            self.last_kept = now;
            self.was_kept = false;
            return delay == 0;
        }
        now.saturating_sub(self.last_kept) >= delay
    }

    /// Updates a secondary bar's auto-hide state and reports whether it should stay shown.
    /// A bar comes back at once when `wanted`, never comes back by itself once hidden,
    /// pauses its countdown while `wanted`, and starts a fresh `delay` countdown on close.
    pub(crate) fn should_show_secondary(&mut self, wanted: bool, shown: bool, now: u64, delay: u64) -> bool {
        if wanted {
            self.last_kept = now;
            self.was_kept = true;
            return true;
        }
        if !shown {
            self.was_kept = false;
            return false;
        }
        if self.was_kept {
            self.last_kept = now;
            self.was_kept = false;
            return delay > 0;
        }
        now.saturating_sub(self.last_kept) < delay
    }
}

/// True when `(x, y)` lies inside rectangle `[left, top, right, bottom]`.
pub(crate) fn point_in_rect(r: [i32; 4], (x, y): (i32, i32)) -> bool {
    x >= r[0] && x < r[2] && y >= r[1] && y < r[3]
}

/// The pointer is on the monitor (`sw` / `sh` themselves count for scaled far-edge rounding, #1036).
pub(crate) fn on_primary(x: i32, y: i32, sw: i32, sh: i32) -> bool {
    x >= 0 && x <= sw && y >= 0 && y <= sh
}

/// True when the pointer calls a hidden primary bar at `edge` or keeps a `shown` bar on screen.
pub(crate) fn primary_over_edge(edge: Edge, mon: [i32; 4], bar_h: i32, dock_gap: i32, shown: bool, (x, y): (i32, i32)) -> bool {
    let [ml, mt, mr, mb] = mon;
    if !on_primary(x - ml, y - mt, mr - ml, mb - mt) {
        return false;
    }
    match edge {
        Edge::Left => x <= ml || (shown && x < ml + bar_h),
        Edge::Right => x >= mr - 1 || (shown && x >= mr - bar_h),
        Edge::Top => y <= mt || (shown && y < mt + bar_h),
        Edge::Bottom => y >= mb - 1 || (shown && y >= mb - bar_h - dock_gap),
    }
}

/// Whether a foreground switch to another window should dismiss the open tray overflow flyout.
/// Non-activating shell chrome (our bars/tips/previews) and hidden Explorer taskbars never dismiss it.
pub(crate) fn should_dismiss_tray_flyout(
    flyout_visible: bool,
    same_as_flyout: bool,
    is_own_shell_chrome: bool,
    is_hidden_explorer_taskbar: bool,
    menu_grace_active: bool,
    same_as_menu_owner: bool,
) -> bool {
    flyout_visible
        && !same_as_flyout
        && !is_own_shell_chrome
        && !is_hidden_explorer_taskbar
        && !menu_grace_active
        && !same_as_menu_owner
}

/// True when any visible classic Win32 `#32768` menu (tray / shell context menu) is open on `mon`
/// (or on any monitor when `mon` is null). Walks every `#32768` window so hidden menus never mask a live one.
pub(crate) unsafe fn classic_menu_on(mon: windows_sys::Win32::Graphics::Gdi::HMONITOR) -> bool {
    let class = wide("#32768");
    let mut menu = null_mut();
    loop {
        menu = FindWindowExW(null_mut(), menu, class.as_ptr(), null());
        if menu.is_null() {
            return false;
        }
        if IsWindowVisible(menu) != 0 && (mon.is_null() || MonitorFromWindow(menu, MONITOR_DEFAULTTONEAREST) == mon) {
            return true;
        }
    }
}

pub(crate) unsafe fn tray_in_use() -> bool {
    IsWindowVisible(TRAYFLY.get()) != 0 || classic_menu_on(null_mut())
}

unsafe fn point_in_visible_wnd(hwnd: HWND, pt: POINT) -> bool {
    if hwnd.is_null() || IsWindowVisible(hwnd) == 0 {
        return false;
    }
    let mut r: RECT = zeroed();
    GetWindowRect(hwnd, &mut r) != 0 && point_in_rect([r.left, r.top, r.right, r.bottom], (pt.x, pt.y))
}

unsafe fn pointer_over_primary_popup(pt: POINT) -> bool {
    let hmon = crate::barmon::hmon();
    (popups::tray_flyout_on_primary() && point_in_visible_wnd(TRAYFLY.get(), pt))
        || (thumbs::preview_open_on_primary() && point_in_visible_wnd(thumbs::PVWND.get(), pt))
        || (fly::open_on(hmon) && fly::current_hwnd().is_some_and(|w| point_in_visible_wnd(w, pt)))
}

pub(crate) unsafe fn pointer_over_secondary_popup(bar: HWND, mon: windows_sys::Win32::Graphics::Gdi::HMONITOR, pt: POINT) -> bool {
    (popups::tray_flyout_on_bar(bar) && point_in_visible_wnd(TRAYFLY.get(), pt))
        || (thumbs::preview_open_on_bar(bar) && point_in_visible_wnd(thumbs::PVWND.get(), pt))
        || (fly::open_on(mon) && fly::current_hwnd().is_some_and(|w| point_in_visible_wnd(w, pt)))
}

pub(crate) unsafe fn primary_keep_open(pt: POINT, pointer_over_bar: bool) -> KeepOpen {
    let hmon = crate::barmon::hmon();
    let sw = SWWND.get();
    KeepOpen {
        pointer_over_bar,
        pointer_over_popup: pointer_over_primary_popup(pt),
        flyout_open: fly::open_on(hmon),
        tray_overflow_open: popups::tray_flyout_on_primary(),
        tray_menu_open: BAR_P.get() > 0.0 && classic_menu_on(hmon),
        preview_open: thumbs::preview_open_on_primary(),
        switcher_open: SWITCHING.load(Relaxed) || (!sw.is_null() && IsWindowVisible(sw) != 0),
        settings_open: settings::is_open(),
        dragging: BUTTON_DRAG.with_borrow(|d| d.is_some()) || tray::drag_is_active(),
    }
}

pub(crate) fn step_primary_autohide(fs: bool, hides: bool, keep: KeepOpen, now: u64, delay: u64) -> bool {
    let mut st = AUTOHIDE.get();
    let hide = st.should_hide(fs, hides, keep.any(), now, delay);
    AUTOHIDE.set(st);
    hide
}

/// Resets the primary bar's auto-hide countdown to `now` when an extension opens or closes.
pub(crate) unsafe fn keep_bar_awake() {
    let mut st = AUTOHIDE.get();
    st.keep_awake(now_ms());
    AUTOHIDE.set(st);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hidden_tray_overflow_keeps_bar_visible_even_with_zero_or_immediate_delay() {
        for delay in [0, 1, 500, 2000, 5000] {
            let mut st = AutoHideState::new();
            // Pointer on bar brings it up.
            let on_bar = KeepOpen { pointer_over_bar: true, ..Default::default() };
            assert!(!st.should_hide(false, true, on_bar.any(), 1_000, delay));

            // User opens hidden tray icons popup and moves mouse off bar toward/onto popup.
            let overflow_open = KeepOpen { tray_overflow_open: true, ..Default::default() };
            assert!(!st.should_hide(false, true, overflow_open.any(), 1_250, delay));
            assert!(!st.should_hide(false, true, overflow_open.any(), 5_000, delay));
            assert!(!st.should_hide(false, true, overflow_open.any(), 30_000, delay));

            // Also while cursor is directly over the popup window.
            let over_popup = KeepOpen { pointer_over_popup: true, tray_overflow_open: true, ..Default::default() };
            assert!(!st.should_hide(false, true, over_popup.any(), 40_000, delay));
        }
    }

    #[test]
    fn taskbar_window_previews_keep_bar_visible_when_pointer_leaves_bar() {
        for delay in [0, 1, 500, 2000] {
            let mut st = AutoHideState::new();
            assert!(!st.should_hide(false, true, KeepOpen { pointer_over_bar: true, ..Default::default() }.any(), 1_000, delay));

            // Pointer leaves bar to cross gap and browse multi-window preview cards (PVWND).
            let on_preview = KeepOpen { preview_open: true, ..Default::default() };
            assert!(!st.should_hide(false, true, on_preview.any(), 1_100, delay));
            assert!(!st.should_hide(false, true, on_preview.any(), 4_000, delay));
            assert!(!st.should_hide(false, true, on_preview.any(), 10_000, delay));
        }
    }

    #[test]
    fn flyouts_menus_switcher_settings_and_drag_all_keep_bar_visible() {
        let cases = [
            KeepOpen { flyout_open: true, ..Default::default() },        // Start, Quick, Cal, Wifi, Bt, Menu, Tools
            KeepOpen { tray_overflow_open: true, ..Default::default() }, // Hidden tray icons overflow
            KeepOpen { tray_menu_open: true, ..Default::default() },     // #32768 context menu
            KeepOpen { preview_open: true, ..Default::default() },       // Window previews (PVWND)
            KeepOpen { switcher_open: true, ..Default::default() },      // Task View / Alt+Tab grid
            KeepOpen { settings_open: true, ..Default::default() },      // Bar Settings
            KeepOpen { dragging: true, ..Default::default() },           // Button or tray drag
            KeepOpen { pointer_over_popup: true, ..Default::default() }, // Pointer physically over popup
        ];
        for keep in cases {
            assert!(keep.any());
            let mut st = AutoHideState::new();
            assert!(!st.should_hide(false, true, keep.any(), 1_000, 0));
            assert!(!st.should_hide(false, true, keep.any(), 60_000, 2_000));
        }
        assert!(!KeepOpen::default().any());
    }

    #[test]
    fn closing_popup_starts_hide_countdown_fresh_never_retroactively() {
        let mut st = AutoHideState::new();
        let open = KeepOpen { tray_overflow_open: true, ..Default::default() };
        assert!(!st.should_hide(false, true, open.any(), 1_000, 2_000));
        // Long gap between ticks (or popup stayed open until just before 10_000): still must not hide retroactively.
        assert!(!st.should_hide(false, true, false, 10_000, 2_000));
        assert!(!st.should_hide(false, true, false, 11_999, 2_000));
        assert!(st.should_hide(false, true, false, 12_000, 2_000));

        // Immediate (1 ms) delay: holds on close tick, hides on next tick >= 1 ms later.
        let mut imm = AutoHideState::new();
        assert!(!imm.should_hide(false, true, true, 1_000, 1));
        assert!(!imm.should_hide(false, true, false, 5_000, 1));
        assert!(imm.should_hide(false, true, false, 5_001, 1));

        // Zero delay: stays open while popup is open, hides immediately once popup closes.
        let mut zero = AutoHideState::new();
        assert!(!zero.should_hide(false, true, true, 1_000, 0));
        assert!(zero.should_hide(false, true, false, 5_000, 0));
    }

    #[test]
    fn secondary_monitor_autohide_keeps_bar_for_popups_and_resets_countdown_on_close() {
        let mut st = AutoHideState::new();
        // Hidden bar comes back when wanted, never by itself.
        assert!(st.should_show_secondary(true, false, 1_000, 2_000));
        // Preview or tray popup keeps secondary bar open even when pointer leaves bar.
        let preview = KeepOpen { preview_open: true, ..Default::default() };
        assert!(st.should_show_secondary(preview.any(), true, 1_500, 2_000));
        assert!(st.should_show_secondary(preview.any(), true, 8_000, 2_000));
        // Popup closes at 12_000: countdown starts fresh from 12_000 (not 8_000!).
        assert!(st.should_show_secondary(false, true, 12_000, 2_000));
        assert!(st.should_show_secondary(false, true, 13_999, 2_000));
        assert!(!st.should_show_secondary(false, true, 14_000, 2_000));
        // Once hidden (e.g. by fullscreen), never comes back by itself.
        assert!(!st.should_show_secondary(false, false, 14_010, 2_000));
    }

    #[test]
    fn primary_edge_detection_handles_all_four_edges_and_scaled_far_edge() {
        let mon = [0, 0, 1920, 1080];
        // Bottom edge + dock gap
        assert!(primary_over_edge(Edge::Bottom, mon, 48, 8, false, (500, 1079)));
        assert!(primary_over_edge(Edge::Bottom, mon, 48, 8, false, (500, 1080))); // DPI rounding (#1036)
        assert!(!primary_over_edge(Edge::Bottom, mon, 48, 8, false, (500, 1050)));
        assert!(primary_over_edge(Edge::Bottom, mon, 48, 8, true, (500, 1024)));
        assert!(!primary_over_edge(Edge::Bottom, mon, 48, 8, true, (500, 1023)));
        // Top edge
        assert!(primary_over_edge(Edge::Top, mon, 48, 0, false, (500, 0)));
        assert!(!primary_over_edge(Edge::Top, mon, 48, 0, false, (500, 20)));
        assert!(primary_over_edge(Edge::Top, mon, 48, 0, true, (500, 47)));
        assert!(!primary_over_edge(Edge::Top, mon, 48, 0, true, (500, 48)));
        // Left edge
        assert!(primary_over_edge(Edge::Left, mon, 60, 0, false, (0, 500)));
        assert!(!primary_over_edge(Edge::Left, mon, 60, 0, false, (30, 500)));
        assert!(primary_over_edge(Edge::Left, mon, 60, 0, true, (59, 500)));
        assert!(!primary_over_edge(Edge::Left, mon, 60, 0, true, (60, 500)));
        // Right edge
        assert!(primary_over_edge(Edge::Right, mon, 60, 0, false, (1919, 500)));
        assert!(primary_over_edge(Edge::Right, mon, 60, 0, false, (1920, 500)));
        assert!(!primary_over_edge(Edge::Right, mon, 60, 0, false, (1880, 500)));
        assert!(primary_over_edge(Edge::Right, mon, 60, 0, true, (1860, 500)));
        assert!(!primary_over_edge(Edge::Right, mon, 60, 0, true, (1859, 500)));
        // Outside monitor
        assert!(!primary_over_edge(Edge::Bottom, mon, 48, 0, true, (1921, 1079)));
        assert!(!primary_over_edge(Edge::Left, mon, 60, 0, true, (-1, 500)));
    }

    #[test]
    fn tray_flyout_dismissal_ignores_own_chrome_and_hidden_explorer_taskbar() {
        // Normal external app or another flyout dismisses it.
        assert!(should_dismiss_tray_flyout(true, false, false, false, false, false));
        // Hidden flyout, same window, own shell chrome, hidden Explorer taskbar, or active tray menu keep it open.
        assert!(!should_dismiss_tray_flyout(false, false, false, false, false, false));
        assert!(!should_dismiss_tray_flyout(true, true, false, false, false, false));
        assert!(!should_dismiss_tray_flyout(true, false, true, false, false, false));
        assert!(!should_dismiss_tray_flyout(true, false, false, true, false, false));
        assert!(!should_dismiss_tray_flyout(true, false, false, false, true, false));
        assert!(!should_dismiss_tray_flyout(true, false, false, false, false, true));
    }

    #[test]
    fn point_in_rect_uses_half_open_bounds() {
        let r = [100, 200, 300, 400];
        assert!(point_in_rect(r, (100, 200)));
        assert!(point_in_rect(r, (299, 399)));
        assert!(!point_in_rect(r, (99, 200)));
        assert!(!point_in_rect(r, (300, 399)));
        assert!(!point_in_rect(r, (299, 400)));
    }

    #[test]
    fn keep_awake_and_smart_autohide_start_fresh_countdown_without_hiding_early() {
        let mut st = AutoHideState::new();
        // Uncovered Smart auto-hide (hides = false) keeps bar visible.
        assert!(!st.should_hide(false, false, false, 1_000, 2_000));
        // Window covers bar (hides = true): countdown starts fresh from 3_000.
        assert!(!st.should_hide(false, true, false, 3_000, 2_000));
        assert!(!st.should_hide(false, true, false, 4_500, 2_000));
        // Popup opens and closes between ticks at 4_800 -> keep_awake refreshes timer.
        st.keep_awake(4_800);
        assert!(!st.should_hide(false, true, false, 5_000, 2_000));
        assert!(!st.should_hide(false, true, false, 6_999, 2_000));
        assert!(st.should_hide(false, true, false, 7_000, 2_000));
        // Fullscreen never sets DESK_HIDE (FULLSCREEN handles hiding directly).
        assert!(!st.should_hide(true, true, false, 8_000, 2_000));
    }
}
