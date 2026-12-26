//! Display brightness: the built-in panel through its video driver (`\\.\LCD`, what Windows' own slider talks to,
//! needing no admin rights and no WMI), and external monitors through DDC/CI (`dxva2`).
use std::ptr::{null, null_mut};
use windows_sys::Win32::{
    Devices::Display::{
        DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME, DISPLAYCONFIG_DEVICE_INFO_HEADER, DISPLAYCONFIG_MODE_INFO,
        DISPLAYCONFIG_OUTPUT_TECHNOLOGY_DISPLAYPORT_EMBEDDED, DISPLAYCONFIG_OUTPUT_TECHNOLOGY_INTERNAL,
        DISPLAYCONFIG_OUTPUT_TECHNOLOGY_LVDS, DISPLAYCONFIG_OUTPUT_TECHNOLOGY_UDI_EMBEDDED, DISPLAYCONFIG_PATH_INFO,
        DISPLAYCONFIG_SOURCE_DEVICE_NAME, DestroyPhysicalMonitors, DisplayConfigGetDeviceInfo,
        GetDisplayConfigBufferSizes, GetMonitorBrightness, GetNumberOfPhysicalMonitorsFromHMONITOR,
        GetPhysicalMonitorsFromHMONITOR, PHYSICAL_MONITOR, QDC_ONLY_ACTIVE_PATHS, QueryDisplayConfig,
        SetMonitorBrightness,
    },
    Foundation::{CloseHandle, ERROR_INSUFFICIENT_BUFFER, INVALID_HANDLE_VALUE},
    Graphics::Gdi::{GetMonitorInfoW, HMONITOR, MONITORINFO, MONITORINFOEXW},
    Storage::FileSystem::{CreateFileW, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING},
    System::{
        IO::DeviceIoControl,
        Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS},
    },
};

const QUERY: u32 = 0x23_0498; // IOCTL_VIDEO_QUERY_DISPLAY_BRIGHTNESS: answers (policy, AC %, DC %)
const SET: u32 = 0x23_049C; // IOCTL_VIDEO_SET_DISPLAY_BRIGHTNESS: takes the same three bytes (policy 3: both)

fn lcd_io(code: u32, input: Option<[u8; 3]>) -> Option<[u8; 3]> {
    let path: Vec<u16> = r"\\.\LCD".encode_utf16().chain([0]).collect();
    unsafe {
        let h = CreateFileW(path.as_ptr(), 0xC000_0000, FILE_SHARE_READ | FILE_SHARE_WRITE, null(), OPEN_EXISTING, 0, null_mut());
        if h == INVALID_HANDLE_VALUE {
            return None;
        }
        let (mut out, mut n) = ([0u8; 3], 0u32);
        let ok = match input {
            Some(i) => DeviceIoControl(h, code, i.as_ptr().cast(), 3, null_mut(), 0, &mut n, null_mut()),
            None => DeviceIoControl(h, code, null(), 0, out.as_mut_ptr().cast(), 3, &mut n, null_mut()),
        } != 0;
        CloseHandle(h);
        ok.then_some(out)
    }
}

/// The panel's level in percent and whether the PC is on AC power, read together so an AC/battery switch is not
/// mistaken for a manual brightness change.
pub fn panel_with_power() -> Option<(u8, bool)> {
    let mut s: SYSTEM_POWER_STATUS = unsafe { std::mem::zeroed() };
    let ac = unsafe { GetSystemPowerStatus(&mut s) } != 0 && s.ACLineStatus == 1;
    lcd_io(QUERY, None).map(|b| (if ac { b[1] } else { b[2] }, ac)).filter(|(v, _)| *v <= 100)
}

/// The panel's level in percent for the current power source.
pub fn panel() -> Option<u8> {
    panel_with_power().map(|(v, _)| v)
}

/// False when there is no such panel.
pub fn set_panel(percent: u8) -> bool {
    let v = percent.min(100);
    lcd_io(SET, Some([3, v, v])).is_some()
}

/// Maps a monitor's DDC/CI `(min, cur, max)` brightness range into `0..=100`.
pub fn ddc_percent(min: u32, cur: u32, max: u32) -> Option<u8> {
    (max > min).then(|| ((cur.clamp(min, max) - min) * 100 / (max - min)) as u8)
}

/// Maps a `0..=100` brightness percentage into a monitor's DDC/CI `(min, max)` range.
pub fn ddc_raw(min: u32, max: u32, percent: u8) -> Option<u32> {
    (max > min).then(|| min + (max - min) * u32::from(percent.min(100)) / 100)
}

/// Runs `f` with the first physical monitor behind `hmon` that responds to DDC/CI, and its `(min, cur, max)` range.
fn ddc<T>(hmon: isize, f: impl Fn(&PHYSICAL_MONITOR, (u32, u32, u32)) -> Option<T>) -> Option<T> {
    if hmon == 0 {
        return None;
    }
    unsafe {
        let (m, mut n) = (hmon as HMONITOR, 0);
        if GetNumberOfPhysicalMonitorsFromHMONITOR(m, &mut n) == 0 || n == 0 {
            return None;
        }
        let mut all = vec![std::mem::zeroed::<PHYSICAL_MONITOR>(); n as usize];
        if GetPhysicalMonitorsFromHMONITOR(m, n, all.as_mut_ptr()) == 0 {
            return None;
        }
        let r = all.iter().find_map(|pm| {
            let (mut min, mut cur, mut max) = (0, 0, 0);
            let h = std::ptr::addr_of!(pm.hPhysicalMonitor).read_unaligned();
            (GetMonitorBrightness(h, &mut min, &mut cur, &mut max) != 0).then(|| f(pm, (min, cur, max))).flatten()
        });
        DestroyPhysicalMonitors(n, all.as_ptr());
        r
    }
}

/// Reads an external monitor's brightness in `0..=100` via DDC/CI (`None` if unsupported).
pub fn monitor(hmon: isize) -> Option<u8> {
    ddc(hmon, |_, (min, cur, max)| ddc_percent(min, cur, max))
}

/// Sets an external monitor's brightness in `0..=100` via DDC/CI (`false` if unsupported).
pub fn set_monitor(hmon: isize, percent: u8) -> bool {
    ddc(hmon, |pm, (min, _, max)| unsafe {
        let raw = ddc_raw(min, max, percent)?;
        let h = std::ptr::addr_of!(pm.hPhysicalMonitor).read_unaligned();
        (SetMonitorBrightness(h, raw) != 0).then_some(())
    })
    .is_some()
}

/// Whether `hmon` is an internal laptop panel according to active DisplayConfig paths (`None` if unknown).
pub fn is_internal_monitor(hmon: isize) -> Option<bool> {
    if hmon == 0 {
        return None;
    }
    unsafe {
        let mut mi: MONITORINFOEXW = std::mem::zeroed();
        mi.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
        if GetMonitorInfoW(hmon as HMONITOR, &mut mi as *mut _ as *mut MONITORINFO) == 0 {
            return None;
        }
        for _ in 0..2 {
            let (mut np, mut nm) = (0u32, 0u32);
            if GetDisplayConfigBufferSizes(QDC_ONLY_ACTIVE_PATHS, &mut np, &mut nm) != 0 {
                return None;
            }
            let mut paths = vec![std::mem::zeroed::<DISPLAYCONFIG_PATH_INFO>(); np as usize];
            let mut modes = vec![std::mem::zeroed::<DISPLAYCONFIG_MODE_INFO>(); nm as usize];
            let err = QueryDisplayConfig(QDC_ONLY_ACTIVE_PATHS, &mut np, paths.as_mut_ptr(), &mut nm, modes.as_mut_ptr(), null_mut());
            if err == ERROR_INSUFFICIENT_BUFFER {
                continue;
            }
            if err != 0 {
                return None;
            }
            paths.truncate(np as usize);
            return paths.iter().find_map(|p| {
                let mut src: DISPLAYCONFIG_SOURCE_DEVICE_NAME = std::mem::zeroed();
                src.header = DISPLAYCONFIG_DEVICE_INFO_HEADER {
                    r#type: DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME,
                    size: size_of::<DISPLAYCONFIG_SOURCE_DEVICE_NAME>() as u32,
                    adapterId: p.sourceInfo.adapterId,
                    id: p.sourceInfo.id,
                };
                (DisplayConfigGetDeviceInfo(&mut src.header) == 0 && src.viewGdiDeviceName == mi.szDevice).then_some(matches!(
                    p.targetInfo.outputTechnology,
                    DISPLAYCONFIG_OUTPUT_TECHNOLOGY_INTERNAL
                        | DISPLAYCONFIG_OUTPUT_TECHNOLOGY_LVDS
                        | DISPLAYCONFIG_OUTPUT_TECHNOLOGY_DISPLAYPORT_EMBEDDED
                        | DISPLAYCONFIG_OUTPUT_TECHNOLOGY_UDI_EMBEDDED
                ))
            });
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::{ddc_percent, ddc_raw};

    #[test]
    fn ddc_percent_and_raw_convert_and_clamp() {
        assert_eq!(ddc_percent(0, 0, 100), Some(0));
        assert_eq!(ddc_percent(0, 72, 100), Some(72));
        assert_eq!(ddc_percent(10, 60, 110), Some(50));
        assert_eq!(ddc_percent(0, 999, 255), Some(100));
        assert_eq!(ddc_percent(20, 5, 100), Some(0));
        assert_eq!(ddc_percent(50, 50, 50), None);
        assert_eq!(ddc_percent(100, 50, 10), None);

        assert_eq!(ddc_raw(0, 100, 0), Some(0));
        assert_eq!(ddc_raw(0, 100, 50), Some(50));
        assert_eq!(ddc_raw(10, 110, 50), Some(60));
        assert_eq!(ddc_raw(0, 255, 100), Some(255));
        assert_eq!(ddc_raw(0, 255, 150), Some(255));
        assert_eq!(ddc_raw(0, 0, 50), None);
    }
}
