use super::*;
use super::copy::{remove_entry};
use super::volume::{io_threads};
use super::walk::{JobError, JobProduct, begin, complete, outermost, spawn, walk_in};
use std::{path::{Path, PathBuf}, sync::{Arc, Mutex, atomic::{AtomicU64, Ordering::Relaxed}}};
use winrust_common::{t, tf};
use crate::undo::UndoAction;

/// Deletes files and folders on the background thread instead of blocking the UI on a huge tree. Files are removed
/// on several threads, then the empty folders are removed deepest-first. Folder links are removed
/// as links, never followed. Used for permanent deletes of large trees.
pub fn delete(h: isize, from: Vec<PathBuf>) -> bool {
    let what = t!("Удаление", "Deleting", ar: "جارٍ الحذف", ja: "削除中", pt: "Excluindo", zh: "正在删除", es: "Eliminando", de: "Löschen", fr: "Suppression", tr: "Siliniyor", tw: "正在刪除", uk: "Видалення", it: "Eliminazione").to_string();
    spawn(h, what, move |p| {
        let from = outermost(&from); // else what is inside a chosen folder is listed twice and reported as not deleted
        let mut entries = vec![];
        for src in &from {
            if !p.wait() { return Ok(JobProduct::Invalidate); }
            walk_in(src, PathBuf::new(), &mut entries, Some(&p.cancel), true).map_err(|e| JobError { message: format!("{}: {e}", src.display()), invalidate_undo: false })?;
            if p.cancelled() { return Ok(JobProduct::Invalidate); } // nothing was removed yet
        }
        let files: Vec<(PathBuf, u64)> = entries.iter().filter_map(|e| e.2.map(|size| (e.0.clone(), size))).collect();
        let folders: Vec<PathBuf> = entries.iter().filter(|e| e.2.is_none()).map(|e| e.0.clone()).collect();
        p.total_files.store(files.len() as u64, Relaxed);
        p.total_bytes.store(files.iter().map(|f| f.1).fold(0u64, u64::saturating_add), Relaxed);
        let threads = io_threads(&from, None);
        let next = AtomicU64::new(0);
        let errors: Mutex<Vec<String>> = Mutex::new(vec![]);
        let keep = Mutex::new(std::collections::HashSet::<PathBuf>::new());
        std::thread::scope(|s| {
            for _ in 0..threads {
                s.spawn(|| {
                    background_io();
                    while p.wait() {
                        let Some((path, len)) = files.get(next.fetch_add(1, Relaxed) as usize) else { break; };
                        if !p.wait() { break; }
                        p.set_current(path);
                        match p.run_item(path, || remove_entry(path, false)) {
                            Ok(true) => {
                                p.bytes.fetch_add(*len, Relaxed);
                                p.files.fetch_add(1, Relaxed);
                            }
                            Ok(false) => {
                                keep.lock().unwrap_or_else(|e| e.into_inner()).extend(path.ancestors().skip(1).map(Path::to_owned));
                                p.total_bytes.fetch_sub(*len, Relaxed);
                                p.total_files.fetch_sub(1, Relaxed);
                            }
                            Err(e) => errors.lock().unwrap_or_else(|e| e.into_inner()).push(format!("{}: {e}", path.display())),
                        }
                    }
                });
            }
        });
        if p.cancelled() {
            return Ok(JobProduct::Invalidate); // stop: the list refreshes to show what is already gone
        }
        // deepest first so children are gone before their parent
        let mut folders = folders;
        let mut keep = keep.into_inner().unwrap_or_else(|e| e.into_inner());
        folders.sort_by_key(|p| std::cmp::Reverse(p.components().count()));
        for dir in &folders {
            if !p.wait() { return Ok(JobProduct::Invalidate); }
            if keep.contains(dir) { continue; }
            p.set_current(dir);
            match p.run_item(dir, || remove_entry(dir, true)) {
                Ok(false) => keep.extend(dir.ancestors().skip(1).map(Path::to_owned)),
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
                    errors.lock().unwrap_or_else(|e| e.into_inner()).push(format!("{}: {e}", dir.display()));
                }
                _ => {}
            }
        }
        let errors = errors.into_inner().unwrap_or_else(|e| e.into_inner());
        if !errors.is_empty() {
            return Err(JobError { message: tf!("Не удалено: {}", "Could not delete: {}", ar: "تعذر الحذف: {}", ja: "削除できませんでした: {}", pt: "Não foi possível excluir: {}", zh: "无法删除：{}", es: "No se pudo eliminar: {}", de: "Konnte nicht löschen: {}", fr: "Impossible de supprimer : {}", tr: "Silinemedi: {}", tw: "無法刪除：{}", uk: "Не видалено: {}", it: "Impossibile eliminare: {}", errors[..errors.len().min(5)].join("\n")), invalidate_undo: true });
        }
        Ok(JobProduct::Invalidate)
    })
}

fn recycle_title() -> String {
    t!("Удаление в корзину", "Deleting to the Recycle Bin", ar: "جارٍ الحذف إلى سلة المحذوفات", ja: "ごみ箱へ削除中", pt: "Excluindo para a Lixeira", zh: "正在删除到回收站", cs: "Přesouvání do koše", es: "Eliminando a la Papelera de reciclaje", de: "In den Papierkorb löschen", fr: "Suppression vers la Corbeille", tr: "Geri Dönüşüm Kutusuna siliniyor", tw: "正在刪除至資源回收筒", ko: "휴지통으로 이동 중", uk: "Видалення до Кошика", it: "Eliminazione nel Cestino").to_string()
}

pub(crate) struct Recycled {
    pub outcome: crate::sh::Outcome,
    pub fresh: Vec<crate::recycle::Item>,
    pub deleted: Vec<PathBuf>,
}

impl Recycled {
    fn empty(outcome: crate::sh::Outcome) -> Self {
        Self { outcome, fresh: Vec::new(), deleted: Vec::new() }
    }
}

// Retry only the failed input, retaining the actual bin entries even on a later
// cancellation. A skipped item is not a successful MOVE for an OLE drag source.
fn recycle_queue(h: isize, from: &[PathBuf], asked: bool, p: &Arc<Progress>) -> Recycled {
    crate::sh::init();
    recycle_with(from, p, |src| crate::sh::delete_recycle(h as *mut _, src, asked, p.clone()))
}

pub(super) fn recycle_with(from: &[PathBuf], p: &Progress, mut delete: impl FnMut(&PathBuf) -> crate::sh::DeleteResult) -> Recycled {
    use crate::sh::Outcome;
    let from = outermost(from); // the shell no longer finds an item that went with its folder, and that would end the queue
    p.total_files.store(from.len() as u64, Relaxed);
    let mut result = Recycled::empty(Outcome::Done);
    let mut missing = Vec::new();
    'queue: for src in &from {
        p.set_current(src);
        loop {
            if !p.wait() { break 'queue; }
            let r = delete(src);
            let before = result.fresh.len();
            result.fresh.extend(r.new_paths.iter().filter_map(|path| crate::recycle::item_for_data(path)));
            if result.fresh.len() == before { missing.extend(r.deleted.iter().cloned()); }
            result.deleted.extend(r.deleted);
            if p.cancelled() { break 'queue; }
            if let Some(path) = r.locked {
                if p.conflicts.retry(&path, &p.cancel) { continue; }
                result.outcome = Outcome::Cancelled;
            } else {
                match r.outcome {
                    Outcome::Done => {}
                    Outcome::Cancelled => {
                        p.cancel.store(true, Relaxed);
                        break 'queue;
                    }
                    Outcome::Failed(e) => {
                        result.outcome = Outcome::Failed(format!("{}: {e}", src.display()));
                        break 'queue;
                    }
                }
            }
            p.files.fetch_add(1, Relaxed);
            break;
        }
    }
    if !missing.is_empty() { result.fresh.extend(crate::recycle::list_for(&missing)); }
    if p.cancelled() { result.outcome = Outcome::Cancelled; }
    result
}

/// `asked`: the user has agreed to this in our own box (`ask_delete`).
pub fn recycle_delete(h: isize, from: Vec<PathBuf>, asked: bool) -> bool {
    spawn(h, recycle_title(), move |p| {
        foreground_io(); // the shell moves the files: nothing here to hold back, and the dialog must not wait for an idle CPU
        let r = recycle_queue(h, &from, asked, p);
        let changed = !r.deleted.is_empty() || matches!(r.outcome, crate::sh::Outcome::Done);
        match (r.fresh.is_empty(), r.outcome) {
            (false, crate::sh::Outcome::Failed(e)) => Ok(JobProduct::Partial(UndoAction::Recycle(r.fresh), e, false)),
            (false, _) => Ok(JobProduct::Undo(UndoAction::Recycle(r.fresh))),
            (true, crate::sh::Outcome::Failed(message)) => Err(JobError { message, invalidate_undo: changed }),
            (true, _) if changed => Ok(JobProduct::Invalidate),
            _ => Ok(JobProduct::None),
        }
    })
}

pub(crate) fn recycle_modal(h: isize, from: &[PathBuf], asked: bool) -> Recycled {
    let Some(p) = begin(h, recycle_title()) else { return Recycled::empty(crate::sh::Outcome::Cancelled) };
    let result = std::thread::scope(|s| {
        let worker = s.spawn(|| recycle_queue(h, from, asked, &p));
        crate::progress::wait_for_result(|| worker.is_finished());
        worker.join().unwrap()
    });
    complete(&p, matches!(result.outcome, crate::sh::Outcome::Failed(_)));
    result
}
