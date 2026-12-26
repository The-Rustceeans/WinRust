//! Code shared by the WinRust programs: the language switch (`t!`, `tf!`, `lang!`, `en!`), the NTFS MFT reader, Win+D.
//! Use it with `#[macro_use] extern crate winrust_common;` at the crate root.
//!
//! The language of %ProgramData%\WinRust\lang.txt ("en", "ru", "ja", "pt", "zh", ..., "uk", written by the language list in the
//! installer and in rust-settings); until one is picked, the Windows display language (English if untranslated).
//! Every program follows a switch live: the file is read again at most once a second, and the switch broadcasts the
//! "style changed" message (`style::msg()`, which makes windows repaint and re-read it at once).
use std::path::PathBuf;

mod i18n;
#[cfg(feature = "audio")]
pub mod audio;
pub mod apps;
pub mod assoc;
pub mod backbuf;
pub mod bar_displays;
pub mod barmenu;
pub mod brightness;
pub mod bt;
pub mod calm;
pub mod crash;
pub mod desktop;
#[cfg(feature = "dwrite")]
pub mod dwrite;
pub mod eco;
pub mod edits;
pub mod fg;
pub mod files;
pub mod icons;
pub mod install;
pub mod journal;
pub mod launch;
pub mod live_wallpaper;
pub mod mem;
pub mod mft;
pub(crate) mod mft_walk;
pub mod mft_read;
pub mod mft_runs;
pub mod mods;
pub mod numbers;
pub mod frames;
pub mod hdr;
pub mod motion;
pub mod msg;
pub mod place;
pub mod policy;
pub mod portal;
pub mod power;
pub mod power_mode;
pub mod proc;
pub mod quiet;
#[cfg(feature = "radios")]
pub mod radios;
pub mod reg;
pub mod content;
pub mod extract;
pub mod scrollbar;
pub mod search;
pub mod settings;
pub mod shell_block;
pub mod shortcuts;
pub mod startup;
pub mod store;
pub mod style;
pub mod tables;
pub mod terminal;
pub mod touch;
pub mod tweaks;
pub mod usage;
pub mod utf16;
pub mod svc;
pub mod vulkan;
pub mod wallpaper;
pub mod window_list;
pub mod wintools;

pub use i18n::{Lang, lang, oem_to_utf8, reload_lang, set_lang};
#[cfg(test)]
use i18n::file;

/// Console programs print the UI language, and Rust writes UTF-8: a console decodes those bytes with its output code page,
/// which is 936 on a Chinese Windows, so every non-ASCII line would come out as noise. Switch this window's output code
/// page to UTF-8. A pipe or a file is left alone: another program reads those bytes as UTF-8 anyway (rtaskmgr reads rs-du).
pub fn utf8_console() {
    use windows_sys::Win32::System::Console::{GetConsoleMode, GetStdHandle, SetConsoleOutputCP, STD_OUTPUT_HANDLE};
    unsafe {
        let h = GetStdHandle(STD_OUTPUT_HANDLE);
        let mut mode = 0u32;
        if !h.is_null() && h != windows_sys::Win32::Foundation::INVALID_HANDLE_VALUE && GetConsoleMode(h, &mut mode) != 0 {
            SetConsoleOutputCP(65001);
        }
    }
}

/// wlanapi.dll exists. Windows Server without the Wireless LAN Service feature has none; topbar and rust-settings load it
/// only on first use (/DELAYLOAD in their build.rs) so they start there anyway (#390). Ask this before any Wlan* call:
/// a delay-loaded call into a missing DLL ends the process.
pub fn wlan_api() -> bool {
    static OK: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *OK.get_or_init(|| {
        use windows_sys::Win32::System::LibraryLoader::{LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW};
        let name: Vec<u16> = "wlanapi.dll".encode_utf16().chain([0]).collect();
        !unsafe { LoadLibraryExW(name.as_ptr(), std::ptr::null_mut(), LOAD_LIBRARY_SEARCH_SYSTEM32) }.is_null() // stays loaded for the delay-load stubs
    })
}

/// The installed rust-explorer.
pub fn file_manager() -> Option<PathBuf> {
    Some(PathBuf::from(launch::program_files_dir()).join(r"rust-explorer\rust-explorer.exe")).filter(|p| p.is_file())
}

/// Redirect Windows Explorer entry points only while the replacement is enabled.
pub fn replacement_file_manager() -> Option<PathBuf> {
    (reg::get_dword(r"HKCU\Software\rs-shell", "ReplaceExplorer") == Some(1)).then(file_manager).flatten()
}

/// "Show in folder": opens `path`'s folder with the file selected in the installed rust-explorer, else in Windows Explorer.
pub fn reveal(path: &str) {
    if path.trim().is_empty() {
        return;
    }
    match file_manager() {
        Some(rx) => { launch::executable_args(&rx, &["--select", path]); }
        None => { launch::explorer_select(path); }
    }
}

pub const THIS_PC: &str = "shell:MyComputerFolder";

pub fn is_this_pc_address(address: &str) -> bool {
    [THIS_PC, "::{20D04FE0-3AEA-1069-A2D8-08002B30309D}", "shell:::{20D04FE0-3AEA-1069-A2D8-08002B30309D}"]
        .iter().any(|known| address.eq_ignore_ascii_case(known))
}

/// Open the supported This PC address in the active replacement; leave other addresses alone.
pub fn open_this_pc(address: &str) -> bool {
    is_this_pc_address(address) && replacement_file_manager().is_some_and(|exe| launch::executable_args(&exe, &[THIS_PC]))
}

/// The Windows build number (19045 = Windows 10 22H2, 22000 and up = Windows 11), read once. 0 if the registry will not say.
pub fn windows_build() -> u32 {
    static BUILD: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
    *BUILD.get_or_init(|| reg::get_text(r"HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion", "CurrentBuildNumber").and_then(|s| s.trim().parse().ok()).unwrap_or(0))
}

/// Windows 11 or later: the taskbar moved its buttons to the middle there.
pub fn win11() -> bool {
    windows_build() >= 22000
}

/// `lang!()`: the current `Lang`. `cfg!(test)` is checked in the calling crate, so its unit tests keep their Russian expectations.
#[macro_export]
macro_rules! lang {
    () => {
        if cfg!(test) { $crate::Lang::Ru } else { $crate::lang() }
    };
}

/// `en!()`: true for English only.
#[macro_export]
macro_rules! en {
    () => {
        $crate::lang!() == $crate::Lang::En
    };
}

/// `dot!()`: true where the decimal separator is a dot (English, Japanese, Chinese); Russian and Portuguese use a comma.
#[macro_export]
macro_rules! dot {
    () => {
        matches!($crate::lang!(), $crate::Lang::En | $crate::Lang::Ja | $crate::Lang::Zh | $crate::Lang::ZhTw | $crate::Lang::Ko | $crate::Lang::Ar)
    };
}

/// `t!("русский", "english", ar: "العربية", ja: "日本語", pt: "português", ..)`: a text in the current language. The named arms are
/// optional, in any order; a language without its arm shows the English text.
#[macro_export]
macro_rules! t {
    ($ru:expr, $en:expr $(, $k:ident : $v:expr)* $(,)?) => {{
        let l = $crate::lang!();
        #[allow(clippy::never_loop)]
        'text: loop {
            $( if l == $crate::__lang!($k) { break 'text $v; } )*
            break 'text if l == $crate::Lang::Ru { $ru } else { $en };
        }
    }};
}

/// `tf!("русский {}", "english {}", ar: "العربية {}", ja: "日本語 {}", pl: "angielski {}", .., args...)`: format! in the current language (all templates are
/// checked at compile time). A language without its arm uses the English one.
#[macro_export]
macro_rules! tf {
    // collect the named arms one by one (a repetition cannot be followed by the format arguments)
    (@arms $ru:literal $en:literal [$($acc:tt)*] , $k:ident : $v:literal $($rest:tt)*) => {
        $crate::tf!(@arms $ru $en [$($acc)* ($k $v)] $($rest)*)
    };
    (@arms $ru:literal $en:literal $arms:tt $($args:tt)*) => {
        $crate::tf!(@pick $ru $en $arms [$($args)*])
    };
    // the arguments travel as one tree, so that each arm can repeat them
    (@pick $ru:literal $en:literal [$(($k:ident $v:literal))*] $args:tt) => {{
        let l = $crate::lang!();
        #[allow(clippy::never_loop)]
        'text: loop {
            $( if l == $crate::__lang!($k) { break 'text $crate::tf!(@fmt $v $args); } )*
            break 'text if l == $crate::Lang::Ru { $crate::tf!(@fmt $ru $args) } else { $crate::tf!(@fmt $en $args) };
        }
    }};
    (@fmt $f:literal [$(, $a:expr)* $(,)?]) => {
        format!($f $(, $a)*)
    };
    ($ru:literal, $en:literal $($rest:tt)*) => {
        $crate::tf!(@arms $ru $en [] $($rest)*)
    };
}

/// The language a `t!`/`tf!` arm is named after.
#[doc(hidden)]
#[macro_export]
macro_rules! __lang {
    (ja) => { $crate::Lang::Ja };
    (pt) => { $crate::Lang::Pt };
    (zh) => { $crate::Lang::Zh };
    (cs) => { $crate::Lang::Cs };
    (tw) => { $crate::Lang::ZhTw };
    (ko) => { $crate::Lang::Ko };
    (tr) => { $crate::Lang::Tr };
    (fr) => { $crate::Lang::Fr };
    (de) => { $crate::Lang::De };
    (es) => { $crate::Lang::Es };
    (uk) => { $crate::Lang::Uk };
    (ar) => { $crate::Lang::Ar };
    (pl) => { $crate::Lang::Pl };
}

#[cfg(test)]
mod tests {
    #[test]
    fn tests_run_in_russian() {
        assert_eq!(t!("да", "yes", ar: "نعم", pl: "tak"), "да");
        assert_eq!(tf!("{} шт", "{} pcs", ar: "{} قطعة", pl: "{} szt.", 3), "3 шт");
        assert_eq!(t!("да", "yes", ar: "نعم", ja: "はい", pt: "sim", zh: "是", uk: "так", pl: "tak"), "да");
        assert_eq!(tf!("{} шт", "{} pcs", ar: "{} قطعة", ja: "{} 個", pt: "{} un.", zh: "{} 个", uk: "{} шт", pl: "{} szt.", 3), "3 шт");
    }

    #[test]
    fn lang_codes() {
        use super::Lang;
        assert_eq!(Lang::parse(" pt-BR "), Lang::Pt);
        assert_eq!(Lang::parse("ZH-cn"), Lang::Zh);
        assert_eq!(Lang::parse("zh_Hans"), Lang::Zh);
        assert_eq!(Lang::Zh.next(), Lang::Cs);
        assert_eq!(Lang::Cs.next(), Lang::Es);
        assert_eq!(Lang::Es.next(), Lang::De);
        assert_eq!(Lang::De.next(), Lang::Fr);
        assert_eq!(Lang::Fr.next(), Lang::Tr);
        assert_eq!(Lang::Tr.next(), Lang::ZhTw);
        assert_eq!(Lang::ZhTw.next(), Lang::Ko);
        assert_eq!(Lang::Ko.next(), Lang::Uk);
        assert_eq!(Lang::Uk.next(), Lang::Ar);
        assert_eq!(Lang::Ar.next(), Lang::Pl);
        assert_eq!(Lang::Pl.next(), Lang::En);
        assert_eq!(Lang::parse("pl-PL"), Lang::Pl);
        assert_eq!(Lang::parse("pl"), Lang::Pl);
        assert_eq!(Lang::parse("ar-SA"), Lang::Ar);
        assert_eq!(Lang::parse("ar"), Lang::Ar);
        assert_eq!(Lang::parse("uk-UA"), Lang::Uk);
        assert_eq!(Lang::parse("uk"), Lang::Uk);
        assert_eq!(Lang::parse("ko-KR"), Lang::Ko);
        assert_eq!(Lang::parse("zh-TW"), Lang::ZhTw);
        assert_eq!(Lang::parse("tr"), Lang::Tr);
        assert_eq!(Lang::parse("fr"), Lang::Fr);
        assert_eq!(Lang::parse("de"), Lang::De);
        assert_eq!(Lang::parse("es"), Lang::Es);
        assert_eq!(Lang::parse("cs-CZ"), Lang::Cs);
        assert_eq!(Lang::parse("JA"), Lang::Ja);
        assert_eq!(Lang::parse("ru"), Lang::Ru);
        assert_eq!(Lang::parse("x"), Lang::En);
        assert_eq!(Lang::Pt.next(), Lang::Zh);
    }

    fn known_folder_program_files() -> String {
        use windows_sys::Win32::{System::Com::CoTaskMemFree, UI::Shell::{FOLDERID_ProgramFiles, SHGetKnownFolderPath}};
        let mut p: *mut u16 = std::ptr::null_mut();
        assert_eq!(unsafe { SHGetKnownFolderPath(&FOLDERID_ProgramFiles, 0, std::ptr::null_mut(), &mut p) }, 0);
        assert!(!p.is_null());
        let n = unsafe { (0..).take_while(|&i| *p.add(i) != 0).count() };
        let s = String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(p, n) });
        unsafe { CoTaskMemFree(p as *mut _) };
        s
    }

    fn known_folder_program_data() -> String {
        use windows_sys::Win32::{System::Com::CoTaskMemFree, UI::Shell::{FOLDERID_ProgramData, SHGetKnownFolderPath}};
        let mut p: *mut u16 = std::ptr::null_mut();
        assert_eq!(unsafe { SHGetKnownFolderPath(&FOLDERID_ProgramData, 0, std::ptr::null_mut(), &mut p) }, 0);
        assert!(!p.is_null());
        let n = unsafe { (0..).take_while(|&i| *p.add(i) != 0).count() };
        let s = String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(p, n) });
        unsafe { CoTaskMemFree(p as *mut _) };
        s
    }

    fn known_folder_windows() -> String {
        use windows_sys::Win32::{System::Com::CoTaskMemFree, UI::Shell::{FOLDERID_Windows, SHGetKnownFolderPath}};
        let mut p: *mut u16 = std::ptr::null_mut();
        assert_eq!(unsafe { SHGetKnownFolderPath(&FOLDERID_Windows, 0, std::ptr::null_mut(), &mut p) }, 0);
        assert!(!p.is_null());
        let n = unsafe { (0..).take_while(|&i| *p.add(i) != 0).count() };
        let s = String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(p, n) });
        unsafe { CoTaskMemFree(p as *mut _) };
        s
    }

    #[test]
    fn system_folders_ignore_bogus_environment() {
        let root = std::env::temp_dir().join(format!("winrust-system-folders-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let bogus_pf = root.join("ProgramFiles");
        let bogus_pd = root.join("ProgramData");
        let bogus_win = root.join("Windows");
        let make = |path: &std::path::Path, text: &str| {
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        };
        for rel in [
            r"rust-explorer\rust-explorer.exe",
            r"rust-settings\rust-settings.exe",
            r"rust-settings\rs-wallpaper.exe",
            r"rust-shortcuts\rust-shortcuts.exe",
            r"WinRust\WinRust.exe",
            r"WinRust\version.txt",
            r"rs-search\rs.exe",
            r"topbar\topbar.exe",
            r"winrust-files\rs-files.exe",
            r"rtaskmgr\rtaskmgr-win32.exe",
            r"photoview\photoview.exe",
            r"winrust-disk\wiztree.exe",
            r"wintools\wintools.exe",
            r"debloat\debloat.exe",
            r"purge\purge.exe",
            r"PowerShell\7\pwsh.exe",
            r"bogus-only\probe.exe",
        ] {
            make(&bogus_pf.join(rel), "decoy");
        }
        make(&bogus_pf.join(r"wiztree\wiztree.exe"), "WinRust Disk decoy");
        for rel in [
            r"WinRust\lang.txt",
            r"WinRust\profile.txt",
            r"WinRust\autopurge.txt",
            r"WinRust\style.txt",
            r"WinRust\shortcuts.txt",
            r"WinRust\update-state.txt",
            r"Microsoft\Windows\Start Menu\Programs\Startup\Probe.lnk",
        ] {
            make(&bogus_pd.join(rel), "game");
        }
        make(&bogus_win.join("explorer.exe"), "decoy");
        let status = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--ignored", "--exact", "tests::system_folders_ignore_bogus_environment_child"])
            .env("WINRUST_TEST_BOGUS_PF", &bogus_pf)
            .env("WINRUST_TEST_BOGUS_PD", &bogus_pd)
            .env("WINRUST_TEST_BOGUS_WIN", &bogus_win)
            .status()
            .unwrap();
        let _ = std::fs::remove_dir_all(&root);
        assert!(status.success(), "child test failed");
    }

    #[test]
    #[ignore = "run by system_folders_ignore_bogus_environment with bogus environment variables"]
    fn system_folders_ignore_bogus_environment_child() {
        use std::path::PathBuf;
        let real_pf = known_folder_program_files();
        let real_pd = known_folder_program_data();
        let real_win = known_folder_windows();
        let real_pf_path = PathBuf::from(&real_pf);
        let real_pd_path = PathBuf::from(&real_pd);
        let real_win_path = PathBuf::from(&real_win);
        let bogus_pf = PathBuf::from(std::env::var_os("WINRUST_TEST_BOGUS_PF").expect("bogus ProgramFiles"));
        let bogus_pd = PathBuf::from(std::env::var_os("WINRUST_TEST_BOGUS_PD").expect("bogus ProgramData"));
        let bogus_win = PathBuf::from(std::env::var_os("WINRUST_TEST_BOGUS_WIN").expect("bogus Windows"));
        // Windows ignores ProgramFiles changes passed through CreateProcess, so set the variables in this process.
        unsafe {
            std::env::set_var("ProgramFiles", &bogus_pf);
            std::env::set_var("ProgramData", &bogus_pd);
            std::env::set_var("SystemRoot", &bogus_win);
            std::env::set_var("windir", &bogus_win);
            std::env::remove_var("WINRUST_TEST_BOGUS_PF");
            std::env::remove_var("WINRUST_TEST_BOGUS_PD");
            std::env::remove_var("WINRUST_TEST_BOGUS_WIN");
            std::env::remove_var("WINRUST_TEST_ROOT");
            std::env::remove_var("WINRUST_SHORTCUTS");
            std::env::remove_var("APPDATA");
        }
        assert_eq!(std::env::var_os("ProgramFiles").as_deref(), Some(bogus_pf.as_os_str()));
        assert_eq!(std::env::var_os("ProgramData").as_deref(), Some(bogus_pd.as_os_str()));
        assert_eq!(std::env::var_os("SystemRoot").as_deref(), Some(bogus_win.as_os_str()));
        assert_eq!(std::env::var_os("windir").as_deref(), Some(bogus_win.as_os_str()));
        assert_ne!(real_pf_path, bogus_pf);
        assert_ne!(real_pd_path, bogus_pd);
        assert_ne!(real_win_path, bogus_win);
        assert_eq!(super::launch::program_files_dir(), real_pf);
        assert_eq!(super::launch::program_data_dir(), real_pd);
        assert_eq!(super::launch::windows_dir(), real_win);
        assert_eq!(super::launch::system_program("explorer.exe"), format!(r"{real_win}\explorer.exe"));
        assert_eq!(super::launch::system_program("pwsh"), format!(r"{real_pf}\PowerShell\7\pwsh.exe"));
        assert_eq!(super::install::home(), real_pf_path.join("WinRust"));
        assert_eq!(super::install::self_exe(), real_pf_path.join(r"WinRust\WinRust.exe"));
        assert_eq!(super::install::version_file(), real_pf_path.join(r"WinRust\version.txt"));
        assert_eq!(super::install::settings_exe(), real_pf_path.join(r"rust-settings\rust-settings.exe"));
        assert_eq!(super::install::update_state_file(), real_pd_path.join(r"WinRust\update-state.txt"));
        assert_eq!(
            super::install::component_exe_paths("rust-settings"),
            vec![real_pf_path.join(r"rust-settings\rust-settings.exe"), real_pf_path.join(r"rust-settings\rs-wallpaper.exe")]
        );
        assert_eq!(super::install::installed_components(), super::install::installed_components_in(&real_pf_path));
        assert_eq!(super::style::data_dir(), Some(real_pd_path.join("WinRust")));
        assert_eq!(super::style::data_file("style.txt"), Some(real_pd_path.join(r"WinRust\style.txt")));
        assert_eq!(super::mem::auto_file(), Some(real_pd_path.join(r"WinRust\autopurge.txt")));
        assert_eq!(super::file(), Some(real_pd_path.join(r"WinRust\lang.txt")));
        assert_eq!(super::file_manager(), Some(real_pf_path.join(r"rust-explorer\rust-explorer.exe")).filter(|p| p.is_file()));
        assert_eq!(
            super::apps::own_start_menus(),
            vec![format!(r"{}\microsoft\windows\start menu\programs\", real_pd.trim_end_matches('\\').to_lowercase())]
        );
        assert_eq!(super::startup::Scope::HklmStartupFolder.folder_path(), Some(real_pd_path.join(r"Microsoft\Windows\Start Menu\Programs\Startup")));
        assert_eq!(super::shortcuts::file(), Some(real_pd_path.join(r"WinRust\shortcuts.txt")));
        assert_eq!(super::shortcuts::program_file(r"wiztree\wiztree.exe"), real_pf_path.join(r"wiztree\wiztree.exe"));
        assert!(!super::shortcuts::pf(r"bogus-only\probe.exe"), "bogus ProgramFiles probe must not be found");
        assert_eq!(super::shortcuts::pf(r"rust-explorer\rust-explorer.exe"), real_pf_path.join(r"rust-explorer\rust-explorer.exe").is_file());
        let installed = real_pf_path.join(r"rust-shortcuts\rust-shortcuts.exe");
        let beside = std::env::current_exe().ok().map(|e| e.with_file_name("rust-shortcuts.exe"));
        assert_eq!(super::shortcuts::tool_exe(), [Some(installed), beside].into_iter().flatten().find(|p| p.is_file()));
        assert_eq!(super::eco::profile_file(), Some(real_pd_path.join(r"WinRust\profile.txt")));
        assert_eq!(super::shell_block::noop_debugger(), format!(r"{real_win}\System32\systray.exe"));
        let own = real_pf_path.join("rust-settings").join("rust-settings.exe");
        assert_eq!(super::settings::own_exe(), own.is_file().then_some(own.clone()));
        assert_eq!(super::settings::rust_explorer_exe(), real_pf_path.join(r"rust-explorer\rust-explorer.exe"));
        #[cfg(feature = "apps")]
        assert_eq!(super::apps::start_menu_bases(), vec![real_pd_path]);
    }

    #[test]
    fn the_build_number_is_read() {
        // any Windows these programs run on is 10 or later; 0 would mean the registry read broke
        assert!(super::windows_build() >= 10240, "{}", super::windows_build());
        assert_eq!(super::win11(), super::windows_build() >= 22000);
    }
}
