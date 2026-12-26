//! Desktop icon label drop shadows, synced with Windows' `ListviewShadow` setting (#3011).
#![allow(unsafe_op_in_unsafe_fn)]
use std::{ptr, sync::{OnceLock, atomic::{AtomicBool, Ordering::Relaxed}}};
use windows_sys::Win32::{Foundation::*, Graphics::Gdi::InvalidateRect, UI::{Controls::*, WindowsAndMessaging::*}};
use winrust_common::t;
use crate::{desk_alpha, put};

const EXPLORER_ADV_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced";
const LISTVIEW_SHADOW: &str = "ListviewShadow";
pub(crate) const LVS_EX_TRANSPARENTSHADOWTEXT: u32 = 0x0080_0000;

static DESKTOP_LABEL_SHADOWS: AtomicBool = AtomicBool::new(true);

/// Windows treats an absent or non-zero `ListviewShadow` DWORD as enabled; only `0` disables drop shadows.
pub(crate) fn parse_listview_shadow(val: Option<u32>) -> bool {
    val != Some(0)
}

/// Extended list-view style bits for the desktop icon list: `LVS_EX_TRANSPARENTBKGND` stays set,
/// while `LVS_EX_TRANSPARENTSHADOWTEXT` is enabled only when `shadow` is true.
pub(crate) fn desktop_ex_style(shadow: bool) -> u32 {
    if shadow { LVS_EX_TRANSPARENTBKGND | LVS_EX_TRANSPARENTSHADOWTEXT } else { LVS_EX_TRANSPARENTBKGND }
}

pub(crate) fn desktop_label_shadows() -> bool {
    DESKTOP_LABEL_SHADOWS.load(Relaxed)
}

/// Reloads `ListviewShadow` from HKCU into the cache; returns `true` when the value changed.
pub(crate) fn reload() -> bool {
    let on = parse_listview_shadow(winrust_common::reg::get_dword(EXPLORER_ADV_KEY, LISTVIEW_SHADOW));
    DESKTOP_LABEL_SHADOWS.swap(on, Relaxed) != on
}

/// Loads `ListviewShadow` at desktop startup before rendering labels or styling the list.
pub(crate) fn init() {
    let _ = reload();
}

pub(crate) fn changed_msg() -> u32 {
    static MSG: OnceLock<u32> = OnceLock::new();
    *MSG.get_or_init(|| unsafe { RegisterWindowMessageW(crate::w("WinRustDeskShadowChanged").as_ptr()) })
}

pub(crate) fn label() -> &'static str {
    t!(
        "Тени подписей значков",
        "Icon label drop shadows",
        ja: "アイコン名のドロップ シャドウ",
        pt: "Sombras nos rótulos dos ícones",
        zh: "图标标签阴影",
        cs: "Stíny popisků ikon",
        es: "Sombras en las etiquetas de los iconos",
        de: "Schatten für Symbolbeschriftungen",
        fr: "Ombres pour le nom des icônes",
        tr: "Simge etiketi gölgeleri",
        tw: "圖示標籤陰影",
        ko: "아이콘 레이블 그림자",
        uk: "Тіні підписів значків"
    ,
        it: "Ombreggiatura delle etichette delle icone")
}

/// Applies `LVS_EX_TRANSPARENTSHADOWTEXT` according to the cached setting and invalidates `list`.
pub(crate) unsafe fn apply_desktop_shadow_style(list: HWND) {
    if list.is_null() { return; }
    let val = desktop_ex_style(desktop_label_shadows()) & LVS_EX_TRANSPARENTSHADOWTEXT;
    put(list, LVM_SETEXTENDEDLISTVIEWSTYLE, LVS_EX_TRANSPARENTSHADOWTEXT as usize, val as isize);
    InvalidateRect(list, ptr::null(), 1);
}

unsafe fn refresh_desktop(h: HWND, list: HWND) {
    desk_alpha::clear_label_cache();
    apply_desktop_shadow_style(list);
    if !list.is_null() { desk_alpha::invalidate_wallpaper(list); }
    if !h.is_null() { InvalidateRect(h, ptr::null(), 1); }
}

/// Reloads `ListviewShadow` on `WM_SETTINGCHANGE` or `WinRustDeskShadowChanged` and repaints if changed (or forced).
pub(crate) unsafe fn sync_desktop(h: HWND, list: HWND, force: bool) {
    if reload() || force {
        refresh_desktop(h, list);
    }
}

/// Desktop menu toggle: writes `ListviewShadow` (0/1), updates the cache, repaints live, and broadcasts the change.
pub(crate) unsafe fn toggle(h: HWND, list: HWND) {
    let next = !desktop_label_shadows();
    let _ = winrust_common::reg::set_dword(EXPLORER_ADV_KEY, LISTVIEW_SHADOW, next as u32);
    DESKTOP_LABEL_SHADOWS.store(next, Relaxed);
    refresh_desktop(h, list);
    let msg = changed_msg();
    if msg != 0 { PostMessageW(HWND_BROADCAST, msg, h as usize, 0); }
    std::thread::spawn(|| unsafe {
        let state = crate::w("ShellState");
        SendMessageTimeoutW(HWND_BROADCAST, WM_SETTINGCHANGE, 0, state.as_ptr() as isize, SMTO_ABORTIFHUNG, 200, ptr::null_mut());
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn listview_shadow_defaults_on_and_disables_only_for_zero() {
        assert!(parse_listview_shadow(None));
        assert!(parse_listview_shadow(Some(1)));
        assert!(parse_listview_shadow(Some(2)));
        assert!(!parse_listview_shadow(Some(0)));
    }

    #[test]
    fn desktop_ex_style_toggles_shadow_while_keeping_transparent_background() {
        let with_shadow = desktop_ex_style(true);
        assert_ne!(with_shadow & LVS_EX_TRANSPARENTBKGND, 0);
        assert_ne!(with_shadow & LVS_EX_TRANSPARENTSHADOWTEXT, 0);

        let without_shadow = desktop_ex_style(false);
        assert_ne!(without_shadow & LVS_EX_TRANSPARENTBKGND, 0);
        assert_eq!(without_shadow & LVS_EX_TRANSPARENTSHADOWTEXT, 0);
    }
}
