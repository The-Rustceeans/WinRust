//! topbar: Dynamic Island watch/step animation loop.

use super::*;

/// Looks for what the island shows by itself: the volume, the sound output, the charger, the brightness, the timer.
/// Cheap (no drawing, nothing asked of another process but the screen's brightness twice a second), called about
/// ten times a second.
pub(super) unsafe fn watch(t: u64) {
    let rang = ST.with_borrow_mut(|s| {
        let rang = s.timer_end != 0 && t >= s.timer_end;
        if rang {
            s.timer_end = 0;
            s.flash(G_TIMER, t!("Таймер закончился", "Timer finished", ar: "انتهى المؤقّت", tw: "計時器時間到", zh: "计时结束", es: "Temporizador terminado", uk: "Таймер завершився", fr: "Minuteur terminé", de: "Timer abgelaufen", tr: "Zamanlayıcı bitti", pl: "Minutnik zakończył odliczanie").to_string(), -1, 6000);
        }
        rang
    });
    if rang {
        windows_sys::Win32::System::Diagnostics::Debug::MessageBeep(0x40);
    }
    if !alerting() {
        // what changes meanwhile is no news once they are on again
        ST.with_borrow_mut(|s| {
            (s.vol, s.ac, s.bright) = (None, None, None);
            s.out.clear();
        });
        return;
    }
    // The bar reads the volume once a second and whenever it changes it itself: that copy costs nothing. Asking the
    // sound device takes 5 ms, so it is asked only in the half second after a volume key, when the answer is news.
    if ST.with_borrow(|s| t < s.burst) {
        read_volume();
    }
    let vol = Some(VOL.get()).filter(|v| v.0 >= 0);
    let name = OUTPUT_NAME.with_borrow(Clone::clone);
    let (pct, ac) = BAT.get();
    let bright = ST.with_borrow(|s| t.saturating_sub(s.last_bright) >= 500).then(crate::fly::brightness_fast);
    ST.with_borrow_mut(|s| {
        let open = s.hover || s.pinned; // an open island shows these in its own buttons
        if let Some(v) = vol {
            if s.out != name {
                if !s.out.is_empty() && !name.is_empty() && !open {
                    s.flash(G_OUTPUT, name.clone(), -1, 2400);
                }
                s.out = name;
            } else if s.vol.is_some_and(|old| old != v) && !open {
                if v.1 {
                    s.answer(G_MUTE, t!("Без звука", "Muted", ar: "مكتوم", tw: "已靜音", zh: "已静音", es: "Silenciado", uk: "Без звуку", fr: "Son coupé", de: "Stumm", tr: "Ses kapalı", pl: "Wyciszono").to_string(), -1, 1600);
                } else {
                    s.answer(vol_glyph(v.0), String::new(), v.0, 1600);
                }
            }
            s.vol = Some(v);
        }
        let plugged = pct >= 0 && s.ac.is_some_and(|a| a != ac);
        if plugged && !open {
            let what = if ac { t!("Заряжается", "Charging", ar: "جارٍ الشحن", tw: "充電中", zh: "正在充电", es: "Cargando", uk: "Заряджається", fr: "En charge", de: "Wird geladen", tr: "Şarj oluyor", pl: "Ładowanie") } else { t!("От батареи", "On battery", ar: "على البطارية", tw: "使用電池", zh: "使用电池", es: "Con batería", uk: "Від батареї", fr: "Sur batterie", de: "Akkubetrieb", tr: "Pilde", pl: "Na baterii") };
            s.flash(if ac { "\u{E83E}" } else { "\u{E83F}" }, format!("{what} {pct}%"), -1, 2400);
        }
        if pct >= 0 {
            s.ac = Some(ac);
        }
        if let Some(b) = bright {
            s.last_bright = t;
            match b {
                // the panel has one brightness on the charger and one on the battery: plugging in is not a change of it
                Some(b) => {
                    if s.bright.is_some_and(|old| old != b) && !open && !plugged {
                        s.answer(G_SUN, String::new(), b, 1600);
                    }
                    s.bright = Some(b);
                }
                None => {
                    // no such panel, or its lid is closed: ask again in half a minute
                    s.bright = None;
                    s.last_bright = t + 30_000;
                }
            }
        }
    });
}

/// One frame: the spring, the fade, the window's place, the drawing; returns whether anything still moves.
pub(super) unsafe fn step(screen: Screen) -> bool {
    let m = media();
    let playing = m.as_ref().is_some_and(|m| m.playing);
    let t = now();
    if ST.with_borrow(|s| t < s.out_until) {
        return true; // a screenshot is being taken
    }
    let cov = covered();
    let show = alerting();
    let (hwnd, moving, draw, alert) = ST.with_borrow_mut(|s| {
        // a new track is named for a moment
        let title = m.as_ref().map(|m| m.title.clone()).unwrap_or_default();
        if !title.is_empty() && title != s.track && !s.track.is_empty() && show && !(s.hover || s.pinned) {
            s.flash(G_NOTE, title.clone(), -1, 2600);
        }
        s.track = title;
        if s.hud.as_ref().is_some_and(|h| h.expired(t)) {
            s.hud = None;
            s.dirty = true;
        }
        let timer = s.timer_end != 0;
        let mut size = if on() {
            target(s.hover || s.pinned, s.hud.is_some(), rest_mode(), timer, cov, stats())
        } else if s.hud.is_some() {
            Size::Hud
        } else {
            Size::Hidden
        };
        if agent::lock().card.is_some() {
            size = Size::Card; // it asks: over everything
        } else if matches!(size, Size::Nub | Size::Compact | Size::Hidden) && on() && !timer && !cov && agent::status(t).is_some() {
            size = Size::Agent;
        }
        let wide = playing && !timer;
        let (tw, th) = dims(size, wide, m.is_some());
        // real elapsed time: a late WM_TIMER must not slow the animation down (clamped after a rest)
        // Instant, not the tick count: that one only moves every 16 ms, and frames come closer than that
        let at = std::time::Instant::now();
        let dt = s.last_frame.replace(at).map_or(0.016, |last| (at - last).as_secs_f32().clamp(0.001, 0.05)) * speed();
        let animate = winrust_common::motion::enabled();
        let ta = match size {
            _ if stays_away(screen, s.hud.as_ref().is_some_and(|h| h.key)) => 0.0,
            Size::Hidden => 0.0,
            Size::Nub => NUB_ALPHA,
            _ => 1.0,
        };
        if animate {
            (s.w, s.vw) = spring(s.w, s.vw, tw, dt);
            (s.h, s.vh) = spring(s.h, s.vh, th, dt);
            s.alpha += (ta - s.alpha) * (1.0 - 0.7f32.powf(dt / speed() / 0.016)); // 0.3 per 16 ms, at any frame rate
            if (s.alpha - ta).abs() < 0.01 {
                s.alpha = ta;
            }
            if playing {
                s.phase += dt;
            }
        } else {
            // with Windows' animation effects off it is there at its new size and opacity at once
            (s.w, s.h, s.vw, s.vh) = (tw, th, 0.0, 0.0);
            s.alpha = ta;
        }
        let settled = (s.w - tw).abs() < 0.3 && (s.h - th).abs() < 0.3 && s.vw.abs() < 1.0 && s.vh.abs() < 1.0 && s.alpha == ta;
        if settled {
            (s.w, s.h, s.vw, s.vh) = (tw, th, 0.0, 0.0);
        }
        // the equalizer moves in the clock pill while music plays; an open island is drawn while the pointer is on it anyway
        let animating = !settled || (animate && wide && size == Size::Compact && s.alpha > 0.0);
        // at rest the clock and the countdown are drawn once a second; the line never changes (drawn again now and
        // then all the same: the colours or the screen's scale may have)
        let every = if matches!(size, Size::Nub | Size::Hidden) { 10_000 } else { 1000 };
        let draw = animating || s.dirty || s.hover || size == Size::Card || t.saturating_sub(s.last_draw) >= every;
        if draw {
            s.last_draw = t;
            s.dirty = false;
        }
        (s.hwnd, animating, draw, size == Size::Hud)
    });
    let alpha = ST.with_borrow(|s| s.alpha);
    if alpha <= 0.0 {
        if ST.with_borrow(|s| s.shown) {
            screens::hide(hwnd);
            ST.with_borrow_mut(|s| s.shown = false);
        }
        return moving;
    }
    if draw {
        render(hwnd, m.as_ref(), alert);
    }
    moving
}

/// Today's next reminder, as "18:00 call mum".
pub(super) fn next_reminder() -> Option<String> {
    let n = crate::rem::now();
    crate::rem::on_day((n.0, n.1, n.2)).into_iter().filter(|r| r.at > n).min_by_key(|r| r.at).map(|r| format!("{:02}:{:02} {}", r.at.3, r.at.4, r.text))
}
