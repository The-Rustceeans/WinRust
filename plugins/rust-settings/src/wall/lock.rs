//! Lock screen wallpaper via WinRT `Windows.System.UserProfile.LockScreen`.
//! Works on Windows 10 & Windows 11 Home/Pro without admin rights or Explorer/Store Settings.

use super::image::image_kind;
use crate::*;
use std::{
    io::Read,
    path::{Path, PathBuf},
    sync::{
        Mutex,
        atomic::{AtomicBool, Ordering::SeqCst},
    },
};
use windows::{
    Storage::StorageFile,
    System::UserProfile::LockScreen,
    Win32::System::WinRT::{RO_INIT_MULTITHREADED, RoInitialize, RoUninitialize},
    core::HSTRING,
};

const SUPPORTED_EXTS: &[&str] = &["jpg", "jpeg", "png", "bmp", "webp", "tif", "tiff", "jfif", "gif"];
const E_ACCESSDENIED: i32 = 0x8007_0005_u32 as i32;

static BUSY: AtomicBool = AtomicBool::new(false);
static PROBED: AtomicBool = AtomicBool::new(false);
static CURRENT: Mutex<Option<PathBuf>> = Mutex::new(None);

/// One lock screen update at a time; dropping it always releases the lock.
struct Busy;

impl Busy {
    fn take() -> Option<Self> {
        (!BUSY.swap(true, SeqCst)).then_some(Self)
    }
}

impl Drop for Busy {
    fn drop(&mut self) {
        BUSY.store(false, SeqCst);
    }
}

/// Balances `RoInitialize(RO_INIT_MULTITHREADED)` with `RoUninitialize()` when initialization succeeded.
struct WinRtGuard(bool);

impl WinRtGuard {
    fn init() -> Self {
        Self(unsafe { RoInitialize(RO_INIT_MULTITHREADED) }.is_ok())
    }
}

impl Drop for WinRtGuard {
    fn drop(&mut self) {
        if self.0 {
            unsafe { RoUninitialize() };
        }
    }
}

/// Removes a temporary extension-tagged copy once `LockScreen::SetImageFileAsync` finishes.
struct TempCopy(PathBuf);

impl Drop for TempCopy {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

/// Normalizes a path for `StorageFile::GetFileFromPathAsync`: forward slashes become backslashes and any
/// extended-length `\\?\` prefix is stripped (`\\?\UNC\server\share` becomes `\\server\share`).
pub(crate) fn winrt_file_path(p: &Path) -> String {
    let normalized = p.to_string_lossy().replace('/', "\\");
    if let Some(rest) = normalized.strip_prefix(r"\\?\") {
        if rest.len() >= 4 && rest[..4].eq_ignore_ascii_case(r"UNC\") {
            return format!(r"\\{}", &rest[4..]);
        }
        return rest.to_string();
    }
    normalized
}

fn is_supported_ext(path: &Path) -> bool {
    path.extension().and_then(|e| e.to_str()).is_some_and(|e| SUPPORTED_EXTS.iter().any(|k| e.eq_ignore_ascii_case(k)))
}

fn sniff_image_ext(path: &Path) -> Option<&'static str> {
    let mut f = std::fs::File::open(path).ok()?;
    let mut head = [0u8; 12];
    let n = f.read(&mut head).ok()?;
    let b = &head[..n];
    if let Some(kind) = image_kind(b) {
        return Some(kind);
    }
    match b {
        [b'R', b'I', b'F', b'F', _, _, _, _, b'W', b'E', b'B', b'P'] => Some("webp"),
        [b'I', b'I', 0x2A, 0x00, ..] | [b'M', b'M', 0x00, 0x2A, ..] => Some("tif"),
        _ => None,
    }
}

/// Validates that `path` exists, is a regular file, and is a supported lock screen image format.
pub(crate) fn validate_lock_image_path(path: &Path) -> Result<(), String> {
    if path.as_os_str().is_empty() || !path.is_file() {
        return Err(t!("Файл картинки не найден", "Image file was not found", ja: "画像ファイルが見つかりませんでした", pt: "Arquivo de imagem não encontrado", zh: "找不到图片文件", cs: "Soubor obrázku nebyl nalezen", es: "No se encontró el archivo de imagen", de: "Bilddatei wurde nicht gefunden", fr: "Fichier image introuvable", tr: "Resim dosyası bulunamadı", tw: "找不到圖片檔案", ko: "이미지 파일을 찾을 수 없습니다", uk: "Файл зображення не знайдено", it: "File immagine non trovato").into());
    }
    let supported = if path.extension().is_some() { is_supported_ext(path) } else { sniff_image_ext(path).is_some() };
    if !supported {
        return Err(t!("Неподдерживаемый формат изображения для экрана блокировки", "Unsupported image format for the lock screen", ja: "ロック画面ではサポートされていない画像形式です", pt: "Formato de imagem não suportado para a tela de bloqueio", zh: "锁屏界面不支持该图片格式", cs: "Nepodporovaný formát obrázku pro zamykací obrazovku", es: "Formato de imagen no compatible con la pantalla de bloqueo", de: "Nicht unterstütztes Bildformat für den Sperrbildschirm", fr: "Format d’image non pris en charge pour l’écran de verrouillage", tr: "Kilit ekranı için desteklenmeyen resim biçimi", tw: "鎖定畫面不支援此圖片格式", ko: "잠금 화면에서 지원하지 않는 이미지 형식입니다", uk: "Непідтримуваний формат зображення для екрана блокування", it: "Formato immagine non supportato per la schermata di blocco").into());
    }
    Ok(())
}

/// Formats a WinRT HRESULT and message into a localized user-facing error.
fn format_winrt_error(code: i32, detail: &str) -> String {
    if code == E_ACCESSDENIED {
        return t!("Windows запретила смену экрана блокировки (проверьте политики или права доступа)", "Windows denied changing the lock screen (check policies or permissions)", ja: "Windows によりロック画面の変更が拒否されました（ポリシーまたは権限を確認してください）", pt: "O Windows negou a alteração da tela de bloqueio (verifique políticas ou permissões)", zh: "Windows 拒绝更改锁屏界面（请检查策略或权限）", cs: "Windows zamítl změnu zamykací obrazovky (zkontrolujte zásady nebo oprávnění)", es: "Windows denegó el cambio de la pantalla de bloqueo (comprueba directivas o permisos)", de: "Windows hat die Änderung des Sperrbildschirms verweigert (Richtlinien oder Berechtigungen prüfen)", fr: "Windows a refusé de modifier l’écran de verrouillage (vérifiez les stratégies ou les autorisations)", tr: "Windows kilit ekranını değiştirmeyi reddetti (ilkeleri veya izinleri kontrol et)", tw: "Windows 拒絕變更鎖定畫面（請檢查原則或權限）", ko: "Windows에서 잠금 화면 변경을 거부했습니다(정책 또는 권한을 확인하세요)", uk: "Windows заборонила зміну екрана блокування (перевірте політики або права доступу)", it: "Windows ha negato la modifica della schermata di blocco (controlla criteri o autorizzazioni)").into();
    }
    let msg = if detail.trim().is_empty() { format!("0x{:08X}", code as u32) } else { detail.trim().to_string() };
    tf!("Не удалось задать обои экрана блокировки: {}", "Could not set lock screen wallpaper: {}", ja: "ロック画面の壁紙を設定できませんでした: {}", pt: "Não foi possível definir o papel de parede da tela de bloqueio: {}", zh: "无法设置锁屏壁纸：{}", cs: "Nepodařilo se nastavit tapetu zamykací obrazovky: {}", es: "No se pudo establecer el fondo de pantalla de bloqueo: {}", de: "Sperrbildschirm-Hintergrund konnte nicht festgelegt werden: {}", fr: "Impossible de définir le fond d’écran de verrouillage : {}", tr: "Kilit ekranı duvar kâğıdı ayarlanamadı: {}", tw: "無法設定鎖定畫面桌布：{}", ko: "잠금 화면 배경을 설정할 수 없습니다: {}", uk: "Не вдалося встановити шпалери екрана блокування: {}", it: "Impossibile impostare lo sfondo della schermata di blocco: {}", msg)
}

/// Applies `path` as the current user's lock screen wallpaper through WinRT `LockScreen::SetImageFileAsync`.
pub(crate) fn apply_file(path: &Path) -> Result<(), String> {
    validate_lock_image_path(path)?;
    let abs = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    // Windows' TranscodedWallpaper has no file extension; copy it briefly with its detected extension so WinRT accepts it.
    let _temp = if abs.extension().is_none() {
        let ext = sniff_image_ext(&abs).unwrap_or("jpg");
        let tmp = std::env::temp_dir().join(format!("winrust-lockscreen-{}.{ext}", std::process::id()));
        std::fs::copy(&abs, &tmp).map_err(|e| format_winrt_error(0, &e.to_string()))?;
        Some(TempCopy(tmp))
    } else {
        None
    };
    let target = _temp.as_ref().map_or(abs.as_path(), |t| t.0.as_path());
    let winrt_path = winrt_file_path(target);
    let _rt = WinRtGuard::init();
    let file = StorageFile::GetFileFromPathAsync(&HSTRING::from(&winrt_path))
        .and_then(|op| op.join())
        .map_err(|e| format_winrt_error(e.code().0, &e.message()))?;
    LockScreen::SetImageFileAsync(&file)
        .and_then(|op| op.join())
        .map_err(|e| format_winrt_error(e.code().0, &e.message()))?;
    Ok(())
}

/// Display name of the current lock screen image (just its file name, or empty when unknown).
pub(crate) fn current_label(path: Option<&Path>) -> String {
    path.and_then(|p| p.file_name()).map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

fn percent_decode(s: &str) -> String {
    let mut out = Vec::with_capacity(s.len());
    let b = s.as_bytes();
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%'
            && i + 2 < b.len()
            && let (Some(hi), Some(lo)) = ((b[i + 1] as char).to_digit(16), (b[i + 2] as char).to_digit(16))
        {
            out.push(((hi << 4) | lo) as u8);
            i += 3;
            continue;
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn uri_to_path(raw: &str) -> Option<PathBuf> {
    let s = raw.trim();
    if s.is_empty() {
        return None;
    }
    let path = if let Some(rest) = s.strip_prefix("file:///").or_else(|| s.strip_prefix("FILE:///")) {
        percent_decode(rest).replace('/', "\\")
    } else if let Some(rest) = s.strip_prefix("file://").or_else(|| s.strip_prefix("FILE://")) {
        format!(r"\\{}", percent_decode(rest).replace('/', "\\"))
    } else {
        s.replace('/', "\\")
    };
    (!path.is_empty()).then(|| PathBuf::from(path))
}

fn read_original_image_file() -> Option<PathBuf> {
    let _rt = WinRtGuard::init();
    let uri = LockScreen::OriginalImageFile().ok()?;
    let raw = uri.AbsoluteUri().or_else(|_| uri.RawUri()).ok()?.to_string();
    uri_to_path(&raw).filter(|p| !current_label(Some(p)).is_empty())
}

fn current_text() -> String {
    CURRENT.lock().ok().map(|p| current_label(p.as_deref())).unwrap_or_default()
}

/// Reads the current lock screen image path once in a background thread so opening the Wallpapers page never blocks.
pub(crate) fn refresh(done: impl FnOnce() + Send + 'static) {
    if PROBED.swap(true, SeqCst) {
        return;
    }
    std::thread::spawn(move || {
        if let Some(path) = read_original_image_file() {
            let updated = CURRENT.lock().is_ok_and(|mut cur| {
                if cur.is_none() {
                    *cur = Some(path);
                    true
                } else {
                    false
                }
            });
            if updated {
                done();
            }
        }
    });
}

/// Refreshes the cached filename on the "Choose a lock screen picture…" row in place.
pub(crate) fn sync_row() {
    let text = current_text();
    APP.with_borrow_mut(|a| {
        if let Some(pg) = a.pages.get_mut(WALL_PAGE) {
            for r in &mut pg.rows {
                if let Row::Item(_, val, Cmd::LockWallpaper) = r {
                    *val = text.clone();
                }
            }
        }
    });
}

/// Rows for the Lock screen section on the Wallpapers page.
pub(crate) fn rows() -> Vec<Row> {
    vec![
        Row::Header(t!("Экран блокировки", "Lock screen", ja: "ロック画面", pt: "Tela de bloqueio", zh: "锁屏界面", cs: "Zamykací obrazovka", es: "Pantalla de bloqueo", de: "Sperrbildschirm", fr: "Écran de verrouillage", tr: "Kilit ekranı", tw: "鎖定畫面", ko: "잠금 화면", uk: "Екран блокування", it: "Schermata di blocco").into()),
        Row::Item(t!("Выбрать картинку для экрана блокировки…", "Choose a lock screen picture…", ja: "ロック画面の画像を選択…", pt: "Escolher imagem da tela de bloqueio…", zh: "选择锁屏图片…", cs: "Vybrat obrázek zamykací obrazovky…", es: "Elegir una imagen de pantalla de bloqueo…", de: "Bild für den Sperrbildschirm auswählen …", fr: "Choisir une image d’écran de verrouillage…", tr: "Kilit ekranı resmi seç…", tw: "選擇鎖定畫面圖片…", ko: "잠금 화면 사진 선택…", uk: "Вибрати зображення для екрана блокування…", it: "Scegli un'immagine per la schermata di blocco…").into(), current_text(), Cmd::LockWallpaper),
        Row::Item(t!("Использовать текущие обои рабочего стола", "Use current desktop wallpaper", ja: "現在のデスクトップ壁紙を使う", pt: "Usar o papel de parede atual da área de trabalho", zh: "使用当前桌面壁纸", cs: "Použít aktuální tapetu plochy", es: "Usar el fondo de escritorio actual", de: "Aktuellen Desktophintergrund verwenden", fr: "Utiliser le fond d’écran actuel du bureau", tr: "Geçerli masaüstü duvar kâğıdını kullan", tw: "使用目前的桌面桌布", ko: "현재 바탕 화면 배경 사용", uk: "Використати поточні шпалери робочого стола", it: "Usa lo sfondo attuale del desktop").into(), String::new(), Cmd::LockFromDesktop),
    ]
}

/// Opens the picture picker and applies the chosen image to the lock screen on a background thread.
pub(crate) fn choose(hwnd: HWND) {
    if let Some(file) = sys::pick_file(hwnd, &backdrop::image_filter()) {
        set_from_path(PathBuf::from(file));
    }
}

/// Applies `path` to the lock screen on a background thread and posts a localized confirmation or error to the bottom bar.
pub(crate) fn set_from_path(path: PathBuf) {
    let Some(busy) = Busy::take() else { return };
    std::thread::spawn(move || {
        let done = apply_file(&path);
        drop(busy);
        let msg = match done {
            Ok(()) => {
                if let Ok(mut cur) = CURRENT.lock() {
                    *cur = Some(path.clone());
                }
                let name = current_label(Some(&path));
                tf!("Обои экрана блокировки изменены: {}", "Lock screen wallpaper changed: {}", ja: "ロック画面の壁紙を変更しました: {}", pt: "Papel de parede da tela de bloqueio alterado: {}", zh: "锁屏壁纸已更改：{}", cs: "Tapeta zamykací obrazovky změněna: {}", es: "Fondo de pantalla de bloqueo cambiado: {}", de: "Sperrbildschirm-Hintergrund geändert: {}", fr: "Fond d’écran de verrouillage modifié : {}", tr: "Kilit ekranı duvar kâğıdı değiştirildi: {}", tw: "鎖定畫面桌布已變更：{}", ko: "잠금 화면 배경을 변경했습니다: {}", uk: "Шпалери екрана блокування змінено: {}", it: "Sfondo della schermata di blocco modificato: {}", name)
            }
            Err(e) => e,
        };
        note(msg);
    });
}

fn desktop_wallpaper_path() -> Option<PathBuf> {
    if backdrop::chosen().is_none() {
        let solid = winrust_common::reg::get_dword(r"HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\Wallpapers", "BackgroundType") == Some(1);
        let reg_val = sys::string_long(HKEY_CURRENT_USER, r"Control Panel\Desktop", "WallPaper").filter(|s| !s.trim().is_empty());
        if solid && reg_val.is_none() {
            return None;
        }
    }
    backdrop::still().0.filter(|p| p.is_file() && super::color_of(p).is_none())
}

/// Applies the current desktop wallpaper picture to the lock screen, or reports when the desktop has no picture.
pub(crate) fn set_from_desktop() {
    match desktop_wallpaper_path() {
        Some(path) => set_from_path(path),
        None => note(t!("На рабочем столе сейчас сплошной цвет или нет файла обоев", "No desktop wallpaper picture is currently set", ja: "現在デスクトップに壁紙画像が設定されていません", pt: "Nenhuma imagem de papel de parede está definida na área de trabalho", zh: "当前未设置桌面壁纸图片", cs: "Na ploše momentálně není nastaven žádný obrázek tapety", es: "Actualmente no hay ninguna imagen de fondo de escritorio establecida", de: "Derzeit ist kein Desktop-Hintergrundbild festgelegt", fr: "Aucune image de fond d’écran n’est actuellement définie sur le bureau", tr: "Şu anda masaüstü duvar kâğıdı resmi ayarlı değil", tw: "目前未設定桌面桌布圖片", ko: "현재 바탕 화면 배경 사진이 설정되어 있지 않습니다", uk: "На робочому столі зараз суцільний колір або немає файлу шпалер", it: "Al momento non è impostata alcuna immagine come sfondo del desktop").into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn winrt_file_path_strips_extended_prefixes_and_normalizes_slashes() {
        assert_eq!(winrt_file_path(Path::new(r"C:\Users\me\wall.jpg")), r"C:\Users\me\wall.jpg");
        assert_eq!(winrt_file_path(Path::new("C:/Users/me/wall.png")), r"C:\Users\me\wall.png");
        assert_eq!(winrt_file_path(Path::new(r"\\?\C:\Users\me\wall.jpg")), r"C:\Users\me\wall.jpg");
        assert_eq!(winrt_file_path(Path::new("//?/C:/Users/me/wall.jpg")), r"C:\Users\me\wall.jpg");
        assert_eq!(winrt_file_path(Path::new(r"\\?\UNC\server\share\img.jpg")), r"\\server\share\img.jpg");
        assert_eq!(winrt_file_path(Path::new(r"\\?\unc\server\share\img.jpg")), r"\\server\share\img.jpg");
        assert_eq!(winrt_file_path(Path::new(r"\\server\share\img.jpg")), r"\\server\share\img.jpg");
    }

    #[test]
    fn validate_lock_image_path_checks_existence_and_extensions() {
        let dir = std::env::temp_dir().join(format!("winrust-lock-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        assert!(validate_lock_image_path(Path::new("")).is_err());
        assert!(validate_lock_image_path(&dir).is_err());
        assert!(validate_lock_image_path(&dir.join("missing.jpg")).is_err());

        for bad in ["notes.txt", "run.exe", "script.rs", "noext"] {
            let p = dir.join(bad);
            std::fs::write(&p, b"not an image").unwrap();
            assert!(validate_lock_image_path(&p).is_err(), "{bad} should be rejected");
        }

        for good in ["a.jpg", "b.JPEG", "c.png", "d.bmp", "e.webp", "f.tif", "g.tiff", "h.jfif", "i.gif"] {
            let p = dir.join(good);
            std::fs::write(&p, b"placeholder").unwrap();
            assert!(validate_lock_image_path(&p).is_ok(), "{good} should be accepted");
        }

        let transcoded = dir.join("TranscodedWallpaper");
        std::fs::write(&transcoded, b"\xFF\xD8\xFF\xE0\x00\x10JFIF").unwrap();
        assert!(validate_lock_image_path(&transcoded).is_ok());

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn current_label_and_uri_helpers_extract_filenames() {
        assert_eq!(current_label(None), "");
        assert_eq!(current_label(Some(Path::new(""))), "");
        assert_eq!(current_label(Some(Path::new(r"C:\"))), "");
        assert_eq!(current_label(Some(Path::new(r"C:\Users\me\Pictures\sunset.jpg"))), "sunset.jpg");
        assert_eq!(uri_to_path("file:///C:/Users/me/My%20Photo.jpg"), Some(PathBuf::from(r"C:\Users\me\My Photo.jpg")));
        assert_eq!(uri_to_path("file://server/share/img.png"), Some(PathBuf::from(r"\\server\share\img.png")));
        assert_eq!(uri_to_path(""), None);
    }

    #[test]
    fn format_winrt_error_distinguishes_access_denied() {
        let denied = format_winrt_error(E_ACCESSDENIED, "Access is denied.");
        assert!(denied.contains("запретила") || denied.contains("denied"), "{denied}");
        let other = format_winrt_error(0x8007_0057_u32 as i32, "invalid arg");
        assert!(other.contains("invalid arg"), "{other}");
        let empty = format_winrt_error(0x8007_0057_u32 as i32, "   ");
        assert!(empty.contains("0x80070057"), "{empty}");
    }

    #[test]
    fn lock_screen_rows_expose_both_actions_and_are_searchable() {
        let lock_rows = rows();
        assert_eq!(lock_rows.len(), 3);
        assert!(matches!(&lock_rows[0], Row::Header(_)));
        assert!(matches!(&lock_rows[1], Row::Item(_, _, Cmd::LockWallpaper)));
        assert!(matches!(&lock_rows[2], Row::Item(_, _, Cmd::LockFromDesktop)));

        let mut fake: Vec<Page> = (0..PAGE_KEYS.len()).map(|i| Page { title: format!("Page{i}"), rows: vec![] }).collect();
        fake[WALL_PAGE].rows = lock_rows;
        assert!(find::hits_with(&fake, "lockscreen", |_| true).iter().any(|h| h.page == WALL_PAGE));
        assert!(find::hits_with(&fake, "блокировки", |_| true).iter().any(|h| h.page == WALL_PAGE && !h.name.is_empty()));
    }
}
