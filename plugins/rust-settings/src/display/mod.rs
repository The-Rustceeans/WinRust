//! Displays: resolution, refresh rate, orientation through ChangeDisplaySettingsExW, scale and HDR through DisplayConfig, and the
//! multi-display parts (which display the rows act on, extend/duplicate/one screen only, which display is the main one).
//! A change is applied as a temporary mode first (CDS_FULLSCREEN: not saved, undone when the process ends); the caller keeps it
//! with `apply(.., true)` after the user confirms, or goes back with `revert()` (which also undoes a screen-mode change).
use std::{
    cell::Cell,
    ptr::{null, null_mut},
};
use windows_sys::Win32::Graphics::Gdi::*;

mod arrange;
mod config;
mod refresh;

pub use arrange::{Mon, layout, move_monitor, snap};
pub use config::{Topo, connected, handle, hdr, internal, preferred, scale, scales, set_hdr, set_scale_index, set_topology_to, topology};
use config::{friendly_name, refresh_rate_for, selected_path, set_scale_rel, set_topology};


#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Mode {
    pub w: u32,
    pub h: u32,
    pub hz: u32,
}

thread_local! {
    static SEL: Cell<usize> = const { Cell::new(0) }; // which attached display the rows act on
    pub(super) static PREV_TOPO: Cell<Option<i32>> = const { Cell::new(None) }; // the screen mode before a change that is not confirmed yet
    pub(super) static PREV_SCALE: Cell<Option<i32>> = const { Cell::new(None) }; // the scale step before an unconfirmed scale change
}

pub(super) type Name = [u16; 32];

/// Every display attached to the desktop: its GDI name and whether it is the main one.
pub(super) fn attached() -> Vec<(Name, bool)> {
    let mut out = vec![];
    for i in 0.. {
        let mut dd: DISPLAY_DEVICEW = unsafe { std::mem::zeroed() };
        dd.cb = size_of::<DISPLAY_DEVICEW>() as u32;
        if unsafe { EnumDisplayDevicesW(null(), i, &mut dd, 0) } == 0 {
            break;
        }
        if dd.StateFlags & DISPLAY_DEVICE_ATTACHED_TO_DESKTOP != 0 {
            out.push((dd.DeviceName, dd.StateFlags & DISPLAY_DEVICE_PRIMARY_DEVICE != 0));
        }
    }
    out
}

/// The selected display (the first one when the selection points past the last, e.g. after unplugging).
pub(super) fn selected() -> Option<(Name, bool)> {
    let a = attached();
    let n = a.len();
    a.into_iter().nth(SEL.get() % n.max(1))
}

/// Name for the Win32 calls: None (= the main display) for the main one, so a single-display PC behaves exactly as before.
fn dev() -> Option<Name> {
    selected().filter(|s| !s.1).map(|s| s.0)
}

fn dev_ptr(n: &Option<Name>) -> *const u16 {
    n.as_ref().map_or(null(), |n| n.as_ptr())
}

pub(super) fn name_text(n: &[u16]) -> String {
    String::from_utf16_lossy(n).trim_end_matches('\0').to_string()
}

/// (number of the selected display, how many there are, its name, is it the main one)
pub fn monitor_info() -> Option<(usize, usize, String, bool)> {
    let total = attached().len();
    let (name, primary) = selected()?;
    let label = selected_path().and_then(|p| friendly_name(&p)).unwrap_or_default();
    // no EDID name (a laptop's own panel often has none): a plain name instead of "\\.\DISPLAY1"
    let fallback = || if primary && total == 1 { winrust_common::t!("Встроенный экран", "Built-in display", ar: "الشاشة المدمجة", ja: "内蔵ディスプレイ", pt: "Tela integrada", zh: "内置显示器", es: "Pantalla integrada", de: "Integrierter Bildschirm", fr: "Écran intégré", tr: "Yerleşik ekran", tw: "內建顯示器", uk: "Вбудований екран", it: "Schermo integrato").to_string() } else { winrust_common::tf!("Дисплей {}", "Display {}", ar: "الشاشة {}", ja: "ディスプレイ {}", pt: "Tela {}", zh: "显示器 {}", es: "Pantalla {}", de: "Bildschirm {}", fr: "Écran {}", tr: "Ekran {}", tw: "顯示器 {}", uk: "Дисплей {}", it: "Schermo {}", name_text(&name).trim_start_matches(r"\\.\DISPLAY")) };
    Some((SEL.get() % total.max(1) + 1, total, if label.is_empty() { fallback() } else { label }, primary))
}

/// "1 · DELL U2720Q" for each attached display, for a picker.
pub fn monitor_names() -> Vec<String> {
    let keep = SEL.get();
    let v = (0..attached().len()).map(|i| {
        SEL.set(i);
        monitor_info().map_or(format!("{}", i + 1), |m| format!("{} · {}", i + 1, m.2))
    }).collect();
    SEL.set(keep);
    v
}

/// The monitor device path of the selected display (see `winrust_common::bar_displays`); None for the main display.
pub fn selected_key() -> Option<String> {
    selected().filter(|s| !s.1).and_then(|s| winrust_common::bar_displays::monitor_key(&s.0))
}

/// Index of the display the rows act on.
pub fn selected_index() -> usize {
    SEL.get() % attached().len().max(1)
}

pub fn select_monitor(i: usize) {
    SEL.set(i);
}

pub(super) fn blank() -> DEVMODEW {
    let mut d: DEVMODEW = unsafe { std::mem::zeroed() };
    d.dmSize = size_of::<DEVMODEW>() as u16;
    d
}

fn mode_of(d: &DEVMODEW) -> Mode {
    Mode { w: d.dmPelsWidth, h: d.dmPelsHeight, hz: d.dmDisplayFrequency }
}

/// The selected display's current settings, with its position.
fn current_dm() -> Option<DEVMODEW> {
    let mut d = blank();
    (unsafe { EnumDisplaySettingsW(dev_ptr(&dev()), ENUM_CURRENT_SETTINGS, &mut d) } != 0).then_some(d)
}

pub fn current() -> Option<Mode> {
    let sel = selected();
    let dev = sel.filter(|s| !s.1).map(|s| s.0);
    let mut d = blank();
    if unsafe { EnumDisplaySettingsW(dev_ptr(&dev), ENUM_CURRENT_SETTINGS, &mut d) } == 0 {
        return None;
    }
    let mut m = mode_of(&d);
    if let Some((name, _)) = sel
        && let Some(rate) = refresh_rate_for(&name)
        && refresh::needs_override(m.hz, rate)
    {
        let avail = rates(&modes_for(&dev), m.w, m.h);
        m.hz = refresh::resolve_refresh_hz(m.hz, Some(rate), &avail);
    }
    Some(m)
}

fn modes_for(name: &Option<Name>) -> Vec<Mode> {
    let mut out = vec![];
    for i in 0.. {
        let mut d = blank();
        if unsafe { EnumDisplaySettingsW(dev_ptr(name), i, &mut d) } == 0 {
            break;
        }
        let m = mode_of(&d);
        if d.dmBitsPerPel == 32 && m.hz > 1 && !out.contains(&m) {
            out.push(m);
        }
    }
    out
}

/// Every 32-bit mode the display reports, once each.
pub fn modes() -> Vec<Mode> {
    modes_for(&dev())
}

/// The wanted rate when the resolution has it, else its highest.
fn pick_hz(avail: &[u32], want: u32) -> u32 {
    if avail.contains(&want) { want } else { avail.iter().copied().max().unwrap_or(want) }
}

fn rates(modes: &[Mode], w: u32, h: u32) -> Vec<u32> {
    let mut v: Vec<u32> = modes.iter().filter(|m| (m.w, m.h) == (w, h)).map(|m| m.hz).collect();
    v.sort_unstable();
    v
}

/// Every resolution the display has, largest first.
pub fn resolutions(modes: &[Mode]) -> Vec<(u32, u32)> {
    let mut res: Vec<(u32, u32)> = modes.iter().map(|m| (m.w, m.h)).collect();
    res.sort_unstable_by_key(|&(w, h)| std::cmp::Reverse((w as u64 * h as u64, w)));
    res.dedup();
    res
}

/// The mode for resolution `w` x `h`, keeping the current refresh rate when it exists there (else its highest).
pub fn with_res(modes: &[Mode], cur: Mode, w: u32, h: u32) -> Mode {
    Mode { w, h, hz: pick_hz(&rates(modes, w, h), cur.hz) }
}

/// The refresh rates of the current resolution, lowest first.
pub fn rates_at(modes: &[Mode], cur: Mode) -> Vec<u32> {
    rates(modes, cur.w, cur.h)
}

/// 0 = landscape, 1 = portrait (90), 2 = landscape flipped, 3 = portrait flipped.
pub fn orientation() -> Option<u32> {
    current_dm().map(|d| unsafe { d.Anonymous1.Anonymous2.dmDisplayOrientation })
}

/// Turns the display to orientation `o` (0..3, see `orientation`); `save` as in `apply`.
pub fn set_orientation(o: u32, save: bool) -> bool {
    let Some(mut d) = current_dm() else { return false };
    if (unsafe { d.Anonymous1.Anonymous2.dmDisplayOrientation } ^ o) & 1 == 1 {
        (d.dmPelsWidth, d.dmPelsHeight) = (d.dmPelsHeight, d.dmPelsWidth); // landscape <-> portrait swaps width and height
    }
    d.Anonymous1.Anonymous2.dmDisplayOrientation = o % 4;
    d.dmFields = DM_PELSWIDTH | DM_PELSHEIGHT | DM_DISPLAYORIENTATION | DM_POSITION;
    change(&d, save)
}

/// The test run refuses a mode the driver cannot set before anything on the screen changes.
fn change(d: &DEVMODEW, save: bool) -> bool {
    let name = dev_ptr(&dev());
    unsafe {
        ChangeDisplaySettingsExW(name, d, null_mut(), CDS_TEST, null()) == DISP_CHANGE_SUCCESSFUL
            && ChangeDisplaySettingsExW(name, d, null_mut(), if save { CDS_UPDATEREGISTRY } else { CDS_FULLSCREEN }, null()) == DISP_CHANGE_SUCCESSFUL
    }
}

/// `save` = false: temporary; true: written to the registry (keeps after a restart; also confirms a screen-mode change).
/// The orientation and the position stay as they are now.
pub fn apply(m: Mode, save: bool) -> bool {
    if save {
        PREV_TOPO.set(None);
    }
    let Some(mut d) = current_dm() else { return false };
    (d.dmPelsWidth, d.dmPelsHeight, d.dmDisplayFrequency, d.dmFields) = (m.w, m.h, m.hz, DM_PELSWIDTH | DM_PELSHEIGHT | DM_DISPLAYFREQUENCY | DM_DISPLAYORIENTATION | DM_POSITION);
    change(&d, save)
}

/// Back to the saved mode (and the screen mode / scale from before an unconfirmed change).
pub fn revert() {
    unsafe { ChangeDisplaySettingsExW(null(), null(), null_mut(), 0, null()) };
    if let Some(t) = PREV_TOPO.take() {
        set_topology(t);
    }
    if let Some(rel) = PREV_SCALE.take() {
        set_scale_rel(rel);
    }
}

/// Keeps the scale of a change the user confirmed: it is no longer put back by `revert`.
pub fn keep_scale() {
    PREV_SCALE.set(None);
}



/// Makes the selected display the main one: the others move so that it sits at (0, 0), as Windows' own Settings does.
pub fn make_primary() -> bool {
    let Some((name, primary)) = selected() else { return false };
    if primary {
        return false;
    }
    let get = |n: &Name| {
        let mut d = blank();
        (unsafe { EnumDisplaySettingsW(n.as_ptr(), ENUM_CURRENT_SETTINGS, &mut d) } != 0).then_some(d)
    };
    let Some(me) = get(&name) else { return false };
    let (ox, oy) = unsafe { (me.Anonymous1.Anonymous2.dmPosition.x, me.Anonymous1.Anonymous2.dmPosition.y) };
    // moves that Windows refuses are found out first: queued (CDS_NORESET) changes cannot be taken back
    let mut moves = vec![];
    for (n, _) in attached() {
        let Some(mut d) = get(&n) else { return false };
        unsafe {
            d.Anonymous1.Anonymous2.dmPosition.x -= ox;
            d.Anonymous1.Anonymous2.dmPosition.y -= oy;
        }
        d.dmFields = DM_POSITION;
        let flags = CDS_UPDATEREGISTRY | CDS_NORESET | if n == name { CDS_SET_PRIMARY } else { 0 };
        if unsafe { ChangeDisplaySettingsExW(n.as_ptr(), &d, null_mut(), CDS_TEST, null()) } != DISP_CHANGE_SUCCESSFUL {
            return false;
        }
        moves.push((n, d, flags));
    }
    for (n, d, flags) in &moves {
        unsafe { ChangeDisplaySettingsExW(n.as_ptr(), d, null_mut(), *flags, null()) };
    }
    unsafe { ChangeDisplaySettingsExW(null(), null(), null_mut(), 0, null()) == DISP_CHANGE_SUCCESSFUL }
}


#[cfg(test)]
mod tests {
    use super::*;
    use super::config::percent;

    #[test]
    fn scale_steps_are_relative_to_the_recommended_one() {
        // a 1080p laptop: smallest step 100% (rel -1), recommended 125% (0), up to 200% (3)
        assert_eq!(percent(-1, -1), Some(100));
        assert_eq!(percent(-1, 0), Some(125));
        assert_eq!(percent(-1, 3), Some(200));
        assert_eq!(percent(-1, 99), None);
    }

    #[test]
    fn screen_modes_map_to_windows_ids() {
        for t in Topo::ALL {
            assert_eq!(Topo::of(t.id()), Some(t));
        }
        assert_eq!(Topo::of(0), None);
    }

    #[test]
    #[ignore = "reads this machine's display; run with --ignored --nocapture"]
    fn live_primary_display() {
        println!("scale {:?}, hdr {:?}, monitor {:?}, topology {:?}, connected {}", scale(), hdr(), monitor_info(), topology(), connected());
    }

    const fn m(w: u32, h: u32, hz: u32) -> Mode {
        Mode { w, h, hz }
    }
    const ALL: [Mode; 5] = [m(1920, 1080, 60), m(1920, 1080, 144), m(1280, 720, 60), m(2560, 1440, 60), m(2560, 1440, 120)];

    #[test]
    fn resolutions_largest_first_keeping_the_rate() {
        assert_eq!(resolutions(&ALL), vec![(2560, 1440), (1920, 1080), (1280, 720)]);
        assert_eq!(with_res(&ALL, m(2560, 1440, 120), 1920, 1080), m(1920, 1080, 144)); // no 120 Hz at 1080p: its highest
        assert_eq!(with_res(&ALL, m(1920, 1080, 60), 2560, 1440), m(2560, 1440, 60));
        assert!(resolutions(&[]).is_empty());
    }

    #[test]
    fn refresh_rates_of_the_current_resolution() {
        assert_eq!(rates_at(&ALL, m(1920, 1080, 60)), vec![60, 144]);
        assert_eq!(rates_at(&ALL, m(1280, 720, 60)), vec![60]);
    }

    #[test]
    fn with_res_preserves_reconciled_vrr_refresh_rate() {
        let modes = [
            m(2560, 1440, 60),
            m(2560, 1440, 120),
            m(2560, 1440, 165),
            m(1920, 1080, 60),
            m(1920, 1080, 120),
            m(1920, 1080, 165),
        ];
        let avail = rates(&modes, 2560, 1440);
        let cur = Mode { w: 2560, h: 1440, hz: refresh::resolve_refresh_hz(60, Some((120_000, 1_000)), &avail) };
        assert_eq!(cur, m(2560, 1440, 120));
        assert_eq!(with_res(&modes, cur, 1920, 1080), m(1920, 1080, 120));
    }

    #[test]
    fn live_display_current_and_displayconfig_refresh_smoke() {
        let Some((name, _)) = selected() else { return };
        if let Some(m) = current() {
            assert!(m.w > 0 && m.h > 0 && m.hz > 1, "unexpected current mode: {m:?}");
        }
        if let Some((num, den)) = refresh_rate_for(&name) {
            assert!(refresh::valid_rational(num, den), "invalid DisplayConfig rational: {num}/{den}");
        }
    }
}
