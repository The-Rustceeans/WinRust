//! Security operations: CLI encoding, elevation, firewall/SmartScreen writes, and op dispatch.

use super::wmi::{wmi_mp_exclusion, wmi_set_mp_bool, wmi_set_mp_u8};
use super::*;

pub(super) fn mp_bool_prop(key: &str) -> Option<&'static str> {
    match key {
        "realtime" => Some("DisableRealtimeMonitoring"),
        "behavior" => Some("DisableBehaviorMonitoring"),
        "ioav" => Some("DisableIOAVProtection"),
        "script" => Some("DisableScriptScanning"),
        _ => None,
    }
}

pub(super) fn mp_bool_key(prop: &str) -> Option<&'static str> {
    match prop {
        "DisableRealtimeMonitoring" => Some("realtime"),
        "DisableBehaviorMonitoring" => Some("behavior"),
        "DisableIOAVProtection" => Some("ioav"),
        "DisableScriptScanning" => Some("script"),
        _ => None,
    }
}

pub(super) fn mp_u8_spec(key: &str) -> Option<(&'static str, u8)> {
    match key {
        "pua" => Some(("PUAProtection", 2)),
        "cfa" => Some(("EnableControlledFolderAccess", 2)),
        "maps" => Some(("MAPSReporting", 2)),
        "samples" => Some(("SubmitSamplesConsent", 3)),
        _ => None,
    }
}

pub(super) fn mp_u8_key(prop: &str) -> Option<&'static str> {
    match prop {
        "PUAProtection" => Some("pua"),
        "EnableControlledFolderAccess" => Some("cfa"),
        "MAPSReporting" => Some("maps"),
        "SubmitSamplesConsent" => Some("samples"),
        _ => None,
    }
}

pub(super) fn valid_exclusion(p: &str) -> bool {
    let t = p.trim();
    !t.is_empty() && t.len() <= 512 && !t.chars().any(|c| c.is_control())
}

pub(super) fn parse_op(args: &[String]) -> Option<SecOp> {
    let bit = |s: &str| match s { "0" => Some(false), "1" => Some(true), _ => None };
    match args {
        [cmd, prof, val] if cmd == "fw" => {
            let profile: u8 = prof.parse().ok().filter(|p| matches!(p, 1 | 2 | 4))?;
            Some(SecOp::Firewall { profile, on: bit(val)? })
        }
        [cmd, val] if cmd == "smartscreen" => Some(SecOp::SmartScreen(bit(val)?)),
        [cmd, val] if cmd == "hvci" => Some(SecOp::MemoryIntegrity(bit(val)?)),
        [cmd, key, val] if cmd == "mp-bool" => Some(SecOp::MpBool { prop: mp_bool_prop(key)?, value: bit(val)? }),
        [cmd, key, val] if cmd == "mp-u8" => {
            let (prop, max) = mp_u8_spec(key)?;
            let value: u8 = val.parse().ok().filter(|&v| v <= max)?;
            Some(SecOp::MpU8 { prop, value })
        }
        [cmd, path] if cmd == "excl-add" && valid_exclusion(path) => Some(SecOp::AddExclusion(path.trim().to_string())),
        [cmd, path] if cmd == "excl-rm" && valid_exclusion(path) => Some(SecOp::RemoveExclusion(path.trim().to_string())),
        _ => None,
    }
}

pub(super) fn encode_op(op: &SecOp) -> Vec<String> {
    let b = |x: bool| if x { "1" } else { "0" }.to_string();
    match op {
        SecOp::Firewall { profile, on } => vec!["--sec".into(), "fw".into(), profile.to_string(), b(*on)],
        SecOp::SmartScreen(on) => vec!["--sec".into(), "smartscreen".into(), b(*on)],
        SecOp::MemoryIntegrity(on) => vec!["--sec".into(), "hvci".into(), b(*on)],
        SecOp::MpBool { prop, value } => vec!["--sec".into(), "mp-bool".into(), mp_bool_key(prop).unwrap_or("").into(), b(*value)],
        SecOp::MpU8 { prop, value } => vec!["--sec".into(), "mp-u8".into(), mp_u8_key(prop).unwrap_or("").into(), value.to_string()],
        SecOp::AddExclusion(p) => vec!["--sec".into(), "excl-add".into(), p.clone()],
        SecOp::RemoveExclusion(p) => vec!["--sec".into(), "excl-rm".into(), p.clone()],
    }
}

/// Quotes one argument for Windows `CommandLineToArgvW` (escapes backslashes before quotes and before the closing quote).
pub(super) fn quote_win_arg(arg: &str) -> String {
    if !arg.is_empty() && !arg.chars().any(|c| matches!(c, ' ' | '\t' | '"' | '\n' | '\r')) {
        return arg.to_string();
    }
    let mut out = String::with_capacity(arg.len() + 2);
    out.push('"');
    let mut bs = 0usize;
    for ch in arg.chars() {
        match ch {
            '\\' => bs += 1,
            '"' => {
                out.extend(std::iter::repeat_n('\\', bs * 2 + 1));
                out.push('"');
                bs = 0;
            }
            _ => {
                out.extend(std::iter::repeat_n('\\', bs));
                out.push(ch);
                bs = 0;
            }
        }
    }
    out.extend(std::iter::repeat_n('\\', bs * 2));
    out.push('"');
    out
}

pub(super) fn is_defender_uri(uri: &str) -> bool {
    uri.starts_with("windowsdefender://")
}

/// True when `Win32_DeviceGuard.SecurityServicesRunning` includes service code `2` (HVCI / Memory integrity).
pub(super) fn is_hvci_running_services(services: &[i32]) -> bool {
    services.contains(&2)
}

/// True when the configured Memory integrity registry state differs from the currently running boot state.
pub(super) fn hvci_needs_restart(reg_on: Option<bool>, running_on: Option<bool>) -> bool {
    matches!((reg_on, running_on), (Some(r), Some(run)) if r != run)
}

/// Entry point for elevated helper calls: `rust-settings.exe --sec ...`.
/// Returns process exit code: 0 ok, 1 refused/failed, 2 invalid arguments.
pub(crate) fn run_cli(args: &[String]) -> i32 {
    let Some(op) = parse_op(args) else { return 2 };
    if apply_op(&op) { 0 } else { 1 }
}

/// True when this process runs with an elevated administrator token.
pub(super) fn is_admin() -> bool {
    use windows_sys::Win32::{
        Foundation::CloseHandle,
        Security::{GetTokenInformation, TOKEN_ELEVATION, TOKEN_QUERY, TokenElevation},
        System::Threading::{GetCurrentProcess, OpenProcessToken},
    };
    unsafe {
        let mut tok: HANDLE = std::ptr::null_mut();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut tok) == 0 {
            return false;
        }
        let (mut elev, mut len) = (TOKEN_ELEVATION { TokenIsElevated: 0 }, 0u32);
        let ok = GetTokenInformation(tok, TokenElevation, &mut elev as *mut _ as *mut c_void, size_of::<TOKEN_ELEVATION>() as u32, &mut len) != 0;
        CloseHandle(tok);
        ok && elev.TokenIsElevated != 0
    }
}

/// Sets a Windows Firewall profile through the documented `INetFwPolicy2` COM interface.
pub(super) fn set_firewall_profile(profile: u8, on: bool) -> bool {
    use windows::{
        Win32::System::Com::{CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx},
        core::{GUID, Interface},
    };
    // CLSID_NetFwPolicy2 and IID_INetFwPolicy2 from Windows SDK netfw.h (frozen since Vista).
    const CLSID_NET_FW_POLICY2: GUID = GUID::from_u128(0xE2B3_C97F_6AE1_41AC_817A_F6F9_2166_D7DD);
    const IID_INET_FW_POLICY2: GUID = GUID::from_u128(0x9832_5047_C671_4174_8D81_DEFC_D3F0_3186);
    if !matches!(profile, 1 | 2 | 4) {
        return false;
    }
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let raw: *mut c_void = match CoCreateInstance::<_, windows::core::IUnknown>(&CLSID_NET_FW_POLICY2, None, CLSCTX_INPROC_SERVER) {
            Ok(unk) => {
                let mut ppv: *mut c_void = std::ptr::null_mut();
                if unk.query(&IID_INET_FW_POLICY2, &mut ppv).is_err() || ppv.is_null() {
                    return false;
                }
                ppv
            }
            Err(_) => return false,
        };
        // Vtable: [0..2] IUnknown, [3..6] IDispatch, [7] get_CurrentProfileTypes, [8] get_FirewallEnabled, [9] put_FirewallEnabled.
        let vtbl = *(raw as *const *const *const c_void);
        let put_enabled: unsafe extern "system" fn(*mut c_void, i32, i16) -> i32 = std::mem::transmute(*vtbl.add(9));
        let release: unsafe extern "system" fn(*mut c_void) -> u32 = std::mem::transmute(*vtbl.add(2));
        let hr = put_enabled(raw, profile as i32, if on { -1 } else { 0 });
        release(raw);
        hr >= 0
    }
}


/// Turning it back on restores the level it had: "RequireAdmin" or "Block" are stricter than "Warn".
pub(super) fn set_smartscreen(on: bool) -> bool {
    const SAVED: &str = r"SOFTWARE\WinRust\rust-settings";
    let level = if on {
        sys::string(HKEY_LOCAL_MACHINE, SAVED, "SmartScreenBefore").filter(|v| !v.is_empty() && v != "Off").unwrap_or_else(|| "Warn".into())
    } else {
        if let Some(now) = sys::string(HKEY_LOCAL_MACHINE, EXPLORER_KEY, "SmartScreenEnabled").filter(|v| v != "Off") {
            sys::set_hklm_string(SAVED, "SmartScreenBefore", &now);
        }
        "Off".into()
    };
    sys::set_hklm_string(EXPLORER_KEY, "SmartScreenEnabled", &level)
}

pub(super) fn apply_op(op: &SecOp) -> bool {
    match op {
        SecOp::Firewall { profile, on } => set_firewall_profile(*profile, *on),
        SecOp::SmartScreen(on) => set_smartscreen(*on),
        SecOp::MemoryIntegrity(on) => sys::set_hklm_dword(HVCI_KEY, "Enabled", u32::from(*on)),
        SecOp::MpBool { prop, value } => wmi_set_mp_bool(prop, *value),
        SecOp::MpU8 { prop, value } => wmi_set_mp_u8(prop, *value),
        SecOp::AddExclusion(path) => wmi_mp_exclusion(true, path),
        SecOp::RemoveExclusion(path) => wmi_mp_exclusion(false, path),
    }
}

pub(super) fn dispatch_op(op: SecOp, ok_msg: String, blocked_msg: String) {
    std::thread::spawn(move || {
        let ok = if is_admin() {
            Some(apply_op(&op))
        } else {
            run_elevated(&op)
        };
        forget();
        match ok {
            Some(true) => note(ok_msg),
            Some(false) => note(blocked_msg),
            None => note(t!("Отменено", "Cancelled", ar: "أُلغي", ja: "キャンセルされました", pt: "Cancelado", zh: "已取消", es: "Cancelado", de: "Abgebrochen", fr: "Annulé", tr: "İptal edildi", tw: "已取消", ko: "취소됨", uk: "Скасовано", it: "Annullato").into()),
        }
    });
}

/// Runs `rust-settings.exe --sec ...` elevated via UAC. Returns None if cancelled by user, Some(success) otherwise.
pub(super) fn run_elevated(op: &SecOp) -> Option<bool> {
    use windows_sys::Win32::{
        Foundation::{CloseHandle, ERROR_CANCELLED, GetLastError},
        System::Threading::{GetExitCodeProcess, INFINITE, WaitForSingleObject},
        UI::Shell::{SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW, ShellExecuteExW},
    };
    let me = std::env::current_exe().ok()?;
    let args = encode_op(op).into_iter().map(|a| quote_win_arg(&a)).collect::<Vec<_>>().join(" ");
    let (verb, exe, params) = (wide("runas"), wide(&me.to_string_lossy()), wide(&args));
    let mut info: SHELLEXECUTEINFOW = unsafe { std::mem::zeroed() };
    info.cbSize = size_of::<SHELLEXECUTEINFOW>() as u32;
    info.fMask = SEE_MASK_NOCLOSEPROCESS;
    (info.lpVerb, info.lpFile, info.lpParameters) = (verb.as_ptr(), exe.as_ptr(), params.as_ptr());
    unsafe {
        if ShellExecuteExW(&mut info) == 0 {
            return (GetLastError() != ERROR_CANCELLED).then_some(false);
        }
        if info.hProcess.is_null() {
            return Some(false);
        }
        WaitForSingleObject(info.hProcess, INFINITE);
        let mut code = 1u32;
        GetExitCodeProcess(info.hProcess, &mut code);
        CloseHandle(info.hProcess);
        Some(code == 0)
    }
}

