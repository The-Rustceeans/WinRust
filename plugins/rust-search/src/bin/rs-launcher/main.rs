// Alt+Space opens a search card; results come from the `rs --serve` services (one pipe per drive).
// Type to search, Up/Down (or mouse) to pick, Enter to open, Ctrl+Enter to show in Explorer,
// Ctrl+Shift+C to copy the path, Esc to close.
// `rs-launcher --autostart` registers it to start at logon.
//
// Everything is drawn by hand into one back buffer (GDI+ for the anti-aliased shapes, GDI for ClearType
// text), so the window can animate: fade + slide on show, a selection highlight that glides between
// rows, and a height that eases as results come and go.
#![windows_subsystem = "windows"]
#![allow(unsafe_op_in_unsafe_fn)]
#[path = "../../common.rs"]
mod common;
#[path = "../../regsweep.rs"]
mod regsweep;
#[path = "../../run.rs"]
mod run;
#[path = "../../quick.rs"]
mod quick;
#[path = "../../script.rs"]
mod script;
#[path = "../../signed.rs"]
mod signed;
#[path = "../../store_win.rs"]
mod store_win;
#[path = "../../issue_win.rs"]
mod issue_win;
#[path = "../../apps_win.rs"]
mod apps_win;
#[path = "../../script_host.rs"]
mod script_host;
#[path = "../../mods_rt.rs"]
mod mods_rt;
#[path = "../../recent.rs"]
mod recent;
#[path = "../../launcher_edit.rs"]
mod editor;
use editor::{chip, history_h};
use std::{
    cell::RefCell,
    collections::HashMap,
    fs,
    mem::{size_of, zeroed},
    ptr::{null, null_mut},
    time::Instant,
};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::{
        Dwm::DwmSetWindowAttribute,
        Gdi::*,
        GdiPlus::{
            FillModeAlternate, GdipAddPathArc, GdipClosePathFigure, GdipCreateFromHDC, GdipCreatePath, GdipCreateSolidFill, GdipDeleteBrush, GdipDeleteGraphics, GdipDeletePath, GdipFillPath,
            GdipSetSmoothingMode, GdiplusStartup, GdiplusStartupInput, GpBrush, GpGraphics, GpPath, GpSolidFill, SmoothingModeAntiAlias,
        },
    },
    Storage::FileSystem::{FILE_ATTRIBUTE_DIRECTORY, FILE_ATTRIBUTE_REPARSE_POINT},
    System::LibraryLoader::GetModuleHandleW,
    UI::{
        Input::KeyboardAndMouse::*,
        Shell::{
            FO_DELETE, FOF_ALLOWUNDO, FOF_NOERRORUI, FOF_SILENT, SHFILEINFOW, SHFILEOPSTRUCTW, SHFileOperationW, SHGFI_ICON, SHGFI_LARGEICON, SHGFI_USEFILEATTRIBUTES, SHGetFileInfoW,
            ShellExecuteW,
        },
        WindowsAndMessaging::*,
    },
};

use winrust_common::content;
use winrust_common::style::{pal, style, ui_face};
mod format;
mod hotkeys;
mod ime;
mod input;
mod launch;
mod lifecycle;
mod menu;
mod mods;
mod purge;
mod render;
mod render_purge;
mod state;
mod wndproc;
use format::*;
use hotkeys::*;
use ime::*;
use input::*;
use launch::*;
use lifecycle::*;
use menu::*;
use mods::*;
use purge::*;
use render::*;
use render_purge::*;
use state::*;
use wndproc::*;

fn kill_search_host() {
    winrust_common::proc::pids("SearchHost.exe").into_iter().for_each(winrust_common::proc::kill);
}

/// Ends SearchHost the moment it opens a window (a WinEvent, no polling: a process snapshot costs ~9 ms, every 2 s that was
/// the launcher's whole idle CPU). A full look every 30 s catches one that never makes a window.
fn search_host_guard() {
    use windows_sys::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook};
    unsafe extern "system" fn created(_: HWINEVENTHOOK, _: u32, w: HWND, id: i32, child: i32, _: u32, _: u32) {
        thread_local! { static LAST: std::cell::Cell<u32> = const { std::cell::Cell::new(0) }; } // one app opens many windows in a row
        let mut pid = 0u32;
        if id != 0 || child != 0 || unsafe { GetWindowThreadProcessId(w, &mut pid) } == 0 || pid == 0 || LAST.replace(pid) == pid {
            return;
        }
        if winrust_common::proc::exe_name(pid).is_some_and(|n| n.eq_ignore_ascii_case("SearchHost.exe")) {
            winrust_common::proc::kill(pid);
        }
    }
    kill_search_host();
    unsafe {
        // EVENT_OBJECT_CREATE, out of context (delivered in this thread's GetMessageW), not for our own windows
        SetWinEventHook(0x8000, 0x8000, null_mut(), Some(created), 0, 0, 0x0002);
        SetTimer(null_mut(), 0, 30_000, None);
        let mut m: MSG = zeroed();
        while winrust_common::msg::next(&mut m) {
            if m.message == WM_TIMER {
                kill_search_host();
            }
        }
    }
}

fn main() {
    if winrust_common::extract::serve_filter() {
        return;
    }
    if winrust_common::launch::args().nth(1).as_deref() == Some("--check") {
        std::process::exit(mods_rt::check_cli(&winrust_common::launch::args().nth(2).unwrap_or_default()));
    }
    if winrust_common::launch::args().nth(1).as_deref() == Some("--autostart") {
        let exe = std::env::current_exe().unwrap();
        let ok = std::process::Command::new(winrust_common::launch::system_program("reg"))
            .args(winrust_common::reg::user_args(&["add", r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run", "/v", "rs-launcher", "/t", "REG_SZ", "/d", &format!("\"{}\"", exe.display()), "/f"]))
            .status()
            .map(|s| s.success())
            .unwrap_or(false);
        std::process::exit(if ok { 0 } else { 1 });
    }
    if winrust_common::launch::leave_job() {
        return;
    }
    unsafe {
        SetProcessDPIAware();
        let dc = GetDC(null_mut());
        let scale = GetDeviceCaps(dc, LOGPIXELSX as i32) as f32 / 96.0;
        ReleaseDC(null_mut(), dc);

        let (mut token, mut input): (usize, GdiplusStartupInput) = (0, zeroed());
        input.GdiplusVersion = 1;
        GdiplusStartup(&mut token, &input, null_mut());

        let hi = GetModuleHandleW(null());
        let cls = wide("rs_launcher");
        RegisterClassW(&WNDCLASSW {
            style: CS_DROPSHADOW | CS_DBLCLKS,
            lpfnWndProc: Some(wndproc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: hi,
            hIcon: null_mut(),
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            hbrBackground: null_mut(),
            lpszMenuName: null(),
            lpszClassName: cls.as_ptr(),
        });
        let main = CreateWindowExW(WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_TOPMOST, cls.as_ptr(), wide(launcher_title()).as_ptr(), WS_POPUP, 0, 0, 10, 10, null_mut(), null_mut(), hi, null());
        if main.is_null() {
            let msg = wide(&winrust_common::tf!("cannot create window (error {})", "cannot create window (error {})", ar: "تعذر إنشاء النافذة (الخطأ {})", zh: "无法创建搜索窗口（错误代码 {}）", es: "no se puede crear la ventana (error {})", tw: "無法建立視窗（錯誤 {}）", uk: "не вдалося створити вікно (помилка {})", fr: "impossible de créer la fenêtre (erreur {})", de: "Fenster kann nicht erstellt werden (Fehler {})", tr: "pencere oluşturulamadı (hata {})", it: "impossibile creare la finestra (errore {})", GetLastError()));
            MessageBoxW(null_mut(), msg.as_ptr(), wide(launcher_title()).as_ptr(), MB_ICONERROR);
            return;
        }

        winrust_common::shortcuts::allow_broadcast(main as _);
        SetTimer(main, T_SHORTCUTS, 30_000, None);
        st(|s| s.scale = scale);
        winrust_common::apps::refresh_if_older(std::time::Duration::ZERO); // read once now: the first search must not wait
        apply_style(main);

        if sync_hotkeys(main, true) == Some(false) {
            let key = winrust_common::shortcuts::get(winrust_common::shortcuts::Action::SearchOpen).display();
            let text = winrust_common::tf!("{} занят (запускатель уже работает?)", "{} is taken (is the launcher already running?)", ar: "{} مستخدم (هل المشغّل يعمل بالفعل؟)", ja: "{} は使用中です（ランチャーが既に実行中では？）", pt: "{} está em uso (o iniciador já está em execução?)", zh: "{} 已被占用（启动器是否已在运行？）", es: "{} está ocupado (¿el iniciador ya está en ejecución?)", tw: "{} 已被佔用（啟動器是否已在執行中？）", uk: "{} зайнято (запускач уже працює?)", fr: "{} est déjà pris (le lanceur est-il déjà ouvert ?)", de: "{} ist belegt (läuft der Starter bereits?)", tr: "{} kullanımda (başlatıcı zaten çalışıyor mu?)", it: "{} è occupato (il launcher è già in esecuzione?)", key);
            MessageBoxW(null_mut(), wide(&text).as_ptr(), wide(launcher_title()).as_ptr(), MB_ICONERROR);
            return;
        }
        load_mods(main);
        run_startups(&st(|s| s.mods.clone()));
        // SearchHost is started by svchost as a packaged app, which ignores the IFEO block the installer sets: end it whenever it appears.
        // Only when the installer's block is present (an uninstalled / unblocked setup must get its search back).
        let blocked = winrust_common::reg::exists(r"HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Image File Execution Options\SearchHost.exe", Some("Debugger"));
        if blocked {
            std::thread::spawn(search_host_guard);
        }
        let mut msg: MSG = zeroed();
        while winrust_common::msg::next(&mut msg) {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}


#[cfg(test)]
mod tests {
    use super::*;
    use std::os::windows::process::CommandExt;

    #[test]
    fn profile_folders_are_protected_but_not_their_files() {
        let home = std::env::var("USERPROFILE").unwrap();
        for f in ["AppData", r"AppData\Roaming", "Documents", "Desktop"] {
            assert!(protected(&format!("{home}\\{f}")), "{f}");
        }
        // `CommonProgramFiles` is a machine default, but a test process may run without it (the shell here
        // does), so a missing variable is skipped rather than panicking the suite.
        if let Ok(cpf) = std::env::var("CommonProgramFiles") {
            assert!(protected(&cpf));
        }
        assert!(!protected(&format!(r"{home}\Documents\a.txt")) && !protected(&format!(r"{home}\Projects")));
    }

    #[test]
    fn wipe_unlocks_read_only_and_never_follows_junctions() {
        let base = std::env::temp_dir().join("rs-wipe-test-7c1d");
        let _ = fs::remove_dir_all(&base);
        let (doomed, outside) = (base.join("doomed"), base.join("outside"));
        fs::create_dir_all(doomed.join("sub")).unwrap();
        fs::create_dir_all(&outside).unwrap();
        let ro = doomed.join("sub").join("ro.txt");
        fs::write(&ro, "x").unwrap();
        let mut perm = fs::metadata(&ro).unwrap().permissions();
        perm.set_readonly(true);
        fs::set_permissions(&ro, perm).unwrap();
        fs::write(outside.join("keep.txt"), "keep").unwrap();
        let link = doomed.join("link");
        assert!(std::process::Command::new("cmd").args(["/c", "mklink", "/J"]).arg(&link).arg(&outside).creation_flags(0x0800_0000).output().unwrap().status.success());

        assert_eq!(measure(&doomed), (2, 1), "ro.txt + the junction itself, target not counted");
        let mut failed = Vec::new();
        wipe(&doomed, &mut failed);
        assert!(failed.is_empty(), "{failed:?}");
        assert!(!doomed.exists());
        assert!(outside.join("keep.txt").exists(), "junction target must survive");
        fs::remove_dir_all(&base).unwrap();
    }

    #[test]
    fn copy_path_gives_files_and_programs_but_not_rows_without_a_path() {
        assert_eq!(path_text(r"C:\My files\a b.txt").as_deref(), Some(r#""C:\My files\a b.txt""#));
        assert_eq!(path_text(r"shell:AppsFolder\C:\Tools\x.exe").as_deref(), Some(r#""C:\Tools\x.exe""#));
        assert_eq!(path_text(r"shell:AppsFolder\Microsoft.WindowsCalculator_8wekyb3d8bbwe!App"), None);
        let sum = quick::answers("2+2", &[], Vec::new);
        assert!(!sum.is_empty() && sum.iter().all(|r| path_text(r).is_none()), "{sum:?}");
    }

    #[test]
    fn sizes() {
        assert_eq!(size_text(512), "512 B");
        assert_eq!(size_text(1536), "1.5 KB");
        assert_eq!(size_text(5 * 1_048_576), "5.0 MB");
    }

    #[test]
    fn purge_working_hint_follows_search_shortcuts() {
        use winrust_common::shortcuts::{Action, MOD_CONTROL, NONE, Shortcut};
        assert!(purge_working_hint(Action::SearchOpen.default(), Action::SearchWinS.default()).contains("Alt+Space"));
        assert!(purge_working_hint(Shortcut::new(MOD_CONTROL, 0x20), Action::SearchWinS.default()).contains("Ctrl+Space"));
        assert!(purge_working_hint(NONE, Action::SearchWinS.default()).contains("Win+S"));
        let off = purge_working_hint(NONE, NONE);
        assert!(!off.contains("Alt+Space") && !off.contains("Win+S") && !off.contains("none"), "{off}");
    }

    #[test]
    fn launcher_hotkey_sig_tracks_only_search_hotkeys_and_bar() {
        use winrust_common::shortcuts::{defaults, Action, MOD_CONTROL, Shortcut};
        let t = defaults();
        let mut other_tool = t;
        other_tool[Action::ExplorerRefresh as usize] = Shortcut::new(MOD_CONTROL, 0x52);
        assert_eq!(launcher_hotkey_sig(&t, false), launcher_hotkey_sig(&other_tool, false));

        let mut search_changed = t;
        search_changed[Action::SearchOpen as usize] = Shortcut::new(MOD_CONTROL, 0x20);
        assert_ne!(launcher_hotkey_sig(&t, false), launcher_hotkey_sig(&search_changed, false));
        assert_ne!(launcher_hotkey_sig(&t, false), launcher_hotkey_sig(&t, true));
    }
}

#[cfg(test)]
mod query_utf16_tests {
    use super::*;

    #[test]
    fn rejects_split_han_pair_at_limit_but_accepts_it_when_room_exists() {
        let c = '\u{20000}';
        let mut pair = [0u16; 2];
        c.encode_utf16(&mut pair);
        let mut state = St { text: vec![0x4e2d; 199], ..St::default() };
        assert!(!append_input(&mut state, pair[0]));
        assert_eq!(state.text.len(), 199);
        assert!(!append_input(&mut state, pair[1]));
        assert_eq!(String::from_utf16(&state.text).unwrap(), "\u{4e2d}".repeat(199));
        state.text.pop();
        assert!(!append_input(&mut state, pair[0]));
        assert!(append_input(&mut state, pair[1]));
        assert_eq!(String::from_utf16(&state.text).unwrap(), "\u{4e2d}".repeat(198) + "\u{20000}");
    }

    #[test]
    fn waits_for_valid_input_before_replacing_selection() {
        let mut state = St { text: vec![65, 66], all: true, ..St::default() };
        assert!(!append_input(&mut state, 0xdc00));
        assert!(!append_input(&mut state, 0xd840));
        assert!(state.all);
        assert_eq!(state.text, [65, 66]);
        assert!(append_input(&mut state, 0xdc00));
        assert!(!state.all);
        assert_eq!(String::from_utf16(&state.text).unwrap(), "\u{20000}");
    }
}
