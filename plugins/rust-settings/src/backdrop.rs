//! rust-settings: the desktop background's picture, on every display or on one of them.
use super::*;
use std::{path::{Path, PathBuf}, sync::atomic::{AtomicUsize, Ordering::Relaxed}, time::SystemTime};
use winrust_common::{live_wallpaper::{self, Live, displays}, wallpaper};

static SCREEN: AtomicUsize = AtomicUsize::new(0); // the nth display, 0 = all of them; a download sets its picture from a thread

/// The entry of the list (the displays, then "All displays") for the display `n`.
fn entry(n: usize, displays: usize) -> usize {
    if n == 0 || n > displays { displays } else { n - 1 }
}

/// The display for the entry `i` of the list.
fn display(i: usize, displays: usize) -> usize {
    if i < displays { i + 1 } else { 0 }
}

pub fn choices() -> (Vec<String>, Option<usize>) {
    (live::screen_choices().0, Some(entry(SCREEN.load(Relaxed), displays().len())))
}

pub fn pick(i: usize) {
    SCREEN.store(display(i, displays().len()), Relaxed);
}

pub fn next() {
    SCREEN.store((SCREEN.load(Relaxed) + 1) % (displays().len() + 1), Relaxed);
}

fn text() -> String {
    let (mut list, cur) = choices();
    cur.filter(|&i| i < list.len()).map(|i| list.swap_remove(i)).unwrap_or_default()
}

/// Which display the rows below act on (a picture, a color, a link); no row with a single display.
pub fn row() -> Option<Row> {
    (displays().len() > 1).then(|| Row::Cycle(t!("Экран", "Display", ja: "ディスプレイ", pt: "Tela", zh: "显示器", es: "Pantalla", de: "Bildschirm", fr: "Écran", tr: "Ekran", tw: "顯示器", ko: "디스플레이", uk: "Екран", ar: "الشاشة", it: "Schermo").into(), text, Op::PictureScreen))
}

/// The key of the chosen display; None = all of them.
pub fn chosen() -> Option<String> {
    live::key(SCREEN.load(Relaxed)).filter(|k| !k.is_empty())
}

/// The still picture of the chosen display.
pub fn still() -> (Option<PathBuf>, Option<SystemTime>) {
    chosen().map_or_else(wallpaper::stamp, |key| wallpaper::screen_stamp(&key))
}

/// What the preview box shows: the video playing on the chosen display, else its picture.
pub fn shown(playing: &Live) -> (Option<PathBuf>, Option<SystemTime>) {
    let n = SCREEN.load(Relaxed);
    live::shown(playing, if n == 0 { live::picked() } else { n }).unwrap_or_else(still)
}

/// Shows the picture `file` on the chosen display, in place of a video playing there.
pub fn set(file: &str) -> Result<(), String> {
    if let Some(key) = chosen() {
        wallpaper::set_screen(&key, Path::new(file)).map_err(|e| e.to_string())?;
        live_wallpaper::off_on(&key);
        return Ok(());
    }
    wallpaper::clear_screens().map_err(|e| e.to_string())?;
    // writes the registry value and tells the desktop (rust-explorer follows it like explorer)
    if !wallpaper::set(file) {
        return Err(std::io::Error::last_os_error().to_string());
    }
    live_wallpaper::off();
    wallpaper::end_slideshow();
    Ok(())
}

/// File-picker filter for desktop and lock screen pictures.
pub fn image_filter() -> String {
    format!("{}\0*.jpg;*.jpeg;*.png;*.bmp;*.gif;*.tif;*.tiff;*.webp;*.jfif", t!("Изображения", "Images", zh: "图片", tw: "圖片", ja: "画像", pt: "Imagens", cs: "Obrázky", es: "Imágenes", de: "Bilder", fr: "Images", tr: "Resimler", ko: "이미지", uk: "Зображення", ar: "الصور", it: "Immagini"))
}

/// Asks for a picture and shows it. Ok(false) = cancelled.
pub fn choose(owner: HWND) -> Result<bool, String> {
    let Some(file) = sys::pick_file(owner, &image_filter()) else { return Ok(false) };
    set(&file).map(|()| true)
}

#[cfg(test)]
mod tests {
    use super::{display, entry};

    #[test]
    fn all_displays_is_the_last_entry_and_every_display_has_its_own() {
        for n in 1..=4 {
            assert_eq!((entry(0, n), display(n, n)), (n, 0));
            assert!((0..n).all(|i| entry(display(i, n), n) == i));
        }
        assert_eq!(entry(3, 2), 2); // the chosen display was unplugged
    }
}
