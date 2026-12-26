//! rust-explorer: the "Choose an app" window of "Open with…" (#667), a small modal list like Windows' own picker: a search field, every
//! app that can open the file (what Windows knows for its type, Store apps too, and the desktop programs of the Start menu) and, last,
//! "Browse for an app on this PC…" (the file dialog). Without Explorer as the shell Windows' picker does not work at all.
#![allow(unsafe_op_in_unsafe_fn)]
use super::*;
use super::ui::{pal, sc, ui_face};
use super::openwith::{App, enum_handlers, find_handler, run_exe, run_handler, run_other};
use std::{cell::RefCell, collections::HashMap, sync::{Arc, Mutex}};
use windows::Win32::{
    System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx},
    UI::Shell::{ASSOC_FILTER_NONE, ASSOC_FILTER_RECOMMENDED},
};
use windows_sys::Win32::{Graphics::Gdi::*, UI::Input::KeyboardAndMouse::{EnableWindow, TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent, VK_DOWN, VK_ESCAPE, VK_NEXT, VK_PRIOR, VK_RETURN, VK_UP}};

use crate::wm::{WM_APPS, WM_KEYSTEP};
const WM_MOUSELEAVE: u32 = 0x02A3; // not exported under the enabled features
const EN_CHANGE: usize = 0x0300;
pub(super) const HOT_LINK: i32 = -2; // the pointer is over "Browse…"

mod discovery;
mod view;
use discovery::{filter, merge, start_apps};
use view::{Lay, client, lay, paint, vis_of, visible};

// ---------- the window ----------

pub(super) enum Out { App(App), Browse }

pub(super) struct Ch {
    win: HWND,
    edit: HWND,
    apps: Vec<App>,
    shown: Vec<usize>, // indexes into apps: what the search leaves, in order
    q: String,
    sel: usize, // an index into shown
    top: usize, // the first row on screen, an index into shown
    hot: i32, // the row under the pointer (an index into shown), HOT_LINK, or -1
    tracking: bool,
    loading: bool,
    icons: HashMap<String, HBITMAP>, // by name, loaded when a row is first painted; null = none
    fonts: (isize, isize), // text, glyphs
    pill: isize, // the search field's brush
    inbox: Arc<Mutex<Option<Vec<App>>>>,
    out: Option<Out>,
    done: bool,
}

thread_local! { pub(super) static CH: RefCell<Option<Ch>> = const { RefCell::new(None) }; }


impl Ch {
    /// The selection stays on screen.
    fn reveal(&mut self, vis: usize) {
        self.sel = self.sel.min(self.shown.len().saturating_sub(1));
        if self.sel < self.top { self.top = self.sel; } else if self.sel >= self.top + vis { self.top = self.sel + 1 - vis; }
        self.top = self.top.min(self.shown.len().saturating_sub(vis));
    }

    /// The search text or the list changed. `keep`: the selected app stays selected (the list only grew), else the first one is.
    fn refilter(&mut self, vis: usize, keep: bool) {
        let was = if keep { self.shown.get(self.sel).map(|&i| self.apps[i].name.clone()) } else { None };
        self.shown = filter(&self.apps, &self.q);
        self.sel = was.and_then(|n| self.shown.iter().position(|&i| self.apps[i].name == n)).unwrap_or(0);
        if !keep { self.top = 0; }
        self.reveal(vis);
    }

    fn pick(&mut self, i: usize) {
        if let Some(&a) = self.shown.get(i) { self.out = Some(Out::App(self.apps[a].clone())); self.done = true; }
    }

    fn hit(&self, l: &Lay, x: i32, y: i32) -> i32 {
        let inside = |r: &RECT| x >= r.left && x < r.right && y >= r.top && y < r.bottom;
        if inside(&l.link) { return HOT_LINK; }
        if inside(&l.list) {
            let k = ((y - l.list.top) / l.row) as usize;
            if self.top + k < self.shown.len() && k < visible(l) { return (self.top + k) as i32; }
        }
        -1
    }
}

/// Up, Down, Page Up / Down move the selection; Enter takes the selected app; Esc closes.
unsafe fn key(h: HWND, vk: u16) {
    let vis = vis_of(h);
    CH.with_borrow_mut(|c| if let Some(c) = c {
        let last = c.shown.len().saturating_sub(1);
        match vk {
            VK_ESCAPE => c.done = true,
            VK_RETURN => c.pick(c.sel),
            VK_UP => c.sel = c.sel.saturating_sub(1),
            VK_DOWN => c.sel = (c.sel + 1).min(last),
            VK_PRIOR => c.sel = c.sel.saturating_sub(vis),
            VK_NEXT => c.sel = (c.sel + vis).min(last),
            _ => {}
        }
        c.reveal(vis);
    });
    InvalidateRect(h, ptr::null(), 0);
}

unsafe extern "system" fn proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match m {
        WM_PAINT => paint(h),
        WM_ERASEBKGND => return 1,
        WM_SETFOCUS => { if let Some(e) = CH.with_borrow(|c| c.as_ref().map(|c| c.edit)) { SetFocus(e); } }
        WM_CTLCOLOREDIT => {
            SetTextColor(wp as HDC, pal().text);
            SetBkColor(wp as HDC, ui::pill());
            return CH.with_borrow(|c| c.as_ref().map_or(0, |c| c.pill));
        }
        WM_COMMAND if wp >> 16 == EN_CHANGE => {
            let mut buf = [0u16; 256];
            let n = GetWindowTextW(lp as HWND, buf.as_mut_ptr(), 256).max(0) as usize;
            let (q, vis) = (String::from_utf16_lossy(&buf[..n]), vis_of(h));
            CH.with_borrow_mut(|c| if let Some(c) = c { c.q = q; c.refilter(vis, false); });
            InvalidateRect(h, ptr::null(), 0);
        }
        WM_APPS => {
            let vis = vis_of(h);
            CH.with_borrow_mut(|c| if let Some(c) = c {
                if let Some(all) = c.inbox.lock().ok().and_then(|mut g| g.take()) { c.apps = all; c.loading = false; c.refilter(vis, true); }
            });
            InvalidateRect(h, ptr::null(), 0);
        }
        WM_KEYSTEP => key(h, wp as u16),
        WM_KEYDOWN => key(h, wp as u16),
        WM_MOUSEMOVE => {
            let (x, y) = (lp as i16 as i32, (lp >> 16) as i16 as i32);
            let r = client(h);
            let track = CH.with_borrow_mut(|c| c.as_mut().is_some_and(|c| {
                let hot = c.hit(&lay(r.right, r.bottom), x, y);
                if hot != c.hot { c.hot = hot; InvalidateRect(h, ptr::null(), 0); }
                !std::mem::replace(&mut c.tracking, true)
            }));
            if track { TrackMouseEvent(&mut TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 }); }
        }
        WM_MOUSELEAVE => {
            CH.with_borrow_mut(|c| if let Some(c) = c { c.hot = -1; c.tracking = false; });
            InvalidateRect(h, ptr::null(), 0);
        }
        WM_LBUTTONDOWN => { if let Some(e) = CH.with_borrow(|c| c.as_ref().map(|c| c.edit)) { SetFocus(e); } }
        WM_LBUTTONUP => {
            let (x, y) = (lp as i16 as i32, (lp >> 16) as i16 as i32);
            let r = client(h);
            CH.with_borrow_mut(|c| if let Some(c) = c {
                match c.hit(&lay(r.right, r.bottom), x, y) {
                    HOT_LINK => { c.out = Some(Out::Browse); c.done = true; }
                    i if i >= 0 => c.pick(i as usize),
                    _ => {}
                }
            });
        }
        WM_MOUSEWHEEL => {
            thread_local!(static REST: std::cell::Cell<i32> = const { std::cell::Cell::new(0) });
            let (steps, rest) = wheel_steps(REST.get(), (wp >> 16) as i16 as i32 * 3); // three rows a notch
            REST.set(rest);
            let vis = vis_of(h);
            CH.with_borrow_mut(|c| if let Some(c) = c { c.top = (c.top as i32 - steps).clamp(0, c.shown.len().saturating_sub(vis) as i32) as usize; });
            InvalidateRect(h, ptr::null(), 0);
        }
        winrust_common::touch::WM_GESTURENOTIFY => {
            winrust_common::touch::allow_vertical_pan(h);
            return DefWindowProcW(h, m, wp, lp);
        }
        winrust_common::touch::WM_GESTURE => {
            if let Some(steps) = winrust_common::touch::vertical_pan_steps(h, lp, 32) {
                if steps != 0 {
                    let vis = vis_of(h);
                    CH.with_borrow_mut(|c| if let Some(c) = c { c.top = (c.top as i32 + steps).clamp(0, c.shown.len().saturating_sub(vis) as i32) as usize; });
                    InvalidateRect(h, ptr::null(), 0);
                }
                return 0;
            }
            return DefWindowProcW(h, m, wp, lp);
        }
        WM_CLOSE => CH.with_borrow_mut(|c| if let Some(c) = c { c.done = true; }),
        _ => return DefWindowProcW(h, m, wp, lp),
    }
    0
}

/// The search field: the keys that move the list go to the window; typing stays here.
unsafe extern "system" fn edit_proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM, _id: usize, _data: usize) -> LRESULT {
    match m {
        WM_KEYDOWN if matches!(wp as u16, VK_UP | VK_DOWN | VK_PRIOR | VK_NEXT | VK_RETURN | VK_ESCAPE) => { SendMessageW(GetParent(h), WM_KEYSTEP, wp, 0); return 0; }
        WM_CHAR if wp == 13 || wp == 27 => return 0, // no beep
        WM_CHAR if wp == winrust_common::edits::CTRL_BACKSPACE => { winrust_common::edits::delete_word(h); return 0; }
        WM_MOUSEWHEEL => { SendMessageW(GetParent(h), m, wp, lp); return 0; }
        _ => {}
    }
    DefSubclassProc(h, m, wp, lp)
}

/// Where a window of this size goes to be centred on `owner` (the desktop without one), kept on its monitor.
pub(super) unsafe fn centred(owner: HWND, w: i32, h: i32) -> (i32, i32) {
    let on = if owner.is_null() { GetDesktopWindow() } else { owner };
    let mut r: RECT = std::mem::zeroed();
    GetWindowRect(on, &mut r);
    let mut mi: MONITORINFO = std::mem::zeroed();
    mi.cbSize = size_of::<MONITORINFO>() as u32;
    if GetMonitorInfoW(MonitorFromWindow(on, MONITOR_DEFAULTTONEAREST), &mut mi) == 0 { return ((r.left + r.right - w) / 2, (r.top + r.bottom - h) / 2); }
    let a = mi.rcWork;
    (((r.left + r.right - w) / 2).clamp(a.left, (a.right - w).max(a.left)), ((r.top + r.bottom - h) / 2).clamp(a.top, (a.bottom - h).max(a.top)))
}

/// "Choose another app on this PC…": the window; what is picked in it runs after it closes. Modal: `h` is disabled meanwhile.
pub(super) unsafe fn choose(h: HWND, file: &Path) {
    let first: Vec<App> = merge(vec![enum_handlers(file, ASSOC_FILTER_RECOMMENDED).into_iter().map(|(a, _)| a).collect()]);
    let inbox = Arc::new(Mutex::new(None));
    let (inst, class) = (GetModuleHandleW(ptr::null()), w("RxChooseApp"));
    RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc), hInstance: inst, lpszClassName: class.as_ptr(), hCursor: LoadCursorW(0 as _, IDC_ARROW), ..std::mem::zeroed() });
    let owner = if desk() { ptr::null_mut() } else { GetAncestor(h, GA_ROOT) };
    let (ui_font, glyph_font) = (ui::font(14, 400, ui_face()), ui::font(16, 400, winrust_common::style::icon_face()));
    let pill = CreateSolidBrush(ui::pill()) as isize;
    let mut ch = Ch { win: ptr::null_mut(), edit: ptr::null_mut(), apps: first.clone(), shown: vec![], q: String::new(), sel: 0, top: 0, hot: -1, tracking: false, loading: true, icons: HashMap::new(), fonts: (ui_font, glyph_font), pill, inbox: inbox.clone(), out: None, done: false };
    ch.refilter(1, false);
    CH.set(Some(ch));
    let (style, ex) = (WS_POPUP | WS_CAPTION | WS_SYSMENU, WS_EX_DLGMODALFRAME);
    let mut r = RECT { left: 0, top: 0, right: sc(380), bottom: sc(520) };
    AdjustWindowRectEx(&mut r, style, 0, ex);
    let (ww, wh) = (r.right - r.left, r.bottom - r.top);
    let (x, y) = centred(owner, ww, wh);
    let title = w(t!("Выберите приложение", "Choose an app", ar: "اختيار تطبيق", ja: "アプリを選択", pt: "Escolha um aplicativo", zh: "选择应用", es: "Elige una aplicación", de: "App auswählen", fr: "Choisir une application", tr: "Bir uygulama seçin", tw: "選擇應用程式", uk: "Виберіть програму", pl: "Wybierz aplikację"));
    let win = CreateWindowExW(ex, class.as_ptr(), title.as_ptr(), style, x, y, ww, wh, owner, ptr::null_mut(), inst, ptr::null());
    if win.is_null() {
        CH.set(None);
        DeleteObject(pill as _);
        for f in [ui_font, glyph_font] { DeleteObject(f as _); }
        return;
    }
    let cr = client(win);
    let l = lay(cr.right, cr.bottom);
    let edit = CreateWindowExW(0, w("EDIT").as_ptr(), ptr::null(), WS_CHILD | WS_VISIBLE | ES_AUTOHSCROLL as u32, l.pill.left + sc(38), (l.pill.top + l.pill.bottom - sc(20)) / 2, l.pill.right - l.pill.left - sc(50), sc(20), win, 0 as _, inst, ptr::null());
    SendMessageW(edit, WM_SETFONT, ui_font as usize, 1);
    SendMessageW(edit, 0x1501, 1, w(t!("Поиск приложений", "Search apps", ar: "البحث في التطبيقات", ja: "アプリを検索", pt: "Pesquisar aplicativos", zh: "搜索应用", es: "Buscar aplicaciones", de: "Apps suchen", fr: "Rechercher des applications", tr: "Uygulama ara", tw: "搜尋應用程式", uk: "Пошук програм", pl: "Szukaj aplikacji")).as_ptr() as isize); // EM_SETCUEBANNER
    SetWindowSubclass(edit, Some(edit_proc), 1, 0);
    CH.with_borrow_mut(|c| if let Some(c) = c { c.win = win; c.edit = edit; });
    ui::dark_title(win);
    // the apps of the Start menu and everything Windows knows for the type take a moment: on a thread, the window is up at once
    let (id, file2) = (win as isize, file.to_path_buf());
    std::thread::spawn(move || {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let known: Vec<App> = enum_handlers(&file2, ASSOC_FILTER_NONE).into_iter().map(|(a, _)| a).collect();
        let all = merge(vec![first, known, start_apps()]);
        if let Ok(mut g) = inbox.lock() { *g = Some(all); }
        PostMessageW(id as HWND, WM_APPS, 0, 0);
    });
    if !owner.is_null() { EnableWindow(owner, 0); }
    ShowWindow(win, SW_SHOW);
    SetForegroundWindow(win);
    SetFocus(edit);
    let mut msg: MSG = std::mem::zeroed();
    while !CH.with_borrow(|c| c.as_ref().is_none_or(|c| c.done)) {
        let got = GetMessageW(&mut msg, ptr::null_mut(), 0, 0);
        if got <= 0 {
            if got == 0 { PostQuitMessage(msg.wParam as i32); } // not ours: the program is quitting
            break;
        }
        TranslateMessage(&msg);
        DispatchMessageW(&msg);
    }
    if !owner.is_null() { EnableWindow(owner, 1); } // before the window goes: or another program's window comes to the front
    DestroyWindow(win);
    if !owner.is_null() { SetForegroundWindow(owner); }
    let Some(done) = CH.take() else { return };
    for b in done.icons.into_values().filter(|b| !b.is_null()) { DeleteObject(b as _); }
    for f in [ui_font, glyph_font, pill] { DeleteObject(f as _); }
    match done.out {
        Some(Out::Browse) => run_other(h, file),
        Some(Out::App(a)) if a.program => run_exe(h, &a.exe, file),
        Some(Out::App(a)) => match find_handler(file, &a) {
            Some(handler) => if let Err(e) = run_handler(&handler, file) { warn(h, &e.message()); },
            None => super::openwith::cant_start(h, &a.name),
        },
        None => {}
    }
}
