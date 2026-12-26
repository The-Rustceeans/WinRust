//! Тонкие обёртки над Win32: службы, приоритет/ядра/suspend, запуск от администратора, системный диспетчер задач.
use std::{mem::size_of, ptr::null_mut};
use winapi::shared::windef::HWND;
use winapi::um::{
    errhandlingapi::GetLastError,
    winnt::SERVICE_WIN32,
    winsvc::*,
};

mod bounds;
mod desktops;
mod diag;
mod launch;
mod process;
mod usage;

pub use bounds::{bounds, place};
pub use diag::{Spi, cpu_times_each, core_load, dpc_share, fold_cpu_times, hung_windows, totals, window_titles};
pub use launch::{is_admin, properties, relaunch_as_admin, run_elevated_task, run_task, run_unelevated, start_real_taskmgr, taskmgr_args};
pub use process::{PRIORITIES, end, end_and_wait, ensure_priority, kill, half_the_cores, priority_class, priority_name, process_user, set_affinity, set_efficiency, set_priority, suspend};
pub use usage::{Usage, process_usage, started};

pub(super) fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

unsafe fn from_wide(p: *const u16) -> String {
    if p.is_null() {
        return String::new();
    }
    let mut n = 0;
    unsafe {
        while *p.add(n) != 0 {
            n += 1;
        }
        String::from_utf16_lossy(std::slice::from_raw_parts(p, n))
    }
}

// ---------- службы ----------
pub struct Svc {
    pub name: String,
    pub display: String,
    pub pid: u32,
    pub running: bool,
}

pub fn services() -> Vec<Svc> {
    let mut out = vec![];
    unsafe {
        let scm = OpenSCManagerW(std::ptr::null(), std::ptr::null(), SC_MANAGER_ENUMERATE_SERVICE);
        if scm.is_null() {
            return out;
        }
        let (mut need, mut cnt, mut resume) = (0u32, 0u32, 0u32);
        let enumerate = |buf: *mut u8, len: u32, need: &mut u32, cnt: &mut u32, resume: &mut u32| {
            EnumServicesStatusExW(
                scm, SC_ENUM_PROCESS_INFO, SERVICE_WIN32, SERVICE_STATE_ALL, buf, len, need, cnt, resume, std::ptr::null(),
            )
        };
        enumerate(null_mut(), 0, &mut need, &mut cnt, &mut resume); // узнаём нужный размер
        let mut buf = vec![0u64; need as usize / 8 + 1024]; // u64 — для выравнивания структур
        resume = 0;
        if enumerate(buf.as_mut_ptr() as *mut u8, (buf.len() * 8) as u32, &mut need, &mut cnt, &mut resume) != 0 {
            let arr = buf.as_ptr() as *const ENUM_SERVICE_STATUS_PROCESSW;
            for i in 0..cnt as usize {
                let e = &*arr.add(i);
                out.push(Svc {
                    name: from_wide(e.lpServiceName),
                    display: from_wide(e.lpDisplayName),
                    pid: e.ServiceStatusProcess.dwProcessId,
                    running: e.ServiceStatusProcess.dwCurrentState == SERVICE_RUNNING,
                });
            }
        }
        CloseServiceHandle(scm);
    }
    out
}

/// Запуск/остановка службы. Err — код ошибки Win32 (5 = нет прав).
pub fn service_ctl(name: &str, start: bool) -> Result<(), u32> {
    unsafe {
        let scm = OpenSCManagerW(std::ptr::null(), std::ptr::null(), SC_MANAGER_CONNECT);
        if scm.is_null() {
            return Err(GetLastError());
        }
        let n = wide(name);
        let svc = OpenServiceW(scm, n.as_ptr(), if start { SERVICE_START } else { SERVICE_STOP });
        let res = if svc.is_null() {
            Err(GetLastError())
        } else {
            let ok = if start {
                StartServiceW(svc, 0, null_mut())
            } else {
                let mut st: SERVICE_STATUS = std::mem::zeroed();
                ControlService(svc, SERVICE_CONTROL_STOP, &mut st)
            };
            let r = if ok != 0 { Ok(()) } else { Err(GetLastError()) };
            CloseServiceHandle(svc);
            r
        };
        CloseServiceHandle(scm);
        res
    }
}


/// Включена ли тёмная тема приложений в Windows.
pub fn system_dark() -> bool {
    let (key, val) = (wide(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize"), wide("AppsUseLightTheme"));
    let (mut data, mut size) = (1u32, 4u32);
    let rc = unsafe {
        winapi::um::winreg::RegGetValueW(
            winapi::um::winreg::HKEY_CURRENT_USER,
            key.as_ptr(),
            val.as_ptr(),
            0x10, // RRF_RT_REG_DWORD
            null_mut(),
            &mut data as *mut u32 as *mut _,
            &mut size,
        )
    };
    rc == 0 && data == 0
}

#[link(name = "dwmapi")]
unsafe extern "system" {
    fn DwmSetWindowAttribute(h: winapi::shared::windef::HWND, attr: u32, v: *const std::ffi::c_void, size: u32) -> i32;
}


/// Cuts the sides off an edit box that sits in a frame of ours. nwg asks for a border, which the box draws itself, whatever
/// its style says later, and nwg paints over its top and bottom only: two dark lines stayed around the text.
pub fn cut_border(h: winapi::shared::windef::HWND) {
    unsafe {
        let mut r = std::mem::zeroed();
        winapi::um::winuser::GetWindowRect(h, &mut r);
        let inside = winapi::um::wingdi::CreateRectRgn(1, 0, r.right - r.left - 1, r.bottom - r.top);
        winapi::um::winuser::SetWindowRgn(h, inside, 1); // the region is the window's from here on
    }
}

/// Тёмная/светлая рамка и заголовок окна.
pub fn set_titlebar(h: winapi::shared::windef::HWND, th: crate::ui::Theme) {
    // Windows 10 keeps the dark/light fallback when the Windows 11 colour attributes are unsupported.
    for (attr, value) in [
        (20, th.dark as u32), // DWMWA_USE_IMMERSIVE_DARK_MODE
        (35, th.bg.c()),      // DWMWA_CAPTION_COLOR
        (36, th.text.c()),    // DWMWA_TEXT_COLOR
    ] {
        unsafe { DwmSetWindowAttribute(h, attr, std::ptr::from_ref(&value).cast(), 4) };
    }
}


/// Локальное время: (год, месяц, день, час, минута, секунда).
pub fn local_time() -> (u16, u16, u16, u16, u16, u16) {
    unsafe {
        let mut t: winapi::um::minwinbase::SYSTEMTIME = std::mem::zeroed();
        winapi::um::sysinfoapi::GetLocalTime(&mut t);
        (t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond)
    }
}


// ---------- запуск задачи из «Запустить новую задачу» ----------

/// Диалог выбора файла (тот же, что у кнопки «Обзор…» в «Выполнить»). None — отменили.
pub fn pick_file(owner: HWND, initial: &str) -> Option<String> {
    let spec = format!("{}|*.exe;*.bat;*.cmd;*.com;*.lnk|{}|*.*|",
        t!("Программы", "Programs", ar: "البرامج", ja: "プログラム", pt: "Programas", zh: "程序", es: "Programas", tw: "程式", uk: "Програми", fr: "Programmes", de: "Programme", tr: "Programlar", pl: "Programy"),
        t!("Все файлы", "All files", ar: "كل الملفات", ja: "すべてのファイル", pt: "Todos os arquivos", zh: "所有文件", es: "Todos los archivos", tw: "所有檔案", uk: "Усі файли", fr: "Tous les fichiers", de: "Alle Dateien", tr: "Tüm dosyalar", pl: "Wszystkie pliki"));
    if !initial.trim().is_empty() { return native_pick_file(owner, initial, &spec); }
    winrust_picker::choose(owner as _, &spec, || native_pick_file(owner, initial, &spec).map(Into::into))
        .map(|p| p.to_string_lossy().into_owned())
}

fn native_pick_file(owner: HWND, initial: &str, spec: &str) -> Option<String> {
    use winapi::um::commdlg::{GetOpenFileNameW, OFN_FILEMUSTEXIST, OFN_HIDEREADONLY, OFN_NOCHANGEDIR, OFN_PATHMUSTEXIST, OPENFILENAMEW};
    let mut buf = [0u16; 1024];
    let start: Vec<u16> = initial.trim().trim_matches('"').encode_utf16().take(1023).collect();
    buf[..start.len()].copy_from_slice(&start);
    let filter = wide(&spec.replace('|', "\0"));
    let title = wide(t!("Обзор", "Browse", ar: "استعراض", ja: "参照", pt: "Procurar", zh: "浏览", es: "Examinar", tw: "瀏覽", uk: "Огляд", fr: "Parcourir", de: "Durchsuchen", tr: "Gözat", pl: "Przeglądaj"));
    let mut ofn: OPENFILENAMEW = unsafe { std::mem::zeroed() };
    ofn.lStructSize = size_of::<OPENFILENAMEW>() as u32;
    ofn.hwndOwner = owner;
    ofn.lpstrFilter = filter.as_ptr();
    ofn.lpstrFile = buf.as_mut_ptr();
    ofn.nMaxFile = buf.len() as u32;
    ofn.lpstrTitle = title.as_ptr();
    ofn.Flags = OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR | OFN_HIDEREADONLY;
    if unsafe { GetOpenFileNameW(&mut ofn) } == 0 {
        return None;
    }
    let n = buf.iter().position(|&c| c == 0).unwrap_or(0);
    (n > 0).then(|| String::from_utf16_lossy(&buf[..n]))
}


#[cfg(test)]
mod tests {
    use super::*;
    use super::launch::spawn_past_ifeo;
    use super::process::{first_n_bits, halved};
    use winapi::um::handleapi::CloseHandle;

    #[test]
    fn taskmgr_args_from_ifeo() {
        let a = |v: &[&str]| taskmgr_args(&v.iter().map(|s| s.to_string()).collect::<Vec<_>>());
        assert_eq!(a(&["C:\\WINDOWS\\system32\\taskmgr.exe", "/0", "/startup"]).as_deref(), Some("/0 /startup"));
        assert_eq!(a(&["\"C:\\Windows\\System32\\Taskmgr.exe\""]).as_deref(), Some(""));
        assert_eq!(a(&["--tray"]), None);
        assert_eq!(a(&[]), None);
    }

    #[test]
    fn run_task_starts_a_command_and_rejects_empty() {
        // «Запустить новую задачу»: пустая строка — ничего, обычная команда — создаётся
        assert!(!run_task("   "));
        let cmd = std::env::var("ComSpec").unwrap();
        assert!(run_task(&format!("\"{cmd}\" /c exit 3")));
    }

    #[test]
    fn debug_spawn_is_released_and_runs_to_its_end() {
        use winapi::um::{processthreadsapi::GetExitCodeProcess, synchapi::WaitForSingleObject};
        let cmd = std::env::var("ComSpec").unwrap();
        let h = spawn_past_ifeo(&cmd, &format!("\"{cmd}\" /c exit 7")).expect("spawn");
        let mut code = 0u32;
        unsafe {
            assert_eq!(WaitForSingleObject(h, 10_000), 0, "a process we did not let go would hang here");
            GetExitCodeProcess(h, &mut code);
            CloseHandle(h);
        }
        assert_eq!(code, 7);
    }

    #[test]
    fn ending_a_process_that_has_gone_is_no_failure() {
        use std::os::windows::process::CommandExt;
        let mut child = std::process::Command::new("cmd.exe").args(["/c", "pause"]).stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::null()).creation_flags(0x0800_0000).spawn().unwrap();
        assert!(end(child.id()));
        child.wait().unwrap();
        assert!(end(child.id()), "our handle still keeps the PID");
        assert!(end(u32::MAX - 3), "no such PID");
    }

    #[test]
    fn first_bits() {
        assert_eq!(first_n_bits(0b1111_0000, 2), 0b0011_0000);
        assert_eq!(first_n_bits(0b1111, 4), 0b1111);
        // which of the two choices of the "CPU cores" menu is set
        assert_eq!(halved(0b1111, 0b1111), Some(false));
        assert_eq!(halved(0b0011, 0b1111), Some(true));
        assert_eq!(halved(0b1100, 0b1111), None);
        assert_eq!(halved(1, 1), Some(false));
        assert_eq!(first_n_bits(usize::MAX, 40), (1usize << 40) - 1); // ядра за пределами 32-го бита
    }
}
