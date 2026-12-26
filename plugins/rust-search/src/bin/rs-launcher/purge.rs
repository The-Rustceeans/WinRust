use crate::*;
use std::sync::atomic::{AtomicU64, Ordering};

// ---------------------------------------------------------------- delete forever
//
// Drawn inside the card, in three stages, never touching anything before the user has seen the list:
//   Scanning  count the files, find the registry entries (read-only, on a thread)
//   Confirm   show all of it; Cancel is the default button
//   Working   delete the files; only if every one is gone: back up the registry entries to a .reg, then remove them
//   Done      what happened, with the backup file one click away

pub(crate) const WM_PURGE: u32 = WM_APP + 7; // lParam = Box<PurgeMsg> from a worker thread
pub(crate) const PANEL_H: i32 = 300;
pub(crate) const LIST_MAX: usize = 4;

pub(crate) static PURGE_SEQ: AtomicU64 = AtomicU64::new(1);

pub(crate) struct PurgeMsg {
    pub(crate) seq: u64,
    pub(crate) purge: Purge,
}

pub(crate) fn next_purge_seq() -> u64 {
    PURGE_SEQ.fetch_add(1, Ordering::SeqCst) + 1
}

pub(crate) fn is_current_purge_seq(seq: u64) -> bool {
    seq == PURGE_SEQ.load(Ordering::SeqCst)
}

pub(crate) fn take_if_current(msg: PurgeMsg) -> Option<Purge> {
    is_current_purge_seq(msg.seq).then_some(msg.purge)
}

pub(crate) enum Purge {
    Scanning(String),
    Confirm { path: String, files: u64, bytes: u64, hits: Vec<regsweep::Hit>, hot: usize }, // hot: 0 Cancel, 1 Delete
    Working(String),
    Done { path: String, title: String, lines: Vec<String>, ok: bool, backup: Option<String>, hot: usize }, // hot: 0 Close, 1 Show backup
}

pub(crate) fn post(h: isize, seq: u64, p: Purge) {
    if !is_current_purge_seq(seq) {
        return;
    }
    let raw = Box::into_raw(Box::new(PurgeMsg { seq, purge: p }));
    if unsafe { PostMessageW(h as HWND, WM_PURGE, 0, raw as isize) } == 0 {
        unsafe { drop(Box::from_raw(raw)); }
    }
}

/// (files, bytes) under `p`; links are counted, never followed.
pub(crate) fn measure(p: &std::path::Path) -> (u64, u64) {
    use std::os::windows::fs::MetadataExt;
    let Ok(m) = fs::symlink_metadata(p) else { return (0, 0) };
    if m.file_attributes() & (FILE_ATTRIBUTE_DIRECTORY | FILE_ATTRIBUTE_REPARSE_POINT) != FILE_ATTRIBUTE_DIRECTORY {
        return (1, m.len());
    }
    fs::read_dir(p).map_or((0, 0), |rd| rd.flatten().map(|e| measure(&e.path())).fold((0, 0), |a, b| (a.0 + b.0, a.1 + b.1)))
}

/// Deletes `p` bottom-up, carrying on past failures. Read-only files are unlocked first; junctions and
/// symlinks are removed as links (what they point to is never touched). Returns what could not be removed.
pub(crate) fn wipe(p: &std::path::Path, failed: &mut Vec<String>) {
    use std::os::windows::fs::MetadataExt;
    let Ok(m) = fs::symlink_metadata(p) else { return }; // already gone
    let attrs = m.file_attributes();
    let (dir, link) = (attrs & FILE_ATTRIBUTE_DIRECTORY != 0, attrs & FILE_ATTRIBUTE_REPARSE_POINT != 0);
    let before = failed.len();
    if dir && !link {
        if let Ok(rd) = fs::read_dir(p) {
            for e in rd.flatten() {
                wipe(&e.path(), failed);
            }
        }
        if failed.len() > before {
            return; // a child stayed, so the folder cannot go either; the child is already reported
        }
    }
    if !link && m.permissions().readonly() {
        let mut perm = m.permissions();
        #[allow(clippy::permissions_set_readonly_false)] // Windows only: no Unix mode bits to widen
        perm.set_readonly(false);
        let _ = fs::set_permissions(p, perm);
    }
    if let Err(e) = if dir { fs::remove_dir(p) } else { fs::remove_file(p) } {
        failed.push(format!("{}  ({})", p.display(), e.kind()));
    }
}


/// %LOCALAPPDATA%\rs-search\registry-backups\2026-11-15 10-42-07  name.reg
pub(crate) fn backup_path(p: &str) -> std::path::PathBuf {
    let mut t = unsafe { zeroed() };
    unsafe { windows_sys::Win32::System::SystemInformation::GetLocalTime(&mut t) };
    let t: windows_sys::Win32::Foundation::SYSTEMTIME = t;
    let name: String = p.rsplit('\\').next().unwrap_or("item").chars().map(|c| if c.is_alphanumeric() || " .-_".contains(c) { c } else { '_' }).take(60).collect();
    let base = std::env::var("LOCALAPPDATA").unwrap_or_else(|_| std::env::temp_dir().display().to_string());
    std::path::Path::new(&base)
        .join(r"rs-search\registry-backups")
        .join(format!("{:04}-{:02}-{:02} {:02}-{:02}-{:02}  {name}.reg", t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond))
}

pub(crate) unsafe fn set_purge(h: HWND, p: Option<Purge>) {
    st(|s| {
        s.menu = None;
        s.purge = p;
        s.th = target_height(s);
    });
    start_anim(h);
    InvalidateRect(h, null(), 0);
}

pub(crate) unsafe fn begin_purge(h: HWND, p: &str) {
    let seq = next_purge_seq();
    set_purge(h, Some(Purge::Scanning(p.into())));
    let (hw, path) = (h as isize, p.to_string());
    std::thread::spawn(move || {
        let (files, bytes) = measure(std::path::Path::new(&path));
        let hits = regsweep::scan(&path);
        post(hw, seq, Purge::Confirm { path, files, bytes, hits, hot: 0 });
    });
}

pub(crate) unsafe fn run_purge(h: HWND) {
    let Some((path, hits)) = st(|s| match s.purge.take() {
        Some(Purge::Confirm { path, hits, .. }) => Some((path, hits)),
        other => {
            s.purge = other;
            None
        }
    }) else {
        return;
    };
    let seq = next_purge_seq();
    set_purge(h, Some(Purge::Working(path.clone())));
    let hw = h as isize;
    std::thread::spawn(move || {
        let (files, bytes) = measure(std::path::Path::new(&path));
        let mut failed = Vec::new();
        wipe(std::path::Path::new(&path), &mut failed);
        let done = |title: &str, lines: Vec<String>, ok: bool, backup: Option<String>| Purge::Done { path: path.clone(), title: title.into(), lines, ok, backup, hot: 0 };
        if !failed.is_empty() {
            let mut lines = vec![winrust_common::tf!("{} не удалось удалить (используется или нет доступа):", "{} could not be removed (in use or access denied):", ar: "تعذرت إزالة {} (قيد الاستخدام أو رُفض الوصول):", ja: "{} を削除できませんでした（使用中またはアクセス拒否）:", pt: "{} não puderam ser removidos (em uso ou acesso negado):", zh: "{} 无法删除（正在使用或拒绝访问）：", es: "No se pudieron quitar {} (en uso o acceso denegado):", de: "Nicht entfernbar: {} (in Verwendung oder Zugriff verweigert):", fr: "{} n’a pas pu être supprimé (utilisé ou accès refusé) :", tr: "{} kaldırılamadı (kullanımda veya erişim reddedildi):", tw: "無法移除 {}（使用中或存取被拒）：", uk: "{} не вдалося видалити (використовується або немає доступу):", pl: "Nie można było usunąć {} (w użyciu lub odmowa dostępu):", items_text(failed.len()))];
            lines.extend(failed.iter().take(3).cloned());
            if failed.len() > 3 {
                lines.push(winrust_common::tf!("… и ещё {}", "... and {} more", ar: "... و{} أخرى", ja: "…ほか {} 件", pt: "... e mais {}", zh: "……另有 {} 项", es: "... y {} más", de: "… und {} weitere", fr: "… et {} de plus", tr: "... ve {} tane daha", tw: "……另有 {} 項", uk: "… і ще {}", pl: "... i jeszcze {}", failed.len() - 3));
            }
            lines.push(winrust_common::t!("Реестр не тронут. Закройте использующую их программу и попробуйте снова.", "The registry was not touched. Close the program using them and try again.", ja: "レジストリは変更していません。使用中のプログラムを閉じて、もう一度お試しください。", pt: "O registro não foi alterado. Feche o programa que os usa e tente de novo.", zh: "未改动注册表。请关闭正在使用它们的程序后重试。", es: "No se tocó el registro. Cierra el programa que los usa y vuelve a intentarlo.", de: "Die Registrierung wurde nicht angetastet. Schließen Sie das Programm, das sie verwendet, und versuchen Sie es erneut.", fr: "Le registre n’a pas été modifié. Fermez le programme qui les utilise, puis réessayez.", tr: "Kayıt defterine dokunulmadı. Bunları kullanan programı kapatıp tekrar deneyin.", tw: "登錄檔未被更動。請關閉正在使用它們的程式後再試一次。", uk: "Реєстр не змінено. Закрийте програму, що їх використовує, і спробуйте знову.", ar: "لم يُمس السجل. أغلق البرنامج الذي يستخدمها وحاول مرة أخرى.", pl: "Rejestr nie został zmieniony. Zamknij program z nich korzystający i spróbuj ponownie.").into());
            return post(hw, seq, done(winrust_common::t!("Часть файлов осталась", "Some files are still there", ja: "一部のファイルが残っています", pt: "Alguns arquivos ainda estão lá", zh: "仍有部分文件未删除", es: "Algunos archivos siguen ahí", de: "Einige Dateien sind noch vorhanden", fr: "Certains fichiers sont toujours présents", tr: "Bazı dosyalar hâlâ duruyor", tw: "仍有部分檔案存在", uk: "Частина файлів залишилася", ar: "ما زالت بعض الملفات موجودة", pl: "Niektóre pliki nadal tam są"), lines, false, None));
        }
        let mut lines = vec![winrust_common::tf!("{} удалено ({})", "{} removed ({})", ar: "أُزيل {} ({})", ja: "{} 削除しました ({})", pt: "{} removidos ({})", zh: "已删除 {}（{}）", es: "Eliminación completa: {} ({})", de: "{} entfernt ({})", fr: "{} supprimé ({})", tr: "{} kaldırıldı ({})", tw: "已移除 {}（{}）", uk: "{} видалено ({})", pl: "Usunięto {} ({})", files_text(files as usize), size_text(bytes))];
        if hits.is_empty() {
            lines.push(winrust_common::t!("В реестре нет записей, указывающих на него.", "No registry entries pointed to it.", ar: "لم تكن هناك إدخالات سجل تشير إليه.", ja: "これを指すレジストリ エントリはありません。", pt: "Nenhuma entrada do registro apontava para ele.", zh: "没有指向它的注册表项。", es: "Ninguna entrada del registro apuntaba a él.", de: "Keine Registrierungseinträge verwiesen darauf.", fr: "Aucune entrée du registre ne pointait vers cet élément.", tr: "Buna işaret eden kayıt defteri girdisi yok.", tw: "沒有指向它的登錄項目。", uk: "У реєстрі не було записів, які вказували на нього.", pl: "Żadne wpisy rejestru nie wskazywały na ten element.").into());
            return post(hw, seq, done(winrust_common::t!("Удалено", "Deleted", ar: "تاريخ الحذف", ja: "削除しました", pt: "Excluído", zh: "已删除", es: "Eliminado", de: "Gelöscht", fr: "Supprimé", tr: "Silinme tarihi", tw: "已刪除", uk: "Видалено", pl: "Usunięto"), lines, true, None));
        }
        let bak = backup_path(&path);
        if let Err(e) = regsweep::backup(&hits, &bak) {
            lines.push(winrust_common::tf!("Реестр не тронут: не удалось записать копию ({}).", "Registry left as is: the backup could not be written ({}).", ar: "تُرك السجل كما هو: تعذرت كتابة النسخة الاحتياطية ({}).", ja: "レジストリはそのままです: バックアップを書き込めませんでした ({}).", pt: "Registro mantido: não foi possível gravar o backup ({}).", zh: "注册表未改动：备份写入失败（{}）。", es: "El registro se dejó como estaba: no se pudo escribir la copia de seguridad ({}).", de: "Registrierung unverändert: Die Sicherung konnte nicht geschrieben werden ({}).", fr: "Registre inchangé : impossible d’écrire la sauvegarde ({}).", tr: "Kayıt defteri olduğu gibi bırakıldı: yedek yazılamadı ({}).", tw: "登錄檔未更動：無法寫入備份（{}）。", uk: "Реєстр не змінено: не вдалося записати копію ({}).", pl: "Rejestr pozostawiono bez zmian: nie można zapisać kopii zapasowej ({}).", e));
            return post(hw, seq, done(winrust_common::t!("Удалено, реестр сохранён", "Deleted, registry kept", ar: "حُذف، واحتُفظ بالسجل", ja: "削除しました（レジストリは保持）", pt: "Excluído, registro mantido", zh: "已删除，注册表保留", es: "Eliminado; registro conservado", de: "Gelöscht, Registrierung beibehalten", fr: "Supprimé, registre conservé", tr: "Silindi, kayıt defteri korundu", tw: "已刪除，保留登錄檔", uk: "Видалено, реєстр збережено", pl: "Usunięto, rejestr zachowany"), lines, false, None));
        }
        let r = regsweep::delete(&hits);
        lines.push(winrust_common::tf!("Удалено: {}", "{} removed", ar: "أُزيل {}", ja: "{} 削除", pt: "{} removidas", zh: "已删除 {}", es: "Eliminación completa: {}", de: "{} entfernt", fr: "{} supprimé", tr: "{} kaldırıldı", tw: "已移除 {}", uk: "Видалено: {}", pl: "Usunięto {}", entries_text(r.removed)));
        if r.denied > 0 {
            lines.push(winrust_common::tf!("{} требуют прав администратора и оставлены как есть", "{} need administrator rights and were left in place", ar: "يحتاج {} إلى حقوق المسؤول وتُرك في مكانه", ja: "{} は管理者権限が必要なため残しました", pt: "{} exigem direitos de administrador e foram mantidas", zh: "{} 需要管理员权限，已保留", es: "{} necesitan permisos de administrador y se dejaron en su lugar", de: "Für {} sind Administratorrechte erforderlich, sie blieben unverändert", fr: "{} nécessitent des droits administrateur et n’ont pas été supprimés", tr: "{} için yönetici izni gerekiyor; oldukları yerde bırakıldılar", tw: "{} 需要系統管理員權限，已保留於原處", uk: "{} потребують прав адміністратора і залишені без змін", pl: "Elementy ({}) wymagają uprawnień administratora i pozostały na miejscu", entries_text(r.denied)));
        }
        post(hw, seq, done(winrust_common::t!("Удалено", "Deleted", ar: "تاريخ الحذف", ja: "削除しました", pt: "Excluído", zh: "已删除", es: "Eliminado", de: "Gelöscht", fr: "Supprimé", tr: "Silinme tarihi", tw: "已刪除", uk: "Видалено", pl: "Usunięto"), lines, r.denied == 0, Some(bak.display().to_string())));
    });
}

/// Enter / click on the panel's button `i`.
pub(crate) unsafe fn purge_press(h: HWND, i: usize) {
    let action = st(|s| match &s.purge {
        Some(Purge::Confirm { .. }) => Some(if i == 1 { 1 } else { 0 }),
        Some(Purge::Done { backup, .. }) => Some(if i == 1 && backup.is_some() { 2 } else { 3 }),
        _ => None,
    });
    match action {
        Some(1) => run_purge(h),
        Some(2) => {
            let b = st(|s| match &s.purge {
                Some(Purge::Done { backup, .. }) => backup.clone(),
                _ => None,
            });
            if let Some(b) = b {
                hide(h);
                winrust_common::reveal(&b);
            }
        }
        Some(_) => close_purge(h),
        None => {}
    }
}

/// Closes the panel; a path that is gone also leaves the result list.
pub(crate) unsafe fn close_purge(h: HWND) {
    next_purge_seq();
    st(|s| {
        if let Some(Purge::Done { path, .. }) = &s.purge {
            if fs::symlink_metadata(path).is_err() {
                let p = path.clone();
                s.results.retain(|r| *r != p);
                s.sel = s.sel.min(s.results.len().saturating_sub(1));
                s.top = s.top.min(s.sel);
            }
        }
    });
    set_purge(h, None);
}

/// Button rectangles of the panel (client px): [left one, right one]; the right one may be absent.
pub(crate) fn purge_buttons(s: &St) -> Vec<(i32, i32, i32, i32)> {
    let p = |v: i32| (v as f32 * s.scale).round() as i32;
    let (w, bottom) = (p(W), p(history_h(s)+INPUT_H + PAD + PANEL_H));
    let (bw, bh) = (p(150), p(36));
    let (t, b) = (bottom - p(20) - bh, bottom - p(20));
    let right = (w - p(22) - bw, t, w - p(22), b);
    let left = (right.0 - p(10) - p(110), t, right.0 - p(10), b);
    match &s.purge {
        Some(Purge::Confirm { .. }) => vec![left, right],
        Some(Purge::Done { backup: Some(_), .. }) => vec![left, right],
        Some(Purge::Done { .. }) => vec![(w - p(22) - p(110), t, w - p(22), b)],
        _ => vec![],
    }
}

pub(crate) fn purge_hit(x: i32, y: i32) -> Option<usize> {
    st(|s| purge_buttons(s).iter().position(|&(l, t, r, b)| x >= l && x < r && y >= t && y < b))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    static SEQ_TEST_LOCK: Mutex<()> = Mutex::new(());

    fn confirm(path: &str) -> Purge {
        Purge::Confirm { path: path.into(), files: 1, bytes: 42, hits: Vec::new(), hot: 0 }
    }

    #[test]
    fn current_purge_job_is_accepted() {
        let _guard = SEQ_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let seq = next_purge_seq();
        assert!(is_current_purge_seq(seq));
        let got = take_if_current(PurgeMsg { seq, purge: confirm(r"C:\target-a") });
        assert!(matches!(got, Some(Purge::Confirm { ref path, .. }) if path == r"C:\target-a"));
    }

    #[test]
    fn stale_scan_is_dropped_after_cancel() {
        let _guard = SEQ_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let seq_a = next_purge_seq();
        let cancel_seq = next_purge_seq();
        assert!(cancel_seq > seq_a);
        assert!(!is_current_purge_seq(seq_a));
        assert!(take_if_current(PurgeMsg { seq: seq_a, purge: confirm(r"C:\target-a") }).is_none());
    }

    #[test]
    fn stale_scan_is_dropped_after_newer_purge_starts() {
        let _guard = SEQ_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let seq_a = next_purge_seq();
        let seq_b = next_purge_seq();
        assert!(seq_b > seq_a);
        assert!(take_if_current(PurgeMsg { seq: seq_a, purge: confirm(r"C:\target-a") }).is_none());
        let got = take_if_current(PurgeMsg { seq: seq_b, purge: confirm(r"C:\target-b") });
        assert!(matches!(got, Some(Purge::Confirm { ref path, .. }) if path == r"C:\target-b"));
    }
}

