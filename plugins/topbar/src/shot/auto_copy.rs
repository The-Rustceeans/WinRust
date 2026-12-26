//! Optional auto-copy screenshot completion, retained bitmap ownership, and notification state.

use super::*;
use super::notice::now_hms;

/// Pure monotonic slot that retains only the newest pending item and returns any displaced one for cleanup.
struct PendingSlot<T> {
    next_id: u64,
    item: Option<(u64, T)>,
}

impl<T> PendingSlot<T> {
    const fn new() -> Self {
        Self { next_id: 0, item: None }
    }

    fn replace(&mut self, value: T) -> (u64, Option<T>) {
        self.next_id = self.next_id.wrapping_add(1).max(1);
        let id = self.next_id;
        let old = self.item.replace((id, value)).map(|(_, v)| v);
        (id, old)
    }

    fn take_latest(&mut self) -> Option<(u64, T)> {
        self.item.take()
    }

    fn take_if_id(&mut self, id: u64) -> Option<T> {
        if self.item.as_ref().is_some_and(|(cur, _)| *cur == id) {
            self.item.take().map(|(_, v)| v)
        } else {
            None
        }
    }
}

struct PendingShot {
    bmp: isize,
    copied: bool,
    w: i32,
    h: i32,
    time: String,
}

struct ActiveAuto {
    id: u64,
    bmp: HBITMAP,
    copied: bool,
    w: i32,
    h: i32,
    time: String,
}

static FINISH_LOCK: Mutex<()> = Mutex::new(());
static PENDING: Mutex<PendingSlot<PendingShot>> = Mutex::new(PendingSlot::new());

thread_local! {
    static ACTIVE: RefCell<Option<ActiveAuto>> = const { RefCell::new(None) };
}

/// Returns true only when auto-copy is enabled for a photo capture (never video recording).
pub(crate) fn should_auto_copy(opt_on: bool, video: bool) -> bool {
    opt_on && !video
}

/// Action visibility `(show_copy, show_edit, show_folder)` for an auto-copy notification card.
/// Neither Edit nor retry Copy is exposed when no valid retained bitmap exists.
pub(crate) fn notice_actions(copied: bool, has_bmp: bool) -> (bool, bool, bool) {
    (has_bmp && !copied, has_bmp, false)
}

fn format_sub(time: &str, w: i32, h: i32, edit_prompt: Option<&str>) -> String {
    let mut parts = Vec::with_capacity(3);
    parts.push(time.to_string());
    if w > 0 && h > 0 {
        parts.push(format!("{w} × {h}"));
    }
    if let Some(prompt) = edit_prompt {
        parts.push(prompt.to_string());
    }
    parts.join(" · ")
}

/// Unique temporary PNG path for opening an external editor without saving to the screenshot folder.
pub(crate) fn temp_edit_path(id: u64) -> PathBuf {
    let ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis());
    std::env::temp_dir().join(format!("Screenshot {ms}-{id}.png"))
}

unsafe fn free_bmp(bmp: isize) {
    if bmp != 0 {
        DeleteObject(bmp as HBITMAP);
    }
}

unsafe fn bitmap_size(bmp: HBITMAP) -> (i32, i32) {
    let mut b: BITMAP = zeroed();
    if !bmp.is_null() && GetObjectW(bmp as _, size_of::<BITMAP>() as i32, &mut b as *mut _ as *mut _) > 0 {
        (b.bmWidth.max(0), b.bmHeight.max(0))
    } else {
        (0, 0)
    }
}

/// Creates an independent copy of `src` so clipboard ownership never invalidates the retained preview/edit bitmap.
pub(crate) unsafe fn duplicate_bitmap(src: HBITMAP) -> Option<(HBITMAP, i32, i32)> {
    let (w, h) = bitmap_size(src);
    if w <= 0 || h <= 0 {
        return None;
    }
    let scr = GetDC(null_mut());
    if scr.is_null() {
        return None;
    }
    let s_dc = CreateCompatibleDC(scr);
    let d_dc = CreateCompatibleDC(scr);
    let dst = CreateCompatibleBitmap(scr, w, h);
    if s_dc.is_null() || d_dc.is_null() || dst.is_null() {
        if !dst.is_null() { DeleteObject(dst); }
        if !s_dc.is_null() { DeleteDC(s_dc); }
        if !d_dc.is_null() { DeleteDC(d_dc); }
        ReleaseDC(null_mut(), scr);
        return None;
    }
    let (o1, o2) = (SelectObject(s_dc, src as _), SelectObject(d_dc, dst as _));
    let ok = BitBlt(d_dc, 0, 0, w, h, s_dc, 0, 0, SRCCOPY) != 0;
    SelectObject(s_dc, o1);
    SelectObject(d_dc, o2);
    DeleteDC(s_dc);
    DeleteDC(d_dc);
    ReleaseDC(null_mut(), scr);
    if !ok {
        DeleteObject(dst);
        return None;
    }
    Some((dst, w, h))
}

/// Clones `piece`, copies `piece` to the clipboard (taking ownership), and queues an actionable notification on the bar.
pub(crate) unsafe fn finish(piece: HBITMAP) -> bool {
    if piece.is_null() {
        return false;
    }
    let _guard = FINISH_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let dup = duplicate_bitmap(piece);
    let (w, h) = dup.as_ref().map_or_else(|| bitmap_size(piece), |&(_, w, h)| (w, h));
    let copied = super::capture::copy_bitmap(piece);
    let bar = BAR.load(Relaxed) as HWND;
    if bar.is_null() {
        if let Some((bmp, _, _)) = dup { DeleteObject(bmp); }
        return copied;
    }
    let pending = PendingShot { bmp: dup.map_or(0, |(b, _, _)| b as isize), copied, w, h, time: now_hms() };
    let (id, displaced) = match PENDING.lock() {
        Ok(mut slot) => slot.replace(pending),
        Err(e) => e.into_inner().replace(pending),
    };
    if let Some(old) = displaced {
        free_bmp(old.bmp);
    }
    if PostMessageW(bar, SNIP, 14, id as isize) == 0 {
        let dropped = match PENDING.lock() {
            Ok(mut slot) => slot.take_if_id(id),
            Err(e) => e.into_inner().take_if_id(id),
        };
        if let Some(p) = dropped {
            free_bmp(p.bmp);
        }
    }
    copied
}

/// Shows the latest pending auto-copy notification on the bar UI thread, freeing any replaced bitmap.
pub(crate) unsafe fn show_pending(bar: HWND) {
    let next = match PENDING.lock() {
        Ok(mut slot) => slot.take_latest(),
        Err(e) => e.into_inner().take_latest(),
    };
    let Some((id, p)) = next else { return };
    super::notice::clear_saved_shots();
    forget();
    ACTIVE.set(Some(ActiveAuto { id, bmp: p.bmp as HBITMAP, copied: p.copied, w: p.w, h: p.h, time: p.time }));
    super::notice::arm(bar);
}

pub(crate) fn on() -> bool {
    ACTIVE.with_borrow(|a| a.is_some())
}

/// Returns `(copied, has_bmp)` for the active auto-copy notice, if any.
pub(crate) fn status() -> Option<(bool, bool)> {
    ACTIVE.with_borrow(|a| a.as_ref().map(|x| (x.copied, !x.bmp.is_null())))
}

pub(crate) fn bmp() -> Option<HBITMAP> {
    ACTIVE.with_borrow(|a| a.as_ref().filter(|x| !x.bmp.is_null()).map(|x| x.bmp))
}

pub(crate) fn forget() {
    if let Some(old) = ACTIVE.take() {
        unsafe { free_bmp(old.bmp as isize); }
    }
}

pub(crate) fn data() -> Option<(String, String)> {
    let click = t!("Нажмите, чтобы изменить", "Click to edit", ar: "انقر للتحرير", tw: "按一下以編輯", zh: "点击编辑", es: "Haz clic para editar", uk: "Натисніть, щоб змінити", fr: "Cliquez pour modifier", de: "Zum Bearbeiten klicken", tr: "Düzenlemek için tıklayın", pl: "Kliknij, aby edytować");
    ACTIVE.with_borrow(|a| {
        let x = a.as_ref()?;
        let has_bmp = !x.bmp.is_null();
        let title = if x.copied {
            t!("Скриншот скопирован в буфер обмена", "Screenshot copied to clipboard", ar: "نُسخت لقطة الشاشة إلى الحافظة", ja: "スクリーンショットをクリップボードにコピーしました", pt: "Captura de tela copiada para a área de transferência", zh: "截图已复制到剪贴板", es: "Captura de pantalla copiada al portapapeles", de: "Screenshot in die Zwischenablage kopiert", fr: "Capture d’écran copiée dans le presse-papiers", tr: "Ekran görüntüsü panoya kopyalandı", tw: "截圖已複製到剪貼簿", ko: "스크린샷이 클립보드에 복사됨", uk: "Знімок екрана скопійовано до буфера обміну", pl: "Skopiowano zrzut ekranu do schowka").to_string()
        } else {
            t!("Не удалось скопировать в буфер обмена", "Could not copy screenshot to clipboard", ar: "تعذّر نسخ لقطة الشاشة إلى الحافظة", ja: "スクリーンショットをクリップボードにコピーできませんでした", pt: "Não foi possível copiar a captura de tela para a área de transferência", zh: "无法将截图复制到剪贴板", es: "No se pudo copiar la captura al portapapeles", de: "Screenshot konnte nicht in die Zwischenablage kopiert werden", fr: "Impossible de copier la capture d’écran dans le presse-papiers", tr: "Ekran görüntüsü panoya kopyalanamadı", tw: "無法將截圖複製到剪貼簿", ko: "스크린샷을 클립보드에 복사할 수 없습니다", uk: "Не вдалося скопіювати знімок екрана до буфера обміну", pl: "Nie udało się skopiować zrzutu ekranu do schowka").to_string()
        };
        let sub = format_sub(&x.time, x.w, x.h, has_bmp.then_some(click));
        Some((title, sub))
    })
}

/// Opens the retained original capture in the existing screenshot editor without touching the clipboard.
pub(crate) unsafe fn edit(bar: HWND) {
    let target = ACTIVE.with_borrow(|a| a.as_ref().filter(|x| !x.bmp.is_null()).map(|x| (x.id, x.bmp)));
    let Some((id, hb)) = target else { return };
    let path = temp_edit_path(id);
    if !super::capture::encode(hb, &path, "png") {
        // Leave the retained capture available instead of closing and losing it.
        return;
    }
    super::editor::open_editor(&path);
    dismiss(bar);
}

/// Retries copying the retained capture to the clipboard after an initial copy failure.
pub(crate) unsafe fn retry_copy(bar: HWND) {
    let hb = ACTIVE.with_borrow(|a| a.as_ref().filter(|x| !x.copied && !x.bmp.is_null()).map(|x| x.bmp));
    let Some(hb) = hb else { return };
    let Some((dup, _, _)) = duplicate_bitmap(hb) else { return };
    if super::capture::copy_bitmap(dup) {
        ACTIVE.with_borrow_mut(|a| {
            if let Some(x) = a.as_mut() {
                x.copied = true;
            }
        });
        super::notice::arm(bar);
    }
}

/// Dismisses the notification and frees the retained bitmap while leaving the clipboard untouched.
pub(crate) unsafe fn dismiss(bar: HWND) {
    forget();
    hide_tip(bar);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn auto_copy_only_triggers_for_photos() {
        assert!(!should_auto_copy(false, false));
        assert!(!should_auto_copy(false, true));
        assert!(!should_auto_copy(true, true));
        assert!(should_auto_copy(true, false));
    }

    #[test]
    fn rapid_captures_replace_pending_and_return_displaced_item() {
        let mut slot = PendingSlot::new();
        assert_eq!(slot.replace("first"), (1, None));
        assert_eq!(slot.replace("second"), (2, Some("first")));
        assert_eq!(slot.replace("third"), (3, Some("second")));
        assert_eq!(slot.take_if_id(2), None);
        assert_eq!(slot.take_latest(), Some((3, "third")));
        assert_eq!(slot.take_latest(), None);
        assert_eq!(slot.replace("fourth"), (4, None));
        assert_eq!(slot.take_if_id(4), Some("fourth"));
        assert_eq!(slot.take_latest(), None);
    }

    #[test]
    fn notice_actions_require_retained_bitmap_for_edit_and_retry() {
        assert_eq!(notice_actions(true, true), (false, true, false));
        assert_eq!(notice_actions(false, true), (true, true, false));
        assert_eq!(notice_actions(true, false), (false, false, false));
        assert_eq!(notice_actions(false, false), (false, false, false));
    }

    #[test]
    fn sub_line_omits_edit_prompt_without_retained_bitmap() {
        assert_eq!(format_sub("12:00:00", 640, 480, Some("Click to edit")), "12:00:00 · 640 × 480 · Click to edit");
        assert_eq!(format_sub("12:00:00", 640, 480, None), "12:00:00 · 640 × 480");
        assert_eq!(format_sub("12:00:00", 0, 0, None), "12:00:00");
    }

    #[test]
    fn duplicate_bitmap_rejects_null_handle() {
        assert_eq!(unsafe { duplicate_bitmap(null_mut()) }, None);
    }

    #[test]
    fn temp_edit_path_includes_unique_capture_id() {
        let p1 = temp_edit_path(1);
        let p2 = temp_edit_path(2);
        assert_ne!(p1, p2);
        assert_eq!(p1.extension().and_then(|e| e.to_str()), Some("png"));
    }
}
