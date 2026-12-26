use super::actions::{
    apply_shortcut, pick_list, picked_row, record_key, reset_caret_blink, set_search_focus,
    show_row_menu, start_recording, stop_recording,
};
use crate::APP;
use crate::rows::*;
use crate::state::*;
use std::{mem::zeroed, ptr::null};
use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM},
    Graphics::Gdi::InvalidateRect,
    System::{DataExchange::{CloseClipboard, GetClipboardData, OpenClipboard}, Memory::{GlobalLock, GlobalSize, GlobalUnlock}},
    UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
};
use winrust_common::shortcuts as sc;

pub(super) unsafe fn on_lbutton_up(hwnd: HWND, lp: LPARAM) -> LRESULT {
            let (x, y) = ((lp & 0xFFFF) as i16 as i32, ((lp >> 16) & 0xFFFF) as i16 as i32);
            let mut rc: RECT = zeroed();
            GetClientRect(hwnd, &mut rc);
            let h = APP.with_borrow_mut(|a| {
                a.row = None;
                let s = a.dpi as f64 / 96.0;
                hit_test(a, (rc.right as f64 / s).round() as i32, (rc.bottom as f64 / s).round() as i32, (x as f64 / s).round() as i32, (y as f64 / s).round() as i32)
            });
            match h {
                Some(Hit::Search) => {
                    stop_recording();
                    APP.with_borrow_mut(|a| a.armed_reset = false);
                    set_search_focus(hwnd, true);
                }
                Some(Hit::RecWin) => {
                    set_search_focus(hwnd, false);
                    APP.with_borrow_mut(|a| a.rec_win = !a.rec_win);
                    InvalidateRect(hwnd, null(), 0);
                }
                Some(Hit::RecDisable) => {
                    set_search_focus(hwnd, false);
                    if let Some(act) = APP.with_borrow(|a| a.recording) {
                        stop_recording();
                        apply_shortcut(hwnd, act, sc::NONE);
                    }
                }
                Some(Hit::RecCancel) => {
                    set_search_focus(hwnd, false);
                    stop_recording();
                    InvalidateRect(hwnd, null(), 0);
                }
                Some(Hit::Row(act)) => start_recording(hwnd, act),
                Some(Hit::RowReset(act)) => {
                    set_search_focus(hwnd, false);
                    stop_recording();
                    apply_shortcut(hwnd, act, act.default());
                }
                Some(Hit::Nav(idx)) => {
                    set_search_focus(hwnd, false);
                    stop_recording();
                    open_page(hwnd, |_, _| idx);
                }
                Some(Hit::ShowAll) => {
                    set_search_focus(hwnd, false);
                    stop_recording();
                    APP.with_borrow_mut(|a| {
                        a.show_all = !a.show_all;
                        if let Some(tl) = a.nav {
                            if !a.show_all && !a.installed[tool_idx(tl)] {
                                a.nav = None;
                            }
                        }
                        a.scroll = 0;
                        a.armed_reset = false; // it was armed for the page shown before
                    });
                    InvalidateRect(hwnd, null(), 0);
                }
                Some(Hit::ResetScope) => {
                    set_search_focus(hwnd, false);
                    stop_recording();
                    let armed = APP.with_borrow_mut(|a| {
                        let was = a.armed_reset;
                        a.armed_reset = !was;
                        was
                    });
                    if armed {
                        let nav = APP.with_borrow(|a| a.nav);
                        let res = match nav {
                            Some(tl) => sc::reset_tool(tl),
                            None => sc::reset_all(),
                        };
                        let t = sc::snapshot();
                        APP.with_borrow_mut(|a| {
                            a.table = t;
                            a.status = Some(match res {
                                Ok(()) => (t!("Горячие клавиши сброшены", "Shortcuts reset to defaults", ar: "أُعيد تعيين الاختصارات إلى الافتراضيات", ja: "ショートカットを既定に戻しました", pt: "Atalhos restaurados para o padrão", zh: "已恢复默认快捷键", es: "Atajos restablecidos a los valores predeterminados", tw: "已將快速鍵重設為預設值", uk: "Гарячі клавіші скинуто", fr: "Raccourcis par défaut rétablis", de: "Tastenkürzel zurückgesetzt", tr: "Kısayollar varsayılana döndürüldü", it: "Scorciatoie reimpostate ai valori predefiniti").into(), false),
                                Err(e) => (e, true),
                            });
                        });
                    }
                    InvalidateRect(hwnd, null(), 0);
                }
                _ => {
                    set_search_focus(hwnd, false);
                    stop_recording();
                    APP.with_borrow_mut(|a| a.armed_reset = false);
                    InvalidateRect(hwnd, null(), 0);
                }
            }
            0
}

/// Opens the page `to` picks from the sidebar, given the open one and how many there are.
unsafe fn open_page(hwnd: HWND, to: impl FnOnce(usize, usize) -> usize) {
            APP.with_borrow_mut(|a| {
                let tools = sidebar_tools(&a.installed, a.show_all);
                let now = a.nav.and_then(|t| tools.iter().position(|&x| x == t)).map_or(0, |i| i + 1);
                a.nav = to(now, tools.len() + 1).checked_sub(1).and_then(|i| tools.get(i).copied());
                a.scroll = 0;
                a.armed_reset = false;
            });
            InvalidateRect(hwnd, null(), 0);
}

pub(super) unsafe fn on_rbutton_up(hwnd: HWND, lp: LPARAM) -> LRESULT {
            set_search_focus(hwnd, false);
            stop_recording();
            let (x, y) = ((lp & 0xFFFF) as i16 as i32, ((lp >> 16) & 0xFFFF) as i16 as i32);
            let mut rc: RECT = zeroed();
            GetClientRect(hwnd, &mut rc);
            let h = APP.with_borrow(|a| {
                let s = a.dpi as f64 / 96.0;
                hit_test(a, (rc.right as f64 / s).round() as i32, (rc.bottom as f64 / s).round() as i32, (x as f64 / s).round() as i32, (y as f64 / s).round() as i32)
            });
            if let Some(Hit::Row(act) | Hit::RowReset(act)) = h {
                show_row_menu(hwnd, act, x, y);
            }
            0
}

/// The menu key or Shift+F10: the menu of the picked row, under its name.
pub(super) unsafe fn on_menu_key(hwnd: HWND) -> LRESULT {
            if let Some(act) = picked_row() {
                pick_list(hwnd, |_| 0); // the wheel may have taken it out of view
                let at = APP.with_borrow(|a| row_top(a, act).map(|top| [SIDE_W + 38, top + 27].map(|v| v * a.dpi / 96)));
                if let Some([x, y]) = at {
                    show_row_menu(hwnd, act, x, y);
                }
            }
            0
}

pub(super) unsafe fn on_char(hwnd: HWND, wp: WPARAM) -> LRESULT {
            let changed = char::from_u32(wp as u32).is_some_and(|c| APP.with_borrow_mut(|a| type_char(a, c)));
            if changed {
                if !APP.with_borrow(|a| a.search_focused) {
                    APP.with_borrow_mut(|a| a.armed_reset = false); // as with a click on the field
                    set_search_focus(hwnd, true);
                }
                reset_caret_blink(hwnd);
                InvalidateRect(hwnd, null(), 0);
            }
            0
}

/// The line on the clipboard to search for; empty when there is no text.
unsafe fn clipboard_text(hwnd: HWND) -> String {
            const CF_UNICODETEXT: u32 = 13;
            if OpenClipboard(hwnd) == 0 {
                return String::new();
            }
            let mem = GetClipboardData(CF_UNICODETEXT);
            let at = GlobalLock(mem) as *const u16;
            let s = if at.is_null() {
                String::new()
            } else {
                first_line(std::slice::from_raw_parts(at, GlobalSize(mem) / 2))
            };
            GlobalUnlock(mem);
            CloseClipboard();
            s
}

pub(super) unsafe fn on_keydown(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
            if let Some(act) = APP.with_borrow(|a| a.recording) {
                if lp & (1 << 30) == 0 { // not the Enter that started it, still held
                    record_key(hwnd, act, wp as u32);
                }
                return 0;
            }
            if msg == WM_SYSKEYDOWN {
                return DefWindowProcW(hwnd, msg, wp, lp);
            }
            if wp as u32 == b'F' as u32 && sc::current_mods() == sc::MOD_CONTROL {
                set_search_focus(hwnd, true);
                return 0;
            }
            match wp as u16 {
                k @ (VK_TAB | VK_NEXT | VK_PRIOR) if sc::current_mods() & !sc::MOD_SHIFT == sc::MOD_CONTROL => {
                    let back = k == VK_PRIOR || (k == VK_TAB && sc::current_mods() & sc::MOD_SHIFT != 0);
                    open_page(hwnd, |now, n| next_page(now, n, back));
                    0
                }
                VK_ESCAPE => {
                    let (focused, had_query) = APP.with_borrow_mut(|a| {
                        let focused = a.search_focused;
                        let had = !a.query.is_empty();
                        if had {
                            a.query.clear();
                            a.scroll = 0;
                        }
                        (focused, had)
                    });
                    if focused {
                        if had_query {
                            reset_caret_blink(hwnd);
                            InvalidateRect(hwnd, null(), 0);
                        } else {
                            set_search_focus(hwnd, false);
                        }
                    } else if had_query {
                        InvalidateRect(hwnd, null(), 0);
                    } else {
                        DestroyWindow(hwnd);
                    }
                    0
                }
                VK_NEXT | VK_PRIOR | VK_UP | VK_DOWN | VK_HOME | VK_END => {
                    pick_list(hwnd, |page| match wp as u16 {
                        VK_UP => -1,
                        VK_DOWN => 1,
                        VK_PRIOR => -(page / ROW_H).max(1),
                        VK_NEXT => (page / ROW_H).max(1),
                        VK_HOME => i32::MIN,
                        _ => i32::MAX,
                    });
                    0
                }
                VK_V if sc::current_mods() == sc::MOD_CONTROL => {
                    clipboard_text(hwnd).chars().for_each(|c| _ = on_char(hwnd, c as usize));
                    0
                }
                VK_RETURN => {
                    if let Some(act) = picked_row() {
                        start_recording(hwnd, act);
                    }
                    0
                }
                _ => DefWindowProcW(hwnd, msg, wp, lp),
            }
}

pub(super) unsafe fn on_keyup(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
            if let Some(act) = APP.with_borrow(|a| a.recording) {
                if wp as u32 == VK_SNAPSHOT as u32 {
                    // Windows only delivers WM_KEYUP (not WM_KEYDOWN) for PrintScreen
                    record_key(hwnd, act, VK_SNAPSHOT as u32);
                } else {
                    APP.with_borrow_mut(|a| a.rec_mods = sc::current_mods());
                    InvalidateRect(hwnd, null(), 0);
                }
                return 0;
            }
            DefWindowProcW(hwnd, msg, wp, lp)
}

/// The first line with something in it of a text from the clipboard, which ends at its zero.
fn first_line(text: &[u16]) -> String {
    let end = text.iter().position(|&c| c == 0).unwrap_or(text.len());
    String::from_utf16_lossy(&text[..end]).lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or_default().to_string()
}

#[test]
fn a_pasted_text_gives_its_first_line() {
    let line = |s: &str| first_line(&s.encode_utf16().collect::<Vec<_>>());
    assert_eq!(line("\r\n  Close tab \r\nNew tab\0rest"), "Close tab");
    assert_eq!((line("Поиск"), line("\0Close"), line(" \r\n")), ("Поиск".into(), String::new(), String::new()));
}
