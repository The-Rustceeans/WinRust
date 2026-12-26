//! Layout geometry and GDI painting for the app chooser window.
#![allow(unsafe_op_in_unsafe_fn)]
use super::{CH, Ch, HOT_LINK};
use crate::*;
use crate::openwith::icon_bitmap;
use crate::ui::{pal, sc};
use windows_sys::Win32::Graphics::Gdi::*;

pub(super) struct Lay { pub(super) pill: RECT, pub(super) list: RECT, pub(super) link: RECT, pub(super) row: i32 }

pub(super) fn lay(w: i32, h: i32) -> Lay {
    let m = sc(12);
    let pill = RECT { left: m, top: m, right: w - m, bottom: m + sc(34) };
    Lay { pill, list: RECT { left: sc(6), top: pill.bottom + sc(10), right: w - sc(6), bottom: h - sc(58) }, link: RECT { left: sc(6), top: h - sc(50), right: w - sc(6), bottom: h - sc(8) }, row: sc(40) }
}

pub(super) fn visible(l: &Lay) -> usize { ((l.list.bottom - l.list.top) / l.row).max(1) as usize }

pub(super) unsafe fn client(h: HWND) -> RECT {
    let mut r: RECT = std::mem::zeroed();
    GetClientRect(h, &mut r);
    r
}

pub(super) fn vis_of(h: HWND) -> usize { let r = unsafe { client(h) }; visible(&lay(r.right, r.bottom)) }

unsafe fn blit(dc: HDC, bmp: HBITMAP, slot: RECT) {
    let mut b: BITMAP = std::mem::zeroed();
    GetObjectW(bmp, size_of::<BITMAP>() as i32, &mut b as *mut _ as _);
    let src = CreateCompatibleDC(dc);
    let old = SelectObject(src, bmp);
    let (x, y) = ((slot.left + slot.right - b.bmWidth) / 2, (slot.top + slot.bottom - b.bmHeight) / 2);
    AlphaBlend(dc, x, y, b.bmWidth, b.bmHeight, src, 0, 0, b.bmWidth, b.bmHeight, BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8 });
    SelectObject(src, old);
    DeleteDC(src);
}

fn browse_label() -> &'static str { t!("Найти приложение на этом компьютере…", "Browse for an app on this PC…", ar: "استعراض بحثًا عن تطبيق على هذا الكمبيوتر…", ja: "この PC でアプリを探す…", pt: "Procurar um aplicativo neste PC…", zh: "在这台电脑上查找应用…", es: "Buscar una aplicación en este equipo…", de: "Auf diesem PC nach einer App suchen …", fr: "Rechercher une application sur ce PC…", tr: "Bu bilgisayarda uygulama ara…", tw: "在此電腦上尋找應用程式…", uk: "Знайти програму на цьому комп'ютері…", pl: "Wyszukaj aplikację na tym komputerze…") }

unsafe fn draw(dc: HDC, cr: RECT, c: &mut Ch) {
    let l = lay(cr.right, cr.bottom);
    ui::fill(dc, cr, pal().bg, 0);
    SetBkMode(dc, TRANSPARENT as i32);
    ui::fill(dc, l.pill, ui::pill(), sc(8));
    let old = SelectObject(dc, c.fonts.1 as _);
    ui::text(dc, "\u{E721}", RECT { left: l.pill.left + sc(8), right: l.pill.left + sc(32), ..l.pill }, pal().dim, DT_CENTER);
    SelectObject(dc, c.fonts.0 as _);
    let (vis, n) = (visible(&l), c.shown.len());
    if n == 0 {
        let msg = if c.loading { t!("Загрузка…", "Loading…", ar: "جارٍ التحميل…", ja: "読み込み中…", pt: "Carregando…", zh: "正在加载…", es: "Cargando…", de: "Wird geladen …", fr: "Chargement…", tr: "Yükleniyor…", tw: "載入中…", uk: "Завантаження…", pl: "Ładowanie…") } else { t!("Приложения не найдены", "No apps found", ar: "لم يتم العثور على تطبيقات", ja: "アプリが見つかりません", pt: "Nenhum aplicativo encontrado", zh: "未找到应用", es: "No se encontraron aplicaciones", de: "Keine Apps gefunden", fr: "Aucune application trouvée", tr: "Uygulama bulunamadı", tw: "找不到應用程式", uk: "Програми не знайдено", pl: "Nie znaleziono aplikacji") };
        ui::text(dc, msg, RECT { bottom: l.list.top + l.row * 2, ..l.list }, pal().dim, DT_CENTER);
    }
    IntersectClipRect(dc, l.list.left, l.list.top, l.list.right, l.list.bottom);
    for k in 0..vis.min(n.saturating_sub(c.top)) {
        let i = c.top + k;
        let app = &c.apps[c.shown[i]];
        let r = RECT { left: l.list.left, top: l.list.top + k as i32 * l.row, right: l.list.right - sc(10), bottom: l.list.top + (k as i32 + 1) * l.row };
        let shade = if i == c.sel { Some(pal().active) } else if c.hot == i as i32 { Some(pal().hover) } else { None };
        let box_ = RECT { left: r.left + sc(4), top: r.top + sc(2), right: r.right - sc(4), bottom: r.bottom - sc(2) };
        if let Some(s) = shade { ui::fill(dc, box_, s, sc(8)); }
        if i == c.sel { ui::fill(dc, RECT { left: box_.left, top: box_.top + sc(10), right: box_.left + sc(3), bottom: box_.bottom - sc(10) }, pal().accent, sc(3)); }
        let bmp = *c.icons.entry(app.name.clone()).or_insert_with(|| app.icon.as_ref().map_or(ptr::null_mut(), |(f, ix)| icon_bitmap(f, *ix)));
        let slot = RECT { left: r.left + sc(14), top: r.top, right: r.left + sc(40), bottom: r.bottom };
        if bmp.is_null() {
            SelectObject(dc, c.fonts.1 as _);
            ui::text(dc, "\u{E7AC}", slot, pal().dim, DT_CENTER);
            SelectObject(dc, c.fonts.0 as _);
        } else { blit(dc, bmp, slot); }
        ui::text(dc, &app.name, RECT { left: r.left + sc(50), right: r.right - sc(10), ..r }, pal().text, DT_LEFT);
    }
    SelectClipRgn(dc, ptr::null_mut());
    if n > vis {
        let (th, thumb) = (l.list.bottom - l.list.top, ((l.list.bottom - l.list.top) * vis as i32 / n as i32).max(sc(24)));
        let y = l.list.top + (th - thumb) * c.top as i32 / (n - vis) as i32;
        ui::fill(dc, RECT { left: l.list.right - sc(7), top: y, right: l.list.right - sc(3), bottom: y + thumb }, pal().dim, sc(4));
    }
    // "Browse…" under a thin line
    ui::fill(dc, RECT { left: l.link.left + sc(8), top: l.link.top - sc(5), right: l.link.right - sc(8), bottom: l.link.top - sc(4) }, pal().line, 0);
    if c.hot == HOT_LINK { ui::fill(dc, RECT { left: l.link.left + sc(4), top: l.link.top, right: l.link.right - sc(4), bottom: l.link.bottom }, pal().hover, sc(8)); }
    SelectObject(dc, c.fonts.1 as _);
    ui::text(dc, "\u{E838}", RECT { left: l.link.left + sc(14), right: l.link.left + sc(40), ..l.link }, pal().dim, DT_CENTER);
    SelectObject(dc, c.fonts.0 as _);
    ui::text(dc, browse_label(), RECT { left: l.link.left + sc(50), right: l.link.right - sc(10), ..l.link }, pal().text, DT_LEFT);
    SelectObject(dc, old);
}

pub(super) unsafe fn paint(h: HWND) {
    let mut ps: PAINTSTRUCT = std::mem::zeroed();
    let wdc = BeginPaint(h, &mut ps);
    let cr = client(h);
    let (dc, bmp) = (CreateCompatibleDC(wdc), CreateCompatibleBitmap(wdc, cr.right, cr.bottom));
    let old = SelectObject(dc, bmp);
    CH.with_borrow_mut(|c| if let Some(c) = c { draw(dc, cr, c); });
    BitBlt(wdc, 0, 0, cr.right, cr.bottom, dc, 0, 0, SRCCOPY);
    SelectObject(dc, old);
    DeleteObject(bmp);
    DeleteDC(dc);
    EndPaint(h, &ps);
}
