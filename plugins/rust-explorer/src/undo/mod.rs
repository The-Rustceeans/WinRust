//! rust-explorer: Ctrl+Z / Ctrl+Y — undo and redo file operations made through this window
//! (rename, new folder / file, delete to the Recycle Bin, paste when the destination is known, and desktop icon layouts).
//! (split out of main.rs; shares its items through `super::*`).

use super::*;
use std::cell::Cell;

const MAX: usize = 64;

#[derive(Clone)]
pub(super) enum UndoAction {
    Rename { from: PathBuf, to: PathBuf }, // undo: to -> from; redo: from -> to
    Renames(Vec<(PathBuf, PathBuf)>), // (original, now): several renamed at once
    Recycle(Vec<recycle::Item>), // undo: put the $R files back; redo: delete the originals again
    Created { path: PathBuf, dir: bool, made: Made }, // undo: remove; redo: create the same kind again
    Move(Vec<(PathBuf, PathBuf)>), // (original, now): undo moves back; redo moves forward
    Copy(Vec<(PathBuf, PathBuf)>), // (source, destination): undo deletes destinations; redo copies again
    Layout { before: String, after: String }, // desktop icon positions: undo applies before; redo applies after
}

/// Size and time of a file as it was created: more than nothing when its type has a template ("New > ...").
type Made = (u64, Option<std::time::SystemTime>);

struct UndoStack<T> {
    items: Vec<T>,
    redo: Vec<T>,
    blocked: bool,
    generation: u64, // bumped when an unsupported operation clears the undo history
    redo_generation: u64, // bumped whenever a new operation/unsupported op invalidates redo
}

enum Take<T> {
    Empty,
    Unsupported,
    Action { index: usize, generation: u64, action: T },
}

impl<T> UndoStack<T> {
    const fn new() -> Self {
        Self { items: Vec::new(), redo: Vec::new(), blocked: false, generation: 0, redo_generation: 0 }
    }

    fn record(&mut self, action: T) {
        self.items.push(action);
        if self.items.len() > MAX { self.items.remove(0); }
        self.redo.clear();
        self.redo_generation = self.redo_generation.wrapping_add(1);
    }

    fn record_unsupported(&mut self) {
        self.items.clear();
        self.redo.clear();
        self.blocked = true;
        self.generation = self.generation.wrapping_add(1);
        self.redo_generation = self.redo_generation.wrapping_add(1);
    }

    fn push_undo(&mut self, action: T) {
        self.items.push(action);
        if self.items.len() > MAX { self.items.remove(0); }
    }

    fn push_redo(&mut self, action: T) {
        self.redo.push(action);
        if self.redo.len() > MAX { self.redo.remove(0); }
    }

    fn take(&mut self) -> Take<T> {
        if let Some(action) = self.items.pop() {
            return Take::Action { index: self.items.len(), generation: self.generation, action };
        }
        if self.blocked {
            self.blocked = false;
            self.items.clear();
            self.redo.clear();
            self.redo_generation = self.redo_generation.wrapping_add(1);
            return Take::Unsupported;
        }
        Take::Empty
    }

    fn restore(&mut self, index: usize, generation: u64, action: T) {
        // An unsupported operation finished while this one was executing: it cleared everything, including us.
        if generation != self.generation { return; }
        self.items.insert(index.min(self.items.len()), action);
        while self.items.len() > MAX { self.items.remove(0); }
    }

    fn take_redo(&mut self) -> Take<T> {
        if let Some(action) = self.redo.pop() {
            return Take::Action { index: self.redo.len(), generation: self.redo_generation, action };
        }
        Take::Empty
    }

    fn restore_redo(&mut self, index: usize, generation: u64, action: T) {
        // A new operation (or an unsupported one) happened while this redo was executing: its redo history is gone.
        if generation != self.redo_generation { return; }
        self.redo.insert(index.min(self.redo.len()), action);
        while self.redo.len() > MAX { self.redo.remove(0); }
    }
}

enum HistoryEvent {
    Action(UndoAction),
    Unsupported,
}

thread_local! {
    static STACK: RefCell<UndoStack<UndoAction>> = const { RefCell::new(UndoStack::new()) };
    static OPERATING: Cell<bool> = const { Cell::new(false) }; // undo or redo is pumping Shell messages
    static PENDING: RefCell<Vec<HistoryEvent>> = const { RefCell::new(Vec::new()) };
}

/// Apply history changes produced while an undo/redo was pumping messages (a background job can finish then).
fn drain_pending() {
    let events = PENDING.with_borrow_mut(std::mem::take);
    for event in events {
        match event {
            HistoryEvent::Action(action) => STACK.with_borrow_mut(|s| s.record(action)),
            HistoryEvent::Unsupported => STACK.with_borrow_mut(|s| s.record_unsupported()),
        }
    }
}

pub(super) fn record(action: UndoAction) {
    if OPERATING.get() {
        PENDING.with_borrow_mut(|p| p.push(HistoryEvent::Action(action)));
    } else {
        STACK.with_borrow_mut(|s| s.record(action));
    }
}

/// An operation we cannot reverse: clear the older history and redo immediately, and remember that the next
/// Ctrl+Z should explain why nothing older can be undone.
pub(super) fn record_unsupported() {
    if OPERATING.get() {
        PENDING.with_borrow_mut(|p| p.push(HistoryEvent::Unsupported));
    } else {
        STACK.with_borrow_mut(|s| s.record_unsupported());
    }
}

pub(super) fn record_created(path: &Path, dir: bool) {
    let made = if dir { (0, None) } else { fs::symlink_metadata(path).map_or((0, None), |m| (m.len(), m.modified().ok())) };
    record(UndoAction::Created { path: path.to_path_buf(), dir, made });
}

pub(super) fn record_layout(before: String, after: String) {
    if !before.is_empty() && !after.is_empty() && before != after {
        record(UndoAction::Layout { before, after });
    }
}

fn rename_action(from: &Path, new: &str) -> Option<UndoAction> {
    from.file_name().is_some_and(|n| n != std::ffi::OsStr::new(new)).then(|| UndoAction::Rename { from: from.to_path_buf(), to: from.with_file_name(new) })
}

/// `new`: the name the item has now, not the typed one. None: its folder was merged into another, which cannot be taken apart.
pub(super) fn record_rename(from: &Path, new: Option<&str>) {
    let Some(new) = new else { return record_unsupported() };
    if let Some(action) = rename_action(from, new) {
        record(action);
    }
}

/// `paths` moved / copied into `dir` by the shell; remembers the destinations when the result is unambiguous
/// (local paths, no name clash: the shell asks about those, so the new name is not known here).
pub(super) mod menu;
mod ops;
mod run;
mod steps;
pub(super) use ops::{classify_shell_outcome, delete_in_background, delete_to_bin, paste_plan, wait_for_deletes};
pub(super) use steps::already_exists_text;
pub(super) use run::{redo_last, undo_last, warn_busy};
#[cfg(test)]
use steps::remove_created;
#[cfg(test)]
pub(crate) fn move_back_for_test(pairs: &[(PathBuf, PathBuf)]) -> Result<(), String> {
    let out = steps::move_back(std::ptr::null_mut(), pairs);
    if let Some(err) = out.error { return Err(err); }
    if out.remaining.is_some() { return Err("remaining".into()); }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::steps::recreate_created;

    fn stack_of(values: &[i32]) -> UndoStack<i32> {
        let mut stack = UndoStack::new();
        for &v in values { stack.record(v); }
        stack
    }

    #[test]
    fn stack_keeps_the_newest_64_entries() {
        let stack = stack_of(&(0..65).collect::<Vec<_>>());
        assert_eq!(stack.items.len(), MAX);
        assert_eq!(stack.items[0], 1);
        assert_eq!(*stack.items.last().unwrap(), 64);
    }

    #[test]
    fn unsupported_clears_older_history_and_prompts_once() {
        let mut stack = stack_of(&[1, 2]);
        stack.push_redo(9);
        stack.record_unsupported();
        assert!(stack.items.is_empty() && stack.redo.is_empty() && stack.blocked);

        // Supported work done after the barrier is still undoable.
        stack.record(3);
        assert!(matches!(stack.take(), Take::Action { action: 3, .. }));
        assert!(matches!(stack.take(), Take::Unsupported));
        assert!(matches!(stack.take(), Take::Empty));
        assert!(stack.items.is_empty() && !stack.blocked);
    }

    #[test]
    fn a_failed_undo_is_put_back_below_a_newer_action() {
        let mut stack = stack_of(&[1, 2]);
        let Take::Action { index, generation, action } = stack.take() else { panic!("expected action") };
        assert_eq!((index, action), (1, 2));
        stack.record(3); // finished while the Shell pumped messages
        stack.restore(index, generation, 22);
        assert_eq!(stack.items, [1, 22, 3]);

        let mut popped = Vec::new();
        while let Take::Action { action, .. } = stack.take() { popped.push(action); }
        assert_eq!(popped, [3, 22, 1]);
    }

    #[test]
    fn an_unsupported_operation_during_undo_discards_the_failed_action() {
        let mut stack = stack_of(&[1, 2]);
        let Take::Action { index, generation, .. } = stack.take() else { panic!("expected action") };
        stack.record_unsupported();
        stack.restore(index, generation, 2);
        assert!(stack.items.is_empty() && stack.redo.is_empty() && stack.blocked);
        assert!(matches!(stack.take(), Take::Unsupported));
    }

    #[test]
    fn a_new_operation_clears_redo_history() {
        let mut stack = stack_of(&[1]);
        stack.push_redo(10);
        stack.record(2);
        assert!(stack.redo.is_empty());
        assert_eq!(stack.items, [1, 2]);
    }

    #[test]
    fn redo_failure_is_put_back_at_its_old_position() {
        let mut stack = UndoStack::new();
        stack.push_redo(10);
        stack.push_redo(20);
        let Take::Action { index, generation, action } = stack.take_redo() else { panic!("expected redo") };
        assert_eq!((index, action), (1, 20));
        stack.push_undo(5);
        stack.restore_redo(index, generation, 22);
        assert_eq!(stack.redo, [10, 22]);
        assert_eq!(stack.items, [5]);
    }

    #[test]
    fn a_new_operation_during_redo_invalidates_the_restored_redo() {
        let mut stack = UndoStack::new();
        stack.push_redo(10);
        let Take::Action { index, generation, .. } = stack.take_redo() else { panic!("expected redo") };
        stack.record(7); // finished while the Shell pumped messages
        stack.restore_redo(index, generation, 10);
        assert!(stack.redo.is_empty());
        assert_eq!(stack.items, [7]);
    }

    #[test]
    fn redo_success_leaves_older_redo_entries() {
        let mut stack = UndoStack::new();
        stack.push_redo(10);
        stack.push_redo(20);
        let Take::Action { action, .. } = stack.take_redo() else { panic!("expected redo") };
        assert_eq!(action, 20);
        stack.push_undo(action);
        assert_eq!(stack.items, [20]);
        assert_eq!(stack.redo, [10]);
    }

    #[test]
    fn rename_to_the_same_name_is_not_recorded() {
        assert!(rename_action(Path::new(r"C:\a\b.txt"), "b.txt").is_none());
        assert!(rename_action(Path::new(r"C:\a\b.txt"), "c.txt").is_some());
    }

    #[test]
    fn a_folder_merged_by_a_rename_is_not_undoable() {
        record_rename(Path::new(r"C:\a\one"), Some("one (2)"));
        assert!(matches!(STACK.with_borrow_mut(|s| s.take()), Take::Action { action: UndoAction::Rename { to, .. }, .. } if to == Path::new(r"C:\a\one (2)")));
        record_rename(Path::new(r"C:\a\one"), None);
        assert!(matches!(STACK.with_borrow_mut(|s| s.take()), Take::Unsupported));
    }

    #[test]
    fn paths_compare_with_unicode_case_folding() {
        assert!(pins::same_path(Path::new(r"C:\A\файл"), Path::new(r"c:\a\ФАЙЛ")));
        assert!(!pins::same_path(Path::new(r"C:\a"), Path::new(r"C:\b")));
    }

    #[test]
    fn created_is_removed_only_while_empty() {
        let d = std::env::temp_dir().join(format!("rx-undo-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        let dir = d.join("new folder");
        fs::create_dir(&dir).unwrap();
        assert!(remove_created(&dir, (0, None)).is_ok() && !dir.exists());
        assert!(recreate_created(&dir, true).is_ok() && dir.is_dir());
        fs::write(dir.join("kept.txt"), "x").unwrap();
        assert!(remove_created(&dir, (0, None)).is_err() && dir.exists());
        fs::remove_dir_all(&dir).unwrap();
        let file = d.join("new.txt");
        fs::write(&file, "").unwrap();
        assert!(remove_created(&file, (0, None)).is_ok() && !file.exists());
        assert!(recreate_created(&file, false).is_ok() && file.is_file());
        fs::write(&file, "text").unwrap();
        assert!(remove_created(&file, (0, None)).is_err() && file.exists());
        // made from a template: removed as it was made, kept once saved again
        let made = fs::metadata(&file).map(|m| (m.len(), m.modified().ok())).unwrap();
        assert!(remove_created(&file, (made.0, made.1.map(|t| t - std::time::Duration::from_secs(5)))).is_err() && file.exists());
        assert!(remove_created(&file, made).is_ok() && !file.exists());
        let target = d.join("target.txt");
        fs::write(&target, "").unwrap();
        let link = d.join("new-link.txt");
        let linked = std::os::windows::fs::symlink_file(&target, &link).is_ok();
        if linked {
            assert!(remove_created(&link, (0, None)).is_err() && fs::symlink_metadata(&link).is_ok());
        }
        let _ = fs::remove_dir_all(&d);
    }
}
