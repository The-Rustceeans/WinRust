//! topbar: starting our other programs and media keys.
//! (split out of main.rs; shares its items through `super::*`).

use super::*;

/// The junk remover (purge, installed on request): lists what it would delete and asks for YES in its own elevated console.
pub(crate) fn purge_installed() -> bool {
    std::env::var_os("ProgramFiles").is_some_and(|pf| PathBuf::from(pf).join(r"purge\purge.exe").is_file())
}

pub(super) unsafe fn open_purge() {
    if let Some(pf) = std::env::var_os("ProgramFiles") {
        let exe = PathBuf::from(pf).join(r"purge\purge.exe");
        ShellExecuteW(null_mut(), wide("runas").as_ptr(), wide(&exe.to_string_lossy()).as_ptr(), wide("--ask").as_ptr(), null(), SW_SHOWNORMAL);
    }
}

pub(super) unsafe fn open_cleaner() {
    let Some(pf) = std::env::var_os("ProgramFiles") else { return };
    let exe = PathBuf::from(pf).join(r"rtaskmgr\rs-du.exe");
    if exe.is_file() {
        ShellExecuteW(null_mut(), wide("runas").as_ptr(), wide(&exe.to_string_lossy()).as_ptr(), wide("C: --clean --ask").as_ptr(), null(), SW_SHOWNORMAL);
    }
}

pub(super) unsafe extern "system" fn find_launcher(h: HWND, lp: LPARAM) -> i32 {
    let mut cls = [0u16; 32];
    let n = GetClassNameW(h, cls.as_mut_ptr(), 32).max(0) as usize;
    if String::from_utf16_lossy(&cls[..n]) == "rs_launcher" {
        *(lp as *mut HWND) = h;
        return 0;
    }
    1
}

/// Asks the running rs-launcher to show itself by sending the message its Alt+Space hotkey produces.
/// Faking the key presses did not reliably reach it from this (elevated) process. false = it is not running.
pub(super) unsafe fn open_launcher() -> bool {
    let mut h: HWND = null_mut();
    EnumWindows(Some(find_launcher), &mut h as *mut _ as LPARAM);
    if h.is_null() {
        return false;
    }
    AllowSetForegroundWindow(u32::MAX); // else no focus, so no click-outside close (#292)
    PostMessageW(h, WM_HOTKEY, 1, (MOD_ALT | MOD_NOREPEAT) as isize | ((VK_SPACE as isize) << 16));
    true
}

fn terminal_target() -> String {
    let wt = std::env::var_os("LOCALAPPDATA")
        .map(|b| PathBuf::from(b).join(r"Microsoft\WindowsApps\wt.exe"))
        .filter(|p| std::fs::symlink_metadata(p).is_ok_and(|m| !m.is_dir())); // an app alias: is_file() cannot follow it
    match wt {
        Some(p) => p.to_string_lossy().into_owned(),
        None => std::env::var_os("SystemRoot")
            .map(|r| PathBuf::from(r).join(r"System32\WindowsPowerShell\v1.0\powershell.exe").to_string_lossy().into_owned())
            .unwrap_or_else(|| "powershell.exe".into()),
    }
}

/// Opens Windows Terminal when its app execution alias exists, falling back to PowerShell.
pub(crate) unsafe fn open_terminal() {
    open(&wide(&terminal_target()));
}

/// Opens Windows Terminal (or PowerShell) elevated via `runas`.
pub(crate) unsafe fn open_terminal_admin() {
    AllowSetForegroundWindow(u32::MAX);
    ShellExecuteW(null_mut(), wide("runas").as_ptr(), wide(&terminal_target()).as_ptr(), null(), null(), SW_SHOWNORMAL);
}

/// rs-launcher's card modes: the WM_HOTKEY ids of its own hotkeys.
pub(crate) const LAUNCHER_SEARCH: usize = 1;
pub(crate) const LAUNCHER_RUN: usize = 2;
pub(crate) const LAUNCHER_STORE: usize = 3;

/// Opens rs-launcher's card (`launcher_hwnd`) in a mode. The card must take the keyboard, or the typing goes to the window
/// below: its process may come to the front.
pub(crate) unsafe fn show_launcher(h: HWND, mode: usize) {
    crate::run::allow_fg(h);
    PostMessageW(h, WM_HOTKEY, mode, 0);
}

/// Right-click menu of the Start button (Win+X): opens at screen x `cx`.
pub(super) unsafe fn start_menu(cx: i32) {
    let (mut items, mut targets, mut letters) = (Vec::new(), Vec::new(), Vec::new());
    let hibernate = winrust_common::power::can_hibernate();
    let update = crate::mac() && crate::mac::update_waits(); // a Windows update waits for the restart (the macOS style)
    for ((i, (ru, en, ja, pt, zh, to)), k) in WINX_TOOLS.iter().chain(WINX_POWER.iter()).enumerate().zip(WINX_KEYS) {
        if *to == "!hibernate" && !hibernate {
            continue; // switched off in Windows: the item would do nothing (#458)
        }
        let it = match *to {
            "!restart" if update => fly::MItem::new(t!("Обновить и перезагрузить", "Update and restart", ar: "التحديث وإعادة التشغيل", tw: "更新並重新啟動", zh: "更新并重启", es: "Actualizar y reiniciar", uk: "Оновити та перезавантажити", fr: "Mettre à jour et redémarrer", de: "Aktualisieren und neu starten", tr: "Güncelle ve yeniden başlat", pl: "Zaktualizuj i uruchom ponownie")),
            "!shutdown" if update => fly::MItem::new(t!("Обновить и выключить", "Update and shut down", ar: "التحديث وإيقاف التشغيل", tw: "更新並關機", zh: "更新并关机", es: "Actualizar y apagar", uk: "Оновити та завершити роботу", fr: "Mettre à jour et arrêter", de: "Aktualisieren und herunterfahren", tr: "Güncelle ve kapat", pl: "Zaktualizuj i zamknij system")),
            _ => fly::MItem::new(winrust_common::tables::extra(en, t!(*ru, *en, ja: *ja, pt: *pt, zh: *zh))),
        };
        items.push(if i == WINX_TOOLS.len() { it.sep() } else { it });
        targets.push(*to);
        letters.push(k);
    }
    let head = (null_mut(), "\u{E700}", t!("Пуск", "Start", ar: "ابدأ", ja: "開始", pt: "Iniciar", zh: "启动", es: "Iniciar", fr: "Démarrer", tr: "Başlat", tw: "開始", uk: "Пуск", pl: "Start").to_string(), String::new());
    fly::menu(cx, Some(head), items, move |i| {
        let Some(&to) = targets.get(i) else { return };
        let quiet = |c: &mut Command| { let _ = c.creation_flags(NO_WINDOW).spawn(); };
        match to {
            "!term" => open_terminal(),
            "!term_admin" => open_terminal_admin(),
            "!run" => run_box(),
            "!desktop" => winrust_common::desktop::toggle(),
            "!taskview" => keys(&[VK_LWIN, VK_TAB]), // virtual desktops (#83)
            "!lock" => if ask_power(0) { quiet(Command::new("rundll32.exe").args(["user32.dll,LockWorkStation"])) },
            "!sleep" => if ask_power(1) { fly::sleep_now() },
            "!hibernate" => if ask_power(4) { quiet(Command::new("shutdown").arg("/h")) },
            "!restart" => if ask_power(2) && !(update && crate::mac::power_with_update(true)) { quiet(Command::new("shutdown").args(winrust_common::power::Action::Restart.shutdown_args().unwrap_or(&["/r", "/t", "0"]))) },
            "!shutdown" => if ask_power(3) && !(update && crate::mac::power_with_update(false)) { quiet(Command::new("shutdown").args(winrust_common::power::Action::ShutDown.shutdown_args().unwrap_or(&["/s", "/t", "0"]))) },
            _ => open(&wide(to)),
        }
    });
    fly::menu_keys(letters);
}

pub(crate) fn winrust_settings() -> Option<PathBuf> {
    std::env::var_os("ProgramFiles").map(|p| PathBuf::from(p).join(r"rust-settings\rust-settings.exe")).filter(|p| p.is_file())
}
/// Redirects "Bar settings" to WinRust Settings' Topbar page when installed; falls back to the built-in window.
pub(crate) unsafe fn open_bar_settings() {
    if !winrust_settings().is_some_and(|exe| winrust_common::launch::executable_args(&exe, &["topbar"])) {
        bar_settings();
    }
}

pub(super) unsafe fn open_file_manager(exe: &std::path::Path, new_window: bool) {
    AllowSetForegroundWindow(u32::MAX);
    i18n::files::Target::Default.launch(exe, new_window);
}

/// True when `rust-explorer`'s `start-dir.txt` holds a user-chosen opening path.
pub(crate) fn has_custom_start_dir(path: &std::path::Path) -> bool {
    std::fs::read_to_string(path)
        .ok()
        .is_some_and(|s| s.trim_start_matches('\u{feff}').lines().map(str::trim).any(|l| !l.trim_matches('"').trim().is_empty()))
}

/// Returns `Some(rx)` when Win+E / `APPCOMMAND_LAUNCH_APP1` should launch `rust-explorer` with no path argument
/// to honor its custom start folder; `None` keeps the traditional This PC target.
pub(crate) fn files_shortcut_replacement(replacement: Option<PathBuf>, has_custom_start: bool) -> Option<PathBuf> {
    replacement.filter(|_| has_custom_start)
}

/// Opens the file manager for Win+E and `APPCOMMAND_LAUNCH_APP1`: honors `rust-explorer`'s custom start folder
/// when configured, otherwise keeps Windows' traditional This PC target.
pub(crate) unsafe fn open_files_shortcut() {
    let custom = std::env::var_os("APPDATA")
        .filter(|v| !v.is_empty())
        .map(|a| PathBuf::from(a).join(r"rust-explorer\start-dir.txt"))
        .is_some_and(|p| has_custom_start_dir(&p));
    if let Some(rx) = files_shortcut_replacement(i18n::replacement_file_manager(), custom) {
        open_file_manager(&rx, false);
    } else {
        open(&wide(winrust_common::THIS_PC));
    }
}

/// Extracts the `APPCOMMAND_*` code from a `WM_APPCOMMAND` / `HSHELL_APPCOMMAND` `lParam`.
pub(super) fn appcommand_of(lp: LPARAM) -> u32 {
    (((lp as usize >> 16) & 0xFFFF) & !(FAPPCOMMAND_MASK as usize)) as u32
}

/// Dispatches shell-level media and launch `APPCOMMAND_*` keys when Explorer is not running (#572).
pub(super) unsafe fn handle_appcommand(hwnd: HWND, cmd: u32) -> bool {
    match cmd {
        APPCOMMAND_VOLUME_UP => { crate::popups::request_vol_osd(); PostMessageW(hwnd, VOLKEY, 0, 0); true }
        APPCOMMAND_VOLUME_DOWN => { crate::popups::request_vol_osd(); PostMessageW(hwnd, VOLKEY, 1, 0); true }
        APPCOMMAND_VOLUME_MUTE => { crate::popups::request_vol_osd(); PostMessageW(hwnd, VOLKEY, 2, 0); true }
        APPCOMMAND_MEDIA_PREVIOUSTRACK => { quick::media(0); true }
        APPCOMMAND_MEDIA_PLAY_PAUSE => { quick::media(1); true }
        APPCOMMAND_MEDIA_NEXTTRACK => { quick::media(2); true }
        APPCOMMAND_MEDIA_STOP => { quick::media(3); true }
        APPCOMMAND_MEDIA_PLAY => { quick::media(4); true }
        APPCOMMAND_MEDIA_PAUSE => { quick::media(5); true }
        APPCOMMAND_LAUNCH_APP2 => { open(&wide("calc.exe")); true }
        APPCOMMAND_LAUNCH_APP1 => { open_files_shortcut(); true }
        APPCOMMAND_LAUNCH_MAIL => { open(&wide("mailto:")); true }
        APPCOMMAND_BROWSER_SEARCH => open_launcher(),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn custom_start_dir_detection_ignores_missing_and_blank_files() {
        let dir = std::env::temp_dir().join(format!("topbar-start-dir-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("start-dir.txt");

        assert!(!has_custom_start_dir(&file));
        std::fs::write(&file, "  \r\n\t ").unwrap();
        assert!(!has_custom_start_dir(&file));
        std::fs::write(&file, "\u{feff}\"\"\n").unwrap();
        assert!(!has_custom_start_dir(&file));

        std::fs::write(&file, r"D:\Work").unwrap();
        assert!(has_custom_start_dir(&file));
        std::fs::write(&file, winrust_common::THIS_PC).unwrap();
        assert!(has_custom_start_dir(&file));

        let rx = PathBuf::from(r"C:\Program Files\rust-explorer\rust-explorer.exe");
        assert_eq!(files_shortcut_replacement(Some(rx.clone()), true), Some(rx.clone()));
        assert_eq!(files_shortcut_replacement(Some(rx), false), None);
        assert_eq!(files_shortcut_replacement(None, true), None);

        let _ = std::fs::remove_dir_all(&dir);
    }
}
