//! Phase 2 experiment: the Start panel's scrolling list drawn by rust-glass on the GPU.
//!
//! `fly/draw/pages/start_gpu.rs` builds a command list from the same layout the GDI loop reads; this module renders
//! it with a thread-local Headless renderer at physical size and alpha-over blits the strip into the frame DIB, so the glass
//! and elements outside the list (search bar, keyboard button, banners, footer) stay exactly as they were. Off unless
//! the shared Start preference `gpu` is set; any render problem falls back to the GDI loop.
//!
//! Icons: extracted from the app icons with `DrawIconEx` (the same compositing the GDI path uses, so mask-only and
//! legacy icons come out right), cached per app path on disk (`gpu-icon-cache`) so the next launch paints them
//! from disk without touching the icon handles.

use super::*;
use rust_glass::prelude::*;

/// One drawing command of the list, in physical pixels. Colors are ARGB (alpha in the top byte).
#[derive(Clone)]
pub(crate) enum Cmd {
    Fill { r: [i32; 4], color: u32, rad: i32 },
    /// `key` identifies the app (stable across launches, the disk cache is keyed with it); `ic` is the HICON
    /// handle when it has loaded, 0 while it is still on its way (the disk cache serves the icon instead).
    Icon { key: String, ic: isize, x: i32, y: i32, size: i32 },
    /// A folder glyph from the icon font (the group rows in the list): `ch` is the Segoe Fluent codepoint,
    /// `color` is ARGB; rasterized white and alpha-tinted accent, like the GDI glyph draw.
    Glyph { ch: char, x: i32, y: i32, size: i32, color: u32 },
    Text { r: [i32; 4], text: String, font: Font, color: u32, align: u8 }, // 0 left, 1 center, 2 right
}

/// The panel's fonts, as draw.rs builds them (size is scaled at draw time).
#[derive(Clone, Copy)]
pub(crate) enum Font {
    Txt,
    Semi,
    Small,
    Label,
}

impl Font {
    fn style(self, size: f32) -> TextStyle {
        match self {
            Font::Semi | Font::Label => TextStyle::new(size).weight(Weight::Semibold),
            Font::Txt | Font::Small => TextStyle::new(size),
        }
    }

    fn px(self) -> i32 {
        match self {
            Font::Txt | Font::Semi => 13,
            Font::Small | Font::Label => 12,
        }
    }
}

/// Whether the Start list is drawn on the GPU: the shared Start menu preference set by rust-settings'
/// Personalization switch (default on). Off in the unit tests: their windows outlive the test thread and would
/// drop the GPU state during thread-local teardown.
pub(crate) fn enabled() -> bool {
    !cfg!(test) && crate::start_prefs::current().gpu
}

mod icons;
mod paint;
mod render;
pub(crate) use render::{draw, gpu_log, paint_done, ps_note};
