//! rust-settings: clicks, navigation and running commands.
//! (split out of main.rs; shares its items through `super::*`).

use super::*;

pub(super) static MAIN: std::sync::atomic::AtomicIsize = std::sync::atomic::AtomicIsize::new(0);

/// Whether `x` is over the column the rows are drawn in: the sidebar and the margins are not rows.
fn over_rows(cw: i32, dpi: i32, x: i32) -> bool {
    let (l, r) = col(cw, dpi);
    x >= l && x < r
}

/// The row under client y (device px), None above the rows or past the last one.
pub(super) fn row_at_scrolled(a: &App, cw: i32, x: i32, y: i32) -> Option<usize> {
    let p = |v: i32| (v as f64 * (a.dpi as f64 / 96.0)) as i32;
    if y < p(HEAD) || !over_rows(cw, a.dpi, x) {
        return None;
    }
    let rows = &a.pages.get(a.page)?.rows;
    row_at(rows, y, p(ROWS_TOP), p(a.scroll), &p)
}

pub(super) fn click(x: i32, y: i32, cw: i32, ch: i32) -> Option<Act> {
    APP.with_borrow(|a| {
        let p = |v: i32| (v as f64 * (a.dpi as f64 / 96.0)) as i32;
        if x < p(SIDE) {
            return sidebar::at(a, x, y, ch).map(Act::Nav);
        }
        if chrome::on_track(a, cw, x, y) && view_max(a, cw, ch) > 0 {
            return Some(Act::Track(y));
        }
        if a.home {
            return overview::at(a, cw, x, y).map(|(i, part, r)| Act::Part(i, part, r));
        }
        if show_back(a) {
            let b = back_rect(cw, a.dpi);
            if x >= b.left && x < b.right && y >= b.top && y < b.bottom {
                return Some(Act::Home);
            }
        }
        if a.page == SECURITY_PAGE && security::is_home() {
            return security::card_at(cw, a.dpi, a.scroll, x, y).map(Act::SecCard);
        }
        if a.page == TOPBAR_PAGE && topbar_opts::is_home() {
            return topbar_opts::card_at(cw, a.dpi, a.scroll, x, y).map(Act::TopbarCard);
        }
        let rows = &a.pages.get(a.page)?.rows;
        let idx = row_at_scrolled(a, cw, x, y)?;
        let row = match rows.get(idx)? {
            Row::Hint(inner, _) => inner.as_ref(),
            r => r,
        };
        match row {
            Row::Cycle(_, _, op) if listed(*op) => {
                let ((left, right), top) = (col(cw, a.dpi), p(ROWS_TOP + row_top(rows, idx)) - p(a.scroll));
                Some(Act::Pick(*op, idx, RECT { left, top, right: right - p(12), bottom: top + p(row_height(row)) - p(8) }))
            }
            Row::Cycle(_, _, op) => Some(Act::Do(*op)),
            Row::Slider(_, src) => {
                let (l, r) = track(cw, a.dpi);
                (x >= l - p(12) && x <= r + p(12)).then_some(Act::Slide(*src, x))
            }
            Row::Item(_, _, cmd) => Some(Act::Cmd(cmd.clone())),
            Row::Arrange(_) => Some(Act::Arr(x, y)),
            Row::Styles(k) => Some(Act::Gallery(x, *k)),
            Row::Walls(line, half) => {
                let (l, r) = col(cw, a.dpi);
                let c = look::column(x, l, r, live::PER_LINE)?;
                let v = line.get(c)?;
                let bin = live::in_own(&v.path) && live::remove_hit(a, cw, idx - *half as usize, c, x, y);
                Some(Act::Cmd(if bin { Cmd::RemoveVideo(v.path.clone()) } else { Cmd::Video(v.clone()) }))
            }
            Row::Swatches(_) => Some(Act::Swatch(x)),
            Row::Preview(_) | Row::BarPreview(..) => None,
            Row::BarPosition(_) => Some(Act::BarPos(x)),
            Row::PowerOrder => Some(Act::PowerPill(x)),
            Row::BarMenuItem(ci, _, first) => Some(Act::BarMenuChip(*ci, *first, x)),
            Row::Toggle { key, name, on_when, default, .. } => {
                let on = is_on(sys::dword(HKEY_CURRENT_USER, key, name), *on_when, *default);
                Some(Act::Flip(key, name, if on { 1 - on_when } else { *on_when }))
            }
            Row::Wifi(n, _) => Some(Act::Wifi(n.clone())),
            Row::Menu(e) => menu::click(e, x, cw, a.dpi),
            Row::Detail(d) => menu::click_detail(d),
            Row::Optional(id, ..) => Some(Act::Cmd(Cmd::PickUpdate(id.clone()))),
            Row::Adapter(ad, _) => Some(Act::Adapter(ad.name.clone())),
            Row::Switch(_, _, op) => Some(Act::Do(*op)),
            Row::Info(..) | Row::Progress(..) | Row::Header(_) | Row::State(..) | Row::Hint(..) => None,
        }
    })
}

/// Ends the confirmation of a display change: `keep` saves the mode, otherwise the saved one comes back.
pub(super) unsafe fn finish_confirm(hwnd: HWND, keep: bool) {
    unsafe {
        KillTimer(hwnd, 1);
        APP.with_borrow_mut(|a| a.pending = 0);
        if keep {
            display::keep_scale();
        }
        match (keep, display::current()) {
            (true, Some(m)) => {
                display::apply(m, true);
            }
            _ => display::revert(),
        }
        InvalidateRect(hwnd, null(), 0);
    }
}

/// The rows that act on a click (the others open a list, see `choose`).
pub(super) unsafe fn display_or_mute(_hwnd: HWND, op: Op) {
    match op {
        Op::Mute => audio::set_mute(false, !audio::muted(false).unwrap_or(false)),
        Op::MicMute => audio::set_mute(true, !audio::muted(true).unwrap_or(false)),
        Op::Primary => drop(display::make_primary()),
        Op::BarHere => {
            // the topbar reads the list once a second
            if let (Some(key), Some(on)) = (display::selected_key(), bar_here_on()) {
                let _ = winrust_common::bar_displays::set_hidden(&key, on);
            }
            bar_here_changed();
        }
        Op::Hdr => {
            if let Some(on) = display::hdr() {
                display::set_hdr(!on);
            }
        }
        Op::Bt => {
            if let Some(on) = bt::state().bt {
                bt::set_bluetooth(!on, ping);
            }
        }
        Op::Air => {
            if let Some(on) = bt::state().air {
                bt::set_airplane(!on, ping);
            }
        }
        Op::Hot => {
            if let Some(on) = hotspot::state().on {
                hotspot::set(!on, ping);
            }
        }
        Op::PictureScreen => backdrop::next(),
        Op::LiveScreen | Op::LiveVolume | Op::LiveSpeed | Op::LiveFit | Op::LivePause => live::change(op),
        Op::DeskColor => wall::pick_color(_hwnd),
        Op::WallpaperLink => wall::link::start(_hwnd),
        Op::FwDomain | Op::FwPrivate | Op::FwPublic | Op::SmartScreen | Op::Pua | Op::EdgeSmartScreen | Op::EdgePua | Op::Cfa | Op::MemoryIntegrity => security::toggle(op),
        Op::HotName => unsafe { open_prompt(_hwnd, Prompt::HotName) },
        Op::HotPass => unsafe { open_prompt(_hwnd, Prompt::HotPass) },
        Op::Proxy => unsafe { open_prompt(_hwnd, Prompt::Proxy(false)) },
        Op::Pac => unsafe { open_prompt(_hwnd, Prompt::Proxy(true)) },
        Op::DnsCustom => unsafe { open_prompt(_hwnd, Prompt::Dns(net::dns::custom_prefill())) },
        Op::NightSchedule => unsafe { open_prompt(_hwnd, Prompt::NightSchedule) },
        Op::WinRustAutoUpdate => {
            if let Some(on) = winrust_autoupdate_on() {
                set_winrust_autoupdate(!on);
            }
        }
        Op::WinRustNotifyOnly => {
            if let Some(on) = winrust_notify_only_on() {
                set_winrust_notify_only(!on);
            }
        }
        Op::BarFlag(id) => topbar_opts::toggle_flag(id),
        Op::StartList | Op::StartGroups | Op::StartGpu => startmenu_rows::toggle(op, _hwnd),
        Op::Terminal => {
            use winrust_common::terminal;
            let done = if terminal::enabled() {
                terminal::disable()
            } else {
                std::env::current_exe().and_then(|exe| terminal::enable(&exe.to_string_lossy()))
            };
            if let Err(e) = done {
                note(e.to_string());
            }
        }
        Op::Aurora => {
            if let Err(e) = glass::set_aurora_enabled(!glass::aurora_enabled()) {
                note(e.to_string());
            } else {
                unsafe { frame(_hwnd) };
            }
        }
        _ => {}
    }
}

/// Asks the window (from any thread) to read the page again.
pub(super) fn ping() {
    unsafe { PostMessageW(MAIN.load(std::sync::atomic::Ordering::Relaxed) as HWND, WM_REFRESH, 0, 0) };
}

/// Shows `s` in the bottom bar and reads the page again (from any thread).
pub(super) fn note(s: String) {
    let b = Box::into_raw(Box::new(s));
    if unsafe { PostMessageW(MAIN.load(std::sync::atomic::Ordering::Relaxed) as HWND, WM_NOTE, 0, b as isize) } == 0 {
        drop(unsafe { Box::from_raw(b) });
    }
}


mod commands;
mod nav;

pub(super) use commands::{run_cmd, sync_ui_font_row};
pub(super) use nav::{
    clamp_scroll, close_subview, go_home, fill, goto, net_arrived, refresh_page, start_drag, view_max,
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_side_margins_are_not_rows() {
        let (cw, dpi) = (940, 96);
        let (l, r) = col(cw, dpi);
        assert!(over_rows(cw, dpi, l) && over_rows(cw, dpi, r - 1), "the row column");
        assert!(!over_rows(cw, dpi, l - 1) && !over_rows(cw, dpi, r), "just outside it");
        assert!(!over_rows(cw, dpi, 0) && !over_rows(cw, dpi, cw - 1), "the sidebar and the scroll thumb");
        // a scaled display keeps the same rule
        let (l, r) = col(1400, 144);
        assert!(over_rows(1400, 144, l) && over_rows(1400, 144, r - 1) && !over_rows(1400, 144, r));
    }
}
