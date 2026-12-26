use std::ptr::null_mut;
use winapi::um::{
    handleapi::CloseHandle,
    processthreadsapi::{GetPriorityClass, OpenProcess, SetPriorityClass},
    winbase::{
        ABOVE_NORMAL_PRIORITY_CLASS, BELOW_NORMAL_PRIORITY_CLASS, GetProcessAffinityMask,
        HIGH_PRIORITY_CLASS, IDLE_PRIORITY_CLASS, NORMAL_PRIORITY_CLASS,
    },
    winnt::{HANDLE, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SET_INFORMATION},
};

// ---------- управление процессом ----------
pub(super) fn with_proc<T>(pid: u32, access: u32, f: impl FnOnce(HANDLE) -> T) -> Option<T> {
    unsafe {
        let h = OpenProcess(access, 0, pid);
        if h.is_null() {
            return None;
        }
        let r = f(h);
        CloseHandle(h);
        Some(r)
    }
}

pub static PRIORITIES: std::sync::LazyLock<[(&'static str, u32); 5]> = std::sync::LazyLock::new(|| [
    (t!("Низкий", "Low", ar: "منخفضة", ja: "低", pt: "Baixa", zh: "低", es: "Baja", de: "Niedrig", fr: "Faible", tr: "Düşük", tw: "低", uk: "Низький", pl: "Niskie"), IDLE_PRIORITY_CLASS),
    (t!("Ниже среднего", "Below normal", ar: "أدنى من العادية", ja: "通常以下", pt: "Abaixo do normal", zh: "低于正常", es: "Por debajo de lo normal", de: "Niedriger als normal", fr: "Inférieure à la normale", tr: "Normalin altında", tw: "低於標準", uk: "Нижче середнього", pl: "Poniżej normalnego"), BELOW_NORMAL_PRIORITY_CLASS),
    (t!("Обычный", "Normal", ar: "عادي", ja: "通常", pt: "Normal", zh: "正常", es: "Normal", tw: "標準", ko: "기본", uk: "Звичайний", pl: "Normalny"), NORMAL_PRIORITY_CLASS),
    (t!("Выше среднего", "Above normal", ar: "أعلى من العادية", ja: "通常以上", pt: "Acima do normal", zh: "高于正常", es: "Por encima de lo normal", de: "Höher als normal", fr: "Supérieure à la normale", tr: "Normalin üstünde", tw: "高於標準", uk: "Вище середнього", pl: "Powyżej normalnego"), ABOVE_NORMAL_PRIORITY_CLASS),
    (t!("Высокий", "High", ar: "عالية", ja: "高", pt: "Alta", zh: "高", es: "Alta", de: "Hoch", fr: "Élevée", tr: "Yüksek", tw: "高", uk: "Високий", pl: "Wysokie"), HIGH_PRIORITY_CLASS),
]);

pub fn set_priority(pid: u32, class: u32) -> bool {
    with_proc(pid, PROCESS_SET_INFORMATION, |h| unsafe { SetPriorityClass(h, class) != 0 }).unwrap_or(false)
}

pub fn priority_class(pid: u32) -> Option<u32> {
    with_proc(pid, PROCESS_QUERY_LIMITED_INFORMATION, |h| unsafe { GetPriorityClass(h) }).filter(|&c| c != 0)
}

pub fn priority_name(pid: u32) -> String {
    let c = priority_class(pid);
    PRIORITIES.iter().find(|p| Some(p.1) == c).map_or("—".into(), |p| p.0.into())
}

/// Return true only when a running process's priority was successfully changed.
/// Verify the image name and query/set through one handle: a process can exit
/// and its PID can be reused between collecting the process list and this call.
pub fn ensure_priority(pid: u32, expected_name: &str, class: u32) -> bool {
    with_proc(pid, PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SET_INFORMATION, |h| unsafe {
        let mut path = vec![0u16; 32768];
        let mut len = path.len() as u32;
        if winapi::um::winbase::QueryFullProcessImageNameW(h, 0, path.as_mut_ptr(), &mut len) == 0 {
            return false;
        }
        let path = String::from_utf16_lossy(&path[..len as usize]);
        let name = path.rsplit(['\\', '/']).next().unwrap_or_default();
        if name.to_lowercase() != expected_name.to_lowercase() {
            return false;
        }
        let current = GetPriorityClass(h);
        current != 0 && current != class && SetPriorityClass(h, class) != 0
    }).unwrap_or(false)
}

/// `half = true` — только первая половина логических ядер, иначе все.
pub fn set_affinity(pid: u32, half: bool) -> bool {
    with_proc(pid, PROCESS_SET_INFORMATION | PROCESS_QUERY_LIMITED_INFORMATION, |h| unsafe {
        let (mut pm, mut sm) = (0usize, 0usize);
        if GetProcessAffinityMask(h, &mut pm, &mut sm) == 0 {
            return false;
        }
        let cores = sm.count_ones();
        let mask = if half && cores > 1 { first_n_bits(sm, cores / 2) } else { sm };
        SetProcessAffinityMask64(h, mask) != 0
    })
    .unwrap_or(false)
}

/// true: the process runs on the half of the cores `set_affinity` picks, false: on all of them; None: on others, or not allowed to look.
pub fn half_the_cores(pid: u32) -> Option<bool> {
    with_proc(pid, PROCESS_QUERY_LIMITED_INFORMATION, |h| unsafe {
        let (mut pm, mut sm) = (0usize, 0usize);
        (GetProcessAffinityMask(h, &mut pm, &mut sm) != 0).then(|| halved(pm, sm)).flatten()
    })
    .flatten()
}

pub(super) fn halved(mask: usize, all: usize) -> Option<bool> {
    let cores = all.count_ones();
    if mask == all { Some(false) } else { (mask == first_n_bits(all, cores / 2)).then_some(true) }
}

/// Первые n установленных бит маски.
pub(super) fn first_n_bits(mask: usize, n: u32) -> usize {
    let (mut out, mut left) = (0usize, n);
    for b in 0..usize::BITS {
        if left == 0 {
            break;
        }
        if mask >> b & 1 == 1 {
            out |= 1 << b;
            left -= 1;
        }
    }
    out
}

#[link(name = "kernel32")]
unsafe extern "system" {
    // winapi 0.3 declares the mask as a 32-bit DWORD; the real parameter is a pointer-sized DWORD_PTR
    #[link_name = "SetProcessAffinityMask"]
    fn SetProcessAffinityMask64(h: HANDLE, mask: usize) -> i32;
}


#[link(name = "ntdll")]
unsafe extern "system" {
    fn NtSuspendProcess(h: HANDLE) -> i32;
    fn NtResumeProcess(h: HANDLE) -> i32;
}

pub fn suspend(pid: u32, on: bool) -> bool {
    with_proc(pid, 0x0800 /*PROCESS_SUSPEND_RESUME*/, |h| unsafe {
        (if on { NtSuspendProcess(h) } else { NtResumeProcess(h) }) >= 0
    })
    .unwrap_or(false)
}


/// Режим эффективности: низкий приоритет + энергосбережение (EcoQoS). `on = false` возвращает обычный режим.
pub fn set_efficiency(pid: u32, on: bool) -> bool {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn SetProcessInformation(h: HANDLE, class: i32, info: *const std::ffi::c_void, size: u32) -> i32;
    }
    #[repr(C)]
    struct Throttle {
        version: u32,
        control: u32,
        state: u32,
    }
    // приоритет до включения режима: его и возвращаем
    static BEFORE: std::sync::Mutex<Vec<(u32, u32)>> = std::sync::Mutex::new(Vec::new());
    with_proc(pid, PROCESS_SET_INFORMATION | PROCESS_QUERY_LIMITED_INFORMATION, |h| unsafe {
        // control = 0 при выключении: троттлинг снова решает Windows (control = 1, state = 0 запретил бы его)
        let t = Throttle { version: 1, control: on as u32 /*EXECUTION_SPEED*/, state: on as u32 };
        let a = SetProcessInformation(h, 4 /*ProcessPowerThrottling*/, &t as *const _ as *const _, std::mem::size_of::<Throttle>() as u32) != 0;
        let mut before = BEFORE.lock().unwrap();
        let found = before.iter().position(|b| b.0 == pid);
        let old = found.map(|i| before.swap_remove(i).1);
        let class = if on {
            let now = old.unwrap_or_else(|| GetPriorityClass(h));
            before.push((pid, now));
            IDLE_PRIORITY_CLASS
        } else {
            old.filter(|&c| c != 0).unwrap_or(NORMAL_PRIORITY_CLASS)
        };
        let b = SetPriorityClass(h, class) != 0;
        a || b
    })
    .unwrap_or(false)
}


/// Учётная запись, от имени которой запущен процесс: «Пользователь» или «ДОМЕН\Пользователь» для чужих.
/// Для защищённых системных процессов токен недоступен — возвращает None (вызывающий считает их системными).
pub fn process_user(pid: u32) -> Option<String> {
    use winapi::um::{processthreadsapi::OpenProcessToken, securitybaseapi::GetTokenInformation, winbase::LookupAccountSidW, winnt::{TOKEN_QUERY, TOKEN_USER}};
    with_proc(pid, PROCESS_QUERY_LIMITED_INFORMATION, |h| unsafe {
        let mut tok: HANDLE = null_mut();
        if OpenProcessToken(h, TOKEN_QUERY, &mut tok) == 0 {
            return None;
        }
        let mut buf = [0u64; 64]; // u64: TOKEN_USER holds pointers, a byte array is not aligned for it
        let mut need = 0u32;
        let ok = GetTokenInformation(tok, 1 /*TokenUser*/, buf.as_mut_ptr() as *mut _, size_of_val(&buf) as u32, &mut need) != 0;
        CloseHandle(tok);
        if !ok {
            return None;
        }
        let sid = (*(buf.as_ptr() as *const TOKEN_USER)).User.Sid;
        let (mut nl, mut dl, mut ty) = (256u32, 256u32, 0u32);
        let (mut name, mut dom) = ([0u16; 256], [0u16; 256]);
        if LookupAccountSidW(null_mut(), sid, name.as_mut_ptr(), &mut nl, dom.as_mut_ptr(), &mut dl, &mut ty) == 0 {
            return None;
        }
        let (n, dm) = (String::from_utf16_lossy(&name[..nl as usize]), String::from_utf16_lossy(&dom[..dl as usize]));
        let local = std::env::var("COMPUTERNAME").unwrap_or_default();
        Some(if dm.is_empty() || dm.eq_ignore_ascii_case(&local) || dm.eq_ignore_ascii_case("NT AUTHORITY") { n } else { format!("{dm}\\{n}") })
    })
    .flatten()
}

/// Завершает процесс (TerminateProcess).
pub fn kill(pid: u32) -> bool {
    use winapi::um::{processthreadsapi::TerminateProcess, winnt::PROCESS_TERMINATE};
    with_proc(pid, PROCESS_TERMINATE, |h| unsafe { TerminateProcess(h, 1) != 0 }).unwrap_or(false)
}

/// Ends a process the user chose. One that has already gone (children leave with their parent) counts as ended.
pub fn end(pid: u32) -> bool {
    use winapi::{shared::winerror::ERROR_INVALID_PARAMETER, um::{errhandlingapi::GetLastError, processthreadsapi::TerminateProcess, synchapi::WaitForSingleObject, winnt::{PROCESS_TERMINATE, SYNCHRONIZE}}};
    winrust_common::mem::enable_privilege("SeDebugPrivilege"); // an administrator may end other accounts' processes, as taskkill /F does
    with_proc(pid, PROCESS_TERMINATE | SYNCHRONIZE, |h| unsafe { TerminateProcess(h, 1) != 0 || WaitForSingleObject(h, 0) == 0 })
        .unwrap_or_else(|| unsafe { GetLastError() } == ERROR_INVALID_PARAMETER) // no such PID
}

/// Ends a process and waits until it is gone, at most `ms` (not for the UI thread). Err is the Win32 error code.
pub fn end_and_wait(pid: u32, ms: u32) -> Result<(), u32> {
    use winapi::{shared::winerror::WAIT_TIMEOUT, um::{errhandlingapi::GetLastError, processthreadsapi::TerminateProcess, synchapi::WaitForSingleObject, winnt::{PROCESS_TERMINATE, SYNCHRONIZE}}};
    with_proc(pid, PROCESS_TERMINATE | SYNCHRONIZE, |h| unsafe {
        if TerminateProcess(h, 1) == 0 {
            return Err(GetLastError());
        }
        if WaitForSingleObject(h, ms) == 0 { Ok(()) } else { Err(WAIT_TIMEOUT) }
    })
    .unwrap_or_else(|| Err(unsafe { GetLastError() }))
}
