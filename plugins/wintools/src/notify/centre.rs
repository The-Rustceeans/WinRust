use super::history::{Entry, entries, history, now, open_target, yesterday};
use crate::{
    anim,
    draw::{self, Font},
    gui::*,
};
use std::cell::{Cell, RefCell};
use std::ptr::null;
use windows_sys::Win32::Graphics::Gdi::*;
use winrust_common::{quiet, style::pal, t};

pub(super) const HEAD: i32 = 116;
pub(super) const LIST_ID: usize = 1;

thread_local! {
    pub(super) static LIST: Cell<isize> = const { Cell::new(0) };
    pub(super) static ENTRIES: RefCell<Vec<Entry>> = const { RefCell::new(Vec::new()) };
    pub(super) static HOT: Cell<u8> = const { Cell::new(0) }; // 1 the switch, 2 clear
    pub(super) static KNOB: Cell<f32> = const { Cell::new(0.0) }; // 0 off .. 1 on, moving towards quiet::on()
}

/// (switch with its label, the switch itself, clear button).
pub(super) fn controls(h: HWND) -> (RECT, RECT, RECT) {
    let (cx, _) = client(h);
    // a row under the title: the switch on the left, clearing on the right
    let (top, bottom) = (px(68), px(100));
    let clear = RECT { left: cx - px(20) - px(118), top, right: cx - px(20), bottom };
    let pill = RECT { left: px(24) + px(122), top: top + px(6), right: px(24) + px(162), bottom: bottom - px(6) };
    let area = RECT { left: px(16), top, right: pill.right + px(4), bottom };
    (area, pill, clear)
}

pub(super) fn paint_centre(h: HWND, dc: HDC, r: RECT) {
    let p = pal();
    let (area, pill, clear) = controls(h);
    draw::fill(dc, &r, p.bg);
    let title = Font::new("Segoe UI", 18, 600);
    let ui = Font::new("Segoe UI", 10, 400);
    draw::text(dc, t!("Уведомления", "Notifications", ar: "الإشعارات", tw: "通知", uk: "Сповіщення", es: "Notificaciones", fr: "Notifications", de: "Benachrichtigungen", tr: "Bildirimler", pl: "Powiadomienia"), RECT { left: px(24), top: px(14), right: r.right - px(24), bottom: px(62) }, p.text, &title, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS);
    draw::text(dc, t!("Не беспокоить", "Do not disturb", ar: "عدم الإزعاج", tw: "勿擾模式", uk: "Не турбувати", es: "No molestar", fr: "Ne pas déranger", de: "Nicht stören", tr: "Rahatsız etmeyin", pl: "Nie przeszkadzać"), RECT { left: px(24), right: pill.left - px(10), ..area }, p.text, &ui, DT_LEFT | DT_VCENTER | DT_SINGLELINE);
    let k = KNOB.get();
    let mix = anim::mix;
    let tall = pill.bottom - pill.top;
    draw::round(dc, &pill, tall, mix(p.bg, p.accent, k), Some(mix(p.dim, p.accent, k)));
    let d = tall - px(8) + if HOT.get() == 1 { px(2) } else { 0 };
    let kx = pill.left + px(4) + (((pill.right - pill.left) - px(8) - d) as f32 * k) as i32;
    let ky = (pill.top + pill.bottom - d) / 2;
    draw::round(dc, &RECT { left: kx, top: ky, right: kx + d, bottom: ky + d }, d, mix(p.dim, draw::on(p.accent), k), None);
    if HOT.get() == 2 {
        draw::round(dc, &clear, px(12), p.hover, None);
    }
    draw::text(dc, t!("Очистить всё", "Clear all", ar: "مسح الكل", tw: "全部清除", uk: "Очистити все", es: "Borrar todo", fr: "Tout effacer", de: "Alle löschen", tr: "Tümünü temizle", pl: "Wyczyść wszystko"), clear, p.text, &ui, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
    if ENTRIES.with_borrow(Vec::is_empty) {
        let mid = (px(HEAD) + r.bottom) / 2;
        draw::glyph(dc, "\u{EA8F}", RECT { top: mid - px(90), bottom: mid - px(20), ..r }, mix(p.dim, p.bg, 0.3), 32);
        draw::text(dc, t!("Уведомлений нет", "No notifications", ar: "لا توجد إشعارات", tw: "沒有通知", uk: "Сповіщень немає", es: "Sin notificaciones", fr: "Aucune notification", de: "Keine Benachrichtigungen", tr: "Bildirim yok", pl: "Brak powiadomień"), RECT { top: mid - px(10), bottom: mid + px(18), ..r }, p.text, &Font::new("Segoe UI", 13, 600), DT_CENTER | DT_VCENTER | DT_SINGLELINE);
        let sub = t!("Здесь появятся уведомления WinRust", "WinRust notifications will appear here", ar: "ستظهر إشعارات WinRust هنا", tw: "WinRust 通知將會顯示在這裡", uk: "Тут з'являться сповіщення WinRust", es: "Las notificaciones de WinRust aparecerán aquí", fr: "Les notifications de WinRust s’afficheront ici", de: "WinRust-Benachrichtigungen erscheinen hier", tr: "WinRust bildirimleri burada görünecek", pl: "Powiadomienia WinRust pojawią się tutaj");
        draw::text(dc, sub, RECT { top: mid + px(20), bottom: mid + px(44), ..r }, p.dim, &ui, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
    }
}

pub(super) fn draw_entry(d: &DRAWITEMSTRUCT) {
    let Some(e) = ENTRIES.with_borrow(|v| v.get(d.itemID as usize).cloned()) else { return };
    let selected = d.itemState & ODS_SELECTED != 0;
    draw::buffered(d.hDC, d.rcItem, |dc, r| {
        let p = pal();
        draw::fill(dc, &r, p.bg);
        match e {
            Entry::Day(s) => draw::text(dc, &s, RECT { left: r.left + px(6), top: r.top + px(12), ..r }, p.dim, &Font::new("Segoe UI", 10, 600), DT_LEFT | DT_VCENTER | DT_SINGLELINE),
            Entry::Note { time, title, text, open } => {
                let card = RECT { top: r.top + px(4), bottom: r.bottom - px(4), right: r.right - px(4), ..r };
                draw::round(dc, &card, px(16), draw::card(), Some(if selected { p.accent } else { p.line }));
                draw::icon(dc, card.left + px(16), card.top + px(16), px(32));
                let small = Font::new("Segoe UI", 9, 400);
                let tw = draw::width(dc, &time, &small);
                let row = RECT { top: card.top + px(12), bottom: card.top + px(36), ..card };
                draw::text(dc, &time, RECT { left: card.right - px(16) - tw, right: card.right - px(16), ..row }, p.dim, &small, DT_RIGHT | DT_VCENTER | DT_SINGLELINE);
                let x = card.left + px(62);
                let head = RECT { left: x, right: card.right - px(28) - tw, ..row };
                draw::text(dc, &title, head, p.text, &Font::new("Segoe UI", 10, 600), DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS);
                let right = if open.is_empty() { card.right - px(16) } else { card.right - px(42) };
                let body = RECT { left: x, top: card.top + px(38), right, bottom: card.bottom - px(10) };
                draw::text(dc, &text, body, anim::mix(p.text, p.bg, 0.3), &Font::new("Segoe UI", 10, 400), DT_LEFT | DT_WORDBREAK | DT_EDITCONTROL | DT_END_ELLIPSIS);
                if !open.is_empty() {
                    // double click opens it
                    draw::glyph(dc, "\u{E8A7}", RECT { left: card.right - px(38), top: card.bottom - px(34), right: card.right - px(12), bottom: card.bottom - px(10) }, p.dim, 9);
                }
            }
        }
    });
}

pub(super) fn load(h: HWND) {
    let all = history().and_then(|p| std::fs::read_to_string(p).ok()).unwrap_or_default();
    let today = now()[..10].to_string();
    let list = LIST.get() as HWND;
    // the window came to the front and nothing is new: the list stays under the pointer as it is
    thread_local!(static SHOWN: std::cell::RefCell<Option<(isize, String, String)>> = const { std::cell::RefCell::new(None) });
    let shown = Some((list as isize, today.clone(), all.clone()));
    if SHOWN.replace(shown.clone()) == shown {
        return;
    }
    let top = send(list, LB_GETTOPINDEX, 0, 0);
    ENTRIES.set(entries(&all, &today, &yesterday()));
    send(list, WM_SETREDRAW, 0, 0);
    send(list, LB_RESETCONTENT, 0, 0);
    for _ in 0..ENTRIES.with_borrow(Vec::len) {
        send(list, LB_ADDSTRING, 0, 0);
    }
    send(list, LB_SETTOPINDEX, top as usize, 0);
    send(list, WM_SETREDRAW, 1, 0);
    unsafe {
        ShowWindow(list, if ENTRIES.with_borrow(Vec::is_empty) { SW_HIDE } else { SW_SHOW });
        InvalidateRect(list, null(), 1);
        InvalidateRect(h, null(), 0);
    }
}

pub(super) fn toggle_quiet(h: HWND) {
    quiet::set(!quiet::on());
    unsafe { SetTimer(h, 3, 15, None) };
}

pub(super) fn knob_step(h: HWND) {
    let target = if quiet::on() { 1.0 } else { 0.0 };
    // by elapsed time: the whole way in 160 ms (a first frame counts as 15)
    thread_local!(static LAST: std::cell::Cell<Option<std::time::Instant>> = const { std::cell::Cell::new(None) });
    let ms = LAST.replace(Some(std::time::Instant::now())).map_or(15.0, |t| t.elapsed().as_secs_f32() * 1000.0);
    let step = if anim::enabled() { (if ms > 50.0 { 15.0 } else { ms }) / 160.0 } else { 1.0 };
    let k = KNOB.get();
    let k = if target > k { (k + step).min(target) } else { (k - step).max(target) };
    KNOB.set(k);
    let (area, ..) = controls(h);
    unsafe {
        InvalidateRect(h, &area, 0);
        if k == target {
            KillTimer(h, 3);
        } else {
            winrust_common::frames::next(h, 3);
        }
    }
}

pub(super) unsafe extern "system" fn centre_proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_CREATE => {
            let style = WS_VSCROLL | (LBS_OWNERDRAWVARIABLE | LBS_NOINTEGRALHEIGHT | LBS_NOTIFY) as u32;
            LIST.set(ctl(h, "LISTBOX", "", style, 0, LIST_ID) as isize);
            KNOB.set(if quiet::on() { 1.0 } else { 0.0 });
            load(h);
        }
        WM_SIZE => {
            let (cx, cy) = client(h);
            place(LIST.get() as HWND, px(16), px(HEAD), cx - px(24), cy - px(HEAD) - px(12));
            unsafe { InvalidateRect(h, null(), 0) };
        }
        WM_PAINT => draw::paint(h, |dc, r| paint_centre(h, dc, r)),
        WM_MEASUREITEM => {
            let m = unsafe { &mut *(lp as *mut MEASUREITEMSTRUCT) };
            let day = ENTRIES.with_borrow(|e| matches!(e.get(m.itemID as usize), Some(Entry::Day(_))));
            m.itemHeight = px(if day { 38 } else { 96 }) as u32;
            return 1;
        }
        WM_DRAWITEM => {
            draw_entry(unsafe { &*(lp as *const DRAWITEMSTRUCT) });
            return 1;
        }
        WM_ACTIVATE if wp & 0xffff != 0 => load(h),
        WM_TIMER if wp == 3 => knob_step(h),
        WM_MOUSEMOVE => {
            let at = draw::point(lp);
            let (area, _, clear) = controls(h);
            let hot = if draw::inside(&area, at) { 1 } else if draw::inside(&clear, at) { 2 } else { 0 };
            if hot != 0 {
                draw::hand();
            }
            if hot != HOT.get() {
                HOT.set(hot);
                draw::track_leave(h);
                unsafe { InvalidateRect(h, null(), 0) };
            }
        }
        WM_MOUSELEAVE => {
            HOT.set(0);
            unsafe { InvalidateRect(h, null(), 0) };
        }
        WM_LBUTTONUP => match HOT.get() {
            1 => toggle_quiet(h),
            2 if !ENTRIES.with_borrow(Vec::is_empty) && confirm(h, t!("Удалить все уведомления?", "Delete all notifications?", ar: "حذف كل الإشعارات؟", tw: "要刪除所有通知嗎？", uk: "Видалити всі сповіщення?", es: "¿Eliminar todas las notificaciones?", fr: "Supprimer toutes les notifications ?", de: "Alle Benachrichtigungen löschen?", tr: "Tüm bildirimler silinsin mi?", pl: "Usunąć wszystkie powiadomienia?")) => {
                if let Some(p) = history() {
                    let _ = std::fs::remove_file(p);
                }
                load(h);
            }
            _ => {}
        },
        WM_COMMAND if wp & 0xffff == LIST_ID && (wp >> 16) as u32 == LBN_DBLCLK => {
            let i = send(LIST.get() as HWND, LB_GETCURSEL, 0, 0);
            let open = ENTRIES.with_borrow(|e| match e.get(i.max(0) as usize) {
                Some(Entry::Note { open, .. }) if !open.is_empty() => Some(open.clone()),
                _ => None,
            });
            if let Some(o) = open {
                open_target(h, &o);
            }
        }
        WM_DESTROY => unsafe { PostQuitMessage(0) },
        _ => return unsafe { DefWindowProcW(h, msg, wp, lp) },
    }
    0
}

