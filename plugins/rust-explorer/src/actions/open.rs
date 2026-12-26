//! Shortcut (`SLDF_RUNAS_USER`) detection and shell launch dispatch for `rust-explorer` (#3106).

use crate::*;
use std::io::Read;

/// MS-SHLLINK `ShellLinkHeader.HeaderSize` (76 bytes).
const SHELL_LINK_HEADER_SIZE: u32 = 0x0000_004C;
/// MS-SHLLINK `ShellLinkHeader.LinkCLSID` (`{00021401-0000-0000-C000-000000000046}`).
const SHELL_LINK_CLSID: [u8; 16] = [
    0x01, 0x14, 0x02, 0x00, 0x00, 0x00, 0x00, 0x00, 0xC0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46,
];
/// `SHELL_LINK_DATA_FLAGS::SLDF_RUNAS_USER` ("Run as administrator" in Shortcut → Advanced).
pub(crate) const SLDF_RUNAS_USER: u32 = 0x0000_2000;

/// True when `path` has the `.lnk` shortcut extension (ASCII case-insensitive).
pub(crate) fn is_lnk(path: &Path) -> bool {
    path.extension().is_some_and(|e| e.eq_ignore_ascii_case("lnk"))
}

/// True when `bytes` begins with a valid 76-byte MS-SHLLINK header whose `LinkFlags` has `SLDF_RUNAS_USER` set.
pub(crate) fn has_runas_flag(bytes: &[u8]) -> bool {
    if bytes.len() < SHELL_LINK_HEADER_SIZE as usize { return false; }
    let header_size = u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
    if header_size != SHELL_LINK_HEADER_SIZE || bytes[4..20] != SHELL_LINK_CLSID { return false; }
    let flags = u32::from_le_bytes([bytes[20], bytes[21], bytes[22], bytes[23]]);
    flags & SLDF_RUNAS_USER != 0
}

/// True when `path` is a `.lnk` file marked "Run as administrator" (`SLDF_RUNAS_USER`).
pub(crate) fn link_runas(path: &Path) -> bool {
    if !is_lnk(path) { return false; }
    let Ok(mut file) = exact::File::open(path) else { return false };
    let mut header = [0u8; SHELL_LINK_HEADER_SIZE as usize];
    file.read_exact(&mut header).is_ok() && has_runas_flag(&header)
}

/// How activating a file or `.lnk` shortcut should be dispatched.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum OpenPlan {
    /// Normal shortcut pointing to a directory: navigate inside rust-explorer / desktop folder handler (#2455).
    Folder(PathBuf),
    /// Shortcut with `SLDF_RUNAS_USER`: run through the Shell's default context-menu verb so UAC elevation
    /// and the shortcut's working directory, arguments, and window state are preserved (never explicit `"open"`).
    RunAs,
    /// Regular file or normal shortcut: `"open"` first (avoids Media Player's COM `"play"` default verb),
    /// falling back to the default verb when `"open"` is unavailable.
    Open,
}

/// Pure launch decision for `shell_open`.
pub(crate) fn plan_open(is_lnk: bool, run_as_admin: bool, folder_target: Option<PathBuf>) -> OpenPlan {
    if is_lnk && run_as_admin {
        OpenPlan::RunAs
    } else if is_lnk {
        match folder_target {
            Some(dir) => OpenPlan::Folder(dir),
            None => OpenPlan::Open,
        }
    } else {
        OpenPlan::Open
    }
}

/// Pure Shell verb strategy for launching a file or shortcut (with or without dropped-file arguments).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ShellVerbPlan {
    /// Invoke via `ShellExecuteExW(SEE_MASK_INVOKEIDLIST, lpVerb = NULL)` so the Shell honors `SLDF_RUNAS_USER`.
    LinkRunAs,
    /// Try explicit `"open"` first, falling back to `NULL` only when `try_default_verb` allows it.
    OpenThenDefault,
}

pub(crate) fn plan_shell_verb(is_lnk: bool, run_as_admin: bool) -> ShellVerbPlan {
    if is_lnk && run_as_admin { ShellVerbPlan::LinkRunAs } else { ShellVerbPlan::OpenThenDefault }
}

/// Whether to run the default verb after `ShellExecuteW` returned `r`, with the thread's last `error`.
pub(crate) fn try_default_verb(r: isize, error: u32) -> bool {
    r <= 32 && error != windows_sys::Win32::Foundation::ERROR_CANCELLED // declined UAC prompt: no means no
}

/// Whether to fall back after `ShellExecuteExW` returned `ok`, with the thread's last `error`.
pub(crate) fn try_fallback_after_ex(ok: bool, error: u32) -> bool {
    !ok && error != windows_sys::Win32::Foundation::ERROR_CANCELLED
}

/// Executes `path` via the Windows Shell on the caller's thread.
/// For `.lnk` shortcuts with `SLDF_RUNAS_USER`, uses `ShellExecuteExW(SEE_MASK_INVOKEIDLIST, lpVerb = NULL)`
/// because passing explicit `"open"` invokes the unelevated `open` verb on `lnkfile` instead of its default
/// `runas` verb (#3106).
pub(crate) unsafe fn shell_execute_path(hw: HWND, path: &Path, params: Option<&str>, run_as_admin: bool) {
    // like Explorer: the program starts in the file's folder (games look for files next to it)
    let file = w(&path.to_string_lossy());
    let dir = crate::desk_sys::launch_dir(path);
    let dir_ptr = dir.as_ref().map_or(ptr::null(), |d| d.as_ptr());
    let params_w = params.filter(|s| !s.is_empty()).map(w);
    let params_ptr = params_w.as_ref().map_or(ptr::null(), |p| p.as_ptr());
    unsafe {
        match plan_shell_verb(is_lnk(path), run_as_admin) {
            ShellVerbPlan::LinkRunAs => {
                let mut sei: SHELLEXECUTEINFOW = std::mem::zeroed();
                sei.cbSize = size_of::<SHELLEXECUTEINFOW>() as u32;
                sei.fMask = SEE_MASK_INVOKEIDLIST;
                sei.hwnd = hw;
                sei.lpVerb = ptr::null();
                sei.lpFile = file.as_ptr();
                sei.lpParameters = params_ptr;
                sei.lpDirectory = dir_ptr;
                sei.nShow = SW_SHOWNORMAL;
                let ok = ShellExecuteExW(&mut sei) != 0;
                if try_fallback_after_ex(ok, windows_sys::Win32::Foundation::GetLastError()) {
                    let r = ShellExecuteW(hw, w("runas").as_ptr(), file.as_ptr(), params_ptr, dir_ptr, SW_SHOWNORMAL);
                    if try_default_verb(r as isize, windows_sys::Win32::Foundation::GetLastError()) {
                        ShellExecuteW(hw, ptr::null(), file.as_ptr(), params_ptr, dir_ptr, SW_SHOWNORMAL);
                    }
                }
            }
            ShellVerbPlan::OpenThenDefault => {
                let r = ShellExecuteW(hw, w("open").as_ptr(), file.as_ptr(), params_ptr, dir_ptr, SW_SHOWNORMAL);
                if try_default_verb(r as isize, windows_sys::Win32::Foundation::GetLastError()) {
                    // a type that has no "open" verb keeps the default one
                    ShellExecuteW(hw, ptr::null(), file.as_ptr(), params_ptr, dir_ptr, SW_SHOWNORMAL);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    fn test_dir(tag: &str) -> PathBuf {
        static SEQ: AtomicU64 = AtomicU64::new(0);
        let n = SEQ.fetch_add(1, Ordering::Relaxed);
        let d = env::temp_dir().join(format!("rx-open-{tag}-{}-{n}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    fn save_com_shortcut(lnk: &Path, target: &Path, run_as_admin: bool) {
        use windows::Win32::{
            System::Com::{CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx, IPersistFile},
            UI::Shell::{IShellLinkDataList, IShellLinkW, SLDF_RUNAS_USER as WIN_SLDF_RUNAS_USER, ShellLink},
        };
        use windows::core::{Interface, PCWSTR};
        assert_eq!(SLDF_RUNAS_USER, WIN_SLDF_RUNAS_USER.0 as u32);
        unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).unwrap();
            let tgt = w(&target.to_string_lossy());
            link.SetPath(PCWSTR(tgt.as_ptr())).unwrap();
            if run_as_admin {
                let data: IShellLinkDataList = link.cast().unwrap();
                let flags = data.GetFlags().unwrap();
                data.SetFlags(flags | SLDF_RUNAS_USER).unwrap();
            }
            let out = w(&lnk.to_string_lossy());
            link.cast::<IPersistFile>().unwrap().Save(PCWSTR(out.as_ptr()), true).unwrap();
        }
    }

    #[test]
    fn a_declined_uac_prompt_is_not_asked_again() {
        use windows_sys::Win32::Foundation::{ERROR_CANCELLED, ERROR_NO_ASSOCIATION};
        assert!(!try_default_verb(5, ERROR_CANCELLED)); // SE_ERR_ACCESSDENIED: the user said no
        assert!(try_default_verb(31, ERROR_NO_ASSOCIATION)); // SE_ERR_NOASSOC: the type has no "open"
        assert!(!try_default_verb(42, ERROR_NO_ASSOCIATION)); // it started
        assert!(!try_fallback_after_ex(false, ERROR_CANCELLED));
        assert!(try_fallback_after_ex(false, ERROR_NO_ASSOCIATION));
        assert!(!try_fallback_after_ex(true, ERROR_NO_ASSOCIATION));
    }

    #[test]
    fn header_parser_detects_runas_flag_and_rejects_malformed_inputs() {
        let mut hdr = [0u8; 76];
        hdr[0..4].copy_from_slice(&SHELL_LINK_HEADER_SIZE.to_le_bytes());
        hdr[4..20].copy_from_slice(&SHELL_LINK_CLSID);
        assert!(!has_runas_flag(&hdr));

        hdr[20..24].copy_from_slice(&SLDF_RUNAS_USER.to_le_bytes());
        assert!(has_runas_flag(&hdr));

        // Other LinkFlags combined with SLDF_RUNAS_USER
        hdr[20..24].copy_from_slice(&(0x0000_00ABu32 | SLDF_RUNAS_USER).to_le_bytes());
        assert!(has_runas_flag(&hdr));

        // Truncated header
        assert!(!has_runas_flag(&hdr[..75]));
        assert!(!has_runas_flag(&hdr[..24]));
        assert!(!has_runas_flag(&[]));

        // Wrong header size
        let mut bad_size = hdr;
        bad_size[0..4].copy_from_slice(&0x4Du32.to_le_bytes());
        assert!(!has_runas_flag(&bad_size));

        // Wrong CLSID
        let mut bad_clsid = hdr;
        bad_clsid[4] ^= 0xFF;
        assert!(!has_runas_flag(&bad_clsid));
    }

    #[test]
    fn real_com_shortcuts_report_runas_flag_accurately() {
        let dir = test_dir("com-lnk");
        let target = PathBuf::from(winrust_common::launch::system_program("cmd.exe"));
        let admin_lnk = dir.join("admin.lnk");
        let normal_lnk = dir.join("normal.LNK");
        let plain_txt = dir.join("not-a-link.txt");
        let corrupt_lnk = dir.join("corrupt.lnk");
        let truncated_lnk = dir.join("truncated.lnk");

        let folder_target = dir.join("subdir");
        fs::create_dir(&folder_target).unwrap();
        let folder_lnk = dir.join("folder.lnk");

        save_com_shortcut(&admin_lnk, &target, true);
        save_com_shortcut(&normal_lnk, &target, false);
        save_com_shortcut(&folder_lnk, &folder_target, false);
        fs::write(&plain_txt, fs::read(&admin_lnk).unwrap()).unwrap();
        fs::write(&corrupt_lnk, b"not a real shell link header at all").unwrap();
        fs::write(&truncated_lnk, &fs::read(&admin_lnk).unwrap()[..32]).unwrap();

        assert!(link_runas(&admin_lnk), "shortcut with IShellLinkDataList SLDF_RUNAS_USER must be detected");
        assert!(!link_runas(&normal_lnk), "normal shortcut must not be flagged as run-as-admin");
        assert!(!link_runas(&folder_lnk), "normal folder shortcut must not be flagged as run-as-admin");
        assert!(!link_runas(&plain_txt), "non-.lnk extension must never be treated as a shortcut");
        assert!(!link_runas(&corrupt_lnk), "malformed .lnk must return false");
        assert!(!link_runas(&truncated_lnk), "truncated .lnk must return false");
        assert!(!link_runas(&dir.join("missing.lnk")), "missing .lnk must return false");

        // End-to-end decision check on the real COM shortcuts
        let resolved_folder = link_path(&folder_lnk).filter(|t| t.is_dir());
        assert!(resolved_folder.is_some(), "folder shortcut must resolve to its target directory");
        assert_eq!(plan_open(is_lnk(&admin_lnk), link_runas(&admin_lnk), None), OpenPlan::RunAs);
        assert_eq!(plan_open(is_lnk(&folder_lnk), link_runas(&folder_lnk), resolved_folder.clone()), OpenPlan::Folder(resolved_folder.unwrap()));
        assert_eq!(plan_open(is_lnk(&normal_lnk), link_runas(&normal_lnk), link_path(&normal_lnk).filter(|t| t.is_dir())), OpenPlan::Open);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn open_plan_preserves_runas_folder_navigation_and_normal_launch() {
        let folder = PathBuf::from(r"C:\Projects");

        // .lnk with SLDF_RUNAS_USER always uses elevated RunAs launch (never explicit "open" or folder hijack)
        assert_eq!(plan_open(true, true, None), OpenPlan::RunAs);
        assert_eq!(plan_open(true, true, Some(folder.clone())), OpenPlan::RunAs);
        assert_eq!(plan_shell_verb(true, true), ShellVerbPlan::LinkRunAs);

        // Normal .lnk pointing to a folder navigates inside rust-explorer
        assert_eq!(plan_open(true, false, Some(folder.clone())), OpenPlan::Folder(folder));

        // Normal .lnk pointing to a file/app opens via normal shell flow
        assert_eq!(plan_open(true, false, None), OpenPlan::Open);
        assert_eq!(plan_shell_verb(true, false), ShellVerbPlan::OpenThenDefault);

        // Non-.lnk files always use normal shell flow regardless of flag inputs
        assert_eq!(plan_open(false, false, None), OpenPlan::Open);
        assert_eq!(plan_open(false, true, Some(PathBuf::from(r"C:\Dir"))), OpenPlan::Open);
        assert_eq!(plan_shell_verb(false, true), ShellVerbPlan::OpenThenDefault);
    }
}
