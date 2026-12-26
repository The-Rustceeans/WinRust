use super::*;
#[derive(Clone, Copy, PartialEq)]
enum Part {
    Rest, // moves the window
    Pause,
    Stop,
}

#[derive(Clone, Copy)]
struct Pill {
    dpi: i32,
    pause: RECT,
    stop: RECT,
    hot: Part,
    down: Part, // where the mouse button went down
}

const NOWHERE: RECT = RECT { left: 0, top: 0, right: 0, bottom: 0 };

thread_local! {
    static PILL: Cell<Pill> = const { Cell::new(Pill { dpi: 96, pause: NOWHERE, stop: NOWHERE, hot: Part::Rest, down: Part::Rest }) };
}

pub(crate) fn stop_text() -> &'static str {
    t!("Стоп", "Stop", ar: "إيقاف", ja: "停止", pt: "Parar", zh: "停止", cs: "Zastavit", es: "Detener", de: "Stopp", fr: "Arrêter", tr: "Durdur", tw: "停止", ko: "중지", uk: "Стоп", pl: "Zatrzymaj")
}

unsafe fn font(dpi: i32) -> HFONT {
    CreateFontW(-13 * dpi / 96, 0, 0, 0, 600, 0, 0, 0, 1, 0, 0, 5, 0, wide(ui_face()).as_ptr())
}

/// The frame (none around a whole monitor: there is no room for it) and the small window, both invisible to the recording.
pub(super) unsafe fn windows(r: Rt) -> (HWND, HWND) {
    let mut mi: MONITORINFO = zeroed();
    mi.cbSize = size_of::<MONITORINFO>() as u32;
    let mon = MonitorFromRect(&RECT { left: r.0, top: r.1, right: r.2, bottom: r.3 }, MONITOR_DEFAULTTONEAREST);
    GetMonitorInfoW(mon, &mut mi);
    let (m, work) = (mi.rcMonitor, mi.rcWork);
    let (mut dpi, mut dy) = (96u32, 96u32);
    GetDpiForMonitor(mon, MDT_EFFECTIVE_DPI, &mut dpi, &mut dy);
    let dpi = dpi.max(96) as i32;
    let px = |v: i32| v * dpi / 96;

    let hi = GetModuleHandleW(null());
    let (ring_cls, pill_cls) = (wide("WinRustRecFrame"), wide("WinRustRec"));
    let mut wc: WNDCLASSW = zeroed();
    wc.hInstance = hi;
    wc.lpfnWndProc = Some(DefWindowProcW);
    wc.hbrBackground = CreateSolidBrush(BAD);
    wc.lpszClassName = ring_cls.as_ptr();
    if RegisterClassW(&wc) == 0 {
        DeleteObject(wc.hbrBackground); // the class is there since the last recording, with its own brush
    }
    wc.lpfnWndProc = Some(pill_proc);
    wc.hbrBackground = null_mut();
    wc.hCursor = LoadCursorW(null_mut(), IDC_ARROW);
    wc.lpszClassName = pill_cls.as_ptr();
    RegisterClassW(&wc);

    let ex = WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
    let mut ring = null_mut();
    if r != (m.left, m.top, m.right, m.bottom) {
        let b = px(2).max(2);
        let (w, h) = (r.2 - r.0 + 2 * b, r.3 - r.1 + 2 * b);
        ring = CreateWindowExW(ex | WS_EX_LAYERED | WS_EX_TRANSPARENT, ring_cls.as_ptr(), null(), WS_POPUP, r.0 - b, r.1 - b, w, h, null_mut(), null_mut(), hi, null());
        if !ring.is_null() {
            let (all, hole) = (CreateRectRgn(0, 0, w, h), CreateRectRgn(b, b, w - b, h - b));
            CombineRgn(all, all, hole, RGN_DIFF);
            DeleteObject(hole);
            SetWindowRgn(ring, all, 0); // the window owns the region from here on
            SetLayeredWindowAttributes(ring, 0, 255, LWA_ALPHA);
            SetWindowDisplayAffinity(ring, WDA_EXCLUDEFROMCAPTURE);
            ShowWindow(ring, SW_SHOWNOACTIVATE);
        }
    }

    // [ dot  0:00  (pause) (square Stop) ]
    let scr = GetDC(null_mut());
    let f = font(dpi);
    let old = SelectObject(scr, f);
    let (text, mut s) = (wide(stop_text()), SIZE { cx: 0, cy: 0 });
    GetTextExtentPoint32W(scr, text.as_ptr(), text.len() as i32 - 1, &mut s);
    SelectObject(scr, old);
    DeleteObject(f);
    ReleaseDC(null_mut(), scr);
    let (h, button) = (px(40), px(12 + 10 + 8 + 12) + s.cx);
    let w = px(14 + 10 + 8 + 56 + 8 + 28 + 4) + button + px(6);
    let stop = RECT { left: w - px(6) - button, top: px(6), right: w - px(6), bottom: h - px(6) };
    let pause = RECT { left: stop.left - px(4 + 28), right: stop.left - px(4), ..stop };
    PILL.set(Pill { dpi, pause, stop, hot: Part::Rest, down: Part::Rest });
    let (x, y) = plan::pill_at(r, (work.left, work.top, work.right, work.bottom), w, h, px(12));
    let pill = CreateWindowExW(ex, pill_cls.as_ptr(), null(), WS_POPUP, x, y, w, h, null_mut(), null_mut(), hi, null());
    if !pill.is_null() {
        let round: i32 = if style().square() { 1 } else { 2 };
        DwmSetWindowAttribute(pill, 33, &round as *const _ as *const _, 4); // DWMWA_WINDOW_CORNER_PREFERENCE (Windows 11)
        SetWindowDisplayAffinity(pill, WDA_EXCLUDEFROMCAPTURE);
        ShowWindow(pill, SW_SHOWNOACTIVATE);
        SetTimer(pill, 1, 250, None);
    }
    (ring, pill)
}

unsafe fn paint_pill(hw: HWND) {
    let mut ps: PAINTSTRUCT = zeroed();
    let wdc = BeginPaint(hw, &mut ps);
    let mut c: RECT = zeroed();
    GetClientRect(hw, &mut c);
    let (dc, bmp) = (CreateCompatibleDC(wdc), CreateCompatibleBitmap(wdc, c.right, c.bottom));
    let old = SelectObject(dc, bmp);
    draw_pill(dc, c, PILL.get(), TIME.load(Relaxed), PAUSED.load(Relaxed), STOP.load(Relaxed));
    BitBlt(wdc, 0, 0, c.right, c.bottom, dc, 0, 0, SRCCOPY);
    SelectObject(dc, old);
    DeleteObject(bmp);
    DeleteDC(dc);
    EndPaint(hw, &ps);
}

unsafe fn draw_pill(dc: HDC, c: RECT, pill: Pill, time: i64, paused: bool, saving: bool) {
    let px = |v: i32| v * pill.dpi / 96;
    let p = pal();
    let bg = CreateSolidBrush(p.bg);
    FillRect(dc, &c, bg);
    DeleteObject(bg);
    let f = font(pill.dpi);
    let of = SelectObject(dc, f);
    SetBkMode(dc, TRANSPARENT as i32);
    SetTextColor(dc, p.text);
    let one = DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX;
    if saving || time == 0 {
        let s = if !saving { t!("Запуск…", "Starting…", ar: "جارٍ البدء…", ja: "開始中…", pt: "Iniciando…", zh: "正在启动…", cs: "Spouštění…", es: "Iniciando…", de: "Startet…", fr: "Démarrage…", tr: "Başlatılıyor…", tw: "正在啟動…", ko: "시작 중…", uk: "Запуск…", pl: "Uruchamianie…") } else { t!("Сохранение…", "Saving…", ar: "جارٍ الحفظ…", ja: "保存中…", pt: "Salvando…", zh: "正在保存…", cs: "Ukládání…", es: "Guardando…", de: "Wird gespeichert…", fr: "Enregistrement…", tr: "Kaydediliyor…", tw: "正在儲存…", ko: "저장 중…", uk: "Збереження…", pl: "Zapisywanie…") };
        let mut tr = c;
        DrawTextW(dc, wide(s).as_ptr(), -1, &mut tr, one | DT_CENTER);
    } else {
        let d = px(10) as f32;
        mac::fill_round(dc, px(14) as f32, (c.bottom as f32 - d) / 2.0, d, d, d / 2.0, if paused { p.dim } else { BAD }, 1.0);
        let mut tr = RECT { left: px(14 + 10 + 8), top: 0, right: pill.pause.left - px(4), bottom: c.bottom };
        DrawTextW(dc, wide(&plan::time_text((time / 10_000_000) as u64)).as_ptr(), -1, &mut tr, one);
        let rad = if style().square() { 0 } else { px(6) };
        for (part, b) in [(Part::Pause, pill.pause), (Part::Stop, pill.stop)] {
            mac::fill_round(dc, b.left as f32, b.top as f32, (b.right - b.left) as f32, (b.bottom - b.top) as f32, rad as f32, if pill.hot == part { p.active } else { p.hover }, 1.0);
        }
        let icons = CreateFontW(-px(12), 0, 0, 0, 400, 0, 0, 0, 1, 0, 0, 5, 0, wide(winrust_common::style::icon_face()).as_ptr());
        SelectObject(dc, icons);
        let mut tr = pill.pause;
        DrawTextW(dc, wide(if paused { "\u{E768}" } else { "\u{E769}" }).as_ptr(), -1, &mut tr, one | DT_CENTER);
        SelectObject(dc, f);
        DeleteObject(icons);
        let b = pill.stop;
        let q = px(10);
        let top = (c.bottom - q) / 2;
        let square = CreateSolidBrush(BAD);
        FillRect(dc, &RECT { left: b.left + px(12), top, right: b.left + px(12) + q, bottom: top + q }, square);
        DeleteObject(square);
        let mut tr = RECT { left: b.left + px(12 + 8) + q, top: b.top, right: b.right, bottom: b.bottom };
        DrawTextW(dc, wide(stop_text()).as_ptr(), -1, &mut tr, one);
    }
    SelectObject(dc, of);
    DeleteObject(f);
}

/// What the point in lParam is on, counted from the corner `from`. No Pause before the first picture and after the last.
fn part_at(lp: LPARAM, from: (i32, i32)) -> Part {
    let (x, y) = ((lp & 0xffff) as i16 as i32 - from.0, (lp >> 16 & 0xffff) as i16 as i32 - from.1);
    let on = |b: RECT| x >= b.left && x < b.right && y >= b.top && y < b.bottom;
    let pill = PILL.get();
    if on(pill.stop) {
        Part::Stop
    } else if on(pill.pause) && TIME.load(Relaxed) > 0 && !STOP.load(Relaxed) {
        Part::Pause
    } else {
        Part::Rest
    }
}

#[cfg(test)]
pub(super) unsafe fn click_pause(hw: HWND) {
    let b = PILL.get().pause;
    let (x, y) = ((b.left + b.right) / 2, (b.top + b.bottom) / 2);
    let at = ((y << 16) | x) as LPARAM;
    SendMessageW(hw, WM_LBUTTONDOWN, 0, at);
    SendMessageW(hw, WM_LBUTTONUP, 0, at);
}

unsafe fn set_hot(hw: HWND, hot: Part) {
    let pill = PILL.get();
    if pill.hot != hot {
        PILL.set(Pill { hot, ..pill });
        InvalidateRect(hw, null(), 0);
    }
}

unsafe extern "system" fn pill_proc(hw: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_ERASEBKGND => return 1,
        WM_PAINT => paint_pill(hw),
        WM_TIMER => {
            InvalidateRect(hw, null(), 0);
        }
        WM_MOUSEACTIVATE => return MA_NOACTIVATE as LRESULT,
        // the rest of the window moves it
        WM_NCHITTEST => {
            let mut w: RECT = zeroed();
            GetWindowRect(hw, &mut w);
            return if part_at(lp, (w.left, w.top)) == Part::Rest { HTCAPTION as LRESULT } else { HTCLIENT as LRESULT };
        }
        WM_MOUSEMOVE => {
            set_hot(hw, part_at(lp, (0, 0)));
            let mut t = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: hw, dwHoverTime: 0 };
            TrackMouseEvent(&mut t);
        }
        WM_MOUSELEAVE => set_hot(hw, Part::Rest),
        WM_LBUTTONDOWN => PILL.set(Pill { down: part_at(lp, (0, 0)), ..PILL.get() }),
        WM_LBUTTONUP => {
            let (part, pill) = (part_at(lp, (0, 0)), PILL.get());
            PILL.set(Pill { down: Part::Rest, ..pill });
            // pressed on one button and let go on the other: neither
            match part {
                Part::Stop if pill.down == part => stop(),
                Part::Pause if pill.down == part => {
                    PAUSED.fetch_xor(true, Relaxed);
                }
                _ => {}
            }
            InvalidateRect(hw, null(), 0);
        }
        OVER => {
            DestroyWindow(hw);
        }
        WM_ENDSESSION if wp != 0 => {
            // signing out: Windows waits only for this answer, so the file has to be written before it
            stop();
            let mut m: MSG = zeroed();
            for _ in 0..80 {
                if PeekMessageW(&mut m, hw, OVER, OVER, PM_REMOVE) != 0 {
                    break;
                }
                thread::sleep(Duration::from_millis(50));
            }
            DestroyWindow(hw);
        }
        WM_DESTROY => PostQuitMessage(0),
        _ => return DefWindowProcW(hw, msg, wp, lp),
    }
    0
}
