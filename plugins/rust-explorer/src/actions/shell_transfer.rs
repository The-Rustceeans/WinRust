//! Background Shell file transfers (`IFileOperation` copy/move and `paste_items`).
//!
//! Running `IFileOperation::PerformOperations` on a dedicated STA worker thread keeps both the
//! target window and (for drag-and-drop) the source window's `SHDoDragDrop` loop responsive
//! while preserving Windows' conflict prompts, UAC elevation, Recycle Bin/Undo history, and
//! folder refreshes.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use crate::*;
use super::warn;

/// What to refresh on the UI thread when a background transfer finishes.
pub(crate) enum AfterTransfer {
    /// Clipboard paste: reload and select the arrived items when still in the same folder.
    Paste,
    /// Drag-and-drop onto a folder, tab, nav item, or desktop icon.
    Refresh,
    /// Drag-and-drop onto a desktop fence folder menu; holds the fence HWND.
    Fence(isize),
}

/// Deferred drag-and-drop transfer posted from `IDropTarget::Drop` to the window's next loop turn.
pub(crate) struct DropTransfer {
    pub(crate) paths: Vec<PathBuf>,
    pub(crate) dir: PathBuf,
    pub(crate) cut: bool,
    pub(crate) async_drop: Option<u64>,
    pub(crate) after: AfterTransfer,
}

/// Completion payload posted by a background Shell transfer worker via `wm::SHELL_TRANSFER`.
pub(crate) struct ShellTransferDone {
    id: u64,
    done: bool,
    undo: Option<UndoAction>,
    invalidate_undo: bool,
    error: Option<String>,
}

struct Pending {
    clipboard: u32,
    after: AfterTransfer,
    async_drop: Option<u64>,
}

static NEXT_ID: AtomicU64 = AtomicU64::new(1);

thread_local! {
    static PENDING: RefCell<HashMap<u64, Pending>> = RefCell::new(HashMap::new());
}

pub(crate) fn busy() -> bool {
    PENDING.with_borrow(|m| !m.is_empty())
}

pub(crate) fn has_clipboard(seq: u32) -> bool {
    seq != 0 && PENDING.with_borrow(|m| m.values().any(|p| p.clipboard == seq))
}

fn register(clipboard: u32, after: AfterTransfer, async_drop: Option<u64>) -> u64 {
    let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
    PENDING.with_borrow_mut(|m| { m.insert(id, Pending { clipboard, after, async_drop }); });
    id
}

fn unregister(id: u64) -> Option<Pending> {
    PENDING.with_borrow_mut(|m| m.remove(&id))
}

/// Runs a Shell copy/move (`sh::fileop`) on a background STA worker thread.
/// Flat regular-file copy conflicts are prompted first (matching `copy_conflicts`); folder merges,
/// UAC elevation, portable transfers, and multi-GB copies execute off the UI thread.
pub(crate) fn start_fileop(
    h: HWND,
    cut: bool,
    paths: Vec<PathBuf>,
    dir: PathBuf,
    clipboard: u32,
    after: AfterTransfer,
    async_drop: Option<u64>,
) -> bool {
    let clash = dir.starts_with(sh::PORTABLE) || jobs::clashes(&paths, &dir);
    let paths = if !cut && clash && dir.is_absolute() {
        if let Some(taken) = copy_conflicts::local(&paths, &dir) {
            match copy_conflicts::prompt(h, &paths, &dir, &taken) {
                Ok(Some(keep)) if !keep.is_empty() => keep.into_iter().map(|i| paths[i].clone()).collect(),
                Ok(_) => { sh::end_async_drop(async_drop, false); return false; }
                Err(e) => { warn(h, &e); sh::end_async_drop(async_drop, false); return false; }
            }
        } else {
            paths // a mixed tree or unknown metadata: keep Windows' original conflict/recovery UI
        }
    } else {
        paths
    };
    let plan = undo::paste_plan(&paths, &dir, clash);
    let pidls = sh::marshal_portable(&paths, &dir);
    let id = register(clipboard, after, async_drop);
    let hw = h as isize;
    let op = if cut { sh::Op::Move } else { sh::Op::Copy };
    let spawned = std::thread::Builder::new().name("shell-transfer".into()).spawn(move || {
        let done = run_fileop_worker(id, hw, op, cut, &paths, &dir, plan, pidls);
        let _ = wm::SHELL_TRANSFER.post(hw, done);
    });
    if let Err(e) = spawned {
        if let Some(p) = unregister(id) { sh::end_async_drop(p.async_drop, false); }
        warn(h, &e.to_string());
        return false;
    }
    true
}

fn run_fileop_worker(
    id: u64,
    hw: isize,
    op: sh::Op,
    cut: bool,
    paths: &[PathBuf],
    dir: &PathBuf,
    plan: Vec<(PathBuf, PathBuf)>,
    pidls: Vec<(PathBuf, sh::PortablePidl)>,
) -> ShellTransferDone {
    use windows::Win32::System::Ole::{OleInitialize, OleUninitialize};
    if let Err(e) = unsafe { OleInitialize(None) } {
        return ShellTransferDone { id, done: false, undo: None, invalidate_undo: false, error: Some(e.to_string()) };
    }
    let outcome = {
        let _portable = sh::enter_portable(pidls);
        sh::fileop(hw as _, op, paths, dir)
    };
    unsafe { OleUninitialize() };
    let (done, undo, invalidate_undo) = undo::classify_shell_outcome(&outcome, cut, paths.len(), plan);
    ShellTransferDone { id, done, undo, invalidate_undo, error: None }
}

/// Runs `sh::paste_items` (portable MTP items or virtual RDP clipboard files) on a background STA worker.
pub(crate) fn start_paste_items(h: HWND, dir: PathBuf) -> bool {
    let pidls = sh::marshal_portable(&[], &dir);
    let id = register(0, AfterTransfer::Paste, None);
    let hw = h as isize;
    let spawned = std::thread::Builder::new().name("shell-paste-items".into()).spawn(move || {
        use windows::Win32::System::Ole::{OleInitialize, OleUninitialize};
        let done = match unsafe { OleInitialize(None) } {
            Err(e) => ShellTransferDone { id, done: false, undo: None, invalidate_undo: false, error: Some(e.to_string()) },
            Ok(()) => {
                let outcome = {
                    let _portable = sh::enter_portable(pidls);
                    sh::paste_items(hw as _, &dir)
                };
                unsafe { OleUninitialize() };
                match outcome {
                    sh::Outcome::Done => ShellTransferDone { id, done: true, undo: None, invalidate_undo: true, error: None },
                    sh::Outcome::Cancelled => ShellTransferDone { id, done: false, undo: None, invalidate_undo: false, error: None },
                    sh::Outcome::Failed(e) => ShellTransferDone { id, done: false, undo: None, invalidate_undo: false, error: Some(e) },
                }
            }
        };
        let _ = wm::SHELL_TRANSFER.post(hw, done);
    });
    if let Err(e) = spawned {
        let _ = unregister(id);
        warn(h, &e.to_string());
        return false;
    }
    true
}

/// Completes a background Shell transfer on the UI thread (`WM_SHELL_TRANSFER`).
pub(crate) fn finish_shell_transfer(h: HWND, done: ShellTransferDone) {
    let Some(pending) = unregister(done.id) else { return };
    sh::end_async_drop(pending.async_drop, done.done);
    if done.invalidate_undo { record_unsupported(); }
    if let Some(action) = done.undo {
        arrived(&action);
        record(action);
    }
    if super::paste::clear_cut(done.done, pending.clipboard, super::paste::clipboard_sequence()) {
        sh::clip_clear();
    }
    match pending.after {
        AfterTransfer::Paste => show_pasted(h),
        AfterTransfer::Refresh => after_job(h),
        AfterTransfer::Fence(fence_hwnd) => fences::after_transfer(fence_hwnd as HWND),
    }
    if let Some(err) = done.error { warn(h, &err); }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pending_registry_tracks_multiple_concurrent_transfers_and_clipboard_dedup() {
        let a = register(42, AfterTransfer::Paste, None);
        let b = register(0, AfterTransfer::Refresh, None);
        assert!(busy());
        assert!(has_clipboard(42));
        assert!(!has_clipboard(0));
        assert!(!has_clipboard(99));
        assert!(unregister(a).is_some());
        assert!(busy(), "second transfer is still active");
        assert!(!has_clipboard(42));
        assert!(unregister(b).is_some());
        assert!(!busy());
    }

    #[test]
    fn start_fileop_returns_immediately_and_posts_completion_to_owner_window() {
        use std::sync::{Arc, Mutex};
        use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
        use windows_sys::Win32::UI::WindowsAndMessaging::*;

        let base = std::env::temp_dir().join(format!("rx-async-handoff-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let (src_dir, dst_dir) = (base.join("src"), base.join("dst"));
        std::fs::create_dir_all(&src_dir).unwrap();
        std::fs::create_dir_all(&dst_dir).unwrap();
        let src = src_dir.join("note.txt");
        std::fs::write(&src, b"non-blocking shell copy").unwrap();

        let cls = w("RxShellTransferHandoffTest");
        let inst = unsafe { GetModuleHandleW(ptr::null()) };
        unsafe {
            RegisterClassW(&WNDCLASSW {
                lpfnWndProc: Some(DefWindowProcW),
                hInstance: inst,
                lpszClassName: cls.as_ptr(),
                ..std::mem::zeroed()
            });
        }
        let hwnd = unsafe {
            CreateWindowExW(0, cls.as_ptr(), ptr::null(), 0, 0, 0, 0, 0, HWND_MESSAGE, ptr::null_mut(), inst, ptr::null())
        };
        assert!(!hwnd.is_null());

        assert!(start_fileop(hwnd, false, vec![src.clone()], dst_dir.clone(), 0, AfterTransfer::Refresh, None));
        assert!(busy(), "transfer must be tracked as active immediately upon return");

        let received: Arc<Mutex<Option<ShellTransferDone>>> = Arc::new(Mutex::new(None));
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        let mut msg: MSG = unsafe { std::mem::zeroed() };
        while received.lock().unwrap().is_none() && std::time::Instant::now() < deadline {
            while unsafe { PeekMessageW(&mut msg, hwnd, 0, 0, PM_REMOVE) } != 0 {
                if msg.message == wm::WM_SHELL_TRANSFER {
                    *received.lock().unwrap() = Some(unsafe { wm::SHELL_TRANSFER.take(msg.wParam) });
                } else {
                    unsafe { TranslateMessage(&msg); DispatchMessageW(&msg); }
                }
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        let done = received.lock().unwrap().take().expect("WM_SHELL_TRANSFER must arrive");
        assert!(done.done);
        assert!(done.undo.is_some());
        assert!(unregister(done.id).is_some());
        assert!(!busy());
        assert_eq!(std::fs::read(dst_dir.join("note.txt")).unwrap(), b"non-blocking shell copy");
        unsafe { DestroyWindow(hwnd) };
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn worker_fileop_copies_on_background_sta_without_disabling_owner_window() {
        use std::sync::{Arc, atomic::{AtomicBool, Ordering}};
        use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
        use windows_sys::Win32::UI::Input::KeyboardAndMouse::IsWindowEnabled;
        use windows_sys::Win32::UI::WindowsAndMessaging::*;

        let base = std::env::temp_dir().join(format!("rx-bg-fileop-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let (src_dir, dst_dir) = (base.join("src"), base.join("dst"));
        std::fs::create_dir_all(&src_dir).unwrap();
        std::fs::create_dir_all(&dst_dir).unwrap();
        let src = src_dir.join("payload.bin");
        std::fs::write(&src, vec![0x5Au8; 256 * 1024]).unwrap();

        let cls = w("RxBgFileOpTestWnd");
        let inst = unsafe { GetModuleHandleW(ptr::null()) };
        let wc = WNDCLASSW {
            lpfnWndProc: Some(DefWindowProcW),
            hInstance: inst,
            lpszClassName: cls.as_ptr(),
            ..unsafe { std::mem::zeroed() }
        };
        unsafe { RegisterClassW(&wc) };
        let hwnd = unsafe { CreateWindowExW(0, cls.as_ptr(), w("test").as_ptr(), WS_OVERLAPPEDWINDOW, 0, 0, 200, 100, ptr::null_mut(), ptr::null_mut(), inst, ptr::null()) };
        assert!(!hwnd.is_null());

        let started = Arc::new(AtomicBool::new(false));
        let finished = Arc::new(AtomicBool::new(false));
        let hw = hwnd as isize;
        let (s2, f2) = (started.clone(), finished.clone());
        let (src_c, dst_c) = (src.clone(), dst_dir.clone());
        let worker = std::thread::spawn(move || {
            s2.store(true, Ordering::Release);
            let plan = undo::paste_plan(std::slice::from_ref(&src_c), &dst_c, false);
            let done = run_fileop_worker(1, hw, sh::Op::Copy, false, std::slice::from_ref(&src_c), &dst_c, plan, Vec::new());
            f2.store(true, Ordering::Release);
            done
        });

        let mut msg: MSG = unsafe { std::mem::zeroed() };
        let mut saw_disabled = false;
        let mut ticks = 0u32;
        while !finished.load(Ordering::Acquire) {
            if unsafe { IsWindowEnabled(hwnd) } == 0 { saw_disabled = true; }
            while unsafe { PeekMessageW(&mut msg, ptr::null_mut(), 0, 0, PM_REMOVE) } != 0 {
                unsafe { TranslateMessage(&msg); DispatchMessageW(&msg); }
            }
            ticks += 1;
            std::thread::sleep(std::time::Duration::from_millis(2));
        }

        let res = worker.join().unwrap();
        unsafe { DestroyWindow(hwnd) };
        assert!(started.load(Ordering::Acquire));
        assert!(ticks > 0, "UI thread kept pumping while background worker copied");
        assert!(!saw_disabled, "owner window must stay enabled during background shell copy");
        assert!(res.done, "copy completed");
        assert!(res.undo.is_some(), "clean copy produces undo record");
        assert!(!res.invalidate_undo);
        assert_eq!(std::fs::read(dst_dir.join("payload.bin")).unwrap().len(), 256 * 1024);
        let _ = std::fs::remove_dir_all(&base);
    }
}
