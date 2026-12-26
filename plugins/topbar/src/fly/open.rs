//! topbar flyouts: panel window creation and initial state setup.

use super::*;

pub(super) fn open_panel(k: Kind, catalog: Option<std::thread::JoinHandle<()>>) {
    show_panel(k, catalog, true, null_mut());
}

pub(super) fn open_panel_replacing(k: Kind, old: HWND) {
    show_panel(k, None, true, old);
}

struct ReplaceGuard(HWND);
impl Drop for ReplaceGuard {
    fn drop(&mut self) {
        let h = self.0;
        if !h.is_null() {
            if REPLACING.get() == h { REPLACING.set(null_mut()); }
            unsafe {
                crate::liquid::forget(h);
                if IsWindow(h) != 0 { DestroyWindow(h); }
            }
        }
    }
}

pub(crate) fn preview_start_settings() {
    if crate::BAR.load(Relaxed) == 0 { return; }
    close_now();
    show_panel(Kind::Start, None, false, null_mut());
    let hwnd = FH.get();
    if !hwnd.is_null() {
        unsafe { SetTimer(hwnd, START_PREVIEW_TIMER, 2400, None); }
    }
}

pub(super) const START_PREVIEW_TIMER: usize = 0x538;

fn show_panel(k: Kind, catalog: Option<std::thread::JoinHandle<()>>, activate: bool, old: HWND) {
    let _old = ReplaceGuard(old);
    // The panel counts as open only while its window is alive: Alt+F4 (or anything else destroying the window behind our
    // back) leaves the state saying "open", and then every Win press would only "close" a dead window and never open a new
    // one — the button looks dead until the bar restarts.
    if FLY.get() == Some(k) && unsafe { IsWindow(FH.get()) } != 0 {
        return close();
    }
    // Close any previous flyout immediately when another replaces it so two panels never overlap.
    close_now();
    DEACT.set((None, 0));
    crate::liquid::note("open: start");
    unsafe {
        HV.with_borrow_mut(|m| m.retain(|k, _| *k < 1_000_000)); // flyout keys are >= 1_000_000: no stale glow from the last panel
        CTX.set(None);
        ime::reset();
        QUERY.set(String::new());
        QUERY_GEN.set(QUERY_GEN.get().wrapping_add(1));
        SELALL.set(false);
        SCROLL.set(0);
        SCROLL_Y.set(0);
        reset_start_wheel();
        SEL.set(0);
        CHOSEN.set(false);
        PASS.set(None);
        NOTE.set(String::new());
        CONFIRM.set(-1);
        POWER_MENU.set(false);
        close_start_letters();
        OVER.set(None);
        if k == Kind::Cal {
            let t = display_now();
            CAL.set((t.wYear as i32, t.wMonth as i32));
        }
        SELDAY.set((0, 0, 0)); // each opening starts on today
        REM_TEXT.set(String::new());
        REM_EVERY.set(crate::rem::Every::Once);
        quick_time::dismiss();
        REM_PAST.set(false);
        match k {
            Kind::Wifi => {
                // Until the first reply, do not offer an adapter/network from a previous opening.
                NETS.set(Vec::new());
                NO_ACCESS.set(false);
                NET_READY.set(false);
                // drop any stale radio refusal from before this panel opened
                crate::quick::take_radio_denied();
                crate::quick::refresh();
            }
            Kind::Bt => {
                BT_DEVS.set(Vec::new());
                BT_READY.set(false);
                BT_BUSY.set(None);
                BT_ON.set(crate::quick::bluetooth());
                if let Ok(mut n) = BT_NOTE.lock() {
                    *n = None;
                }
            }
            Kind::Quick => {
                read_volume();
                // a refusal that came back after the last panel closed is old news: do not open Settings for it now
                crate::quick::take_radio_denied();
                crate::quick::refresh();
            }
            Kind::Volume => read_volume(),
            Kind::Cal => {
                reset_notes();
                if cal_notifs_on() { crate::notif::opened(); }
                crate::days::refresh();
            }
            Kind::Start => {
                pinned_load(); // the search card (rs-launcher) can add to this list from another process
                close_pin_group(null_mut(), false);
                cancel_pin_drag(false);
                let empty = lock_apps().is_empty();
                let stale = now_ms().saturating_sub(LAST_APPS_LOAD.load(Relaxed)) >= 60_000;
                if catalog.is_none() && (empty || stale) {
                    // refresh at most once a minute, never blocking Start open and not while it slides in
                    crate::shared::spawn(move || {
                        if !empty {
                            std::thread::sleep(std::time::Duration::from_millis(400));
                        }
                        load_apps();
                    });
                }
            }
            _ => {}
        }
        crate::liquid::note("open: state read");
        let (sys_bx, sys_bw) = crate::bar_x_w();
        // screen y of the Start button on a side bar, at the bar's own scale
        let sys_start_y = if vert() && k == Kind::Start { crate::barmon::top() + crate::bar_layout(crate::BAR.load(Relaxed) as HWND).btn_pos(0) } else { 0 };
        let quiet = PREVIEW.load(Relaxed) && crate::liquid::PICTURE.get().is_some(); // drawn into a picture, not shown
        let class = wide("topbar_fly");
        // the macOS style: glass, so not layered (DWM blurs only behind plain windows), and no fade: it is there at once
        let glass = fly_glass(k);
        // with Windows' animation effects off the flyout is there opaque at its place at once
        let animate = !glass && winrust_common::motion::enabled();
        // Compute geometry and create the flyout in PER_MONITOR_AWARE_V2 at the main bar monitor's live DPI:
        // topbar is system-DPI-aware, so after a live display-scale change barmon::rect() is virtualized while
        // the flyout window itself runs in physical pixels at the new DPI.
        let w7 = crate::start_win7() && k == Kind::Start;
        let hw = at_main_bar(|mon, sys_mon| {
            let [ml, mt, mr, mb] = mon;
            let (sw, sh) = (mr - ml, mb - mt);
            let bh = bar_h();
            let bar_top_y = if at_top() { mt } else { mb - bh - dock_gap() };
            let room = if vert() { sh - sc(16) } else if at_top() { sh - bh - sc(16) } else { bar_top_y - mt - sc(16) };
            BAR_ROOM.set(room.max(1));
            let (w, h) = size(k);
            let (w, h) = (sc(w), sc(h));
            let x = if vert() {
                if i18n::style::side() == i18n::style::Side::Left { ml + bh + sc(8) } else { mr - bh - sc(8) - w }
            } else {
                let bx = map_coord(sys_bx, sys_mon[0], sys_mon[2], ml, mr);
                let br = map_coord(sys_bx + sys_bw, sys_mon[0], sys_mon[2], ml, mr);
                let bw = (br - bx).max(1);
                let menu_x = map_coord(MENU_X.get(), sys_mon[0], sys_mon[2], ml, mr) - w / 2;
                // Win7 Start hugs the screen's left edge; the other flyouts keep their 8 px air.
                ml + flyout_x(k, w, sw, bx - ml, bw, opens_at_left(k), menu_x - ml, if w7 { 0 } else { sc(8) })
            };
            // min/max, not clamp: a page taller than the screen (the bar page at 150 %) made clamp panic and the menu never
            // showed on a side bar (#271)
            let fy = if vert() && k == Kind::Menu {
                let menu_y = map_coord(MENU_X.get(), sys_mon[1], sys_mon[3], mt, mb);
                (menu_y - h / 2).min(mb - h - sc(8)).max(mt + sc(8))
            } else if vert() && k == Kind::Start {
                side_start_y(map_coord(sys_start_y, sys_mon[1], sys_mon[3], mt, mb), h, mt, mb, sc(8)) // beside its button (#1641)
            } else if vert() {
                (mb - sc(8) - h).max(mt + sc(8))
            } else if at_top() {
                mt + bh + if w7 { 0 } else { sc(8) }
            } else {
                (bar_top_y - if w7 { 0 } else { sc(8) } - h).max(mt + sc(8))
            };
            let hw = CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_TOPMOST | if glass { 0 } else { WS_EX_LAYERED }, class.as_ptr(), null(), WS_POPUP, x, if animate { fy + sc(14) } else { fy }, w, h, null_mut(), null_mut(), GetModuleHandleW(null()), null());
            if hw.is_null() { return null_mut(); }
            if quiet {
                // nothing of it is on screen: the pointer and its wheel go to what is under it
                SetWindowLongPtrW(hw, GWL_EXSTYLE, GetWindowLongPtrW(hw, GWL_EXSTYLE) | (WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE) as isize);
            }
            if glass {
                crate::mac_glass(hw); // also tells Windows not to round the window: the glass has its own corners
            } else {
                SetLayeredWindowAttributes(hw, 0, if animate { 0 } else { 255 }, LWA_ALPHA); // starts invisible, anim_step fades it in
            }
            if k == Kind::Start {
                // accept file drops (an app dragged onto the panel is added to Start); the bar may be elevated, so lift UIPI for them
                DragAcceptFiles(hw, 1);
                for m in [WM_DROPFILES, 0x49 /* WM_COPYGLOBALDATA */, WM_COPYDATA] {
                    ChangeWindowMessageFilterEx(hw, m, MSGFLT_ALLOW, null_mut());
                }
                START_HW.store(hw as isize, Release);
                if catalog.is_none() {
                    drain_ready_icons(); // absorb icons pre-warmed at startup before the first paint
                    enqueue_missing_icons();
                }
            }
            FIN.set((x, fy));
            FIN_TOP.set(at_top());
            T0.set(now_ms());
            ICON_WAIT.set(false);
            if !glass {
                let rgn = if w7 { start_region(w, h) } else { CreateRoundRectRgn(0, 0, w + 1, h + 1, rr(16), rr(16)) };
                SetWindowRgn(hw, rgn, 1);
            }
            FH.set(hw);
            FLY.set(Some(k));
            FLY_HW.store(hw as isize, Release);
            if k == Kind::Cal { refresh_calendar(); }
            if k == Kind::Start {
                start_changed();
            }
            begin_state_reads(hw, k);
            hw
        });
        if hw.is_null() { return; }
        crate::liquid::note("open: window made");
        ShowWindow(hw, if activate { SW_SHOW } else { SW_SHOWNOACTIVATE });
        if FH.get() != hw || IsWindow(hw) == 0 { return; }
        if k == Kind::Cal { hover_calendar(hw); }
        crate::liquid::note("open: shown");
        if let Some(job) = catalog {
            job.join().unwrap();
            if FH.get() != hw || IsWindow(hw) == 0 { return; }
            drain_ready_icons();
            enqueue_missing_icons();
            T0.set(now_ms()); // start the fade with the complete list
        }
        if k == Kind::Start || k == Kind::Tools || glass {
            // The fade changes only opacity and position. Draw Start before it begins.
            // Glass: a layered window gets no paint message for being shown, so every panel but Start stayed empty
            // until its once-a-second refresh came round: up to a second of nothing after the click.
            RedrawWindow(hw, null(), null_mut(), RDW_INVALIDATE | RDW_UPDATENOW);
            if FH.get() != hw || IsWindow(hw) == 0 { return; }
        }
        if activate && !quiet {
            force_fg(hw);
        }
        drop(_old);
        if FH.get() != hw || IsWindow(hw) == 0 { return; }
        if activate && !quiet && GetForegroundWindow() != hw {
            unfocused_watch();
        }
        crate::liquid::note("open: focused");
        if matches!(k, Kind::Quick | Kind::Wifi | Kind::Bt | Kind::Cal) {
            SetTimer(hw, 1, 1000, None);
        }
        if animate {
            winrust_common::frames::next(hw, 3);
        }
    }
}

// ---------- actions ----------

/// `move_over_pill` for another monitor's `bar`: the just opened Start over its search field, whose left edge is at screen
/// `x` (in that monitor's real pixels).
pub(crate) fn move_over_second_pill(bar: HWND, x: i32, top: bool) {
    if !is_open(Kind::Start) { return; }
    unsafe {
        at_bar(bar, |b| {
            place_at_bar(Kind::Start, bar, b, top);
            let (w, h) = (sc(size(Kind::Start).0), sc(size(Kind::Start).1));
            // the bar is as wide as its monitor
            let (x, y) = (x.min(b.right - w - sc(8)).max(b.left + sc(8)), FIN.get().1);
            FIN.set((x, y));
            settle(Kind::Start, x, y, w, h);
        });
    }
}
