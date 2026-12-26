//! Фоновый поток для `Shell_NotifyIconW`: объединяет частые обновления индикатора ЦП, не блокирует UI-поток
//! при подвисании `explorer.exe` / `Shell_TrayWnd` и не повторяет `NIM_ADD` сразу после долгого таймаута `NIM_MODIFY`.
use std::{
    collections::VecDeque,
    mem,
    sync::{Arc, Condvar, Mutex},
    time::{Duration, Instant},
};
use winapi::{
    shared::windef::{HICON, HWND},
    um::{
        shellapi::{
            NIF_ICON, NIF_INFO, NIF_MESSAGE, NIF_SHOWTIP, NIF_TIP, NIIF_NONE, NIM_ADD, NIM_DELETE,
            NIM_MODIFY, NOTIFYICONDATAW, NOTIFYICONDATAW_u, NOTIFYICON_VERSION_4, Shell_NotifyIconW,
        },
        winuser::{DestroyIcon, WM_USER},
    },
};
use super::{cpu_meter_rows, create_cpu_meter_icon, fill_wide, rounded_percent, tray_icon_size, tray_tooltip};

/// Совпадает с `native_windows_gui::win32::window_helper::NWG_TRAY`.
const NWG_TRAY_CALLBACK: u32 = WM_USER + 102;
/// Если `NIM_MODIFY` уже провисел дольше секунды и вернул ошибку, `Shell_TrayWnd` не отвечает:
/// немедленный `NIM_ADD` лишь удвоит простой потока.
const SLOW_MODIFY_FAIL: Duration = Duration::from_millis(1000);
const MAX_PENDING_NOTICES: usize = 8;

#[derive(Clone, Copy)]
pub(super) struct MeterJob {
    pub hwnd: usize,
    pub cpu_pct: f32,
    pub lang: winrust_common::Lang,
    pub force_add: bool,
}

pub(super) struct NoticeJob {
    pub hwnd: usize,
    pub title: String,
    pub body: String,
}

#[derive(Default)]
struct QueueState {
    meter: Option<MeterJob>,
    notices: VecDeque<NoticeJob>,
    delete_hwnd: Option<usize>,
    closed: bool,
    deleted: bool,
}

struct Shared {
    state: Mutex<QueueState>,
    cvar: Condvar,
}

pub(super) struct TrayWorker {
    shared: Arc<Shared>,
}

impl TrayWorker {
    pub(super) fn spawn() -> Self {
        Self::spawn_with(ShellBackend::default())
    }

    fn spawn_with<B: TrayBackend + Send + 'static>(backend: B) -> Self {
        let shared = Arc::new(Shared { state: Mutex::new(QueueState::default()), cvar: Condvar::new() });
        let s = shared.clone();
        let _ = std::thread::Builder::new().name("rtaskmgr-tray".into()).spawn(move || run_loop(s, backend));
        Self { shared }
    }

    pub(super) fn enqueue_meter(&self, job: MeterJob) {
        let mut g = self.shared.state.lock().unwrap_or_else(|e| e.into_inner());
        if g.closed {
            return;
        }
        let force_add = job.force_add || g.meter.is_some_and(|prev| prev.force_add);
        g.meter = Some(MeterJob { force_add, ..job });
        self.shared.cvar.notify_one();
    }

    pub(super) fn enqueue_notice(&self, job: NoticeJob) {
        let mut g = self.shared.state.lock().unwrap_or_else(|e| e.into_inner());
        if g.closed {
            return;
        }
        if g.notices.len() >= MAX_PENDING_NOTICES {
            g.notices.pop_front();
        }
        g.notices.push_back(job);
        self.shared.cvar.notify_one();
    }

    pub(super) fn close(self, delete_hwnd: Option<usize>, wait: Duration) {
        let mut g = self.shared.state.lock().unwrap_or_else(|e| e.into_inner());
        g.closed = true;
        g.meter = None;
        g.notices.clear();
        g.delete_hwnd = delete_hwnd;
        self.shared.cvar.notify_all();
        if delete_hwnd.is_some() && !wait.is_zero() {
            let _ = self.shared.cvar.wait_timeout_while(g, wait, |s| !s.deleted);
        }
    }
}

trait TrayBackend {
    fn apply_meter(&mut self, job: MeterJob);
    fn apply_notice(&mut self, job: NoticeJob);
    fn delete(&mut self, hwnd: usize);
}

fn run_loop(shared: Arc<Shared>, mut backend: impl TrayBackend) {
    loop {
        let (meter, notice) = {
            let mut g = shared.state.lock().unwrap_or_else(|e| e.into_inner());
            while !g.closed && g.meter.is_none() && g.notices.is_empty() {
                g = shared.cvar.wait(g).unwrap_or_else(|e| e.into_inner());
            }
            if g.closed {
                let delete = g.delete_hwnd.take();
                drop(g);
                if let Some(hwnd) = delete {
                    backend.delete(hwnd);
                }
                let mut g = shared.state.lock().unwrap_or_else(|e| e.into_inner());
                g.deleted = true;
                shared.cvar.notify_all();
                return;
            }
            (g.meter.take(), g.notices.pop_front())
        };
        if let Some(job) = meter {
            backend.apply_meter(job);
        }
        if let Some(job) = notice {
            backend.apply_notice(job);
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct MeterState {
    size: usize,
    filled_rows: usize,
    rounded_pct: u8,
    lang: winrust_common::Lang,
}

#[derive(Default)]
struct ShellBackend {
    icon: Option<HICON>,
    last: Option<MeterState>,
}

// `HICON` is a Win32 USER handle (process-wide, not thread-affine) and is owned exclusively by this single worker.
unsafe impl Send for ShellBackend {}

impl Drop for ShellBackend {
    fn drop(&mut self) {
        if let Some(icon) = self.icon.take() {
            unsafe { DestroyIcon(icon) };
        }
    }
}

/// Decides whether a failed `NIM_MODIFY` should immediately fall back to `NIM_ADD`.
/// Fast failures mean the tray icon was dropped (e.g. taskbar restart); slow failures mean the shell timed out.
fn should_fallback_add(modify_elapsed: Duration) -> bool {
    modify_elapsed < SLOW_MODIFY_FAIL
}

impl TrayBackend for ShellBackend {
    fn apply_meter(&mut self, job: MeterJob) {
        let hwnd = job.hwnd as HWND;
        if hwnd.is_null() {
            return;
        }
        let size = tray_icon_size();
        let state = MeterState {
            size,
            filled_rows: cpu_meter_rows(job.cpu_pct, size.saturating_sub(2)),
            rounded_pct: rounded_percent(job.cpu_pct),
            lang: job.lang,
        };
        if !job.force_add && self.last == Some(state) && self.icon.is_some() {
            return;
        }
        let icon_changed = job.force_add || self.icon.is_none() || self.last.is_none_or(|l| l.size != state.size || l.filled_rows != state.filled_rows);
        let tip_changed = job.force_add || self.last.is_none_or(|l| l.rounded_pct != state.rounded_pct || l.lang != state.lang);
        let tip = tray_tooltip(job.cpu_pct);
        let new_icon = if icon_changed { create_cpu_meter_icon(size, job.cpu_pct) } else { None };
        let active_icon = new_icon.or(self.icon);

        let ok = if job.force_add {
            match active_icon {
                Some(h) => notify_add(hwnd, h, &tip),
                None => notify_modify(hwnd, None, Some(tip.as_str())),
            }
        } else {
            let started = Instant::now();
            notify_modify(hwnd, new_icon, tip_changed.then_some(tip.as_str()))
                || (should_fallback_add(started.elapsed()) && active_icon.is_some_and(|h| notify_add(hwnd, h, &tip)))
        };

        if ok {
            if let Some(fresh) = new_icon {
                if let Some(old) = self.icon.replace(fresh) {
                    unsafe { DestroyIcon(old) };
                }
            }
            self.last = Some(state);
        } else if let Some(fresh) = new_icon {
            unsafe { DestroyIcon(fresh) };
        }
    }

    fn apply_notice(&mut self, job: NoticeJob) {
        let hwnd = job.hwnd as HWND;
        if !hwnd.is_null() {
            notify_info(hwnd, &job.title, &job.body);
        }
    }

    fn delete(&mut self, hwnd: usize) {
        let hwnd = hwnd as HWND;
        if !hwnd.is_null() {
            let mut nid = base_nid(hwnd);
            unsafe { Shell_NotifyIconW(NIM_DELETE, &mut nid) };
        }
    }
}

fn base_nid(hwnd: HWND) -> NOTIFYICONDATAW {
    let mut nid: NOTIFYICONDATAW = unsafe { mem::zeroed() };
    nid.cbSize = mem::size_of::<NOTIFYICONDATAW>() as u32;
    nid.hWnd = hwnd;
    nid.uID = 0;
    nid
}

fn notify_modify(hwnd: HWND, icon: Option<HICON>, tip: Option<&str>) -> bool {
    let mut nid = base_nid(hwnd);
    if let Some(h) = icon {
        nid.uFlags |= NIF_ICON;
        nid.hIcon = h;
    }
    if let Some(t) = tip {
        nid.uFlags |= NIF_TIP | NIF_SHOWTIP;
        fill_wide(&mut nid.szTip, t);
    }
    nid.uFlags != 0 && unsafe { Shell_NotifyIconW(NIM_MODIFY, &mut nid) != 0 }
}

fn notify_add(hwnd: HWND, icon: HICON, tip: &str) -> bool {
    let mut u: NOTIFYICONDATAW_u = unsafe { mem::zeroed() };
    unsafe { *u.uVersion_mut() = NOTIFYICON_VERSION_4 };
    let mut nid = base_nid(hwnd);
    nid.uFlags = NIF_ICON | NIF_TIP | NIF_SHOWTIP | NIF_MESSAGE;
    nid.uCallbackMessage = NWG_TRAY_CALLBACK;
    nid.hIcon = icon;
    nid.u = u;
    fill_wide(&mut nid.szTip, tip);
    unsafe { Shell_NotifyIconW(NIM_ADD, &mut nid) != 0 }
}

fn notify_info(hwnd: HWND, title: &str, body: &str) -> bool {
    let mut nid = base_nid(hwnd);
    nid.uFlags = NIF_INFO;
    nid.dwInfoFlags = NIIF_NONE;
    fill_wide(&mut nid.szInfoTitle, title);
    fill_wide(&mut nid.szInfo, body);
    unsafe { Shell_NotifyIconW(NIM_MODIFY, &mut nid) != 0 }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;

    struct BlockingBackend {
        started: Option<mpsc::Sender<()>>,
        release: Arc<(Mutex<bool>, Condvar)>,
        seen: Arc<Mutex<Vec<(u8, bool)>>>,
        notices: Arc<Mutex<Vec<(String, String)>>>,
        deleted: Arc<Mutex<Vec<usize>>>,
    }

    impl TrayBackend for BlockingBackend {
        fn apply_meter(&mut self, job: MeterJob) {
            if let Some(tx) = self.started.take() {
                let _ = tx.send(());
                let (lock, cv) = &*self.release;
                let mut g = lock.lock().unwrap();
                while !*g {
                    g = cv.wait(g).unwrap();
                }
            }
            self.seen.lock().unwrap().push((rounded_percent(job.cpu_pct), job.force_add));
        }

        fn apply_notice(&mut self, job: NoticeJob) {
            self.notices.lock().unwrap().push((job.title, job.body));
        }

        fn delete(&mut self, hwnd: usize) {
            self.deleted.lock().unwrap().push(hwnd);
        }
    }

    #[test]
    fn tray_worker_never_blocks_caller_and_coalesces_pending_updates() {
        let (tx, rx) = mpsc::channel();
        let release = Arc::new((Mutex::new(false), Condvar::new()));
        let seen = Arc::new(Mutex::new(Vec::new()));
        let notices = Arc::new(Mutex::new(Vec::new()));
        let deleted = Arc::new(Mutex::new(Vec::new()));
        let worker = TrayWorker::spawn_with(BlockingBackend {
            started: Some(tx),
            release: release.clone(),
            seen: seen.clone(),
            notices: notices.clone(),
            deleted: deleted.clone(),
        });

        let t0 = Instant::now();
        worker.enqueue_meter(MeterJob { hwnd: 1, cpu_pct: 10.0, lang: winrust_common::Lang::Ru, force_add: false });
        rx.recv_timeout(Duration::from_secs(2)).expect("worker started first call");

        // While the worker is stuck inside a simulated hung Shell_NotifyIconW, 50 rapid UI updates + a restore + a notice
        // must return immediately without blocking, coalesce to the latest CPU %, and preserve force_add.
        let burst = Instant::now();
        worker.enqueue_meter(MeterJob { hwnd: 1, cpu_pct: 20.0, lang: winrust_common::Lang::Ru, force_add: true });
        for p in 21..=70 {
            worker.enqueue_meter(MeterJob { hwnd: 1, cpu_pct: p as f32, lang: winrust_common::Lang::Ru, force_add: false });
        }
        worker.enqueue_notice(NoticeJob { hwnd: 1, title: "T".into(), body: "B".into() });
        assert!(burst.elapsed() < Duration::from_millis(100), "enqueue blocked UI thread: {:?}", burst.elapsed());
        assert!(t0.elapsed() < Duration::from_secs(2));

        // Release the simulated shell hang and wait for the worker to finish both the coalesced update and the notice.
        *release.0.lock().unwrap() = true;
        release.1.notify_all();
        let deadline = Instant::now() + Duration::from_secs(2);
        while Instant::now() < deadline {
            if seen.lock().unwrap().len() >= 2 && !notices.lock().unwrap().is_empty() {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        assert_eq!(*seen.lock().unwrap(), vec![(10, false), (70, true)]);
        assert_eq!(*notices.lock().unwrap(), vec![("T".into(), "B".into())]);

        worker.close(Some(1), Duration::from_secs(1));
        assert_eq!(*deleted.lock().unwrap(), vec![1]);
    }

    #[test]
    fn close_does_not_hang_when_shell_call_is_stuck() {
        let (tx, rx) = mpsc::channel();
        let release = Arc::new((Mutex::new(false), Condvar::new()));
        let worker = TrayWorker::spawn_with(BlockingBackend {
            started: Some(tx),
            release: release.clone(),
            seen: Arc::new(Mutex::new(Vec::new())),
            notices: Arc::new(Mutex::new(Vec::new())),
            deleted: Arc::new(Mutex::new(Vec::new())),
        });
        worker.enqueue_meter(MeterJob { hwnd: 1, cpu_pct: 5.0, lang: winrust_common::Lang::Ru, force_add: false });
        rx.recv_timeout(Duration::from_secs(2)).expect("worker entered simulated hang");

        let t = Instant::now();
        worker.close(Some(1), Duration::from_millis(40));
        assert!(t.elapsed() < Duration::from_millis(500), "close hung on stuck shell: {:?}", t.elapsed());

        // Let the test thread exit cleanly.
        *release.0.lock().unwrap() = true;
        release.1.notify_all();
    }

    #[test]
    fn slow_modify_failure_skips_immediate_fallback_add() {
        assert!(should_fallback_add(Duration::from_millis(5)));
        assert!(should_fallback_add(Duration::from_millis(999)));
        assert!(!should_fallback_add(Duration::from_millis(1000)));
        assert!(!should_fallback_add(Duration::from_secs(5)));
    }
}
