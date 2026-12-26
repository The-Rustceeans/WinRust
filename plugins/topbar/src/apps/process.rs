use super::*;

/// Icon of a running window for its bar button: its exe's icon at the exact size (cached), else what the window reports.
/// Whether "End process" may sweep same-image instances and descendant processes for a root process.
/// Shell (`GetShellWindow()`), File Explorer, and Rust Explorer launch unrelated user apps, so only
/// the window's own process should be ended for them.
pub(super) fn may_sweep_descendants(image: &str, is_shell: bool) -> bool {
    !is_shell && !image.ends_with(r"\explorer.exe") && !image.ends_with(r"\rust-explorer.exe")
}

/// Every process of the app these windows belong to, the windows' own first. "End process" ended only the process
/// that owns the window, and much of an app is often elsewhere: a Store app's window belongs to ApplicationFrameHost
/// (ending that left the app running and took the frames of every other Store app), a browser or an Electron app
/// keeps helpers and a tray process going, and some start again from a helper that was left.
/// So: the app behind a Store frame instead of the frame host; everything those processes started; and every other
/// process of the same program file in this session. Programs that belong to Windows get no same-image sweep, and
/// the shell (`GetShellWindow()` / `explorer.exe`) and `rust-explorer.exe` get neither same-image nor descendant sweeps.
///
/// Returns per-root descendant-sweep flags (length = number of window-owning roots) and the process list.
unsafe fn app_processes(wins: &[HWND]) -> (Vec<bool>, Vec<u32>) {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn ProcessIdToSessionId(pid: u32, session: *mut u32) -> i32;
    }
    use windows_sys::Win32::System::Threading::{GetCurrentProcessId, GetProcessTimes};
    // when a process began (0: not to be asked)
    let born = |pid: u32| -> u64 {
        let p = OpenProcess(0x1000, 0, pid);
        if p.is_null() {
            return 0;
        }
        let mut t: [FILETIME; 4] = zeroed();
        let ok = GetProcessTimes(p, &mut t[0], &mut t[1], &mut t[2], &mut t[3]);
        CloseHandle(p);
        if ok == 0 { 0 } else { (t[0].dwHighDateTime as u64) << 32 | t[0].dwLowDateTime as u64 }
    };
    use windows_sys::Win32::System::Diagnostics::ToolHelp::*;
    let image = |pid: u32| -> String {
        let p = OpenProcess(0x1000, 0, pid); // PROCESS_QUERY_LIMITED_INFORMATION
        if p.is_null() {
            return String::new();
        }
        let (mut b, mut n) = ([0u16; 520], 520u32);
        let ok = QueryFullProcessImageNameW(p, 0, b.as_mut_ptr(), &mut n);
        CloseHandle(p);
        if ok == 0 { String::new() } else { String::from_utf16_lossy(&b[..n as usize]).to_lowercase() }
    };
    let mut roots: Vec<u32> = vec![];
    for &w in wins {
        let mut pid = 0u32;
        GetWindowThreadProcessId(w, &mut pid);
        if image(pid).ends_with(r"\applicationframehost.exe") {
            // the app is the process of the CoreWindow inside the frame
            let core = FindWindowExW(w, null_mut(), wide("Windows.UI.Core.CoreWindow").as_ptr(), null());
            let mut app = 0u32;
            if !core.is_null() {
                GetWindowThreadProcessId(core, &mut app);
            }
            if app == 0 || app == pid {
                continue; // an empty frame: nothing of the app to end, and the host is not ours to end
            }
            pid = app;
        }
        if pid != 0 && pid != GetCurrentProcessId() && !roots.contains(&pid) {
            roots.push(pid);
        }
    }
    // every process: (id, parent id)
    let mut all: Vec<(u32, u32)> = vec![];
    let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
    let mut e: PROCESSENTRY32W = zeroed();
    e.dwSize = size_of::<PROCESSENTRY32W>() as u32;
    let mut ok = Process32FirstW(snap, &mut e) != 0;
    while ok {
        all.push((e.th32ProcessID, e.th32ParentProcessID));
        ok = Process32NextW(snap, &mut e) != 0;
    }
    CloseHandle(snap);
    let mut shell_pid = 0u32;
    let shell_hwnd = GetShellWindow();
    if !shell_hwnd.is_null() {
        GetWindowThreadProcessId(shell_hwnd, &mut shell_pid);
    }
    let root_images: Vec<String> = roots.iter().map(|&p| image(p)).collect();
    let root_sweep: Vec<bool> = roots
        .iter()
        .zip(&root_images)
        .map(|(&p, img)| may_sweep_descendants(img, shell_pid != 0 && p == shell_pid))
        .collect();
    let mut out = roots.clone();
    // Only sweep same-image and descendant processes for roots allowed to sweep (never the shell or file managers).
    const HOSTS: [&str; 16] = ["python.exe", "pythonw.exe", "java.exe", "javaw.exe", "node.exe", "electron.exe", "dotnet.exe", "powershell.exe", "pwsh.exe", "cmd.exe", "conhost.exe", "wscript.exe", "cscript.exe", "mshta.exe", "rundll32.exe", "msiexec.exe"];
    let windir = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into()).to_lowercase() + r"\";
    let files: Vec<String> = root_images
        .iter()
        .zip(&root_sweep)
        .filter(|(f, allow)| **allow && !f.is_empty() && !f.starts_with(&windir) && !HOSTS.iter().any(|h| f.ends_with(&format!(r"\{h}"))))
        .map(|(f, _)| f.clone())
        .collect();
    let mut sweep_queue: Vec<u32> = roots
        .iter()
        .zip(&root_sweep)
        .filter(|(_, allow)| **allow)
        .map(|(&p, _)| p)
        .collect();
    let (mut mine, mut theirs) = (0u32, 0u32);
    ProcessIdToSessionId(GetCurrentProcessId(), &mut mine);
    if !files.is_empty() {
        for &(pid, _) in &all {
            if pid > 4 && pid != GetCurrentProcessId() && !out.contains(&pid) && ProcessIdToSessionId(pid, &mut theirs) != 0 && theirs == mine && files.contains(&image(pid)) {
                out.push(pid);
                sweep_queue.push(pid);
            }
        }
    }
    // what sweepable processes started, and what those started. A parent id may be the number of a process long gone that one of
    // ours now has: a child is one that began after its parent. Never this bar.
    let mut i = 0;
    while i < sweep_queue.len() {
        let parent = sweep_queue[i];
        let since = born(parent);
        for &(pid, pp) in &all {
            if pp == parent && pid > 4 && pid != GetCurrentProcessId() && !out.contains(&pid) && since != 0 && born(pid) >= since {
                out.push(pid);
                sweep_queue.push(pid);
            }
        }
        i += 1;
    }
    (root_sweep, out)
}

unsafe fn confirm_end(n: usize) -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{IDYES, MB_DEFBUTTON2, MB_ICONWARNING, MB_SETFOREGROUND, MB_TOPMOST, MB_YESNO, MessageBoxW};
    let text = tf!("Завершить все процессы приложения и всё, что они запустили ({})? Несохранённые данные пропадут.", "End all processes of this app and everything they started ({})? Unsaved data will be lost.", ar: "هل تريد إنهاء جميع عمليات هذا التطبيق وكل ما شغّلته ({})؟ ستُفقد البيانات غير المحفوظة.", ja: "このアプリと、そこから起動されたすべてのプロセス ({}) を終了しますか? 保存していないデータは失われます。", pt: "Finalizar todos os processos deste app e tudo o que eles iniciaram ({})? Dados não salvos serão perdidos.", zh: "结束此应用及其启动的所有进程（{}）？未保存的数据将丢失。", es: "¿Finalizar todos los procesos de esta app y todo lo que iniciaron ({})? Se perderán los datos sin guardar.", de: "Alle Prozesse dieser App und alles, was sie gestartet haben ({}), beenden? Nicht gespeicherte Daten gehen verloren.", fr: "Terminer tous les processus de cette application et tout ce qu’ils ont lancé ({}) ? Les données non enregistrées seront perdues.", tr: "Bu uygulamanın tüm işlemleri ve başlattıkları her şey ({}) sonlandırılsın mı? Kaydedilmemiş veriler kaybolur.", tw: "結束此應用程式及其啟動的所有處理程序（{}）？未儲存的資料將遺失。", uk: "Завершити всі процеси програми та все, що вони запустили ({})? Незбережені дані буде втрачено.", it: "Terminare tutti i processi di questa app e tutto ciò che hanno avviato ({})? I dati non salvati andranno persi.", n);
    MessageBoxW(null_mut(), wide(&text).as_ptr(), wide("WinRust").as_ptr(), MB_YESNO | MB_DEFBUTTON2 | MB_ICONWARNING | MB_TOPMOST | MB_SETFOREGROUND) == IDYES
}

/// Keep the process scan, confirmation and elevation off the menu thread. Only one confirmation at a time.
pub(crate) unsafe fn end_app_later(wins: &[HWND]) {
    static BUSY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    let owner = |w| {
        let mut pid = 0;
        GetWindowThreadProcessId(w, &mut pid);
        pid
    };
    let windows: Vec<_> = wins.iter().map(|&w| (w as usize, owner(w))).collect();
    crate::shared::spawn_one(&BUSY, move || {
        // A window handle may have been reused since the click.
        let wins: Vec<_> = windows.into_iter().filter_map(|(h, pid)| {
            let w = h as HWND;
            (pid != 0 && owner(w) == pid).then_some(w)
        }).collect();
        if !wins.is_empty() { end_app(&wins, false); }
    });
}

/// "End process": ends every process of the app (see app_processes). `dry`: only says which, in the trace.
pub(crate) unsafe fn end_app(wins: &[HWND], dry: bool) {
    use windows_sys::Win32::Foundation::{ERROR_ACCESS_DENIED, GetLastError};
    let (root_sweep, pids) = app_processes(wins);
    let own = root_sweep.len();
    liquid::note(&format!("end app: {own} own the windows, all: {pids:?}"));
    // more than the window's own processes (helpers, everything they started): say how many and ask first
    if dry || (pids.len() > own && !confirm_end(pids.len())) {
        return;
    }
    for (i, pid) in pids.into_iter().enumerate() {
        let p = OpenProcess(1, 0, pid); // PROCESS_TERMINATE; works on elevated apps when the bar itself runs elevated
        // Windows asks for rights only for the processes that own the windows (one prompt an app, as before). The
        // rest of the app is ended where that is allowed: a helper that is gone already, or one this bar may not
        // end, is passed over without a prompt each.
        if (p.is_null() || TerminateProcess(p, 1) == 0) && GetLastError() == ERROR_ACCESS_DENIED && i < own {
            let args = if root_sweep[i] { format!("/F /T /PID {pid}") } else { format!("/F /PID {pid}") };
            ShellExecuteW(null_mut(), wide("runas").as_ptr(), wide("taskkill.exe").as_ptr(), wide(&args).as_ptr(), null(), SW_HIDE);
        }
        if !p.is_null() {
            CloseHandle(p);
        }
    }
}
