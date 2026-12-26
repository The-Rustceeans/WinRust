//! wiztree, photoview, rust-settings, debloat, purge: small stand-alone tools, one exe each in its own Program Files folder.
use crate::*;

mod apps;
mod wintools;

pub(crate) use apps::*;
pub(crate) use wintools::{
    set_wt_target, wt_dir, wt_effective_selection, wt_install, wt_installed_selection, wt_uninstall, wt_warning,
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
    soft(&old.display().to_string(), retry(|| fs::remove_file(&old)));
    if let Some(d) = old.parent() {
        let _ = fs::remove_dir(d); // fails while anything else is in there, as it should
    }
}

/// Runs a delete again for ~6 s while Windows or an antivirus still holds a file of a process that was just ended (#422).
/// Gone already counts as done.
pub(super) fn retry(mut f: impl FnMut() -> std::io::Result<()>) -> Result<(), String> {
    let mut r = f();
    for _ in 0..30 {
        match &r {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound && matches!(e.raw_os_error(), Some(5 | 32 | 145)) => {}
            _ => break,
        }
        thread::sleep(std::time::Duration::from_millis(200));
        r = f();
    }
    match r {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.to_string()),
        _ => Ok(()),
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
            soft(&tf!("ярлык «{n}» в меню Пуск не создан, поиск его не увидит", "Start menu shortcut '{n}' was not created, search will not find it", ar: "لم يُنشأ اختصار قائمة ابدأ '{n}'، فلن يجده البحث", ja: "スタート メニューのショートカット '{n}' を作成できませんでした。検索で見つかりません", pt: "O atalho '{n}' do menu Iniciar não foi criado; a pesquisa não o encontrará", zh: "开始菜单快捷方式「{n}」未创建，搜索将找不到它", es: "no se creó el acceso directo «{n}» del menú Inicio; la búsqueda no lo encontrará", de: "Die Startmenü-Verknüpfung „{n}“ wurde nicht erstellt, die Suche findet sie nicht", fr: "le raccourci « {n} » du menu Démarrer n’a pas été créé ; il ne sera pas trouvé par la recherche", tr: "Başlat menüsünde '{n}' kısayolu oluşturulamadı; aramada görünmeyecek", tw: "未建立「開始」功能表捷徑「{n}」，搜尋將找不到它", uk: "ярлик «{n}» у меню «Пуск» не створено, пошук його не побачить", it: "il collegamento '{n}' nel menu Start non è stato creato, la ricerca non lo troverà"), shortcut(&start_lnk(n), &dst, ""));
        }
        Ok(())
    })
}

/// Ends the tool and deletes its folder (one of our own, nothing else lives there). Whatever is still held after the retries
/// is reported instead of left behind silently (#422).
pub(crate) fn tool_remove(exe: &str, dir: &Path, lnk: Option<&str>) {
    if let Some(n) = lnk {
        let _ = fs::remove_file(start_lnk(n));
    }
    i18n::proc::kill_exe(&dir.join(exe));
    soft(&dir.display().to_string(), retry(|| fs::remove_dir_all(dir)));
}
