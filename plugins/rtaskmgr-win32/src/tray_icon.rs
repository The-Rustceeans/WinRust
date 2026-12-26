//! Живой индикатор загрузки ЦП в иконке области уведомлений (трея), как в системном Диспетчере задач (#2650).
use native_windows_gui as nwg;
use std::{mem, ptr};
use winapi::{
    shared::windef::{HICON, HWND},
    um::{
        shellapi::{NIF_ICON, NIF_MESSAGE, NIF_SHOWTIP, NIF_TIP, NIM_ADD, NIM_MODIFY, NOTIFYICONDATAW, NOTIFYICONDATAW_u, NOTIFYICON_VERSION_4, Shell_NotifyIconW},
        wingdi::{BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CreateBitmap, CreateDIBSection, DIB_RGB_COLORS, DeleteObject},
        winuser::{CreateIconIndirect, DestroyIcon, GetSystemMetrics, ICONINFO, RegisterWindowMessageW, SM_CXSMICON, SM_CYSMICON, WM_USER},
    },
};

/// Совпадает с `native_windows_gui::win32::window_helper::NWG_TRAY`.
const NWG_TRAY_CALLBACK: u32 = WM_USER + 102;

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

fn rounded_percent(percent: f32) -> u8 {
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
        it: "Gestione attività (Rust) — CPU: {}%",
        pct
    )
}

fn fill_tip(buf: &mut [u16; 128], tip: &str) {
    buf.fill(0);
    let mut i = 0;
    for ch in tip.chars() {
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

fn tray_icon_size() -> usize {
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
        fill_tip(&mut nid.szTip, t);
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
    fill_tip(&mut nid.szTip, tip);
    unsafe { Shell_NotifyIconW(NIM_ADD, &mut nid) != 0 }
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct MeterState {
    size: usize,
    filled_rows: usize,
    rounded_pct: u8,
    lang: winrust_common::Lang,
}

/// Управляет динамическим `HICON` индикатора ЦП в трее без утечек USER/GDI-дескрипторов.
pub struct TrayCpuMeter {
    icon: Option<HICON>,
    last: Option<MeterState>,
}

impl TrayCpuMeter {
    pub fn new() -> Self {
        Self { icon: None, last: None }
    }

    /// Обновляет иконку и подсказку в трее, если изменилась высота шкалы, процент или язык.
    pub fn update(&mut self, tray: &nwg::TrayNotification, fallback_icon: HICON, cpu_pct: f32) {
        self.sync(tray, fallback_icon, cpu_pct, false);
    }

    /// Повторно регистрирует значок после перезапуска панели задач (`TaskbarCreated`).
    pub fn restore(&mut self, tray: &nwg::TrayNotification, fallback_icon: HICON, cpu_pct: f32) {
        self.last = None;
        self.sync(tray, fallback_icon, cpu_pct, true);
    }

    fn sync(&mut self, tray: &nwg::TrayNotification, fallback_icon: HICON, cpu_pct: f32, force_add: bool) {
        let Some(hwnd) = tray.handle.tray() else { return };
        let size = tray_icon_size();
        let state = MeterState {
            size,
            filled_rows: cpu_meter_rows(cpu_pct, size.saturating_sub(2)),
            rounded_pct: rounded_percent(cpu_pct),
            lang: lang!(),
        };
        if !force_add && self.last == Some(state) && self.icon.is_some() {
            return;
        }
        let icon_changed = force_add || self.icon.is_none() || self.last.is_none_or(|l| l.size != state.size || l.filled_rows != state.filled_rows);
        let tip_changed = force_add || self.last.is_none_or(|l| l.rounded_pct != state.rounded_pct || l.lang != state.lang);
        let tip = tray_tooltip(cpu_pct);
        let new_icon = if icon_changed { create_cpu_meter_icon(size, cpu_pct) } else { None };
        let active_icon = new_icon.or(self.icon).unwrap_or(fallback_icon);

        let ok = if force_add {
            !active_icon.is_null() && notify_add(hwnd, active_icon, &tip)
        } else {
            notify_modify(hwnd, new_icon, tip_changed.then_some(tip.as_str()))
                || (!active_icon.is_null() && notify_add(hwnd, active_icon, &tip))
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
}

impl Drop for TrayCpuMeter {
    fn drop(&mut self) {
        if let Some(icon) = self.icon.take() {
            unsafe { DestroyIcon(icon) };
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
        assert_eq!(cpu_meter_rows(f32::INFINITY, 14), 0); // non-finite clamped safely to 0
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
        fill_tip(&mut buf, &long);
        assert_eq!(buf[127], 0);
        let len = buf.iter().position(|&c| c == 0).unwrap();
        assert!(len <= 127);
        assert!(String::from_utf16(&buf[..len]).is_ok());
    }

    #[test]
    fn create_icon_and_drop_smoke_test() {
        use winapi::um::{
            wingdi::{CreateCompatibleDC, DeleteDC, SelectObject},
            winuser::{DrawIconEx, GetIconInfo},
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
        }

        // Проверяем освобождение через Drop у TrayCpuMeter.
        let meter = TrayCpuMeter { icon: Some(icon), last: None };
        drop(meter);
        let icon32 = create_cpu_meter_icon(32, 100.0).expect("valid 32x32 HICON");
        drop(TrayCpuMeter { icon: Some(icon32), last: None });
    }
}
