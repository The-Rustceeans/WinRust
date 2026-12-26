//! topbar: Dynamic Island media watcher, notifications, and HUD announcements.

use super::*;

/// Creates the window once (on the bar's thread) and shows or hides it for the setting. Safe to call any time.
pub(crate) unsafe fn update() {
    if !on() {
        ST.with_borrow_mut(|s| (s.pinned, s.hover) = (false, false));
        agent::CAN_SHOW.store(false, Relaxed);
    } else if agent::hooks::installed() {
        agent::pipe::serve(card::changed);
    }
    if ST.with_borrow(|s| s.hwnd.is_null()) {
        if !on() && !hud_on() && ST.with_borrow(|s| s.hud.is_none()) {
            return; // nothing to make until it is switched on
        }
        let hi = GetModuleHandleW(null());
        let class = wide(CLASS);
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc), hInstance: hi, hCursor: LoadCursorW(null_mut(), IDC_ARROW), lpszClassName: class.as_ptr(), ..zeroed() });
        // click-through until it is opened: at rest and while it shows a change it must never take a click
        let ex = WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_LAYERED | WS_EX_TRANSPARENT;
        let h = CreateWindowExW(ex, class.as_ptr(), null(), WS_POPUP, 0, 0, 1, 1, null_mut(), null_mut(), hi, null());
        if h.is_null() {
            return;
        }
        let start = if winrust_common::motion::enabled() {
            (NUB.0 * 0.5, 2.0) // grows in from a dot
        } else {
            dims(target(false, false, rest_mode(), false, covered(), false), false, false)
        };
        ST.with_borrow_mut(|s| {
            s.hwnd = h;
            HWND_ISL.store(h as isize, Relaxed);
            (s.w, s.h) = start;
        });
    }
    if on() || hud_on() {
        poll_media();
        watch_media();
    }
    let h = ST.with_borrow_mut(|s| {
        s.dirty = true;
        s.hwnd
    });
    screens::sync(h);
    SetTimer(h, TIMER, FRAME_MS, None); // step() fades it in or out and slows the timer when it rests
}

/// Reads the media session on a worker thread (WinRT calls wait); one at a time.
pub(super) fn poll_media() {
    crate::shared::spawn_one(&POLLING, crate::quick::read_media);
}

/// Windows' media events: a new track, play / pause, or another player taking over are read and shown at once
/// (the poll alone showed them up to a second and a half late). The handlers run on WinRT's threads.
pub(super) fn watch_media() {
    static WATCHING: AtomicBool = AtomicBool::new(false);
    if WATCHING.swap(true, Relaxed) {
        return;
    }
    let started = crate::shared::spawn(|| {
        use windows::Foundation::TypedEventHandler;
        use windows::Media::Control::{GlobalSystemMediaTransportControlsSession as Session, GlobalSystemMediaTransportControlsSessionManager as Manager};
        unsafe {
            let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED);
        }
        let Ok(mgr) = Manager::RequestAsync().and_then(|a| a.join()) else {
            WATCHING.store(false, Relaxed);
            return; // the poll still works
        };
        fn refresh() {
            crate::quick::read_media();
            let h = HWND_ISL.load(Relaxed) as HWND;
            if !h.is_null() {
                unsafe { PostMessageW(h, WM_MEDIA, 0, 0) };
            }
        }
        // the session whose events we hear, with its two tokens; swapped when another player becomes current
        static CUR: std::sync::Mutex<Option<(Session, i64, i64)>> = std::sync::Mutex::new(None);
        fn hook(m: &Manager) {
            let mut cur = CUR.lock().unwrap();
            if let Some((old, a, b)) = cur.take() {
                let _ = old.RemoveMediaPropertiesChanged(a);
                let _ = old.RemovePlaybackInfoChanged(b);
            }
            if let Some(s) = crate::quick::preferred_session(m) {
                let a = s.MediaPropertiesChanged(&TypedEventHandler::new(|_, _| {
                    refresh();
                    Ok(())
                }));
                let b = s.PlaybackInfoChanged(&TypedEventHandler::new(|_, _| {
                    refresh();
                    Ok(())
                }));
                *cur = Some((s, a.unwrap_or(0), b.unwrap_or(0)));
            }
        }
        hook(&mgr);
        let _ = mgr.CurrentSessionChanged(&TypedEventHandler::new(|m: windows::core::Ref<Manager>, _| {
            if let Some(m) = m.as_ref() {
                hook(m);
            }
            refresh();
            Ok(())
        }));
        loop {
            std::thread::park(); // keeps the manager, and with it the subscription, alive
            let _ = &mgr;
        }
    });
    if !started {
        WATCHING.store(false, Relaxed);
    }
}

/// A maximized window is under the island (on this screen, in front). Our own menus and the bar do not count:
/// the answer stays what it was while one of them has the focus.
pub(super) unsafe fn covered() -> bool {
    thread_local! { static LAST: Cell<bool> = const { Cell::new(false) }; }
    let fg = GetForegroundWindow();
    let mut pid = 0;
    GetWindowThreadProcessId(fg, &mut pid);
    if fg.is_null() || pid == std::process::id() {
        return LAST.get();
    }
    let mut r: RECT = zeroed();
    GetWindowRect(fg, &mut r);
    let cx = crate::barmon::left() + crate::barmon::width() / 2;
    let v = IsZoomed(fg) != 0 && r.left <= cx && r.right > cx && r.top <= top_y() && r.bottom > top_y() + sc(16);
    LAST.set(v);
    v
}

/// A change shown on the bar thread when alerts are enabled.
pub(super) fn announce(glyph: &'static str, text: &str, ms: u64) {
    if !alerting() {
        return;
    }
    let h = ST.with_borrow_mut(|s| {
        if !s.hwnd.is_null() {
            s.flash(glyph, text.to_string(), -1, ms);
        }
        s.hwnd
    });
    if !h.is_null() {
        unsafe { SetTimer(h, TIMER, FRAME_MS, None) };
    }
}

/// A reminder fell due.
pub(crate) fn remind(text: &str) {
    announce(G_BELL, text, 6000);
}

/// A notification came in (the bar shows them itself when Explorer is not there to).
pub(crate) fn note(app: &str, text: &str) {
    let line = if text.is_empty() { app.to_string() } else { format!("{app}: {}", text.lines().next().unwrap_or("")) };
    announce(G_BELL, &line, 4000);
}

/// Shows a brightness level in the Dynamic Island HUD when alerts are enabled.
pub(crate) fn brightness(level: i32) {
    if !alerting() {
        return;
    }
    let level = level.clamp(0, 100);
    let h = ST.with_borrow_mut(|s| {
        if !s.hwnd.is_null() && !(s.hover || s.pinned) {
            s.bright = Some(level);
            s.answer(G_SUN, String::new(), level, 1600);
        }
        s.hwnd
    });
    if !h.is_null() {
        unsafe { SetTimer(h, TIMER, FRAME_MS, None) };
    }
}

/// From the keyboard hook's thread: a volume key (0) or a lock key went down.
pub(crate) fn keys(kind: usize) {
    let h = HWND_ISL.load(Relaxed) as HWND;
    if !h.is_null() {
        unsafe { PostMessageW(h, WM_KEYS, kind, 0) };
    }
}

pub(super) fn vol_glyph(pct: i32) -> &'static str {
    match pct {
        0 => "\u{E992}",
        1..=33 => "\u{E993}",
        34..=66 => "\u{E994}",
        _ => "\u{E995}",
    }
}

/// Says that Caps, Num or Scroll Lock changed.
pub(super) unsafe fn lock_state(h: HWND, wp: WPARAM, lp: LPARAM) {
    if hud_on() {
        let msg = match (wp as u16, lp != 0) {
            (VK_SCROLL, true) => t!("Scroll Lock включён", "Scroll Lock on", ar: "Scroll Lock يعمل", zh: "滚动锁定已开", tw: "捲動鎖定已開啟", ja: "Scroll Lock オン", pt: "Scroll Lock ativado", cs: "Scroll Lock zapnutý", es: "Bloq Despl activado", de: "Rollen ein", fr: "Arrêt défil. activé", tr: "Scroll Lock açık", ko: "Scroll Lock 켜짐", uk: "Scroll Lock увімкнено"),
            (VK_SCROLL, false) => t!("Scroll Lock выключен", "Scroll Lock off", ar: "Scroll Lock متوقف", zh: "滚动锁定已关", tw: "捲動鎖定已關閉", ja: "Scroll Lock オフ", pt: "Scroll Lock desativado", cs: "Scroll Lock vypnutý", es: "Bloq Despl desactivado", de: "Rollen aus", fr: "Arrêt défil. désactivé", tr: "Scroll Lock kapalı", ko: "Scroll Lock 꺼짐", uk: "Scroll Lock вимкнено"),
            (VK_NUMLOCK, true) => t!("Num Lock включён", "Num Lock on", ar: "Num Lock يعمل", zh: "数字锁定已开", es: "Bloq Num activado", tw: "Num Lock 已開啟", uk: "Num Lock увімкнено", fr: "Verr. num. activé", de: "Num-Taste ein", tr: "Num Lock açık"),
            (VK_NUMLOCK, false) => t!("Num Lock выключен", "Num Lock off", ar: "Num Lock متوقف", zh: "数字锁定已关", es: "Bloq Num desactivado", tw: "Num Lock 已關閉", uk: "Num Lock вимкнено", fr: "Verr. num. désactivé", de: "Num-Taste aus", tr: "Num Lock kapalı"),
            (_, true) => t!("Caps Lock включён", "Caps Lock on", ar: "Caps Lock يعمل", zh: "大写锁定已开启", es: "Bloq Mayús activado", tw: "Caps Lock 已開啟", uk: "Caps Lock увімкнено", fr: "Verr. maj. activé", de: "Feststelltaste ein", tr: "Caps Lock açık"),
            (_, false) => t!("Caps Lock выключен", "Caps Lock off", ar: "Caps Lock متوقف", zh: "大写锁定已关闭", es: "Bloq Mayús desactivado", tw: "Caps Lock 已關閉", uk: "Caps Lock вимкнено", fr: "Verr. maj. désactivé", de: "Feststelltaste aus", tr: "Caps Lock kapalı"),
        };
        ST.with_borrow_mut(|s| s.answer(G_KEYS, msg.to_string(), -1, 1500));
        SetTimer(h, TIMER, FRAME_MS, None);
    }
}
