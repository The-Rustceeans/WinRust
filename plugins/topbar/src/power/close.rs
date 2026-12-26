use super::*;
const EXPLORER_WAIT_TICKS: usize = 100;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct SavedProc {
    pub(super) exe: PathBuf,
    pub(super) arg: &'static str,
}

#[derive(Debug, PartialEq, Eq)]
pub(super) enum CloseOutcome {
    Closed,
    RolledBack,
}

pub(super) trait CloseEnv {
    fn explorer_ready(&mut self) -> bool;
    fn stop_overlay(&mut self) -> Vec<SavedProc>;
    fn release_host(&mut self);
    fn stop_desktop(&mut self) -> Vec<SavedProc>;
    fn start_explorer(&mut self) -> bool;
    fn sleep_tick(&mut self);
    fn cleanup_failed_explorer(&mut self);
    fn respawn(&mut self, procs: &[SavedProc]);
    fn restore_host(&mut self);
    fn close_window(&mut self);
}

pub(super) fn close_bar_with(env: &mut impl CloseEnv, wait_ticks: usize) -> CloseOutcome {
    if env.explorer_ready() {
        let _ = env.stop_overlay();
        env.close_window();
        return CloseOutcome::Closed;
    }
    let overlay = env.stop_overlay();
    env.release_host();
    let desktop = env.stop_desktop();
    let mut ready = false;
    if env.start_explorer() {
        let mut hits = 0usize;
        for i in 0..wait_ticks {
            if env.explorer_ready() {
                hits += 1;
                if hits >= 2 || i + 1 == wait_ticks {
                    ready = true;
                    break;
                }
            } else {
                hits = 0;
            }
            if i + 1 < wait_ticks {
                env.sleep_tick();
            }
        }
    }
    if ready {
        env.close_window();
        CloseOutcome::Closed
    } else {
        env.cleanup_failed_explorer();
        env.respawn(&desktop);
        env.respawn(&overlay);
        env.restore_host();
        CloseOutcome::RolledBack
    }
}

fn wait_exit(pids: &[u32], max: std::time::Duration) {
    use windows_sys::Win32::System::Threading::{PROCESS_SYNCHRONIZE, WaitForSingleObject};
    let start = std::time::Instant::now();
    for &pid in pids {
        let left = max.saturating_sub(start.elapsed());
        if left.is_zero() {
            break;
        }
        unsafe {
            let h = OpenProcess(PROCESS_SYNCHRONIZE, 0, pid);
            if !h.is_null() {
                WaitForSingleObject(h, left.as_millis() as u32);
                CloseHandle(h);
            }
        }
    }
}

fn stop_with_arg(exe: &str, arg: &'static str) -> Vec<SavedProc> {
    use winrust_common::proc;
    let pids: Vec<u32> = proc::pids(exe).into_iter().filter(|&p| proc::cmdline(p).is_some_and(|c| c.contains(arg))).collect();
    let mut saved: Vec<SavedProc> = Vec::new();
    for &p in &pids {
        if let Some(path) = proc::exe_path(p).map(PathBuf::from) {
            if !saved.iter().any(|s| s.exe.to_string_lossy().eq_ignore_ascii_case(&path.to_string_lossy())) {
                saved.push(SavedProc { exe: path, arg });
            }
        }
        proc::kill(p);
    }
    wait_exit(&pids, std::time::Duration::from_secs(3));
    saved
}

struct RealCloseEnv {
    bar: HWND,
}

impl CloseEnv for RealCloseEnv {
    fn explorer_ready(&mut self) -> bool {
        winrust_common::settings::explorer_ready()
    }
    fn stop_overlay(&mut self) -> Vec<SavedProc> {
        stop_with_arg("rs-shell.exe", "--overlay")
    }
    fn release_host(&mut self) {
        unsafe { SendMessageW(self.bar, CLOSE_HOST, 0, 0); }
    }
    fn stop_desktop(&mut self) -> Vec<SavedProc> {
        stop_with_arg("rust-explorer.exe", "--desktop")
    }
    fn start_explorer(&mut self) -> bool {
        use winrust_common::{proc, settings};
        let mut stale = proc::pids("ShellAppRuntime.exe");
        stale.extend(proc::shell_explorers());
        stale.iter().copied().for_each(proc::kill);
        wait_exit(&stale, std::time::Duration::from_secs(3));
        settings::mark_autostart_done();
        proc::start_shell_explorer().is_ok()
    }
    fn sleep_tick(&mut self) {
        thread::sleep(std::time::Duration::from_millis(100));
    }
    fn cleanup_failed_explorer(&mut self) {
        use winrust_common::proc;
        let stale = proc::shell_explorers();
        stale.iter().copied().for_each(proc::kill);
        wait_exit(&stale, std::time::Duration::from_secs(2));
    }
    fn respawn(&mut self, procs: &[SavedProc]) {
        for p in procs {
            let _ = winrust_common::launch::executable_args(&p.exe, &[p.arg]);
        }
    }
    fn restore_host(&mut self) {
        CLOSING.store(false, std::sync::atomic::Ordering::Release);
        unsafe { SendMessageW(self.bar, CLOSE_HOST, 1, 0); }
    }
    fn close_window(&mut self) {
        unsafe { PostMessageW(self.bar, WM_CLOSE, 0, 0); }
    }
}

/// "Close the bar" (#302): releases our tray host and desktop so Explorer can take over the shell,
/// verifies Explorer is actually ready, and rolls back to WinRust if starting Explorer fails or times out.
pub(crate) fn close_bar() {
    if CLOSING.swap(true, std::sync::atomic::Ordering::AcqRel) {
        return;
    }
    let bar = BAR.load(Relaxed);
    // Only an explicit Yes may hand the shell back. No is the default even
    // when the user confirms a menu selection with a repeated Enter key.
    let prompt = t!("Закрыть панель WinRust и вернуть панель задач Windows?", "Close the WinRust bar and restore the Windows taskbar?", ar: "هل تريد إغلاق شريط WinRust واستعادة شريط مهام Windows؟", ja: "WinRust バーを閉じて Windows のタスクバーに戻しますか？", pt: "Fechar a barra do WinRust e restaurar a barra de tarefas do Windows?", zh: "关闭 WinRust 栏并恢复 Windows 任务栏吗？", es: "¿Cerrar la barra de WinRust y restaurar la barra de tareas de Windows?", de: "WinRust-Leiste schließen und die Windows-Taskleiste wiederherstellen?", fr: "Fermer la barre WinRust et rétablir la barre des tâches Windows ?", tr: "WinRust çubuğu kapatılsın ve Windows görev çubuğu geri yüklensin mi?", tw: "關閉 WinRust 列並還原 Windows 工作列嗎？", uk: "Закрити панель WinRust і повернути панель завдань Windows?", it: "Chiudere la barra di WinRust e ripristinare la barra delle applicazioni di Windows?");
    let answer = unsafe {
        MessageBoxW(bar as HWND, wide(prompt).as_ptr(), wide("WinRust").as_ptr(),
            MB_YESNO | MB_ICONWARNING | MB_DEFBUTTON2 | MB_SETFOREGROUND)
    };
    if answer != IDYES || crate::fly::PREVIEW.load(Relaxed) {
        CLOSING.store(false, std::sync::atomic::Ordering::Release);
        return;
    }
    let started = crate::shared::spawn(move || {
        let mut env = RealCloseEnv { bar: bar as HWND };
        let _ = close_bar_with(&mut env, EXPLORER_WAIT_TICKS);
    });
    if !started {
        CLOSING.store(false, std::sync::atomic::Ordering::Release);
    }
}
