//! rust-explorer: a picture as the desktop background, on every screen or on one.

use super::*;

/// A picture Windows can show as the wallpaper.
pub(crate) fn is_wallpaper_image(p: &Path) -> bool {
    p.is_file() && p.extension().is_some_and(|e| matches!(e.to_string_lossy().to_lowercase().as_str(), "jpg" | "jpeg" | "png" | "bmp" | "gif" | "tif" | "tiff" | "jfif" | "heic" | "webp"))
}

pub(crate) fn set_wallpaper(h: HWND, p: &Path) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{SystemParametersInfoW, SPI_SETDESKWALLPAPER, SPIF_SENDCHANGE, SPIF_UPDATEINIFILE};
    let ok = unsafe { SystemParametersInfoW(SPI_SETDESKWALLPAPER, 0, w(&p.to_string_lossy()).as_ptr() as _, SPIF_UPDATEINIFILE | SPIF_SENDCHANGE) } != 0;
    if ok {
        winrust_common::live_wallpaper::off();
        winrust_common::wallpaper::end_slideshow();
        if let Err(e) = winrust_common::wallpaper::clear_screens() { warn(h, &e.to_string()); } // on every screen
    } else { warn(h, &std::io::Error::last_os_error().to_string()); }
}

/// The picture for one screen only; the desktop sees the change on its next look (follow_wallpaper).
pub(crate) fn set_screen_wallpaper(h: HWND, screen: usize, p: &Path) {
    let Some(d) = winrust_common::live_wallpaper::displays().into_iter().nth(screen).filter(|d| !d.key.is_empty()) else { return };
    match winrust_common::wallpaper::set_screen(&d.key, p) {
        Ok(()) => winrust_common::live_wallpaper::off_on(&d.key),
        Err(e) => warn(h, &e.to_string()),
    }
}

/// The menu's items that give a picture to one screen, numbered as in Settings; none with a single screen.
pub(crate) fn screen_wallpaper_items() -> Vec<(u32, String)> {
    let v = winrust_common::live_wallpaper::displays();
    if v.len() < 2 { return Vec::new(); }
    v.iter().enumerate().take(WALLPAPER_SCREENS).filter(|(_, d)| !d.key.is_empty()).map(|(i, d)| {
        let n = i + 1;
        let label = if (d.rect.0, d.rect.1) == (0, 0) {
            tf!("Сделать фоном только экрана {} (основной)", "Set as background on screen {} only (main)", ja: "ディスプレイ {} (メイン) だけの背景に設定", pt: "Definir como plano de fundo só da tela {} (principal)", zh: "仅设为显示器 {}（主）的背景", es: "Establecer como fondo solo de la pantalla {} (principal)", de: "Nur auf Bildschirm {} (Hauptbildschirm) als Hintergrund festlegen", fr: "Définir comme fond de l’écran {} seulement (principal)", tr: "Yalnızca {} numaralı ekranın (ana) arka planı yap", tw: "僅設為顯示器 {}（主要）的背景", ko: "디스플레이 {}(주)에만 배경으로 설정", uk: "Зробити тлом лише екрана {} (основний)", ar: "تعيين كخلفية للشاشة {} فقط (الرئيسية)", it: "Imposta come sfondo solo sullo schermo {} (principale)", n)
        } else {
            tf!("Сделать фоном только экрана {}", "Set as background on screen {} only", ja: "ディスプレイ {} だけの背景に設定", pt: "Definir como plano de fundo só da tela {}", zh: "仅设为显示器 {} 的背景", es: "Establecer como fondo solo de la pantalla {}", de: "Nur auf Bildschirm {} als Hintergrund festlegen", fr: "Définir comme fond de l’écran {} seulement", tr: "Yalnızca {} numaralı ekranın arka planı yap", tw: "僅設為顯示器 {} 的背景", ko: "디스플레이 {}에만 배경으로 설정", uk: "Зробити тлом лише екрана {}", ar: "تعيين كخلفية للشاشة {} فقط", it: "Imposta come sfondo solo sullo schermo {}", n)
        };
        (MENU_WALLPAPER_SCREEN + i as u32, label)
    }).collect()
}
