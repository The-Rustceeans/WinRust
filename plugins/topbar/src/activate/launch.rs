use super::*;

pub(crate) unsafe fn close_window(w: HWND) {
    use windows_sys::Win32::Foundation::{ERROR_ACCESS_DENIED, GetLastError};
    if PostMessageW(w, WM_CLOSE, 0, 0) == 0 && GetLastError() == ERROR_ACCESS_DENIED {
        let mut pid = 0u32;
        GetWindowThreadProcessId(w, &mut pid);
        if pid == 0 { return; }
        // ShellExecuteW waits for the UAC prompt.
        crate::shared::spawn(move || {
            ShellExecuteW(null_mut(), wide("runas").as_ptr(), wide("taskkill.exe").as_ptr(), wide(&format!("/PID {pid}")).as_ptr(), null(), SW_HIDE);
        });
    }
}

/// Only Shift + left button, never Ctrl+Shift or a second mouse button.
pub(super) fn instance_click(msg: u32, keys: u32, other_modifier: bool) -> bool {
    use windows_sys::Win32::System::SystemServices::{MK_LBUTTON, MK_SHIFT};
    msg == WM_LBUTTONDOWN && keys == (MK_LBUTTON | MK_SHIFT) && !other_modifier
}

/// Read the modifiers at mouse-down. On the main bar the action still waits for a matching release without a drag.
pub(crate) unsafe fn shift_click(msg: u32, wp: WPARAM) -> bool {
    instance_click(msg, wp as u32, [VK_MENU, VK_LWIN, VK_RWIN].iter().any(|&vk| GetKeyState(vk as i32) < 0))
}

/// Only a real executable can be relaunched directly. A shortcut of the shell or a packaged app has its own handler.
pub(super) fn direct_app(path: &str) -> bool {
    let path = path.to_lowercase().replace('/', "\\");
    let file = path.rsplit('\\').next().unwrap_or_default();
    file.ends_with(".exe") && !matches!(file, "applicationframehost.exe" | "explorer.exe") && !path.contains(r"\windowsapps\")
}

/// The same action for an idle pin, one window or a group, on both bars. Single-instance apps may reuse a window.
pub(crate) unsafe fn launch_instance(button: DragButton) {
    thumbs::hide_preview();
    AllowSetForegroundWindow(u32::MAX);
    match button {
        DragButton::Pin(lnk) => {
            let path = wstr_of(&lnk);
            if let Some(rx) = file_manager::replacement() && let Some(target) = file_manager::target(&path, &rx) {
                target.launch(&rx, true);
                return;
            }
            // Read the actual link, not lnk_target's fallback to an icon path.
            let exe = file_manager::link_path(&lnk).filter(|p| direct_app(p)).unwrap_or_default();
            if exe.is_empty() && msix_app_id(&path).is_some_and(|id| activate_app(&id)) {
                return;
            }
            i18n::launch::new_instance(&exe, &lnk_args(&lnk), &path);
        }
        DragButton::Window(w) => {
            let w = w as HWND;
            let exe = exe_of(w);
            if let Some(rx) = file_manager::replacement().filter(|_| file_manager::window(w, &exe)) {
                open_file_manager(&rx, true);
            } else if std::path::Path::new(&exe).file_name().is_some_and(|n| n.eq_ignore_ascii_case("explorer.exe")) {
                i18n::launch::program("explorer.exe"); // Explorer's windows have no app id to activate (#880)
            } else if direct_app(&exe) && !is_host(&exe) {
                i18n::launch::new_instance(&exe, "", "");
            } else {
                let id = win_aumid(w);
                if id.contains('!') { activate_app(&id); }
            }
        }
    }
}

/// The app id to activate for a shortcut whose target is `target`, the AppUserModelID `known` the shortcut carries
/// ("" if none) and the exe's own names `names`: the app `pick_app_id` picks for the package `target` lies in,
/// the rule the icons use (#2072). None for a target outside a package folder, or a package whose apps name neither.
pub(super) fn shortcut_target_id(target: &str, known: &str, names: &[String], entries: &[(String, String)]) -> Option<String> {
    let (family, _) = msix_family(target)?;
    pick_app_id(&family, known, names, entries)
}

/// App id of the Store app a .lnk of a pin points into (its package folder) or names (no file target), None for anything else.
/// A package can hold several apps that run one exe - ChatGPT and Skydive are both ChatGPT.exe (#2072) - so the id
/// is never the package's first Apps folder entry: the shortcut's own AppUserModelID first, else the app whose Start
/// menu name is the exe's own (`shortcut_target_id`).
unsafe fn msix_app_id(lnk: &str) -> Option<String> {
    if lnk.to_lowercase().ends_with(".lnk") && file_manager::link_path(&wide(lnk)).is_some_and(|p| p.is_empty()) {
        return Some(lnk_aumid(&wide(lnk))).filter(|id| packaged(id));
    }
    let w = wide(lnk);
    let target = lnk_target(&w);
    // the exe's version strings and the Apps folder listing only for a shortcut into a package folder
    let (family, _) = msix_family(&target)?;
    let known = lnk_aumid(&w);
    let names = if known.trim().to_lowercase().starts_with(&format!("{family}!")) { vec![] } else { exe_names(&target) };
    shortcut_target_id(&target, &known, &names, &fly::apps_folder())
}

pub(super) const GAME_BAR_AUMID: &str = "Microsoft.XboxGamingOverlay_8wekyb3d8bbwe!App";
pub(super) const GAME_BAR_URI: &str = "ms-gamebar:";

pub(super) fn run_game_bar(activate: impl FnOnce(&str) -> bool, fallback: impl FnOnce(&str) -> bool) -> bool {
    activate(GAME_BAR_AUMID) || fallback(GAME_BAR_URI)
}

/// Opens Xbox Game Bar when Explorer is absent or Win was swallowed (Win+G, #3194).
/// Dismisses any open flyout immediately before activation so no fading ghost window steals focus
/// and closes the overlay, then activates the packaged app de-elevated (falling back to `ms-gamebar:`).
pub(crate) unsafe fn open_game_bar() {
    AllowSetForegroundWindow(u32::MAX);
    fly::close_now();
    crate::shared::spawn(|| unsafe {
        run_game_bar(|id| activate_app(id), winrust_common::launch::program);
    });
}

/// Starts a Store app by its app id. false = it did not start (the caller falls back to explorer).
/// The activation manager starts the app with the CALLER's token. The bar runs elevated (the logon task), so a Store app
/// opened from it (Terminal, Notepad) came up as administrator, and an elevated app cannot receive files dragged in
/// from normal windows (UIPI). Elevated, the bar therefore has `topbar --activate <id>` do it with the desktop user's token.
/// Never with the bar's admin token: when the helper cannot start, false lets the caller's own fallback run.
pub(super) unsafe fn activate_app(aumid: &str) -> bool {
    if winrust_common::proc::elevated() {
        let Ok(exe) = std::env::current_exe() else { return false };
        AllowSetForegroundWindow(u32::MAX); // ASFW_ANY: the helper's app has to come to the front
        return winrust_common::launch::executable_args(&exe, &["--activate", aumid]);
    }
    winrust_common::apps::activate(aumid)
}

/// `topbar --activate <app id>`: the app id after the flag, None without one.
pub(crate) fn activate_request(args: &[String]) -> Option<&str> {
    let i = args.iter().position(|a| a == "--activate")?;
    args.get(i + 1).map(String::as_str).filter(|id| !id.trim().is_empty())
}

/// Starts a Store app with this process's own token.
pub(crate) unsafe fn activate_here(aumid: &str) -> bool {
    use windows::Win32::UI::Shell::{ACTIVATEOPTIONS, ApplicationActivationManager, IApplicationActivationManager};
    CoCreateInstance::<_, IApplicationActivationManager>(&ApplicationActivationManager, None, CLSCTX_ALL)
        .and_then(|m| m.ActivateApplication(PCWSTR(wide(aumid).as_ptr()), PCWSTR::null(), ACTIVATEOPTIONS(0)))
        .is_ok()
}

/// A Store app's id is `family!app`.
pub(crate) fn packaged(aumid: &str) -> bool {
    aumid.contains('!')
}

/// Opens a file, shortcut, URI or program with the desktop user's normal token: the bar itself may run elevated (see the
/// launcher), and everything started from it must not inherit that.
pub(crate) unsafe fn open(path: &[u16]) {
    let n = path.iter().position(|&c| c == 0).unwrap_or(path.len());
    let p = String::from_utf16_lossy(&path[..n]);
    // the bar never takes the foreground (WS_EX_NOACTIVATE), so what it starts (via explorer / runas) may not come to the
    // front either; it did get the click, which lets it hand that right on (#207)
    AllowSetForegroundWindow(u32::MAX); // ASFW_ANY
    if winrust_common::open_this_pc(&p) {
        return;
    }
    if p.to_lowercase().ends_with(".lnk") || p.to_lowercase().ends_with(".appref-ms") {
        bump(&p);
    }
    if p.to_lowercase().starts_with("ms-settings:") {
        return winrust_common::settings::open(&p); // needs Explorer as shell: it is started for the time Settings is open
    }
    if let Some(exe) = file_manager::replacement() && let Some(target) = file_manager::target(&p, &exe) {
        target.launch(&exe, false);
        return;
    }
    // A .lnk pointing at a real desktop exe (Helium's chrome.exe, etc.): start the target directly with the
    // shortcut's arguments and the session user's normal token instead of routing through explorer.exe,
    // which adds a whole extra shell process hop and drops the click's foreground handoff. A shortcut with its own
    // Start in, Run as administrator or Run minimized / maximized keeps going through the shell, which applies them.
    if p.to_lowercase().ends_with(".lnk")
        && !file_manager::lnk_needs_shell(path)
        && let Some(exe) = file_manager::link_path(path).filter(|e| direct_app(e))
        && winrust_common::launch::executable_cmdline(std::path::Path::new(&exe), &lnk_args(path))
    {
        return;
    }
    // Store (MSIX) apps: by app id through the activation manager. A path into the protected package folder ("no app
    // associated") and shell:AppsFolder via explorer ("class not registered" when Explorer is not the shell) both fail.
    let aumid = if p.to_lowercase().starts_with(r"shell:appsfolder\") { Some(p[r"shell:appsfolder\".len()..].to_string()) } else { msix_app_id(&p) };
    // A desktop program listed in the Apps folder (Remote Desktop, Control Panel) has no package: the activation manager
    // cannot start it, and only an Explorer with the user's token opens its shell address (#1244).
    if let Some(id) = aumid {
        if !packaged(&id) {
            let explorer = std::path::PathBuf::from(std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into())).join("explorer.exe");
            if winrust_common::launch::executable_args(&explorer, &[&p]) {
                return;
            }
        } else if activate_app(&id) {
            return;
        }
    }
    // A program is a path to Explorer, and Explorer is not the shell on a WinRust machine: `explorer.exe wt.exe` only
    // opens a folder window, so the Win+X "Terminal" item showed the file manager and a task manager never started.
    if winrust_common::launch::is_program(&p) {
        winrust_common::launch::program(&p);
        return;
    }
    // Everything else through explorer.exe: it hands paths, shortcuts, shell addresses and URIs to the shell with the
    // desktop user's normal token. ShellExecuteW from here would inherit this bar's admin rights, and an elevated app
    // cannot receive files dragged in from normal windows (UIPI), and PrtSc / Win+Shift+S (ms-screenclip:) do not work
    // when started elevated. With an argument and no explorer shell running, explorer.exe hands the target to its COM
    // host and does not become a shell or raise a taskbar.
    if Command::new("explorer.exe").arg(&p).spawn().is_err() {
        ShellExecuteW(null_mut(), wide("open").as_ptr(), wide(&p).as_ptr(), null(), null(), SW_SHOWNORMAL);
    }
}

