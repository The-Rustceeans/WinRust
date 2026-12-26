//! A floating copy / move menu that appears beside the folder a dragged file is over.
//!
//! A folder means a folder item of any sheet, or the mapped folder of a folder-mirror sheet. The small topmost
//! window follows the pointer from folder to folder; pressing on one of its rows performs the shell copy/move
//! (undo-aware, with the shell's conflict prompt).

#![allow(unsafe_op_in_unsafe_fn)]

use super::*;
use std::cell::Cell;
use std::ptr::null_mut;
use windows::Win32::System::Ole::{DROPEFFECT, DROPEFFECT_COPY, DROPEFFECT_MOVE};
use windows_sys::Win32::Graphics::Gdi::{AC_SRC_ALPHA, AC_SRC_OVER, BITMAPINFO, BITMAPINFOHEADER, BLENDFUNCTION, CreateCompatibleDC, CreateDIBSection, DIB_RGB_COLORS, DeleteDC, DeleteObject, GetDC, GetMonitorInfoW, MonitorFromPoint, ReleaseDC, SelectObject, MONITORINFO, MONITOR_DEFAULTTONEAREST};

mod drop_choice_place;
pub(crate) use drop_choice_place::*;

/// The two ways a file drop into a folder can finish.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum DropAction { Copy, Move }

impl DropAction {
    pub(crate) fn effect(self) -> DROPEFFECT {
        match self { DropAction::Copy => DROPEFFECT_COPY, DropAction::Move => DROPEFFECT_MOVE }
    }
    pub(crate) fn allowed(self, allowed: u32) -> bool { allowed & self.effect().0 != 0 }
    pub(crate) fn label(self) -> &'static str {
        match self {
            DropAction::Copy => t!("Копировать", "Copy", ja: "コピー", pt: "Copiar", zh: "复制", es: "Copiar", de: "Kopieren", fr: "Copier", tr: "Kopyala", tw: "複製", ko: "복사", uk: "Копіювати", pl: "Kopiuj"),
            DropAction::Move => t!("Переместить", "Move", ja: "移動", pt: "Mover", zh: "移动", es: "Mover", de: "Verschieben", fr: "Déplacer", tr: "Taşı", tw: "移動", ko: "이동", uk: "Перемістити", pl: "Przenieś"),
        }
    }
}

/// The open drop-choice window belongs to one folder. `allowed` is the source effect mask captured at DragEnter;
/// `anchor` is the folder's cell in fence-client pixels and `pointer` is where it was entered (chooses the side).
#[derive(Clone)]
pub(crate) struct DropChoiceState {
    pub(crate) fence: usize,
    pub(crate) folder: PathBuf,
    pub(crate) allowed: u32,
    pub(crate) hot: Option<DropAction>,
    pub(crate) anchor: RECT,
    pub(crate) pointer: POINT,
}

static DROP_CHOICE: std::sync::Mutex<Option<DropChoiceState>> = std::sync::Mutex::new(None);

/// Opens (or re-targets) the menu for a folder if the drag source permits copy or move.
pub(crate) fn begin(fence: usize, folder: PathBuf, anchor: RECT, pointer: POINT, allowed: u32) -> bool {
    if allowed & (DROPEFFECT_COPY.0 | DROPEFFECT_MOVE.0) == 0 { return false; }
    let Ok(mut g) = DROP_CHOICE.lock() else { return false };
    *g = Some(DropChoiceState { fence, folder, allowed, hot: None, anchor, pointer });
    true
}

pub(crate) fn state(fence: usize) -> Option<DropChoiceState> {
    DROP_CHOICE.lock().ok()?.as_ref().filter(|s| s.fence == fence).cloned()
}

pub(crate) fn current() -> Option<DropChoiceState> { DROP_CHOICE.lock().ok()?.clone() }

pub(crate) fn set_hot(fence: usize, hot: Option<DropAction>) -> bool {
    let Ok(mut g) = DROP_CHOICE.lock() else { return false };
    let Some(s) = g.as_mut().filter(|s| s.fence == fence) else { return false };
    std::mem::replace(&mut s.hot, hot) != hot
}

pub(crate) fn close(fence: usize) -> bool {
    let cleared = if let Ok(mut g) = DROP_CHOICE.lock() {
        if g.as_ref().is_some_and(|s| s.fence == fence) { *g = None; true } else { false }
    } else { false };
    if cleared { hide_window(); }
    cleared
}

/// Closes any menu of a previous drop; returns the fence it belonged to.
pub(crate) fn close_all() -> Option<usize> {
    let old = DROP_CHOICE.lock().ok()?.take().map(|s| s.fence);
    if old.is_some() { hide_window(); }
    old
}

// ---------- geometry ----------

const MENU_W: i32 = 136; // DIP
const MENU_H: i32 = 84; // DIP: pad 4 + title 20 + gap 2 + two 26 rows with a 2 gap + pad 4
const MENU_PAD: i32 = 4;
const MENU_TITLE_H: i32 = 20;
const MENU_ROW_H: i32 = 26;
const MENU_GAP: i32 = 2;

pub(crate) fn menu_size() -> (i32, i32) { (sc(MENU_W), sc(MENU_H)) }

/// The copy and move rows inside the menu, in menu-client pixels.
pub(crate) fn choice_rects(w: i32, h: i32) -> [(DropAction, RECT); 2] {
    let pad = sc(MENU_PAD);
    let gap = sc(MENU_GAP);
    let row = sc(MENU_ROW_H);
    let top = pad + sc(MENU_TITLE_H) + gap;
    let copy = RECT { left: pad, top, right: w - pad, bottom: top + row };
    let mover = RECT { left: pad, top: copy.bottom + gap, right: w - pad, bottom: copy.bottom + gap + row };
    let _ = h;
    [(DropAction::Copy, copy), (DropAction::Move, mover)]
}

pub(crate) fn choice_hit(w: i32, h: i32, pt: POINT) -> Option<DropAction> {
    choice_rects(w, h).into_iter().find_map(|(a, r)| (pt.x >= r.left && pt.x < r.right && pt.y >= r.top && pt.y < r.bottom).then_some(a))
}

/// The folder a drop at `pt` goes into, with the item-cell rectangle to put the menu beside: a folder item under the
/// pointer, or a mirror sheet's mapped folder (then anchored at the pointer). For an ordinary items sheet only a
/// folder item is a target; a file, a gap or the title is not.
pub(crate) fn folder_for_drop(sheet: &Sheet, w: i32, h: i32, pt: POINT, is_dir: impl Fn(&Path) -> bool) -> Option<(PathBuf, RECT)> {
    if pt.x < 0 || pt.y < 0 || pt.x >= w || pt.y >= h { return None; }
    if let Some(k) = item_at(pt, sheet, w, sheet.items.len()) {
        let path = item_path(sheet, &sheet.items[k]);
        if is_dir(&path) {
            return Some((path, anchor_for_item(k, w, sheet)));
        }
    }
    sheet.dir().filter(|_| pt.y >= title_h()).cloned().map(|dir| (dir, RECT { left: pt.x, top: pt.y, right: pt.x + 1, bottom: pt.y + 1 }))
}

/// The paths a drop can act on: never a folder into itself or one of its descendants; a move also skips what is
/// already in the destination (a copy there makes a conflict, which the shell asks about).
pub(crate) fn operable_paths(paths: &[PathBuf], to: &Path, copy: bool) -> Vec<PathBuf> {
    paths.iter().filter(|p| !to.starts_with(p) && (copy || p.parent() != Some(to))).cloned().collect()
}

// ---------- the floating window ----------

thread_local! { static CHOICE_WINDOW: Cell<isize> = const { Cell::new(0) }; }
const DROP_RECHECK: usize = 0x51; // WM_TIMER: verify a DragLeave after the OLE message loop has caught up

fn window_hwnd() -> Option<HWND> {
    let h = CHOICE_WINDOW.with(|c| c.get());
    if h == 0 { return None; }
    let hw = h as HWND;
    (unsafe { IsWindow(hw) } != 0).then_some(hw)
}

/// True while the pointer is over the floating menu (used by the fence's DragLeave to hand the drag to it).
pub(crate) fn cursor_over_window() -> bool {
    let Some(h) = window_hwnd() else { return false };
    if unsafe { IsWindowVisible(h) } == 0 { return false; }
    let mut p = POINT { x: 0, y: 0 };
    let mut r = RECT { left: 0, top: 0, right: 0, bottom: 0 };
    unsafe { windows_sys::Win32::UI::WindowsAndMessaging::GetCursorPos(&mut p); GetWindowRect(h, &mut r); }
    p.x >= r.left && p.x < r.right && p.y >= r.top && p.y < r.bottom
}

/// Called from the fence's DragLeave: keep the state for one message-loop turn instead of hiding at once. The
/// menu's own DragEnter can still arrive from OLE after the fence's DragLeave; by then the cursor is in this window.
/// A real exit is re-checked by WM_TIMER and closes the session there.
pub(crate) fn defer_after_leave() -> bool {
    if current().is_none() { return false; }
    let Some(h) = window_hwnd() else { return false };
    unsafe { SetTimer(h, DROP_RECHECK, 300, None); }
    true
}

pub(crate) fn invalidate_window() { if let Some(h) = window_hwnd() { unsafe { InvalidateRect(h, ptr::null(), 0); } } }

pub(crate) fn choice_at_screen(screen: POINT) -> Option<DropAction> {
    let h = window_hwnd()?;
    let mut p = screen;
    unsafe { ScreenToClient(h, &mut p); }
    let (w, ht) = menu_size();
    choice_hit(w, ht, p)
}

// ---------- window creation and paint ----------

unsafe fn ensure_window(owner: HWND) -> Option<HWND> {
    if let Some(h) = window_hwnd() { return Some(h); }
    let inst = GetModuleHandleW(ptr::null());
    let class = w("RxFenceDropChoice");
    let wc = WNDCLASSW { lpfnWndProc: Some(choice_proc), hInstance: inst, hCursor: LoadCursorW(null_mut(), IDC_ARROW), lpszClassName: class.as_ptr(), ..std::mem::zeroed() };
    RegisterClassW(&wc);
    let h = CreateWindowExW(WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE, class.as_ptr(), ptr::null(), WS_POPUP, 0, 0, 1, 1, owner, ptr::null_mut(), inst, ptr::null());
    if h.is_null() { return None; }
    CHOICE_WINDOW.with(|c| c.set(h as isize));
    super::ole_drop::register_choice_drop(h);
    Some(h)
}

unsafe extern "system" fn choice_proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match m {
        WM_MOUSEACTIVATE => MA_NOACTIVATE as isize,
        WM_ERASEBKGND => 1,
        WM_TIMER if wp == DROP_RECHECK => { unsafe { KillTimer(h, DROP_RECHECK); } if !cursor_over_window() { close_all(); } 0 }
        WM_PAINT => {
            let mut ps: PAINTSTRUCT = std::mem::zeroed();
            let dc = BeginPaint(h, &mut ps);
            EndPaint(h, &ps);
            if !dc.is_null() { paint_window(h); }
            0
        }
        _ => DefWindowProcW(h, m, wp, lp),
    }
}

fn hide_window() { if let Some(h) = window_hwnd() { unsafe { KillTimer(h, DROP_RECHECK); ShowWindow(h, SW_HIDE); } } }

/// Converts the state's client anchor to the screen, picks a side next to it and shows/moves the menu.
pub(crate) fn show_window(fence: usize) {
    let Some(s) = state(fence) else { return };
    let (owner, view) = FENCES.lock().ok().and_then(|f| { let f = f.get(fence)?; Some((f.hwnd.get(), f.sheets.get(f.active)?.view)) }).unwrap_or((0, View::Icons));
    let owner = owner as HWND;
    if owner.is_null() { return; }
    let Some(hw) = (unsafe { ensure_window(owner) }) else { return };
    unsafe { KillTimer(hw, DROP_RECHECK); }
    let (mw, mh) = menu_size();
    let mut a = POINT { x: s.anchor.left, y: s.anchor.top };
    let mut b = POINT { x: s.anchor.right, y: s.anchor.bottom };
    let mut p = s.pointer;
    unsafe { ClientToScreen(owner, &mut a); ClientToScreen(owner, &mut b); ClientToScreen(owner, &mut p); }
    let anchor = RECT { left: a.x, top: a.y, right: b.x, bottom: b.y };
    let mut mi: MONITORINFO = unsafe { std::mem::zeroed() };
    mi.cbSize = size_of::<MONITORINFO>() as u32;
    let point = POINT { x: (anchor.left + anchor.right) / 2, y: (anchor.top + anchor.bottom) / 2 };
    let work = if unsafe { GetMonitorInfoW(MonitorFromPoint(point, MONITOR_DEFAULTTONEAREST), &mut mi) } != 0 { mi.rcWork } else { RECT { left: 0, top: 0, right: 1920, bottom: 1080 } };
    let (x, y) = place_menu(view, anchor, p, (mw, mh), work);
    unsafe {
        SetWindowPos(hw, HWND_TOPMOST, x, y, mw, mh, SWP_NOACTIVATE | SWP_SHOWWINDOW);
        InvalidateRect(hw, ptr::null(), 0);
    }
}

/// Paints the menu on a fresh surface and sends it to the layered window.
unsafe fn paint_window(h: HWND) {
    let Some(s) = current() else { return };
    let (w, ht) = menu_size();
    let c = colors();
    let mut surf = Surface::new(w, ht);
    surf.fill_round(RECT { left: 0, top: 0, right: w, bottom: ht }, desk_icons::argb(255, c.body), sc(10));
    let text_at = |surf: &mut Surface, s: &str, r: RECT, colorref: u32, left: bool| {
        let (tw, th) = ((r.right - r.left).max(1), (r.bottom - r.top).max(1));
        if let Some(sc_) = Scratch::new(tw + sc(2), th + sc(2)) {
            let tr = RECT { left: sc(1), top: sc(1), right: tw + sc(1), bottom: th + sc(1) };
            let native = draw_text_native(sc_.dc, s, tr, colorref, left);
            if !native {
                std::ptr::write_bytes(sc_.bits, 0, (sc_.w * sc_.h) as usize);
                draw_text_gp(sc_.dc, s, tr, colorref, left);
            }
            let px = sc_.pixels();
            drop(sc_);
            let (sx, sy) = (r.left - sc(1), r.top - sc(1));
            if native { surf.over_premultiplied(&px, tw + sc(2), th + sc(2), sx, sy); } else { surf.over(&px, tw + sc(2), th + sc(2), sx, sy); }
        }
    };
    let pad = sc(MENU_PAD);
    let title = RECT { left: pad, top: pad, right: w - pad, bottom: pad + sc(MENU_TITLE_H) };
    let name = s.folder.file_name().map(|n| n.to_string_lossy().into_owned()).filter(|n| !n.is_empty()).unwrap_or_else(|| s.folder.display().to_string());
    text_at(&mut surf, &format!("→ {name}"), title, c.text, false);
    for (a, r) in choice_rects(w, ht) {
        let enabled = a.allowed(s.allowed);
        let hot = enabled && s.hot == Some(a);
        let fill = if hot { c.accent } else if enabled { c.tab_active } else { c.tab };
        surf.fill_round(r, desk_icons::argb(255, fill), sc(6));
        let ink = if hot { 0xFFFFFF } else if enabled { c.text } else { c.dim };
        text_at(&mut surf, a.label(), r, ink, false);
    }
    surf.premultiply();
    let mut bmi: BITMAPINFO = std::mem::zeroed();
    bmi.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
    bmi.bmiHeader.biWidth = w;
    bmi.bmiHeader.biHeight = -ht;
    bmi.bmiHeader.biPlanes = 1;
    bmi.bmiHeader.biBitCount = 32;
    let mut bits: *mut std::ffi::c_void = ptr::null_mut();
    let bmp = CreateDIBSection(ptr::null_mut(), &bmi, DIB_RGB_COLORS, &mut bits, ptr::null_mut(), 0);
    if bmp.is_null() || bits.is_null() { return; }
    std::ptr::copy_nonoverlapping(surf.px.as_ptr(), bits as *mut u32, surf.px.len());
    let screen = GetDC(ptr::null_mut());
    let mdc = CreateCompatibleDC(screen);
    ReleaseDC(ptr::null_mut(), screen);
    let old_bmp = SelectObject(mdc, bmp);
    let size = SIZE { cx: w, cy: ht };
    let pt_src = POINT { x: 0, y: 0 };
    let mut rc: RECT = std::mem::zeroed();
    GetWindowRect(h, &mut rc);
    let mut pt_dst = POINT { x: rc.left, y: rc.top };
    let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8 };
    #[allow(clippy::unnecessary_mut_passed)]
    UpdateLayeredWindow(h, ptr::null_mut(), &mut pt_dst, &size, mdc, &pt_src, 0, &blend, ULW_ALPHA);
    SelectObject(mdc, old_bmp);
    DeleteDC(mdc);
    DeleteObject(bmp);
}
