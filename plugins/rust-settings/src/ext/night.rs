//! Night Light gamma ramp calculation and display calibration helper.

use crate::sys::{self, wide};
use std::{ptr::null, time::Duration};
use windows_sys::Win32::{Foundation::*, System::Registry::HKEY_CURRENT_USER};

pub const NIGHT: &str = r"Software\WinRust\NightLight";
use winrust_common::startup::RUN_KEY as RUN;

/// The strengths on offer: Kelvin (0 = off).
pub const NIGHT_STEPS: [u32; 6] = [0, 5500, 4800, 4200, 3600, 2500];

pub fn night_kelvin() -> u32 {
    sys::dword(HKEY_CURRENT_USER, NIGHT, "Kelvin").unwrap_or(0)
}

pub fn night_text() -> String {
    match night_kelvin() {
        0 => t!("Выкл.", "Off", ar: "إيقاف", ja: "オフ", pt: "Desligado", zh: "关", es: "Desactivado", de: "Aus", fr: "Désactivé", tr: "Kapalı", tw: "關閉", uk: "Вимк.", it: "Disattivato").into(),
        k => format!("{k} K"),
    }
}

/// Switches the filter: the helper starts (and starts with Windows) while it is on, and puts the colours back when it is off.
pub fn set_night(k: u32) {
    sys::set_hkcu_dword(NIGHT, "Kelvin", k);
    if k > 0 {
        // the strength chosen last: the bar's Night light tile turns the filter back on at it, not at a fixed 4800 K
        sys::set_hkcu_dword(NIGHT, "LastKelvin", k);
        if let Ok(exe) = std::env::current_exe() {
            sys::set_hkcu_string(RUN, "WinRustNightLight", &format!("\"{}\" --nightlight", exe.display()));
            use std::os::windows::process::CommandExt;
            let _ = std::process::Command::new(exe).arg("--nightlight").creation_flags(0x0800_0000).spawn();
        }
    } else {
        sys::set_hkcu_string(RUN, "WinRustNightLight", "");
    }
}

/// Red, green and blue gains (0..=1) of a colour temperature (Tanner Helland's approximation, relative to a 6500 K screen).
pub fn gains(kelvin: u32) -> [f32; 3] {
    let t = kelvin.clamp(1000, 6500) as f32 / 100.0;
    let r = if t <= 66.0 { 255.0 } else { 329.698_73 * (t - 60.0).powf(-0.133_204_76) };
    let g = if t <= 66.0 { 99.470_8 * t.ln() - 161.119_57 } else { 288.122_17 * (t - 60.0).powf(-0.075_514_85) };
    let b = if t >= 66.0 { 255.0 } else if t <= 19.0 { 0.0 } else { 138.517_73 * (t - 10.0).ln() - 305.044_8 };
    [r, g, b].map(|c| (c / 255.0).clamp(0.0, 1.0))
}

pub(super) fn ramp(k: u32) -> [[u16; 256]; 3] {
    ramp_toward(k, 1.0)
}

/// `k`'s ramp taken only `share` (0..=1) of the way from neutral.
pub(super) fn ramp_toward(k: u32, share: f32) -> [[u16; 256]; 3] {
    let g = if k == 0 { [1.0; 3] } else { gains(k).map(|c| 1.0 - share * (1.0 - c)) };
    let mut r = [[0u16; 256]; 3];
    for (c, ch) in r.iter_mut().enumerate() {
        for (i, v) in ch.iter_mut().enumerate() {
            *v = (i as f32 * 257.0 * g[c]).round() as u16;
        }
    }
    r
}

type GammaRamp = [[u16; 256]; 3];
type DisplayName = [u16; 32];
type Ramp = GammaRamp;

pub(super) fn neutral() -> Ramp {
    std::array::from_fn(|_| std::array::from_fn(|i| i as u16 * 257))
}

/// The display's calibration `base` with the gains already in `r` (a ramp made from neutral).
pub(super) fn calibrated(base: &Ramp, r: &GammaRamp) -> GammaRamp {
    std::array::from_fn(|c| std::array::from_fn(|i| (u32::from(base[c][i]) * u32::from(r[c][i]) / (i as u32 * 257).max(1)).min(65535) as u16))
}

/// The ramps the displays had before the filter, by device name. Kept in a file while the filter is on: a helper that was
/// killed (or a shutdown) leaves it, and the next one must not take a filtered ramp for the calibration.
pub(super) struct Base(pub(super) Vec<([u16; 32], Ramp)>);

const BASE_ENTRY: usize = 32 + 3 * 256; // u16s

impl Base {
    fn file() -> Option<std::path::PathBuf> {
        Some(std::path::PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join(r"WinRust\gamma-base.bin"))
    }

    fn load() -> Base {
        let bytes = Self::file().and_then(|f| std::fs::read(f).ok()).unwrap_or_default();
        Self::parse(&bytes)
    }

    pub(super) fn parse(bytes: &[u8]) -> Base {
        let words: Vec<u16> = bytes.chunks_exact(2).map(|b| u16::from_le_bytes([b[0], b[1]])).collect();
        Base(words.chunks_exact(BASE_ENTRY).map(|e| (std::array::from_fn(|i| e[i]), std::array::from_fn(|c| std::array::from_fn(|i| e[32 + c * 256 + i])))).collect())
    }

    pub(super) fn bytes(&self) -> Vec<u8> {
        self.0.iter().flat_map(|(name, r)| name.iter().chain(r.iter().flatten())).flat_map(|w| w.to_le_bytes()).collect()
    }

    /// The ramp of a display; one not seen yet is read from the screen (before the filter touches it) and remembered.
    fn of(&mut self, name: &[u16; 32], dc: windows_sys::Win32::Graphics::Gdi::HDC) -> Ramp {
        if let Some(e) = self.0.iter().find(|e| e.0 == *name) {
            return e.1;
        }
        let mut r = [[0u16; 256]; 3];
        let read = unsafe { windows_sys::Win32::UI::ColorSystem::GetDeviceGammaRamp(dc, r.as_mut_ptr() as _) } != 0;
        if !read || r[0][255] == 0 {
            r = neutral();
        }
        self.0.push((*name, r));
        if let Some(f) = Self::file() {
            let _ = f.parent().map(std::fs::create_dir_all);
            let _ = std::fs::write(f, self.bytes());
        }
        r
    }
}


/// Calls `f` with the device name and context of each display on the desktop.
fn each_display(mut f: impl FnMut(DisplayName, windows_sys::Win32::Graphics::Gdi::HDC)) {
    use windows_sys::Win32::Graphics::Gdi::*;
    for i in 0.. {
        let mut dd: DISPLAY_DEVICEW = unsafe { std::mem::zeroed() };
        dd.cb = size_of::<DISPLAY_DEVICEW>() as u32;
        if unsafe { EnumDisplayDevicesW(null(), i, &mut dd, 0) } == 0 {
            break;
        }
        if dd.StateFlags & DISPLAY_DEVICE_ATTACHED_TO_DESKTOP == 0 {
            continue;
        }
        unsafe {
            let dc = CreateDCW(wide("DISPLAY").as_ptr(), dd.DeviceName.as_ptr(), null(), null());
            if !dc.is_null() {
                f(dd.DeviceName, dc);
                DeleteDC(dc);
            }
        }
    }
}

/// Try the requested ramp, then back off to the strongest reported successful ramp if rejected.
fn apply_ramp(base: &Ramp, k: u32, write: &mut impl FnMut(&GammaRamp) -> bool) -> Option<GammaRamp> {
    let r = calibrated(base, &ramp(k));
    if write(&r) {
        return Some(r);
    }
    if k == 0 {
        return None;
    }
    let (mut lo, mut hi) = (0.0f32, 1.0f32);
    for _ in 0..7 {
        let mid = (lo + hi) / 2.0;
        if write(&calibrated(base, &ramp_toward(k, mid))) { lo = mid } else { hi = mid }
    }
    let accepted = calibrated(base, &ramp_toward(k, lo));
    write(&accepted).then_some(accepted)
}

#[derive(Default)]
struct DisplayRamp {
    /// the calibration read before the filter; none = neutral
    base: Option<Ramp>,
    kelvin: Option<u32>,
    written: Option<GammaRamp>,
    shown: Option<GammaRamp>,
    attempted: Duration,
}

impl DisplayRamp {
    fn update(&mut self, k: u32, now: Duration, mut read: impl FnMut() -> Option<GammaRamp>, mut write: impl FnMut(&GammaRamp) -> bool) {
        let before = read();
        let changed = self.kelvin != Some(k);
        if !changed {
            let retry = now.saturating_sub(self.attempted) >= Duration::from_secs(3);
            let needs_write = if self.written.is_none() {
                retry // If the driver rejected even neutral, retry at the slow cadence.
            } else {
                match (self.shown, before) {
                    (Some(shown), Some(current)) => shown != current,
                    _ => retry,
                }
            };
            if !needs_write {
                return;
            }
            if let Some(r) = &self.written {
                if write(r) {
                    self.shown = confirmed_ramp(before, read(), r);
                    self.attempted = now;
                    return;
                }
            }
        }
        self.kelvin = Some(k);
        self.attempted = now;
        self.written = apply_ramp(&self.base.unwrap_or_else(neutral), k, &mut write);
        self.shown = self.written.as_ref().and_then(|r| confirmed_ramp(before, read(), r));
    }
}

/// A successful setter can silently leave the prior ramp unchanged. Accept a
/// changed readback (the driver may round it) or an exact match, but retry
/// an unconfirmed write at the slow cadence.
fn confirmed_ramp(before: Option<GammaRamp>, after: Option<GammaRamp>, requested: &GammaRamp) -> Option<GammaRamp> {
    after.filter(|shown| shown == requested || before.is_some_and(|previous| previous != *shown))
}

/// The helper process keeps the filter on, using remembered ramps to recover after resets without visibly probing
/// again. It leaves with normal colours when the setting is turned off. A second copy exits at once.
pub fn night_helper() {
    use windows_sys::Win32::System::Threading::CreateMutexW;
    unsafe {
        let m = CreateMutexW(null(), 0, wide("WinRustNightLight").as_ptr());
        if m.is_null() || GetLastError() == ERROR_ALREADY_EXISTS {
            return;
        }
    }
    use std::collections::BTreeMap;
    use windows_sys::Win32::UI::ColorSystem::{GetDeviceGammaRamp, SetDeviceGammaRamp};
    let start = std::time::Instant::now();
    let mut displays = BTreeMap::<DisplayName, DisplayRamp>::new();
    let mut base = Base::load();
    loop {
        let k = night_kelvin();
        let now = start.elapsed();
        let mut connected = Vec::new();
        each_display(|name, dc| {
            connected.push(name);
            displays.entry(name).or_insert_with(|| DisplayRamp { base: Some(base.of(&name, dc)), ..Default::default() }).update(
                k,
                now,
                || unsafe {
                    let mut r = [[0u16; 256]; 3];
                    (GetDeviceGammaRamp(dc, r.as_mut_ptr() as _) != 0).then_some(r)
                },
                |r| unsafe { SetDeviceGammaRamp(dc, r.as_ptr() as _) != 0 },
            );
        });
        displays.retain(|name, _| connected.contains(name));
        if k == 0 {
            // the calibration is back on screen: the next start reads it again
            let _ = Base::file().map(std::fs::remove_file);
            return;
        }
        std::thread::sleep(Duration::from_millis(250));
    }
}

#[cfg(test)]
mod night_ramp_tests {
    use super::*;
    use std::cell::RefCell;

    struct Driver {
        current: GammaRamp,
        minimum_blue: u16,
        readable: bool,
        ignores_writes: bool,
        writes: Vec<GammaRamp>,
    }

    impl Driver {
        fn new(minimum_blue: u16, readable: bool) -> Self {
            Self { current: ramp(0), minimum_blue, readable, ignores_writes: false, writes: vec![] }
        }

        fn tick(driver: &RefCell<Self>, state: &mut DisplayRamp, k: u32, elapsed_ms: u64) {
            state.update(
                k,
                Duration::from_millis(elapsed_ms),
                || {
                    let d = driver.borrow();
                    d.readable.then_some(d.current)
                },
                |r| {
                    let mut d = driver.borrow_mut();
                    d.writes.push(*r);
                    if r[2][255] < d.minimum_blue {
                        return false;
                    }
                    if d.ignores_writes {
                        return true;
                    }
                    d.current = *r;
                    // Some drivers round the value they accepted.
                    d.current[2][255] &= !1;
                    true
                },
            );
        }
    }

    #[test]
    fn stable_readable_display_does_not_spend_each_tick_probing_and_resets_reuse_one_write() {
        let driver = RefCell::new(Driver::new(32859, true));
        let mut state = DisplayRamp::default();
        Driver::tick(&driver, &mut state, 2500, 0);
        assert_eq!(driver.borrow().writes.len(), 9);
        assert_eq!([driver.borrow().current[1][255], driver.borrow().current[2][255]], [48584, 32860]);
        let cached = state.written.unwrap();
        driver.borrow_mut().writes.clear();
        for elapsed_ms in (250..=30_000).step_by(250) {
            Driver::tick(&driver, &mut state, 2500, elapsed_ms);
        }
        assert!(driver.borrow().writes.is_empty());
        driver.borrow_mut().current = ramp(0);
        Driver::tick(&driver, &mut state, 2500, 30_250);
        assert_eq!(driver.borrow().writes.as_slice(), &[cached]);
    }

    #[test]
    fn unreadable_display_retries_the_cached_ramp_and_does_not_touch_a_readable_neighbor() {
        let left = RefCell::new(Driver::new(32859, true));
        let right = RefCell::new(Driver::new(32859, false));
        let (mut l, mut r) = (DisplayRamp::default(), DisplayRamp::default());
        Driver::tick(&left, &mut l, 2500, 0);
        Driver::tick(&right, &mut r, 2500, 0);
        left.borrow_mut().writes.clear();
        right.borrow_mut().writes.clear();
        Driver::tick(&left, &mut l, 2500, 2999);
        Driver::tick(&right, &mut r, 2500, 2999);
        assert!(right.borrow().writes.is_empty());
        Driver::tick(&left, &mut l, 2500, 3000);
        Driver::tick(&right, &mut r, 2500, 3000);
        assert!(left.borrow().writes.is_empty());
        assert_eq!(right.borrow().writes.as_slice(), &[r.written.unwrap()]);
    }

    #[test]
    fn silent_success_uses_slow_cached_retry_until_readback_confirms_the_change() {
        let driver = RefCell::new(Driver::new(32859, true));
        driver.borrow_mut().ignores_writes = true;
        let mut state = DisplayRamp::default();
        Driver::tick(&driver, &mut state, 2500, 0);
        let cached = state.written.unwrap();
        assert!(state.shown.is_none());
        driver.borrow_mut().writes.clear();
        for elapsed in (250..3000).step_by(250) {
            Driver::tick(&driver, &mut state, 2500, elapsed);
        }
        assert!(driver.borrow().writes.is_empty());
        Driver::tick(&driver, &mut state, 2500, 3000);
        assert_eq!(driver.borrow().writes.as_slice(), &[cached]);
        assert!(state.shown.is_none());
        driver.borrow_mut().ignores_writes = false;
        Driver::tick(&driver, &mut state, 2500, 6000);
        assert_eq!(driver.borrow().writes.as_slice(), &[cached, cached]);
        assert_eq!(state.shown, Some(driver.borrow().current));
        Driver::tick(&driver, &mut state, 2500, 9000);
        assert_eq!(driver.borrow().writes.as_slice(), &[cached, cached]);
    }

    #[test]
    fn rejected_cached_ramp_is_reprobed_and_strength_changes_use_fresh_ramps() {
        let driver = RefCell::new(Driver::new(32859, true));
        let mut state = DisplayRamp::default();
        Driver::tick(&driver, &mut state, 2500, 0);
        {
            let mut d = driver.borrow_mut();
            d.minimum_blue = 40_000;
            d.current = ramp(0);
            d.writes.clear();
        }
        Driver::tick(&driver, &mut state, 2500, 250);
        assert_eq!(driver.borrow().writes.len(), 10);
        assert!(state.written.unwrap()[2][255] >= 40_000);
        driver.borrow_mut().writes.clear();
        Driver::tick(&driver, &mut state, 5500, 500);
        Driver::tick(&driver, &mut state, 0, 750);
        assert_eq!(driver.borrow().writes.as_slice(), &[ramp(5500), ramp(0)]);
    }
}

// ---- installed programs ----
