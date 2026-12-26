//! topbar flyouts: window lifecycle, animation, and open/close triggers.

use super::*;

pub fn init(hi: HINSTANCE) {
    pinned_load();
    unsafe {
        let class = wide("topbar_fly");
        let wc = WNDCLASSW { lpfnWndProc: Some(proc), hInstance: hi, hCursor: LoadCursorW(null_mut(), IDC_ARROW), lpszClassName: class.as_ptr(), ..zeroed() };
        RegisterClassW(&wc);
    }
}

/// Starts the fade-out of the open flyout (it stays as a ghost window until the fade ends).
pub fn close() { close_with(crate::mac(), winrust_common::motion::enabled()); }

fn detach_active() -> HWND {
    unsafe { unfocused_unwatch() };
    let h = FH.replace(null_mut());
    reset_start_wheel();
    unsafe { close_start_letters(); close_pin_group(h, true); cancel_pin_drag(true); }
    draw::release_canvas();
    match FLY.replace(None) {
        Some(Kind::Start) => start_changed(),
        Some(Kind::Menu) => { MPICK.take(); } // release a pin's shell context menu even on dismissal
        _ => {}
    }
    START_HW.store(0, Release);
    FLY_HW.store(0, Release);
    READ_TARGET.store(0, Relaxed);
    h
}

pub(super) fn close_with(glass: bool, motion_enabled: bool) {
    let h = detach_active();
    let fade = should_fade_out(glass, motion_enabled);
    if h.is_null() {
        if !fade { unsafe { kill_ghost() }; }
        return;
    }
    unsafe {
        if let Some(bar) = crate::second::bars().into_iter().map(|(b, _)| b).find(|&b| MonitorFromWindow(b, MONITOR_DEFAULTTONEAREST) == MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST)) {
            crate::second::keep_bar_awake(bar);
        } else {
            crate::fullscreen::keep_bar_awake();
        }
        // closed mid-drag (it lost the focus with the button held): the release never comes here, so the slider (or the scrollbar)
        // would stay grabbed and the next click in a later flyout would end it (with the volume sound)
        let bar_held = start_bar::forget();
        if (DRAG.replace(0) != 0 || bar_held) && GetCapture() == h {
            ReleaseCapture();
        }
        repaint_bar(); // the search pill drops the typed text
        kill_ghost();
        if fade {
            GHOST.set((h, now_ms(), FIN.get()));
            KillTimer(h, 1); KillTimer(h, 2); KillTimer(h, 6); KillTimer(h, RECLAIM_TIMER);
            winrust_common::frames::next(h, 3);
        } else {
            crate::liquid::forget(h);
            DestroyWindow(h); // glass (Oxid) and reduced-motion flyouts have no fade-out
        }
    }
}

/// Glass (Oxid) flyouts never fade in or out, so closing destroys them immediately instead of
/// keeping a ghost window alive until a `DwmFlush`-paced timer arrives.
pub(super) fn should_fade_out(glass: bool, motion_enabled: bool) -> bool { !glass && motion_enabled }

/// Detaches the current flyout for seamless replacement without destroying it yet, keeping foreground ownership on this thread.
pub(super) fn detach_for_replace() -> HWND {
    let h = detach_active();
    MPICK.take(); MCLOSE.take(); MHEAD_ACT.take();
    unsafe {
        kill_ghost();
        if h.is_null() || IsWindow(h) == 0 { return null_mut(); }
        let bar_held = start_bar::forget();
        if (DRAG.replace(0) != 0 || bar_held) && GetCapture() == h { ReleaseCapture(); }
        KillTimer(h, 1); KillTimer(h, 2); KillTimer(h, 3);
        crate::liquid::aside(h, true);
        REPLACING.set(h);
        h
    }
}

/// Closes without the fade (another flyout replaces it, or a fullscreen app needs the screen).
pub fn close_now() { close(); unsafe { kill_ghost() }; }

const GHOST_MAX_AGE_MS: u64 = 500;

pub(super) fn ghost_overdue(started_ms: u64, now: u64) -> bool { started_ms != 0 && now.saturating_sub(started_ms) >= GHOST_MAX_AGE_MS }

/// Destroys a fading-out ghost flyout if its animation outlived `GHOST_MAX_AGE_MS` (e.g. a dropped frame tick).
pub(crate) unsafe fn sweep_ghost() {
    let (g, gt0, _) = GHOST.get();
    if !g.is_null() && ghost_overdue(gt0, now_ms()) { kill_ghost(); }
}

pub(super) unsafe fn kill_ghost() {
    let (g, _, _) = GHOST.replace((null_mut(), 0, (0, 0)));
    if !g.is_null() { crate::liquid::forget(g); DestroyWindow(g); }
}

pub(super) fn opening_opacity(now: u64) -> f32 {
    if !winrust_common::motion::enabled() {
        return 1.0; // there at once with Windows' animation effects off
    }
    let t = (now.saturating_sub(T0.get()) as f32 / 220.0).min(1.0);
    1.0 - (1.0 - t).powi(3)
}

/// One frame of a flyout fade: opening rises up from the bar while fading in, closing fades out while sinking back down.
pub(super) unsafe fn anim_step(hw: HWND) {
    let now = now_ms();
    let (g, gt0, gpos) = GHOST.get();
    let glass = (hw == FH.get() && FLY.get().is_some_and(fly_glass)) || (GetWindowLongPtrW(hw, GWL_EXSTYLE) & WS_EX_LAYERED as isize) == 0;
    if glass {
        if hw == g {
            kill_ghost();
        } else {
            if hw == FH.get() {
                let (x, y) = FIN.get();
                SetWindowPos(hw, null_mut(), x, y, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
            }
            KillTimer(hw, 3);
        }
        return;
    }
    if !winrust_common::motion::enabled() {
        // Windows' animation effects off: no fade or rise, a flyout is at its place opaque at once
        if hw == g {
            kill_ghost();
        } else if hw == FH.get() {
            let (x, y) = FIN.get();
            SetLayeredWindowAttributes(hw, 0, 255, LWA_ALPHA);
            SetWindowPos(hw, null_mut(), x, y, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
            KillTimer(hw, 3);
        } else {
            KillTimer(hw, 3);
        }
        return;
    }
    if hw == g {
        let t = (now.saturating_sub(gt0) as f32 / 150.0).min(1.0);
        let q = t * t;
        SetLayeredWindowAttributes(hw, 0, ((1.0 - q) * 255.0) as u8, LWA_ALPHA);
        SetWindowPos(hw, null_mut(), gpos.0, gpos.1 + (q * sc(10) as f32) as i32, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
        if t >= 1.0 {
            kill_ghost();
        } else {
            winrust_common::frames::next(hw, 3);
        }
    } else if hw == FH.get() {
        let p = opening_opacity(now);
        SetLayeredWindowAttributes(hw, 0, (p * 255.0) as u8, LWA_ALPHA);
        let (x, y) = FIN.get();
        SetWindowPos(hw, null_mut(), x, y + ((1.0 - p) * sc(14) as f32) as i32, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
        if now.saturating_sub(T0.get()) >= 220 {
            if is_open(Kind::Cal) { hover_calendar(hw); }
            KillTimer(hw, 3);
        } else {
            winrust_common::frames::next(hw, 3);
        }
    } else {
        KillTimer(hw, 3);
    }
}

pub(super) fn should_suppress_toggle_click(
    open_kind: Option<Kind>,
    open_alive: bool,
    deact: (Option<Kind>, u64),
    target: Kind,
    island_month: bool,
    now: u64,
) -> bool {
    if open_kind == Some(target) && open_alive {
        return false; // clicking the button of a live open panel must always close it
    }
    deact.0 == Some(target) && !island_month && now.saturating_sub(deact.1) < 400
}

/// toggle() for a click on the panel's own bar button. The click can deactivate the panel first (closing it), and a
/// plain toggle then opened it again with its animation (#140): a panel of this kind closed that way just now stays closed.
pub fn toggle_click(k: Kind) {
    let deact = DEACT.replace((None, 0));
    // the island's month closed by this click is not this button's panel: the bar's clock opens the whole calendar
    let island_month = k == Kind::Cal && CAL_MINI.get();
    let open_alive = !FH.get().is_null() && unsafe { IsWindow(FH.get()) } != 0;
    if should_suppress_toggle_click(FLY.get(), open_alive, deact, k, island_month, unsafe { now_ms() }) {
        return;
    }
    toggle(k);
}

/// What is typed into Start's search while it is open: the bar's search pill shows it (#228).
pub(crate) fn typed() -> Option<String> {
    (FLY.get() == Some(Kind::Start)).then(|| QUERY.with_borrow(|q| q.clone()))
}

/// Puts the just opened Start panel over the bar's search pill, its left edge at screen `x` (#228).
pub(crate) fn move_over_pill(x: i32) {
    unsafe {
        at_main_bar(|mon, sys_mon| {
            let x = map_coord(x, sys_mon[0], sys_mon[2], mon[0], mon[2]);
            let x = x.min(mon[2] - sc(size(Kind::Start).0) - sc(8)).max(mon[0] + sc(8));
            let y = FIN.get().1;
            FIN.set((x, y));
            let rise = if fly_glass(Kind::Start) || !winrust_common::motion::enabled() { 0 } else { sc(14) };
            SetWindowPos(FH.get(), null_mut(), x, y + rise, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
        });
    }
}

// Re-evaluate visibility after the flyout transition, even if the fullscreen poll is asleep.
/// `--preview start` with OXID_PREVIEW_TYPE: Start as it is with `q` typed.
pub(crate) unsafe fn preview_type(q: &str) {
    close_start_letters();
    QUERY.set(q.to_string());
    ime::reset_query_caret();
    QUERY_GEN.set(QUERY_GEN.get().wrapping_add(1));
    InvalidateRect(FH.get(), null(), 0);
}

pub(super) fn start_changed() {
    let bar = BAR.load(Relaxed) as HWND;
    if !bar.is_null() {
        unsafe { PostMessageW(bar, START_CHANGED, 0, 0) };
    }
}

pub(super) unsafe fn repaint_bar() {
    InvalidateRect(crate::BAR.load(Relaxed) as HWND, null(), 0);
    crate::second::invalidate();
}

pub fn toggle(k: Kind) {
    if k == Kind::Cal && CAL_MINI.replace(false) && FLY.get() == Some(Kind::Cal) {
        close(); // the island's month is open: the bar's clock asks for the whole calendar instead
    }
    open_panel(k, None);
}

/// The calendar as the month alone (no reminders, no notifications), centred under screen x `cx` with its top at screen
/// y `top`: a click on the island's date opens it, and a second one closes it.
pub(crate) fn toggle_month(cx: i32, top: i32) {
    if month_only() && unsafe { IsWindow(FH.get()) } != 0 {
        return close();
    }
    if is_open(Kind::Cal) {
        close(); // the whole calendar, from the bar's clock: the month takes its place
    }
    CAL_MINI.set(true);
    open_panel(Kind::Cal, None);
    if !is_open(Kind::Cal) {
        CAL_MINI.set(false);
        return;
    }
    unsafe {
        at_main_bar(|mon, sys_mon| {
            let cx = map_coord(cx, sys_mon[0], sys_mon[2], mon[0], mon[2]);
            let top = map_coord(top, sys_mon[1], sys_mon[3], mon[1], mon[3]);
            let w = sc(size(Kind::Cal).0);
            let x = (cx - w / 2).min(mon[2] - w - sc(8)).max(mon[0] + sc(8));
            FIN.set((x, top));
            FIN_TOP.set(true);
            let rise = if crate::mac() || !winrust_common::motion::enabled() { 0 } else { sc(14) };
            SetWindowPos(FH.get(), null_mut(), x, top + rise, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
            hover_calendar(FH.get());
        });
    }
}

/// A standalone preview has no sign-in scan. Prepare the hidden flyout in
/// parallel with that scan, but always finish loading before its first paint.
pub fn preview_start(mut catalog: Option<std::thread::JoinHandle<()>>) {
    if catalog.is_none() { load_apps(); }
    if crate::start_mac() {
        // Glass sizes the window by its favorites, which need the catalog.
        if let Some(job) = catalog.take() { job.join().unwrap(); }
    }
    open_panel(Kind::Start, catalog);
}

/// Window region for the Win7 Start panel: rounded corners on the screen side, square corners where it sits on the bar.
pub(super) unsafe fn start_region(w: i32, h: i32) -> HRGN {
    let rad = rr(12).max(2);
    let round = CreateRoundRectRgn(0, 0, w + 1, h + 1, rad * 2, rad * 2);
    let square = if at_top() { CreateRectRgn(0, 0, w + 1, rad) } else { CreateRectRgn(0, h - rad, w + 1, h + 1) };
    let out = CreateRectRgn(0, 0, 0, 0);
    CombineRgn(out, round, square, RGN_OR);
    DeleteObject(round);
    DeleteObject(square);
    out
}

