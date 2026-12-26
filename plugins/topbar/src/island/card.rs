//! The island's permission card for Claude Code (crate::agent): who asks, the whole call, and three buttons.
use super::*;
use crate::agent::event;

pub(super) const SIZE: (f32, f32) = (380.0, 160.0);
const TEXT: (i32, i32) = (348, 64); // the box for the call, logical px

/// Deny, "In terminal" and Allow along the bottom.
pub(super) fn buttons(w: i32, h: i32) -> [(RECT, Btn); 3] {
    let gap = sc(8);
    let bw = (w - sc(32) - 2 * gap) / 3;
    let at = |i: i32| RECT { left: sc(16) + i * (bw + gap), top: h - sc(40), right: sc(16) + i * (bw + gap) + bw, bottom: h - sc(12) };
    [(at(0), Btn::Deny), (at(1), Btn::Term), (at(2), Btn::Allow)]
}

pub(super) struct Colors {
    pub bg: u32,
    pub white: u32,
    pub dim: u32,
    pub accent: u32,
}

pub(super) unsafe fn draw(dc: HDC, w: i32, h: i32, top: i32, hot: Option<Btn>, title: HFONT, small: HFONT, c: Colors) {
    let mut a = agent::lock();
    let Some(card) = a.card.as_mut() else { return };
    let y = |v: i32| top + sc(v);
    let row = |t: i32, b: i32| RECT { left: sc(16), top: y(t), right: w - sc(16), bottom: y(b) };
    SelectObject(dc, title);
    text(dc, &format!("Claude · {}", card.ask.project), row(10, 28), c.white, DT_LEFT);
    SelectObject(dc, small);
    text(dc, &card.ask.tool, row(28, 44), mix(c.accent, c.white, 0.35), DT_LEFT); // some accents are too dark on black
    let what = event::detail(&card.ask.input);
    let mut wide: Vec<u16> = what.chars().take(2000).collect::<String>().encode_utf16().collect();
    let flags = DT_WORDBREAK | DT_EDITCONTROL | DT_NOPREFIX | DT_EXPANDTABS;
    let mut size = RECT { left: 0, top: 0, right: sc(TEXT.0), bottom: 0 };
    if !wide.is_empty() {
        DrawTextW(dc, wide.as_ptr(), wide.len() as i32, &mut size, flags | DT_CALCRECT);
    }
    // judged once the card has its full width: while it grows nothing can be allowed anyway
    let grown = w >= sc(SIZE.0 as i32) - 2;
    card.fits = grown && what.chars().count() <= 2000 && !event::deceptive(&what) && size.right <= sc(TEXT.0) && size.bottom <= sc(TEXT.1);
    let mut at = row(48, 48 + TEXT.1);
    SetTextColor(dc, c.white);
    if !wide.is_empty() {
        DrawTextW(dc, wide.as_mut_ptr(), wide.len() as i32, &mut at, flags);
    }
    if grown && card.shown == 0 {
        card.shown = now();
    }
    let ready = card.fits && now() >= card.shown + agent::ARM_MS;
    let fits = card.fits;
    drop(a);
    if h < sc(SIZE.1 as i32) - 2 {
        return;
    }
    SelectObject(dc, title);
    for (r, b) in buttons(w, h) {
        let is_hot = hot == Some(b);
        let (label, fill, ink) = match b {
            Btn::Deny => (t!("Отклонить", "Deny", ar: "رفض", zh: "拒绝", tw: "拒絕", es: "Denegar", uk: "Відхилити", it: "Nega"), mix(c.bg, c.white, if is_hot { 0.22 } else { 0.11 }), c.white),
            Btn::Term => (t!("В терминале", "In terminal", ar: "في الطرفية", zh: "在终端中", tw: "在終端機中", es: "En la terminal", uk: "У терміналі", it: "Nel terminale"), mix(c.bg, c.white, if is_hot { 0.22 } else { 0.11 }), c.white),
            _ if !fits => (t!("Не помещается", "Too long", ar: "طويل جدًا", zh: "内容过长", tw: "內容過長", es: "Demasiado largo", uk: "Не вміщується", it: "Troppo lungo"), mix(c.bg, c.white, 0.05), c.dim),
            _ => (t!("Разрешить", "Allow", ar: "سماح", zh: "允许", tw: "允許", es: "Permitir", uk: "Дозволити", it: "Consenti"), mix(c.bg, c.accent, if !ready { 0.25 } else if is_hot { 0.85 } else { 0.65 }), if ready { c.white } else { c.dim }),
        };
        round_fill(dc, r, fill, (r.bottom - r.top) as f32);
        text(dc, label, r, ink, DT_CENTER);
    }
}

/// From the pipe's threads.
pub(super) fn changed() {
    let h = HWND_ISL.load(Relaxed) as HWND;
    if !h.is_null() {
        unsafe { PostMessageW(h, WM_AGENT, 0, 0) };
    }
}

/// A session finished, or a new state to draw.
pub(super) fn notice() {
    let notice = agent::lock().notice.take();
    ST.with_borrow_mut(|s| {
        if let Some(n) = notice.filter(|_| hud_on()) {
            s.flash("\u{E73E}", n, -1, 4000);
        }
        s.dirty = true;
    });
}

/// While a card is up its buttons are the only ones.
pub(super) unsafe fn button_at(x: i32, y: i32) -> Option<Option<(RECT, Btn)>> {
    agent::lock().card.as_ref()?;
    let (w, h) = ST.with_borrow(|s| (sc(s.w as i32), sc(s.h as i32)));
    Some(buttons(w, h).into_iter().find(|(r, _)| hit(r, x, y)))
}

pub(super) fn click(b: Btn) {
    agent::answer(match b { Btn::Deny => "deny", Btn::Allow => "allow", _ => "" }, now());
}
