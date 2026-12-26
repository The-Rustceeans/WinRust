//! Windows' own popup menus in the light or dark of the style.
use std::sync::LazyLock;
use windows_sys::Win32::{
    System::LibraryLoader::{GetProcAddress, LoadLibraryW},
    UI::{
        Accessibility::{HCF_HIGHCONTRASTON, HIGHCONTRASTW},
        WindowsAndMessaging::{SPI_GETHIGHCONTRAST, SystemParametersInfoW},
    },
};

const WIN10_1809_BUILD: u32 = 17763;
const WIN10_1903_BUILD: u32 = 18362;

/// Windows shows a contrast theme: its colours are the user's, not ours.
pub fn high_contrast() -> bool {
    let mut c = HIGHCONTRASTW { cbSize: size_of::<HIGHCONTRASTW>() as u32, ..Default::default() };
    unsafe { SystemParametersInfoW(SPI_GETHIGHCONTRAST, c.cbSize, (&raw mut c).cast(), 0) != 0 && c.dwFlags & HCF_HIGHCONTRASTON != 0 }
}

/// Argument for `uxtheme.dll` ordinal 135, or `None` before Windows 10 1809 where it does not exist.
/// On 1809 / LTSC 2019 (build 17763), ordinal 135 is `AllowDarkModeForApp(BOOL)`: passing `3` (`ForceLight`)
/// evaluates as `TRUE` and turns dark menu text on in light themes (#2940). From 1903 (build 18362) onward,
/// ordinal 135 is `SetPreferredAppMode(PreferredAppMode)` (`0` Default, `2` ForceDark, `3` ForceLight).
pub fn uxtheme_mode(build: u32, light: bool, high_contrast: bool) -> Option<i32> {
    if build >= WIN10_1903_BUILD {
        Some(if high_contrast { 0 } else if light { 3 } else { 2 })
    } else if build >= WIN10_1809_BUILD {
        Some(if high_contrast || light { 0 } else { 1 })
    } else {
        None
    }
}

/// Applies the light or dark popup menu theme for this process (uxtheme's unnamed exports 135 and 136).
/// Missing or pre-1809 Windows = stays light; high contrast = Windows' own colours.
pub fn set_menu_theme(light: bool) {
    let Some(mode) = uxtheme_mode(crate::windows_build(), light, high_contrast()) else { return };
    type SetMode = extern "system" fn(i32) -> i32; // AllowDarkModeForApp (1809) / SetPreferredAppMode (1903+)
    type Flush = extern "system" fn(); // FlushMenuThemes
    static UXTHEME: LazyLock<Option<(SetMode, Option<Flush>)>> = LazyLock::new(|| unsafe {
        let m = LoadLibraryW(windows_sys::w!("uxtheme.dll"));
        if m.is_null() {
            return None;
        }
        let get = |n: usize| GetProcAddress(m, n as *const u8);
        let set = std::mem::transmute::<unsafe extern "system" fn() -> isize, SetMode>(get(135)?);
        let flush = get(136).map(|f| std::mem::transmute::<unsafe extern "system" fn() -> isize, Flush>(f));
        Some((set, flush))
    });
    if let Some((set, flush)) = *UXTHEME {
        set(mode);
        if let Some(flush) = flush {
            flush();
        }
    }
}

/// Shared popup-menu geometry constants (logical DIP), shared by `topbar` and `rust-explorer`.
pub const MENU_ROW_H: i32 = 38;
pub const MENU_SEP_H: i32 = 9;
pub const MENU_OUTER_MARGIN: i32 = 6;
pub const MENU_INNER_PAD: i32 = 14;
pub const MENU_ICON_SLOT: i32 = 26;
pub const MENU_RIGHT_SLOT: i32 = 24;
pub const MENU_SEP_INSET: i32 = 12;
pub const MENU_GLYPH_PX: i32 = 15;
pub const MENU_ICON_PX: i32 = 16;
pub const MENU_CORNER_D: i32 = 16;
pub const MENU_HOVER_R: i32 = 8;

/// Shared popup-menu metrics scaled for a monitor DPI and corner style (`square`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MenuMetrics {
    pub row_height: i32,
    pub sep_height: i32,
    pub outer_margin: i32,
    pub inner_pad: i32,
    pub content_margin: i32,
    pub icon_slot: i32,
    pub text_offset: i32,
    pub right_slot: i32,
    pub sep_inset: i32,
    pub glyph_px: i32,
    pub icon_px: i32,
    pub corner_diameter: i32,
    pub hover_radius: i32,
}

fn scale_dip(v: i32, dpi: u32) -> i32 {
    let dpi = dpi.max(96) as f32;
    (v as f32 * dpi / 96.0).round() as i32
}

/// Computes unified popup-menu metrics for `dpi` (e.g. `96`, `120`, `144`, `192`) and whether corners are square.
pub fn menu_metrics_for(dpi: u32, square: bool) -> MenuMetrics {
    let sc = |v: i32| scale_dip(v, dpi);
    let outer_margin = sc(MENU_OUTER_MARGIN);
    let inner_pad = sc(MENU_INNER_PAD);
    let content_margin = outer_margin + inner_pad;
    let icon_slot = sc(MENU_ICON_SLOT);
    MenuMetrics {
        row_height: sc(MENU_ROW_H),
        sep_height: sc(MENU_SEP_H),
        outer_margin,
        inner_pad,
        content_margin,
        icon_slot,
        text_offset: content_margin + icon_slot,
        right_slot: sc(MENU_RIGHT_SLOT),
        sep_inset: sc(MENU_SEP_INSET),
        glyph_px: sc(MENU_GLYPH_PX),
        icon_px: sc(MENU_ICON_PX),
        corner_diameter: if square { 0 } else { sc(MENU_CORNER_D) },
        hover_radius: if square { 0 } else { sc(MENU_HOVER_R) },
    }
}

/// Unified popup-menu metrics for `dpi` following the active WinRust style's corner rule.
pub fn menu_metrics(dpi: u32) -> MenuMetrics {
    menu_metrics_for(dpi, super::style().square())
}

/// This program's popup menus follow the style, which Windows leaves light unless a program asks (uxtheme's unnamed
/// exports 135 and 136; missing = they stay light). Call it before a menu opens, or when the style changes.
pub fn menus() {
    set_menu_theme(super::style().light());
}

#[cfg(test)]
mod tests {
    use super::{
        MENU_CORNER_D, MENU_GLYPH_PX, MENU_HOVER_R, MENU_ICON_PX, MENU_ICON_SLOT, MENU_INNER_PAD,
        MENU_OUTER_MARGIN, MENU_RIGHT_SLOT, MENU_ROW_H, MENU_SEP_H, MENU_SEP_INSET,
        menu_metrics_for, uxtheme_mode,
    };

    #[test]
    fn menu_metrics_match_across_dpis_and_corner_styles() {
        let m96 = menu_metrics_for(96, false);
        assert_eq!(m96.row_height, MENU_ROW_H);
        assert_eq!(m96.sep_height, MENU_SEP_H);
        assert_eq!(m96.outer_margin, MENU_OUTER_MARGIN);
        assert_eq!(m96.inner_pad, MENU_INNER_PAD);
        assert_eq!(m96.content_margin, MENU_OUTER_MARGIN + MENU_INNER_PAD);
        assert_eq!(m96.icon_slot, MENU_ICON_SLOT);
        assert_eq!(m96.text_offset, MENU_OUTER_MARGIN + MENU_INNER_PAD + MENU_ICON_SLOT);
        assert_eq!(m96.right_slot, MENU_RIGHT_SLOT);
        assert_eq!(m96.sep_inset, MENU_SEP_INSET);
        assert_eq!(m96.glyph_px, MENU_GLYPH_PX);
        assert_eq!(m96.icon_px, MENU_ICON_PX);
        assert_eq!(m96.corner_diameter, MENU_CORNER_D);
        assert_eq!(m96.hover_radius, MENU_HOVER_R);

        let sq96 = menu_metrics_for(96, true);
        assert_eq!((sq96.corner_diameter, sq96.hover_radius), (0, 0));
        assert_eq!((sq96.row_height, sq96.content_margin, sq96.icon_slot, sq96.text_offset),
            (m96.row_height, m96.content_margin, m96.icon_slot, m96.text_offset));

        // 150% DPI (144): content margin = 9 + 21 = 30px, icon slot = 39px, row height = 57px.
        let m144 = menu_metrics_for(144, false);
        assert_eq!((m144.row_height, m144.content_margin, m144.icon_slot, m144.text_offset), (57, 30, 39, 69));
        assert_eq!((m144.corner_diameter, m144.hover_radius), (24, 12));

        // 125% (120) and 200% (192) DPI scale monotonically and keep square corners at 0.
        let m120 = menu_metrics_for(120, false);
        let m192 = menu_metrics_for(192, false);
        let sq192 = menu_metrics_for(192, true);
        assert!(m96.row_height < m120.row_height && m120.row_height < m144.row_height && m144.row_height < m192.row_height);
        assert_eq!((m192.row_height, m192.corner_diameter, m192.hover_radius), (76, 32, 16));
        assert_eq!((sq192.row_height, sq192.corner_diameter, sq192.hover_radius), (76, 0, 0));
    }

    #[test]
    fn uxtheme_mode_matches_windows_build_abi() {
        for (light, hc) in [(true, false), (false, false), (true, true), (false, true)] {
            assert_eq!(uxtheme_mode(0, light, hc), None);
            assert_eq!(uxtheme_mode(17762, light, hc), None);
        }
        for build in [17763, 18361] {
            assert_eq!(uxtheme_mode(build, true, false), Some(0));
            assert_eq!(uxtheme_mode(build, false, false), Some(1));
            assert_eq!(uxtheme_mode(build, true, true), Some(0));
            assert_eq!(uxtheme_mode(build, false, true), Some(0));
        }
        for build in [18362, 19044, 22000, 26100] {
            assert_eq!(uxtheme_mode(build, true, false), Some(3));
            assert_eq!(uxtheme_mode(build, false, false), Some(2));
            assert_eq!(uxtheme_mode(build, true, true), Some(0));
            assert_eq!(uxtheme_mode(build, false, true), Some(0));
        }
    }
}
