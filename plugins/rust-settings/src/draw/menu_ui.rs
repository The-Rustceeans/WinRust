//! Drawing of the Right-click menu rows: the handler row, its expanded detail lines, the file row's folder button,
//! and the command rows shared with the other pages.

use super::cache::program_icon;
use super::*;

/// The label, subtitle and expand arrow of a right-click menu handler; its switch is drawn by the caller.
pub(crate) fn menu_row(ink: &mut Ink, e: &menu::Entry, r: RECT, inner: RECT, t: &Theme, p: &dyn Fn(i32) -> i32) {
    let open = menu::is_open(&e.clsid);
    let lr = RECT { right: inner.right - p(78), ..inner };
    row_label(ink, &e.name, Some(&e.subtitle), r, lr, t.fg, t.dim, p);
    let arrow = RECT { left: inner.right - p(74), right: inner.right - p(50), ..inner };
    ink.icon(13.0, if open { "\u{E70D}" } else { "\u{E76C}" }, arrow, if open { t.accent } else { t.dim }, DT_CENTER);
}

/// One indented, compact detail line under an expanded handler: a muted label on the left, its value on the right;
/// the file line gets the folder button that shows the module in Explorer.
pub(crate) unsafe fn paint_detail(ink: &mut Ink, mem: HDC, a: &App, t: &Theme, d: &menu::Detail, r: RECT, inner: RECT, p: &dyn Fn(i32) -> i32) {
    let inner = RECT { left: inner.left + p(DETAIL_INDENT), ..inner };
    let font = a.fonts[0];
    match d {
        menu::Detail::Info(label, value) => {
            let lw = unsafe { text_width(mem, font, label) }.min(((inner.right - inner.left) / 2).max(0));
            ink.body(13.0, label, RECT { right: inner.left + lw, ..inner }, t.dim, DT_LEFT);
            ink.body(13.0, value, RECT { left: inner.left + lw + p(12), ..inner }, t.fg, DT_RIGHT);
        }
        menu::Detail::File { label, path } => {
            let right = inner.right - p(34) - p(10);
            let lw = unsafe { text_width(mem, font, label) }.min(((right - inner.left) / 2).max(0));
            ink.body(13.0, label, RECT { right: inner.left + lw, ..inner }, t.dim, DT_LEFT);
            ink.body(13.0, path, RECT { left: inner.left + lw + p(12), right, ..inner }, t.fg, DT_RIGHT);
            unsafe { folder_button(ink, mem, r, inner.right, t, a.dpi) };
        }
    }
}

/// The folder button at the right end of the file row: shows the file selected in Explorer.
pub(crate) unsafe fn folder_button(ink: &mut Ink, mem: HDC, r: RECT, right: i32, t: &Theme, dpi: i32) {
    let p = |v: i32| (v as f64 * (dpi as f64 / 96.0)) as i32;
    let (btn, bh) = (p(34), p(26));
    let top = (r.top + r.bottom - bh) / 2;
    let br = RECT { left: right - btn, top, right, bottom: top + bh };
    unsafe { glass::with_canvas(mem, |g| glass::field(g, br, t, if t.square { 0 } else { p(8) }, 0.0)); }
    ink.icon(13.0, "\u{E8B7}", br, t.fg, DT_CENTER);
}

/// A `Row::Item`: label (with an optional hint) on the left, the dim or accent value on the right, and either the
/// arrow of a clickable row, a check for a default, or the folder button of a reveal row.
pub(crate) unsafe fn paint_item(mem: HDC, ink: &mut Ink, a: &App, t: &Theme, r: RECT, inner: RECT, hint: Option<&str>, label: &str, value: &str, cmd: &Cmd, p: &dyn Fn(i32) -> i32) {
    let mut inner = inner;
    if let Cmd::Uninstall(_, src) = cmd {
        // the program's icon on the left, as in Windows' list
        let sz = p(24);
        let ic = unsafe { program_icon(src, sz) };
        unsafe { DrawIconEx(mem, inner.left, (inner.top + inner.bottom - sz) / 2, ic, sz, sz, 0, null_mut(), DI_NORMAL); }
        inner.left += sz + p(12);
    }
    let armed = a.armed.as_deref() == Some(label);
    let value = if armed { t!("Нажмите ещё раз", "Click again", ar: "انقر مرة أخرى", ja: "もう一度クリック", pt: "Clique de novo", zh: "再次点击", es: "Haz clic de nuevo", de: "Erneut klicken", fr: "Cliquez à nouveau", tr: "Tekrar tıkla", tw: "再按一下", uk: "Натисніть ще раз", it: "Fai di nuovo clic").to_string() } else { value.to_string() };
    let reveal = matches!(cmd, Cmd::Reveal(_));
    let btn = p(34);
    let avail = (inner.right - inner.left - if reveal { btn + p(26) } else { p(38) }).max(0);
    let vw = unsafe { text_width(mem, a.fonts[0], &value) }.min(avail / 2);
    let lw = unsafe { text_width(mem, a.fonts[0], label) }.min((avail - vw).max(avail / 2));
    let lr = RECT { right: if hint.is_some() { (inner.right - if reveal { btn + p(16) } else { p(28) } - vw).max(inner.left + lw) } else { inner.left + lw }, ..inner };
    row_label(ink, label, hint, r, lr, if armed { winrust_common::style::BAD } else { t.fg }, t.dim, p);
    let default = match cmd { Cmd::DefaultApps(_, done) => Some(*done), _ => None };
    let color = if armed { winrust_common::style::BAD } else if default == Some(true) { sidebar::good(t) } else if default == Some(false) || matches!(cmd, Cmd::Portal) || matches!(cmd, Cmd::Vpn(v) if v.on) || value == t!("Подключено", "Connected", ar: "متصل", ja: "接続済み", pt: "Conectado", zh: "已连接", es: "Conectado", de: "Verbunden", fr: "Connecté", tr: "Bağlı", tw: "已連線", uk: "Підключено", it: "Connesso") { t.accent } else { t.dim };
    let value_right = inner.right - if reveal { btn + p(12) } else { p(22) };
    ink.body(14.5, &value, RECT { left: inner.left + lw + p(16), right: value_right, ..inner }, color, DT_RIGHT);
    if reveal {
        unsafe { folder_button(ink, mem, r, inner.right, t, a.dpi) };
    } else {
        // a finished default shows a check; a row that still needs setup keeps the arrow
        let (glyph, icon_ink) = match default {
            Some(true) => ("\u{E73E}", color),
            Some(false) => ("\u{E76C}", color),
            None => ("\u{E76C}", t.dim),
        };
        ink.icon(13.0, glyph, inner, icon_ink, DT_RIGHT);
    }
}
