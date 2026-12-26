//! rust-explorer: user-configurable default opening folder (`%APPDATA%\rust-explorer\start-dir.txt`, #2903).
use crate::*;
use std::io;
use windows::{
    Win32::{
        Foundation::HWND as WHWND,
        System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance},
        UI::Shell::{FOS_FORCEFILESYSTEM, FOS_PICKFOLDERS, FileOpenDialog, IFileOpenDialog, IShellItem, SHCreateItemFromParsingName, SIGDN_FILESYSPATH},
    },
    core::HSTRING,
};

pub(crate) const DEFAULT_DIR: &str = r"C:\";

// Keep completely disjoint from bg_menu direct IDs (1..=69), viewmode (50..=56), ownstyle (70..=82),
// layouts (90..=91, 1000..), app_menu (100..), and newfile (4998..).
pub(crate) const FIRST: usize = 900;
pub(crate) const DEFAULT_C: usize = FIRST;
pub(crate) const THIS_PC_ID: usize = FIRST + 1;
pub(crate) const HOME: usize = FIRST + 2;
pub(crate) const CURRENT: usize = FIRST + 3;
pub(crate) const CHOOSE: usize = FIRST + 4;
pub(crate) const LAST: usize = CHOOSE;

fn file() -> Option<PathBuf> {
    env::var_os("APPDATA")
        .filter(|v| !v.is_empty())
        .map(|a| PathBuf::from(a).join(r"rust-explorer\start-dir.txt"))
}

fn home_dir() -> Option<PathBuf> {
    env::var_os("USERPROFILE")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .filter(|p| p.is_dir())
}

pub(crate) fn clean_saved(raw: &str) -> Option<&str> {
    let line = raw.trim_start_matches('\u{feff}').lines().map(str::trim).find(|l| !l.is_empty())?;
    let s = line.trim_matches('"').trim();
    (!s.is_empty()).then_some(s)
}

/// Resolves the saved default opening path; missing or unplugged folders fall back to `C:\`.
pub(crate) fn resolve_default_dir(saved: Option<&str>, is_dir: impl Fn(&Path) -> bool) -> PathBuf {
    let Some(clean) = saved.and_then(clean_saved) else { return PathBuf::from(DEFAULT_DIR); };
    if is_this_pc_address(clean) {
        return PathBuf::from(THIS_PC);
    }
    let p = normalize_launch_path(clean);
    if !p.as_os_str().is_empty() && p.is_absolute() && is_dir(&p) {
        p
    } else {
        PathBuf::from(DEFAULT_DIR)
    }
}

/// Non-blocking path for the startup "Loading…" placeholder (does not probe `is_dir` on the UI thread).
pub(crate) fn resolve_loading_dir(saved: Option<&str>) -> PathBuf {
    resolve_default_dir(saved, |_| true)
}

pub(crate) fn read_saved_from(path: &Path) -> Option<String> {
    fs::read_to_string(path).ok().and_then(|s| clean_saved(&s).map(str::to_string))
}

pub(crate) fn write_saved_to(path: &Path, value: Option<&str>) -> io::Result<()> {
    match value.and_then(clean_saved) {
        Some(v) => {
            if let Some(d) = path.parent() { fs::create_dir_all(d)?; }
            fs::write(path, v)
        }
        None => match fs::remove_file(path) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(e),
        },
    }
}

fn read_saved() -> Option<String> { file().and_then(|f| read_saved_from(&f)) }

pub(crate) fn default_start_dir() -> PathBuf {
    resolve_default_dir(read_saved().as_deref(), |p| p.is_dir())
}

pub(crate) fn loading_start_dir() -> PathBuf {
    resolve_loading_dir(read_saved().as_deref())
}

pub(crate) fn same_target(a: &Path, b: &Path) -> bool {
    if this_pc(a) || this_pc(b) {
        return this_pc(a) && this_pc(b);
    }
    let norm = |p: &Path| normalize_launch_path(&p.to_string_lossy());
    pins::same_path(&norm(a), &norm(b))
}

pub(crate) fn can_use_current_with(dir: &Path, searching: bool, in_zip: bool, portable: bool, bin: bool, unc_server_root: bool) -> bool {
    if searching || in_zip || portable || bin || unc_server_root {
        return false;
    }
    this_pc(dir) || dir.is_absolute()
}

fn can_use_current(dir: &Path) -> bool {
    can_use_current_with(dir, ui::searching(), zipx::split_zip(dir).is_some(), sh::is_portable(&dir.to_path_buf()), is_bin(dir), unc_server(dir).is_some())
        && (this_pc(dir) || dir.is_dir())
}

fn title() -> &'static str {
    t!("Стартовая папка", "Start folder", ja: "起動フォルダー", pt: "Pasta inicial", zh: "启动文件夹", cs: "Výchozí složka", es: "Carpeta inicial", de: "Startordner", fr: "Dossier de démarrage", tr: "Başlangıç klasörü", tw: "啟動資料夾", ko: "시작 폴더", uk: "Стартова тека", pl: "Folder startowy")
}

fn default_c_label() -> &'static str {
    t!("C:\\ (по умолчанию)", "C:\\ (default)", ja: "C:\\ (既定)", pt: "C:\\ (padrão)", zh: "C:\\（默认）", cs: "C:\\ (výchozí)", es: "C:\\ (predeterminado)", de: "C:\\ (Standard)", fr: "C:\\ (par défaut)", tr: "C:\\ (varsayılan)", tw: "C:\\（預設）", ko: "C:\\ (기본값)", uk: "C:\\ (за замовчуванням)", pl: "C:\\ (domyślnie)")
}

fn home_label() -> &'static str {
    t!("Главная", "Home", ja: "ホーム", pt: "Início", zh: "主页", cs: "Domů", es: "Inicio", de: "Start", fr: "Accueil", tr: "Ana sayfa", tw: "首頁", ko: "홈", uk: "Головна", pl: "Strona główna")
}

fn current_label() -> &'static str {
    t!("Использовать текущую папку", "Use current folder", ja: "現在のフォルダーを使う", pt: "Usar pasta atual", zh: "使用当前文件夹", cs: "Použít aktuální složku", es: "Usar la carpeta actual", de: "Aktuellen Ordner verwenden", fr: "Utiliser le dossier actuel", tr: "Geçerli klasörü kullan", tw: "使用目前資料夾", ko: "현재 폴더 사용", uk: "Використати поточну теку", pl: "Użyj bieżącego folderu")
}

fn choose_label() -> &'static str {
    t!("Выбрать папку…", "Choose folder…", ja: "フォルダーを選択…", pt: "Escolher pasta…", zh: "选择文件夹…", cs: "Vybrat složku…", es: "Elegir carpeta…", de: "Ordner auswählen …", fr: "Choisir un dossier…", tr: "Klasör seç…", tw: "選擇資料夾…", ko: "폴더 선택…", uk: "Обрати теку…", pl: "Wybierz folder…")
}

/// Adds the "Start folder" submenu to `parent`, ticking the active default opening path.
#[allow(unsafe_op_in_unsafe_fn)]
pub(crate) unsafe fn append(parent: HMENU, cur: &Path) {
    let active = default_start_dir();
    let home = home_dir();
    let is_c = same_target(&active, Path::new(DEFAULT_DIR));
    let is_pc = this_pc(&active);
    let is_home = home.as_deref().is_some_and(|h| same_target(&active, h));
    let can_cur = can_use_current(cur);
    let is_custom = !is_c && !is_pc && !is_home;
    let is_cur = is_custom && can_cur && same_target(&active, cur);

    let sub = CreatePopupMenu();
    menu::item(sub, DEFAULT_C, "\u{EDA2}", default_c_label(), is_c);
    menu::item(sub, THIS_PC_ID, "\u{E7F4}", pc_label(), is_pc);
    if home.is_some() {
        menu::item(sub, HOME, "\u{E80F}", home_label(), is_home);
    } else {
        menu::item_off(sub, HOME, "\u{E80F}", home_label());
    }
    menu::sep(sub);
    if can_cur {
        menu::item(sub, CURRENT, "\u{E8B7}", current_label(), is_cur);
    } else {
        menu::item_off(sub, CURRENT, "\u{E8B7}", current_label());
    }
    menu::item(sub, CHOOSE, "\u{E838}", choose_label(), is_custom && !is_cur);
    menu::submenu(parent, "\u{E80F}", title(), sub);
}

#[allow(unsafe_op_in_unsafe_fn)]
unsafe fn pick_folder(h: HWND, initial: &Path) -> Option<PathBuf> {
    let dialog = CoCreateInstance::<_, IFileOpenDialog>(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;
    if let Ok(opts) = dialog.GetOptions() {
        let _ = dialog.SetOptions(opts | FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM);
    }
    let _ = dialog.SetTitle(&HSTRING::from(title()));
    if !this_pc(initial) && initial.is_dir()
        && let Ok(item) = SHCreateItemFromParsingName::<_, _, IShellItem>(&HSTRING::from(initial.as_os_str()), None)
    {
        let _ = dialog.SetFolder(&item);
    }
    dialog.Show(Some(WHWND(h))).ok()?;
    let path = dialog.GetResult().and_then(|r| r.GetDisplayName(SIGDN_FILESYSPATH)).ok()?;
    Some(PathBuf::from(openwith::take(path)))
}

fn save(h: HWND, value: Option<&str>) {
    let Some(path) = file() else { return };
    if let Err(e) = write_saved_to(&path, value) {
        warn(h, &e.to_string());
    }
}

/// Applies the "Start folder" menu choice `id`.
pub(crate) fn pick(h: HWND, id: usize, cur: &Path) {
    match id {
        DEFAULT_C => save(h, None),
        THIS_PC_ID => save(h, Some(THIS_PC)),
        HOME => {
            if let Some(home) = home_dir() {
                let norm = normalize_launch_path(&home.to_string_lossy());
                save(h, Some(&norm.to_string_lossy()));
            }
        }
        CURRENT => {
            if !can_use_current(cur) { return; }
            if this_pc(cur) {
                save(h, Some(THIS_PC));
            } else {
                let norm = normalize_launch_path(&cur.to_string_lossy());
                save(h, Some(&norm.to_string_lossy()));
            }
        }
        CHOOSE => {
            let active = default_start_dir();
            let initial = if !this_pc(&active) && active.is_dir() {
                active
            } else if !this_pc(cur) && cur.is_dir() {
                cur.to_path_buf()
            } else {
                PathBuf::from(DEFAULT_DIR)
            };
            if let Some(chosen) = unsafe { pick_folder(h, &initial) } {
                let norm = normalize_launch_path(&chosen.to_string_lossy());
                save(h, Some(&norm.to_string_lossy()));
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolve_default_dir_handles_defaults_this_pc_existing_and_unplugged_paths() {
        let ok = |p: &Path| p == Path::new(r"D:\Work") || p == Path::new(r"D:\") || p == Path::new(r"\\server\share");
        assert_eq!(resolve_default_dir(None, ok), PathBuf::from(r"C:\"));
        assert_eq!(resolve_default_dir(Some(""), ok), PathBuf::from(r"C:\"));
        assert_eq!(resolve_default_dir(Some("   \r\n\t  "), ok), PathBuf::from(r"C:\"));
        assert_eq!(resolve_default_dir(Some("\u{feff}  \"\" \r\n"), ok), PathBuf::from(r"C:\"));

        assert_eq!(resolve_default_dir(Some(THIS_PC), |_| false), PathBuf::from(THIS_PC));
        assert_eq!(resolve_default_dir(Some("  \"shell:MyComputerFolder\"\r\n"), |_| false), PathBuf::from(THIS_PC));
        assert_eq!(resolve_default_dir(Some("::{20D04FE0-3AEA-1069-A2D8-08002B30309D}"), |_| false), PathBuf::from(THIS_PC));

        assert_eq!(resolve_default_dir(Some(r"D:\Work"), ok), PathBuf::from(r"D:\Work"));
        assert_eq!(resolve_default_dir(Some("  \"D:\\Work\\\"\r\n"), ok), PathBuf::from(r"D:\Work"));
        assert_eq!(resolve_default_dir(Some("\u{feff}D:\r\n"), ok), PathBuf::from(r"D:\"));
        assert_eq!(resolve_default_dir(Some(r"\\server\share\"), ok), PathBuf::from(r"\\server\share"));

        // Deleted folder or unplugged USB / offline network drive falls back cleanly to C:\.
        assert_eq!(resolve_default_dir(Some(r"E:\USB\Photos"), ok), PathBuf::from(r"C:\"));
        assert_eq!(resolve_default_dir(Some(r"D:\Deleted"), ok), PathBuf::from(r"C:\"));
        // Relative paths are never accepted as a default opening path.
        assert_eq!(resolve_default_dir(Some(r"relative\dir"), |_| true), PathBuf::from(r"C:\"));
    }

    #[test]
    fn resolve_loading_dir_avoids_disk_probe_and_keeps_valid_targets() {
        assert_eq!(resolve_loading_dir(None), PathBuf::from(r"C:\"));
        assert_eq!(resolve_loading_dir(Some(THIS_PC)), PathBuf::from(THIS_PC));
        assert_eq!(resolve_loading_dir(Some(r"Z:\SlowShare\")), PathBuf::from(r"Z:\SlowShare"));
        assert_eq!(resolve_loading_dir(Some("not-absolute")), PathBuf::from(r"C:\"));
    }

    #[test]
    fn parse_start_target_with_honors_custom_default_and_explicit_overrides() {
        let parse = |args: &[&str], def: &Path| {
            crate::startup::parse_start_target_with(args.iter().map(|s| (*s).to_string()), def)
        };
        let work = Path::new(r"D:\Work");
        let pc = Path::new(THIS_PC);

        assert_eq!(parse(&[], work), (PathBuf::from(r"D:\Work"), None));
        assert_eq!(parse(&["--new-window"], work), (PathBuf::from(r"D:\Work"), None));
        assert_eq!(parse(&[], pc), (PathBuf::from(THIS_PC), None));
        assert_eq!(parse(&["--new-window"], pc), (PathBuf::from(THIS_PC), None));
        assert_eq!(parse(&["--select"], work), (PathBuf::from(r"D:\Work"), None));

        // Explicit command-line paths and --select always win over the custom default.
        assert_eq!(parse(&[r"E:\Photos\"], work), (PathBuf::from(r"E:\Photos"), None));
        assert_eq!(parse(&[r"E:\Photos", "--new-window"], pc), (PathBuf::from(r"E:\Photos"), None));
        assert_eq!(
            parse(&["--select", r"C:\Users\Alice\note.txt"], pc),
            (PathBuf::from(r"C:\Users\Alice"), Some("note.txt".into()))
        );
    }

    #[test]
    fn saved_file_round_trips_and_clears_in_temp_dir() {
        let root = env::temp_dir().join(format!("rx-start-dir-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let path = root.join("nested").join("start-dir.txt");

        assert_eq!(read_saved_from(&path), None);
        write_saved_to(&path, Some(r"D:\Projects")).unwrap();
        assert_eq!(read_saved_from(&path).as_deref(), Some(r"D:\Projects"));

        write_saved_to(&path, Some(THIS_PC)).unwrap();
        assert_eq!(read_saved_from(&path).as_deref(), Some(THIS_PC));

        write_saved_to(&path, None).unwrap();
        assert!(!path.exists());
        assert_eq!(read_saved_from(&path), None);
        // Clearing an already absent file is a no-op.
        write_saved_to(&path, None).unwrap();

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn current_folder_eligibility_and_equality() {
        assert!(can_use_current_with(Path::new(r"D:\Work"), false, false, false, false, false));
        assert!(can_use_current_with(Path::new(THIS_PC), false, false, false, false, false));
        assert!(!can_use_current_with(Path::new(r"D:\Work"), true, false, false, false, false));
        assert!(!can_use_current_with(Path::new(r"D:\a.zip\sub"), false, true, false, false, false));
        assert!(!can_use_current_with(Path::new(r"Portable\Phone"), false, false, true, false, false));
        assert!(!can_use_current_with(Path::new(BIN), false, false, false, true, false));
        assert!(!can_use_current_with(Path::new(r"\\server"), false, false, false, false, true));

        assert!(same_target(Path::new(r"C:\"), Path::new(r"c:\")));
        assert!(same_target(Path::new(r"C:\Users\Alice\"), Path::new(r"c:\users\alice")));
        assert!(same_target(Path::new(THIS_PC), Path::new(THIS_PC)));
        assert!(!same_target(Path::new(THIS_PC), Path::new(r"C:\")));
    }

    #[test]
    fn menu_ids_do_not_overlap_any_existing_bg_menu_ranges() {
        let ours = FIRST..=LAST;
        assert_eq!(ours.clone().count(), 5);
        // bg_menu direct items (including PR #2922's 67), viewmode, ownstyle, layouts, app_menu, newfile
        let taken: &[std::ops::RangeInclusive<usize>] = &[
            1..=69,
            viewmode::FIRST..=viewmode::CHECKS,
            ownstyle::FIRST..=ownstyle::LAST,
            90..=91,
            100..=500,
            1000..=4997,
            4998..=6000,
        ];
        for id in ours {
            for range in taken {
                assert!(!range.contains(&id), "start_dir menu id {id} overlaps {range:?}");
            }
        }
    }
}
