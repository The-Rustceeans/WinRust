//! Живой индикатор загрузки ЦП в иконке области уведомлений (трея), как в системном Диспетчере задач (#2650).
//! Все вызовы `Shell_NotifyIconW` идут в отдельном фоновом потоке с объединением обновлений, чтобы зависший
//! `explorer.exe` / `Shell_TrayWnd` не блокировал UI-поток диспетчера задач (#3201).
use native_windows_gui as nwg;
use std::{mem, ptr, time::Duration};
use winapi::{
    shared::windef::HICON,
    um::{
        wingdi::{BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CreateBitmap, CreateDIBSection, DIB_RGB_COLORS, DeleteObject},
        winuser::{CreateIconIndirect, GetSystemMetrics, ICONINFO, RegisterWindowMessageW, SM_CXSMICON, SM_CYSMICON},
    },
};

mod worker;

// Цвета в формате BGRA (все пиксели полностью непрозрачны: A = 255).
const BORDER: [u8; 4] = [0x78, 0x70, 0x68, 0xFF]; // #687078 — нейтральная рамка, заметна на светлой и тёмной панели
const BG_DARK: [u8; 4] = [0x14, 0x11, 0x0E, 0xFF]; // #0E1114 — тёмный фон шкалы
const BG_GRID: [u8; 4] = [0x1C, 0x19, 0x16, 0xFF]; // #16191C — еле заметная сетка на пустой части
const BAR_BRIGHT: [u8; 4] = [0x48, 0xDC, 0x1E, 0xFF]; // #1EDC48 — классический зелёный индикатор
const BAR_SCAN: [u8; 4] = [0x38, 0xB8, 0x12, 0xFF]; // #12B838 — более тёмная строка для читаемой сегментации
const BAR_TOP: [u8; 4] = [0x6A, 0xF2, 0x3C, 0xFF]; // #3CF26A — яркая верхняя кромка уровня

fn clamp_percent(percent: f32) -> f32 {
    if percent.is_finite() { percent.clamp(0.0, 100.0) } else { 0.0 }
}

pub(super) fn rounded_percent(percent: f32) -> u8 {
    clamp_percent(percent).round() as u8
}

/// Переводит загрузку ЦП (0..=100%) в число закрашенных строк пикселей шкалы (`0..=inner_height`).
/// При `percent >= 1.0` подсвечивается минимум 1 строка, чтобы малая нагрузка была видна.
pub(crate) fn cpu_meter_rows(percent: f32, inner_height: usize) -> usize {
    if inner_height == 0 || !percent.is_finite() || percent <= 0.0 {
        return 0;
    }
    let p = percent.clamp(0.0, 100.0);
    let rows = ((p / 100.0) * inner_height as f32).round() as usize;
    if p >= 1.0 {
        rows.clamp(1, inner_height)
    } else {
        rows.min(inner_height)
    }
}

/// Рисует иконку индикатора ЦП размером `size × size` в 32-битном формате BGRA (сверху вниз).
pub(crate) fn render_cpu_meter_bgra(size: usize, percent: f32) -> Vec<u8> {
    if size == 0 {
        return Vec::new();
    }
    let inner_h = size.saturating_sub(2);
    let filled = cpu_meter_rows(percent, inner_h);
    let (bar_l, bar_r) = if size >= 6 { (2, size - 2) } else { (1, size.saturating_sub(1)) };
    let mut buf = vec![0u8; size * size * 4];
    for y in 0..size {
        let on_y_border = y == 0 || y + 1 == size;
        let row_from_bottom = if on_y_border { 0 } else { (size - 2) - y };
        let row_filled = !on_y_border && row_from_bottom < filled;
        for x in 0..size {
            let px = if on_y_border || x == 0 || x + 1 == size {
                BORDER
            } else if x >= bar_l && x < bar_r {
                if row_filled {
                    if row_from_bottom + 1 == filled { BAR_TOP } else if row_from_bottom % 2 == 0 { BAR_BRIGHT } else { BAR_SCAN }
                } else if row_from_bottom % 2 == 1 {
                    BG_GRID
                } else {
                    BG_DARK
                }
            } else {
                BG_DARK
            };
            let off = (y * size + x) * 4;
            buf[off..off + 4].copy_from_slice(&px);
        }
    }
    buf
}

/// Локализованная подсказка значка в трее с текущей загрузкой ЦП.
pub(crate) fn tray_tooltip(cpu_pct: f32) -> String {
    let pct = rounded_percent(cpu_pct);
    tf!(
        "Диспетчер задач (Rust) — ЦП: {}%",
        "Task Manager (Rust) — CPU: {}%",
        ja: "タスク マネージャー (Rust) — CPU: {}%",
        pt: "Gerenciador de Tarefas (Rust) — CPU: {}%",
        zh: "任务管理器（Rust）— CPU：{}%",
        cs: "Správce úloh (Rust) — CPU: {}%",
        es: "Administrador de tareas (Rust) — CPU: {}%",
        de: "Task-Manager (Rust) — CPU: {}%",
        fr: "Gestionnaire des tâches (Rust) — Processeur : {} %",
        tr: "Görev Yöneticisi (Rust) — CPU: %{}",
        tw: "工作管理員（Rust）— CPU：{}%",
        ko: "작업 관리자 (Rust) — CPU: {}%",
        uk: "Диспетчер завдань (Rust) — ЦП: {}%",
        pct
    )
}

pub(super) fn fill_wide(buf: &mut [u16], text: &str) {
    buf.fill(0);
    if buf.is_empty() {
        return;
    }
    let mut i = 0;
    for ch in text.chars() {
        let mut tmp = [0u16; 2];
        let enc = ch.encode_utf16(&mut tmp);
        if i + enc.len() >= buf.len() {
            break;
        }
        buf[i..i + enc.len()].copy_from_slice(enc);
        i += enc.len();
    }
}

/// Сообщение `TaskbarCreated`, которое рассылает проводник или topbar при перезапуске панели задач.
pub(crate) fn taskbar_created_message() -> u32 {
    let name: Vec<u16> = "TaskbarCreated\0".encode_utf16().collect();
    unsafe { RegisterWindowMessageW(name.as_ptr()) }
}

pub(super) fn tray_icon_size() -> usize {
    let (cx, cy) = unsafe { (GetSystemMetrics(SM_CXSMICON), GetSystemMetrics(SM_CYSMICON)) };
    let side = cx.max(cy);
    if side <= 0 { 16 } else { (side as usize).clamp(16, 64) }
}

/// Создаёт Win32 `HICON` индикатора ЦП. Временные GDI-битмапы освобождаются сразу.
pub(crate) fn create_cpu_meter_icon(size: usize, percent: f32) -> Option<HICON> {
    let bgra = render_cpu_meter_bgra(size, percent);
    unsafe { create_hicon_from_bgra(size, &bgra) }
}

unsafe fn create_hicon_from_bgra(size: usize, bgra: &[u8]) -> Option<HICON> {
    if size == 0 || bgra.len() != size * size * 4 {
        return None;
    }
    let mut bmi: BITMAPINFO = unsafe { mem::zeroed() };
    bmi.bmiHeader.biSize = mem::size_of::<BITMAPINFOHEADER>() as u32;
    bmi.bmiHeader.biWidth = size as i32;
    bmi.bmiHeader.biHeight = -(size as i32); // сверху вниз: строка 0 — верх иконки
    bmi.bmiHeader.biPlanes = 1;
    bmi.bmiHeader.biBitCount = 32;
    bmi.bmiHeader.biCompression = BI_RGB;

    let mut bits: *mut winapi::ctypes::c_void = ptr::null_mut();
    let color_bmp = unsafe { CreateDIBSection(ptr::null_mut(), &bmi, DIB_RGB_COLORS, &mut bits, ptr::null_mut(), 0) };
    if color_bmp.is_null() || bits.is_null() {
        if !color_bmp.is_null() {
            unsafe { DeleteObject(color_bmp as _) };
        }
        return None;
    }
    unsafe { ptr::copy_nonoverlapping(bgra.as_ptr(), bits as *mut u8, bgra.len()) };

    // 1-битная маска: строки выровнены по 16 бит (WORD), нули = полностью непрозрачно.
    let mask_stride = size.div_ceil(16) * 2;
    let mask = vec![0u8; mask_stride * size];
    let mask_bmp = unsafe { CreateBitmap(size as i32, size as i32, 1, 1, mask.as_ptr().cast()) };
    if mask_bmp.is_null() {
        unsafe { DeleteObject(color_bmp as _) };
        return None;
    }

    let mut ii = ICONINFO { fIcon: 1, xHotspot: 0, yHotspot: 0, hbmMask: mask_bmp, hbmColor: color_bmp };
    let icon = unsafe { CreateIconIndirect(&mut ii) };
    unsafe {
        DeleteObject(color_bmp as _);
        DeleteObject(mask_bmp as _);
    }
    (!icon.is_null()).then_some(icon)
}

/// Управляет динамическим `HICON` индикатора ЦП в трее из фонового потока, не блокируя UI-поток на `Shell_NotifyIconW`.
pub struct TrayCpuMeter {
    worker: Option<worker::TrayWorker>,
}

impl TrayCpuMeter {
    pub fn new() -> Self {
        Self { worker: None }
    }

    fn ensure_worker(&mut self) -> &worker::TrayWorker {
        self.worker.get_or_insert_with(worker::TrayWorker::spawn)
    }

    /// Ставит обновление иконки и подсказки в трее в очередь фонового потока (не блокирует UI).
    pub fn update(&mut self, tray: &nwg::TrayNotification, cpu_pct: f32) {
        let Some(hwnd) = tray.handle.tray() else { return };
        let lang = lang!();
        self.ensure_worker().enqueue_meter(worker::MeterJob { hwnd: hwnd as usize, cpu_pct, lang, force_add: false });
    }

    /// Повторно регистрирует значок после перезапуска панели задач (`TaskbarCreated`) в фоновом потоке.
    pub fn restore(&mut self, tray: &nwg::TrayNotification, cpu_pct: f32) {
        let Some(hwnd) = tray.handle.tray() else { return };
        let lang = lang!();
        self.ensure_worker().enqueue_meter(worker::MeterJob { hwnd: hwnd as usize, cpu_pct, lang, force_add: true });
    }

    /// Показывает уведомление в трее (`NIF_INFO`) через фоновый поток, не блокируя UI.
    pub fn notify(&mut self, tray: &nwg::TrayNotification, title: &str, body: &str) {
        let Some(hwnd) = tray.handle.tray() else { return };
        self.ensure_worker().enqueue_notice(worker::NoticeJob { hwnd: hwnd as usize, title: title.into(), body: body.into() });
    }

    /// Останавливает фоновые обновления и убирает значок из трея с ограниченным ожиданием при выходе.
    pub fn close(&mut self, tray: &nwg::TrayNotification) {
        let hwnd = tray.handle.tray().map(|h| h as usize);
        if let Some(w) = self.worker.take() {
            w.close(hwnd, Duration::from_millis(50));
        } else if let Some(h) = hwnd {
            let w = worker::TrayWorker::spawn();
            w.close(Some(h), Duration::from_millis(50));
        }
    }
}

impl Drop for TrayCpuMeter {
    fn drop(&mut self) {
        if let Some(w) = self.worker.take() {
            w.close(None, Duration::ZERO);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn px(buf: &[u8], size: usize, x: usize, y: usize) -> [u8; 4] {
        let off = (y * size + x) * 4;
        [buf[off], buf[off + 1], buf[off + 2], buf[off + 3]]
    }

    fn is_green(p: [u8; 4]) -> bool {
        p[1] >= 150 && p[1] > p[2].saturating_add(80) && p[1] > p[0].saturating_add(80)
    }

    #[test]
    fn cpu_meter_rows_edge_cases() {
        assert_eq!(cpu_meter_rows(0.0, 14), 0);
        assert_eq!(cpu_meter_rows(0.4, 14), 0);
        assert_eq!(cpu_meter_rows(1.0, 14), 1);
        assert_eq!(cpu_meter_rows(50.0, 14), 7);
        assert_eq!(cpu_meter_rows(100.0, 14), 14);
        assert_eq!(cpu_meter_rows(f32::NAN, 14), 0);
        assert_eq!(cpu_meter_rows(-5.0, 14), 0);
        assert_eq!(cpu_meter_rows(f32::NEG_INFINITY, 14), 0);
        assert_eq!(cpu_meter_rows(150.0, 14), 14);
        assert_eq!(cpu_meter_rows(f32::INFINITY, 14), 0);
        assert_eq!(cpu_meter_rows(50.0, 0), 0);
        assert_eq!(cpu_meter_rows(1.0, 12), 1);
        assert_eq!(cpu_meter_rows(50.0, 12), 6);
        assert_eq!(cpu_meter_rows(100.0, 12), 12);
    }

    #[test]
    fn render_cpu_meter_bgra_sizes_border_alpha_and_levels() {
        assert!(render_cpu_meter_bgra(0, 50.0).is_empty());

        for size in [16usize, 20, 24, 32] {
            let empty = render_cpu_meter_bgra(size, 0.0);
            assert_eq!(empty.len(), size * size * 4);
            assert!(empty.chunks_exact(4).all(|c| c[3] == 255), "all pixels must be opaque");
            for i in 0..size {
                assert_eq!(px(&empty, size, i, 0), BORDER);
                assert_eq!(px(&empty, size, i, size - 1), BORDER);
                assert_eq!(px(&empty, size, 0, i), BORDER);
                assert_eq!(px(&empty, size, size - 1, i), BORDER);
            }
            let green_empty = empty.chunks_exact(4).filter(|c| is_green([c[0], c[1], c[2], c[3]])).count();
            assert_eq!(green_empty, 0, "0% must have 0 green fill pixels");

            let full = render_cpu_meter_bgra(size, 100.0);
            for y in 1..size - 1 {
                let row_has_green = (1..size - 1).any(|x| is_green(px(&full, size, x, y)));
                assert!(row_has_green, "100% must fill interior row {y} at size {size}");
            }

            let half = render_cpu_meter_bgra(size, 50.0);
            let mid = 1 + (size - 2) / 2;
            for y in 1..mid {
                let row_has_green = (1..size - 1).any(|x| is_green(px(&half, size, x, y)));
                assert!(!row_has_green, "50% must leave top-half row {y} dark at size {size}");
            }
            for y in mid..size - 1 {
                let row_has_green = (1..size - 1).any(|x| is_green(px(&half, size, x, y)));
                assert!(row_has_green, "50% must fill bottom-half row {y} at size {size}");
            }
        }
    }

    #[test]
    fn tray_tooltip_formats_and_clamps() {
        assert_eq!(tray_tooltip(0.0), "Диспетчер задач (Rust) — ЦП: 0%");
        assert_eq!(tray_tooltip(42.6), "Диспетчер задач (Rust) — ЦП: 43%");
        assert_eq!(tray_tooltip(100.0), "Диспетчер задач (Rust) — ЦП: 100%");
        assert_eq!(tray_tooltip(f32::NAN), "Диспетчер задач (Rust) — ЦП: 0%");
        assert_eq!(tray_tooltip(-5.0), "Диспетчер задач (Rust) — ЦП: 0%");
        assert_eq!(tray_tooltip(150.0), "Диспетчер задач (Rust) — ЦП: 100%");
    }

    #[test]
    fn fill_tip_truncates_with_null_terminator() {
        let mut buf = [1u16; 128];
        let long = "😀".repeat(100); // surrogate pairs must not be split
        fill_wide(&mut buf, &long);
        assert_eq!(buf[127], 0);
        let len = buf.iter().position(|&c| c == 0).unwrap();
        assert!(len <= 127);
        assert!(String::from_utf16(&buf[..len]).is_ok());
    }

    #[test]
    fn create_icon_and_drop_smoke_test() {
        use winapi::um::{
            wingdi::{CreateCompatibleDC, DeleteDC, SelectObject},
            winuser::{DestroyIcon, DrawIconEx, GetIconInfo},
        };
        const DI_NORMAL: u32 = 0x0003;

        let icon = create_cpu_meter_icon(16, 50.0).expect("valid 16x16 HICON");
        assert!(!icon.is_null());

        // Проверяем, что Win32 корректно принимает HICON и рисует шкалу в нижней половине (не перевёрнуто).
        unsafe {
            let mut info: ICONINFO = mem::zeroed();
            assert_ne!(GetIconInfo(icon, &mut info), 0);
            assert!(!info.hbmColor.is_null() && !info.hbmMask.is_null());
            DeleteObject(info.hbmColor as _);
            DeleteObject(info.hbmMask as _);

            let mut bmi: BITMAPINFO = mem::zeroed();
            bmi.bmiHeader.biSize = mem::size_of::<BITMAPINFOHEADER>() as u32;
            bmi.bmiHeader.biWidth = 16;
            bmi.bmiHeader.biHeight = -16;
            bmi.bmiHeader.biPlanes = 1;
            bmi.bmiHeader.biBitCount = 32;
            bmi.bmiHeader.biCompression = BI_RGB;
            let mut bits: *mut winapi::ctypes::c_void = ptr::null_mut();
            let dc = CreateCompatibleDC(ptr::null_mut());
            let bmp = CreateDIBSection(dc, &bmi, DIB_RGB_COLORS, &mut bits, ptr::null_mut(), 0);
            assert!(!dc.is_null() && !bmp.is_null() && !bits.is_null());
            let old = SelectObject(dc, bmp as _);
            assert_ne!(DrawIconEx(dc, 0, 0, icon, 16, 16, 0, ptr::null_mut(), DI_NORMAL), 0);
            let out = std::slice::from_raw_parts(bits as *const u8, 16 * 16 * 4);
            assert!(!is_green(px(out, 16, 8, 3)), "top interior must be dark at 50%");
            assert!(is_green(px(out, 16, 8, 12)), "bottom interior must be green at 50%");
            SelectObject(dc, old);
            DeleteObject(bmp as _);
            DeleteDC(dc);
            DestroyIcon(icon);
        }

        let icon32 = create_cpu_meter_icon(32, 100.0).expect("valid 32x32 HICON");
        unsafe { DestroyIcon(icon32) };
    }
}
