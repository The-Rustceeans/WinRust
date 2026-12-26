use crate::*;
use crate::exact as fs;
use super::{HistoryEvent, UndoAction, record, record_unsupported};

pub(crate) fn paste_plan(paths: &[PathBuf], dir: &Path, clash: bool) -> Vec<(PathBuf, PathBuf)> {
    if clash {
        return Vec::new();
    }
    let mut seen = std::collections::HashSet::with_capacity(paths.len());
    let mut plan = Vec::with_capacity(paths.len());
    for p in paths {
        let Some(n) = p.file_name() else { continue };
        if !seen.insert(n.to_string_lossy().to_lowercase()) {
            return Vec::new();
        }
        plan.push((p.clone(), dir.join(n)));
    }
    plan
}

/// Classifies a completed Shell copy/move into `(done, undo_action, invalidate_undo)` on the worker thread so
/// metadata checks for large batches stay off the UI thread.
pub(crate) fn classify_shell_outcome(outcome: &sh::Outcome, cut: bool, count: usize, plan: Vec<(PathBuf, PathBuf)>) -> (bool, Option<UndoAction>, bool) {
    match outcome {
        sh::Outcome::Done => {
            if plan.len() == count && plan.iter().all(|(src, dst)| !pins::same_path(src, dst) && fs::symlink_metadata(dst).is_ok()) {
                let action = if cut { UndoAction::Move(plan) } else { UndoAction::Copy(plan) };
                (true, Some(action), false)
            } else {
                (true, None, true)
            }
        }
        sh::Outcome::Cancelled | sh::Outcome::Failed(_) => {
            // A failed or cancelled operation may have completed part of the batch before it stopped.
            let partial = plan.iter().any(|(src, dst)| fs::symlink_metadata(dst).is_ok() || (cut && fs::symlink_metadata(src).is_err()));
            (false, None, partial)
        }
    }
}

/// Delete to the Recycle Bin through the shell. The progress sink reports the recycle-bin items created by this
/// operation, so there is no full "scan every drive before and after" on the UI thread.
/// true = all of it was deleted; false = the shell failed or the user cancelled. Blocks: only for a drop, which has to
/// tell its source what happened; everything else uses `delete_in_background`.
pub(crate) fn delete_to_bin(h: HWND, paths: &[PathBuf], _dir: &Path) -> bool {
    let Some(asked) = ask_delete::confirm(h, paths) else { return false };
    let (done, history) = recycle_paths(h, paths, asked);
    match history {
        Some(HistoryEvent::Action(action)) => record(action),
        Some(HistoryEvent::Unsupported) => record_unsupported(),
        None => {}
    }
    done
}

/// Return the actual result to the drag source while retaining partial successes for Undo.
fn recycle_paths(h: HWND, paths: &[PathBuf], asked: bool) -> (bool, Option<HistoryEvent>) {
    let r = jobs::recycle_modal(h as isize, paths, asked);
    if let sh::Outcome::Failed(e) = &r.outcome { warn(h, e); }
    let history = if !r.fresh.is_empty() {
        Some(HistoryEvent::Action(UndoAction::Recycle(r.fresh)))
    } else if !r.deleted.is_empty() || (matches!(r.outcome, sh::Outcome::Done) && paths.iter().any(|p| fs::symlink_metadata(p).is_err())) {
        Some(HistoryEvent::Unsupported) // went somewhere we cannot put back (a phone, a permanent delete)
    } else {
        None
    };
    (matches!(r.outcome, sh::Outcome::Done), history)
}

/// Delete to the Recycle Bin on a background thread with the progress dialog: pause, resume and cancel reach the
/// shell through the operation's progress sink; WM_JOB records the undo and reloads.
pub(crate) fn delete_in_background(h: HWND, paths: &[PathBuf]) {
    let Some(asked) = ask_delete::confirm(h, paths) else { return };
    if !jobs::recycle_delete(h as isize, paths.to_vec(), asked) { super::run::warn_busy(h); }
}

/// The last window closed while files are still being deleted: the process stays until they are done.
pub(crate) fn wait_for_deletes() {
    jobs::set_paused(false);
    while jobs::busy() {
        // The message loop has exited. A new conflict can no longer get a reply.
        if jobs::progress().is_some_and(|p| p.notice.is_some()) { jobs::cancel(); }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn duplicate_filenames_produce_an_empty_paste_plan() {
        let d = std::env::temp_dir().join(format!("rx-undo-paste-plan-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let (a, b, c, target) = (d.join("a"), d.join("b"), d.join("c"), d.join("target"));
        for dir in [&a, &b, &c, &target] { std::fs::create_dir_all(dir).unwrap(); }
        let (a_notes, b_notes, c_upper) = (a.join("notes.txt"), b.join("notes.txt"), c.join("NOTES.TXT"));
        let (a_umlaut, b_umlaut, b_other) = (a.join("ä.txt"), b.join("Ä.txt"), b.join("other.txt"));
        for p in [&a_notes, &b_notes, &c_upper, &a_umlaut, &b_umlaut, &b_other] { std::fs::write(p, "x").unwrap(); }

        for colliding in [
            [a_notes.clone(), b_notes.clone()],
            [a_notes.clone(), c_upper.clone()],
            [a_umlaut.clone(), b_umlaut.clone()],
        ] {
            assert!(jobs::clashes(&colliding, &target), "colliding batch into empty target must clash");
            assert!(paste_plan(&colliding, &target, true).is_empty());
            assert!(paste_plan(&colliding, &target, false).is_empty(), "plan builder itself refuses duplicate destinations");
        }

        let distinct = [a_notes.clone(), b_other.clone()];
        assert!(!jobs::clashes(&distinct, &target));
        assert_eq!(
            paste_plan(&distinct, &target, false),
            vec![(a_notes, target.join("notes.txt")), (b_other, target.join("other.txt"))]
        );
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn classify_shell_outcome_preserves_undo_and_marks_partial_failures() {
        let d = std::env::temp_dir().join(format!("rx-undo-classify-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let (src_dir, dst_dir) = (d.join("src"), d.join("dst"));
        std::fs::create_dir_all(&src_dir).unwrap();
        std::fs::create_dir_all(&dst_dir).unwrap();
        let (src, dst) = (src_dir.join("a.txt"), dst_dir.join("a.txt"));
        std::fs::write(&src, "x").unwrap();

        // Cancelled before anything reached the destination: undo history stays intact.
        let plan = vec![(src.clone(), dst.clone())];
        let (done, undo, invalidate) = classify_shell_outcome(&sh::Outcome::Cancelled, false, 1, plan.clone());
        assert!(!done && undo.is_none() && !invalidate);

        // Clean copy completed: undoable Copy action.
        std::fs::write(&dst, "x").unwrap();
        let (done, undo, invalidate) = classify_shell_outcome(&sh::Outcome::Done, false, 1, plan.clone());
        assert!(done && matches!(undo, Some(UndoAction::Copy(ref p)) if *p == plan) && !invalidate);

        // Cancelled after destination file appeared: must invalidate undo history.
        let (done, undo, invalidate) = classify_shell_outcome(&sh::Outcome::Cancelled, false, 1, plan.clone());
        assert!(!done && undo.is_none() && invalidate);

        // Done with empty plan (clash/merge): must invalidate undo history.
        let (done, undo, invalidate) = classify_shell_outcome(&sh::Outcome::Done, false, 1, Vec::new());
        assert!(done && undo.is_none() && invalidate);

        let _ = std::fs::remove_dir_all(&d);
    }
}

