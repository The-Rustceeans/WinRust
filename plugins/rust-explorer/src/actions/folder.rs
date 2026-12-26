//! rust-explorer: the folders of the desktop opened by a program the user chose (#1395). Off by default; files, archives,
//! programs and shortcuts to them never come here, and neither do the folder windows.
use super::*;

/// The full path of the program. The file is absent by default: folders then open in a window of ours.
fn program_file() -> PathBuf { mixed_marker().with_file_name("folder-program.txt") }

pub(crate) fn folder_program() -> Option<PathBuf> { parse(&fs::read_to_string(program_file()).ok()?) }

/// The first line, when it is the full path of an exe. A relative one would be looked for in the current folder.
fn parse(text: &str) -> Option<PathBuf> {
    let exe = PathBuf::from(text.trim_start_matches('\u{feff}').lines().next()?.trim().trim_matches('"'));
    (exe.is_absolute() && exe.extension().is_some_and(|e| e.eq_ignore_ascii_case("exe"))).then_some(exe)
}

pub(crate) fn folder_program_label(on: Option<&Path>) -> String {
    match on.and_then(Path::file_stem) {
        Some(name) => tf!("Открывать папки в {}", "Open folders with {}", ar: "فتح المجلدات باستخدام {}", ja: "フォルダーを {} で開く", pt: "Abrir pastas com {}", zh: "使用 {} 打开文件夹", es: "Abrir carpetas con {}", de: "Ordner mit {} öffnen", fr: "Ouvrir les dossiers avec {}", tr: "Klasörleri {} ile aç", tw: "使用 {} 開啟資料夾", ko: "{}(으)로 폴더 열기", uk: "Відкривати теки в {}", pl: "Otwieraj foldery za pomocą {}", name.to_string_lossy()),
        None => t!("Открывать папки в другой программе…", "Open folders with another program…", ar: "فتح المجلدات ببرنامج آخر…", ja: "フォルダーを別のプログラムで開く…", pt: "Abrir pastas com outro programa…", zh: "使用其他程序打开文件夹…", es: "Abrir carpetas con otro programa…", de: "Ordner mit einem anderen Programm öffnen…", fr: "Ouvrir les dossiers avec un autre programme…", tr: "Klasörleri başka bir programla aç…", tw: "使用其他程式開啟資料夾…", ko: "다른 프로그램으로 폴더 열기…", uk: "Відкривати теки в іншій програмі…", pl: "Otwórz foldery za pomocą innego programu…").into(),
    }
}

/// The desktop menu's switch: on, it is turned off; off, it asks for the program.
pub(crate) unsafe fn switch_folder_program(h: HWND) {
    let file = program_file();
    if folder_program().is_some() { let _ = fs::remove_file(file); return; }
    let Some(exe) = (unsafe { openwith::pick_program(h) }) else { return };
    let text = exe.to_string_lossy();
    if parse(&text).is_none() { return openwith::cant_start(h, &text); }
    if let Some(d) = file.parent() { let _ = fs::create_dir_all(d); }
    if let Err(e) = fs::write(file, text.as_bytes()) { warn(h, &e.to_string()); }
}

/// A folder of the desktop: in the chosen program, or in a window of ours without one and when it is gone or does not start.
pub(super) fn open_desk_folder(h: HWND, dir: PathBuf) {
    let ours = |dir: &Path| { let _ = std::process::Command::new(env::current_exe().unwrap_or_default()).arg(dir).spawn(); };
    let Some(exe) = folder_program() else { return ours(&dir) };
    let hw = h as usize; // HWND is not Send
    // on a worker like `shell_open`: the program may be on a slow disk, or ask for admin rights
    std::thread::spawn(move || unsafe {
        let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED);
        let (file, args, cwd) = (w(&exe.to_string_lossy()), w(&openwith::file_arg(&dir.to_string_lossy())), w(&dir.to_string_lossy()));
        let started = exe.is_file() && {
            let r = ShellExecuteW(hw as HWND, w("open").as_ptr(), file.as_ptr(), args.as_ptr(), cwd.as_ptr(), SW_SHOWNORMAL);
            // declined UAC prompt: no means no
            r as isize > 32 || windows_sys::Win32::Foundation::GetLastError() == windows_sys::Win32::Foundation::ERROR_CANCELLED
        };
        if !started { ours(&dir); }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_full_path_of_an_exe_takes_the_folders() {
        let exe = Some(PathBuf::from(r"C:\Program Files\Files\files.exe"));
        assert_eq!(parse("C:\\Program Files\\Files\\files.exe\r\n"), exe);
        assert_eq!(parse("\u{feff}\"C:\\Program Files\\Files\\files.exe\""), exe);
        assert_eq!(parse(r"D:\Tools\FM.EXE"), Some(PathBuf::from(r"D:\Tools\FM.EXE")));
        for bad in ["", "\n", "files.exe", r"..\files.exe", r"C:\Tools", r"C:\Tools\run.cmd", "1"] { assert_eq!(parse(bad), None, "{bad}"); }
    }

    #[test]
    fn the_menu_names_the_program() {
        assert!(folder_program_label(Some(Path::new(r"C:\t\Total Commander.exe"))).contains("Total Commander"));
        assert!(folder_program_label(None).ends_with('…'));
    }
}
