//! Oxid's settings: a Liquid Glass dock for WinRust. Drawn with rust-glass over the user's wallpaper.
//!
//! Every change is written at once to %ProgramData%\WinRust (glass.txt, icon-size.txt and the accent in colors.txt);
//! the bar re-reads those files every second and repaints, so the dock changes while the slider moves.
//!
//!   oxid-settings --welcome             opens on the welcome page (the bar does this once, after a first install)
//!   oxid-settings --shot <file.png>     draws the window into a picture instead of opening it (with --welcome: that page)
//!                                       --page <0..2> picks the page of the settings, --tall <height> a taller window
#![windows_subsystem = "windows"]

#[macro_use]
extern crate winrust_common;

use rust_glass::prelude::*;
use winrust_common::style::{self as st, GlassCfg};

mod welcome; // the first-run page

mod accent;
mod preview;
mod settings;

use accent::{accent_color, hex, logo, read_accent, swatches, wallpaper, write_accent};
#[cfg(test)]
use accent::{ACCENTS, accent_colorref, index_of};

struct Glass {
    cfg: GlassCfg,
    tint: f32,
    clarity: f32,
    appearance: usize,
    search: usize,
    fill: usize,
    float: usize,
    apps: Vec<String>,
    seen: Vec<(String, String)>,
    frame: u32,
    round: f32,
    font: usize,
    icon: usize,
    accent: usize,
    wall: Option<(u32, u32, Vec<u8>)>,
    wall_id: Option<ImageId>,
    logo_id: Option<ImageId>,
    wall_size: (f32, f32),
    page: usize,
    /// The welcome page is up instead of the settings.
    welcome: bool,
    /// True during headless --shot rendering (avoid persisting welcome_seen).
    shot: bool,
}

impl Glass {
    fn load() -> Self {
        let mut cfg = st::glass_cfg();
        // sizes never set apart yet: shown as the nearest of the ones offered to what the dock has now
        let old = 22.0 + 16.0 * st::icon_size() as f32 / 100.0;
        let height = st::dock_sizes(cfg.icon, cfg.dock, old).1;
        let icon = st::nearest_size(&st::DOCK_ICONS, if cfg.icon > 0 { cfg.icon as f32 } else { old });
        cfg.dock = st::DOCK_HEIGHTS[st::nearest_size(&st::DOCK_HEIGHTS, height)];
        Glass {
            tint: cfg.tint as f32 / 100.0,
            clarity: cfg.clarity as f32 / 100.0,
            appearance: (cfg.appearance as usize).min(2),
            search: [0, 2, 1][(cfg.search as usize).min(2)], // shown as Off, Icon, Pill
            fill: cfg.fill as usize,
            float: if cfg.float { 2 } else if cfg.shelf { 0 } else { 1 }, // shown as Notch, Hides, Stays
            apps: st::dock_apps(),
            seen: st::dock_seen(),
            frame: 0,
            round: cfg.round as f32 / 100.0,
            font: if st::custom_ui_font().is_some() { 3 } else { (cfg.font as usize).min(3) },
            icon,
            accent: read_accent(),
            cfg,
            wall: wallpaper(),
            wall_id: None,
            logo_id: None,
            wall_size: (16.0, 9.0),
            page: 0,
            welcome: false,
            shot: false,
        }
    }

    fn save(&mut self) {
        self.cfg.tint = (self.tint * 100.0).round() as u8;
        self.cfg.clarity = (self.clarity * 100.0).round() as u8;
        let appearance_changed = self.cfg.appearance != self.appearance as u8;
        self.cfg.appearance = self.appearance as u8;
        self.cfg.search = [0, 2, 1][self.search.min(2)];
        self.cfg.fill = self.fill == 1;
        self.cfg.float = self.float == 2;
        self.cfg.shelf = self.float != 1;
        self.cfg.round = (self.round * 100.0).round() as u8;
        let font_changed = self.cfg.font != self.font.min(3) as u8;
        self.cfg.font = self.font.min(3) as u8;
        self.cfg.icon = st::DOCK_ICONS[self.icon];
        let _ = st::save_glass(&self.cfg);
        if self.font < 3 && st::custom_ui_font().is_some() {
            let _ = st::set_custom_ui_font("");
        } else if font_changed || appearance_changed {
            st::broadcast();
        }
    }

    /// Dark glass, as the settings (or Windows) have it.
    fn dark(&self) -> bool {
        match self.appearance {
            0 => false,
            1 => true,
            _ => !st::mac_light(),
        }
    }

}

impl App for Glass {
    fn setup(&mut self, ctx: &mut Context) {
        if self.welcome && !self.shot {
            st::welcome_seen();
        }
        ctx.theme.dark = true;
        ctx.theme.accent = accent_color(self.accent);
        ctx.theme.reduce_motion = !winrust_common::motion::enabled(); // Windows' animation effects (see rust-glass)
        if let Some((w, h, px)) = self.wall.take() {
            self.wall_size = (w as f32, h as f32);
            self.wall_id = Some(ctx.add_image(w, h, px));
        }
        if let Some((w, h, px)) = logo() {
            self.logo_id = Some(ctx.add_image(w, h, px));
        }
    }

    fn update(&mut self, ctx: &mut Context, _: &FrameInfo) {
        let screen = ctx.screen;
        ctx.theme.dark = true;
        ctx.theme.accent = accent_color(self.accent);
        ctx.theme.reduce_motion = !winrust_common::motion::enabled(); // Windows' animation effects (reread while open)
        // the wallpaper, cropped to fill the window
        match self.wall_id {
            Some(id) => {
                let (iw, ih) = self.wall_size;
                let s = screen.expand(64.0);
                let (sw, sh) = (s.width(), s.height());
                let (u, v) = if iw / ih > sw / sh { ((sw / sh) * ih / iw, 1.0) } else { (1.0, (sh / sw) * iw / ih) };
                let uv = rect((1.0 - u) / 2.0, (1.0 - v) / 2.0, u, v);
                ctx.background().image(s, 0.0, id, uv, Color::WHITE);
            }
            None => ctx.background().gradient(screen.expand(64.0), 0.0, hex(0x2A7F8C), hex(0xD07A2C), vec2(0.5, 0.5)), // the ring's own teal and amber
        }

        let before = (self.cfg, self.tint, self.clarity, self.appearance, self.round, self.font, self.icon, self.accent, self.search, self.fill, self.float);
        if self.welcome {
            self.welcome(ctx);
        } else {
            self.settings(ctx);
        }
        if before != (self.cfg, self.tint, self.clarity, self.appearance, self.round, self.font, self.icon, self.accent, self.search, self.fill, self.float) {
            if before.7 != self.accent {
                write_accent(self.accent);
            }
            self.save();
        }
    }
}


/// Clamps `--tall` to a finite positive height (`>= 1.0`), falling back when omitted or non-finite.
fn clamp_tall(value: Option<f32>, fallback: f32) -> f32 {
    match value {
        Some(v) if v.is_finite() => v.max(1.0),
        _ => fallback,
    }
}

/// Draws the window into a PNG without opening it: for the screenshots, and to look at a page while working on it.
fn shot(file: &str, app: &mut Glass, (w, h): (f32, f32)) -> Result<(), String> {
    app.shot = true;
    let scale = 2.0;
    let (pw, ph) = ((w * scale) as u32, (h * scale) as u32);
    let mut host = rust_glass::headless::Headless::new(pw, ph, scale)?;
    let (pw, ph) = host.size();
    app.setup(&mut host.ctx);
    host.settle(app, 3.0);
    image::save_buffer(file, &host.pixels(), pw, ph, image::ExtendedColorType::Rgba8).map_err(|e| e.to_string())
}

/// Brings the window that is already open to the front. A second one would write its own copy of all the settings over
/// what was changed in the first.
fn show_open_window() -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{FindWindowW, IsIconic, SW_RESTORE, SetForegroundWindow, ShowWindow};
    let w = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
    unsafe {
        let h = FindWindowW(w("Window Class").as_ptr(), w(TITLE).as_ptr()); // winit's own class name
        if h.is_null() {
            return false;
        }
        if IsIconic(h) != 0 {
            ShowWindow(h, SW_RESTORE);
        }
        SetForegroundWindow(h);
        true
    }
}

const TITLE: &str = "Oxid";

fn main() -> Result<(), String> {
    if winrust_common::vulkan::avoid() {
        rust_glass::avoid_vulkan();
    }
    let args: Vec<String> = winrust_common::launch::args().skip(1).collect();
    let mut app = Glass::load();
    // asked for, or nobody has been here yet: the bar opens the page after a first install, this covers its failing to
    app.welcome = args.iter().any(|a| a == "--welcome") || st::welcome_due();
    let size = if app.welcome { welcome::WINDOW } else { (820.0, 640.0) };
    if let Some(file) = args.iter().position(|a| a == "--shot").and_then(|i| args.get(i + 1)) {
        // --page <n> [--tall <height>]: that page of the settings, in a window tall enough to see all of it
        let arg = |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)?.parse::<f32>().ok());
        app.page = arg("--page").map_or(0, |n| n as usize).min(2);
        return shot(file, &mut app, (size.0, clamp_tall(arg("--tall"), size.1)));
    }
    if show_open_window() {
        return Ok(());
    }
    let options = Options { title: TITLE.into(), size, min_size: (700.0, 540.0), title_bar_follows_theme: true, icon: logo().map(|(width, height, rgba)| rust_glass::WindowIcon { width, height, rgba }), ..Default::default() };
    run(options, app)
}

#[cfg(test)]
mod accent_tests {
    use super::*;

    #[test]
    fn accent_index_converts_to_colorref() {
        assert_eq!(accent_colorref(0), None);
        assert_eq!(accent_colorref(1), Some(st::rgb(0xBF, 0x5A, 0xF2)));
        assert_eq!(accent_colorref(3), Some(st::rgb(0xFF, 0x45, 0x3A)));
        assert_eq!(accent_colorref(ACCENTS.len()), None);
    }

    #[test]
    fn a_colour_of_the_users_own_marks_no_swatch() {
        assert_eq!(index_of(None), 0);
        assert_eq!(index_of(Some(0xBF5AF2)), 1);
        assert_eq!(index_of(Some(0x123456)), ACCENTS.len());
    }

    #[test]
    fn clamp_tall_rejects_non_positive_and_non_finite_values() {
        assert_eq!(clamp_tall(None, 640.0), 640.0);
        assert_eq!(clamp_tall(Some(0.0), 640.0), 1.0);
        assert_eq!(clamp_tall(Some(-20.0), 640.0), 1.0);
        assert_eq!(clamp_tall(Some(0.5), 640.0), 1.0);
        assert_eq!(clamp_tall(Some(f32::NAN), 640.0), 640.0);
        assert_eq!(clamp_tall(Some(f32::INFINITY), 640.0), 640.0);
        assert_eq!(clamp_tall(Some(f32::NEG_INFINITY), 640.0), 640.0);
        assert_eq!(clamp_tall(Some(900.0), 640.0), 900.0);
    }
}
