//! Desktop Recycle Bin icon visibility, synced with Windows' Desktop Icon Settings
//! (`HideDesktopIcons\NewStartPanel`) and Group Policy (`Policies\NonEnum`) (#3287).
#![allow(unsafe_op_in_unsafe_fn)]
use std::{
    fs, ptr,
    sync::{
        OnceLock,
        atomic::{AtomicBool, AtomicU32, Ordering::Relaxed},
    },
};
use windows_sys::Win32::{Foundation::*, UI::{Controls::{LVM_GETEDITCONTROL, LVM_REDRAWITEMS}, WindowsAndMessaging::*}};
use winrust_common::t;
use crate::{BIN, BIN_FULL, BIN_SHOWN, RENAMING, ST, WM_DESKCHANGED, desk, desk_alpha, put, recycle};

const RECYCLE_BIN_CLSID: &str = "{645FF040-5081-101B-9F08-00AA002F954E}";
const HIDE_USER_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\HideDesktopIcons\NewStartPanel";
const HIDE_MACHINE_KEY: &str = r"HKLM\Software\Microsoft\Windows\CurrentVersion\Explorer\HideDesktopIcons\NewStartPanel";
const POLICY_USER_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Policies\NonEnum";
const POLICY_MACHINE_KEY: &str = r"HKLM\Software\Microsoft\Windows\CurrentVersion\Policies\NonEnum";

static INITIALIZED: AtomicBool = AtomicBool::new(false);
static SHOWN: AtomicBool = AtomicBool::new(true);
static FORCED: AtomicBool = AtomicBool::new(false);
static SHELL_NOTIFY_ID: AtomicU32 = AtomicU32::new(0);

/// True when Group Policy (`NonEnum` == 1 in HKCU or HKLM) forces the desktop Recycle Bin hidden.
pub(crate) fn forced_hidden_by_policy(hkcu_policy: Option<u32>, hklm_policy: Option<u32>) -> bool {
    hkcu_policy == Some(1) || hklm_policy == Some(1)
}

/// Pure decision rule for whether the desktop Recycle Bin icon should be shown.
/// - Group Policy (`NonEnum` == 1 in HKCU or HKLM) wins and forces it hidden.
/// - Otherwise HKCU `HideDesktopIcons\NewStartPanel` wins (`0` = shown, non-zero = hidden).
/// - Otherwise HKLM `HideDesktopIcons\NewStartPanel` applies (`0` = shown, non-zero = hidden).
/// - Otherwise Windows' default is shown (`true`).
pub(crate) fn show_desktop_recycle_bin(
    hkcu_hide: Option<u32>,
    hklm_hide: Option<u32>,
    hkcu_policy: Option<u32>,
    hklm_policy: Option<u32>,
) -> bool {
    if forced_hidden_by_policy(hkcu_policy, hklm_policy) {
        return false;
    }
    if let Some(v) = hkcu_hide {
        return v == 0;
    }
    if let Some(v) = hklm_hide {
        return v == 0;
    }
    true
}

/// DWORD to write to `HKCU\...\HideDesktopIcons\NewStartPanel\{645FF040-...}` when toggling,
/// or `None` when Group Policy forces the Recycle Bin hidden (`shown = true` -> `Some(1)` to hide,
/// `shown = false` -> `Some(0)` to show).
pub(crate) fn toggle_hide_dword(shown: bool, forced_by_policy: bool) -> Option<u32> {
    if forced_by_policy { None } else { Some(u32::from(shown)) }
}

fn read_registry() -> (bool, bool) {
    let hkcu_hide = winrust_common::reg::get_dword(HIDE_USER_KEY, RECYCLE_BIN_CLSID);
    let hklm_hide = winrust_common::reg::get_dword(HIDE_MACHINE_KEY, RECYCLE_BIN_CLSID);
    let hkcu_policy = winrust_common::reg::get_dword(POLICY_USER_KEY, RECYCLE_BIN_CLSID);
    let hklm_policy = winrust_common::reg::get_dword(POLICY_MACHINE_KEY, RECYCLE_BIN_CLSID);
    let forced = forced_hidden_by_policy(hkcu_policy, hklm_policy);
    (show_desktop_recycle_bin(hkcu_hide, hklm_hide, hkcu_policy, hklm_policy), forced)
}

fn ensure_init() {
    if !INITIALIZED.load(Relaxed) {
        let _ = reload();
    }
}

/// Loads desktop Recycle Bin visibility from Windows' registry at desktop startup.
pub(crate) fn init() {
    let _ = reload();
}

/// Re-reads Windows' Desktop Icon Settings and Group Policy; returns `true` if effective visibility changed.
pub(crate) fn reload() -> bool {
    let (now, forced) = read_registry();
    let was_init = INITIALIZED.swap(true, Relaxed);
    FORCED.store(forced, Relaxed);
    let prev = SHOWN.swap(now, Relaxed);
    was_init && prev != now
}

/// Cached effective state: `true` when the Recycle Bin should appear on the desktop.
pub(crate) fn shown() -> bool {
    ensure_init();
    SHOWN.load(Relaxed)
}

/// Cached inverse of `shown()`: `true` when the desktop Recycle Bin is hidden.
pub(crate) fn hidden() -> bool {
    !shown()
}

/// Cached policy state: `true` when Group Policy (`NonEnum`) forces the desktop Recycle Bin hidden.
pub(crate) fn forced_hidden() -> bool {
    ensure_init();
    FORCED.load(Relaxed)
}

pub(crate) fn changed_msg() -> u32 {
    static MSG: OnceLock<u32> = OnceLock::new();
    *MSG.get_or_init(|| unsafe { RegisterWindowMessageW(crate::w("WinRustDeskBinChanged").as_ptr()) })
}

pub(crate) fn label() -> &'static str {
    t!(
        "Показать корзину",
        "Show Recycle Bin",
        ar: "إظهار سلة المحذوفات",
        ja: "ごみ箱を表示",
        pt: "Mostrar Lixeira",
        zh: "显示回收站",
        cs: "Zobrazit Koš",
        es: "Mostrar Papelera de reciclaje",
        de: "Papierkorb anzeigen",
        fr: "Afficher la Corbeille",
        tr: "Geri Dönüşüm Kutusu'nu göster",
        tw: "顯示資源回收筒",
        ko: "휴지통 표시",
        uk: "Показати Кошик"
    )
}

/// Registers for Shell notifications on the Desktop folder so Desktop Icon Settings (`desk.cpl ,5`)
/// updates sync immediately even when Windows sends `SHChangeNotify` without `WM_SETTINGCHANGE`.
pub(crate) fn watch_desktop_shell(h: HWND) {
    use windows::Win32::System::Com::CoTaskMemFree;
    use windows::Win32::UI::Shell::{
        FOLDERID_Desktop, SHCNE_ASSOCCHANGED, SHCNE_UPDATEDIR, SHCNE_UPDATEITEM,
        SHCNRF_NewDelivery, SHCNRF_ShellLevel, SHChangeNotifyEntry, SHChangeNotifyRegister,
        SHGetKnownFolderIDList,
    };
    unsafe {
        let Ok(pidl) = SHGetKnownFolderIDList(&FOLDERID_Desktop, 0, None) else { return };
        let entry = SHChangeNotifyEntry { pidl, fRecursive: false.into() };
        let events = (SHCNE_UPDATEITEM.0 | SHCNE_UPDATEDIR.0 | SHCNE_ASSOCCHANGED.0) as i32;
        let id = SHChangeNotifyRegister(
            windows::Win32::Foundation::HWND(h as _),
            SHCNRF_ShellLevel | SHCNRF_NewDelivery,
            events,
            crate::wm::WM_DESK_SHELL,
            1,
            &entry,
        );
        CoTaskMemFree(Some(pidl as _));
        if id != 0 {
            SHELL_NOTIFY_ID.store(id, Relaxed);
        }
    }
}

pub(crate) fn unwatch_desktop_shell() {
    let id = SHELL_NOTIFY_ID.swap(0, Relaxed);
    if id != 0 {
        unsafe { let _ = windows::Win32::UI::Shell::SHChangeNotifyDeregister(id); }
    }
}

pub(crate) unsafe fn on_shell_notify(h: HWND, wp: WPARAM, lp: LPARAM) {
    use windows::Win32::Foundation::HANDLE;
    use windows::Win32::UI::Shell::{SHChangeNotification_Lock, SHChangeNotification_Unlock};
    let lock = SHChangeNotification_Lock(HANDLE(wp as _), lp as u32, None, None);
    if !lock.is_invalid() {
        let _ = SHChangeNotification_Unlock(HANDLE(lock.0));
    }
    sync_desktop(h);
}

unsafe fn apply_desktop(h: HWND) {
    if shown() { BIN_SHOWN.set(0); }
    let list = ST.with_borrow(|st| st.list);
    if !RENAMING.load(Relaxed) && !desk::dragging() && (list.is_null() || put(list, LVM_GETEDITCONTROL, 0, 0) == 0) {
        crate::reload_kept(h);
    } else {
        PostMessageW(h, WM_DESKCHANGED, 0, 0);
    }
}

/// Reloads registry visibility and refreshes the desktop icons immediately if visibility changed.
pub(crate) unsafe fn sync_desktop(h: HWND) {
    if reload() {
        apply_desktop(h);
    }
}

fn broadcast(h: HWND) {
    static SHELL_STATE: [u16; 11] = [
        b'S' as u16, b'h' as u16, b'e' as u16, b'l' as u16, b'l' as u16,
        b'S' as u16, b't' as u16, b'a' as u16, b't' as u16, b'e' as u16, 0,
    ];
    let msg = changed_msg();
    if msg != 0 { unsafe { PostMessageW(HWND_BROADCAST, msg, h as usize, 0); } }
    unsafe { SendNotifyMessageW(HWND_BROADCAST, WM_SETTINGCHANGE, 0, SHELL_STATE.as_ptr() as LPARAM); }
}

/// Desktop View menu toggle: writes `0`/`1` to `HKCU\...\HideDesktopIcons\NewStartPanel\{645FF040-...}`
/// (no-op when forced hidden by Group Policy), refreshes the desktop, and broadcasts `WM_SETTINGCHANGE`.
pub(crate) unsafe fn toggle(h: HWND) {
    let (cur, forced) = read_registry();
    let was_init = INITIALIZED.swap(true, Relaxed);
    FORCED.store(forced, Relaxed);
    let Some(hide_val) = toggle_hide_dword(cur, forced) else {
        if SHOWN.swap(cur, Relaxed) != cur && was_init { apply_desktop(h); }
        return;
    };
    if !winrust_common::reg::set_dword(HIDE_USER_KEY, RECYCLE_BIN_CLSID, hide_val) { return; }
    if reload() || !was_init {
        apply_desktop(h);
    }
    broadcast(h);
}

/// Write times of each local drive's user `$Recycle.Bin\<sid>` folder; no handle is kept open (safe for eject).
pub(super) type BinStamp = Vec<(String, Option<std::time::SystemTime>)>;

fn bin_query_needed(last: Option<&BinStamp>, now: &BinStamp, known: bool) -> bool {
    !known || last.map(Vec::as_slice) != Some(now.as_slice())
}

pub(crate) fn bin_stamp(sid: &str) -> BinStamp {
    recycle::drives().into_iter().map(|root| {
        let mtime = fs::metadata(format!(r"{root}$Recycle.Bin\{sid}")).and_then(|m| m.modified()).ok();
        (root, mtime)
    }).collect()
}

fn wake_bin_worker() {
    use std::sync::mpsc::{SyncSender, sync_channel};
    static BIN_TX: OnceLock<SyncSender<()>> = OnceLock::new();
    let tx = BIN_TX.get_or_init(|| {
        let (tx, rx) = sync_channel::<()>(1);
        std::thread::spawn(move || {
            use windows_sys::Win32::UI::Shell::{SHQUERYRBINFO, SHQueryRecycleBinW};
            let sid = recycle::user_sid();
            let mut last: Option<BinStamp> = None;
            while rx.recv().is_ok() {
                let stamp = sid.as_deref().map(bin_stamp);
                let known = BIN_FULL.load(Relaxed) != 0;
                if stamp.as_ref().is_some_and(|now| !bin_query_needed(last.as_ref(), now, known)) { continue; }
                let mut q = SHQUERYRBINFO { cbSize: size_of::<SHQUERYRBINFO>() as u32, i64Size: 0, i64NumItems: 0 };
                if unsafe { SHQueryRecycleBinW(ptr::null(), &mut q) } >= 0 {
                    BIN_FULL.store(if q.i64NumItems > 0 { 2 } else { 1 }, Relaxed);
                    last = stamp;
                }
            }
        });
        tx
    });
    let _ = tx.try_send(());
}

/// The desktop's 2 s timer: the bin icon turns empty / full when its contents change, whoever emptied or filled it.
/// Skips polling altogether when the desktop Recycle Bin icon is hidden.
pub(crate) fn follow_bin(list: HWND) {
    if hidden() { return; }
    wake_bin_worker();
    let now = BIN_FULL.load(Relaxed);
    if now == 0 || BIN_SHOWN.replace(now) == now { return; }
    let i = ST.with_borrow_mut(|st| st.rows.iter_mut().position(|r| r.name == BIN).inspect(|&i| st.rows[i].icon = -1));
    if let Some(i) = i {
        put(list, LVM_REDRAWITEMS, i, i as isize);
        unsafe { desk_alpha::request_render(list) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn show_desktop_recycle_bin_covers_all_registry_and_policy_combinations() {
        let vals = [None, Some(0), Some(1), Some(2)];
        for hkcu_hide in vals {
            for hklm_hide in vals {
                for hkcu_pol in vals {
                    for hklm_pol in vals {
                        let expected = if hkcu_pol == Some(1) || hklm_pol == Some(1) {
                            false
                        } else if let Some(v) = hkcu_hide {
                            v == 0
                        } else if let Some(v) = hklm_hide {
                            v == 0
                        } else {
                            true
                        };
                        assert_eq!(
                            show_desktop_recycle_bin(hkcu_hide, hklm_hide, hkcu_pol, hklm_pol),
                            expected,
                            "hkcu_hide={hkcu_hide:?} hklm_hide={hklm_hide:?} hkcu_pol={hkcu_pol:?} hklm_pol={hklm_pol:?}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn show_desktop_recycle_bin_precedence_cases() {
        // Default: shown when nothing is configured.
        assert!(show_desktop_recycle_bin(None, None, None, None));
        // HKLM applies when HKCU is absent.
        assert!(!show_desktop_recycle_bin(None, Some(1), None, None));
        assert!(show_desktop_recycle_bin(None, Some(0), None, None));
        // HKCU overrides HKLM in both directions.
        assert!(show_desktop_recycle_bin(Some(0), Some(1), None, None));
        assert!(!show_desktop_recycle_bin(Some(1), Some(0), None, None));
        // Group Policy NonEnum overrides HKCU == 0 and HKLM == 0.
        assert!(!show_desktop_recycle_bin(Some(0), Some(0), Some(1), None));
        assert!(!show_desktop_recycle_bin(Some(0), Some(0), None, Some(1)));
        assert!(!show_desktop_recycle_bin(None, None, Some(1), Some(1)));
        // Policy value 0 does not force hide.
        assert!(show_desktop_recycle_bin(None, None, Some(0), Some(0)));
        assert!(!forced_hidden_by_policy(None, None));
        assert!(!forced_hidden_by_policy(Some(0), Some(0)));
        assert!(forced_hidden_by_policy(Some(1), None));
        assert!(forced_hidden_by_policy(None, Some(1)));
    }

    #[test]
    fn toggle_hide_dword_flips_visibility_and_blocks_under_policy() {
        // Currently shown -> write 1 to hide.
        assert_eq!(toggle_hide_dword(true, false), Some(1));
        // Currently hidden -> write 0 to show.
        assert_eq!(toggle_hide_dword(false, false), Some(0));
        // Forced hidden by policy -> no-op.
        assert_eq!(toggle_hide_dword(false, true), None);
        assert_eq!(toggle_hide_dword(true, true), None);
    }

    #[test]
    fn bin_query_needed_only_when_unknown_or_stamp_changes() {
        use std::time::{Duration, UNIX_EPOCH};
        let t1 = UNIX_EPOCH + Duration::from_secs(10);
        let t2 = UNIX_EPOCH + Duration::from_secs(20);
        let s1 = vec![("C:\\".to_string(), Some(t1))];
        let s2 = vec![("C:\\".to_string(), Some(t2))];
        let s_drive = vec![("C:\\".to_string(), Some(t1)), ("D:\\".to_string(), None)];
        let s_none = vec![("C:\\".to_string(), None)];
        assert!(bin_query_needed(None, &s1, false));
        assert!(bin_query_needed(Some(&s1), &s1, false));
        assert!(!bin_query_needed(Some(&s1), &s1, true));
        assert!(bin_query_needed(Some(&s1), &s2, true));
        assert!(bin_query_needed(Some(&s1), &s_drive, true));
        assert!(bin_query_needed(Some(&s_none), &s1, true));
    }
}
