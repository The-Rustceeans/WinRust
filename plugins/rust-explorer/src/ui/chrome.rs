#![allow(unsafe_op_in_unsafe_fn)]
use super::*;
use super::WM_MOUSELEAVE;
use windows_sys::Win32::{UI::Input::KeyboardAndMouse::{TRACKMOUSEEVENT, TME_LEAVE, TrackMouseEvent}};
use crate::wm::WM_UI;

/// Hidden buttons use the same labels and command dispatch as visible ones. If there are no commands, More opens the folder menu directly.
unsafe fn overflow(h: HWND, l: &Layout) -> i32 {
    let (back, fwd, new) = ST.with_borrow(|s| (s.hist.pos > 0, s.hist.pos + 1 < s.hist.v.len(), can_create(&s.dir)));
    let items = [
        (BACK, l.back, "\u{E72B}", back), (FWD, l.fwd, "\u{E72A}", fwd),
        (UP, l.up, "\u{E74A}", true), (RELOAD, l.reload, "\u{E72C}", true),
        (NEW, l.new, "\u{E710}", new), (SEARCH, l.search, "\u{E721}", true),
        (VIEW, l.view, "\u{E8FD}", true), (SIDE, l.side, "\u{E946}", true),
    ];
    let mut hidden = items.into_iter().filter(|(_, r, _, enabled)| *enabled && r.right <= r.left).peekable();
    let commands = !ST.with_borrow(|s| this_pc(&s.dir)) && l.cmds.len() < CMD_GLYPHS.len();
    if !commands && hidden.peek().is_none() { return MORE; }
    let m = CreatePopupMenu();
    for (key, _, glyph, _) in hidden {
        menu::item(m, key as usize, glyph, tip_text(key), key == SIDE && crate::details::enabled());
    }
    if commands {
        for (i, glyph) in CMD_GLYPHS.iter().enumerate().skip(l.cmds.len()) {
            let key = CMD + i as i32;
            menu::item(m, key as usize, glyph, tip_text(key), false);
        }
    }
    menu::sep(m);
    menu::item(m, MORE as usize, "\u{E712}", tip_text(MORE), false);
    menu::track(h, m)
}

// ---------- chrome window ----------

pub unsafe extern "system" fn proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let (x, y) = ((lp & 0xFFFF) as i16 as i32, ((lp >> 16) & 0xFFFF) as i16 as i32);
    let layout_now = || {
        let mut r: RECT = std::mem::zeroed();
        GetClientRect(h, &mut r);
        layout(r.right, ST.with(|c| c.try_borrow().map_or(1, |s| s.tabs.len())))
    };
    match m {
        WM_PAINT => paint_chrome(h),
        WM_ERASEBKGND => return 1,
        WM_SIZE => { hide_tip(h); place_edit(h); InvalidateRect(h, ptr::null(), 0); } // the pill and the tabs re-flow: repaint it all
        WM_TIMER if wp == 4 => { InvalidateRect(h, ptr::null(), 0); }
        WM_TIMER if wp == TIP_TIMER => { KillTimer(h, TIP_TIMER); show_tip(h, HOT.get()); }
        WM_MOUSEMOVE => {
            if let Some(mut d) = TABDRAG.get() {
                if !d.moved && (x - d.x0).abs().max((y - d.y0).abs()) > sc(6) { d.moved = true; }
                if d.moved {
                    let l = layout_now();
                    let mut cr: RECT = std::mem::zeroed();
                    GetClientRect(h, &mut cr);
                    d.x = x;
                    d.slot = tab_gap(&l.tabs, x);
                    d.outside = x < 0 || x >= cr.right || y < 0 || y >= sc(40);
                    // over another explorer window? then that window shows the gap and takes the tab on release
                    let mut sp = POINT { x, y };
                    ClientToScreen(h, &mut sp);
                    let hit = other_explorer_at(sp, GetAncestor(h, GA_ROOT));
                    if hit != d.target {
                        send_tab_leave(d.target);
                        d.target = ptr::null_mut();
                    }
                    if !hit.is_null() && send_tab_hover(hit, sp).is_some() { d.target = hit; }
                    TABDRAG.set(Some(d));
                    if d.outside {
                        if !d.target.is_null() {
                            let hint = t!("Отпустите, чтобы перенести в это окно", "Release to move to this window", ar: "أفلت للنقل إلى هذه النافذة", ja: "離すとこのウィンドウに移動します", pt: "Solte para mover para esta janela", zh: "松开以移动到该窗口", es: "Suelta para mover a esta ventana", de: "Loslassen, um in dieses Fenster zu verschieben", fr: "Relâchez pour déplacer dans cette fenêtre", tr: "Bırakınca bu pencereye taşınır", tw: "放開即可移到此視窗", ko: "놓으면 이 창으로 이동합니다", uk: "Відпустіть, щоб перемістити в це вікно", it: "Rilascia per spostare in questa finestra");
                            show_drag_hint(h, x, y, hint);
                        } else if l.tabs.len() > 1 {
                            let hint = t!("Отпустите, чтобы открыть в новом окне", "Release to open in a new window", ar: "أفلت للفتح في نافذة جديدة", ja: "離すと新しいウィンドウで開きます", pt: "Solte para abrir em uma nova janela", zh: "松开以在新窗口中打开", es: "Suelta para abrir en una ventana nueva", de: "Loslassen, um in einem neuen Fenster zu öffnen", fr: "Relâchez pour ouvrir dans une nouvelle fenêtre", tr: "Bırakınca yeni bir pencerede açılır", tw: "放開即可在新視窗中開啟", ko: "놓으면 새 창에서 열립니다", uk: "Відпустіть, щоб відкрити в новому вікні", it: "Rilascia per aprire in una nuova finestra");
                            show_drag_hint(h, x, y, hint);
                        } else {
                            hide_tip(h);
                        }
                    } else {
                        hide_tip(h);
                    }
                    InvalidateRect(h, ptr::null(), 0);
                    return 0;
                }
            }
            let l = layout_now();
            let k = match hit(&l, x, y) { NONE => crumb_at(x, y).map_or(NONE, |i| CRUMB + i as i32), k => k };
            let mut tme = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 };
            TrackMouseEvent(&mut tme);
            if HOT.replace(k) != k {
                hide_tip(h);
                if key_rect(&l, k).is_some() && !tip_of(k).is_empty() { SetTimer(h, TIP_TIMER, TIP_DELAY, None); }
                InvalidateRect(h, ptr::null(), 0);
            }
        }
        WM_MOUSELEAVE => {
            hide_tip(h);
            HOT.set(NONE);
            InvalidateRect(h, ptr::null(), 0);
        }
        WM_LBUTTONDOWN | WM_MBUTTONDOWN => {
            hide_tip(h);
            let l = layout_now();
            let k = hit(&l, x, y);
            if k == NONE {
                if let Some(i) = crumb_at(x, y) {
                    if m == WM_MBUTTONDOWN { // as on a folder in the list
                        if let Some(p) = crumb_path(i) { crate::tab_open(p); }
                        return 0;
                    }
                    PRESS.set((CRUMB + i as i32, now()));
                    PostMessageW(GetParent(h), WM_UI, 21, i as isize); // a path part: go there
                } else if inside(&l.pill, x, y) {
                    // the rest of the pill: type a path (or refine the active search)
                    if searching() {
                        set_asking(true);
                        crate::edits::update_search_hint();
                    }
                    let edit = ST.with(|c| c.try_borrow().map_or(ptr::null_mut(), |s| s.edit));
                    SetFocus(edit);
                    SendMessageW(edit, EM_SETSEL, 0, -1);
                }
                InvalidateRect(h, ptr::null(), 0);
                return 0;
            }
            PRESS.set((k, now()));
            InvalidateRect(h, ptr::null(), 0);
            // a tab pressed can be dragged along the bar, pulled out into a window of its own, or dropped on another explorer
            if m == WM_LBUTTONDOWN && (TAB..CLOSE).contains(&k) {
                let from = (k - TAB) as usize;
                TABDRAG.set(Some(TabDrag { from, x0: x, y0: y, x, moved: false, slot: from, outside: false, target: ptr::null_mut() }));
                SetCapture(h);
            }
            let k = if k == MORE { overflow(GetParent(h), &l) } else { k };
            if k == 0 { return 0; } // dismissed the overflow menu
            let (act, idx) = match k {
                k if (CMD..CMD_END).contains(&k) => (k as usize - CMD as usize + 10, 0), NEW => (24, 0), BACK => (4, 0), FWD => (5, 0), UP => (6, 0), RELOAD => (7, 0), SEARCH => (9, 0), VIEW => (8, 0), MORE => (23, 0), SCOPE => (25, 0), SIDE => (26, 0), PLUS => (3, 0),
                k if k >= CLOSE => (2, (k - CLOSE) as isize),
                k => (if m == WM_MBUTTONDOWN { 2 } else { 1 }, (k - TAB) as isize), // middle click on a tab closes it
            };
            PostMessageW(GetParent(h), WM_UI, act, idx);
        }
        WM_LBUTTONUP => {
            if let Some(d) = TABDRAG.take() {
                if GetCapture() == h { ReleaseCapture(); }
                HOT.set(NONE);
                hide_tip(h);
                InvalidateRect(h, ptr::null(), 0);
                if !d.moved { return 0; }
                if !d.target.is_null() {
                    // dropped on another explorer window: hand the folder over, then drop the tab here (the last tab closes this window)
                    let mut sp = POINT { x, y };
                    ClientToScreen(h, &mut sp);
                    let slot = send_tab_hover(d.target, sp);
                    let dir = ST.with_borrow(|st| st.tabs.get(d.from).map(|t| t.dir.clone()));
                    if let (Some(slot), Some(dir)) = (slot, dir) {
                        if send_tab_move(d.target, slot, &dir) {
                            PostMessageW(GetParent(h), WM_UI, 29, d.from as isize);
                            return 0;
                        }
                    }
                    send_tab_leave(d.target);
                    return 0;
                }
                let l = layout_now();
                let mut cr: RECT = std::mem::zeroed();
                GetClientRect(h, &mut cr);
                let outside = x < 0 || x >= cr.right || y < 0 || y >= sc(40);
                if outside {
                    // pulled out of the tab bar: the tab opens in a new explorer window
                    if l.tabs.len() > 1 { PostMessageW(GetParent(h), WM_UI, 28, d.from as isize); }
                } else {
                    let to = crate::navigate::tab_drop_index(d.from, tab_gap(&l.tabs, x));
                    if to != d.from && to < l.tabs.len() { PostMessageW(GetParent(h), WM_UI, 27, (d.from | (to << 16)) as isize); }
                }
            }
            return 0;
        }
        // the capture went elsewhere (Alt+Tab, a popup): the drag is called off
        WM_CAPTURECHANGED => {
            if let Some(d) = TABDRAG.take() {
                send_tab_leave(d.target);
                hide_tip(h);
                InvalidateRect(h, ptr::null(), 0);
            }
            return 0;
        }
        WM_RBUTTONDOWN => return 0, // handled on the release; the painted chrome has no default menu
        WM_RBUTTONUP => {
            // unused toolbar space (not a button, a tab or the address pill): the current folder's own menu
            let l = layout_now();
            if y >= sc(40) && hit(&l, x, y) == NONE && !inside(&l.pill, x, y) {
                PostMessageW(GetParent(h), WM_UI, 23, 0);
            }
        }
        WM_COMMAND if (wp >> 16) == 0x0100 || (wp >> 16) == 0x0200 => {
            // edit got / lost focus: shown only while typing (the path parts otherwise), outline colour
            ShowWindow(lp as HWND, if (wp >> 16) == 0x0100 { SW_SHOW } else { SW_HIDE });
            if (wp >> 16) == 0x0200 {
                set_asking(false); // left without a search: the box is an address again
                SendMessageW(lp as HWND, 0x1501, 0, w("").as_ptr() as isize); // EM_SETCUEBANNER: no hint
            }
            InvalidateRect(h, ptr::null(), 0);
        }
        WM_CTLCOLOREDIT => {
            // the address box: white text on the pill's colour
            let dc = wp as HDC;
            SetTextColor(dc, pal().text);
            SetBkColor(dc, pill());
            if BRUSH.get() == 0 { BRUSH.set(CreateSolidBrush(pill()) as isize); }
            return BRUSH.get();
        }
        _ => return DefWindowProcW(h, m, wp, lp),
    }
    0
}

