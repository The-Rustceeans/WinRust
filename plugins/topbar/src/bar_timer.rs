//! topbar: WM_TIMER dispatch for the main bar window.
//! (split out of main.rs; shares its items through `super::*`).

use super::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct StyleTransition {
    pub(crate) style_changed: bool,
    pub(crate) stop_liquid_all: bool,
    pub(crate) stop_liquid_gpu: bool,
    pub(crate) release_mac: bool,
}

/// Decides which Oxid/Liquid resources to tear down when `(style, glass_cfg.liquid)` changes.
pub(crate) fn style_transition(prev: Option<(i18n::style::Style, bool)>, cur: (i18n::style::Style, bool)) -> StyleTransition {
    let Some((old_style, old_liquid)) = prev else {
        return StyleTransition { style_changed: false, stop_liquid_all: false, stop_liquid_gpu: false, release_mac: false };
    };
    let style_changed = old_style != cur.0;
    let left_glass = old_style.glass() && !cur.0.glass();
    let turned_off_liquid = cur.0.glass() && old_liquid && !cur.1;
    StyleTransition {
        style_changed,
        stop_liquid_all: left_glass,
        stop_liquid_gpu: !left_glass && turned_off_liquid,
        release_mac: left_glass,
    }
}

thread_local! {
    static LAST_STYLE: Cell<Option<(i18n::style::Style, bool)>> = const { Cell::new(None) };
}

/// Releases Liquid GPU / Oxid-only resources whenever the active style or `liquid` toggle does not use them.
pub(crate) unsafe fn cleanup_inactive_style() {
    liquid::sync_gpu();
    if !mac() {
        shelf::release();
        mac::release_unused();
    }
}

/// Applies a full style transition (from a broadcast or a direct `style.txt` edit on disk).
pub(crate) unsafe fn apply_style_change(hwnd: HWND) {
    let cur = (style(), i18n::style::glass_cfg().liquid);
    LAST_STYLE.set(Some(cur));
    cleanup_inactive_style();
    clear_clock_prefs();
    reload_icons();
    relook(true);
    second::invalidate();
    fly::invalidate();
    island::update();
    if !hwnd.is_null() {
        InvalidateRect(hwnd, null(), 0);
    }
}

/// Detects direct edits to `style.txt` or `glass.txt` that arrived without `WinRustStyleChanged`.
unsafe fn poll_style_change(hwnd: HWND) {
    let cur = (style(), i18n::style::glass_cfg().liquid);
    let tr = style_transition(LAST_STYLE.get(), cur);
    if LAST_STYLE.get().is_none() {
        LAST_STYLE.set(Some(cur));
        return;
    }
    if tr.style_changed {
        apply_style_change(hwnd);
    } else if tr.stop_liquid_gpu {
        LAST_STYLE.set(Some(cur));
        liquid::sync_gpu();
        InvalidateRect(hwnd, null(), 0);
        second::invalidate();
    } else {
        LAST_STYLE.set(Some(cur));
    }
}

/// Defers timer work only during an active in-flight slide; an overdue slide self-heals instead of stalling status/windows.
pub(crate) fn should_defer_for_slide(sliding: bool, overdue: bool) -> bool {
    sliding && !overdue
}

pub(super) unsafe fn on_timer(hwnd: HWND, wp: WPARAM) {
    match wp {
        _ if wp == DIM_TIMER => dim::tick(hwnd),
        _ if wp == 41 => mac::width_step(hwnd),
        _ if wp == 43 => {
            KillTimer(hwnd, 43);
            liquid::refresh(hwnd);
            InvalidateRect(hwnd, null(), 0);
        }
        _ if wp == 42 => {
            KillTimer(hwnd, 42);
            let h = HOT.get();
            if h >= 1 && !fly::any_open() && thumbs::show_preview(h, tip_cx(&bar_layout(hwnd), h)) {
                hide_tip(hwnd);
            }
        }
        _ if wp == 2 && mac_dock() => {
            KillTimer(hwnd, 2);
            let h = HOT.get();
            if h != NONE && !(h == SEARCH && mac::search().2) && !fly::any_open() {
                if thumbs::preview_of() == h {
                    return; // back on the app whose previews are open: they say more than its name
                }
                thumbs::hide_preview(); // another app's
                let cx = tip_cx(&bar_layout(hwnd), h);
                show_tip(if h >= 0 { mac::label(h) } else { tip_text(h) }, cx, false);
                if h >= 1 {
                    SetTimer(hwnd, 42, bar_input::hover_ms(opt(Opt::PreviewDelay), true).1, None);
                }
            }
        }
        _ if wp == 2 => {
            KillTimer(hwnd, 2);
            let h = HOT.get();
            if h != NONE && !fly::any_open() {
                let cx = tip_cx(&bar_layout(hwnd), h);
                // an app button with windows shows their live previews (#92), anything else its tip
                if !thumbs::show_preview(h, cx) {
                    thumbs::hide_preview();
                    show_tip(tip_text(h), cx, false);
                }
            }
        }
        _ if wp == 6 => {
            // the volume readout after a wheel turn, a screenshot's notice (which waits while the pointer is on it)
            if shot::notice_on() {
                shot::notice_tick(hwnd); // the fade line ticks, the pointer's presence holds it, the end brings the next shot up
            } else {
                let (mut pt, mut tr): (POINT, RECT) = (zeroed(), zeroed());
                GetCursorPos(&mut pt);
                GetWindowRect(TIPWND.get(), &mut tr);
                if !popups::tip_is_osd() && pt.x >= tr.left && pt.x < tr.right && pt.y >= tr.top && pt.y < tr.bottom {
                    SetTimer(hwnd, 6, 1000, None);
                } else {
                    KillTimer(hwnd, 6);
                    shot::forget_notice();
                    hide_tip(hwnd);
                }
            }
        }
        _ if wp == 3 => {
            tiler::watch();
            fs_update(hwnd);
        }
        _ if wp == tray::hover::TIMER => tray::hover::show(hwnd),
        _ if wp == 44 => edge_watch(hwnd),
        _ if wp == 45 => drop_target::bring_rest(hwnd), // a drag rested on an app button: its first window comes forward
        _ if wp == 46 => drop_target::drag_tick(), // a drag is over the bar: its picture stays above the bar, the cancel is polled
        _ if wp == EJECT_TIMER => {
            KillTimer(hwnd, EJECT_TIMER);
            buttons::prune_eject_icons(); // USB removal follow-up: drop leftover Safely Remove icons
        }
        _ if wp == HOST_TIMER => host_back(hwnd),
        _ if wp == UNLOCK_TIMER => unlock_look(hwnd),
        _ if wp == 7 => {
            KillTimer(hwnd, 7);
            let (tid, before, next, asked) = LANG_TRY.get();
            match lang_retry(before, GetKeyboardLayout(tid) as usize, asked, lang_target() as isize) {
                LangRetry::Cancel => {} // the user moved to another window: never retry into it (#1337)
                LangRetry::Done => {}
                LangRetry::Retry if !system_switcher() => {
                    // no explorer, so no system switcher to fall back on: ask the app's top-level window as well (some apps
                    // only listen there, not on the focused child)
                    PostMessageW(app_window(), WM_INPUTLANGCHANGEREQUEST, 0, next as isize);
                }
                // an injected Win up while the key is still held would turn the next Space into a typed one: wait for the release
                LangRetry::Retry if GetAsyncKeyState(VK_LWIN as i32) < 0 || GetAsyncKeyState(VK_RWIN as i32) < 0 => {
                    SetTimer(hwnd, 7, 50, None);
                }
                LangRetry::Retry => {
                    let w = app_window();
                    if GetForegroundWindow() != w {
                        force_fg(w); // Win+Space switches the window in front: put the app back there first
                    }
                    keys(&[VK_LWIN, VK_SPACE]); // the app ignored the request: explorer's switcher reaches it another way
                }
            }
            refresh_lang();
        }
        _ if wp == tiler::SETTLE_TIMER => {
            KillTimer(hwnd, tiler::SETTLE_TIMER);
            tiler::settle();
        }
        _ if wp == FLASH_TIMER => {
            if blink_pending() {
                FLASH_ON.set(!FLASH_ON.get());
                redraw_attention(hwnd);
            } else {
                KillTimer(hwnd, FLASH_TIMER);
            }
        }
        _ if wp == LANG_TIMER => {
            if opt(Opt::NoLang) == 0 || mac_dock() {
                refresh_lang();
            }
            drop_target::poll(); // a drag held over a button of an elevated bar (no drop target there) brings its window forward
            popups::poll_brightness_osd();
            lang::sync_poll_rate(hwnd);
        }
        _ if wp == 9 => {
            let (pct, ac) = BAT.get();
            if IsWindowVisible(hwnd) == 0 || FULLSCREEN.load(Relaxed) || !winrust_common::motion::enabled() || !battery_moves(pct, ac) {
                KillTimer(hwnd, 9);
            } else {
                InvalidateRect(hwnd, null(), 0); // the next charging pulse
            }
        }
        _ if wp == 4 => {
            InvalidateRect(hwnd, null(), 0);
        }
        _ if wp == 5 => bar_step(hwnd),
        _ if wp == 8 => {
            // window events since the last look (win_event): one refresh for the whole burst; defer until a slide lands so
            // EnumWindows / WM_GETICON / multi-bar repaints do not hitch the bar animation
            KillTimer(hwnd, 8);
            if bar_sliding() {
                if should_defer_for_slide(true, bar_slide_overdue()) {
                    WIN_DIRTY.set(true);
                    return;
                }
                bar_step(hwnd);
            }
            WIN_DIRTY.set(false);
            hide_taskbar_if_shown();
            refresh_windows();
            keep_in_place(hwnd); // content-fit sizing follows opened, closed, or retitled app buttons immediately
            repaint_if_changed(hwnd, false);
        }
        _ => {
            poll_style_change(hwnd); // catches direct style.txt / glass.txt edits without broadcast
            second::follow_hidden(); // a display taken off or put back on the list in rust-settings
            outside_click::sweep(); // expire a swallowed outside-click whose button-up was lost
            fly::sweep_ghost(); // destroy any closing flyout whose fade timer stalled
            if bar_sliding() {
                if should_defer_for_slide(true, bar_slide_overdue()) {
                    return;
                }
                bar_step(hwnd);
            }
            hide_taskbar_if_shown();
            desk_icons::ensure();
            if work_area_drifted() { if may_fix_drift() { fix_work_area_drift(hwnd); } } else { note_work_area_healthy(); }
            if wp == 1 { keep_maximized_clear_of_bar(GetForegroundWindow()); }
            refresh_status();
            note_front();
            argus::poll(hwnd); // an Argus readings strip is taken over, followed, or given back here
            if widgets::poll() {
                if HOT.get() == CPU_METER && IsWindowVisible(TIPWND.get()) != 0 {
                    show_tip(widgets::cpu_tip(), tip_cx(&bar_layout(hwnd), CPU_METER), false);
                }
                invalidate_widgets(BAR.load(Relaxed) as HWND); // this tick may run on another window
                second::invalidate_widgets();
            }
            if TICK.get().is_multiple_of(30) {
                refresh_windows(); // safety net for a window event the hook did not report
                i18n::shortcuts::reload(); // a safety net for a missed broadcast, kept off the hook thread
                quiet::reload(); // the same
            }
            fs_update(hwnd); // style switches (auto-hide, dock) take effect without a window event
            keep_in_place(hwnd);
            repaint_if_changed(hwnd, true);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use i18n::style::Style;

    #[test]
    fn style_transition_tears_down_oxid_and_liquid_resources_cleanly() {
        // First observation seeds state without triggering a style reload or teardown.
        assert_eq!(
            style_transition(None, (Style::Mac, true)),
            StyleTransition { style_changed: false, stop_liquid_all: false, stop_liquid_gpu: false, release_mac: false }
        );
        // Steady state triggers nothing.
        assert_eq!(
            style_transition(Some((Style::Mac, true)), (Style::Mac, true)),
            StyleTransition { style_changed: false, stop_liquid_all: false, stop_liquid_gpu: false, release_mac: false }
        );
        assert_eq!(
            style_transition(Some((Style::Normal, false)), (Style::Normal, false)),
            StyleTransition { style_changed: false, stop_liquid_all: false, stop_liquid_gpu: false, release_mac: false }
        );
        // Switching Oxid -> Normal releases all liquid glass buffers, GPU worker, and Oxid dock/shelf caches.
        assert_eq!(
            style_transition(Some((Style::Mac, true)), (Style::Normal, true)),
            StyleTransition { style_changed: true, stop_liquid_all: true, stop_liquid_gpu: false, release_mac: true }
        );
        // Re-entering Oxid triggers style change without tearing down glass.
        assert_eq!(
            style_transition(Some((Style::Normal, true)), (Style::Mac, true)),
            StyleTransition { style_changed: true, stop_liquid_all: false, stop_liquid_gpu: false, release_mac: false }
        );
        // Disabling liquid glass while staying in Oxid stops only the GPU worker.
        assert_eq!(
            style_transition(Some((Style::Mac, true)), (Style::Mac, false)),
            StyleTransition { style_changed: false, stop_liquid_all: false, stop_liquid_gpu: true, release_mac: false }
        );
        // Re-enabling liquid glass while in Oxid requires no teardown.
        assert_eq!(
            style_transition(Some((Style::Mac, false)), (Style::Mac, true)),
            StyleTransition { style_changed: false, stop_liquid_all: false, stop_liquid_gpu: false, release_mac: false }
        );
        // Switching between non-glass styles reloads the style without touching Oxid teardown.
        assert_eq!(
            style_transition(Some((Style::Normal, false)), (Style::Win11Dark, false)),
            StyleTransition { style_changed: true, stop_liquid_all: false, stop_liquid_gpu: false, release_mac: false }
        );
    }

    #[test]
    fn overdue_slide_does_not_defer_status_or_window_ticks() {
        assert!(!should_defer_for_slide(false, false));
        assert!(!should_defer_for_slide(false, true));
        assert!(should_defer_for_slide(true, false));
        assert!(!should_defer_for_slide(true, true));
    }
}
