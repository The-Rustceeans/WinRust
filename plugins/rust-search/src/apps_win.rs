//! App store window: lists approved projects from the store index, reusing the mod store's chrome
//! (title bar, close/min, accent, fonts, scroll, search). Minimal but functional: name, author,
//! category, "Reviewed" badge, Open (author page) / Remove, and a "Report an issue" footer link.
use super::*;
use winrust_common::store;
use winrust_common::{t, tf};
use windows_sys::Win32::UI::WindowsAndMessaging::{CreateWindowExW, WS_POPUP, WS_MINIMIZEBOX, WS_SYSMENU, WS_EX_APPWINDOW};

const AW: i32 = 760;
const AH: i32 = 560;
const TITLE_H: i32 = 44;
const SIDE: i32 = 24;
const GRID_TOP: i32 = 150;
const FOOT_H: i32 = 54;
const CARD_H: i32 = 132;
const GAP: i32 = 14;

const WM_APPS_DATA: u32 = WM_APP + 21;
const WM_APPS_INSTALL_DONE: u32 = WM_APP + 22;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Hit {
    Close,
    Min,
    Search,
    Card(usize),
    Button(usize),
    Report,
}

#[derive(Default)]
struct St {
    hwnd: isize,
    scale: f32,
    fonts: std::collections::HashMap<(i32, i32), isize>,
    list: Option<Option<Vec<store::IndexEntry>>>, // None: loading; Some(None): no connection
    filter: String,
    scroll: i32,
    hover: Option<Hit>,
    busy: bool,
    status: String,
}
thread_local!(static S: RefCell<St> = RefCell::new(St::default()));
fn ss<R>(f: impl FnOnce(&mut St) -> R) -> R { S.with(|s| f(&mut s.borrow_mut())) }

pub unsafe fn open(_main: HWND) {
    let old = ss(|s| s.hwnd) as HWND;
    if !old.is_null() && IsWindow(old) != 0 { ShowWindow(old, SW_RESTORE); winrust_common::fg::force(old); return; }
    static CLASS: std::sync::Once = std::sync::Once::new();
    let cls = wide("rs_apps");
    CLASS.call_once(|| {
        RegisterClassW(&WNDCLASSW { style: 0, lpfnWndProc: Some(proc_), cbClsExtra: 0, cbWndExtra: 0,
            hInstance: GetModuleHandleW(null()), hIcon: LoadIconW(null_mut(), IDI_APPLICATION),
            hCursor: LoadCursorW(null_mut(), IDC_ARROW), hbrBackground: null_mut(),
            lpszMenuName: null(), lpszClassName: cls.as_ptr() });
    });
    let sc = {
        let dc = GetDC(null_mut()); let dpi = GetDeviceCaps(dc, 88); ReleaseDC(null_mut(), dc);
        (dpi as f32 / 96.0).max(0.5)
    };
    let mut pt: POINT = zeroed();
    GetCursorPos(&mut pt);
    let mut mi: MONITORINFO = zeroed(); mi.cbSize = size_of::<MONITORINFO>() as u32;
    GetMonitorInfoW(MonitorFromPoint(pt, MONITOR_DEFAULTTOPRIMARY), &mut mi);
    let wa = mi.rcWork;
    let (w, h) = (((AW as f32 * sc) as i32).min(wa.right - wa.left), ((AH as f32 * sc) as i32).min(wa.bottom - wa.top));
    let title = wide(t!("Магазин приложений WinRust", "WinRust app store", ar: "متجر تطبيقات WinRust", ja: "WinRust アプリストア", pt: "Loja de apps da WinRust", zh: "WinRust 应用商店", cs: "Obchod s aplikacemi WinRust", es: "Tienda de apps de WinRust", de: "WinRust App-Store", fr: "Boutique d’applications WinRust", tr: "WinRust uygulama mağazası", tw: "WinRust 應用程式商店", ko: "WinRust 앱 스토어", uk: "Магазин застосунків WinRust", it: "Store delle app di WinRust"));
    let hw = CreateWindowExW(WS_EX_APPWINDOW, cls.as_ptr(), title.as_ptr(), WS_POPUP | WS_MINIMIZEBOX | WS_SYSMENU,
        wa.left + (wa.right - wa.left - w) / 2, wa.top + (wa.bottom - wa.top - h) / 2, w, h,
        null_mut(), null_mut(), GetModuleHandleW(null()), null());
    if hw.is_null() { return; }
    ss(|s| *s = St { hwnd: hw as isize, scale: sc, ..Default::default() });
    restyle(hw);
    ShowWindow(hw, SW_SHOW);
    winrust_common::fg::force(hw);
    load(hw);
}

unsafe fn restyle(h: HWND) {
    let round = if style().square() { 1i32 } else { 2i32 };
    let dark = !style().light() as i32;
    let border = rgb(c_border()) as i32;
    DwmSetWindowAttribute(h, 33, &round as *const _ as _, 4);
    DwmSetWindowAttribute(h, 20, &dark as *const _ as _, 4);
    DwmSetWindowAttribute(h, 34, &border as *const _ as _, 4);
    winrust_common::icons::apply(h, 1);
    // fonts are created on demand in draw_text and cached by (size, weight); a style change drops the cache
    for old in ss(|s| std::mem::take(&mut s.fonts)) { DeleteObject(old.1 as _); }
}

unsafe extern "system" fn proc_(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if m == winrust_common::style::msg() { restyle(h); InvalidateRect(h, null(), 0); return 0; }
    let pos = || ((lp & 0xffff) as i16 as i32, ((lp >> 16) & 0xffff) as i16 as i32);
    match m {
        WM_NCHITTEST => {
            let mut p = POINT { x: pos().0, y: pos().1 }; ScreenToClient(h, &mut p);
            let top = (p.y as f32) < TITLE_H as f32 * ss(|s| s.scale);
            if top && !matches!(hit_at(p.x, p.y), Some(Hit::Close | Hit::Min)) { HTCAPTION as isize } else { HTCLIENT as isize }
        }
        WM_MOUSEMOVE => {
            let hv = hit_at(pos().0, pos().1);
            if ss(|s| std::mem::replace(&mut s.hover, hv)) != hv { InvalidateRect(h, null(), 0); }
            0
        }
        WM_SETCURSOR if (lp & 0xffff) as u32 == HTCLIENT => {
            let hand = ss(|s| s.hover).is_some_and(|x| !matches!(x, Hit::Card(_)));
            SetCursor(LoadCursorW(null_mut(), if hand { IDC_HAND } else { IDC_ARROW }));
            1
        }
        WM_LBUTTONUP => { click(h, hit_at(pos().0, pos().1)); 0 }
        WM_MOUSEWHEEL => {
            let n = shown().len();
            let d = ((wp >> 16) & 0xffff) as i16 as i32;
            ss(|s| s.scroll = (s.scroll - d * 60 / 120).clamp(0, max_scroll(n)));
            InvalidateRect(h, null(), 0);
            0
        }
        winrust_common::touch::WM_GESTURENOTIFY => { winrust_common::touch::allow_vertical_pan(h); DefWindowProcW(h, m, wp, lp) }
        winrust_common::touch::WM_GESTURE => {
            let dpi = (ss(|s| s.scale) * 96.0).round() as u32;
            if let Some(dy) = winrust_common::touch::vertical_pan_logical(h, lp, dpi) {
                if dy != 0 {
                    let n = shown().len();
                    ss(|s| s.scroll = s.scroll.saturating_add(dy).clamp(0, max_scroll(n)));
                    InvalidateRect(h, null(), 0);
                }
                0
            } else { DefWindowProcW(h, m, wp, lp) }
        }
        WM_CHAR => {
            let c = wp as u32;
            let close = ss(|s| {
                match c {
                    27 if s.filter.is_empty() => return true,
                    27 => s.filter.clear(),
                    8 => { let _ = s.filter.pop(); }
                    c if c >= 32 && s.filter.chars().count() < 40 => s.filter.extend(char::from_u32(c)),
                    _ => {}
                }
                s.scroll = 0;
                false
            });
            // outside of `ss`: WM_DESTROY borrows the state too
            if close { DestroyWindow(h); } else { InvalidateRect(h, null(), 0); }
            0
        }
        WM_APPS_DATA => {
            let l = *Box::from_raw(lp as *mut Option<Vec<store::IndexEntry>>);
            ss(|s| s.list = Some(l));
            InvalidateRect(h, null(), 0);
            0
        }
        WM_APPS_INSTALL_DONE => {
            let msg = *Box::from_raw(lp as *mut String);
            ss(|s| { s.busy = false; s.status = msg; });
            InvalidateRect(h, null(), 0);
            0
        }
        WM_ERASEBKGND => 1,
        WM_PAINT => { paint(h); 0 }
        WM_DESTROY => { for f in ss(|s| std::mem::take(&mut s.fonts)) { DeleteObject(f.1 as _); } ss(|s| s.hwnd = 0); 0 }
        _ => DefWindowProcW(h, m, wp, lp),
    }
}

fn shown() -> Vec<usize> {
    ss(|s| {
        let Some(Some(l)) = &s.list else { return vec![] };
        let f = s.filter.trim().to_lowercase();
        (0..l.len()).filter(|&i| {
            let e = &l[i];
            f.is_empty() || e.name.to_lowercase().contains(&f) || e.author.to_lowercase().contains(&f) || e.category.to_lowercase().contains(&f)
        }).collect()
    })
}

fn card_rect(k: usize, scroll: i32) -> (i32, i32, i32, i32) {
    let cw = (AW - 2 * SIDE - GAP) / 2;
    let (col, row) = ((k % 2) as i32, (k / 2) as i32);
    let l = SIDE + col * (cw + GAP);
    let t = GRID_TOP + row * (CARD_H + GAP) - scroll;
    (l, t, l + cw, t + CARD_H)
}

fn max_scroll(n: usize) -> i32 {
    let rows = n.div_ceil(2) as i32;
    (rows * (CARD_H + GAP) - GAP + 8 - (AH - FOOT_H - GRID_TOP)).max(0)
}

fn button_rect(card: (i32, i32, i32, i32)) -> (i32, i32, i32, i32) {
    let b = card;
    (b.2 - 16 - 110, b.3 - 16 - 28, b.2 - 16, b.3 - 16)
}

fn hits() -> Vec<((i32, i32, i32, i32), Hit)> {
    let mut v = vec![
        ((AW - 92, 0, AW - 46, TITLE_H), Hit::Min),
        ((AW - 46, 0, AW, TITLE_H), Hit::Close),
        ((SIDE, 62, AW - SIDE, 102), Hit::Search),
    ];
    let scroll = ss(|s| s.scroll);
    let rows = shown();
    for k in 0..rows.len() {
        let r = card_rect(k, scroll);
        if r.3 < GRID_TOP || r.1 > AH - FOOT_H { continue; }
        v.push((r, Hit::Card(k)));
        v.push((button_rect(r), Hit::Button(k)));
    }
    v.push(((SIDE, AH - FOOT_H + 10, SIDE + 180, AH - 10), Hit::Report));
    v
}

fn hit_at(x: i32, y: i32) -> Option<Hit> {
    let s = ss(|s| s.scale);
    let (x, y) = ((x as f32 / s) as i32, (y as f32 / s) as i32);
    let in_grid = (GRID_TOP..AH - FOOT_H).contains(&y);
    hits().into_iter().rev().find(|((l, t, r, b), h)| x >= *l && x < *r && y >= *t && y < *b && (in_grid || !matches!(h, Hit::Card(_) | Hit::Button(_)))).map(|(_, h)| h)
}

unsafe fn load(h: HWND) {
    ss(|s| s.list = None);
    InvalidateRect(h, null(), 0);
    let hw = h as isize;
    std::thread::spawn(move || {
        let l = winrust_common::mods::store_apps_catalog();
        unsafe { PostMessageW(hw as HWND, WM_APPS_DATA, 0, Box::into_raw(Box::new(l)) as isize) };
    });
}

unsafe fn click(h: HWND, hit: Option<Hit>) {
    match hit {
        Some(Hit::Close) => { let _ = DestroyWindow(h); }
        Some(Hit::Min) => { let _ = ShowWindow(h, SW_MINIMIZE); }
        Some(Hit::Button(k)) => {
            let idxs = shown();
            let Some(&i) = idxs.get(k) else { return };
            let Some(e) = ss(|s| s.list.as_ref().and_then(|l| l.as_ref()).and_then(|l| l.get(i).cloned())) else { return };
            if ss(|s| s.busy) { return; }
            if store::is_installed(&e.name) {
                let _ = store::remove_project(&e.name);
                InvalidateRect(h, null(), 0);
            } else {
                ss(|s| { s.busy = true; s.status.clear(); });
                InvalidateRect(h, null(), 0);
                let hw = h as isize;
                let entry = e.clone();
                std::thread::spawn(move || {
                    let res = store::install_project(&entry);
                    unsafe {
                        let msg = match res {
                            Ok(_) => String::new(),
                            Err(err) => tf!("Не удалось установить: {err}", "Install failed: {err}", ar: "فشل التثبيت: {err}", ja: "インストールに失敗しました: {err}", pt: "Falha na instalação: {err}", zh: "安装失败：{err}", cs: "Instalace selhala: {err}", es: "Error de instalación: {err}", de: "Installation fehlgeschlagen: {err}", fr: "Échec de l’installation : {err}", tr: "Yükleme başarısız: {err}", tw: "安裝失敗：{err}", ko: "설치 실패: {err}", uk: "Не вдалося встановити: {err}", it: "Installazione non riuscita: {err}"),
                        };
                        PostMessageW(hw as HWND, WM_APPS_INSTALL_DONE, 0, Box::into_raw(Box::new(msg)) as isize);
                    }
                });
            }
        }
        Some(Hit::Report) => {
            let version = winrust_common::install::installed_version().unwrap_or_else(|| "unknown".to_string());
            let body = store::issue_tool_body("Bug", "", &version, winrust_common::windows_build(), None);
            let title = t!("Проблема из магазина приложений WinRust", "Issue from WinRust app store", ar: "مشكلة من متجر تطبيقات WinRust", ja: "WinRust アプリストアからの報告", pt: "Problema da loja de apps da WinRust", zh: "来自 WinRust 应用商店的问题", cs: "Problém z obchodu s aplikacemi WinRust", es: "Problema de la tienda de apps de WinRust", de: "Problem aus dem WinRust App-Store", fr: "Problème depuis la boutique d’applications WinRust", tr: "WinRust uygulama mağazasından sorun", tw: "來自 WinRust 應用程式商店的問題", ko: "WinRust 앱 스토어에서 보낸 문제", uk: "Проблема з магазину застосунків WinRust", it: "Segnalazione dallo store delle app di WinRust");
            let url = store::issue_url("HuhDept/WinRust", title, &body);
            let _ = store::open_in_browser(&url);
        }
        _ => {}
    }
}


#[path = "apps_win/paint.rs"]
mod paint;
use paint::paint;
