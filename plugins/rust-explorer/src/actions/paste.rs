use crate::*;
use super::warn;

struct ShellMove {
    worker: std::thread::JoinHandle<Result<bool, String>>,
    clipboard: u32,
    dest: PathBuf,
    close: bool,
}

thread_local! {
    static MOVING: RefCell<Option<ShellMove>> = const { RefCell::new(None) };
}

pub(crate) const MOVE_TIMER: usize = 12;
pub(crate) const CLOSE_TIMER: usize = 16;
pub(crate) const RESORT_TIMER: usize = 13; // sharing MOVE_TIMER's id made the re-sort unreachable

fn clipboard_sequence() -> u32 {
    unsafe { windows_sys::Win32::System::DataExchange::GetClipboardSequenceNumber() }
}

fn folder_merge(paths: &[PathBuf], dir: &Path) -> bool {
    dir.is_absolute() && paths.iter().all(|p| p.is_absolute() && jobs::same_volume(p, dir))
        && paths.iter().any(|p| p.file_name().is_some_and(|name| dir.join(name).is_dir()))
}

fn start_move(h: HWND, paths: Vec<PathBuf>, dest: PathBuf, clipboard: u32) {
    // Install the completion check before starting. A full message queue cannot lose
    // the result, and the UI owns the handle until the worker has left its apartment.
    if unsafe { SetTimer(h, MOVE_TIMER, 50, None) } == 0 {
        return warn(h, &std::io::Error::last_os_error().to_string());
    }
    let owner = h as isize;
    let to = dest.clone();
    let worker = std::thread::Builder::new().spawn(move || {
        use windows::Win32::System::Ole::{OleInitialize, OleUninitialize};
        unsafe { OleInitialize(None) }.map_err(|e| e.to_string())?;
        let result = sh::fileop(owner as _, sh::Op::Move, &paths, &to);
        unsafe { OleUninitialize() };
        match result {
            sh::Outcome::Done => Ok(true),
            sh::Outcome::Cancelled => Ok(false),
            sh::Outcome::Failed(e) => Err(e),
        }
    });
    match worker {
        Ok(worker) => MOVING.set(Some(ShellMove { worker, clipboard, dest, close: false })),
        Err(e) => {
            unsafe { KillTimer(h, MOVE_TIMER) };
            warn(h, &e.to_string());
        }
    }
}

/// Closing the last window must not tear down a partial move or its dialog owner.
pub(crate) fn defer_move_close() -> bool {
    MOVING.with_borrow_mut(|m| m.as_mut().is_some_and(|job| { job.close = true; true }))
}

fn clear_cut(completed: bool, original: u32, current: u32) -> bool {
    completed && original != 0 && original == current
}

pub(crate) fn finish_move(h: HWND) {
    let Some(job) = MOVING.with_borrow_mut(|m| m.take_if(|job| job.worker.is_finished())) else { return };
    unsafe { KillTimer(h, MOVE_TIMER) };
    match job.worker.join() {
        Ok(Ok(done)) => {
            // A merged tree has no unambiguous inverse. Keep the undo stack on the UI thread.
            if done { record_unsupported(); }
            if clear_cut(done, job.clipboard, clipboard_sequence()) { sh::clip_clear(); }
        }
        Ok(Err(e)) => { record_unsupported(); warn(h, &e); }
        Err(_) => record_unsupported(),
    }
    if job.close { unsafe { PostMessageW(h, WM_CLOSE, 0, 0) }; }
    else if cur_dir() == job.dest { after_job(h); }
}

/// Closing the window while a job runs or pastes wait: it only hides, and closes once they are done. The progress dialog
/// and the queue live on this thread: without its message loop the dialog hangs and the waiting pastes are lost.
pub(crate) fn defer_job_close(h: HWND) -> bool {
    if !at_work() || unsafe { SetTimer(h, CLOSE_TIMER, 500, None) } == 0 { return false; }
    CLOSING.set(Some(0));
    unsafe { ShowWindow(h, SW_HIDE) };
    true
}

fn at_work() -> bool { jobs::busy() || QUEUED.with_borrow(|q| !q.is_empty()) }

/// CLOSE_TIMER: closes the hidden window after two idle ticks in a row, as WM_JOB comes a moment after the job's end, and
/// not under a message box about it.
pub(crate) fn finish_close(h: HWND) {
    let Some(idle) = CLOSING.get() else { return };
    if at_work() || unsafe { IsWindowEnabled(h) } == 0 { return CLOSING.set(Some(0)); }
    if idle == 0 { return CLOSING.set(Some(1)); }
    CLOSING.set(None);
    unsafe { KillTimer(h, CLOSE_TIMER); PostMessageW(h, WM_CLOSE, 0, 0); }
}

/// Another program or start asks this window for a folder: one hidden by `defer_job_close` comes back.
pub(crate) fn keep_open(h: HWND) {
    if CLOSING.take().is_some() { unsafe { KillTimer(h, CLOSE_TIMER); ShowWindow(h, SW_SHOW); } }
}

/// Pastes that arrived while a job was running: one job at a time (see `paste`).
struct Queued { paths: Vec<PathBuf>, dir: PathBuf, cut: Option<u32> }

thread_local! {
    static QUEUED: RefCell<Vec<Queued>> = const { RefCell::new(Vec::new()) };
    static CLOSING: std::cell::Cell<Option<u8>> = const { std::cell::Cell::new(None) }; // hidden until the jobs are done: idle ticks seen
    static CUT_PENDING: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

/// Our own copier can take `paths` into `dir` directly: no name clash other than the items themselves, and writable.
fn direct_copy(paths: &[PathBuf], dir: &PathBuf, cut: bool) -> bool {
    // our copier leaves folder links out (no loops): one copied on its own goes to the shell, which copies what it shows
    if !cut && paths.iter().any(|p| jobs::is_folder_link(p)) { return false; }
    !(cut && paths.iter().all(|p| jobs::same_volume(p, dir))) && jobs::can_fast_copy(paths, dir) && !jobs::clashes(paths, dir) && jobs::writable(dir)
}

/// Pastes what is on the system clipboard (files copied or cut here or in any other file manager).
/// Copies and moves to another drive run in our own copier (jobs.rs: parallel on SSDs, unbuffered for big files); moves on the
/// same drive (rename or merge), shell items, and folders that need elevation go through the shell.
pub(crate) fn paste(h: HWND, dir: &PathBuf) {
    if zipx::split_zip(dir).is_some() { return; } // an archive is read-only here
    let clipboard = clipboard_sequence();
    if MOVING.with_borrow(|m| m.as_ref().is_some_and(|job| job.clipboard == clipboard)) { return; }
    // this cut is already on its way (the clipboard keeps it until it has arrived)
    if clipboard != 0 && CUT_PENDING.get() == clipboard && (jobs::busy() || QUEUED.with_borrow(|q| !q.is_empty())) { return; }
    // shortcut: "cut" on a phone pastes as a copy, the originals stay
    let Some((paths, cut)) = sh::clip_get() else {
        if !sh::has_files() {
            // nothing to paste: nothing happens, as in Explorer
            if crate::clipboard_file::available() { crate::clipboard_file::paste_data(h, dir); }
            return;
        }
        match sh::paste_items(h, dir) {
            sh::Outcome::Done => record_unsupported(), // shell items / virtual files: no paths to undo
            sh::Outcome::Cancelled => {}
            sh::Outcome::Failed(e) => warn(h, &e),
        }
        return;
    };
    // A plain rename finishes faster on the calling thread. Only a taken folder
    // name can turn this local move into a recursive shell merge.
    if cut && folder_merge(&paths, dir) {
        if MOVING.with_borrow(Option::is_none) { start_move(h, paths, dir.clone(), clipboard); }
        return;
    }
    // a name taken by another file in `dir` goes to the shell, which asks what to do with it; our copier would only rename (#433).
    // A copy into the folder the file is already in is not a clash: our copier makes "name (2)" instead of the shell's
    // "source and destination names are the same" box.
    let fast = direct_copy(&paths, dir, cut);
    let seq = cut.then_some(clipboard);
    if fast && !jobs::busy() {
        if jobs::copy(h as isize, paths, dir.clone(), seq) { CUT_PENDING.set(seq.unwrap_or(0)); }
    } else if fast {
        // One job runs at a time: hold this paste until the running one finishes. Falling through to the shell would
        // start a second copy of the same folder onto itself — "the destination folder is the same as the source folder".
        QUEUED.with_borrow_mut(|q| q.push(Queued { paths, dir: dir.clone(), cut: seq }));
        CUT_PENDING.set(seq.unwrap_or(0));
    } else if shell_paste(h, cut, &paths, dir) && clear_cut(cut, clipboard, clipboard_sequence()) {
        sh::clip_clear();
    }
}

/// "Paste shortcut", as in Explorer: a `.lnk` in `dir` for each file or folder on the clipboard ("name - Shortcut",
/// numbered when taken). The clipboard keeps what it holds, also after a cut. Returns the shortcuts made.
pub(crate) fn paste_shortcuts(h: HWND, dir: &PathBuf) -> Vec<PathBuf> {
    if zipx::split_zip(dir).is_some() { return Vec::new(); } // an archive is read-only here
    let Some((paths, _)) = sh::clip_get() else { return Vec::new() };
    make_shortcuts(h, &paths, dir)
}

/// A shortcut in `dir` to each of `paths` ("Paste shortcut", "Create shortcut"). Returns the ones made.
pub(crate) fn make_shortcuts(h: HWND, paths: &[PathBuf], dir: &Path) -> Vec<PathBuf> {
    let mut made = Vec::new();
    for p in paths {
        match sh::create_shortcut(p, dir) {
            Ok(lnk) => made.push(lnk),
            Err(e) => {
                warn(h, &e); // one box, not one per item: the rest would fail the same way (a read-only folder)
                break;
            }
        }
    }
    made
}

/// Whether "Create shortcut" can work on `paths`, shown in `dir`: a drive, This PC and the Recycle Bin have no file to
/// point a `.lnk` at, and This PC is no folder to put one in.
pub(crate) fn can_make_shortcuts(paths: &[PathBuf], dir: &Path) -> bool {
    !this_pc(dir) && !paths.is_empty() && paths.iter().all(|p| p.is_absolute() && p.file_name().is_some() && !is_bin(p))
}

pub(crate) fn create_shortcut_label() -> &'static str {
    t!("Создать ярлык", "Create shortcut", ar: "إنشاء اختصار", ja: "ショートカットの作成", pt: "Criar atalho", zh: "创建快捷方式", cs: "Vytvořit zástupce", es: "Crear acceso directo", de: "Verknüpfung erstellen", fr: "Créer un raccourci", tr: "Kısayol oluştur", tw: "建立捷徑", ko: "바로 가기 만들기", uk: "Створити ярлик", it: "Crea collegamento")
}

pub(crate) fn send_to_desktop_label() -> &'static str {
    t!("Отправить на рабочий стол (ярлык)", "Send to desktop (create shortcut)", ar: "إرسال إلى سطح المكتب (إنشاء اختصار)", ja: "デスクトップへ送る (ショートカットの作成)", pt: "Enviar para a área de trabalho (criar atalho)", zh: "发送到桌面快捷方式", cs: "Odeslat na plochu (vytvořit zástupce)", es: "Enviar al escritorio (crear acceso directo)", de: "An Desktop senden (Verknüpfung erstellen)", fr: "Envoyer sur le Bureau (créer un raccourci)", tr: "Masaüstüne gönder (kısayol oluştur)", tw: "傳送到桌面 (建立捷徑)", ko: "바탕 화면으로 보내기(바로 가기 만들기)", uk: "Надіслати на робочий стіл (створити ярлик)", it: "Invia al desktop (crea collegamento)")
}

pub(crate) fn paste_shortcut_label() -> &'static str {
    t!("Вставить ярлык", "Paste shortcut", ar: "لصق الاختصار", ja: "ショートカットの貼り付け", pt: "Colar atalho", zh: "粘贴快捷方式", cs: "Vložit zástupce", es: "Pegar acceso directo", de: "Verknüpfung einfügen", fr: "Coller le raccourci", tr: "Kısayol yapıştır", tw: "貼上捷徑", ko: "바로 가기 붙여넣기", uk: "Вставити ярлик", it: "Incolla collegamento")
}

/// A job moved everything that was cut: the clipboard is emptied, unless something else was copied meanwhile.
pub(crate) fn cut_arrived(clipboard: u32) {
    if clear_cut(true, clipboard, clipboard_sequence()) { sh::clip_clear(); }
}

/// Starts pastes held while another job was running (see `paste`); called when a job finishes.
pub(crate) fn drain_queued(h: HWND) {
    if jobs::busy() { return; }
    while let Some(Queued { paths, dir, cut }) = QUEUED.with_borrow_mut(|q| (!q.is_empty()).then(|| q.remove(0))) {
        // The disk may have changed while it waited (a name appeared, a source went away): judge it again as a fresh paste.
        if direct_copy(&paths, &dir, cut.is_some()) {
            if jobs::copy(h as isize, paths, dir, cut) { return; }
        } else {
            if shell_paste(h, cut.is_some(), &paths, &dir) {
                if let Some(seq) = cut { cut_arrived(seq); }
            }
            if jobs::busy() { return; }
        }
    }
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn taken_folder_name_routes_a_local_move_to_the_worker() {
        let dest = Path::new(env!("CARGO_MANIFEST_DIR"));
        let mut from = vec![dest.join(r"level\Cargo.toml")]; // existing file, no folder merge
        assert!(!folder_merge(&from, dest));
        from.push(dest.join(r"level\src")); // the destination already has a src folder
        assert!(folder_merge(&from, dest));
        assert!(!folder_merge(&from, Path::new(r"Portable devices\phone")));
        assert!(!folder_merge(&[], dest));
        from.push(PathBuf::from(r"\\server\share\other"));
        assert!(!folder_merge(&from, dest));
    }

    #[test]
    fn a_folder_link_is_not_left_to_our_copier() {
        use std::os::windows::process::CommandExt;
        let d = std::env::temp_dir().join(format!("rx-linkcopy-{}", std::process::id()));
        let (real, link, to) = (d.join("real"), d.join("link"), d.join("to"));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&real).unwrap();
        fs::create_dir_all(&to).unwrap();
        let ok = std::process::Command::new("cmd").creation_flags(0x0800_0000).args(["/c", "mklink", "/J"]).arg(&link).arg(&real).output().unwrap().status.success();
        assert!(ok, "mklink /J");
        assert!(direct_copy(std::slice::from_ref(&real), &to, false));
        assert!(!direct_copy(&[real, link.clone()], &to, false));
        let _ = fs::remove_dir(&link);
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn shortcuts_are_offered_for_files_and_folders_only() {
        let dir = Path::new(r"C:\work");
        let (file, folder) = (dir.join("a.txt"), dir.join("sub"));
        assert!(can_make_shortcuts(&[file.clone(), folder], dir));
        assert!(!can_make_shortcuts(&[], dir));
        assert!(!can_make_shortcuts(&[PathBuf::from(r"D:\")], dir), "a drive has no name to give the shortcut");
        assert!(!can_make_shortcuts(&[file.clone(), PathBuf::from(BIN)], dir));
        assert!(!can_make_shortcuts(&[file], Path::new(THIS_PC)));
    }

    #[test]
    fn cancelled_or_superseded_cut_stays_on_clipboard() {
        assert!(clear_cut(true, 10, 10));
        assert!(!clear_cut(false, 10, 10));
        assert!(!clear_cut(true, 10, 11));
        assert!(!clear_cut(true, 0, 0));
    }
}
