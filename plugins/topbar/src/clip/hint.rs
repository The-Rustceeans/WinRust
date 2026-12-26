//! Non-activating confirmation, independent of tray hover and the optional preview card.
use super::*;

thread_local! { static HINT: std::cell::Cell<HWND> = const { std::cell::Cell::new(null_mut()) }; }

pub(crate) unsafe fn dismiss() {
    let old = HINT.get();
    if !old.is_null() { DestroyWindow(old); }
}

fn hint_label(saved: bool) -> &'static str {
    if saved {
        t!("Снимок сохранён", "Screenshot saved", ar: "حُفظت لقطة الشاشة", ja: "スクリーンショットを保存しました", pt: "Captura de tela salva", zh: "截图已保存", cs: "Snímek obrazovky uložen", es: "Captura de pantalla guardada", de: "Screenshot gespeichert", fr: "Capture d’écran enregistrée", tr: "Ekran görüntüsü kaydedildi", tw: "已儲存螢幕擷取畫面", ko: "스크린샷을 저장했습니다", pl: "Zapisano zrzut ekranu")
    } else {
        t!("Снимок скопирован", "Screenshot copied to clipboard", ar: "نُسخت لقطة الشاشة إلى الحافظة", ja: "スクリーンショットをクリップボードにコピーしました", pt: "Captura de tela copiada para a área de transferência", zh: "已截屏并复制到剪贴板", cs: "Snímek obrazovky zkopírován do schránky", es: "Captura de pantalla copiada al portapapeles", de: "Screenshot in die Zwischenablage kopiert", fr: "Capture d’écran copiée dans le presse-papiers", tr: "Ekran görüntüsü panoya kopyalandı", tw: "已將螢幕擷取畫面複製到剪貼簿", ko: "스크린샷을 클립보드에 복사했습니다", pl: "Skopiowano zrzut ekranu do schowka")
    }
}

pub(crate) unsafe fn show(bar: HWND, saved: bool) {
    let name = crate::wide("WinRustShotHint");
    let hi = GetModuleHandleW(null());
    let mut hw = HINT.get();
    if hw.is_null() {
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc), hInstance: hi, lpszClassName: name.as_ptr(), ..zeroed() });
        hw = CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST | WS_EX_TRANSPARENT | WS_EX_LAYERED,
            name.as_ptr(), null(), WS_POPUP, 0, 0, 0, 0, bar, null_mut(), hi, null());
        if hw.is_null() { return; }
        HINT.set(hw);
        SetLayeredWindowAttributes(hw, 0, 246, LWA_ALPHA);
    }
    let mut pt: POINT = zeroed();
    GetCursorPos(&mut pt);
    let mut info: MONITORINFO = zeroed();
    info.cbSize = size_of::<MONITORINFO>() as u32;
    GetMonitorInfoW(MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST), &mut info);
    let area = info.rcWork;
    let k = windows_sys::Win32::UI::HiDpi::GetDpiForWindow(bar) as i32;
    let h = 40 * k / 96;
    let label = crate::wide(hint_label(saved));
    let dc = CreateCompatibleDC(null_mut());
    let font = CreateFontW(-h / 3, 0, 0, 0, 500, 0, 0, 0, 1, 0, 0, 5, 0, crate::wide(ui_face()).as_ptr());
    let old = SelectObject(dc, font);
    let mut sz: SIZE = zeroed();
    GetTextExtentPoint32W(dc, label.as_ptr(), label.len().saturating_sub(1) as i32, &mut sz);
    SelectObject(dc, old);
    DeleteObject(font);
    DeleteDC(dc);
    let w = (sz.cx + 36 * k / 96).max(200 * k / 96).min(area.right - area.left - 32 * k / 96);
    SetWindowLongPtrW(hw, GWLP_USERDATA, saved as isize);
    let p = pal();
    let corner: i32 = if crate::style().square() { 1 } else { 2 };
    let dwm = windows_sys::Win32::Graphics::Dwm::DwmSetWindowAttribute(hw, 33, &corner as *const i32 as _, 4) == 0;
    if dwm {
        let _ = windows_sys::Win32::Graphics::Dwm::DwmSetWindowAttribute(hw, 34, &p.line as *const u32 as _, 4);
        SetWindowRgn(hw, null_mut(), 0);
    } else {
        SetWindowRgn(hw, if crate::style().square() { null_mut() } else { CreateRoundRectRgn(0, 0, w + 1, h + 1, h / 2, h / 2) }, 0);
    }
    SetWindowPos(hw, HWND_TOPMOST, (area.left + area.right - w) / 2, area.bottom - h * 2, w, h, SWP_NOACTIVATE | SWP_SHOWWINDOW);
    InvalidateRect(hw, null(), 0);
    SetTimer(hw, 1, 2400, None);
}

unsafe extern "system" fn proc(hw: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_TIMER => { DestroyWindow(hw); 0 }
        WM_DESTROY => { HINT.set(null_mut()); 0 }
        WM_NCHITTEST => HTTRANSPARENT as _,
        WM_PAINT => {
            let mut ps: PAINTSTRUCT = zeroed();
            let dc = BeginPaint(hw, &mut ps);
            let mut r: RECT = zeroed();
            GetClientRect(hw, &mut r);
            let p = pal();
            let bg = CreateSolidBrush(p.bg);
            FillRect(dc, &r, bg);
            DeleteObject(bg);
            let edge = CreateSolidBrush(p.line);
            FrameRect(dc, &r, edge);
            DeleteObject(edge);
            let font = CreateFontW(-r.bottom / 3, 0, 0, 0, 500, 0, 0, 0, 1, 0, 0, 5, 0, crate::wide(ui_face()).as_ptr());
            let old = SelectObject(dc, font);
            SetTextColor(dc, p.text);
            SetBkMode(dc, TRANSPARENT as i32);
            let label = hint_label(GetWindowLongPtrW(hw, GWLP_USERDATA) != 0);
            DrawTextW(dc, crate::wide(label).as_mut_ptr(), -1, &mut r, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX);
            SelectObject(dc, old);
            DeleteObject(font);
            EndPaint(hw, &ps);
            0
        }
        _ => DefWindowProcW(hw, msg, wp, lp),
    }
}
