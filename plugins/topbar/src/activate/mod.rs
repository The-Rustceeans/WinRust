//! topbar: bringing a window to the front, opening and closing apps.
//! (split out of main.rs; shares its items through `super::*`).

use super::*;

// windows topbar itself minimized while maximized: they must come back maximized even if the placement flags lost it (#268)

mod focus;
mod launch;
mod wheel;

pub(crate) use focus::{force_fg, clear_toggle, toggle_window, minimize, note_minimize, bring, bring_fast, restore_card, bring_group, click_group, key_input, tap_e8, masked_release};
pub(crate) use launch::{close_window, shift_click, launch_instance, open, open_game_bar, activate_request, activate_here};
pub(crate) use wheel::wheel_window;
#[cfg(test)]
use launch::{GAME_BAR_AUMID, GAME_BAR_URI, instance_click, direct_app, packaged, run_game_bar, shortcut_target_id};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rapid_clicks_alternate_minimize_and_restore_without_lockout() {
        use focus::{LastToggle, PENDING_MS, ToggleAction::{Minimize, Restore}, choose_toggle};
        // spam burst while Windows has not yet applied ShowWindowAsync or switch-thread restore
        let a1 = choose_toggle(None, 11, true, false, 11, 0);
        assert_eq!(a1, Minimize);
        let l1 = Some(LastToggle { window: 11, action: a1, prev_fg: 11, at: 0 });
        let a2 = choose_toggle(l1, 11, true, false, 11, 80); // still looks active: must restore, not drop
        assert_eq!(a2, Restore);
        let l2 = Some(LastToggle { window: 11, action: a2, prev_fg: 11, at: 80 });
        let a3 = choose_toggle(l2, 11, false, true, 11, 160); // still looks iconic: must minimize
        assert_eq!(a3, Minimize);
        let l3 = Some(LastToggle { window: 11, action: a3, prev_fg: 11, at: 160 });
        assert_eq!(choose_toggle(l3, 11, false, true, 0, 240), Restore);
        // after PENDING_MS, live state wins (e.g. window refused to minimize)
        assert_eq!(choose_toggle(l1, 11, true, false, 11, PENDING_MS + 1), Minimize);
        // another window or a third foreground app ignores the previous pending toggle
        assert_eq!(choose_toggle(l1, 22, true, false, 22, 40), Minimize);
        assert_eq!(choose_toggle(l2, 11, false, false, 99, 120), Restore);
        // u32 tick wraparound
        let wrap = Some(LastToggle { window: 11, action: Minimize, prev_fg: 11, at: u32::MAX - 20 });
        assert_eq!(choose_toggle(wrap, 11, true, false, 11, 30), Restore);
    }

    #[test]
    fn only_packaged_ids_go_to_the_activation_manager() {
        assert!(packaged("Microsoft.WindowsTerminal_8wekyb3d8bbwe!App"));
        assert!(!packaged("Microsoft.Windows.RemoteDesktop"));
    }

    #[test]
    fn the_helper_gets_the_app_id_after_its_flag() {
        let args = |a: &[&str]| a.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(activate_request(&args(&["topbar.exe", "--activate", "Pkg_8wekyb3d8bbwe!App"])), Some("Pkg_8wekyb3d8bbwe!App"));
        assert_eq!(activate_request(&args(&["topbar.exe", "--activate"])), None);
        assert_eq!(activate_request(&args(&["topbar.exe", "--activate", " "])), None);
        assert_eq!(activate_request(&args(&["topbar.exe"])), None);
        assert_eq!(activate_request(&args(&["topbar.exe", "--preview", "menu"])), None);
    }

    use windows_sys::Win32::System::SystemServices::{MK_CONTROL, MK_LBUTTON, MK_MBUTTON, MK_SHIFT};

    #[test]
    fn only_a_plain_shift_left_click_requests_an_instance() {
        let keys = MK_LBUTTON | MK_SHIFT;
        assert!(instance_click(WM_LBUTTONDOWN, keys, false));
        for other in [MK_LBUTTON, MK_LBUTTON | MK_CONTROL, keys | MK_CONTROL, keys | MK_MBUTTON] {
            assert!(!instance_click(WM_LBUTTONDOWN, other, false));
        }
        assert!(!instance_click(WM_LBUTTONDOWN, keys, true));
        assert!(!instance_click(WM_MBUTTONDOWN, MK_MBUTTON | MK_SHIFT, false));
        assert!(!instance_click(WM_RBUTTONDOWN, keys, false));
    }

    #[test]
    fn a_store_shortcut_launches_its_own_app_of_the_package() {
        const CODEX: &str = r"c:\program files\windowsapps\openai.codex_26.1218.6710.0_x64__2p2nqsd0c76g0\chatgpt.exe";
        const CHATGPT: &str = "OpenAI.Codex_2p2nqsd0c76g0!App";
        const SKYDIVE: &str = "OpenAI.Codex_2p2nqsd0c76g0!Skydive";
        // the Apps folder lists Skydive before ChatGPT on some PCs
        let codex = || vec![("Skydive".to_string(), SKYDIVE.to_string()), ("ChatGPT".to_string(), CHATGPT.to_string())];
        let names = |n: &[&str]| n.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        // a pin .lnk that points straight at ChatGPT.exe with no AppUserModelID of its own starts ChatGPT, not Skydive
        assert_eq!(shortcut_target_id(CODEX, "", &names(&["chatgpt.exe", "chatgpt"]), &codex()), Some(CHATGPT.to_string()));
        // a shortcut carrying the AppUserModelID of one app of the package starts that app
        assert_eq!(shortcut_target_id(CODEX, SKYDIVE, &names(&["chatgpt"]), &codex()), Some(SKYDIVE.to_string()));
        assert_eq!(shortcut_target_id(CODEX, CHATGPT, &names(&["skydive"]), &codex()), Some(CHATGPT.to_string()));
        assert_eq!(shortcut_target_id(CODEX, SKYDIVE, &[], &[]), Some(SKYDIVE.to_string()));
        // a package of one app (WhatsApp) starts it without a name to match
        const WHATSAPP: &str = r"c:\program files\windowsapps\5319275a.whatsappdesktop_2.2522.3.0_x64__cv1g1gvanyjgm\whatsapp.root.exe";
        let id = "5319275A.WhatsAppDesktop_cv1g1gvanyjgm!App";
        let whatsapp = vec![("WhatsApp".to_string(), id.to_string())];
        assert_eq!(shortcut_target_id(WHATSAPP, "", &[], &whatsapp), Some(id.to_string()));
        // nothing to go on, or not a package folder at all: no app id
        assert_eq!(shortcut_target_id(CODEX, "", &[], &[]), None);
        assert_eq!(shortcut_target_id(r"c:\program files\app\app.exe", "", &names(&["app"]), &codex()), None);
        assert_eq!(shortcut_target_id("", "", &[], &codex()), None);
    }

    #[test]
    fn game_bar_activates_package_first_and_falls_back_to_uri() {
        let log = RefCell::new(Vec::new());
        assert!(run_game_bar(
            |id| { log.borrow_mut().push(format!("act:{id}")); true },
            |uri| { log.borrow_mut().push(format!("uri:{uri}")); true },
        ));
        assert_eq!(*log.borrow(), vec![format!("act:{GAME_BAR_AUMID}")]);

        log.borrow_mut().clear();
        assert!(run_game_bar(
            |id| { log.borrow_mut().push(format!("act:{id}")); false },
            |uri| { log.borrow_mut().push(format!("uri:{uri}")); true },
        ));
        assert_eq!(*log.borrow(), vec![format!("act:{GAME_BAR_AUMID}"), format!("uri:{GAME_BAR_URI}")]);

        assert!(!run_game_bar(|_| false, |_| false));
    }

    #[test]
    fn shift_click_does_not_run_the_shell_or_a_store_host_directly() {
        assert!(direct_app(r"C:\Program Files\App\App.EXE"));
        for path in ["", "Folder.lnk", "notes.txt", "ApplicationFrameHost.exe", r"C:\Windows\Explorer.exe", r"C:\Program Files\WindowsApps\Package\app.exe"] {
            assert!(!direct_app(path), "{path}");
        }
    }
}
