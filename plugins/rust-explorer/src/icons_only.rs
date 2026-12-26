//! rust-explorer: "Always show icons, never thumbnails" (#2856). Follows Windows' Folder Options switch
//! (`Explorer\Advanced\IconsOnly`) and Group Policy (`Policies\Explorer\DisableThumbnails`), so Explorer,
//! folder windows and the desktop always agree.

use super::*;
use std::sync::OnceLock;

const ADVANCED_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced";
const POLICY_USER: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Policies\Explorer";
const POLICY_MACHINE: &str = r"HKLM\Software\Microsoft\Windows\CurrentVersion\Policies\Explorer";

static ON: AtomicBool = AtomicBool::new(false);
static FORCED: AtomicBool = AtomicBool::new(false);

/// Pure decision rule: either Group Policy (`DisableThumbnails == 1`) or the user setting (`IconsOnly == 1`)
/// disables file thumbnails.
pub(crate) fn should_disable_thumbnails(
    icons_only: Option<u32>,
    user_policy: Option<u32>,
    machine_policy: Option<u32>,
) -> bool {
    user_policy == Some(1) || machine_policy == Some(1) || icons_only == Some(1)
}

fn read_registry() -> (bool, bool) {
    let user_pol = winrust_common::reg::get_dword(POLICY_USER, "DisableThumbnails");
    let mach_pol = winrust_common::reg::get_dword(POLICY_MACHINE, "DisableThumbnails");
    let icons = winrust_common::reg::get_dword(ADVANCED_KEY, "IconsOnly");
    let forced = user_pol == Some(1) || mach_pol == Some(1);
    (should_disable_thumbnails(icons, user_pol, mach_pol), forced)
}

/// Cached effective state: `true` means show HD file-type icons instead of file thumbnails.
pub(crate) fn on() -> bool { ON.load(Relaxed) }

/// Re-reads Windows' IconsOnly setting and Group Policy; returns `true` if the effective state changed.
pub(crate) fn reload() -> bool {
    let (now, forced) = read_registry();
    FORCED.store(forced, Relaxed);
    ON.swap(now, Relaxed) != now
}

/// Registered broadcast message so every open rust-explorer window and `--desktop` sync immediately.
pub(crate) fn msg() -> u32 {
    static MSG: OnceLock<u32> = OnceLock::new();
    *MSG.get_or_init(|| unsafe { RegisterWindowMessageW(crate::w("WinRustIconsOnlyChanged").as_ptr()) })
}

fn broadcast() {
    static SHELL_STATE: [u16; 11] = [
        b'S' as u16, b'h' as u16, b'e' as u16, b'l' as u16, b'l' as u16,
        b'S' as u16, b't' as u16, b'a' as u16, b't' as u16, b'e' as u16, 0,
    ];
    let m = msg();
    if m != 0 { unsafe { PostMessageW(HWND_BROADCAST, m, 0, 0); } }
    unsafe { SendNotifyMessageW(HWND_BROADCAST, WM_SETTINGCHANGE, 0, SHELL_STATE.as_ptr() as LPARAM); }
}

/// Applies a changed IconsOnly state to this window: drops cached thumbnails, rebuilds icon-view image lists
/// and redraws folder windows / details pane, or resets desktop thumbnails and requests a full desktop render.
pub(crate) fn apply(h: HWND) {
    let _ = h;
    if desk() {
        desk_thumbs::reset();
        let list = ST.with_borrow(|st| st.list);
        if !list.is_null() { unsafe { desk_alpha::request_render(list); } }
        return;
    }
    listing::pictures::renumber();
    let (himl, ghiml, main_list, glist, active) = ST.with_borrow(|st| (st.himl, st.ghiml, st.main_list, st.glist, st.list));
    let px = thumb();
    if px > 0 {
        unsafe {
            let new_himl = if himl != 0 { replace_normal_imagelist(main_list, himl, px, px) } else { 0 };
            let new_ghiml = if ghiml != 0 { replace_normal_imagelist(glist, ghiml, px, px + ui::sc(GROUP_HEAD_PAD)) } else { 0 };
            ST.with_borrow_mut(|st| { st.himl = new_himl; st.ghiml = new_ghiml; });
        }
    }
    listing::pictures::forget();
    unsafe {
        for l in [main_list, glist] {
            if !l.is_null() { InvalidateRect(l, ptr::null(), 1); }
        }
        if !active.is_null() && active != main_list && active != glist {
            InvalidateRect(active, ptr::null(), 1);
        }
    }
    details::refresh();
}

/// Menu switch: toggles HKCU `Explorer\Advanced\IconsOnly` (unless forced by Group Policy), applies it here
/// and broadcasts to other windows and Explorer.
pub(crate) fn flip(h: HWND) {
    let (cur, forced) = read_registry();
    FORCED.store(forced, Relaxed);
    if forced {
        if ON.swap(cur, Relaxed) != cur { apply(h); }
        return;
    }
    if !winrust_common::reg::set_dword(ADVANCED_KEY, "IconsOnly", u32::from(!cur)) { return; }
    if reload() { apply(h); }
    broadcast();
}

pub(crate) fn label() -> &'static str {
    t!("Всегда отображать значки, а не эскизы", "Always show icons, never thumbnails", ja: "常にアイコンを表示し、縮小版は表示しない", pt: "Sempre mostrar ícones, nunca miniaturas", zh: "始终显示图标，从不显示缩略图", cs: "Vždy zobrazovat ikony, nikdy ne miniatury", es: "Mostrar siempre iconos, nunca vistas en miniatura", de: "Immer Symbole statt Miniaturansichten anzeigen", fr: "Toujours afficher des icônes, jamais des miniatures", tr: "Her zaman simge göster, küçük resim gösterme", tw: "一律顯示圖示，不顯示縮圖", ko: "항상 아이콘으로 표시하고 미리 보기는 표시하지 않음", uk: "Завжди показувати значки, а не ескізи", it: "Mostra sempre le icone, mai le anteprime")
}

#[cfg(test)]
pub(crate) struct Guard {
    _lock: std::sync::MutexGuard<'static, ()>,
    prev: bool,
}

#[cfg(test)]
impl Drop for Guard {
    fn drop(&mut self) { ON.store(self.prev, Relaxed); }
}

/// Forces the cached `icons_only::on()` state for the duration of a test and restores it on drop.
#[cfg(test)]
pub(crate) fn force_for_test(on: bool) -> Guard {
    static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _lock = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let prev = ON.swap(on, Relaxed);
    Guard { _lock, prev }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn policy_or_user_setting_disables_thumbnails() {
        for icons in [None, Some(0), Some(1), Some(2)] {
            for user_pol in [None, Some(0), Some(1), Some(2)] {
                for mach_pol in [None, Some(0), Some(1), Some(2)] {
                    let expected = icons == Some(1) || user_pol == Some(1) || mach_pol == Some(1);
                    assert_eq!(
                        should_disable_thumbnails(icons, user_pol, mach_pol),
                        expected,
                        "icons={icons:?} user_pol={user_pol:?} mach_pol={mach_pol:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn test_guard_sets_and_restores_cached_state() {
        let _base = force_for_test(false);
        assert!(!on());
        let prev = ON.swap(true, Relaxed);
        assert!(!prev && on());
        ON.store(prev, Relaxed);
        assert!(!on());
    }
}
