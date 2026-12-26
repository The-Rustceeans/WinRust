use super::*;

pub(crate) fn layout(w: i32) -> Layout {
    layout_with_inset(w, soda_music::width(w))
}

pub(crate) fn layout_with_inset(w: i32, inset: i32) -> Layout {
    if mac_dock() {
        // the dock: apps from the left in even cells, the right group at the right end as in the other styles
        let pad = mac::pad();
        let g = mac::group_gap(); // the pieces of the right group stand apart
        let clock = (w - pad - clock_w(), w - pad);
        let bell = if mac::bell_w() > 0 { mac::bell_w() + g } else { 0 }; // the bell stands between them and the clock
        let power = (clock.0 - g - bell - sc(32) * power_keys().len() as i32, clock.0 - g - bell);
        let sys = (power.0 - sys_w(), power.0);
        let wid = (sys.0 - g - widgets::width() - argus::width(), sys.0 - g);
        let apps = (wid.0 - sc(24) * tray_count() as i32, wid.0);
        let start_w = mac::start_w();
        let n = primary_n() as i32;
        let a0 = mac::apps_x0();
        let room = (apps.0 - mac::divider_room() - a0).max(0);
        let bw = fit::dock_cell(n - 1, room, mac::cell(), sc(16));
        let btn_x = (0..n).map(|i| if i == 0 { pad } else { a0 + (i - 1) * bw }).collect();
        let btn_w = (0..n).map(|i| if i == 0 { start_w } else { bw }).collect();
        return Layout { lead: 0, gear_x: -100_000, start_x: pad, x0: a0 - bw, bw, gap: 0, power, apps, sys, wid, clock, showdesk_x: clock.1, btn_x, btn_w, edge: false };
    }
    let gap = bar_gap();
    // Keep Show Desktop at the screen edge. Only the clock and the groups to its left move.
    let (pad, sliver) = if win7() && !vert() { (sc(6), sc(showdesk_w())) } else { (sc(6), 0) };
    let showdesk_x = w - pad - sliver;
    let end = showdesk_x - inset;
    let clock = (end - clock_w(), end);
    let power = if power_keys().is_empty() {
        (clock.0, clock.0)
    } else {
        (clock.0 - sc(4) - sc(32) * power_keys().len() as i32, clock.0 - sc(4))
    };
    let sys = (power.0 - sc(4) - sys_w(), power.0 - sc(4));
    let wid = (sys.0 - widgets::width() - argus::width(), sys.0);
    let apps = (wid.0 - sc(24) * tray_count() as i32, wid.0);
    let sl = i18n::style::start_left();
    let btns_len = primary_n() as i32;
    let lead = lead_keys().len() as i32;
    if show_labels() {
        let labeled: Vec<bool> = BTNS.with_borrow(|b| b.iter().take(primary_n()).enumerate().map(|(i, b)| i > 0 && !b.wins.is_empty()).collect());
        let (icon_min, icon_max, label_max) = bar_button_limits();
        let labeled_n = labeled.iter().filter(|&&on| on).count() as i32;
        let idle_pins = labeled.iter().skip(1).filter(|&&on| !on).count() as i32;
        let compact_n = lead + i32::from(!sl) + idle_pins;
        let right_edge = apps.0 - sc(8);
        let base_left = sc(GEAR_X.0) + if gear_on_bar() { sc(GEAR_X.1 + 6) } else { 0 };
        let avail = (right_edge - (base_left + if sl { icon_max + gap } else { 0 })).max(1);
        let (bw, lw) = compute_widths(avail, gap, compact_n, labeled_n, icon_min, icon_max, label_max, fit_mode());
        let (start_left_x, gear_x) = if sl {
            let sx = sc(GEAR_X.0);
            (sx, sx + bw + gap)
        } else {
            (0, sc(GEAR_X.0))
        };
        let left_min = gear_x + if gear_on_bar() { sc(GEAR_X.1 + 6) } else { 0 };
        let gaps = (compact_n + labeled_n - 1).max(0) * gap;
        let row_w = compact_n * bw + labeled_n * lw + gaps;
        let right_limit = right_edge - row_w;
        let centered = (w - row_w) / 2;
        let x0 = if i18n::style::align_left() { left_min } else { centered }.min(right_limit).max(left_min);
        let edge = x0 == left_min;
        let start_x = if sl { start_left_x } else { x0 + if opt(Opt::StartFirst) != 0 { 0 } else { lead * (bw + gap) } };
        let mut btn_x = Vec::with_capacity(labeled.len());
        let mut btn_w = Vec::with_capacity(labeled.len());
        if !labeled.is_empty() {
            btn_x.push(start_x);
            btn_w.push(bw);
        }
        let mut cur = x0 + (lead + i32::from(!sl)) * (bw + gap);
        for &on in labeled.iter().skip(1) {
            let w_i = if on { lw } else { bw };
            btn_x.push(cur);
            btn_w.push(w_i);
            cur += w_i + gap;
        }
        return Layout { lead, gear_x, start_x, x0, bw, gap, power, apps, sys, wid, clock, showdesk_x, btn_x, btn_w, edge };
    }
    // A Win 11 taskbar button has one fixed width: the icon plus the same air on both sides. Deriving it from "whatever is
    // left" made the whole row breathe with the tray, the clock and the widgets, so one digit more in "CPU 100%" shrank
    // every icon and slid the row sideways (#466, #436, #346, #235). A row that truly does not fit is compressed instead,
    // and never below 16 px.
    let total_n = (btns_len + lead).max(1); // + the search and Task View slots
    let group_n = (total_n - i32::from(sl)).max(1);
    let pitch = fit::compact_width(icon_px(), icon_air()); // the number `fit_content_w()` reserves per compact button
    let gear_air = if gear_on_bar() { sc(GEAR_X.1 + 6) } else { 0 };
    let left_min = sc(GEAR_X.0) + if sl { pitch + gap } else { 0 } + gear_air; // clear of the gear (and Start if pinned left)
    let room = (apps.0 - sc(8) - left_min).max(sc(16)); // from the left end of the row to the tray icons
    // A content-fit bar is capped by the screen, so it squeezes its row like every other bar once the row is wider
    // than the room left of the tray, instead of painting its last buttons under the tray icons (#1915).
    let bw = fit::compact_slot(group_n, room, gap, pitch, sc(16));
    let group_w = group_n * (bw + gap) - gap;
    // ...but never so far right that the windows' buttons run into the tray: then the whole row shifts left
    let right_limit = (apps.0 - sc(8) - group_w).max(left_min);
    let start_left_x = if sl { sc(GEAR_X.0) } else { 0 };
    let gear_x = if sl { sc(GEAR_X.0) + bw + gap } else { sc(GEAR_X.0) };
    let x0 = if i18n::style::align_left() { left_min } else { ((w - group_w) / 2).clamp(left_min, right_limit) };
    let start_x = if sl { start_left_x } else { x0 + if opt(Opt::StartFirst) != 0 { 0 } else { lead * (bw + gap) } };
    Layout { lead, gear_x, start_x, x0, bw, gap, power, apps, sys, wid, clock, showdesk_x, btn_x: Vec::new(), btn_w: Vec::new(), edge: x0 == left_min }
}

pub(crate) unsafe fn hit(hwnd: HWND, x: i32, y: i32) -> i32 {
    let mut r: RECT = zeroed();
    GetClientRect(hwnd, &mut r);
    if !dropopen::inside(r.right, r.bottom, x, y) { return NONE; } // captured mouse events can be outside the bar
    // a side bar runs the same layout along its height
    let (x, l) = if vert() { (y, layout(r.bottom)) } else { (x, layout(r.right)) };
    let (sl, gear) = (i18n::style::start_left(), gear_on_bar());
    if mac_dock() {
        let n = primary_n() as i32;
        let (sx, sw, _) = mac::search();
        let (tx, tw) = mac::taskview();
        if mac::start_w() > 0 && x < l.start_x + l.btn_width(0) {
            return 0; // Start reaches to the bar's left end
        }
        if sw > 0 && x >= sx && x < sx + sw {
            return SEARCH;
        }
        if tw > 0 && x >= tx && x < tx + tw {
            return TASKVIEW;
        }
        let bx = mac::bell_x(&l);
        if mac::bell_w() > 0 && x >= bx && x < bx + mac::bell_w() {
            return BELL;
        }
        let a0 = mac::apps_x0();
        let apps_end = (a0 + (n - 1) * l.bw).min(l.apps.0 - mac::divider_room());
        if n > 1 && l.bw > 0 && x >= a0 && x < apps_end {
            return 1 + (x - a0) / l.bw;
        }
        if x < l.apps.0 {
            return NONE; // a divider's air
        }
    } else if sl {
        if x < l.start_x + l.bw {
            return 0; // Start reaches all the way to the screen corner
        }
        if gear && x >= l.gear_x && x < l.gear_x + sc(GEAR_X.1) {
            return GEAR;
        }
    } else if gear && x < l.gear_x + sc(GEAR_X.1) {
        return GEAR;
    }
    // Start pinned left and the gear already reach the corner. Without them the row's first button takes the padding
    // before it when the row starts at the bar's start and the bar at the screen's edge: the corner pixel opens it (#675)
    let corner = x >= 0 && !sl && !gear && l.edge && { // x < 0: a captured drag that left the bar, not the corner
        let (bx, by) = bar_pos();
        if vert() { by <= 0 } else { bx <= 0 }
    };
    let first = || slot_key(0, lead_keys(), opt(Opt::StartFirst) != 0, sl);
    if x >= l.clock.1 {
        // The transparent parts of the player must not trigger Show Desktop.
        return if mac_dock() || x < l.showdesk_x { NONE } else { SHOWDESK };
    }
    if x >= l.clock.0 && l.clock.1 > l.clock.0 {
        return CLOCK;
    }
    if x >= l.power.0 {
        return power_keys().get(((x - l.power.0) / sc(32).max(1)) as usize).copied().unwrap_or(NONE);
    }
    if x >= l.sys.0 {
        let d = x - l.sys.0;
        if mac_dock() {
            let st = mac::status().0;
            return if d < st.lang {
                LANG
            } else if net_slot() > 0 && d < st.cuts.0 {
                WIFI_I
            } else if d >= st.dev_cut {
                DEV_I
            } else if vol_slot() > 0 && (d < st.cuts.1 || BAT.get().0 < 0) {
                VOL_I
            } else if BAT.get().0 >= 0 {
                BAT_I
            } else {
                NONE
            };
        }
        let (lw, ww, vw) = (sc(lang_slot()), sc(net_slot()), sc(vol_slot()));
        let vol_end = lw + ww + vw;
        let bat_end = vol_end + sc(bat_slot());
        let devs = !vert() && !devbat::list().is_empty();
        return if d < lw { LANG } else if ww > 0 && d < lw + ww { WIFI_I } else if vw > 0 && d < vol_end { VOL_I } else if BAT.get().0 >= 0 && (d < bat_end || !devs) { BAT_I } else if devs { DEV_I } else { NONE };
    }
    if x >= l.wid.0 {
        return if x < l.wid.0 + widgets::meter_width() { CPU_METER } else { NONE };
    }
    if x >= l.apps.0 {
        // no chevron when nothing is hidden: the first kept icon then sits in its slot
        return TAPP + (x - l.apps.0) / sc(24).max(1) + i32::from(!tray::chevron_shown());
    }
    if !l.btn_x.is_empty() {
        let lead_n = l.lead + i32::from(!sl);
        let d = x - l.x0;
        if d < 0 {
            return if corner { first() } else { NONE };
        }
        let step = (l.bw + l.gap).max(1);
        let slot = d / step;
        if slot < lead_n {
            return if d % step >= l.bw { NONE } else { slot_key(slot, lead_keys(), opt(Opt::StartFirst) != 0, sl) };
        }
        for i in 1..l.btn_x.len() {
            let bx = l.btn_x[i];
            if x >= bx && x < bx + l.btn_w[i] {
                return i as i32;
            }
        }
        return NONE;
    }
    let n = primary_n() as i32 + l.lead - i32::from(sl);
    let step = (l.bw + l.gap).max(1);
    let (d, i) = (x - l.x0, (x - l.x0) / step);
    if d < 0 && corner && n > 0 { first() } else if d < 0 || d % step >= l.bw || i >= n { NONE } else { slot_key(i, lead_keys(), opt(Opt::StartFirst) != 0, sl) }
}
