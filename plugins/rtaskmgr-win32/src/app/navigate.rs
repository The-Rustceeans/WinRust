//! The keyboard around the list: Tab, the menu key, Left / Right on groups, the search box, and what brings the keys here at all.
use winapi::shared::windef::HWND;
use winrust_common::shortcuts::{MOD_CONTROL, MOD_SHIFT};
use super::*;

/// The window's answer to WM_GETDLGCODE. nwg's message loop treats every window as a dialog and keeps the arrows, Tab, Enter
/// and Esc for itself unless the window asks for them.
pub const LIST_KEYS: isize = DLGC_WANTALLKEYS;
/// The same for the input boxes, together with what an edit control answers itself.
pub const EDIT_KEYS: isize = DLGC_WANTALLKEYS | DLGC_WANTARROWS | DLGC_WANTCHARS | DLGC_HASSETSEL;

/// What Left or Right does on a row.
#[derive(PartialEq, Debug)]
pub(super) enum Side {
    Toggle,
    Go(usize),
    Stay,
}

/// As in a tree: Right opens a group, then steps into it; Left closes it, and on a process inside goes up to its group.
pub(super) fn side_key(rows: &[Row], cur: usize, right: bool) -> Side {
    let r = &rows[cur];
    match (right, r.expandable && r.expanded) {
        (true, true) if rows.get(cur + 1).is_some_and(|n| n.depth > r.depth) => Side::Go(cur + 1),
        (true, false) if r.expandable => Side::Toggle,
        (false, true) => Side::Toggle,
        (false, false) => rows[..cur].iter().rposition(|p| !p.header && p.depth < r.depth).map_or(Side::Stay, Side::Go),
        _ => Side::Stay,
    }
}

/// The page after (or before) `p` in the side bar, round and round.
pub(super) fn next_page(p: Page, back: bool) -> Page {
    let n = NAV.len();
    let i = NAV.iter().position(|x| x.0 == p).unwrap_or(0);
    NAV[(i + if back { n - 1 } else { 1 }) % n].0
}

impl App {
    /// Selects row `t` and scrolls it into view.
    pub(super) fn select_row(&self, t: usize) {
        let mut ui = self.ui.borrow_mut();
        let Some(key) = ui.rows.get(t).map(|r| r.key.clone()) else { return };
        ui.sel = Some(key);
        // держим выбранную строку в видимой области
        if let Some(h) = ui.lay.as_ref().map(|l| l.rows_area.h() as f64) {
            let rh = (ROW_H * self.scale).round();
            let (top, bot) = (t as f64 * rh, (t as f64 + 1.0) * rh);
            if top < ui.scroll {
                ui.scroll = top;
            } else if bot > ui.scroll + h {
                ui.scroll = bot - h;
            }
        }
    }

    /// Selects the first of these processes on the Details page, in the middle of the list.
    pub(super) fn go_details(&self, pids: &[u32]) {
        let area = self.ui.borrow().lay.as_ref().map_or(0.0, |l| l.rows_area.h() as f64);
        let Some(pid) = pids.iter().copied().find(|&p| p != 0) else { return };
        self.go_page(Page::Details);
        let Some(t) = self.ui.borrow().rows.iter().position(|r| r.pids == [pid]) else { return };
        self.select_row(t);
        self.ui.borrow_mut().scroll = t as f64 * (ROW_H * self.scale).round() - area / 2.0; // the next painting keeps it within the list
    }

    /// Keys that mean the same on every page. True: done with.
    pub(super) fn window_key(&self, vk: u32, mods: u32) -> bool {
        if self.ui.borrow().run {
            // the focus came back to the window (Alt+Tab): the list behind the "Run new task" box must not get the keys
            if vk as i32 == VK_ESCAPE { self.close_run_dialog() } else { self.run_input.set_focus() }
            return true;
        }
        if vk as i32 != VK_TAB {
            return false;
        }
        if mods & !MOD_SHIFT == MOD_CONTROL {
            let page = next_page(self.ui.borrow().page, mods & MOD_SHIFT != 0);
            self.go_page(page);
            self.invalidate();
        } else if mods & !MOD_SHIFT == 0 && self.ui.borrow().page_has_search() {
            self.search.set_focus();
        }
        true
    }

    /// A key in the search box. True: not for the box itself.
    pub fn on_search_key(&self, hwnd: HWND, vk: u32) -> bool {
        let mods = winrust_common::shortcuts::current_mods();
        let to_list = || unsafe { SetFocus(hwnd) };
        match vk as i32 {
            VK_TAB if mods & MOD_CONTROL != 0 => {
                to_list(); // the next page may have no search box
                self.window_key(vk, mods);
            }
            VK_TAB => { to_list(); }
            VK_ESCAPE if !self.search.text().is_empty() => {
                self.search.set_text("");
                self.on_search_changed();
            }
            VK_ESCAPE => { to_list(); }
            VK_RETURN | VK_DOWN => {
                to_list();
                let first = {
                    let ui = self.ui.borrow();
                    (ui.sel.is_none() && !ui.rows.is_empty()).then(|| skip_header(&ui.rows, 0, true))
                };
                if let Some(t) = first {
                    self.select_row(t);
                }
                self.invalidate();
            }
            VK_F1..=VK_F24 => self.on_key(hwnd, vk, false), // F5 refreshes from here too
            _ => return false,
        }
        true
    }

    /// The menu key or Shift+F10: the menu of the selected row, or of the graph.
    pub fn on_menu_key(&self, hwnd: HWND) {
        let (perf, row) = {
            let ui = self.ui.borrow();
            if ui.run {
                return;
            }
            (ui.page == Page::Performance, ui.sel.as_ref().and_then(|k| ui.rows.iter().position(|r| &r.key == k)))
        };
        if let Some(i) = row {
            self.select_row(i); // scrolled away: the menu must open next to its row
        }
        let at = {
            let ui = self.ui.borrow();
            let Some(lay) = &ui.lay else { return };
            let below = |i: usize| lay.rows_area.t + ((i + 1) as f64 * (ROW_H * self.scale).round() - ui.scroll) as i32;
            if perf { Some((lay.perf_main.l, lay.perf_main.t)) } else { row.map(|i| (lay.rows_area.l + (40.0 * self.scale) as i32, below(i))) }
        };
        self.invalidate();
        if let Some((x, y)) = at {
            self.popup(hwnd, &if perf { self.perf_menu(true) } else { self.row_menu() }, x, y);
        }
    }

    /// Shows a menu at a point of the window and does what was chosen.
    pub(super) fn popup(&self, hwnd: HWND, items: &[MI], x: i32, y: i32) {
        let (px, py) = self.to_screen(hwnd, x, y);
        if let Some(a) = self.show_menu(hwnd, items, px, py) {
            self.do_act(a);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{cell::Cell, ptr::{null, null_mut}};

    fn row(depth: u8, expandable: bool, expanded: bool) -> Row {
        Row { depth, expandable, expanded, ..Default::default() }
    }

    #[test]
    fn left_and_right_walk_the_groups() {
        // heading, an open group with two processes, a closed group, a single process
        let rows = [Row { header: true, ..Default::default() }, row(0, true, true), row(1, false, false), row(1, false, false), row(0, true, false), row(0, false, false)];
        let right: Vec<Side> = (1..6).map(|i| side_key(&rows, i, true)).collect();
        assert_eq!(right, [Side::Go(2), Side::Stay, Side::Stay, Side::Toggle, Side::Stay]);
        let left: Vec<Side> = (1..6).map(|i| side_key(&rows, i, false)).collect();
        assert_eq!(left, [Side::Toggle, Side::Go(1), Side::Go(1), Side::Stay, Side::Stay]);
    }

    #[test]
    fn ctrl_tab_goes_round_all_pages() {
        let mut p = Page::Processes;
        for n in NAV.iter().cycle().skip(1).take(NAV.len()) {
            assert_eq!(next_page(p, false), n.0);
            assert_eq!(next_page(n.0, true), p);
            p = n.0;
        }
        assert_eq!(p, Page::Processes);
    }

    thread_local! { static ASKED: Cell<isize> = const { Cell::new(0) }; static GOT: Cell<usize> = const { Cell::new(0) }; }

    unsafe extern "system" fn record(h: HWND, m: u32, w: usize, l: isize) -> isize {
        match m {
            WM_GETDLGCODE => ASKED.get(),
            WM_KEYDOWN => { GOT.set(w); 0 }
            _ => unsafe { DefWindowProcW(h, m, w, l) },
        }
    }

    /// The step of nwg's message loop, on a message-only window (never shown, never active) with an edit control in it.
    #[test]
    fn the_message_loop_lets_the_list_have_its_keys() {
        unsafe {
            let class = wide("rtaskmgr-test-keys");
            let mut wc: WNDCLASSW = std::mem::zeroed();
            wc.lpfnWndProc = Some(record);
            wc.lpszClassName = class.as_ptr();
            assert_ne!(RegisterClassW(&wc), 0);
            let win = CreateWindowExW(0, class.as_ptr(), null(), 0, 0, 0, 300, 200, HWND_MESSAGE, null_mut(), null_mut(), null_mut());
            CreateWindowExW(0, wide("EDIT").as_ptr(), null(), WS_CHILD | WS_VISIBLE | WS_TABSTOP, 0, 0, 100, 20, win, null_mut(), null_mut(), null_mut());
            let arrives = |vk: i32| {
                GOT.set(0);
                let mut m: MSG = std::mem::zeroed();
                (m.hwnd, m.message, m.wParam, m.lParam) = (win, WM_KEYDOWN, vk as usize, 1);
                if IsDialogMessageW(win, &mut m) == 0 {
                    DispatchMessageW(&m);
                }
                GOT.get() == vk as usize
            };
            let keys = [VK_UP, VK_DOWN, VK_LEFT, VK_RIGHT, VK_ESCAPE, VK_TAB, VK_RETURN];
            assert!(!keys.iter().any(|&k| arrives(k)), "without an answer the loop keeps them");
            ASKED.set(LIST_KEYS);
            for k in keys.into_iter().chain([VK_HOME, VK_END, VK_PRIOR, VK_NEXT, VK_DELETE, VK_F5]) {
                assert!(arrives(k), "key {k:#x}");
            }
            DestroyWindow(win);
        }
    }
}
