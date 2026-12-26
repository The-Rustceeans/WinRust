#![windows_subsystem = "windows"]
// wiztree [X:]  Disk usage treemap: NTFS MFT, or a directory walk on ReFS and other file systems (the same reader as rs-du, from winrust-common).
// Click a folder: go in. Right click / Backspace: up. Click a file: show it in Explorer. Tab: next drive. F5: rescan. Esc: quit.
// Needs admin for the NTFS MFT (raw volume); starts itself elevated (UAC) when it is not.
// shortcuts: one level of the tree at a time, expand Other to see smaller entries; a folder's own index size is not counted (see common/src/mft.rs).
// limitations: on the directory-walk path hard links count per entry, ReFS block clones can push allocated totals above physical usage,
// inaccessible folders are skipped and reported in the status line, and on NTFS attribute lists are not followed
// (extension records found in the MFT are merged; data outside the read MFT range can be missed).
mod layout;
mod scan;
mod ui;

use std::ptr::{null, null_mut};
use ui::{proc, rescan, title_bar};
use winrust_common::t;
use windows_sys::Win32::{
    Foundation::*,
    System::LibraryLoader::GetModuleHandleW,
    UI::{Shell::{IsUserAnAdmin, ShellExecuteW}, WindowsAndMessaging::*},
};

pub(crate) fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

/// The token's elevation type: 3 is the split token Explorer gives, which a UAC request raises. Anything else without admin
/// rights cannot be raised from here: a standard user (1), or the "basic user" token `runas /trustlevel` derives from an
/// elevated one (WinRust starts the bar, the search and what they open with it), which still says 2 (full). From that one
/// a UAC request quietly starts another copy without rights.
fn elevation() -> i32 {
    use windows_sys::Win32::{Security::{GetTokenInformation, TOKEN_QUERY, TokenElevationType}, System::Threading::{GetCurrentProcess, OpenProcessToken}};
    unsafe {
        let (mut tok, mut kind, mut n) = (null_mut(), 0i32, 0u32);
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut tok) == 0 {
            return 1;
        }
        let ok = GetTokenInformation(tok, TokenElevationType, (&mut kind as *mut i32).cast(), 4, &mut n) != 0;
        CloseHandle(tok);
        if ok { kind } else { 1 }
    }
}

/// Explorer is the shell (not WinRust's file manager): it can start a program with its own token.
fn explorer_is_shell() -> bool {
    use windows_sys::Win32::System::Threading::{OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW};
    unsafe {
        let mut pid = 0;
        GetWindowThreadProcessId(GetShellWindow(), &mut pid);
        let p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if p.is_null() {
            return false;
        }
        let (mut b, mut len) = ([0u16; 520], 520u32);
        let ok = QueryFullProcessImageNameW(p, 0, b.as_mut_ptr(), &mut len) != 0;
        CloseHandle(p);
        ok && String::from_utf16_lossy(&b[..len as usize]).to_lowercase().ends_with("\\explorer.exe")
    }
}

/// Explorer starts programs without arguments: the copy it starts finds them here (written a moment before).
fn note_path() -> Option<std::path::PathBuf> {
    std::env::var_os("LOCALAPPDATA").map(|l| std::path::PathBuf::from(l).join(r"WinRust\disk-start.txt"))
}

fn take_note() -> Option<Vec<String>> {
    let p = note_path()?;
    let fresh = p.metadata().ok()?.modified().ok()?.elapsed().is_ok_and(|e| e.as_secs() < 30);
    let text = std::fs::read_to_string(&p).ok()?;
    let _ = std::fs::remove_file(&p);
    fresh.then(|| text.split_whitespace().map(String::from).collect())
}

fn main() {
    unsafe {
        let mut args: Vec<String> = winrust_common::launch::args().skip(1).collect();
        if args.is_empty() {
            args = take_note().unwrap_or_default();
        }
        let has = |f: &str| args.iter().any(|a| a == f);
        let drive = args.iter().find(|a| a.len() == 2 && a.ends_with(':')).and_then(|a| a.chars().next()).filter(char::is_ascii_alphabetic).map_or('C', |c| c.to_ascii_uppercase());
        if IsUserAnAdmin() == 0 {
            // raw volume access needs admin. Asked for once at most: on a PC that elevates without a prompt, a copy that
            // could not be raised started the next one forever (the cursor spun, nothing opened)
            let exe = std::env::current_exe().map(|p| p.display().to_string()).unwrap_or_default();
            let mode = format!("{drive}:");
            if has("--elevated") {
                let msg = t!("WinRust Disk нужны права администратора, чтобы читать диски, а Windows их не дала. Откройте его из меню «Пуск».", "WinRust Disk needs administrator rights to read the drives, and Windows did not give them. Open it from the Start menu.", ja: "WinRust Disk はドライブを読み取るために管理者権限が必要ですが、Windows から付与されませんでした。スタート メニューから開いてください。", pt: "O WinRust Disk precisa de direitos de administrador para ler as unidades, e o Windows não os concedeu. Abra-o pelo menu Iniciar.", zh: "WinRust Disk 需要管理员权限才能读取磁盘，但 Windows 没有授予。请从开始菜单打开它。", es: "WinRust Disk necesita permisos de administrador para leer las unidades y Windows no los concedió. Ábrelo desde el menú Inicio.", de: "WinRust Disk benötigt Administratorrechte, um die Laufwerke zu lesen, und Windows hat sie nicht erteilt. Öffnen Sie es über das Startmenü.", fr: "WinRust Disk a besoin des droits d’administrateur pour lire les lecteurs, mais Windows ne les lui a pas accordés. Ouvrez-le depuis le menu Démarrer.", tr: "WinRust Disk sürücüleri okumak için yönetici izni istiyor, Windows vermedi. Başlat menüsünden açın.", tw: "WinRust Disk 需要系統管理員權限才能讀取磁碟機，但 Windows 未授予該權限。請從「開始」功能表開啟它。", uk: "WinRust Disk потрібні права адміністратора для читання дисків, але Windows їх не надала. Відкрийте програму з меню «Пуск».", ar: "يحتاج WinRust Disk إلى صلاحيات المسؤول لقراءة محركات الأقراص، ولم يمنحها Windows. افتحه من قائمة ابدأ.", it: "WinRust Disk ha bisogno dei diritti di amministratore per leggere le unità, e Windows non li ha concessi. Aprilo dal menu Start.");
                MessageBoxW(null_mut(), wide(msg).as_ptr(), wide("WinRust Disk").as_ptr(), MB_ICONWARNING);
                return;
            }
            if elevation() != 3 && !has("--via-shell") && explorer_is_shell() {
                // a token UAC cannot raise: Explorer starts a copy with its own, and that one asks
                if let Some(note) = note_path() {
                    let _ = note.parent().map(std::fs::create_dir_all);
                    if std::fs::write(&note, format!("{mode} --via-shell")).is_ok() && std::process::Command::new("explorer.exe").arg(&exe).spawn().is_ok() {
                        return;
                    }
                }
            }
            ShellExecuteW(null_mut(), wide("runas").as_ptr(), wide(&exe).as_ptr(), wide(&format!("{mode} --elevated")).as_ptr(), null(), SW_SHOWNORMAL);
            return;
        }
        SetProcessDPIAware();
        let (inst, class) = (GetModuleHandleW(null()), wide("WinRustDisk"));
        let wc = WNDCLASSW { style: 0, lpfnWndProc: Some(proc), cbClsExtra: 0, cbWndExtra: 0, hInstance: inst, hIcon: LoadIconW(inst, 1 as _), hCursor: LoadCursorW(null_mut(), IDC_ARROW), hbrBackground: null_mut(), lpszMenuName: null(), lpszClassName: class.as_ptr() };
        RegisterClassW(&wc);
        let p = winrust_common::place::centered(1280, 800);
        let hwnd = CreateWindowExW(0, class.as_ptr(), wide("WinRust Disk").as_ptr(), WS_OVERLAPPEDWINDOW | WS_VISIBLE, p.x, p.y, p.w, p.h, null_mut(), null_mut(), inst, null());
        winrust_common::shortcuts::allow_broadcast(hwnd); // runs elevated, the settings program does not
        winrust_common::icons::apply(hwnd, 1);
        title_bar(hwnd);
        rescan(hwnd, drive);
        let mut m: MSG = std::mem::zeroed();
        while winrust_common::msg::next(&mut m) {
            TranslateMessage(&m);
            DispatchMessageW(&m);
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::{layout::*, ui, ui::footer_hint};
    use windows_sys::Win32::Foundation::RECT;
    use winrust_common::mft::*;

    #[test]
    fn back_restores_overflow_page_and_invalidates_old_targets() {
        let mut a = App { cur: ROOT, ..Default::default() };
        a.cells.push((RECT { left: 10, top: 10, right: 40, bottom: 40 }, OTHER));
        assert_eq!(a.hit((20 << 16) | 20), Some(0));
        assert_eq!(a.hit((20 << 16) | 40), None);
        a.enter(OTHER);
        assert!(a.cells.is_empty());
        a.enter(OTHER);
        a.enter(42);
        assert_eq!((a.cur, a.offset), (42, 0));
        a.page = Some(Page::default());
        a.back();
        assert!(a.page.is_none());
        assert_eq!((a.cur, a.offset), (ROOT, 598));
        a.back();
        assert_eq!((a.cur, a.offset), (ROOT, 299));
        a.back();
        a.back();
        assert_eq!((a.cur, a.offset), (ROOT, 0));
    }

    #[test]
    fn overflow_preserves_bytes_and_reaches_each_child_once() {
        for count in [0, 1, 299, 300, 301, 599, 600, 3939] {
            let t = build((0..count).map(|i| (100 + i, Rec {
                parent: ROOT, name: i.to_string(), dir: false, alloc: u64::from(i + 1), logical: 0,
            })).collect());
            let mut seen = std::collections::HashSet::new();
            let mut bytes = t.tot.get(&ROOT).copied().unwrap_or_default();
            loop {
                let v = page(&t, ROOT, seen.len());
                assert!(v.items.len() <= MAX_CELLS);
                assert!(v.items.windows(2).all(|w| w[0].1 >= w[1].1));
                assert_eq!(v.items.iter().map(|i| i.1).sum::<u64>(), bytes);
                assert_eq!(v.count > 0, count as usize - seen.len() > MAX_CELLS);
                for (id, size) in v.items {
                    if id != OTHER { assert!(seen.insert(id)); bytes -= size; }
                }
                assert_eq!(bytes, v.rest);
                if v.count == 0 { break; }
            }
            assert_eq!(seen.len(), count as usize);
        }
    }

    #[test]
    fn treemap_fills_the_rect_and_keeps_size_ratios() {
        let items = [(1, 600), (2, 300), (3, 200), (4, 100), (5, 100)];
        let cells = squarify(&items, (0.0, 0.0, 400.0, 300.0));
        assert_eq!(cells.len(), 5);
        let a = |id: u32| {
            let r = cells.iter().find(|c| c.0 == id).unwrap().1;
            (r[2] - r[0]) * (r[3] - r[1])
        };
        let total: f64 = (1..=5).map(a).sum();
        assert!((total - 120_000.0).abs() < 1.0, "area {total}");
        assert!((a(1) / a(2) - 2.0).abs() < 1e-6);
    }

    #[test]
    fn scan_issues_are_shown_in_status() {
        assert_eq!(ui::issue_status(&[]), "");
        let one = ScanIssue { path: r"X:\locked".into(), kind: IssueKind::Open, code: 5 };
        assert!(ui::issue_status(std::slice::from_ref(&one)).contains(r"X:\locked"));
        let two = ui::issue_status(&[one, ScanIssue { path: r"X:\x".into(), kind: IssueKind::List, code: 2 }]);
        assert!(two.contains(r"X:\locked") && two.ends_with("(+1)"), "{two}");
    }

    #[test]
    fn footer_keeps_scan_warnings_visible() {
        assert_eq!(ui::footer_text("", None, || "hint".into()), "hint");
        assert_eq!(ui::footer_text("Could not open X:\\locked", None, || "hint".into()), "Could not open X:\\locked");
        assert_eq!(ui::footer_text("warn", Some("hover".into()), || "hint".into()), "hover");
    }

    #[test]
    fn footer_hint_follows_configured_shortcuts() {
        use winrust_common::shortcuts::{Action, NONE, Shortcut};
        let def = footer_hint(Action::DiskUp.default(), Action::DiskNextDrive.default(), Action::DiskRefresh.default());
        assert!(def.contains("Backspace") && def.contains("Tab") && def.contains("F5"), "{def}");
        let custom = footer_hint(Shortcut::new(0, b'U' as u32), NONE, Shortcut::new(winrust_common::shortcuts::MOD_CONTROL, b'R' as u32));
        assert!(custom.contains("U") && !custom.contains("Tab") && !custom.contains("none") && custom.contains("Ctrl+R"), "{custom}");
        let all_off = footer_hint(NONE, NONE, NONE);
        assert!(!all_off.contains("Backspace") && !all_off.contains("Tab") && !all_off.contains("F5") && !all_off.contains("none"), "{all_off}");
    }
}
