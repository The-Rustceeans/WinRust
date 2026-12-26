//! rust-explorer: Rename (F2, the toolbar, the menus): the name box on one item, a small window for several.
//! (shares its items through `super::*`).
#![allow(unsafe_op_in_unsafe_fn)]

use super::*;
use std::collections::{HashMap, HashSet};
use ui::has_invalid_name_chars;

mod dialog;
mod layout;
mod plan;
mod steps;
use plan::{Item, key, name_of};

pub(super) fn start(h: HWND) {
    let (list, _, paths) = selected();
    if paths.len() < 2 || paths.iter().any(sh::is_portable) { // a phone's files have no path to rename: one at a time, by the shell
        
        if let Some(i) = rename_row(list) { unsafe { SetFocus(list) }; put(list, LVM_EDITLABELW, i, 0); }
        return;
    }
    if jobs::busy() { return warn_busy(h); }
    let folders: HashSet<PathBuf> = ST.with_borrow(|st| st.rows.iter().filter(|r| r.dir).map(|r| exact::row_path(&st.dir, &r.name)).collect());
    let items: Vec<Item> = paths.into_iter().map(|path| Item { dir: folders.contains(&path), path }).collect();
    let taken = off_ui(|| {
        let dirs: HashSet<&Path> = items.iter().filter_map(|i| i.path.parent()).collect();
        dirs.into_iter().flat_map(|d| fs::read_dir(d).into_iter().flatten().flatten()).map(|e| key(&e.path())).collect()
    });
    let Some(pairs) = (unsafe { dialog::ask(h, items, taken) }) else { return };
    let (at, error) = run(h, &pairs, true);
    let done: Vec<(PathBuf, PathBuf)> = pairs.into_iter().zip(at).filter(|((from, _), at)| from != at).map(|((from, _), at)| (from, at)).collect();
    if !done.is_empty() {
        let now: Vec<PathBuf> = done.iter().map(|(_, now)| now.clone()).collect();
        record(UndoAction::Renames(done));
        if desk() || !ui::searching() { // search results stay on screen, `run` gave them their new names
            reload_then(h, move || if !desk() { unsafe { select_paths(&now) } });
        }
    }
    if let Some(e) = error { warn(h, &e); }
}

/// Renames (from, to) and never overwrites: where each item is now, and what to tell the user. `stop`: at the first error.
pub(super) fn run(h: HWND, pairs: &[(PathBuf, PathBuf)], stop: bool) -> (Vec<PathBuf>, Option<String>) {
    let was_renaming = RENAMING.swap(true, Relaxed);
    let steps::Ran { at, errors } = off_ui(|| steps::run(pairs, stop, recycle::move_no_replace));
    let rows = rename_rows(&pairs.iter().map(|(from, _)| from).zip(&at).filter(|(from, at)| from != at).collect());
    if desk() { layouts::rename_positions(h, &rows); }
    RENAMING.store(was_renaming, Relaxed);
    if errors.is_empty() { return (at, None); }
    let mut text: Vec<String> = errors.iter().take(5).map(|(i, e)| format!("{}: {e}", name_of(&pairs[*i].0))).collect();
    if errors.len() > 5 { text.push("…".into()); }
    // a swap that could be neither finished nor taken back: say where the file is
    text.extend(pairs.iter().zip(&at).filter(|((from, to), at)| *at != from && *at != to).map(|((from, _), at)| format!("{} → {}", name_of(from), name_of(at))));
    let done = pairs.iter().zip(&at).filter(|((_, to), at)| *at == to).count();
    let text = tf!("Не удалось переименовать:\n{}\n\nПереименовано: {} из {}", "Couldn't rename:\n{}\n\nRenamed: {} of {}", ar: "تعذرت إعادة التسمية:\n{}\n\nأُعيدت تسمية: {} من {}", ja: "名前を変更できませんでした:\n{}\n\n変更済み: {} / {}", pt: "Não foi possível renomear:\n{}\n\nRenomeados: {} de {}", zh: "无法重命名：\n{}\n\n已重命名：{} / {}", es: "No se pudo cambiar el nombre:\n{}\n\nCambiados: {} de {}", de: "Konnte nicht umbenannt werden:\n{}\n\nUmbenannt: {} von {}", fr: "Impossible de renommer :\n{}\n\nRenommés : {} sur {}", tr: "Yeniden adlandırılamadı:\n{}\n\nYeniden adlandırılan: {} / {}", tw: "無法重新命名：\n{}\n\n已重新命名：{} / {}", ko: "이름을 바꿀 수 없습니다:\n{}\n\n바꾼 항목: {} / {}", uk: "Не вдалося перейменувати:\n{}\n\nПерейменовано: {} з {}", pl: "Nie udało się zmienić nazwy:\n{}\n\nZmieniono: {} z {}", text.join("\n"), done, pairs.len());
    (at, Some(text))
}

/// The rows on screen take the new names of `moved` (old path -> new path); returns their (old, new) names.
fn rename_rows(moved: &HashMap<&PathBuf, &PathBuf>) -> Vec<(String, String)> {
    let (list, names) = ST.with_borrow_mut(|st| {
        let mut names = Vec::new();
        for (i, r) in st.rows.iter_mut().enumerate().filter(|(_, r)| !r.hdr) {
            let Some(to) = moved.get(&exact::row_path(&st.dir, &r.name)) else { continue };
            // a search result and an icon of the public desktop carry their whole path
            let new = Path::new(&r.name).with_file_name(name_of(to)).to_string_lossy().into_owned();
            names.push((std::mem::replace(&mut r.name, new.clone()), new));
            r.icon = -1;
            if r.thumb == -1 { r.thumb = -2; } // a picture asked for under the old path has to be asked for again
            if let Some(l) = st.labels.get_mut(i) { l.clear(); }
        }
        (st.list, names)
    });
    unsafe { InvalidateRect(list, ptr::null(), 0) };
    names
}

/// Runs `f` on a worker, so that a slow disk leaves the window painted; its keys and clicks wait until `f` is done.
fn off_ui<T: Send>(f: impl FnOnce() -> T + Send) -> T {
    std::thread::scope(|s| {
        let worker = s.spawn(f);
        while !worker.is_finished() {
            unsafe {
                MsgWaitForMultipleObjects(0, ptr::null(), 0, 10, QS_PAINT | QS_SENDMESSAGE);
                let mut msg: MSG = std::mem::zeroed();
                while PeekMessageW(&mut msg, ptr::null_mut(), WM_PAINT, WM_PAINT, PM_REMOVE) != 0 { DispatchMessageW(&msg); }
            }
        }
        worker.join().unwrap()
    })
}

#[cfg(test)]
#[test]
fn files_on_disk_swap_change_case_and_never_replace_another() {
    let d = env::temp_dir().join(format!("rx-batch-{}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(d.join("dir")).unwrap();
    for n in ["a", "b", "c", "d", "kept"] { fs::write(d.join(n), n).unwrap(); }
    let pairs = |v: &[(&str, &str)]| -> Vec<(PathBuf, PathBuf)> { v.iter().map(|(a, b)| (d.join(a), d.join(b))).collect() };
    let there = pairs(&[("a", "b"), ("b", "a"), ("c", "C"), ("dir", "folder"), ("d", "dir")]);
    assert!(steps::run(&there, true, recycle::move_no_replace).errors.is_empty());
    let read = |n: &str| fs::read_to_string(d.join(n)).unwrap();
    assert_eq!((read("a"), read("b"), read("dir")), ("b".into(), "a".into(), "d".into()));
    assert!(d.join("folder").is_dir() && fs::read_dir(&d).unwrap().flatten().any(|e| e.file_name() == "C"));
    let ran = steps::run(&pairs(&[("a", "KEPT"), ("b", "free")]), true, recycle::move_no_replace);
    assert_eq!((ran.errors.len(), ran.at[0].clone(), read("kept"), read("a"), read("b")), (1, d.join("a"), "kept".into(), "b".into(), "a".into()));
    let back: Vec<_> = there.into_iter().map(|(from, to)| (to, from)).collect();
    assert!(steps::run(&back, false, recycle::move_no_replace).errors.is_empty());
    assert_eq!((read("a"), read("b"), read("d")), ("a".into(), "b".into(), "d".into()));
    assert!(d.join("dir").is_dir());
    fs::remove_dir_all(&d).unwrap();
}
