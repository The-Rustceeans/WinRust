use super::*;
use super::paint::paint;

pub unsafe fn open(main: HWND) {
    let old = ss(|s| s.hwnd) as HWND;
    if !old.is_null() && IsWindow(old) != 0 {
        ShowWindow(old, SW_RESTORE);
        winrust_common::fg::force(old);
        return load(old);
    }
    static CLASS: std::sync::Once = std::sync::Once::new();
    let cls = wide("rs_store");
    CLASS.call_once(|| {
        RegisterClassW(&WNDCLASSW {
            style: 0,
            lpfnWndProc: Some(proc_),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: GetModuleHandleW(null()),
            hIcon: LoadIconW(null_mut(), IDI_APPLICATION),
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            hbrBackground: null_mut(),
            lpszMenuName: null(),
            lpszClassName: cls.as_ptr(),
        });
    });
    let scale = st(|s| s.scale);
    let mut pt: POINT = zeroed();
    GetCursorPos(&mut pt);
    let mut mi: MONITORINFO = zeroed();
    mi.cbSize = size_of::<MONITORINFO>() as u32;
    GetMonitorInfoW(MonitorFromPoint(pt, MONITOR_DEFAULTTOPRIMARY), &mut mi);
    let wa = mi.rcWork;
    let (w, h) = (((SW as f32 * scale) as i32).min(wa.right - wa.left), ((SH as f32 * scale) as i32).min(wa.bottom - wa.top));
    let title = wide(t!("Магазин модов WinRust", "WinRust mod store", ar: "متجر إضافات WinRust", ja: "WinRust MOD ストア", pt: "Loja de mods da WinRust", zh: "WinRust 模组商店", es: "Tienda de mods de WinRust", de: "WinRust Mod-Store", fr: "Boutique de mods WinRust", tr: "WinRust mod mağazası", tw: "WinRust 模組商店", uk: "Магазин модів WinRust", it: "Store delle mod di WinRust"));
    let hw = CreateWindowExW(WS_EX_APPWINDOW, cls.as_ptr(), title.as_ptr(), WS_POPUP | WS_MINIMIZEBOX | WS_SYSMENU, wa.left + (wa.right - wa.left - w) / 2, wa.top + (wa.bottom - wa.top - h) / 2, w, h, null_mut(), null_mut(), GetModuleHandleW(null()), null());
    if hw.is_null() {
        return;
    }
    ss(|s| *s = Store { hwnd: hw as isize, main: main as isize, scale, ..Default::default() });
    restyle(hw);
    ShowWindow(hw, SW_SHOW);
    winrust_common::fg::force(hw);
    load(hw);
}

/// Called after a mod was installed or removed: the cards show the new state.
pub unsafe fn refresh() {
    ss(|s| s.busy = None);
    rescan();
    let h = ss(|s| s.hwnd) as HWND;
    if !h.is_null() {
        InvalidateRect(h, null(), 0);
    }
}

unsafe fn load(h: HWND) {
    ss(|s| (s.list, s.local) = (None, vec![]));
    InvalidateRect(h, null(), 0);
    let hw = h as isize;
    std::thread::spawn(move || {
        let l = store_catalog();
        unsafe { PostMessageW(hw as HWND, WM_STORE_DATA, 0, Box::into_raw(Box::new(l)) as isize) };
    });
}

unsafe fn restyle(h: HWND) {
    let scale = ss(|s| s.scale);
    let font = |px: i32, weight: i32, face: &str| CreateFontW(-((px as f32 * scale).round() as i32), 0, 0, 0, weight, 0, 0, 0, DEFAULT_CHARSET as _, 0, 0, CLEARTYPE_QUALITY as _, 0, wide(face).as_ptr()) as isize;
    let (face, icons) = (ui_face(), winrust_common::style::icon_face());
    let fonts = vec![font(30, 700, face), font(17, 600, face), font(13, 400, face), font(12, 400, face), font(24, 400, icons), font(13, 400, icons), font(13, 600, face)];
    for f in ss(|s| std::mem::replace(&mut s.fonts, fonts)) {
        DeleteObject(f as _);
    }
    let (round, dark, border) = (if style().square() { 1i32 } else { 2i32 }, !style().light() as i32, rgb(c_border()) as i32);
    DwmSetWindowAttribute(h, 33, &round as *const _ as _, 4);
    DwmSetWindowAttribute(h, 20, &dark as *const _ as _, 4);
    DwmSetWindowAttribute(h, 34, &border as *const _ as _, 4);
    winrust_common::icons::apply(h, 1);
}

unsafe extern "system" fn proc_(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if m == winrust_common::style::msg() {
        winrust_common::style::reload(); // style or language switched: whichever window gets it first must not paint stale
        restyle(h);
        InvalidateRect(h, null(), 0);
        return 0;
    }
    let pos = || ((lp & 0xffff) as i16 as i32, ((lp >> 16) & 0xffff) as i16 as i32);
    match m {
        WM_NCHITTEST => {
            let mut p = POINT { x: pos().0, y: pos().1 };
            ScreenToClient(h, &mut p);
            let top = (p.y as f32) < TITLE_H as f32 * ss(|s| s.scale);
            if top && !matches!(hit_at(p.x, p.y), Some(Hit::Close | Hit::Min)) { HTCAPTION as isize } else { HTCLIENT as isize }
        }
        WM_MOUSEMOVE => {
            let hv = hit_at(pos().0, pos().1);
            if ss(|s| std::mem::replace(&mut s.hover, hv)) != hv {
                InvalidateRect(h, null(), 0);
            }
            0
        }
        WM_SETCURSOR if (lp & 0xffff) as u32 == HTCLIENT => {
            let hand = ss(|s| s.hover).is_some_and(|x| !matches!(x, Hit::Card(_) | Hit::Search));
            SetCursor(LoadCursorW(null_mut(), if hand { IDC_HAND } else { IDC_ARROW }));
            1
        }
        WM_LBUTTONUP => {
            click(h, hit_at(pos().0, pos().1));
            0
        }
        WM_MOUSEWHEEL => {
            let n = shown().len();
            let d = ((wp >> 16) & 0xffff) as i16 as i32;
            ss(|s| s.scroll = (s.scroll - d * 70 / 120).clamp(0, max_scroll(n)));
            InvalidateRect(h, null(), 0);
            0
        }
        winrust_common::touch::WM_GESTURENOTIFY => {
            winrust_common::touch::allow_vertical_pan(h);
            DefWindowProcW(h, m, wp, lp)
        }
        winrust_common::touch::WM_GESTURE => {
            let dpi = (ss(|s| s.scale) * 96.0).round() as u32;
            if let Some(dy) = winrust_common::touch::vertical_pan_logical(h, lp, dpi) {
                if dy != 0 {
                    let n = shown().len();
                    ss(|s| s.scroll = s.scroll.saturating_add(dy).clamp(0, max_scroll(n)));
                    InvalidateRect(h, null(), 0);
                }
                0
            } else {
                DefWindowProcW(h, m, wp, lp)
            }
        }
        WM_CHAR => {
            let c = wp as u32;
            let close = ss(|s| {
                match c {
                    27 if s.filter.is_empty() => return true,
                    27 => s.filter.clear(),
                    8 => _ = s.filter.pop(),
                    c if c >= 32 && s.filter.chars().count() < 40 => s.filter.extend(char::from_u32(c)),
                    _ => {}
                }
                s.scroll = 0;
                false
            });
            if close {
                DestroyWindow(h);
            } else {
                InvalidateRect(h, null(), 0);
            }
            0
        }
        WM_STORE_DATA => {
            let l = *Box::from_raw(lp as *mut Option<Vec<(Entry, bool)>>);
            ss(|s| s.list = Some(l));
            rescan();
            InvalidateRect(h, null(), 0);
            0
        }
        WM_ERASEBKGND => 1,
        WM_PAINT => {
            paint(h);
            0
        }
        WM_DESTROY => {
            for f in ss(|s| std::mem::take(&mut s.fonts)) {
                DeleteObject(f as _);
            }
            ss(|s| s.hwnd = 0); // the launcher keeps running: no PostQuitMessage here
            0
        }
        _ => DefWindowProcW(h, m, wp, lp),
    }
}

unsafe fn click(h: HWND, hit: Option<Hit>) {
    let main = ss(|s| s.main) as HWND;
    match hit {
        Some(Hit::Close) => _ = DestroyWindow(h),
        Some(Hit::Min) => _ = ShowWindow(h, SW_MINIMIZE),
        Some(Hit::Tab(i)) => ss(|s| (s.tab, s.scroll) = (i, 0)),
        Some(Hit::Button(k)) => {
            let Some(Row::Mod(i)) = shown().get(k).copied() else { return };
            let Some((e, ok)) = ss(|s| s.list.as_ref().and_then(|l| l.as_ref()).and_then(|l| l.get(i).cloned())) else { return };
            if ss(|s| s.busy.is_some()) {
                return;
            }
            let v = if ok { "v" } else { "u" };
            if mods::installed(&e.file) {
                quick_act(main, &format!("moddel:{v}:{}", e.file));
            } else {
                ss(|s| s.busy = Some(e.file.clone()));
                quick_act(main, &format!("modadd:{v}:{}", e.file)); // download on a thread → mod_got → refresh()
            }
        }
        Some(Hit::Logs(k)) => {
            if let Some(c) = shown().get(k).copied().and_then(tools_of) {
                edit(&c.log_file(), "");
            }
        }
        Some(Hit::Settings(k)) => {
            if let Some(c) = shown().get(k).copied().and_then(tools_of) {
                edit(&c.settings_file(), "");
            }
        }
        Some(Hit::NewMod) => new_mod(),
        Some(Hit::Folder) => quick_act(main, "mods"),
        Some(Hit::Howto) => _ = ShellExecuteW(null_mut(), wide("open").as_ptr(), wide(mods::HOWTO).as_ptr(), null(), null(), SW_SHOWNORMAL),
        Some(Hit::Issue) => {
            let version = winrust_common::install::installed_version().unwrap_or_else(|| "unknown".to_string());
            let body = winrust_common::store::issue_tool_body("Bug", "", &version, winrust_common::windows_build(), None);
            let title = t!("Проблема из магазина модов WinRust", "Issue from WinRust store", ar: "مشكلة من متجر WinRust", ja: "WinRust MOD ストアからの報告", pt: "Problema da loja de mods da WinRust", zh: "来自 WinRust 模组商店的问题", cs: "Problém z obchodu s mody WinRust", es: "Problema de la tienda de mods de WinRust", de: "Problem aus dem WinRust Mod-Store", fr: "Problème depuis la boutique de mods WinRust", tr: "WinRust mod mağazasından sorun", tw: "來自 WinRust 模組商店的問題", ko: "WinRust 모드 스토어에서 보낸 문제", uk: "Проблема з магазину модів WinRust", it: "Segnalazione dallo store di WinRust");
            let url = winrust_common::store::issue_url("HuhDept/WinRust", title, &body);
            let _ = winrust_common::store::open_in_browser(&url);
        }
        _ => return,
    }
    InvalidateRect(h, null(), 0);
}

