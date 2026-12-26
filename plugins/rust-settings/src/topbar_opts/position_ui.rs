//! Clickable 4-card Taskbar position picker (Bottom, Top, Left, Right).

use crate::*;
use winrust_common::style as st;

fn pos_card_x(i: usize, left: i32, right: i32, dpi: i32) -> (i32, i32) {
    let p = |v: i32| v * dpi / 96;
    let gap = p(14);
    let cw = ((right - left - p(32) - gap * 3) / 4).clamp(p(64), p(132));
    let x = left + p(16) + i as i32 * (cw + gap);
    (x, x + cw)
}

pub(crate) fn pick_position(x: i32, left: i32, right: i32, dpi: i32) {
    if let Some(i) = (0..4).find(|&i| { let (a, b) = pos_card_x(i, left, right, dpi); x >= a && x < b }) {
        look::choose(0, i);
    }
}

pub(crate) unsafe fn paint_position(dc: HDC, ink: &mut Ink, r: RECT, t: &Theme, dpi: i32) {
    let p = |v: i32| v * dpi / 96;
    let rd = |v: i32| if t.square { 0 } else { p(v) };
    let cur = [st::Side::Bottom, st::Side::Top, st::Side::Left, st::Side::Right]
        .iter().position(|&s| s == if st::tiling_top() { st::Side::Top } else { st::side() }).unwrap_or(0);
    let names = [
        t!("Снизу", "Bottom", ar: "الأسفل", ja: "下", pt: "Embaixo", zh: "底部", es: "Abajo", de: "Unten", fr: "Bas", tr: "Alt", tw: "底部", ko: "아래", uk: "Знизу", it: "In basso"),
        t!("Сверху", "Top", ar: "الأعلى", ja: "上", pt: "Em cima", zh: "顶部", es: "Arriba", de: "Oben", fr: "Haut", tr: "Üst", tw: "頂端", ko: "위", uk: "Зверху", it: "In alto"),
        t!("Слева", "Left", ar: "اليسار", ja: "左", pt: "Esquerda", zh: "左侧", es: "Izquierda", de: "Links", fr: "Gauche", tr: "Sol", tw: "左側", ko: "왼쪽", uk: "Ліворуч", it: "A sinistra"),
        t!("Справа", "Right", ar: "اليمين", ja: "右", pt: "Direita", zh: "右侧", es: "Derecha", de: "Rechts", fr: "Droite", tr: "Sağ", tw: "右側", ko: "오른쪽", uk: "Праворуч", it: "A destra"),
    ];
    let scr_bg = if t.light { mix(t.bg, rgb(255, 255, 255), 0.7) } else { rgb(8, 10, 14) };
    let strip_col = if t.light { mix(t.bg, t.fg, 0.14) } else { rgb(36, 40, 48) };
    let dot_col = if t.light { mix(t.fg, t.card, 0.35) } else { rgb(175, 182, 196) };
    let idle_bd = mix(t.fg, t.card, 0.72);
    for (i, &name) in names.iter().enumerate() {
        let (x0, x1) = pos_card_x(i, r.left, r.right, dpi);
        let mon = RECT { left: x0, top: r.top + p(12), right: x1, bottom: r.top + p(76) };
        let sel = i == cur;
        let b = p(if sel { 2 } else { 1 });
        let inner = RECT { left: mon.left + b, top: mon.top + b, right: mon.right - b, bottom: mon.bottom - b };
        let (bar, horiz) = match i {
            0 => (RECT { top: inner.bottom - p(12), ..inner }, true),
            1 => (RECT { bottom: inner.top + p(12), ..inner }, true),
            2 => (RECT { right: inner.left + p(13), ..inner }, false),
            _ => (RECT { left: inner.right - p(13), ..inner }, false),
        };
        unsafe {
            glass::with_canvas(dc, |g| {
                glass::fill_rounded_on(g, mon, if sel { t.accent } else { idle_bd }, 1.0, rd(14));
                glass::fill_rounded_on(g, inner, scr_bg, 1.0, rd(11));
                glass::fill_rounded_on(g, bar, strip_col, 0.96, rd(6));
                let (d, gap) = (p(4), p(3));
                let span = d * 5 + gap * 4;
                for k in 0..5 {
                    let dot = if horiz {
                        let dx = (bar.left + bar.right - span) / 2 + k * (d + gap);
                        let dy = (bar.top + bar.bottom - d) / 2;
                        RECT { left: dx, top: dy, right: dx + d, bottom: dy + d }
                    } else {
                        let dx = (bar.left + bar.right - d) / 2;
                        let dy = (bar.top + bar.bottom - span) / 2 + k * (d + gap);
                        RECT { left: dx, top: dy, right: dx + d, bottom: dy + d }
                    };
                    glass::fill_rounded_on(g, dot, dot_col, 0.92, rd(d));
                }
            });
            ink.body(12.5, name, RECT { left: x0, top: mon.bottom + p(4), right: x1, bottom: r.bottom - p(4) }, if sel { t.fg } else { t.dim }, DT_CENTER);
        }
    }
}

/// 0 Restart, 1 Hibernate, 2 Shut down, by the number the bar reads (`pill_keys` in topbar's power/actions.rs).
pub(super) const POWER_ORDERS: [[u8; 3]; 6] = [[0, 1, 2], [0, 2, 1], [1, 0, 2], [1, 2, 0], [2, 1, 0], [2, 0, 1]];

pub(super) fn shift_power_order(order_id: u32, slot: usize) -> u32 {
    let mut seq = POWER_ORDERS[order_id.min(5) as usize];
    let s = slot.min(2);
    seq.swap(s, (s + 1) % 3);
    POWER_ORDERS.iter().position(|o| *o == seq).unwrap_or(0) as u32
}

fn power_pill_rect(i: usize, inner_right: i32, r: RECT, dpi: i32) -> RECT {
    let p = |v: i32| v * dpi / 96;
    let (pw, gap) = (p(96), p(8));
    let start = inner_right - (pw * 3 + gap * 2);
    let left = start + i as i32 * (pw + gap);
    RECT { left, top: r.top + p(10), right: left + pw, bottom: r.bottom - p(10) }
}

pub(crate) fn click_power_order(x: i32, left: i32, right: i32, dpi: i32) {
    let p = |v: i32| v * dpi / 96;
    let r = RECT { left: 0, top: 0, right: 0, bottom: p(ROW_H) };
    if let Some(slot) = (0..3).find(|&i| { let pr = power_pill_rect(i, right - p(18), r, dpi); x >= pr.left && x < pr.right }) {
        let next = shift_power_order(super::read_opt("topbar-power-order.txt"), slot);
        super::write_opt("topbar-power-order.txt", next, 0);
    }
    let _ = left;
}

pub(crate) unsafe fn paint_power_order(dc: HDC, ink: &mut Ink, r: RECT, t: &Theme, dpi: i32) {
    let p = |v: i32| v * dpi / 96;
    let rd = |v: i32| if t.square { 0 } else { p(v) };
    let inner = RECT { left: r.left + p(18), right: r.right - p(18), ..r };
    let first_pr = power_pill_rect(0, inner.right, r, dpi);
    let lr = RECT { left: inner.left, right: (first_pr.left - p(10)).max(inner.left), ..inner };
    let title = t!("Порядок кнопок питания", "Power button order", tw: "電源按鈕順序", zh: "电源按钮顺序", es: "Orden de los botones de energía", uk: "Порядок кнопок живлення", ar: "ترتيب أزرار الطاقة", fr: "Ordre des boutons d’alimentation", de: "Reihenfolge der Ein/Aus-Schaltflächen", tr: "Güç düğmelerinin sırası", it: "Ordine dei pulsanti di alimentazione");
    let hint = t!("Нажмите кнопку, чтобы сдвинуть", "Click a button to move it right", zh: "点击按钮向右移动", tw: "按一下按鈕向右移動", es: "Clic para mover a la derecha", ja: "クリックで右へ移動", pt: "Clique para mover à direita", uk: "Натисніть, щоб зсунути праворуч", ar: "انقر على زر لنقله إلى اليمين", fr: "Cliquez sur un bouton pour le déplacer à droite", de: "Klicken Sie auf eine Schaltfläche, um sie nach rechts zu verschieben", tr: "Sağa taşımak için bir düğmeye tıklayın", it: "Fai clic su un pulsante per spostarlo a destra");
    let seq = POWER_ORDERS[super::read_opt("topbar-power-order.txt").min(5) as usize];
    let faces = [
        ("\u{E777}", t!("Перезагр.", "Restart", ar: "إعادة التشغيل", zh: "重启", tw: "重新啟動", es: "Reiniciar", ja: "再起動", pt: "Reiniciar", uk: "Перезагр.", fr: "Redémarrer", de: "Neu starten", tr: "Y. başlat", it: "Riavvia")),
        ("\u{E823}", t!("Гибернац.", "Hibernate", ar: "الإسبات", zh: "休眠", tw: "休眠", es: "Hibernar", ja: "休止状態", pt: "Hibernar", uk: "Гібернац.", fr: "Hiberner", de: "Ruhezust.", tr: "Beklet", it: "Ibernazione")),
        ("\u{E7E8}", t!("Выключ.", "Shut down", ar: "إيقاف التشغيل", zh: "关机", tw: "關機", es: "Apagar", ja: "終了", pt: "Desligar", uk: "Вимкнути", fr: "Arrêter", de: "Ausschalten", tr: "Kapat", it: "Arresta il sistema")),
    ];
    let pill_bg = if t.light { mix(t.card, t.fg, 0.08) } else { mix(t.card, t.fg, 0.12) };
    let pill_bd = mix(t.fg, t.card, 0.65);
    let (pw, gap) = (p(96), p(8));
    let start = inner.right - (pw * 3 + gap * 2);
    let mut items: Vec<(u8, f32, bool, RECT)> = (0..3u8).map(|id| {
        let target = seq.iter().position(|&x| x == id).unwrap_or(0) as f32;
        let cur = fx::FX.with_borrow_mut(|f| f.preview(8 + id as usize, target, 18.0));
        let left = start + (cur * (pw + gap) as f32).round() as i32;
        let moving = (cur - target).abs() > 0.02;
        (id, cur, moving, RECT { left, top: r.top + p(10), right: left + pw, bottom: r.bottom - p(10) })
    }).collect();
    // Draw moving pills last so a sliding pill passes in front cleanly.
    items.sort_by_key(|x| x.2);
    unsafe {
        draw::row_label(ink, title, Some(hint), r, lr, t.fg, t.dim, &p);
        glass::with_canvas(dc, |g| {
            for &(_, _, moving, pr) in &items {
                let bd = if moving { mix(pill_bd, t.accent, 0.65) } else { pill_bd };
                glass::fill_rounded_on(g, pr, bd, if moving { 0.85 } else { 0.55 }, rd(14));
                glass::fill_rounded_on(g, RECT { left: pr.left + 1, top: pr.top + 1, right: pr.right - 1, bottom: pr.bottom - 1 }, pill_bg, 0.96, rd(12));
            }
        });
        for (id, _, _, pr) in items {
            let (glyph, lbl) = faces[id as usize];
            ink.icon(11.5, glyph, RECT { left: pr.left + p(8), right: pr.left + p(24), ..pr }, if id == 2 { winrust_common::style::BAD } else { t.accent }, DT_CENTER);
            ink.body(12.0, lbl, RECT { left: pr.left + p(25), right: pr.right - p(6), ..pr }, t.fg, DT_LEFT);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn power_order_pills_cycle_cleanly() {
        assert_eq!(shift_power_order(0, 0), 2); // [R,H,S] -> [H,R,S]
        assert_eq!(shift_power_order(0, 1), 1); // [R,H,S] -> [R,S,H]
        assert_eq!(shift_power_order(0, 2), 4); // [R,H,S] -> [S,H,R]
        assert_eq!(shift_power_order(4, 1), 5); // [S,H,R] -> [S,R,H]
    }
}
