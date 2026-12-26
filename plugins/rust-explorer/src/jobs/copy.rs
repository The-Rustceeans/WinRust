use super::*;
use super::volume::{copy_file, io_threads, long_path};
use super::under::Under;
use super::walk::{Entry, free_name_beside, is_folder_link, path_inside, walk_in_with};
use crate::exact as fs;
use std::{path::{Path, PathBuf}, sync::{Mutex, atomic::{AtomicBool, AtomicU64, Ordering::Relaxed}}};
use winrust_common::{t, tf};
use windows_sys::Win32::Foundation::ERROR_REQUEST_ABORTED;

/// Outcome of a copy that did not fail: finished, cancelled and rolled back (see `rollback`), or a
/// multi-item move cancelled during its final delete phase.
#[derive(Debug)]
pub(super) enum Copied {
    Done(Vec<(PathBuf, PathBuf)>),
    Cancelled,
    /// A move cancelled after the copy finished: `moved` items were already removed from the source and stay at the
    /// destination; every other item is still at its source and its destination copy was removed again.
    PartiallyMoved(Vec<(PathBuf, PathBuf)>),
}

#[derive(Debug)]
pub(super) struct MoveError {
    pub(super) message: String,
    pub(super) moved: Vec<(PathBuf, PathBuf)>,
}

impl From<String> for MoveError {
    fn from(message: String) -> Self { Self { message, moved: Vec::new() } }
}

#[derive(Debug)]
pub(super) struct CopyError {
    pub(super) message: String,
    pub(super) invalidate_undo: bool,
    pub(super) moved: Vec<(PathBuf, PathBuf)>,
}

/// Removes the copies a cancelled job made at the destination tops, for good, so when in doubt an item stays: a file
/// that does not match its source (someone else's, or changed since), a copy whose source is gone, and a folder that
/// still holds anything.
fn rollback(tops: &[(PathBuf, PathBuf)], entries: &[Entry]) {
    let under = Under::new(entries, tops.len());
    for (root, dst) in tops {
        for (src, _, size) in under.of(root).into_iter().map(|i| &entries[i]) {
            let Ok(relative) = src.strip_prefix(root) else { continue };
            let copy = if relative.as_os_str().is_empty() { dst.to_owned() } else { dst.join(relative) };
            // the source is looked for last: `changed_since_copy` calls a missing one unchanged
            if (size.is_some() && changed_since_copy(src, &copy)) || fs::metadata(src).is_err() { continue; }
            let _ = remove_entry(&copy, size.is_none());
        }
    }
}

/// Removes the sources of a cross-volume move whose copy phase finished, one top-level item at a time.
/// Only what was copied is removed: a file that arrived or grew during the copy stays, with its folders.
/// Cancel (and Pause) are checked before each top-level item, so a move with several items stops at the next item
/// boundary. On cancel the items already removed from the source stay moved at the destination (and are returned
/// as undoable), while the remaining items stay at their source and the copies made for them at the destination are
/// removed again, so nothing stays duplicated.
fn finish_move(tops: &[(PathBuf, PathBuf)], entries: &[Entry], p: &Progress) -> Result<Copied, MoveError> {
    finish_move_with(tops, entries, p, || p.wait())
}

/// `remove_file` / `remove_dir` that also takes read-only items.
#[allow(clippy::permissions_set_readonly_false)] // Windows only: it clears the read-only attribute
pub(super) fn remove_entry(p: &Path, dir: bool) -> std::io::Result<()> {
    let remove = || if dir { fs::remove_dir(p) } else { fs::remove_file(p) };
    remove().or_else(|e| {
        if e.kind() != std::io::ErrorKind::PermissionDenied { return Err(e); }
        let mut perm = fs::symlink_metadata(p)?.permissions();
        perm.set_readonly(false);
        fs::set_permissions(p, perm)?;
        remove()
    })
}

/// A size or time mismatch can rule out a copy (allow 2 s for FAT rounding, #2571).
/// Even identical timestamps can survive an edit, so compare bytes before deleting either file.
pub(super) fn changed_since_copy(src: &Path, copy: &Path) -> bool {
    let a = match fs::metadata(src) {
        Ok(a) => a,
        Err(e) => return e.kind() != std::io::ErrorKind::NotFound,
    };
    let Ok(b) = fs::metadata(copy) else { return true };
    if a.len() != b.len() { return true; }
    if let (Ok(x), Ok(y)) = (a.modified(), b.modified()) {
        if x.duration_since(y).unwrap_or_else(|e| e.duration()) > std::time::Duration::from_secs(2) { return true; }
    }
    !same_bytes(src, copy, a.len()).unwrap_or(false) // unreadable: keep it
}

fn same_bytes(a: &Path, b: &Path, len: u64) -> std::io::Result<bool> {
    use std::io::Read;
    let (mut a, mut b) = (fs::File::open(a)?, fs::File::open(b)?);
    let chunk = len.clamp(1, 1 << 16) as usize;
    let (mut x, mut y) = (vec![0; chunk], vec![0; chunk]);
    loop {
        let n = a.read(&mut x)?;
        if n == 0 { return Ok(b.read(&mut y)? == 0); }
        b.read_exact(&mut y[..n])?;
        if x[..n] != y[..n] { return Ok(false); }
    }
}

/// Removes from the source what was copied to `dst`; what could not be removed goes into `left`.
/// Returns `true` when every walked entry under `root` was removed (or already gone).
fn remove_copied(root: &Path, dst: &Path, under: &Under, entries: &[Entry], left: &mut Vec<(PathBuf, std::io::Error)>) -> bool {
    let before = left.len();
    // A skipped descendant splits a top-level move into smaller complete subtrees.
    // Match source paths, including when the destination got a free name.
    for (src, _, size) in under.of(root).into_iter().map(|i| &entries[i]) {
        let Ok(relative) = src.strip_prefix(root) else { continue };
        let copy = if relative.as_os_str().is_empty() { dst.to_owned() } else { dst.join(relative) };
        let r = if size.is_some() && changed_since_copy(src, &copy) {
            Err(std::io::Error::other(t!("файл изменился во время копирования", "the file changed while it was being copied", ar: "تغيّر الملف أثناء نسخه", ja: "コピー中にファイルが変更されました", pt: "o arquivo mudou durante a cópia", zh: "文件在复制过程中发生了变化", es: "el archivo cambió durante la copia", de: "die Datei wurde während des Kopierens geändert", fr: "le fichier a changé pendant la copie", tr: "dosya kopyalanırken değişti", tw: "檔案在複製期間已變更", uk: "файл змінився під час копіювання", it: "il file è cambiato durante la copia")))
        } else {
            remove_entry(src, size.is_none())
        };
        if let Err(e) = r {
            if e.kind() != std::io::ErrorKind::NotFound { left.push((src.clone(), e)); }
        }
    }
    left.len() == before
}

pub(super) fn finish_move_with(tops: &[(PathBuf, PathBuf)], entries: &[Entry], p: &Progress, mut wait: impl FnMut() -> bool) -> Result<Copied, MoveError> {
    let mut left = Vec::new();
    let mut moved: Vec<(PathBuf, PathBuf)> = Vec::new();
    let mut cancelled = false;
    let under = Under::new(entries, tops.len());
    for (i, (src, dst)) in tops.iter().enumerate() {
        if !wait() {
            rollback(&tops[i..], entries);
            cancelled = true;
            break;
        }
        p.set_current(src);
        if remove_copied(src, dst, &under, entries, &mut left) {
            moved.push((src.clone(), dst.clone()));
        }
    }
    if let Some((path, e)) = left.first() {
        let message = tf!("Скопировано, но не удалось удалить {}: {}", "Copied, but {} could not be removed: {}", ar: "نُسخ، لكن تعذرت إزالة {}: {}", ja: "コピーしましたが、{} を削除できませんでした: {}", pt: "Copiado, mas não foi possível remover {}: {}", zh: "已复制，但无法删除 {}：{}", es: "Copiado, pero no se pudo eliminar {}: {}", de: "Kopiert, aber {} konnte nicht entfernt werden: {}", fr: "Copié, mais impossible de supprimer {} : {}", tr: "Kopyalandı, ancak {} kaldırılamadı: {}", tw: "已複製，但無法刪除 {}：{}", uk: "Скопійовано, але не вдалося видалити {}: {}", it: "Copiato, ma non è stato possibile rimuovere {}: {}", path.display(), e);
        return Err(MoveError { message, moved });
    }
    if cancelled {
        return Ok(if moved.is_empty() { Copied::Cancelled } else { Copied::PartiallyMoved(moved) });
    }
    Ok(Copied::Done(moved))
}

fn keep_attributes(src: &Path, dst: &Path) {
    use std::os::windows::fs::MetadataExt;
    use windows_sys::Win32::Storage::FileSystem::*;
    let Ok(m) = fs::metadata(src) else { return };
    let marks = m.file_attributes() & (FILE_ATTRIBUTE_READONLY | FILE_ATTRIBUTE_HIDDEN | FILE_ATTRIBUTE_SYSTEM);
    if marks != 0 {
        unsafe { SetFileAttributesW(long_path(dst).as_ptr(), marks) };
    }
}

pub(super) fn copy_now(from: &[PathBuf], to: &Path, then_delete: bool, p: &Progress) -> Result<Copied, CopyError> {
    let mutated = AtomicBool::new(false);
    let result = (|| -> Result<Copied, MoveError> {
    let mut entries = vec![];
    let mut tops = Vec::new();
    let mut taken = std::collections::HashSet::new();
    if then_delete {
        let to_c = fs::canonicalize(to).map_err(|e| format!("{}: {e}", to.display()))?;
        for src in from {
            let src_c = fs::canonicalize(src).map_err(|e| format!("{}: {e}", src.display()))?;
            if path_inside(&to_c, &src_c) {
                return Err(tf!("Нельзя переместить {} в себя или свою подпапку", "Cannot move {} into itself or its subfolder", ar: "لا يمكن نقل {} إلى نفسه أو إلى مجلده الفرعي", ja: "{} を自身またはサブフォルダーに移動できません", pt: "Não é possível mover {} para dentro de si mesmo ou de uma subpasta", zh: "无法将 {} 移动到其自身或其子文件夹中", es: "No se puede mover {} dentro de sí mismo o de una subcarpeta", de: "{} kann nicht in sich selbst oder einen Unterordner verschoben werden", fr: "Impossible de déplacer {} dans lui-même ou un sous-dossier", tr: "{} kendisinin veya alt klasörünün içine taşınamaz", tw: "無法將 {} 移動至其自身或其子資料夾中", uk: "Не можна перемістити {} до себе або у свою підтеку", it: "Impossibile spostare {} in se stesso o in una sua sottocartella", src.display()).into());
            }
        }
    }
    let mut skipped_link: Option<PathBuf> = None;
    for src in from {
        if !p.wait() { return Ok(Copied::Cancelled); }
        let name = src.file_name().ok_or_else(|| format!("{}: no name", src.display()))?.to_string_lossy().into_owned();
        let top = free_name_beside(to, &name, fs::is_dir(src), &mut taken);
        tops.push((src.clone(), top.clone()));
        walk_in_with(src, PathBuf::from(top.file_name().unwrap()), &mut entries, Some(&p.cancel), false, Some(&mut skipped_link)).map_err(|e| format!("{}: {e}", src.display()))?;
        if !p.wait() { return Ok(Copied::Cancelled); }
    }
    p.total_files.store(entries.iter().filter(|e| e.2.is_some()).count() as u64, Relaxed);
    p.total_bytes.store(entries.iter().filter_map(|e| e.2).sum(), Relaxed);
    for (_, rel, size) in &entries {
        if !p.wait() {
            rollback(&tops, &entries);
            return Ok(Copied::Cancelled);
        }
        if size.is_none() {
            fs::create_dir_all(to.join(rel)).map_err(|e| format!("{}: {e}", to.join(rel).display()))?;
            mutated.store(true, Relaxed);
        }
    }
    let mut files: Vec<&Entry> = entries.iter().filter(|e| e.2.is_some()).collect();
    files.sort_by_key(|e| std::cmp::Reverse(e.2)); // big ones first: the small ones fill the gaps at the end
    let threads = io_threads(from, Some(to));
    let separate_ssds = threads == 8; // io_threads gives 8 only when both ends are different SSDs
    let next = AtomicU64::new(0);
    let errors: Mutex<Vec<String>> = Mutex::new(vec![]);
    let skipped = Mutex::new(std::collections::HashSet::new());
    std::thread::scope(|s| {
        for _ in 0..threads {
            s.spawn(|| {
                background_io(); // the copy threads themselves, not only the job thread, must yield the disks
                while p.wait() {
                    let Some(e) = files.get(next.fetch_add(1, Relaxed) as usize) else { break; };
                    if !p.wait() { break; }
                    p.set_current(&e.1);
                    let dst = to.join(&e.1);
                    match p.run_item(&e.0, || copy_file(&e.0, &dst, e.2.unwrap(), separate_ssds, p)) {
                        Ok(true) => {
                            mutated.store(true, Relaxed);
                            _ = p.files.fetch_add(1, Relaxed);
                        }
                        Ok(false) => {
                            skipped.lock().unwrap_or_else(|e| e.into_inner()).insert(e.0.clone());
                            p.total_bytes.fetch_sub(e.2.unwrap(), Relaxed);
                            p.total_files.fetch_sub(1, Relaxed);
                        }
                        Err(err) if p.cancelled() => {
                            // CopyFileEx stopped in the middle: no half file left behind. After any other error (the name
                            // was already taken, say) the file there may be someone else's
                            if err.raw_os_error() == Some(ERROR_REQUEST_ABORTED as i32) { let _ = fs::remove_file(&dst); }
                        }
                        Err(err) => {
                            if fs::symlink_metadata(&dst).is_ok() { mutated.store(true, Relaxed); } // a partial file may remain
                            errors.lock().unwrap_or_else(|e| e.into_inner()).push(format!("{}: {err}", e.0.display()));
                        }
                    }
                }
            });
        }
    });
    if p.cancelled() {
        rollback(&tops, &entries);
        return Ok(Copied::Cancelled);
    }
    let errors = errors.into_inner().unwrap();
    if !errors.is_empty() {
        let more = if errors.len() > 5 { tf!("\n… и ещё {}", "\n… and {} more", ar: "\n… و{} أخرى", ja: "\n… ほか {} 件", pt: "\n… e mais {}", zh: "\n… 还有 {} 个", es: "\n… y {} más", de: "\n… und {} weitere", fr: "\n… et {} de plus", tr: "\n… ve {} tane daha", tw: "\n… 還有 {} 個", uk: "\n… і ще {}", it: "\n… e altri {}", errors.len() - 5) } else { String::new() };
        let kept = if then_delete { t!("\nИз источника ничего не удалено.", "\nNothing was deleted from the source.", ar: "\nلم يُحذف شيء من المصدر.", ja: "\nコピー元からは何も削除されていません。", pt: "\nNada foi excluído da origem.", zh: "\n源位置未删除任何内容。", es: "\nNo se eliminó nada del origen.", de: "\nAus der Quelle wurde nichts gelöscht.", fr: "\nRien n’a été supprimé de la source.", tr: "\nKaynaktan hiçbir şey silinmedi.", tw: "\n來源未刪除任何項目。", uk: "\nІз джерела нічого не видалено.", it: "\nNon è stato eliminato nulla dall'origine.") } else { "" };
        return Err(tf!("Не скопировано файлов: {}\n{}{}{}", "{} file(s) were not copied:\n{}{}{}", ar: "لم تُنسخ {} من الملفات:\n{}{}{}", ja: "{} 個のファイルをコピーできませんでした:\n{}{}{}", pt: "{} arquivo(s) não copiado(s):\n{}{}{}", zh: "{} 个文件未复制：\n{}{}{}", es: "{} archivo(s) sin copiar:\n{}{}{}", de: "{} Datei(en) nicht kopiert:\n{}{}{}", fr: "{} fichier(s) non copié(s) :\n{}{}{}", tr: "{} dosya kopyalanmadı:\n{}{}{}", tw: "{} 個檔案未複製：\n{}{}{}", uk: "Не скопійовано файлів: {}\n{}{}{}", it: "{} file non sono stati copiati:\n{}{}{}", errors.len(), errors[..errors.len().min(5)].join("\n"), more, kept).into());
    }
    let skipped = skipped.into_inner().unwrap();
    tops.retain(|(src, _)| !skipped.contains(src));
    if then_delete {
        if !p.wait() {
            rollback(&tops, &entries);
            return Ok(Copied::Cancelled);
        }
        if let Some(l) = skipped_link.or_else(|| from.iter().find(|s| is_folder_link(s)).cloned()) {
            return Err((tf!("Скопировано, но ссылки на папки не переносятся: {}", "Copied, but folder links are not moved: {}", ar: "نُسخ، لكن روابط المجلدات لا تُنقل: {}", ja: "コピーしましたが、フォルダー リンクは移動されません: {}", pt: "Copiado, mas links de pasta não são movidos: {}", zh: "已复制，但文件夹链接不会移动：{}", es: "Copiado, pero los vínculos a carpetas no se mueven: {}", de: "Kopiert, aber Ordnerverknüpfungen werden nicht verschoben: {}", fr: "Copié, mais les liens de dossier ne sont pas déplacés : {}", tr: "Kopyalandı, ancak klasör bağlantıları taşınmaz: {}", tw: "已複製，但資料夾連結不會移動：{}", uk: "Скопійовано, але посилання на теки не переносяться: {}", it: "Copiato, ma i collegamenti a cartelle non vengono spostati: {}", l.display()) + t!("\nИз источника ничего не удалено.", "\nNothing was deleted from the source.", ar: "\nلم يُحذف شيء من المصدر.", ja: "\nコピー元からは何も削除されていません。", pt: "\nNada foi excluído da origem.", zh: "\n源位置未删除任何内容。", es: "\nNo se eliminó nada del origen.", de: "\nAus der Quelle wurde nichts gelöscht.", fr: "\nRien n’a été supprimé de la source.", tr: "\nKaynaktan hiçbir şey silinmedi.", tw: "\n來源未刪除任何項目。", uk: "\nІз джерела нічого не видалено.", it: "\nNon è stato eliminato nulla dall'origine.")).into());
        }
    }
    // hidden / system / read-only marks of the folders (files keep theirs through CopyFileExW)
    for (src, rel, _) in entries.iter().filter(|e| e.2.is_none()) {
        keep_attributes(src, &to.join(rel));
    }
    if then_delete {
        if !skipped.is_empty() {
            // Keep every ancestor of a skipped file. Only complete siblings may be
            // removed from the source or recorded as a move for Undo.
            let keep: std::collections::HashSet<_> = skipped.iter().flat_map(|p| p.ancestors()).collect();
            tops.retain(|(src, _)| !keep.contains(src.as_path()));
            for (src, rel, _) in &entries {
                if !keep.contains(src.as_path()) && src.parent().is_some_and(|parent| keep.contains(parent))
                    && rel.components().count() > 1 {
                    tops.push((src.clone(), to.join(rel)));
                }
            }
        }
        return finish_move(&tops, &entries, p);
    }
    Ok(Copied::Done(tops))
    })();
    result.map_err(|MoveError { message, moved }| CopyError { message, invalidate_undo: mutated.load(Relaxed), moved })
}
