//! wiztree, photoview, rust-settings, debloat, purge: small stand-alone tools, one exe each in its own Program Files folder.
use crate::*;
use super::owned;

mod apps;
mod wintools;

pub(crate) use apps::*;
pub(crate) use wintools::{
    set_wt_target, wt_dir, wt_leftovers, wt_effective_selection, wt_install, wt_installed_selection, wt_uninstall, wt_warning,
};

// ---------- wiztree, photoview, debloat: small stand-alone tools, one exe each in its own Program Files folder ----------

/// WinRust Disk's own folder. It used to be Program Files\wiztree, which on a case-blind file system is the folder of the
/// real WizTree: installing overwrote its WizTree.exe, the updater kept doing so, and removing deleted the folder (#410).
pub(crate) fn wz_dir() -> PathBuf {
    program_files().join("winrust-disk")
}

/// Where v0.8.1 and older put WinRust Disk.
fn wz_old() -> PathBuf {
    program_files().join(r"wiztree\wiztree.exe")
}

/// Our wiztree.exe, not the real WizTree.exe that may share its path: ours carries the WinRust name in its texts.
fn ours(exe: &Path) -> bool {
    fs::read(exe).is_ok_and(|b| has_mark(&b))
}

fn has_mark(b: &[u8]) -> bool {
    b.windows(7).any(|w| w == b"WinRust")
}

/// An install of v0.8.1 or older is still in Program Files\wiztree.
pub(crate) fn wz_old_install() -> bool {
    wz_old().is_file() && ours(&wz_old())
}

/// Takes our old exe out of Program Files\wiztree. Only that file: the folder goes only if it is empty afterwards, so the
/// real WizTree living there keeps everything of its own.
pub(super) fn wz_drop_old() {
    let old = wz_old();
    if !wz_old_install() {
        return;
    }
    i18n::proc::kill_exe(&old);
    soft(&old.display().to_string(), owned::remove_file(&old));
    if let Some(d) = old.parent() {
        let _ = fs::remove_dir(d); // fails while anything else is in there, as it should
    }
}

pub(crate) fn pv_dir() -> PathBuf {
    program_files().join("photoview")
}

pub(crate) fn st_dir() -> PathBuf {
    program_files().join("rust-settings")
}

pub(crate) fn ks_dir() -> PathBuf {
    program_files().join("rust-shortcuts")
}

pub(crate) fn pu_dir() -> PathBuf {
    program_files().join("purge")
}

pub(crate) fn db_dir() -> PathBuf {
    program_files().join("debloat")
}

/// Copies `exe` out of the payload into `dir` (an update: the running copy is killed first) and adds the Start Menu shortcut `lnk`.
pub(crate) fn tool_install(exe: &str, dir: &Path, lnk: Option<&str>) -> Result<(), String> {
    with_payload(&[exe], |d| {
        let dst = dir.join(exe);
        i18n::proc::kill_exe(&dst);
        fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        put(&d.join(exe), &dst)?;
        if let Some(n) = lnk {
            soft(&tf!("ярлык «{n}» в меню Пуск не создан, поиск его не увидит", "Start menu shortcut '{n}' was not created, search will not find it", ar: "لم يُنشأ اختصار قائمة ابدأ '{n}'، فلن يجده البحث", ja: "スタート メニューのショートカット '{n}' を作成できませんでした。検索で見つかりません", pt: "O atalho '{n}' do menu Iniciar não foi criado; a pesquisa não o encontrará", zh: "开始菜单快捷方式「{n}」未创建，搜索将找不到它", es: "no se creó el acceso directo «{n}» del menú Inicio; la búsqueda no lo encontrará", de: "Die Startmenü-Verknüpfung „{n}“ wurde nicht erstellt, die Suche findet sie nicht", fr: "le raccourci « {n} » du menu Démarrer n’a pas été créé ; il ne sera pas trouvé par la recherche", tr: "Başlat menüsünde '{n}' kısayolu oluşturulamadı; aramada görünmeyecek", tw: "未建立「開始」功能表捷徑「{n}」，搜尋將找不到它", uk: "ярлик «{n}» у меню «Пуск» не створено, пошук його не побачить"), shortcut(&start_lnk(n), &dst, ""));
        }
        Ok(())
    })
}

/// The same list drives leftover detection and removal. A directory name alone proves nothing.
pub(crate) fn tool_files(name: &str) -> Result<Vec<PathBuf>, String> {
    let exes = i18n::install::component_exe_paths(name);
    let Some(dir) = exes.first().and_then(|p| p.parent()) else { return Ok(vec![]) };
    if !owned::plain_dir(dir)? { return Ok(vec![]); }
    let mut files: Vec<_> = exes.iter().flat_map(|exe| crate::update::target_files(exe)).collect();
    let extra = match name {
        "topbar" => cfg_path(),
        "wintools" => wintools::wt_selection_file(),
        "photoview" => dir.join("register.reg"),
        _ => return Ok(files),
    };
    // Generic filenames alone are weak evidence, especially after a failed first install.
    if fs::symlink_metadata(&extra).is_ok_and(|m| m.is_file() && m.len() <= 64 * 1024)
        && let Ok(text) = fs::read_to_string(&extra) {
        let ours = match name {
            "topbar" => matches!(text.trim(), "hide_onedrive=0" | "hide_onedrive=1"),
            "wintools" => !text.is_empty() && i18n::wintools::WtSelection::parse_saved(&text).format_lines() == text,
            "photoview" => text == pv_registration(),
            _ => false,
        };
        if ours { files.push(extra); }
    }
    Ok(files)
}

/// A Start Menu shortcut can outlive its exe. Check the target, especially for generic names like "Photo viewer".
pub(crate) fn tool_link(name: &str) -> Option<PathBuf> {
    let label = match name {
        "rust-settings" => "WinRust Settings",
        "rust-shortcuts" => "WinRust Shortcuts",
        "rust-explorer-app" => "WinRust Explorer",
        "wiztree" => "WinRust Disk",
        "photoview" => "Photo viewer",
        _ => return None,
    };
    let link = start_lnk(label);
    if !link.is_file() { return None; }
    let exe = i18n::install::component_exe_paths(name).into_iter().next()?;
    let quote = |p: &Path| p.display().to_string().replace('\'', "''");
    let matches = |target: &Path| {
        let check = format!("$s=(New-Object -ComObject WScript.Shell).CreateShortcut('{}'); if ($s.TargetPath -ne '{}') {{exit 1}}", quote(&link), quote(target));
        run("powershell", &["-NoProfile", "-NonInteractive", "-Command", &check]).is_ok()
    };
    (matches(&exe) || (name == "wiztree" && wz_old_install() && matches(&wz_old()))).then_some(link)
}

pub(crate) fn tool_remove(name: &str) {
    if let Some(link) = tool_link(name) {
        soft(name, owned::remove_file(&link));
    }
    let files = match tool_files(name) {
        Ok(files) => files,
        Err(e) => return soft(name, Err(e)),
    };
    let Some(dir) = files.first().and_then(|p| p.parent()) else { return };
    for exe in i18n::install::component_exe_paths(name) {
        i18n::proc::kill_exe(&exe);
    }
    soft(name, owned::remove(dir, &files));
}
