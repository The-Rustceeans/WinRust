#![allow(unsafe_op_in_unsafe_fn)]

use super::*;

/// The scroll mark at the right edge of a list from `top`, `height` tall, that shows `rows` of `total` from the one at `first`.
unsafe fn scroll_mark(dc: HDC, w: i32, top: i32, height: i32, rows: usize, first: usize, total: usize) {
    let thumb = (height * rows as i32 / total as i32).max(12);
    let y = top + (height - thumb) * first as i32 / (total - rows) as i32;
    fill(dc, r(w - 10, y, w - 7, y + thumb), pal().dim, sc(2));
}

#[allow(clippy::too_many_arguments)]
pub(in crate::fly::draw) unsafe fn paint_cal(dc: HDC, w: i32, f_txt: HFONT, f_small: HFONT, f_glyph: HFONT, f_title: HFONT, f_big: HFONT, f_semi: HFONT, f_gs: HFONT, f_label: HFONT, f_tiny: HFONT) {
    let card = card();
    let over = OVER.get();
    let hot = |a: Act| over == Some(a);
    let g = |a: Act, rc: RECT, from: u32, to: u32, rad: i32| glow(dc, rc.top * 4096 + rc.left + 1_000_000, hot(a), rc, from, to, rad);
        let cm = cal_metrics();
        let cy = cm.clock_h;
        if cm.show_clock {
            let now = display_now();
            SelectObject(dc, f_big);
            text(dc, &cal_clock_time(&now), r(18, 10, w - 18, 48), pal().text, DT_LEFT);
            SelectObject(dc, f_small);
            text(dc, &cal_clock_date(&now), r(18, 48, w - 18, 68), pal().accent, DT_LEFT);
            fill(dc, r(16, CAL_CLOCK_H - 2, w - 16, CAL_CLOCK_H - 1), pal().line, 0);
        }
        let (y, m) = CAL.get();
        SelectObject(dc, f_title);
        // the month is laid out for CAL_W and zoomed by rm()/mz(): larger in the island's month alone
        text(dc, &month_title(y, m), rm(16, cy + 10, CAL_W - 100, cy + 42), pal().text, DT_LEFT);
        if let Some(tw) = lunar_ui() {
            if let Some(lt) = lunar_today(y, m, tw) {
                SelectObject(dc, f_small);
                text(dc, &lt, rm(120, cy + 12, CAL_W - 88, cy + 42), pal().dim, DT_RIGHT);
                SelectObject(dc, f_title);
            }
        }
        SelectObject(dc, f_glyph);
        text(dc, "\u{E70E}", rm(CAL_W - 84, cy + 10, CAL_W - 52, cy + 42), pal().text, DT_CENTER);
        text(dc, "\u{E70D}", rm(CAL_W - 48, cy + 10, CAL_W - 16, cy + 42), pal().text, DT_CENTER);
        SelectObject(dc, f_small);
        let n = crate::rem::now();
        let picked = pick_day();
        if (picked.0, picked.1) == (y, m) {
            if let Some(label) = day_distance((n.0, n.1, n.2), picked) {
                text(dc, &label, rm(18, cy + 37, CAL_W - 18, cy + 55), pal().accent, DT_LEFT);
            }
        }
        for (i, d) in weekday_initials().iter().enumerate() {
            text(dc, d, rm(18 + 42 * i as i32, cy + 54, 60 + 42 * i as i32, cy + 78), pal().dim, DT_CENTER);
        }
        let (first, dim) = cal_grid(y, m);
        // week numbers left of the rows, with the clock's; a row is one week only where weeks start on Monday
        let rule = week_rule();
        if settings::clock_format::shows_week() && rule.first_day == 0 {
            SelectObject(dc, f_tiny);
            for row in 0..=(first + dim - 1) / 7 {
                let week = crate::week::number(y, m, (7 * row - first + 1).max(1), rule);
                text(dc, &week.to_string(), rm(2, cy + 84 + 40 * row, 18, cy + 120 + 40 * row), pal().dim, DT_CENTER);
            }
        }
        let page = calendar_page();
        let lunar_ui = lunar_ui();
        SelectObject(dc, f_txt);
        for d in 1..=dim {
            let (col, row) = ((first + d - 1) % 7, (first + d - 1) / 7);
            let cell = rm(18 + 42 * col, cy + 84 + 40 * row, 60 + 42 * col, cy + 120 + 40 * row);
            let mark = crate::days::find(&page.days, (y, m, d));
            // the user's own name for the day, else its lunar day
            let small = mark.map(|x| x.label.clone()).filter(|l| !l.is_empty()).or_else(|| lunar_ui.and_then(|tw| lunar_day(y, m, d, tw)));
            let has_small = small.is_some();
            let today = (n.0, n.1, n.2) == (y, m, d);
            let round = sc(mz(18));
            if today {
                fill(dc, cell, pal().accent, round);
            } else if picked == (y, m, d) {
                fill(dc, cell, mix(pal().bg, pal().text, 0.14), round); // the day the reminders below are for
            } else {
                g(Act::CalDay(d), cell, pal().bg, mix(pal().bg, pal().text, 0.07), round);
            }
            let off = mark.is_some_and(|x| x.off);
            let red = mix(BAD, pal().text, 0.2); // a day off, readable on the light and the dark ground
            let ink = if today { pal().bg } else if off { red } else { pal().text };
            if mark.is_some() && !off {
                // a working day: a short bar above the number
                let (cx, top) = ((cell.left + cell.right) / 2, cell.top + sc(mz(2)));
                fill(dc, RECT { left: cx - sc(mz(7)), top, right: cx + sc(mz(7)), bottom: top + sc(mz(2)) }, ink, 0);
            }
            if let Some(lab) = small {
                // solar day above; its name, lunar day (or month name on its 1st) in small print below
                text(dc, &d.to_string(), rm(18 + 42 * col, cy + 84 + 40 * row, 60 + 42 * col, cy + 102 + 40 * row), ink, DT_CENTER);
                SelectObject(dc, f_tiny);
                text(dc, &lab, rm(18 + 42 * col, cy + 101 + 40 * row, 60 + 42 * col, cy + 120 + 40 * row), if today || off { ink } else { pal().dim }, DT_CENTER);
                SelectObject(dc, f_txt);
            } else {
                text(dc, &d.to_string(), cell, ink, DT_CENTER);
            }
            if page.marks & (1 << d) != 0 {
                // a dot: something is set for this day; top-right when the small line uses the bottom
                let (cx, cy_dot) = if has_small {
                    (cell.right - sc(mz(9)), cell.top + sc(mz(9)))
                } else {
                    ((cell.left + cell.right) / 2, cell.bottom - sc(mz(5)))
                };
                let dot = sc(mz(2));
                fill(dc, RECT { left: cx - dot, top: cy_dot - dot, right: cx + dot, bottom: cy_dot + dot }, if today { pal().bg } else { pal().accent }, 2 * dot);
            }
        }
        if !cm.show_rem && !cm.show_notifs {
            return;
        }
        if cm.show_rem {
            // reminders for the picked day
            let ry = cm.rem_y;
            fill(dc, r(16, ry - 2, w - 16, ry - 1), pal().line, 0);
            SelectObject(dc, f_semi);
            let (rems, first, total) = &page.reminders;
            if REM_PAST.get() { // in place of the day: the reminders are right under the field
                SelectObject(dc, f_small);
                let why = if crate::rem::bad_time(&REM_TEXT.with_borrow(|t| t.clone())) {
                    t!("Такого времени нет: часы от 0 до 23, минуты от 0 до 59", "No such time: hours are 0 to 23, minutes 0 to 59", ar: "وقت غير صحيح: الساعات من 0 إلى 23، والدقائق من 0 إلى 59", ja: "その時刻はありません: 時は 0～23、分は 0～59 です", pt: "Esse horário não existe: horas de 0 a 23, minutos de 0 a 59", zh: "没有这个时间：小时为 0 至 23，分钟为 0 至 59", es: "Esa hora no existe: horas de 0 a 23, minutos de 0 a 59", de: "Diese Uhrzeit gibt es nicht: Stunden 0 bis 23, Minuten 0 bis 59", fr: "Cette heure n’existe pas : heures de 0 à 23, minutes de 0 à 59", tr: "Böyle bir saat yok: saat 0-23, dakika 0-59", tw: "沒有這個時間：小時為 0 至 23，分鐘為 0 至 59", uk: "Такого часу немає: години від 0 до 23, хвилини від 0 до 59", it: "Orario inesistente: le ore vanno da 0 a 23, i minuti da 0 a 59")
                } else {
                    t!("Это время уже прошло: выберите другое", "That time has already passed: pick a later one", ja: "その時刻は過ぎています: 後の時刻を指定してください", pt: "Esse horário já passou: escolha um mais tarde", zh: "该时间已过：请选择之后的时间", es: "Esa hora ya pasó: elige una más tarde", tw: "該時間已過：請選擇較晚的時間", uk: "Цей час уже минув: виберіть інший", fr: "Cette heure est déjà passée : choisissez-en une plus tard", de: "Diese Zeit ist schon vorbei: Wählen Sie eine spätere", tr: "Bu saat geçti: daha geç bir saat seçin", it: "Quell'orario è già passato: scegline uno successivo")
                };
                text(dc, why, r(20, ry + 6, w - 20, ry + 34), WARN, DT_LEFT);
            } else {
                text(dc, &day_heading(picked, page.picked_day.as_ref()), RECT { right: rem_every(w).left - sc(4), ..r(20, ry + 6, w, ry + 34) }, pal().text, DT_LEFT);
                g(Act::RemEvery, rem_every(w), pal().bg, pal().hover, sc(8));
                match every_label(REM_EVERY.get()) {
                    "" => {
                        SelectObject(dc, f_gs);
                        text(dc, "\u{E8EE}", rem_every(w), pal().dim, DT_CENTER); // repeat
                    }
                    label => {
                        SelectObject(dc, f_small);
                        text(dc, label, rem_every(w), pal().accent, DT_CENTER);
                    }
                }
            }
            let (inp, add) = (rem_input(w), rem_add(w));
            fill(dc, inp, mix(card, pal().text, 0.06), sc(10));
            SelectObject(dc, f_small);
            let typed = REM_TEXT.with_borrow(|t| t.clone());
            let inner = RECT { left: inp.left + sc(10), right: inp.right - sc(8), ..inp };
            if !ime::paint(dc, &typed, inner) {
                text(dc, t!("Напр. 15:30 позвонить — Enter", "e.g. 15:30 call mum, then Enter", ja: "例: 15:30 電話 — Enter", pt: "ex.: 15:30 ligar — Enter", zh: "例如 15:30 打电话，回车", es: "p. ej., 15:30 llamar a mamá, luego Enter", tw: "例如：15:30 打電話，按 Enter", uk: "Напр. 15:30 зателефонувати — Enter", fr: "15:30 appeler maman, Entrée", de: "15:30 Mama anrufen, Eingabe", tr: "15:30 annemi ara, Enter", it: "es. 15:30 chiamare la mamma, poi Invio"), inner, pal().dim, DT_LEFT);
            }
            fill(dc, add, pal().accent, sc(10)); // g() only paints while hovered, so the button itself is drawn first
            g(Act::RemAdd, add, pal().accent, mix(pal().accent, pal().text, 0.25), sc(10));
            text(dc, t!("Добавить", "Add", ja: "追加", pt: "Add", zh: "添加", es: "Agregar", tw: "新增", uk: "Додати", fr: "Ajouter", de: "Neu", tr: "Ekle", it: "Aggiungi"), add, pal().bg, DT_CENTER);
            for (i, rm) in rems.iter().enumerate() {
                let top = ry + 74 + 30 * i as i32;
                fill(dc, rem_del(w, i as i32), mix(card, pal().text, 0.08), sc(13)); // the delete button, visible without hover
                text(dc, &format!("{:02}:{:02}", rm.at.3, rm.at.4), r(20, top, 64, top + 26), if crate::rem::missed(rm.at, crate::rem::now()) { WARN } else { pal().accent }, DT_LEFT);
                let label = every_label(rm.every);
                text(dc, &if label.is_empty() { rm.text.clone() } else { format!("{label} · {}", rm.text) }, r(66, top, w - 48, top + 26), pal().text, DT_LEFT);
                let x = rem_del(w, i as i32);
                g(Act::RemDel(i), x, pal().bg, mix(pal().bg, pal().text, 0.12), sc(13));
                SelectObject(dc, f_gs);
                text(dc, "\u{E711}", x, pal().dim, DT_CENTER);
                SelectObject(dc, f_small);
            }
            if *total > REM_ROWS {
                scroll_mark(dc, w, ry + 74, 30 * REM_ROWS as i32 - 4, REM_ROWS, *first, *total);
            }
        }
        if !cm.show_notifs {
            return;
        }
        // notifications
        let ny = cm.note_y;
        fill(dc, r(16, ny - 2, w - 16, ny - 1), pal().line, 0);
        SelectObject(dc, f_semi);
        text(dc, t!("Уведомления", "Notifications", ar: "الإشعارات", ja: "通知", pt: "Notificações", zh: "通知", es: "Notificaciones", de: "Benachrichtigungen", tr: "Bildirimler", tw: "通知", ko: "알림", uk: "Сповіщення", fr: "Notifications", ar: "الإشعارات", de: "Benachrichtigungen", tr: "Bildirimler", it: "Notifiche"), r(20, ny + 6, w - 120, ny + 34), pal().text, DT_LEFT);
        let list = &page.notes;
        match list.as_deref() {
            Some(notes @ [_, ..]) => {
                let clear = r(w - 110, ny + 6, w - 16, ny + 34);
                g(Act::NoteClear, clear, pal().bg, pal().hover, sc(8));
                SelectObject(dc, f_small);
                text(dc, t!("Очистить", "Clear all", ar: "مسح الكل", ja: "すべて消去", pt: "Limpar tudo", zh: "全部清除", es: "Borrar todo", de: "Alle löschen", fr: "Tout effacer", tr: "Hepsini temizle", tw: "全部清除", uk: "Очистити", it: "Cancella tutto"), clear, pal().dim, DT_CENTER);
                if READING.get().is_none() && page.total > crate::notif::ROWS {
                    scroll_mark(dc, w, ny + 40, NOTES_H - 48, crate::notif::ROWS, page.first, page.total);
                }
                for (n, rect, x) in note_cards(notes, w) {
                    g(Act::NoteOpen(n.id), rect, card, mix(card, pal().text, 0.06), sc(10));
                    SelectObject(dc, f_label);
                    let title = RECT { left: sc(24), top: rect.top + sc(6), right: sc(w - 56), bottom: rect.top + sc(24) };
                    text(dc, &n.app, title, pal().text, DT_LEFT);
                    SelectObject(dc, f_small);
                    let area = RECT { left: title.left, top: rect.top + sc(26), right: title.right, bottom: rect.bottom - sc(6) };
                    if READING.get() == Some(n.id) {
                        let flags = DT_WORDBREAK | DT_NOPREFIX;
                        let (_, h) = winrust_common::dwrite::measure_text(dc, &n.text, area.right - area.left, flags);
                        let offset = NOTE_SCROLL.get().min((h - (area.bottom - area.top)).max(0));
                        NOTE_SCROLL.set(offset);
                        let height = area.bottom - area.top;
                        if h > height {
                            let thumb = (height * height / h).max(sc(12));
                            let y = area.top + (height - thumb) * offset / (h - height);
                            fill(dc, RECT { left: sc(w - 10), top: y, right: sc(w - 7), bottom: y + thumb }, pal().dim, sc(2));
                        }
                        let body = RECT { top: area.top - offset, bottom: area.top + h - offset, ..area };
                        winrust_common::dwrite::draw_text_clipped(dc, &n.text, body, area, pal().dim, flags);
                    } else {
                        text(dc, &n.text, area, pal().dim, DT_LEFT);
                    }
                    g(Act::Note(n.id), x, card, mix(card, pal().text, 0.12), sc(14));
                    SelectObject(dc, f_gs);
                    text(dc, "\u{E711}", x, pal().dim, DT_CENTER);
                }
            }
            other => {
                SelectObject(dc, f_small);
                let msg = if other.is_some() { t!("Новых уведомлений нет", "No new notifications", ar: "لا توجد إشعارات جديدة", ja: "新しい通知はありません", pt: "Nenhuma notificação nova", zh: "没有新通知", es: "No hay notificaciones nuevas", de: "Keine neuen Benachrichtigungen", fr: "Aucune nouvelle notification", tr: "Yeni bildirim yok", tw: "沒有新通知", uk: "Нових сповіщень немає", it: "Nessuna nuova notifica") } else { t!("Windows не отдаёт уведомления", "Windows does not share notifications", ar: "لا يشارك Windows الإشعارات", ja: "Windows が通知を共有していません", pt: "O Windows não compartilha as notificações", zh: "Windows 未提供通知", es: "Windows no comparte las notificaciones", de: "Windows gibt keine Benachrichtigungen weiter", fr: "Windows ne partage pas les notifications", tr: "Windows bildirimleri paylaşmıyor", tw: "Windows 未提供通知", uk: "Windows не передає сповіщення", it: "Windows non condivide le notifiche") };
                text(dc, msg, r(16, ny + 72, w - 16, ny + 100), pal().dim, DT_CENTER);
            }
        }
}
