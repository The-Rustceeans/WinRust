//! topbar: drawing the bar.
//! (split out of main.rs; shares its items through `super::*`).

use super::*;

mod bar;
mod frosted;
mod icons;
mod logo;
mod scope;
mod side_clock;
mod strip;
mod surface;
mod vertical;
mod win7;
#[cfg(test)]
mod paint_tests;

thread_local! {
    // the running-app mark's own colour per app, by exe path (lower case): "path\tRRGGBB" lines
    pub(super) static MARK_COLORS: RefCell<Option<HashMap<String, u32>>> = const { RefCell::new(None) };
    pub(super) static BG: Cell<(HDC, HBITMAP, u64)> = const { Cell::new((null_mut(), null_mut(), 0)) }; // cached background layer and its key
    static FRAME: Cell<surface::FrameBuf> = const { Cell::new(surface::FrameBuf::EMPTY) }; // reusable offscreen back buffer
}

pub(crate) use bar::paint;
pub(crate) use icons::{
    CHARGING, SAVER, app_mark, app_pill, battery_color, battery_level, battery_moves, bolt, clear_exe_icons, fill, icon_of, mark_colors, set_mark_color,
    task_icon, text, tray_attention,
};
pub(crate) use logo::{StartLogoStyle, navigation_px, start_logo};
pub(crate) use side_clock::{NARROW_PAD_X, paint_vert_clock, side_clock_rect, vert_clock_h};
pub(crate) use strip::{draw_widgets, invalidate_widgets};
pub(crate) use surface::{
    FrameBuf, back_buffer, background, bar_alpha, bar_btn_inset, bar_btn_rad,
    bar_compact_icon, bar_fonts, bar_label_pad, bar_mark_gap, composite_pixel, frame_buffer, key_of, layer, present,
};
pub(crate) use win7::win7_layer;
#[cfg(test)]
pub(crate) use icons::parse_mark_colors;
#[cfg(test)]
pub(crate) use surface::bar_fonts_key;
