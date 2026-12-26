//! topbar: Dynamic Island frame rendering.

use super::*;

/// Decodes `Opt::IslandOpacity`: `0` follows the taskbar, `1..=101` is an explicit `0..=100`%.
pub(crate) fn decode_island_opacity(raw: u32) -> Option<u8> {
    raw.checked_sub(1).map(|v| v.min(100) as u8)
}

/// Encodes an explicit opacity (`Some(0..=100)`) or "Follow taskbar" (`None` -> `0`) for `Opt::IslandOpacity`.
pub(crate) fn encode_island_opacity(pct: Option<u8>) -> u32 {
    pct.map_or(0, |v| v.min(100) as u32 + 1)
}

/// Resolves Dynamic Island opacity (`0..=100`) from taskbar opacity and `Opt::IslandOpacity`.
/// Unset (`0`) keeps the legacy behavior: follows `bar_opacity` (floored at 40% so a clear bar does not hide
/// the island), or 100% in the macOS/Oxid style. Explicit values (`1..=101`) apply verbatim in every style.
pub(crate) fn resolve_island_opacity(bar_opacity: u8, island_opt: u32, is_mac: bool) -> u8 {
    match decode_island_opacity(island_opt) {
        Some(explicit) => explicit,
        None if is_mac => 100,
        None => bar_opacity.clamp(40, 100),
    }
}

/// Converts an opacity percent (`0..=100`) to a byte alpha (`0..=255`).
pub(crate) fn opacity_to_alpha(pct: u8) -> u8 {
    ((pct.min(100) as u32 * 255 + 50) / 100) as u8
}

/// Applies pill mask coverage (`mask`) and animation fade (`anim_alpha`) on top of background/foreground
/// compositing (`bg_alpha < 255` fades only the pill background, keeping text and controls readable even at 0%).
pub(crate) fn composite_island_pixel(bg: u32, fg: u32, bg_alpha: u8, mask: u8, anim_alpha: u8) -> u32 {
    let scale = mask as u32 * anim_alpha as u32 / 255;
    if scale == 0 {
        return 0;
    }
    if bg_alpha == 255 {
        let (r, g, b) = (((fg >> 16) & 255) * scale / 255, ((fg >> 8) & 255) * scale / 255, (fg & 255) * scale / 255);
        return (scale << 24) | (r << 16) | (g << 8) | b;
    }
    let comp = crate::composite_pixel(bg, fg, bg_alpha);
    if scale == 255 {
        return comp;
    }
    let a = (comp >> 24) * scale / 255;
    let r = ((comp >> 16) & 255) * scale / 255;
    let g = ((comp >> 8) & 255) * scale / 255;
    let b = (comp & 255) * scale / 255;
    (a << 24) | (r << 16) | (g << 8) | b
}

/// Draws the island into a 32-bit top-down DIB and hands it to the layered window.
pub(super) unsafe fn render(hwnd: HWND, m: Option<&crate::quick::Media>, alert: bool) {
    let zoom = if alert { alert_scale() } else { 1.0 };
    let scaled = |px: i32| (px as f32 * SCALE.get() * zoom).round() as i32;
    let (lw, lh, alpha, phase, hot, timer_end) = ST.with_borrow(|s| (s.w, s.h, s.alpha, s.phase, s.hot, s.timer_end));
    let hud = ST.with_borrow(|s| s.hud.as_ref().map(|h| (h.glyph, h.text.clone(), h.level)));
    let (w, h) = (sc(lw.round() as i32).max(2), sc(lh.round() as i32).max(2));
    let gap = top_y() - crate::barmon::top();

    let screen = GetDC(null_mut());
    let dc = CreateCompatibleDC(screen);
    let mut bi: BITMAPINFO = zeroed();
    bi.bmiHeader = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, biCompression: BI_RGB, ..zeroed() };
    let mut bits: *mut std::ffi::c_void = null_mut();
    let bmp = CreateDIBSection(dc, &bi, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
    if bmp.is_null() || bits.is_null() {
        DeleteDC(dc);
        ReleaseDC(null_mut(), screen);
        return;
    }
    let old = SelectObject(dc, bmp);
    let px = std::slice::from_raw_parts_mut(bits as *mut u32, (w * h) as usize);

    // 1. the mask: the pill (or the notch, its top corners square under the screen edge) in white, anti-aliased
    px.fill(0);
    let radius = (h as f32).min(scaled(if notch() { 40 } else { 52 }) as f32); // corner diameter: a capsule while small, soft corners when open
    pill_mask(dc, w, h, radius, notch());
    let mask: Vec<u8> = px.iter().map(|p| (p >> 8 & 0xFF) as u8).collect(); // green channel = coverage

    // 2. the content: black in the macOS style (the island is, whatever the dock's glass), else the bar's colours
    let p = pal();
    let (bg, line, white, dim, accent) = if crate::mac() { (rgb(6, 6, 8), rgb(46, 46, 50), rgb(255, 255, 255), rgb(152, 152, 160), p.accent) } else { (p.bg, p.line, p.text, p.dim, p.accent) };
    // the line at rest is a neutral grey, seen on a light and on a dark screen alike; it turns into the pill as it grows
    let grown = ((lh - NUB.1) / (COMPACT.1 - NUB.1)).clamp(0.0, 1.0);
    let (bg, line) = (mix(mix(bg, white, 0.5), bg, grown), mix(mix(bg, white, 0.5), line, grown));
    let wash = |k: f32| mix(bg, white, k);
    let dib = |c: u32| (c & 255) << 16 | (c & 0xFF00) | (c >> 16 & 255); // COLORREF -> DIB pixel
    px.fill(dib(line));
    let inset = sc(1).max(1) as f32;
    let (iy, ih) = if notch() { (0.0, h as f32 - inset) } else { (inset, h as f32 - 2.0 * inset) };
    gp_rounded(dc, inset, iy, w as f32 - 2.0 * inset, ih, (radius - 2.0 * inset).max(1.0), notch(), 0xFF00_0000 | dib(bg));
    let see = resolve_island_opacity(i18n::style::bar_opacity(), crate::opt(Opt::IslandOpacity), crate::mac());
    let bg_a = opacity_to_alpha(see);
    let interactive = ST.with_borrow(|s| !s.through);
    let eff_bg_a = if interactive { bg_a.max(1) } else { bg_a };
    let mut bg_snap = Vec::new();
    if bg_a < 255 {
        GdiFlush();
        for p in px.iter_mut() { *p &= 0x00FF_FFFF; }
        bg_snap.extend_from_slice(px);
    }
    let _pm = winrust_common::dwrite::premultiplied_scope(bg_a < 255);
    SetBkMode(dc, TRANSPARENT as i32);
    winrust_common::dwrite::begin_text_frame(dc, w, h); // one pass for all the labels: an open frame draws a dozen
    let fonts = island_fonts(zoom);
    let top_pad = if notch() { scaled(NOTCH_EXTRA as i32) } else { 0 };
    let mid = top_pad + (h - top_pad) / 2;
    let (time, _) = clock_texts();
    let timer = timer_end != 0;
    let left_ms = timer_end.saturating_sub(now()) as i64 + 999;
    let asking = agent::lock().card.is_some();
    let status = agent::status(now());
    if asking && lh > COMPACT.1 + 8.0 {
        card::draw(dc, w, h, top_pad, hot, fonts.semi, fonts.small, card::Colors { bg, white, dim, accent });
    } else if !alert && !asking && lh > (COMPACT.1 + EXPANDED_IDLE.1) / 2.0 {
        // open
        let y = |v: i32| top_pad + sc(v);
        let btns = buttons(w, h, m.is_some(), timer, DATE_W.get());
        let muted = VOL.get().1;
        // what the button under the pointer does, in the place of the second line
        let label: Option<String> = match hot {
            Some(Btn::Seek) => m.filter(|m| m.len > 0).map(|m| format!("{} / {}", mmss(pos_now(m)), mmss(m.len))),
            Some(Btn::Mute) => Some(if muted { t!("Включить звук", "Unmute", ar: "إلغاء كتم الصوت", tw: "取消靜音", zh: "取消静音", es: "Activar sonido", uk: "Увімкнути звук", fr: "Réactiver le son", de: "Ton ein", tr: "Sesi aç") } else { t!("Выключить звук", "Mute", ar: "كتم الصوت", tw: "靜音", zh: "静音", es: "Silenciar", uk: "Вимкнути звук", fr: "Couper le son", de: "Ton aus", tr: "Sesi kapat") }.to_string()),
            Some(Btn::Output) => Some(OUTPUT_NAME.with_borrow(|n| if n.is_empty() { t!("Устройство звука", "Sound output", ar: "إخراج الصوت", tw: "音效輸出", zh: "声音输出", es: "Salida de sonido", uk: "Пристрій виведення звуку", fr: "Sortie audio", de: "Audioausgabe", tr: "Ses çıkışı").to_string() } else { n.clone() })),
            Some(Btn::Shot) => Some(t!("Снимок экрана", "Screenshot", ar: "لقطة الشاشة", tw: "截圖", zh: "截图", es: "Captura de pantalla", uk: "Знімок екрана", fr: "Capture d’écran", de: "Bildschirmfoto", tr: "Ekran görüntüsü").to_string()),
            Some(Btn::Timer) if timer => Some(t!("+5 мин, правый клик — стоп", "+5 min, right click stops", ar: "+5 دقائق، النقر بزر الماوس الأيمن يوقف", tw: "+5 分鐘，按右鍵停止", zh: "增加 5 分钟，右键停止", es: "+5 min, clic derecho detiene", uk: "+5 хв, права кнопка — стоп", fr: "+5 min, clic droit pour arrêter", de: "+5 Min., Rechtsklick beendet", tr: "+5 dk, sağ tık durdurur").to_string()),
            Some(Btn::Timer) => Some(t!("Таймер: 5 мин", "Timer: 5 min", ar: "المؤقّت: 5 دقائق", tw: "計時器：5 分鐘", zh: "计时 5 分钟", es: "Temporizador: 5 min", uk: "Таймер: 5 хв", fr: "Minuteur : 5 min", de: "Timer: 5 Min.", tr: "Zamanlayıcı: 5 dk").to_string()),
            _ => None,
        };
        match m {
            Some(m) => {
                // top row: a tile in the accent's tint, title over artist, the equalizer while it plays
                let art = RECT { left: sc(14), top: y(12), right: sc(50), bottom: y(48) };
                round_fill(dc, art, mix(bg, accent, 0.28), sc(18) as f32);
                SelectObject(dc, fonts.art);
                text(dc, G_NOTE, art, accent, DT_CENTER);
                let right = w - sc(if m.playing { 44 } else { 16 });
                SelectObject(dc, fonts.title);
                let title = if m.title.is_empty() { t!("Без названия", "Untitled", ar: "بلا عنوان", ja: "タイトルなし", pt: "Sem título", zh: "无标题", es: "Sin título", de: "Ohne Titel", fr: "Sans titre", tr: "Başlıksız", tw: "未命名", uk: "Без назви") } else { &m.title };
                text(dc, title, RECT { left: sc(60), top: y(12), right, bottom: y(31) }, white, DT_LEFT);
                SelectObject(dc, fonts.small);
                text(dc, label.as_deref().unwrap_or(&m.artist), RECT { left: sc(60), top: y(31), right, bottom: y(47) }, dim, DT_LEFT);
                if m.playing {
                    equalizer(dc, w - sc(36), y(30), phase, accent);
                }
            }
            None => {
                // nothing playing: a big clock beside the buttons
                let end = btns.iter().filter(|(_, b)| *b != Btn::Date).map(|(r, _)| r.left).min().unwrap_or(w) - sc(6);
                SelectObject(dc, fonts.big);
                text(dc, &time, RECT { left: sc(16), top: y(8), right: end, bottom: y(42) }, white, DT_LEFT);
                // under them: the date and today's next reminder, the battery at the right
                let cy = h - sc(19);
                SelectObject(dc, fonts.small);
                match label {
                    Some(l) => text(dc, &l, RECT { left: sc(17), top: cy - sc(10), right: w - sc(16), bottom: cy + sc(10) }, dim, DT_LEFT),
                    None => {
                        let (pct, ac) = BAT.get();
                        let line2 = match next_reminder() {
                            Some(r) => format!("{}   {r}", long_date()),
                            None => long_date(),
                        };
                        let right = w - sc(if pct >= 0 { 92 } else { 16 });
                        DATE_W.set(text_size(dc, fonts.small, &line2).0.min(right - sc(17)));
                        // the date opens the month: under the pointer it lights up like a button
                        let date_hot = hot == Some(Btn::Date);
                        if let Some((r, _)) = btns.iter().find(|(_, b)| *b == Btn::Date).filter(|_| date_hot && has_controls(h)) {
                            round_fill(dc, *r, wash(0.16), (r.bottom - r.top) as f32);
                        }
                        text(dc, &line2, RECT { left: sc(17), top: cy - sc(10), right, bottom: cy + sc(10) }, if date_hot { white } else { dim }, DT_LEFT);
                        if pct >= 0 {
                            let bat_c = if ac { rgb(48, 209, 88) } else if pct <= 15 { rgb(255, 69, 58) } else { dim };
                            battery(dc, RECT { left: w - sc(100), top: cy - sc(10), right: w - sc(16), bottom: cy + sc(10) }, pct, ac, bat_c, dim, &fonts);
                        }
                    }
                }
            }
        }
        if has_controls(h) {
            for (r, b) in &btns {
                let d = (r.bottom - r.top) as f32;
                let is_hot = hot == Some(*b);
                SelectObject(dc, fonts.glyph);
                match b {
                    Btn::Date => {} // drawn with the date line above
                    Btn::Seek => {
                        let Some(m) = m.filter(|m| m.len > 0) else { continue };
                        let (cy, th) = ((r.top + r.bottom) / 2, sc(if is_hot { 5 } else { 3 }).max(2));
                        let bar = RECT { left: r.left, top: cy - th / 2, right: r.right, bottom: cy - th / 2 + th };
                        round_fill(dc, bar, wash(0.18), th as f32);
                        let x = r.left + ((r.right - r.left) as i64 * pos_now(m) / m.len) as i32;
                        round_fill(dc, RECT { right: x.max(r.left + th), ..bar }, if is_hot { accent } else { wash(0.85) }, th as f32);
                    }
                    Btn::Play => {
                        round_fill(dc, *r, if is_hot { mix(accent, white, 0.15) } else { accent }, d);
                        text(dc, if m.is_some_and(|m| m.playing) { "\u{E769}" } else { "\u{E768}" }, *r, on_accent(), DT_CENTER);
                    }
                    Btn::Prev | Btn::Next => {
                        if is_hot {
                            round_fill(dc, *r, wash(0.16), d);
                        }
                        text(dc, if *b == Btn::Prev { "\u{E892}" } else { "\u{E893}" }, *r, white, DT_CENTER);
                    }
                    Btn::Timer if timer => {
                        round_fill(dc, *r, mix(bg, accent, if is_hot { 0.6 } else { 0.45 }), d);
                        SelectObject(dc, fonts.semi);
                        text(dc, &mmss(left_ms), *r, white, DT_CENTER);
                    }
                    _ => {
                        let lit = *b == Btn::Mute && muted;
                        round_fill(dc, *r, if lit { mix(bg, accent, if is_hot { 0.6 } else { 0.45 }) } else { wash(if is_hot { 0.22 } else { 0.11 }) }, d);
                        let g = match b {
                            Btn::Mute if muted => G_MUTE,
                            Btn::Mute => "\u{E767}",
                            Btn::Output => G_OUTPUT,
                            Btn::Shot => G_SHOT,
                            _ => G_TIMER,
                        };
                        text(dc, g, *r, white, DT_CENTER);
                    }
                }
            }
        }
    } else if h > scaled(16) {
        if let Some((glyph, line1, level)) = hud {
            // a change: its icon, then a level or a line of text
            SelectObject(dc, fonts.glyph);
            text(dc, glyph, RECT { left: scaled(9), top: top_pad, right: scaled(33), bottom: h }, white, DT_CENTER);
            if level >= 0 {
                let (x0, x1, th) = (scaled(38), w - scaled(48), scaled(4).max(2));
                let bar = RECT { left: x0, top: mid - th / 2, right: x1, bottom: mid - th / 2 + th };
                round_fill(dc, bar, wash(0.2), th as f32);
                if level > 0 {
                    round_fill(dc, RECT { right: (x0 + (x1 - x0) * level.min(100) / 100).max(x0 + th), ..bar }, white, th as f32);
                }
                SelectObject(dc, fonts.small);
                text(dc, &format!("{level}%"), RECT { left: w - scaled(46), top: top_pad, right: w - scaled(12), bottom: h }, dim, DT_RIGHT);
            } else {
                SelectObject(dc, fonts.semi);
                text(dc, &line1, RECT { left: scaled(38), top: top_pad, right: w - scaled(14), bottom: h }, white, DT_LEFT);
            }
        } else if timer {
            SelectObject(dc, fonts.glyph);
            text(dc, G_TIMER, RECT { left: sc(8), top: top_pad, right: sc(32), bottom: h }, accent, DT_CENTER);
            SelectObject(dc, fonts.semi);
            text(dc, &mmss(left_ms), RECT { left: sc(30), top: top_pad, right: w - sc(10), bottom: h }, white, DT_CENTER);
        } else if let Some(line) = status.filter(|_| lw > (COMPACT.0 + COMPACT_STATS.0) / 2.0) {
            round_fill(dc, RECT { left: sc(12), top: mid - sc(4), right: sc(20), bottom: mid + sc(4) }, accent, sc(8) as f32);
            SelectObject(dc, fonts.small);
            text(dc, &line, RECT { left: sc(28), top: top_pad, right: w - sc(12), bottom: h }, white, DT_LEFT);
        } else if let Some(m) = m.filter(|m| m.playing) {
            // the clock pill with music: the equalizer on the left, the title on the right
            equalizer(dc, sc(12), mid, phase, accent);
            SelectObject(dc, fonts.small);
            text(dc, &m.title, RECT { left: sc(38), top: top_pad, right: w - sc(12), bottom: h }, white, DT_LEFT);
        } else if stats() && lw > (COMPACT.0 + COMPACT_STATS.0) / 2.0 {
            // the clock, then the processor, the memory and the network
            SelectObject(dc, fonts.semi);
            text(dc, &time, RECT { left: sc(14), top: top_pad, right: sc(70), bottom: h }, white, DT_LEFT);
            SelectObject(dc, fonts.small);
            text(dc, &crate::widgets::island_stats(), RECT { left: sc(70), top: top_pad, right: w - sc(14), bottom: h }, dim, DT_RIGHT);
        } else {
            SelectObject(dc, fonts.semi);
            text(dc, &time, RECT { left: 0, top: top_pad, right: w, bottom: h }, white, DT_CENTER);
        }
    }

    winrust_common::dwrite::finish_text_frame();

    // 3. coverage -> premultiplied alpha; when bg_a < 255, only the pill background fades while content stays sharp
    GdiFlush();
    let anim_a = (alpha.clamp(0.0, 1.0) * 255.0).round() as u8;
    if bg_a < 255 {
        for (p, (&b, &c)) in px.iter_mut().zip(bg_snap.iter().zip(mask.iter())) {
            *p = composite_island_pixel(b, *p, eff_bg_a, c, anim_a);
        }
    } else {
        for (p, &c) in px.iter_mut().zip(mask.iter()) {
            *p = composite_island_pixel(0, *p, 255, c, anim_a);
        }
    }

    let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8 };
    let (size, src) = (SIZE { cx: w, cy: h }, POINT { x: 0, y: 0 });
    screens::each(hwnd, |surface, area| {
        let dst = screens::origin(area, w, gap);
        UpdateLayeredWindow(surface, screen, &dst, &size, dc, &src, 0, &blend, ULW_ALPHA);
        if IsWindowVisible(surface) == 0 {
            SetWindowPos(surface, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW);
        }
    });
    ST.with_borrow_mut(|s| s.shown = true);
    SelectObject(dc, old);
    DeleteObject(bmp);
    DeleteDC(dc);
    ReleaseDC(null_mut(), screen);
}
