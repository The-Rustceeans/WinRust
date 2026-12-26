//! The watch at the screen's edge: brings a hidden bar or dock back when the pointer comes to it and sends it away after.

use super::*;
use crate::workarea::Edge;

thread_local! {
    pub(super) static EDGE_MS: Cell<u32> = const { Cell::new(EDGE_NEAR_MS) }; // how often edge_watch looks now
    pub(super) static EDGE: Cell<(bool, u64)> = const { Cell::new((false, 0)) }; // (the bar hides where it is now, after this many ms): for edge_watch
}

pub(super) const EDGE_NEAR_MS: u32 = 20;
const EDGE_FAR_MS: u32 = 100;

/// Whether the 50 Hz / 10 Hz edge watch timer should run (all edges, whenever auto-hide can hide the bar outside fullscreen).
pub(crate) fn should_watch_edge(fullscreen: bool, hides: bool) -> bool {
    !fullscreen && hides
}

/// True when the bar wants to be visible (`!desk && !fullscreen`) but is still hidden or slid off-screen and not animating.
pub(crate) fn should_reveal_autohide(desk: bool, fullscreen: bool, bar_p: f32, visible: bool, sliding: bool) -> bool {
    !desk && !fullscreen && (bar_p < 1.0 || !visible) && !sliding
}

/// Distance in pixels from `pt` to `edge` along its axis, paired with that axis's length (`None` on another monitor).
pub(crate) fn edge_distance(edge: Edge, mon: [i32; 4], others: &[[i32; 4]], pt: (i32, i32)) -> Option<(i32, i32)> {
    if !on_monitor(pt, mon, others) {
        return None;
    }
    let [ml, mt, mr, mb] = mon;
    Some(match edge {
        Edge::Left => ((pt.0 - ml).max(0), mr - ml),
        Edge::Right => ((mr - pt.0).max(0), mr - ml),
        Edge::Top => ((pt.1 - mt).max(0), mb - mt),
        Edge::Bottom => ((mb - pt.1).max(0), mb - mt),
    })
}

/// How often the pointer is looked at while the bar may hide: rarely while it is past the nearest quarter of the
/// screen (or on another one) and the bar is away, as nothing can happen until it comes closer.
fn edge_ms(dist_and_axis: Option<(i32, i32)>, shown: bool) -> u32 {
    if shown || dist_and_axis.is_some_and(|(d, axis)| d < axis / 4) { EDGE_NEAR_MS } else { EDGE_FAR_MS }
}

/// The pointer at the screen's edge brings a hidden bar back, and a pointer gone from it sends it away: looked at
/// 50 times a second while either can happen. fs_update's own look, four times a second, made the bar answer up to a
/// quarter of a second late. It only reads the pointer; what lies under the bar is fs_update's to find out.
pub(super) unsafe fn edge_watch(hwnd: HWND) {
    let (hides, delay) = EDGE.get();
    if !hides || FULLSCREEN.load(Relaxed) {
        KillTimer(hwnd, 44);
        EDGE.set((false, delay)); // fs_update starts it again
        return;
    }
    let mut pt = POINT { x: 0, y: 0 };
    GetCursorPos(&mut pt);
    let mon = crate::barmon::rect();
    let edge = second::current_edge();
    let shown = BAR_P.get() > 0.0;
    let now = now_ms();
    let (over_edge, dist) = crate::barmon::with_others(|others| (
        primary_over_edge(edge, mon, others, bar_h(), dock_gap(), sc(2).max(1), shown, (pt.x, pt.y)),
        edge_distance(edge, mon, others, (pt.x, pt.y)),
    ));
    let over = over_edge || shelf::under(pt);
    let keep = primary_keep_open(pt, over);
    let desk = !bar_revealed() && step_primary_autohide(false, true, keep, now, delay);
    let changed = DESK_HIDE.swap(desk, Relaxed) != desk;
    if changed || should_reveal_autohide(desk, false, BAR_P.get(), IsWindowVisible(hwnd) != 0, bar_sliding()) {
        bar_anim(hwnd);
        bar_step(hwnd); // the first step now, not a timer tick later
    }
    let ms = edge_ms(dist, BAR_P.get() > 0.0);
    if EDGE_MS.replace(ms) != ms {
        SetTimer(hwnd, 44, ms, None);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_edge_is_watched_closely_only_when_the_pointer_can_reach_it() {
        let m = [0, 0, 1920, 1080];
        let right = [1920, 0, 3840, 1080];
        let below = [0, 1080, 1920, 2160];
        assert_eq!(edge_ms(edge_distance(Edge::Bottom, m, &[], (960, 1079)), false), EDGE_NEAR_MS);
        assert_eq!(edge_ms(edge_distance(Edge::Bottom, m, &[], (960, 811)), false), EDGE_NEAR_MS);
        assert_eq!(edge_ms(edge_distance(Edge::Bottom, m, &[], (960, 810)), false), EDGE_FAR_MS);
        assert_eq!(edge_ms(edge_distance(Edge::Bottom, m, &[], (2000, 1079)), false), EDGE_FAR_MS); // on another monitor
        assert_eq!(edge_ms(edge_distance(Edge::Bottom, m, &[], (2000, 500)), true), EDGE_NEAR_MS); // bar stands: leaves on time
        // Top, Left, and Right edges scale the watch rate symmetrically.
        assert_eq!(edge_ms(edge_distance(Edge::Top, m, &[], (960, 10)), false), EDGE_NEAR_MS);
        assert_eq!(edge_ms(edge_distance(Edge::Top, m, &[], (960, 500)), false), EDGE_FAR_MS);
        assert_eq!(edge_ms(edge_distance(Edge::Left, m, &[], (10, 540)), false), EDGE_NEAR_MS);
        assert_eq!(edge_ms(edge_distance(Edge::Left, m, &[], (600, 540)), false), EDGE_FAR_MS);
        assert_eq!(edge_ms(edge_distance(Edge::Right, m, &[], (1919, 540)), false), EDGE_NEAR_MS);
        assert_eq!(edge_ms(edge_distance(Edge::Right, m, &[], (1000, 540)), false), EDGE_FAR_MS);
        // Shared multi-monitor seams count as the adjacent monitor (far poll rate, no false reveal).
        assert_eq!(edge_ms(edge_distance(Edge::Right, m, &[right], (1920, 540)), false), EDGE_FAR_MS);
        assert_eq!(edge_ms(edge_distance(Edge::Bottom, m, &[below], (960, 1080)), false), EDGE_FAR_MS);
    }

    #[test]
    fn edge_watch_and_self_healing_reveal_rules() {
        assert!(should_watch_edge(false, true));
        assert!(!should_watch_edge(true, true));
        assert!(!should_watch_edge(false, false));
        // Self-healing reveal when DESK_HIDE is already false while the window is still hidden or off-screen.
        assert!(should_reveal_autohide(false, false, 0.0, false, false));
        assert!(should_reveal_autohide(false, false, 1.0, false, false));
        assert!(!should_reveal_autohide(false, false, 1.0, true, false));
        assert!(!should_reveal_autohide(false, false, 0.5, true, true)); // already sliding
        assert!(!should_reveal_autohide(true, false, 0.0, false, false));
        assert!(!should_reveal_autohide(false, true, 0.0, false, false));
    }
}
