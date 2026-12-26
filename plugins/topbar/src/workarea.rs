//! The strip the bar reserves on a monitor: pure geometry, kept apart from the Win32 code so it also compiles and
//! tests on the host (`rustc --test plugins/topbar/src/workarea.rs`).

/// The screen edge a bar stands on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Edge {
    Top,
    Bottom,
    Left,
    Right,
}

impl Edge {
    #[cfg(test)]
    pub(crate) fn from_top(top: bool) -> Self {
        if top { Self::Top } else { Self::Bottom }
    }

    pub(crate) fn is_vert(self) -> bool {
        matches!(self, Self::Left | Self::Right)
    }
}

/// The bar's rectangle on a monitor along `edge` (`size` px thick).
pub(crate) fn bar_rect_edge([l, t, r, b]: [i32; 4], size: i32, edge: Edge) -> [i32; 4] {
    match edge {
        Edge::Top => [l, t, r, t + size],
        Edge::Bottom => [l, b - size, r, b],
        Edge::Left => [l, t, l + size, b],
        Edge::Right => [r - size, t, r, b],
    }
}

/// The bar's rectangle on a monitor (horizontal edges).
#[cfg(test)]
pub(crate) fn bar_rect(m: [i32; 4], h: i32, top: bool) -> [i32; 4] {
    bar_rect_edge(m, h, Edge::from_top(top))
}

/// How much of the screen edge a bar of height `h` standing `gap` above it takes: nothing when windows may reach under it.
pub(crate) fn strip(h: i32, gap: i32, over_windows: bool) -> i32 {
    if over_windows { 0 } else { h + gap }
}

/// How many pixels from monitor `m`'s `edge` the bar rectangle `b` spans (including any gap between `b` and `m`).
pub(crate) fn strip_on_edge(m: [i32; 4], b: [i32; 4], edge: Edge) -> i32 {
    match edge {
        Edge::Top => b[3] - m[1],
        Edge::Bottom => m[3] - b[1],
        Edge::Left => b[2] - m[0],
        Edge::Right => m[2] - b[0],
    }
}

/// What stays for maximized windows when the bar takes `strip` pixels on `edge`.
pub(crate) fn work_edge([l, t, r, b]: [i32; 4], strip: i32, edge: Edge) -> [i32; 4] {
    match edge {
        Edge::Top => [l, t + strip, r, b],
        Edge::Bottom => [l, t, r, b - strip],
        Edge::Left => [l + strip, t, r, b],
        Edge::Right => [l, t, r - strip, b],
    }
}

/// What stays for maximized windows when the bar takes `strip` pixels (horizontal edges).
#[cfg(test)]
pub(crate) fn work(m: [i32; 4], strip: i32, top: bool) -> [i32; 4] {
    work_edge(m, strip, Edge::from_top(top))
}

/// True when a monitor's work area is not what the bar reserves on `edge`: its strip was lost (a fullscreen app or a
/// display change can reset it).
#[cfg(test)]
pub(crate) fn work_area_lost_edge(monitor: [i32; 4], work_area: [i32; 4], strip: i32, edge: Edge) -> bool {
    work_area != work_edge(monitor, strip, edge)
}

/// True when a monitor's work area is not what the bar reserves (horizontal edges).
#[cfg(test)]
pub(crate) fn work_area_lost(monitor: [i32; 4], work_area: [i32; 4], strip: i32, top: bool) -> bool {
    work_area_lost_edge(monitor, work_area, strip, Edge::from_top(top))
}

/// True when the bar has to place itself again: the main bar monitor's reserved area changed, or another monitor's
/// current work area does not match its expected work area (own strip + any third-party AppBars).
pub(crate) fn pairs_drifted(primary: Option<([i32; 4], [i32; 4])>, others: &[([i32; 4], [i32; 4])]) -> bool {
    primary.is_some_and(|(want, now)| want != now) || others.iter().any(|&(want, now)| want != now)
}

/// True when the bar has to place itself again: the main bar monitor's reserved area changed, or another monitor lost
/// its strip on `edge`. `primary` is (reserved, current) on the main bar's monitor, `None` when it could not be read.
/// Each entry in `others` is (monitor, current work area, reserved strip thickness for that monitor's DPI).
#[cfg(test)]
pub(crate) fn drifted_edge(primary: Option<([i32; 4], [i32; 4])>, others: &[([i32; 4], [i32; 4], i32)], edge: Edge) -> bool {
    primary.is_some_and(|(want, now)| want != now) || others.iter().any(|&(monitor, work_area, strip)| work_area_lost_edge(monitor, work_area, strip, edge))
}

/// True when the bar has to place itself again (horizontal edges).
#[cfg(test)]
pub(crate) fn drifted(primary: Option<([i32; 4], [i32; 4])>, others: &[([i32; 4], [i32; 4], i32)], top: bool) -> bool {
    drifted_edge(primary, others, Edge::from_top(top))
}

/// True when pointer `pt` calls an auto-hidden bar at `edge` of monitor `m` or keeps a `shown` bar `b` on screen.
pub(crate) fn over_edge(m: [i32; 4], b: [i32; 4], (x, y): (i32, i32), shown: bool, edge: Edge) -> bool {
    match edge {
        Edge::Top => x >= b[0] && x < b[2] && (y == m[1] || (shown && y >= b[1] && y < b[3])),
        Edge::Bottom => x >= b[0] && x < b[2] && (y == m[3] - 1 || (shown && y >= b[1] && y < b[3])),
        Edge::Left => y >= b[1] && y < b[3] && (x == m[0] || (shown && x >= b[0] && x < b[2])),
        Edge::Right => y >= b[1] && y < b[3] && (x == m[2] - 1 || (shown && x >= b[0] && x < b[2])),
    }
}

/// A monitor with no WinRust bar and no visible Explorer taskbar: nothing reserves a strip there, so its work area must
/// be the whole monitor. A stale smaller area (left by a display change, a fullscreen app or another shell session) would
/// shrink its maximized windows. `barred` and `taskbars` hold the monitor rectangles that have a bar or a taskbar.
pub(crate) fn free_monitor(monitor: [i32; 4], barred: &[[i32; 4]], taskbars: &[[i32; 4]]) -> bool {
    !barred.contains(&monitor) && !taskbars.contains(&monitor)
}

#[cfg(test)]
mod tests {
    use super::*;

    const MAIN: [i32; 4] = [0, 0, 1920, 1200];
    const SIDE: [i32; 4] = [1920, 0, 3840, 1280];

    #[test]
    fn bar_and_work_follow_the_edge() {
        assert_eq!(bar_rect(MAIN, 40, true), [0, 0, 1920, 40]);
        assert_eq!(work(MAIN, 40, true), [0, 40, 1920, 1200]);
        assert_eq!(bar_rect(SIDE, 40, false), [1920, 1240, 3840, 1280]);
        assert_eq!(work(SIDE, 40, false), [1920, 0, 3840, 1240]);
    }

    #[test]
    fn left_and_right_edges_place_bar_and_reserve_work_area() {
        assert!(Edge::Left.is_vert() && Edge::Right.is_vert());
        assert!(!Edge::Top.is_vert() && !Edge::Bottom.is_vert());

        let left_bar = bar_rect_edge(SIDE, 60, Edge::Left);
        assert_eq!(left_bar, [1920, 0, 1980, 1280]);
        assert_eq!(strip_on_edge(SIDE, left_bar, Edge::Left), 60);
        assert_eq!(work_edge(SIDE, 60, Edge::Left), [1980, 0, 3840, 1280]);

        let right_bar = bar_rect_edge(SIDE, 60, Edge::Right);
        assert_eq!(right_bar, [3780, 0, 3840, 1280]);
        assert_eq!(strip_on_edge(SIDE, right_bar, Edge::Right), 60);
        assert_eq!(work_edge(SIDE, 60, Edge::Right), [1920, 0, 3780, 1280]);

        // auto-hide reserves nothing on Left/Right edges too
        assert_eq!(work_edge(SIDE, 0, Edge::Left), SIDE);
        assert_eq!(work_edge(SIDE, 0, Edge::Right), SIDE);
    }

    #[test]
    fn drift_detection_handles_left_and_right_including_mixed_dpi_and_autohide() {
        // Left bar: primary 60 px, high-DPI secondary 90 px
        let primary = Some(([60, 0, 1920, 1200], [60, 0, 1920, 1200]));
        assert!(!drifted_edge(primary, &[(SIDE, [2010, 0, 3840, 1280], 90)], Edge::Left));
        assert!(drifted_edge(primary, &[(SIDE, SIDE, 90)], Edge::Left)); // lost strip
        assert!(drifted_edge(primary, &[(SIDE, [1980, 0, 3840, 1280], 90)], Edge::Left)); // wrong DPI width

        // Right bar: primary 60 px, secondary 90 px
        let primary_r = Some(([0, 0, 1860, 1200], [0, 0, 1860, 1200]));
        assert!(!drifted_edge(primary_r, &[(SIDE, [1920, 0, 3750, 1280], 90)], Edge::Right));
        assert!(drifted_edge(primary_r, &[(SIDE, SIDE, 90)], Edge::Right));
        assert!(drifted_edge(primary_r, &[(SIDE, [1920, 0, 3780, 1280], 90)], Edge::Right));

        // Auto-hide (strip = 0) on Left/Right never drifts when full monitor is open
        assert!(!drifted_edge(None, &[(SIDE, SIDE, 0)], Edge::Left));
        assert!(!drifted_edge(None, &[(SIDE, SIDE, 0)], Edge::Right));
        assert!(drifted_edge(None, &[(SIDE, [1980, 0, 3840, 1280], 0)], Edge::Left));
    }

    #[test]
    fn autohide_edge_hover_respects_all_four_edges_without_cross_monitor_leak() {
        let lb = bar_rect_edge(SIDE, 60, Edge::Left);
        assert!(over_edge(SIDE, lb, (1920, 500), false, Edge::Left)); // exact left edge calls it
        assert!(!over_edge(SIDE, lb, (1950, 500), false, Edge::Left)); // hidden: inside bar does not call it
        assert!(over_edge(SIDE, lb, (1950, 500), true, Edge::Left)); // shown: keeps it
        assert!(!over_edge(SIDE, lb, (1919, 500), false, Edge::Left)); // adjacent monitor to the left must not call it
        assert!(!over_edge(SIDE, lb, (500, 500), true, Edge::Left));

        let rb = bar_rect_edge(SIDE, 60, Edge::Right);
        assert!(over_edge(SIDE, rb, (3839, 500), false, Edge::Right));
        assert!(!over_edge(SIDE, rb, (3800, 500), false, Edge::Right));
        assert!(over_edge(SIDE, rb, (3800, 500), true, Edge::Right));
        assert!(!over_edge(SIDE, rb, (3840, 500), false, Edge::Right));

        let tb = bar_rect_edge(SIDE, 48, Edge::Top);
        assert!(over_edge(SIDE, tb, (2500, 0), false, Edge::Top));
        assert!(!over_edge(SIDE, tb, (2500, 20), false, Edge::Top));
        assert!(over_edge(SIDE, tb, (2500, 20), true, Edge::Top));

        let bb = bar_rect_edge(SIDE, 48, Edge::Bottom);
        assert!(over_edge(SIDE, bb, (2500, 1279), false, Edge::Bottom));
        assert!(!over_edge(SIDE, bb, (2500, 1250), false, Edge::Bottom));
        assert!(over_edge(SIDE, bb, (2500, 1250), true, Edge::Bottom));
    }

    #[test]
    fn a_dock_that_keeps_its_space_leaves_windows_above_its_gap() {
        assert_eq!(work(MAIN, strip(40, 8, false), false), [0, 0, 1920, 1152]);
        assert_eq!(work(MAIN, strip(40, 8, true), false), MAIN); // floating over the windows
        assert_eq!(strip(40, 0, false), 40); // a plain bar
    }

    #[test]
    fn nothing_drifts_when_every_monitor_keeps_its_strip() {
        let primary = Some(([0, 40, 1920, 1200], [0, 40, 1920, 1200]));
        let others = [(SIDE, [1920, 40, 3840, 1280], 40)];
        assert!(!drifted(primary, &others, true));
    }

    #[test]
    fn a_lost_strip_on_another_monitor_still_counts() {
        // the primary is exactly as reserved; the second monitor maximizes under the bar again (#601)
        let primary = Some(([0, 40, 1920, 1200], [0, 40, 1920, 1200]));
        let others = [(SIDE, [1920, 0, 3840, 1280], 40)];
        assert!(drifted(primary, &others, true));
        assert!(work_area_lost(SIDE, [1920, 0, 3840, 1280], 40, true));
    }

    #[test]
    fn a_bottom_bar_reserves_the_bottom_of_each_monitor() {
        // the second monitor's strip is gone: its work area is the whole monitor again
        let others = [(SIDE, [1920, 0, 3840, 1280], 40)];
        assert!(drifted(None, &others, false));
        assert!(!drifted(None, &[(SIDE, [1920, 0, 3840, 1240], 40)], false));
    }

    #[test]
    fn auto_hide_reserves_nothing() {
        let others = [(SIDE, [1920, 0, 3840, 1280], 0)];
        assert!(!drifted(None, &others, true));
    }

    #[test]
    fn mixed_dpi_monitors_check_their_own_strip_height() {
        let primary = Some(([0, 0, 1920, 1140], [0, 0, 1920, 1140]));
        let others = [(SIDE, [1920, 0, 3840, 1210], 70)];
        assert!(!drifted(primary, &others, false));
        assert!(drifted(primary, &[(SIDE, [1920, 0, 3840, 1240], 70)], false));
    }

    #[test]
    fn monitors_without_a_bar_or_taskbar_are_free() {
        let primary = [0, 0, 3440, 1440];
        let second = [718, -1080, 2638, 0];
        // bar on the second monitor, primary only: the primary has no bar and no taskbar
        assert!(free_monitor(primary, &[second], &[]));
        // Explorer's own taskbar on the primary reserves its area: leave that monitor to Explorer
        assert!(!free_monitor(primary, &[second], &[primary]));
        // the bar's own monitor is never free
        assert!(!free_monitor(second, &[second], &[]));
    }

    #[test]
    fn a_stale_area_on_a_monitor_without_a_bar_counts_as_drift() {
        // main bar on the second monitor; the primary has no bar and no taskbar, so it must keep its whole area
        let main = Some(([718, -1080, 2638, -48], [718, -1080, 2638, -48]));
        assert!(!drifted(main, &[([0, 0, 3440, 1440], [0, 0, 3440, 1440], 0)], false));
        assert!(drifted(main, &[([0, 0, 3440, 1440], [0, 0, 1920, 1080], 0)], false));
    }

    #[test]
    fn pairs_drifted_respects_third_party_appbar_work_areas() {
        let primary = Some(([0, 50, 3840, 2070], [0, 50, 3840, 2070]));
        let side_expected = [1920, 40, 3840, 1240];
        assert!(!pairs_drifted(primary, &[(side_expected, side_expected)]));
        assert!(pairs_drifted(primary, &[(side_expected, [1920, 0, 3840, 1240])]));
    }
}
