use super::*;

static WAS_MAX: Mutex<Vec<usize>> = Mutex::new(Vec::new());
// generation of the newest switch request: an older request that finishes late must not steal the foreground back;
// every minimize from a button toggle bumps it too, so an in-flight restore cannot undo the minimize
static SWITCH_GEN: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// SetForegroundWindow that also works when the request comes from a keyboard hook (we have not "received input" then).
pub(crate) unsafe fn force_fg(hw: HWND) {
    winrust_common::fg::force(hw);
}

unsafe fn force_fg_restore(hw: HWND) {
    winrust_common::fg::force_restore(hw);
}

unsafe fn force_fg_restore_async(hw: HWND) {
    winrust_common::fg::force_restore_async(hw);
}

// Covers ShowWindowAsync / switch-thread lag so rapid clicks alternate cleanly without the GetDoubleClickTime() lockout (#1507).
pub(super) const PENDING_MS: u32 = 250;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ToggleAction { Minimize, Restore }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct LastToggle { pub(super) window: usize, pub(super) action: ToggleAction, pub(super) prev_fg: usize, pub(super) at: u32 }

thread_local! { static LAST_TOGGLE: Cell<Option<LastToggle>> = const { Cell::new(None) }; }

pub(super) fn choose_toggle(last: Option<LastToggle>, window: usize, active_now: bool, iconic_now: bool, fg: usize, now: u32) -> ToggleAction {
    let pending = last.filter(|l| l.window == window && now.wrapping_sub(l.at) <= PENDING_MS);
    match pending {
        Some(l) if l.action == ToggleAction::Minimize => ToggleAction::Restore,
        Some(l) if iconic_now || active_now || fg == 0 || fg == l.prev_fg => ToggleAction::Minimize,
        _ if active_now => ToggleAction::Minimize,
        _ => ToggleAction::Restore,
    }
}

/// Toggles a single-window button: rapid clicks alternate Minimize/Restore immediately instead of being swallowed.
pub(crate) unsafe fn toggle_window(w: HWND, fg: HWND, active_now: bool) {
    let iconic_now = IsIconic(w) != 0;
    let now = GetMessageTime() as u32;
    let action = choose_toggle(LAST_TOGGLE.take(), w as usize, active_now, iconic_now, fg as usize, now);
    LAST_TOGGLE.set(Some(LastToggle { window: w as usize, action, prev_fg: fg as usize, at: now }));
    match action {
        ToggleAction::Minimize => {
            SWITCH_GEN.fetch_add(1, Relaxed);
            minimize(if active_now { fg } else { w });
        }
        ToggleAction::Restore => bring(w),
    }
}

pub(crate) fn clear_toggle() { LAST_TOGGLE.take(); }

/// Records that `w` is being minimized from a maximized state, so `bring` returns it maximized.
pub(crate) unsafe fn note_minimize(w: HWND) {
    let mut v = WAS_MAX.lock().unwrap_or_else(|e| e.into_inner());
    v.retain(|&x| x != w as usize && IsWindow(x as HWND) != 0);
    if IsZoomed(w) != 0 {
        v.push(w as usize);
    }
}

/// Minimizes a window as the Windows taskbar does: the app gets the command and can act on it, for example go to the tray
/// (#2319). A window that may not be sent it (an administrator's program) is minimized directly.
pub(crate) unsafe fn minimize(w: HWND) {
    note_minimize(w);
    if PostMessageW(w, WM_SYSCOMMAND, SC_MINIMIZE as usize, 0) == 0 {
        ShowWindowAsync(w, SW_MINIMIZE);
    }
}

/// Switches to a window (Alt+Tab, its button, a preview, a menu). A maximized one comes back maximized in a single step; any
/// other minimized one goes through SwitchToThisWindow, the call Windows' own Alt+Tab makes: it activates and restores in one
/// step. Restoring first and activating after made a fullscreen game get the foreground, lose it to the previous window and
/// get it again; it then gave up on fullscreen (stayed black).
/// Restoring, placing and activating another program's window wait until that program answers, and one that was busy
/// (RustCord drawing, an app stuck for seconds) held the whole bar until then: those windows are switched to on a
/// thread of their own. Only the newest request waits there, so clicks made meanwhile do not replay one after another.
pub(crate) unsafe fn bring(w: HWND) {
    switch_to(w, false);
}

/// The drag resting on an app button (#265): its app comes up the moment the drag settles there, and moving the file
/// on to the next button switches just as fast. The same paths as `bring`, but `fast`: the restore of a minimized
/// window is not confirmed on the bar's thread, because the confirmation spends up to ~120 ms asleep and the tick
/// that runs the bring would stall the bar's own messages — the drag's too — for that long on every app.
pub(crate) unsafe fn bring_fast(w: HWND) {
    switch_to(w, true);
}

unsafe fn switch_to(w: HWND, fast: bool) {
    let mut pid = 0u32;
    GetWindowThreadProcessId(w, &mut pid);
    if pid == windows_sys::Win32::System::Threading::GetCurrentProcessId() {
        return bring_ex(w, fast, 0); // our own windows take the foreground on the bar's thread (fg::force)
    }
    // One worker thread per click instead of one shared serial queue: previously a single slow window
    // (IsHungAppWindow taking seconds, or a synchronous ShowWindow waiting on D3D restore) blocked every
    // click behind it, so clicking Helium after another busy window appeared to ignore the click.
    let req_gen = SWITCH_GEN.fetch_add(1, Relaxed) + 1;
    let raw = w as usize;
    if std::thread::Builder::new().name("switch".into()).spawn(move || unsafe { bring_ex(raw as HWND, fast, req_gen) }).is_err() {
        bring_ex(w, fast, 0);
    }
}

fn take_maximized(w: HWND) -> bool {
    let mut v = WAS_MAX.lock().unwrap_or_else(|e| e.into_inner());
    let Some(i) = v.iter().position(|&x| x == w as usize) else { return false };
    v.swap_remove(i);
    true
}

pub(crate) unsafe fn restore_card(w: HWND) {
    ShowWindowAsync(w, if take_maximized(w) { SW_SHOWMAXIMIZED } else { SW_RESTORE });
}

unsafe fn bring_ex(w: HWND, fast: bool, epoch: u64) {
    let latest = || epoch == 0 || SWITCH_GEN.load(Relaxed) == epoch;
    // queued on the switch thread, the window may have closed or been minimized again before its turn came
    if IsWindow(w) == 0 || !latest() {
        return;
    }
    if IsHungAppWindow(w) != 0 {
        let _no_transitions = (IsIconic(w) != 0).then(|| winrust_common::fg::NoTransitions::new(w));
        if IsIconic(w) != 0 {
            ShowWindowAsync(w, SW_RESTORE);
        }
        if latest() {
            SetForegroundWindow(w);
        }
        return;
    }
    // WPF_RESTORETOMAXIMIZED: the window was maximized before it was minimized, so it must come back maximized.
    const RESTORE_TO_MAX: u32 = 0x0002;
    let mut wp: WINDOWPLACEMENT = zeroed();
    wp.length = size_of::<WINDOWPLACEMENT>() as u32;
    let placed = GetWindowPlacement(w, &mut wp) != 0;
    let was_iconic = IsIconic(w) != 0;
    let remembered = take_maximized(w);
    let was_max = was_iconic && (remembered || (placed && wp.flags & RESTORE_TO_MAX != 0));
    if !latest() {
        return;
    }
    if was_max && placed {
        let _no_transitions = winrust_common::fg::NoTransitions::new(w);
        if wp.rcNormalPosition.right > wp.rcNormalPosition.left && wp.rcNormalPosition.bottom > wp.rcNormalPosition.top {
            let mut mi: MONITORINFO = zeroed();
            mi.cbSize = size_of::<MONITORINFO>() as u32;
            if GetMonitorInfoW(MonitorFromRect(&wp.rcNormalPosition, MONITOR_DEFAULTTONEAREST), &mut mi) != 0 {
                clamp_rect(&mut wp.rcNormalPosition, workspace(mi.rcWork, mi.rcMonitor));
            }
        }
        wp.showCmd = 3; // SW_SHOWMAXIMIZED
        if SetWindowPlacement(w, &wp) == 0 {
            SwitchToThisWindow(w, 1);
        }
        nudge_repaint(w);
        if GetForegroundWindow() != w && latest() {
            force_fg(w);
        }
    } else if was_iconic {
        if fast {
            force_fg_restore_async(w);
        } else {
            force_fg_restore(w);
        }
        nudge_repaint(w);
    } else if GetForegroundWindow() != w && latest() {
        force_fg(w);
    }
}

/// Chromium/CEF windows restored from minimized sometimes come back unpainted (blank gray, #1787): ask for a repaint.
unsafe fn nudge_repaint(w: HWND) {
    use windows_sys::Win32::Graphics::Gdi::InvalidateRect;
    InvalidateRect(w, std::ptr::null(), 0);
}

/// Restores and raises every window in a snap group together, bringing `focus` (if live) to the front last.
pub(crate) unsafe fn bring_group(members: &[HWND], focus: Option<HWND>) {
    let live: Vec<HWND> = members.iter().copied().filter(|&w| IsWindow(w) != 0).collect();
    if live.is_empty() {
        return;
    }
    let last = focus.filter(|w| live.contains(w)).or_else(|| live.last().copied());
    for &w in &live {
        if Some(w) != last {
            bring(w);
        }
    }
    if let Some(w) = last {
        bring(w);
    }
}

/// Most recently active window in `wins`, using a Z-order snapshot with normal windows tiered before topmost overlays.
pub(super) unsafe fn last_active_in(wins: &[HWND], fg: Option<HWND>) -> Option<HWND> {
    let mut v: Vec<HWND> = Vec::new();
    EnumWindows(Some(collect), &mut v as *mut _ as LPARAM);
    let with_topmost: Vec<(HWND, bool)> = v
        .into_iter()
        .filter(|w| wins.contains(w))
        .map(|w| (w, GetWindowLongW(w, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST != 0))
        .collect();
    alt_order::switcher_order(&with_topmost, fg).into_iter().next()
}

/// Handles left-click on a grouped taskbar button when `Opt::GroupClick` is enabled.
/// Returns `true` if handled, or `false` to fall back to the default preview/menu behavior.
pub(crate) unsafe fn click_group(wins: &[HWND]) -> bool {
    let Some(mode) = grouping::GroupClickMode::from_opt(opt(Opt::GroupClick)) else {
        return false;
    };
    let fg = GetForegroundWindow();
    let fg_opt = (!fg.is_null()).then_some(fg);
    let active_fg = fg_opt.filter(|&w| IsIconic(w) == 0);
    let last = last_active_in(wins, fg_opt);
    // Pinned app buttons populate `wins` in EnumWindows Z-order, which shifts after every foreground change;
    // sort a local copy by HWND so Cycle visits every window instead of alternating between the top two.
    let mut ordered: Vec<HWND> = wins.to_vec();
    ordered.sort_unstable_by_key(|&w| w as usize);
    match grouping::group_click_action(mode, &ordered, active_fg, last) {
        None => false,
        Some(grouping::GroupClickAction::Minimize(w)) => {
            minimize(w);
            true
        }
        Some(grouping::GroupClickAction::Focus(w)) => {
            bring(w);
            true
        }
    }
}

/// Extra-info tag on our own `SendInput` events so `kb_hook` never treats them as external touchpad gestures.
pub(crate) const SYNTH_TAG: usize = 0x5752_5359;

pub(crate) fn key_input(vk: u16, flags: u32, tag: usize) -> INPUT {
    let mut i: INPUT = unsafe { zeroed() };
    i.r#type = INPUT_KEYBOARD;
    i.Anonymous.ki.wVk = vk;
    i.Anonymous.ki.dwFlags = flags;
    i.Anonymous.ki.dwExtraInfo = tag;
    i
}

/// Sends an unassigned key tap (`0xE8`) so Windows does not open its own Start menu on `Win` release.
/// Returns `false` when `SendInput` is blocked (e.g. UIPI or kernel anti-cheat while a game is foreground).
pub(crate) unsafe fn tap_e8(tag: usize) -> bool {
    let extra = if tag == 0 { SYNTH_TAG } else { tag };
    let v = [key_input(0xE8, 0, extra), key_input(0xE8, KEYEVENTF_KEYUP, extra)];
    SendInput(v.len() as u32, v.as_ptr(), size_of::<INPUT>() as i32) == v.len() as u32
}

/// Releases a Win or Alt key with an unassigned 0xE8 tap before it (so no Start menu or window menu bar opens): one
/// SendInput call, so no real key lands in between. false = Windows took nothing or only a part.
pub(crate) unsafe fn masked_release(vk: u16, extended: bool) -> bool {
    let up = KEYEVENTF_KEYUP | if extended { KEYEVENTF_EXTENDEDKEY } else { 0 };
    let v = [key_input(0xE8, 0, SYNTH_TAG), key_input(0xE8, KEYEVENTF_KEYUP, SYNTH_TAG), key_input(vk, up, SYNTH_TAG)];
    SendInput(v.len() as u32, v.as_ptr(), size_of::<INPUT>() as i32) == v.len() as u32
}

