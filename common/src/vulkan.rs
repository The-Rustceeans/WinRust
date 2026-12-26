//! Some Vulkan drivers crash while Oxid's glass is drawn (an old Intel igvk64.dll, #1727). A crash in a driver ends the
//! program, and again at the next start. So the driver's file is written down as the program goes, and as long as that
//! file is there the glass is drawn without Vulkan. A new driver has a file of its own: Vulkan gets another try.
//! Intel's drivers that are known to crash are left out from the first start on: there the first crash already ended the bar.
use std::{ffi::c_void, os::windows::ffi::OsStrExt, path::PathBuf, ptr::{null, null_mut}, sync::OnceLock};
use windows_sys::Win32::Foundation::{CloseHandle, GENERIC_WRITE, INVALID_HANDLE_VALUE};
use windows_sys::Win32::Storage::FileSystem::{CREATE_ALWAYS, CreateFileW, FILE_ATTRIBUTE_NORMAL, WriteFile};
use windows_sys::Win32::System::Diagnostics::Debug::{EXCEPTION_CONTINUE_SEARCH, EXCEPTION_POINTERS, SetUnhandledExceptionFilter};
use windows_sys::Win32::System::LibraryLoader::{GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS, GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT, GetModuleFileNameW, GetModuleHandleExW, GetProcAddress};

static NOTE: OnceLock<Vec<u16>> = OnceLock::new(); // the note's path, made in advance: a crashed program must not allocate

/// The newest Intel driver reported to crash (#875); 26.20.100.7985 (#1727) and 27.20.100.9664 do too, 32.0.101.7095 does not.
const INTEL_CRASHES: [u32; 4] = [31, 0, 101, 1999];
/// The display adapters' drivers, a subkey each.
const DISPLAY: &str = r"HKLM\SYSTEM\CurrentControlSet\Control\Class\{4d36e968-e325-11ce-bfc1-08002be10318}";

/// Draw without Vulkan: its driver crashed one of our programs before, or is one of Intel's that are known to. From here on
/// this program is watched for such a crash too. Reads a file and the registry; call it before the GPU is started.
pub fn avoid() -> bool {
    crashed() || old_intel() // `crashed` first: it also starts the watch
}

/// An Intel driver no newer than the last one known to crash is installed. Asked of the registry: the driver is not loaded.
fn old_intel() -> bool {
    use crate::reg;
    reg::subkeys(DISPLAY).iter().any(|k| {
        let key = format!(r"{DISPLAY}\{k}");
        let file = reg::get_text(&key, "VulkanDriverName").or_else(|| reg::get_multi(&key, "VulkanDriverName").into_iter().next());
        file.zip(reg::get_text(&key, "DriverVersion")).is_some_and(|(f, v)| intel_crashes(&f, &v))
    })
}

/// `file`: the driver's Vulkan manifest, `...\igvk64.json` for Intel's; `version`: as in Device Manager, "31.0.101.1999".
fn intel_crashes(file: &str, version: &str) -> bool {
    let name = file.rsplit(['\\', '/']).next().unwrap_or_default();
    let parts: Option<Vec<u32>> = version.trim().split('.').map(|p| p.parse().ok()).collect();
    name.eq_ignore_ascii_case("igvk64.json") && parts.is_some_and(|p| p.len() == 4 && p[..] <= INTEL_CRASHES[..])
}

/// A Vulkan driver that is still installed crashed one of our programs. Starts the watch for the next such crash.
fn crashed() -> bool {
    let Some(base) = std::env::var_os("LOCALAPPDATA") else { return false };
    let dir = PathBuf::from(base).join("WinRust");
    let _ = std::fs::create_dir_all(&dir);
    let note = dir.join("vulkan-crash.txt");
    if NOTE.set(note.as_os_str().encode_wide().chain([0]).collect()).is_ok() {
        unsafe { SetUnhandledExceptionFilter(Some(on_crash)) };
    }
    std::fs::read(note).ok().and_then(|b| driver_in(&b)).is_some_and(|f| f.exists())
}

/// The driver a note names: its path in UTF-16.
fn driver_in(note: &[u8]) -> Option<PathBuf> {
    let units: Vec<u16> = note.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
    String::from_utf16(&units).ok().filter(|s| !s.is_empty()).map(PathBuf::from)
}

unsafe extern "system" fn on_crash(info: *const EXCEPTION_POINTERS) -> i32 {
    unsafe {
        let mut file = [0u16; 1024];
        let len = driver_at((*(*info).ExceptionRecord).ExceptionAddress, &mut file);
        if let (Some(note), 1..) = (NOTE.get(), len) {
            let h = CreateFileW(note.as_ptr(), GENERIC_WRITE, 0, null(), CREATE_ALWAYS, FILE_ATTRIBUTE_NORMAL, null_mut());
            if h != INVALID_HANDLE_VALUE {
                WriteFile(h, file.as_ptr().cast(), len * 2, &mut 0, null_mut());
                CloseHandle(h);
            }
        }
    }
    EXCEPTION_CONTINUE_SEARCH // Windows reports the crash and ends the program as ever
}

/// Puts the path of the Vulkan driver that `address` lies in into `file`, and says how long it is: 0 for any other code.
unsafe fn driver_at(address: *const c_void, file: &mut [u16]) -> u32 {
    unsafe {
        let mut module = null_mut();
        let flags = GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT;
        // every Vulkan driver exports this one for the loader (vulkan-1.dll)
        if GetModuleHandleExW(flags, address.cast(), &mut module) == 0 || GetProcAddress(module, c"vk_icdGetInstanceProcAddr".as_ptr().cast()).is_none() {
            return 0;
        }
        let len = GetModuleFileNameW(module, file.as_mut_ptr(), file.len() as u32);
        if len as usize >= file.len() { 0 } else { len } // cut off: no path to look for later
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_note_names_the_driver() {
        let path = r"C:\Windows\System32\DriverStore\FileRepository\iigd_dch.inf_amd64_59944c5032d36b90\igvk64.dll";
        let note: Vec<u8> = path.encode_utf16().flat_map(u16::to_le_bytes).collect();
        assert_eq!(driver_in(&note), Some(PathBuf::from(path)));
        assert_eq!(driver_in(b""), None);
        assert_eq!(driver_in(&[0x00, 0xD8]), None, "half a character");
    }

    #[test]
    fn intels_old_drivers_are_left_out() {
        let intel = r"C:\Windows\System32\DriverStore\FileRepository\iigd_dch.inf_amd64_59944c5032d36b90\igvk64.json";
        for v in ["26.20.100.7985", "27.20.100.9664", "31.0.101.1999"] {
            assert!(intel_crashes(intel, v), "{v} is known to crash");
        }
        for v in ["31.0.101.2000", "31.0.102.1", "32.0.101.7095"] {
            assert!(!intel_crashes(intel, v), "{v} is newer");
        }
        for v in ["", "31.0.101", "31.0.101.x", "31.0.101.1999.1"] {
            assert!(!intel_crashes(intel, v), "{v:?} is no version of a driver");
        }
        assert!(!intel_crashes(r"C:\Windows\System32\DriverStore\FileRepository\nv_dispi.inf_amd64_1\nv-vk64.json", "27.21.14.5671"), "not Intel's");
    }

    #[test]
    fn only_a_vulkan_driver_counts() {
        let mut file = [0u16; 1024];
        assert_eq!(unsafe { driver_at(driver_in as *const c_void, &mut file) }, 0, "our own code");
        assert_eq!(unsafe { driver_at(GetModuleHandleExW as *const c_void, &mut file) }, 0, "Windows' code");
        assert_eq!(unsafe { driver_at(null(), &mut file) }, 0, "no code at all");
    }
}
