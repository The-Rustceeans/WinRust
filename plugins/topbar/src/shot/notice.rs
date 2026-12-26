use super::*;

use super::editor::{copy_image};

struct NoticeShot {
    path: PathBuf,
    time: String, // HH:MM:SS when it was saved
    size: String, // "418 KB"
    title: Option<String>, // a recording's own title ("Recording saved: …"); a picture's is the same for all
    video: bool,           // a recording: it opens in the player and has no picture to copy
}

thread_local! {
    static SHOTS: RefCell<Vec<NoticeShot>> = const { RefCell::new(Vec::new()) }; // the shots the notice's bar still holds, newest first
    static SEL: Cell<usize> = const { Cell::new(0) }; // which of them the bar shows
    static DEADLINE: Cell<Option<std::time::Instant>> = const { Cell::new(None) }; // when the shown one fades away
    static HELD: Cell<Option<std::time::Duration>> = const { Cell::new(None) }; // what was left when the pointer came onto the bar
}

const NOTICE_MAX: usize = 5; // the bar keeps the newest five
const NOTICE_MS: u64 = 8000; // a shot's time on the bar

/// What each button on the screenshot's notice does.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum NoticeBtn { Copy, Edit, Folder, Close, Prev, Next }

/// A picture was taken (`path`, "" when it is on the clipboard only): the notice's bar shows it over the bar —
/// the picture in a card, its time and size, and Copy / Edit / folder / ×. A click on the picture or the text
/// opens it for editing, before it is pasted or sent anywhere. Older shots wait behind ‹ ›, and Shift+× takes
/// them all away at once.
pub(crate) unsafe fn success(path: &str) {
    if opt(Opt::ShotHint) != 1 {
        PostMessageW(BAR.load(Relaxed) as HWND, SNIP, 11, (!path.is_empty()) as isize);
    }
}

pub(super) unsafe fn notice(bar: HWND, path: &str, plain: String) {
    match opt(Opt::ShotHint) {
        1 => {}
        2 => success(path),
        _ => notice_as(bar, path, plain, false),
    }
}

/// `notice`, and `video`: a screen recording, whose card is titled `plain` and opens in the video player.
pub(super) unsafe fn notice_as(bar: HWND, path: &str, plain: String, video: bool) {
    let file = PathBuf::from(path);
    if path.is_empty() || !file.is_file() {
        hide_tip(bar);
        if show_tip(plain, crate::barmon::left() + crate::barmon::width() / 2, false) {
            SetTimer(bar, 6, 2500, None); // timer 6 hides the tip
        }
        return;
    }
    super::auto_copy::forget();
    let size = std::fs::metadata(&file).map(|m| size_label(m.len())).unwrap_or_default();
    SHOTS.with_borrow_mut(|s| {
        s.insert(0, NoticeShot { path: file, time: now_hms(), size, title: video.then_some(plain), video });
        s.truncate(NOTICE_MAX);
    });
    SEL.set(0);
    hide_tip(bar);
    arm(bar);
}

/// Lays the notice's bar out again and starts its fade over.
pub(super) unsafe fn arm(bar: HWND) {
    if show_tip(String::new(), crate::barmon::left() + crate::barmon::width() / 2, true) {
        DEADLINE.set(Some(std::time::Instant::now() + std::time::Duration::from_millis(NOTICE_MS)));
        HELD.set(None);
        SetTimer(bar, 6, 50, None); // timer 6 ticks the fade line (twice a second per cent: it slides, not steps) and, in the end, takes the bar away
    } else {
        forget_notice(); // a fullscreen app holds the tip down: nothing is on screen to hold on to
        hide_tip(bar);
    }
}

/// The tip on screen is the notice's bar, and it shows a picture.
pub(crate) fn notice_on() -> bool {
    SHOTS.with_borrow(|s| !s.is_empty()) || super::auto_copy::on()
}

pub(super) fn clear_saved_shots() {
    SHOTS.set(Vec::new());
    SEL.set(0);
    DEADLINE.set(None);
}

/// The notice is over (something else is said in the tip's place, or every shot was dismissed).
pub(crate) fn forget_notice() {
    clear_saved_shots();
    super::auto_copy::forget();
}

/// Whether the active notice is an auto-copy capture: `Some((copied, has_bmp))`.
pub(crate) fn notice_auto() -> Option<(bool, bool)> {
    super::auto_copy::status()
}

/// In-memory bitmap owned by the active auto-copy notice, if any.
pub(crate) fn notice_bmp() -> Option<HBITMAP> {
    super::auto_copy::bmp()
}

/// The card the bar shows now is a screen recording: Open in place of Edit, and nothing to copy.
pub(crate) fn notice_video() -> bool {
    if super::auto_copy::on() {
        return false;
    }
    SHOTS.with_borrow(|s| s.get(SEL.get().min(s.len().saturating_sub(1))).is_some_and(|n| n.video))
}

/// The picture the bar shows now.
fn notice_sel_path() -> Option<PathBuf> {
    SHOTS.with_borrow(|s| s.get(SEL.get().min(s.len().saturating_sub(1))).map(|n| n.path.clone()))
}

/// What the bar paints: its title, its sub-line (time · size · Click to edit), the shown picture's file,
/// and which of how many.
pub(crate) fn notice_data() -> (String, String, String, usize, usize) {
    if let Some((title, sub)) = super::auto_copy::data() {
        return (title, sub, String::new(), 1, 1);
    }
    let title = t!("Скриншот сохранён", "Screenshot saved", ar: "حُفظت لقطة الشاشة", ja: "スクリーンショットを保存しました", pt: "Captura de tela salva", zh: "截图已保存", es: "Captura guardada", de: "Screenshot gespeichert", fr: "Capture d’écran enregistrée", tr: "Ekran görüntüsü kaydedildi", tw: "截圖已儲存", ko: "스크린샷 저장됨", uk: "Знімок екрана збережено", pl: "Zapisano zrzut ekranu").to_string();
    let click = t!("Нажмите, чтобы изменить", "Click to edit", ar: "انقر للتحرير", tw: "按一下以編輯", zh: "点击编辑", es: "Haz clic para editar", uk: "Натисніть, щоб змінити", fr: "Cliquez pour modifier", de: "Zum Bearbeiten klicken", tr: "Düzenlemek için tıklayın", pl: "Kliknij, aby edytować").to_string();
    SHOTS.with_borrow(|s| {
        let n = s.len();
        let i = SEL.get().min(n.saturating_sub(1));
        match s.get(i) {
            Some(sh) if sh.video => {
                let open = t!("Нажмите, чтобы открыть", "Click to open", ar: "انقر للفتح", ja: "クリックして開く", pt: "Clique para abrir", zh: "点击打开", cs: "Kliknutím otevřete", es: "Haz clic para abrir", de: "Zum Öffnen klicken", fr: "Cliquez pour ouvrir", tr: "Açmak için tıklayın", tw: "按一下以開啟", ko: "클릭하여 열기", uk: "Натисніть, щоб відкрити", pl: "Kliknij, aby otworzyć");
                (sh.title.clone().unwrap_or(title), format!("{} · {} · {}", sh.time, sh.size, open), sh.path.to_string_lossy().into_owned(), i + 1, n)
            }
            Some(sh) => (title, format!("{} · {} · {}", sh.time, sh.size, click), sh.path.to_string_lossy().into_owned(), i + 1, n),
            None => (title, String::new(), String::new(), 0, 0),
        }
    })
}

/// 1.0 — just shown, 0.0 — fading out now: the line along the bar's bottom edge.
pub(crate) fn notice_remaining() -> f32 {
    match DEADLINE.get() {
        Some(t) => ((t - std::time::Instant::now()).as_millis() as f32 / NOTICE_MS as f32).clamp(0.0, 1.0),
        None => 1.0,
    }
}

/// A tick with the pointer on the bar: the new deadline, and what was left when the pointer arrived (`left`).
fn hold(deadline: std::time::Instant, left: Option<std::time::Duration>, now: std::time::Instant) -> (std::time::Instant, std::time::Duration) {
    let left = left.unwrap_or_else(|| deadline.saturating_duration_since(now));
    (now + left, left)
}

/// The shown picture leaves the bar (its fade ran out, or a button took it); the next older one, if any,
/// takes its place. Returns the file of the one that left.
fn take_sel() -> Option<PathBuf> {
    SHOTS.with_borrow_mut(|s| {
        let i = SEL.get().min(s.len().saturating_sub(1));
        let path = s.get(i).map(|n| n.path.clone())?;
        s.remove(i);
        SEL.set(i.min(s.len().saturating_sub(1)));
        Some(path)
    })
}

pub(super) fn now_hms() -> String {
    let mut t: SYSTEMTIME = unsafe { zeroed() };
    unsafe { GetLocalTime(&mut t) };
    format!("{:02}:{:02}:{:02}", t.wHour, t.wMinute, t.wSecond)
}

fn size_label(len: u64) -> String {
    if len < 1024 {
        format!("{len} B")
    } else if len < 1024 * 1024 {
        format!("{} KB", len / 1024)
    } else {
        format!("{:.1} MB", len as f64 / (1024.0 * 1024.0))
    }
}

/// Timer 6 while the notice is up: the pointer's presence holds the fade, the end of the time shows the next
/// shot or takes the bar away, and the fade line and the hover states repaint as they move.
pub(crate) unsafe fn notice_tick(bar: HWND) {
    if !notice_on() {
        KillTimer(bar, 6);
        hide_tip(bar);
        return;
    }
    if popups::pointer_on_tip() {
        if let Some(t) = DEADLINE.get() {
            let (t, left) = hold(t, HELD.get(), std::time::Instant::now()); // the fade holds while the pointer rests on the bar
            DEADLINE.set(Some(t));
            HELD.set(Some(left));
        }
    } else if let Some(t) = DEADLINE.get() {
        HELD.set(None);
        if std::time::Instant::now() >= t {
            if super::auto_copy::on() {
                super::auto_copy::dismiss(bar);
                return;
            }
            take_sel();
            if notice_on() {
                arm(bar);
            } else {
                hide_tip(bar);
            }
            return;
        }
    }
    popups::repaint_tip();
}

/// The notice's picture was clicked (its card or its text): it opens in an editor and leaves the bar.
pub(crate) unsafe fn notice_click(bar: HWND) {
    if super::auto_copy::on() {
        super::auto_copy::edit(bar);
        return;
    }
    let Some(file) = take_sel() else { return };
    open_editor(&file);
    if notice_on() {
        arm(bar);
    } else {
        hide_tip(bar);
    }
}

/// A button on the notice's bar: copy the picture onto the clipboard again, open its folder, edit it, turn to
/// the shot behind or before it, or close it — Shift+Close takes every shot the bar still holds, at once.
pub(crate) unsafe fn notice_btn(bar: HWND, b: NoticeBtn) {
    if super::auto_copy::on() {
        match b {
            NoticeBtn::Edit => super::auto_copy::edit(bar),
            NoticeBtn::Copy => super::auto_copy::retry_copy(bar),
            NoticeBtn::Close => super::auto_copy::dismiss(bar),
            _ => {}
        }
        return;
    }
    match b {
        NoticeBtn::Folder => {
            let Some(file) = notice_sel_path() else { return };
            // explorer.exe /select: the folder opens with the new picture highlighted; folder windows are hosted
            // by the user's own shell, so the bar's elevation does not spread to them
            ShellExecuteW(null_mut(), wide("open").as_ptr(), wide("explorer.exe").as_ptr(), wide(&format!("/select,\"{}\"", file.to_string_lossy())).as_ptr(), null(), SW_SHOWNORMAL);
        }
        NoticeBtn::Copy => {
            if notice_video() {
                return; // a recording's card has no Copy
            }
            let Some(file) = notice_sel_path() else { return };
            if copy_image(&file) {
                take_sel();
                if notice_on() {
                    arm(bar);
                } else {
                    hide_tip(bar);
                    say(bar, t!("Снимок на буфере обмена", "Copied to the clipboard", ar: "نُسخ إلى الحافظة", ja: "クリップボードにコピーしました", pt: "Copiado para a área de transferência", zh: "已复制到剪贴板", es: "Copiado al portapapeles", de: "In die Zwischenablage kopiert", fr: "Copié dans le presse-papiers", tr: "Panoya kopyalandı", tw: "已複製到剪貼簿", ko: "클립보드에 복사됨", uk: "Скопійовано до буфера обміну", pl: "Skopiowano do schowka").to_string());
                }
            }
        }
        NoticeBtn::Edit => notice_click(bar),
        NoticeBtn::Close => {
            if GetKeyState(VK_SHIFT as i32) < 0 {
                forget_notice(); // Shift+click on ×: every screenshot the bar still holds goes, at once
                hide_tip(bar);
            } else {
                take_sel();
                if notice_on() {
                    arm(bar);
                } else {
                    hide_tip(bar);
                }
            }
        }
        NoticeBtn::Prev | NoticeBtn::Next => {
            let d = if b == NoticeBtn::Prev { -1i32 } else { 1 };
            SHOTS.with_borrow(|s| {
                let n = s.len() as i32;
                if n > 0 {
                    SEL.set((SEL.get() as i32 + d).rem_euclid(n) as usize);
                }
            });
            arm(bar);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    #[test]
    fn the_pointer_holds_the_countdown_and_adds_no_time() {
        let t0 = Instant::now();
        let (mut deadline, mut left, mut now) = (t0 + Duration::from_secs(5), None, t0);
        for _ in 0..600 {
            now += Duration::from_millis(50); // half a minute of timer ticks
            let held = hold(deadline, left, now);
            (deadline, left) = (held.0, Some(held.1));
        }
        assert_eq!(deadline - now, Duration::from_millis(4950), "what was left when the pointer arrived");
    }
}
