//! Animation frames paced by the screen: a `WM_TIMER` after the next composed frame instead of a `SetTimer` of
//! 15 or 16 ms, which beats against 120 / 144 / 165 Hz and shows as judder.
//!
//! `next` is one-shot: a step that still moves asks again. Animations must move by elapsed time, not per call.
// shortcut: DwmFlush follows the primary monitor's rate; a faster second monitor needs its own vblank wait.
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Condvar, Mutex};
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::Graphics::Dwm::DwmFlush;
use windows_sys::Win32::UI::WindowsAndMessaging::{IsWindow, KillTimer, PostMessageW, SetTimer, WM_TIMER};

/// Maximum delay before the fallback watchdog delivers a frame tick if `DwmFlush` blocks
/// (e.g. during a fullscreen D3D / MPO transition or GPU reset). Well above 30-240 Hz vblank
/// intervals so healthy displays stay vblank-paced, while stalled DWM never wedges animations.
const FALLBACK_DELAY: Duration = Duration::from_millis(50);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Entry {
    hwnd: isize,
    id: usize,
    queued_at: Instant,
}

struct Queue {
    entries: Vec<Entry>,
    wd_parked: bool,
}

impl Queue {
    const fn new() -> Self {
        Self { entries: Vec::new(), wd_parked: true }
    }
}

static WAITING: Mutex<Queue> = Mutex::new(Queue::new());
static WAKE: Condvar = Condvar::new();
static WD_WAKE: Condvar = Condvar::new();

fn drain_overdue(entries: &mut Vec<Entry>, now: Instant, limit: Duration) -> Vec<Entry> {
    let mut due = Vec::new();
    entries.retain(|&e| {
        if now.saturating_duration_since(e.queued_at) >= limit {
            due.push(e);
            false
        } else {
            true
        }
    });
    due
}

fn next_deadline(entries: &[Entry], now: Instant, limit: Duration) -> Duration {
    entries
        .iter()
        .map(|e| limit.saturating_sub(now.saturating_duration_since(e.queued_at)))
        .min()
        .unwrap_or(limit)
        .max(Duration::from_millis(1))
}

fn enqueue(q: &mut Queue, hwnd: isize, id: usize, now: Instant) {
    if !q.entries.iter().any(|e| e.hwnd == hwnd && e.id == id) {
        q.entries.push(Entry { hwnd, id, queued_at: now });
        WAKE.notify_one();
        if q.wd_parked {
            q.wd_parked = false;
            WD_WAKE.notify_one();
        }
    }
}

/// Posts one-shot `WM_TIMER` messages for `due`, re-queueing any live window whose post failed transiently.
fn deliver(due: Vec<Entry>, retry_at: Instant) {
    let mut retry = Vec::new();
    for e in due {
        let h = e.hwnd as HWND;
        if unsafe { PostMessageW(h, WM_TIMER, e.id, 0) } == 0 && unsafe { IsWindow(h) != 0 } {
            retry.push(Entry { queued_at: retry_at, ..e });
        }
    }
    if !retry.is_empty() {
        let mut q = WAITING.lock().unwrap_or_else(|e| e.into_inner());
        for e in retry {
            enqueue(&mut q, e.hwnd, e.id, e.queued_at);
        }
    }
}

/// One `WM_TIMER` with `wparam == id` for `h` after the next frame; a `SetTimer` of the same id is stopped.
/// Call it on the window's own thread.
///
/// # Safety
/// `h` is a window of the calling thread.
pub unsafe fn next(h: HWND, id: usize) {
    static RUNNING: AtomicBool = AtomicBool::new(false);
    if !RUNNING.swap(true, Relaxed) {
        if std::thread::Builder::new().name("winrust-frames".into()).spawn(pace).is_err() {
            RUNNING.store(false, Relaxed); // out of memory: an ordinary timer this time, and try again on the next frame
            unsafe { SetTimer(h, id, 16, None) };
            return;
        }
        let _ = std::thread::Builder::new().name("winrust-frames-wd".into()).spawn(watchdog);
    }
    unsafe { KillTimer(h, id) };
    let mut q = WAITING.lock().unwrap_or_else(|e| e.into_inner());
    enqueue(&mut q, h as isize, id, Instant::now());
}

fn pace() {
    loop {
        let q = WAITING.lock().unwrap_or_else(|e| e.into_inner());
        drop(WAKE.wait_while(q, |q| q.entries.is_empty()));
        let t = Instant::now();
        // no composition to wait for (display off, remote session): it returns at once, do not spin
        if unsafe { DwmFlush() } < 0 || t.elapsed() < Duration::from_millis(1) {
            std::thread::sleep(Duration::from_millis(4));
        }
        let due = std::mem::take(&mut WAITING.lock().unwrap_or_else(|e| e.into_inner()).entries);
        if !due.is_empty() {
            deliver(due, Instant::now());
        }
    }
}

/// Delivers queued ticks that outlive `FALLBACK_DELAY` when `DwmFlush` stalls, with zero wakeups while idle.
fn watchdog() {
    watchdog_loop(&WAITING, &WD_WAKE, FALLBACK_DELAY, deliver);
}

fn watchdog_loop(queue: &Mutex<Queue>, wake: &Condvar, limit: Duration, mut on_due: impl FnMut(Vec<Entry>, Instant)) {
    loop {
        let mut q = queue.lock().unwrap_or_else(|e| e.into_inner());
        while q.entries.is_empty() {
            q.wd_parked = true;
            q = wake.wait(q).unwrap_or_else(|e| e.into_inner());
        }
        q.wd_parked = false;
        let now = Instant::now();
        let due = drain_overdue(&mut q.entries, now, limit);
        if !due.is_empty() {
            drop(q);
            on_due(due, now);
            continue;
        }
        let wait = next_deadline(&q.entries, now, limit);
        let _ = wake.wait_timeout(q, wait);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use windows_sys::Win32::UI::WindowsAndMessaging::{CreateWindowExW, DestroyWindow, HWND_MESSAGE, MSG, PM_REMOVE, PeekMessageW};

    #[test]
    fn next_posts_one_timer_message() {
        let class: Vec<u16> = "STATIC\0".encode_utf16().collect();
        unsafe {
            let h = CreateWindowExW(0, class.as_ptr(), std::ptr::null(), 0, 0, 0, 0, 0, HWND_MESSAGE, std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null());
            assert!(!h.is_null());
            next(h, 7);
            next(h, 7); // asked twice before the frame: still one
            let (mut m, mut got, t): (MSG, _, _) = (std::mem::zeroed(), 0, Instant::now());
            while t.elapsed() < Duration::from_millis(300) {
                while PeekMessageW(&mut m, h, WM_TIMER, WM_TIMER, PM_REMOVE) != 0 {
                    assert_eq!(m.wParam, 7);
                    got += 1;
                }
                std::thread::sleep(Duration::from_millis(5));
            }
            DestroyWindow(h);
            // two only if the frame came between the two calls
            assert!((1..=2).contains(&got), "{got}");
        }
    }

    #[test]
    fn drain_overdue_and_deadline_track_stalled_entries() {
        let limit = Duration::from_millis(50);
        let t0 = Instant::now();
        let t_fresh = t0 + Duration::from_millis(30);
        let mut entries = vec![
            Entry { hwnd: 1, id: 5, queued_at: t0 },
            Entry { hwnd: 2, id: 3, queued_at: t_fresh },
        ];
        // At +40 ms nothing is overdue yet; next deadline is 10 ms for entry 1.
        let now_40 = t0 + Duration::from_millis(40);
        assert!(drain_overdue(&mut entries, now_40, limit).is_empty());
        assert_eq!(next_deadline(&entries, now_40, limit), Duration::from_millis(10));
        // At +50 ms entry 1 drains while entry 2 remains with 30 ms left.
        let now_50 = t0 + Duration::from_millis(50);
        let due = drain_overdue(&mut entries, now_50, limit);
        assert_eq!(due.len(), 1);
        assert_eq!((due[0].hwnd, due[0].id), (1, 5));
        assert_eq!(entries.len(), 1);
        assert_eq!(next_deadline(&entries, now_50, limit), Duration::from_millis(30));
        // At +80 ms entry 2 drains too.
        let due2 = drain_overdue(&mut entries, t0 + Duration::from_millis(80), limit);
        assert_eq!(due2.len(), 1);
        assert_eq!((due2[0].hwnd, due2[0].id), (2, 3));
        assert!(entries.is_empty());
    }

    #[test]
    fn watchdog_recovers_entry_when_dwm_pacer_never_drains() {
        let queue = Arc::new(Mutex::new(Queue::new()));
        let wake = Arc::new(Condvar::new());
        let delivered = Arc::new(Mutex::new(Vec::<(isize, usize)>::new()));
        let (q_bg, w_bg, d_bg) = (queue.clone(), wake.clone(), delivered.clone());
        let limit = Duration::from_millis(25);
        std::thread::spawn(move || {
            watchdog_loop(&q_bg, &w_bg, limit, move |due, _| {
                d_bg.lock().unwrap().extend(due.into_iter().map(|e| (e.hwnd, e.id)));
            });
        });
        {
            let mut q = queue.lock().unwrap();
            q.entries.push(Entry { hwnd: 42, id: 5, queued_at: Instant::now() });
            q.wd_parked = false;
            wake.notify_one();
        }
        let start = Instant::now();
        while delivered.lock().unwrap().is_empty() && start.elapsed() < Duration::from_millis(500) {
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(*delivered.lock().unwrap(), vec![(42, 5)]);
        // Strictly one-shot: wait another 60 ms and verify no duplicate delivery occurred.
        std::thread::sleep(Duration::from_millis(60));
        assert_eq!(*delivered.lock().unwrap(), vec![(42, 5)]);
    }
}
