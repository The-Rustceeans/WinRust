//! WinRust menu drawing on top of native, keyboard-accessible popup menus. Desktop item menus reuse it
//! without replacing Shell command IDs or taking over extension-owned items and submenus.
#![allow(unsafe_op_in_unsafe_fn)]
use crate::ui::pal;
use std::{cell::{Cell, RefCell}, path::PathBuf, ptr};
use windows_sys::Win32::{Foundation::*, Graphics::Gdi::*, UI::{Controls::*, WindowsAndMessaging::*}};

pub(crate) mod assets;
mod chrome; // custom frame padding and rounded-region trim

mod draw;
pub use draw::{invalidate, message};
#[repr(C)]
struct Entry {
    msaa_sig: u32, // MSAAMENUINFO: signature, length, text
    msaa_len: u32,
    msaa_text: *const u16,
    label: Vec<u16>,
    glyph: &'static str,
    checked: bool,
    shell: bool,
    default: bool,
    bitmap: HBITMAP,
    icon: Option<assets::Icon>,
    width: Option<i32>,
    checkmarks: [HBITMAP; 2], // unchecked, checked: borrowed from the Shell menu
    sep: bool,
    sub: bool,
    off: bool, // greyed out: shown, but nothing to do now
}

thread_local! {
    static ITEMS: RefCell<Vec<Box<Entry>>> = const { RefCell::new(Vec::new()) }; // alive until the menu is destroyed
    static SHELL_ROOT: Cell<HMENU> = const { Cell::new(ptr::null_mut()) };
    static POPUP_SCALE: Cell<Option<f32>> = const { Cell::new(None) };
}

fn sc(v: i32) -> i32 { (v as f32 * POPUP_SCALE.get().unwrap_or_else(crate::ui::scale)).round() as i32 }

pub(super) fn popup_dpi() -> u32 {
    (POPUP_SCALE.get().unwrap_or_else(crate::ui::scale) * 96.0).round().max(96.0) as u32
}

pub(super) fn metrics() -> winrust_common::style::MenuMetrics {
    winrust_common::style::menu_metrics(popup_dpi())
}

// TrackPopupMenu pumps unrelated window messages too: change only the popup's metrics.
fn with_popup_scale<T>(scale: Option<f32>, track: impl FnOnce() -> T) -> T {
    let previous = POPUP_SCALE.replace(scale);
    let result = track();
    POPUP_SCALE.set(previous);
    result
}

unsafe fn insert(m: HMENU, id: usize, label: &str, glyph: &'static str, checked: bool, sep: bool, sub: HMENU) {
    insert_as(m, id, label, glyph, checked, sep, sub, false);
}

#[allow(clippy::too_many_arguments)]
unsafe fn insert_as(m: HMENU, id: usize, label: &str, glyph: &'static str, checked: bool, sep: bool, sub: HMENU, off: bool) {
    let label: Vec<u16> = label.encode_utf16().chain([0]).collect();
    let mut e = Box::new(Entry { msaa_sig: 0xAA0D_F00D, msaa_len: label.len() as u32 - 1, msaa_text: ptr::null(), label, glyph, checked, shell: false, default: false, bitmap: ptr::null_mut(), icon: None, width: None, checkmarks: [ptr::null_mut(); 2], sep, sub: !sub.is_null(), off });
    e.msaa_text = e.label.as_ptr();
    let mut mi: MENUITEMINFOW = std::mem::zeroed();
    mi.cbSize = size_of::<MENUITEMINFOW>() as u32;
    mi.fMask = MIIM_FTYPE | MIIM_ID | MIIM_DATA | MIIM_STATE | if sub.is_null() { 0 } else { MIIM_SUBMENU };
    // Menu extensions such as Nilesoft Shell can redraw rows without calling our WM_DRAWITEM.
    // Expose the same label through the native menu API so those rows still have text.
    if !sep {
        mi.fMask |= MIIM_STRING;
        mi.dwTypeData = e.msaa_text.cast_mut();
        mi.cch = e.msaa_len;
    }
    mi.fType = MFT_OWNERDRAW | if sep { MFT_SEPARATOR } else { 0 };
    mi.fState = if checked { MFS_CHECKED } else { 0 } | if off { MFS_DISABLED } else { 0 };
    mi.wID = id as u32;
    mi.hSubMenu = sub;
    mi.dwItemData = &*e as *const Entry as usize;
    InsertMenuItemW(m, GetMenuItemCount(m) as u32, 1, &mi);
    ITEMS.with_borrow_mut(|v| v.push(e));
}

pub unsafe fn item(m: HMENU, id: usize, glyph: &'static str, label: &str, checked: bool) {
    insert(m, id, label, glyph, checked, false, std::ptr::null_mut());
}

/// An item with a picture of its own (a 32-bit bitmap, e.g. a program's icon) in the place of the glyph. The caller deletes the bitmap
/// after `track`.
pub unsafe fn item_icon(m: HMENU, id: usize, label: &str, bitmap: HBITMAP) {
    insert(m, id, label, "", false, false, std::ptr::null_mut());
    ITEMS.with_borrow_mut(|v| if let Some(e) = v.last_mut() { e.bitmap = bitmap; });
}

/// Appearance for the row just inserted. PNGs load on first paint, never during measurement.
pub(crate) unsafe fn set_appearance(icon: Option<PathBuf>, width: Option<i32>) {
    ITEMS.with_borrow_mut(|v| if let Some(e) = v.last_mut() { e.icon = icon.map(assets::Icon::new); e.width = width; });
}

/// An item that is there but greyed out, as Windows shows Paste with nothing to paste (#438).
pub unsafe fn item_off(m: HMENU, id: usize, glyph: &'static str, label: &str) {
    insert_as(m, id, label, glyph, false, false, std::ptr::null_mut(), true);
}

pub unsafe fn sep(m: HMENU) {
    insert(m, 0, "", "", false, true, std::ptr::null_mut());
}

pub unsafe fn submenu(m: HMENU, glyph: &'static str, label: &str, sub: HMENU) {
    insert(m, 0, label, glyph, false, false, sub);
}

/// Shows the menu at the pointer and returns the picked id (0: none). Destroys the menu.
pub unsafe fn track(h: HWND, m: HMENU) -> i32 {
    track_at(h, m, None)
}

pub unsafe fn track_at(h: HWND, m: HMENU, at: Option<POINT>) -> i32 {
    chrome::prepare(m);
    let bg = CreateSolidBrush(pal().bg);
    let mut info: MENUINFO = std::mem::zeroed();
    info.cbSize = size_of::<MENUINFO>() as u32;
    info.fMask = MIM_BACKGROUND | MIM_APPLYTOSUBMENUS;
    info.hbrBack = bg;
    SetMenuInfo(m, &info);
    let pt = at.unwrap_or_else(|| {
        let mut pt = POINT::default();
        GetCursorPos(&mut pt);
        pt
    });
    use windows_sys::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
    let mon = MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST);
    let (mut dx, mut dy) = (0, 0);
    let scale = (!mon.is_null() && GetDpiForMonitor(mon, MDT_EFFECTIVE_DPI, &mut dx, &mut dy) == 0 && dx != 0)
        .then_some(dx as f32 / 96.0);
    let id = with_popup_scale(scale, || TrackPopupMenu(m, TPM_RETURNCMD | TPM_RIGHTBUTTON, pt.x, pt.y, 0, h, std::ptr::null()));
    PostMessageW(h, WM_NULL, 0, 0); // flush popup state before a chained Shell menu ("Show more options") opens
    DestroyMenu(m);
    DeleteObject(bg as _);
    ITEMS.with_borrow_mut(|v| v.clear());
    id
}

/// The HMENU stays alive while the Shell invokes its verb. Keep every item payload and brush alive with it.
pub struct Popup {
    menu: HMENU,
    brush: Option<HBRUSH>,
}

impl Popup {
    pub fn new(menu: HMENU) -> Self { Self { menu, brush: None } }

    pub unsafe fn apply_shell_theme(&mut self) {
        let bg = CreateSolidBrush(pal().bg);
        if bg.is_null() { return; }
        let info = MENUINFO {
            cbSize: size_of::<MENUINFO>() as u32,
            fMask: MIM_BACKGROUND,
            hbrBack: bg,
            ..Default::default()
        };
        if SetMenuInfo(self.menu, &info) != 0 {
            self.brush = Some(bg);
            SHELL_ROOT.set(self.menu);
            chrome::prepare(self.menu);
        } else {
            DeleteObject(bg);
        }
    }
}

pub fn themed_shell_active() -> bool { !SHELL_ROOT.get().is_null() }

impl Drop for Popup {
    fn drop(&mut self) {
        unsafe {
            DestroyMenu(self.menu);
            if let Some(bg) = self.brush {
                DeleteObject(bg);
                ITEMS.with_borrow_mut(Vec::clear);
            }
        }
        if SHELL_ROOT.get() == self.menu { SHELL_ROOT.set(ptr::null_mut()); }
    }
}

/// Called after the Shell's WM_INITMENUPOPUP so it can finish the menu before we restyle its ordinary rows.
pub unsafe fn init_shell_popup(m: HMENU) {
    if m.is_null() || m != SHELL_ROOT.get() { return; }
    for pos in 0..GetMenuItemCount(m).max(0) as u32 {
        let mut mi = MENUITEMINFOW {
            cbSize: size_of::<MENUITEMINFOW>() as u32,
            fMask: MIIM_FTYPE | MIIM_ID | MIIM_DATA | MIIM_STATE | MIIM_SUBMENU | MIIM_STRING | MIIM_BITMAP | MIIM_CHECKMARKS,
            ..Default::default()
        };
        if GetMenuItemInfoW(m, pos, 1, &mut mi) == 0 { continue; }
        // Only restyle standard rows. Owner-draw, extension data, and callback bitmaps stay with their owner.
        if mi.fType & (MFT_OWNERDRAW | MFT_BITMAP) != 0 || mi.dwItemData != 0 { continue; }
        let bitmaps = [mi.hbmpItem, mi.hbmpChecked, mi.hbmpUnchecked];
        if bitmaps.into_iter().any(|b| !b.is_null() && bitmap_info(b).is_none()) { continue; }
        let sep = mi.fType & MFT_SEPARATOR != 0;
        if !sep && mi.cch == 0 { continue; }
        let mut label = vec![0; mi.cch as usize + 1];
        if !sep && GetMenuStringW(m, pos, label.as_mut_ptr(), label.len() as i32, MF_BYPOSITION) == 0 { continue; }
        let e = Box::new(Entry { off: false,
            msaa_sig: 0xAA0D_F00D, msaa_len: label.len() as u32 - 1, msaa_text: label.as_ptr(), label,
            glyph: match mi.wID {
                crate::MENU_ZIP => "\u{E8B7}",
                crate::MENU_EXTRACT => "\u{E896}",
                crate::MENU_PIN => "\u{E718}",
                crate::MENU_RENAME => "\u{E8AC}",
                crate::MENU_CMD | crate::MENU_TERM => "\u{E756}",
                crate::MENU_CODE => "\u{E943}",
                crate::MENU_CALC_SIZE => "\u{E9D9}",
                crate::MENU_CHECKSUM => "\u{E928}",
                _ => "",
            },
            checked: false, shell: true, default: mi.fState & MFS_DEFAULT != 0,
            bitmap: mi.hbmpItem, icon: None, width: None,
            checkmarks: [mi.hbmpUnchecked, mi.hbmpChecked],
            sep, sub: !mi.hSubMenu.is_null(),
        });
        mi.fMask = MIIM_FTYPE | MIIM_DATA | MIIM_BITMAP;
        mi.fType |= MFT_OWNERDRAW;
        mi.dwItemData = &*e as *const Entry as usize;
        mi.hbmpItem = ptr::null_mut(); // our painter draws the original bitmap, not a second system copy
        if SetMenuItemInfoW(m, pos, 1, &mi) != 0 {
            ITEMS.with_borrow_mut(|v| v.push(e));
        }
    }
}

/// The entry behind a menu message's item data, if it is one of ours (the shell's context menu draws its own).
fn ours<'a>(ctl: u32, data: usize) -> Option<&'a Entry> {
    if ctl != ODT_MENU {
        return None;
    }
    let p = ITEMS.with_borrow(|v| v.iter().map(|e| &**e as *const Entry).find(|&p| p as usize == data))?;
    Some(unsafe { &*p }) // boxed: stays put until `track` clears the list, after the menu is gone
}

/// Label and shortcut (after a tab) of a row. Our own items can carry a shortcut too, e.g. "New folder\tCtrl+Shift+N".
fn parts(e: &Entry) -> (&[u16], &[u16]) {
    let text = &e.label[..e.msaa_len as usize];
    if let Some(i) = text.iter().position(|&ch| ch == b'\t' as u16) {
        (&text[..i], &text[i + 1..])
    } else {
        (text, &[])
    }
}

fn accelerator(label: &[u16]) -> Option<u16> {
    let mut chars = label.iter().copied();
    while let Some(c) = chars.next() {
        if c == b'&' as u16 {
            let key = chars.next()?;
            if key != b'&' as u16 { return Some(key); }
        }
    }
    None
}

/// Native menus otherwise leave WM_MENUCHAR to the owner for themed rows with an & accelerator.
pub unsafe fn menu_char(m: HMENU, pressed: u16) -> Option<LRESULT> {
    let key = char::from_u32(pressed as u32)?.to_lowercase().next()?;
    let mut hi = None;
    let mut hits = Vec::new();
    for pos in 0..GetMenuItemCount(m).max(0) as u32 {
        let mut mi = MENUITEMINFOW { cbSize: size_of::<MENUITEMINFOW>() as u32, fMask: MIIM_DATA | MIIM_STATE, ..Default::default() };
        if GetMenuItemInfoW(m, pos, 1, &mut mi) == 0 { continue; }
        if mi.fState & MFS_HILITE != 0 { hi = Some(pos); }
        if mi.fState & MFS_DISABLED != 0 { continue; }
        let Some(e) = ours(ODT_MENU, mi.dwItemData) else { continue };
        if e.shell && accelerator(parts(e).0).and_then(|c| char::from_u32(c as u32)).and_then(|c| c.to_lowercase().next()) == Some(key) {
            hits.push(pos);
        }
    }
    match hits.as_slice() {
        [] => None,
        [pos] => Some((pos | MNC_EXECUTE << 16) as LRESULT),
        _ => { let p = hits.iter().find(|&&p| hi.is_none_or(|hi| p > hi)).unwrap_or(&hits[0]); Some((p | MNC_SELECT << 16) as LRESULT) }
    }
}

unsafe fn bitmap_info(bitmap: HBITMAP) -> Option<BITMAP> {
    let mut b = BITMAP::default();
    (GetObjectW(bitmap, size_of::<BITMAP>() as i32, (&mut b as *mut BITMAP).cast()) != 0).then_some(b)
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn secondary_popup_measures_rows_at_its_own_scale() {
        unsafe {
            crate::ui::set_dpi(192);
            let menu = CreatePopupMenu();
            item(menu, 1, "", "Refresh", false);
            let measure = || {
                let mut row = MEASUREITEMSTRUCT { CtlType: ODT_MENU, itemData: ITEMS.with_borrow(|v| &*v[0] as *const Entry as usize), ..Default::default() };
                assert!(message(ptr::null_mut(), WM_MEASUREITEM, &mut row as *mut _ as LPARAM));
                (row.itemWidth, row.itemHeight)
            };
            let owner = measure();
            let secondary = with_popup_scale(Some(1.0), || {
                assert_eq!(crate::ui::sc(winrust_common::style::MENU_ROW_H), 76);
                measure()
            });
            assert_eq!((owner.1, secondary.1), (76, 38));
            assert_eq!(measure(), owner);
            let pad_1x = winrust_common::style::menu_metrics(96);
            let pad_2x = winrust_common::style::menu_metrics(192);
            let overhead_1x = (pad_1x.text_offset + pad_1x.content_margin + pad_1x.icon_px) as u32;
            let overhead_2x = (pad_2x.text_offset + pad_2x.content_margin + pad_2x.icon_px) as u32;
            assert!(owner.0 - overhead_2x > secondary.0 - overhead_1x); // measured label, excluding row padding
            DestroyMenu(menu);
            ITEMS.with_borrow_mut(Vec::clear);
        }
    }

    #[test]
    fn owner_drawn_rows_also_expose_native_menu_text() {
        unsafe {
            let m = CreatePopupMenu();
            let sub = CreatePopupMenu();
            item(sub, 1, "", "新しいフォルダー", true);
            submenu(m, "", "New", sub);
            sep(m);
            item_off(m, 3, "", "Вставить");

            for (menu, pos, label, state) in [
                (m, 0, "New", 0), (m, 2, "Вставить", MFS_DISABLED), (sub, 0, "新しいフォルダー", MFS_CHECKED),
            ] {
                let mut buf = [0u16; 64];
                let mut mi = MENUITEMINFOW {
                    cbSize: size_of::<MENUITEMINFOW>() as u32,
                    fMask: MIIM_FTYPE | MIIM_STATE | MIIM_DATA | MIIM_STRING,
                    dwTypeData: buf.as_mut_ptr(), cch: buf.len() as u32, ..Default::default()
                };
                assert_ne!(GetMenuItemInfoW(menu, pos, 1, &mut mi), 0);
                let text = &buf[..mi.cch as usize];
                assert_eq!(String::from_utf16_lossy(text), label);
                assert_eq!((mi.fType, mi.fState), (MFT_OWNERDRAW, state));
                assert_eq!(parts(ours(ODT_MENU, mi.dwItemData).unwrap()).0, text);
            }
            assert_eq!(GetSubMenu(m, 0), sub);
            assert_ne!(GetMenuState(m, 1, MF_BYPOSITION) & MF_SEPARATOR, 0);
            assert_eq!(GetMenuItemID(sub, 0), 1);
            DestroyMenu(m);
            ITEMS.with_borrow_mut(Vec::clear);
        }
    }

    #[test]
    fn themes_standard_rows_without_replacing_shell_data_or_submenus() {
        unsafe {
            let m = CreatePopupMenu();
            let sub = CreatePopupMenu();
            let mut popup = Popup::new(m);
            let mut label = crate::w("打开(&O)\tCtrl+O");
            let mut flags = MENUITEMINFOW {
                cbSize: size_of::<MENUITEMINFOW>() as u32,
                fMask: MIIM_FTYPE | MIIM_STATE | MIIM_ID | MIIM_STRING,
                fState: MFS_DEFAULT | MFS_CHECKED,
                wID: 12, dwTypeData: label.as_mut_ptr(), ..Default::default()
            };
            assert_ne!(InsertMenuItemW(m, 0, 1, &flags), 0);

            flags.fMask |= MIIM_DATA | MIIM_SUBMENU;
            flags.fState = 0;
            flags.wID = 15;
            flags.dwItemData = 17;
            flags.hSubMenu = sub;
            assert_ne!(InsertMenuItemW(m, 1, 1, &flags), 0);
            let child = crate::w("Dynamic extension item");
            assert_ne!(AppendMenuW(sub, MF_STRING, 21, child.as_ptr()), 0);
            let callback = MENUITEMINFOW {
                cbSize: size_of::<MENUITEMINFOW>() as u32,
                fMask: MIIM_FTYPE | MIIM_ID | MIIM_BITMAP | MIIM_STRING,
                wID: 16, hbmpItem: HBMMENU_CALLBACK, dwTypeData: label.as_mut_ptr(),
                ..Default::default()
            };
            assert_ne!(InsertMenuItemW(m, 2, 1, &callback), 0);
            assert_ne!(AppendMenuW(m, MF_OWNERDRAW, 17, 42 as *const u16), 0);

            let mut item = MENUITEMINFOW {
                cbSize: size_of::<MENUITEMINFOW>() as u32,
                fMask: MIIM_FTYPE | MIIM_STATE | MIIM_ID | MIIM_DATA | MIIM_SUBMENU | MIIM_BITMAP,
                ..Default::default()
            };
            init_shell_popup(m); // Unstyled by default
            assert_ne!(GetMenuItemInfoW(m, 0, 1, &mut item), 0);
            assert_eq!((item.fType, item.dwItemData), (MFT_STRING, 0));
            popup.apply_shell_theme();
            init_shell_popup(m);
            // the custom chrome adds one invisible spacer at each end of every themed popup and its submenus
            assert_eq!(GetMenuItemCount(m), 6);
            assert_ne!(GetMenuItemInfoW(m, 1, 1, &mut item), 0);
            assert_eq!(item.wID, 12);
            assert_eq!(item.fType, MFT_OWNERDRAW);
            assert_eq!(item.fState, MFS_DEFAULT | MFS_CHECKED);
            let owned = ours(ODT_MENU, item.dwItemData).unwrap();
            assert_eq!(String::from_utf16_lossy(parts(owned).1), "Ctrl+O");
            assert_eq!(menu_char(m, b'o' as u16), Some((1 | MNC_EXECUTE << 16) as isize)); // row 1: after the leading spacer

            assert_ne!(GetMenuItemInfoW(m, 2, 1, &mut item), 0);
            assert_eq!((item.wID, item.fType, item.dwItemData, item.hSubMenu), (15, MFT_STRING, 17, sub));
            assert_ne!(GetMenuItemInfoW(m, 3, 1, &mut item), 0);
            assert_eq!((item.wID, item.fType, item.dwItemData, item.hbmpItem), (16, MFT_STRING, 0, HBMMENU_CALLBACK));
            assert_ne!(GetMenuItemInfoW(m, 4, 1, &mut item), 0);
            assert_eq!((item.wID, item.fType, item.dwItemData), (17, MFT_OWNERDRAW, 42));
            init_shell_popup(sub);
            assert_eq!(GetMenuItemCount(sub), 3);
            assert_ne!(GetMenuItemInfoW(sub, 1, 1, &mut item), 0);
            assert_eq!((item.wID, item.fType, item.dwItemData), (21, MFT_STRING, 0));
        }
    }
}
