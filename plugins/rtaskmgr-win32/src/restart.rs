//! "Restart" for Windows Explorer (#2002): ends the shell's explorer.exe and starts it again with the user's normal token.
//! Offered only while Explorer is the shell and is meant to stay it: with rs-shell in its place an Explorer that runs now is
//! only lent to Settings, and next to the rust-explorer desktop a new Explorer would stay a plain folder host.
use crate::{model::Row, sys};
use std::{
    sync::{Mutex, atomic::{AtomicBool, Ordering::Relaxed}},
    thread::{sleep, spawn},
    time::Duration,
};
use winapi::um::{processthreadsapi::ProcessIdToSessionId, winuser::{FindWindowW, GetShellWindow, GetWindowThreadProcessId}};
use winrust_common::{proc, settings};

static BUSY: AtomicBool = AtomicBool::new(false);
static FAILED: Mutex<Vec<String>> = Mutex::new(vec![]);

pub fn label() -> &'static str {
    t!("Перезапустить", "Restart", ar: "إعادة التشغيل", ja: "再起動", pt: "Reiniciar", zh: "重新启动", es: "Reiniciar", de: "Neu starten", fr: "Redémarrer", tr: "Yeniden başlat", tw: "重新啟動", ko: "다시 시작", uk: "Перезапустити", pl: "Uruchom ponownie")
}

/// What went wrong since the last call; the window's tick shows it.
pub fn take_failed() -> Vec<String> {
    std::mem::take(&mut *FAILED.lock().unwrap())
}

/// The process that owns this session's shell window.
fn shell_pid() -> Option<u32> {
    let mut pid = 0;
    unsafe { GetWindowThreadProcessId(GetShellWindow(), &mut pid) };
    (pid != 0).then_some(pid)
}

fn rust_desktop_up() -> bool {
    let w = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
    unsafe { !FindWindowW(w("Progman").as_ptr(), w("rs-desktop").as_ptr()).is_null() }
}

fn is_explorer(exe: Option<&str>) -> bool {
    exe.is_some_and(|p| p.to_lowercase().ends_with("\\explorer.exe"))
}

/// Whether this row (one process, or a group on the Processes page) gets "Restart".
pub fn offered(row: &Row) -> bool {
    is_explorer(row.icon_path.as_deref())
        // while it runs the button stays "Restart": a second click must not land on "End task"
        && (BUSY.load(Relaxed) || shell_pid().is_some_and(|p| row.pids.contains(&p)) && settings::explorer_comes() && !rust_desktop_up())
}

/// Restarts the shell of this row in the background. False: nothing to do (already running, or the shell has just gone).
pub fn start(row: &Row) -> bool {
    let Some(pid) = shell_pid().filter(|p| row.pids.contains(p)) else { return false };
    if BUSY.swap(true, Relaxed) {
        return false;
    }
    spawn(move || {
        if let Err(e) = restart(pid) {
            FAILED.lock().unwrap().push(e);
        }
        BUSY.store(false, Relaxed);
    });
    true
}

fn restart(pid: u32) -> Result<(), String> {
    let before = shells();
    sys::end_and_wait(pid, 10_000).map_err(|e| tf!("Не удалось завершить Проводник: ошибка Win32 {e}", "Could not end Explorer: Win32 error {e}", ar: "تعذر إنهاء Explorer: خطأ Win32 {e}", ja: "エクスプローラーを終了できませんでした: Win32 エラー {e}", pt: "Não foi possível finalizar o Explorer: erro Win32 {e}", zh: "无法结束资源管理器：Win32 错误 {e}", es: "No se pudo finalizar el Explorador: error de Win32 {e}", de: "Explorer konnte nicht beendet werden: Win32-Fehler {e}", fr: "Impossible de terminer l’Explorateur : erreur Win32 {e}", tr: "Gezgin sonlandırılamadı: Win32 hatası {e}", tw: "無法結束檔案總管：Win32 錯誤 {e}", ko: "탐색기를 종료할 수 없습니다: Win32 오류 {e}", uk: "Не вдалося завершити Провідник: помилка Win32 {e}", pl: "Nie udało się zakończyć Eksploratora: błąd Win32 {e}"))?;
    // Winlogon (AutoRestartShell) or rs-shell may bring it back first, and a second explorer.exe would only open a folder window
    if !wait(20, || came_back(&before, &shells())) {
        settings::mark_autostart_done(); // or the new shell runs the startup programs again
        let _ = proc::start_shell_explorer(); // a failure shows below: no shell comes up
    }
    if wait(150, settings::explorer_shell) {
        return Ok(());
    }
    Err(t!("Проводник не запустился снова: введите explorer в «Запустить новую задачу»", "Explorer did not come back: enter explorer in 'Run new task'", ar: "لم يعد Explorer: أدخل explorer في «تشغيل مهمة جديدة»", ja: "エクスプローラーが再起動しませんでした。「新しいタスクの実行」に explorer と入力してください", pt: "O Explorer não voltou: digite explorer em 'Executar nova tarefa'", zh: "资源管理器未重新启动：请在「运行新任务」中输入 explorer", es: "El Explorador no volvió a iniciarse: escriba explorer en «Ejecutar nueva tarea»", de: "Explorer wurde nicht wieder gestartet: explorer unter „Neuen Task ausführen“ eingeben", fr: "L’Explorateur n’a pas redémarré : saisissez explorer dans « Exécuter une nouvelle tâche »", tr: "Gezgin yeniden başlamadı: 'Yeni görev çalıştır' alanına explorer yazın", tw: "檔案總管未重新啟動：請在「執行新工作」中輸入 explorer", ko: "탐색기가 다시 시작되지 않았습니다. '새 작업 실행'에 explorer를 입력하세요", uk: "Провідник не запустився знову: введіть explorer у «Запустити нове завдання»", pl: "Eksplorator nie uruchomił się ponownie: wpisz explorer w „Uruchom nowe zadanie”").into())
}

/// The shell Explorers of this session (an elevated task manager sees those of other users too).
fn shells() -> Vec<u32> {
    let session = |pid: u32| {
        let mut s = 0;
        (unsafe { ProcessIdToSessionId(pid, &mut s) } != 0).then_some(s)
    };
    let mine = session(std::process::id());
    proc::shell_explorers().into_iter().filter(|&p| session(p) == mine).collect()
}

/// A shell Explorer that was not there before. An old one that is left (a folder window in its own process) is no new shell.
fn came_back(before: &[u32], now: &[u32]) -> bool {
    now.iter().any(|p| !before.contains(p))
}

/// Asks up to `n` times, every 100 ms.
fn wait(n: u32, done: impl Fn() -> bool) -> bool {
    (0..n).any(|_| {
        let ok = done();
        if !ok {
            sleep(Duration::from_millis(100));
        }
        ok
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_new_explorer_counts_as_back() {
        assert!(!came_back(&[10, 20], &[]));
        assert!(!came_back(&[10, 20], &[20])); // a folder window started as a bare explorer.exe outlives the shell
        assert!(came_back(&[10, 20], &[20, 30]));
    }

    #[test]
    fn rust_explorer_and_user_groups_are_not_explorer() {
        assert!(is_explorer(Some(r"C:\Windows\Explorer.EXE")));
        assert!(!is_explorer(Some(r"C:\Program Files\rust-explorer\rust-explorer.exe")));
        assert!(!is_explorer(None)); // the row of a user on the Users page
        assert!(!offered(&Row { icon_path: Some(r"C:\Windows\notepad.exe".into()), pids: shell_pid().into_iter().collect(), ..Default::default() }));
    }

    #[test]
    fn waiting_ends_when_done_or_out_of_tries() {
        let n = std::cell::Cell::new(0);
        assert!(wait(5, || { n.set(n.get() + 1); n.get() == 2 }));
        assert_eq!(n.get(), 2);
        assert!(!wait(1, || false));
    }
}
