//! Painting the overview: its cards and every part in them.

use super::state::Disp;
use super::*;
use std::sync::Arc;

pub(crate) fn connected_text() -> &'static str {
    t!("Подключено", "Connected", ar: "متصل", ja: "接続済み", pt: "Conectado", zh: "已连接", cs: "Připojeno", es: "Conectado", de: "Verbunden", fr: "Connecté", tr: "Bağlı", tw: "已連線", ko: "연결됨", uk: "Підключено", pl: "Połączono")
}

pub(crate) fn title() -> &'static str {
    t!("Экран и система", "Display & System", ar: "العرض والنظام", ja: "ディスプレイとシステム", pt: "Tela e sistema", zh: "显示与系统", cs: "Displej a systém", es: "Pantalla y sistema", de: "Anzeige und System", fr: "Écran et système", tr: "Ekran ve sistem", tw: "顯示與系統", ko: "디스플레이 및 시스템", uk: "Екран і система", pl: "Ekran i system")
}

pub(crate) fn subtitle() -> String {
    let what = t!("Управление системой", "System controls", ar: "عناصر التحكم في النظام", ja: "システムの操作", pt: "Controles do sistema", zh: "系统控制", cs: "Ovládání systému", es: "Controles del sistema", de: "Systemsteuerung", fr: "Commandes du système", tr: "Sistem denetimleri", tw: "系統控制", ko: "시스템 제어", uk: "Керування системою", pl: "Sterowanie systemem");
    DISP.with_borrow(|d| if d.name.is_empty() { what.into() } else { format!("{what} • {}", d.name) })
}

/// "C: 338 of 476 GB used": how much of the drive is used, in one unit.
fn disk_text(letter: char, free: u64, total: u64) -> String {
    let gb = |b: u64| (b as f64 / (1u64 << 30) as f64).round() as u64;
    format!("{letter}: {}", drive_used_text(&gb(total.saturating_sub(free)).to_string(), &format!("{} GB", gb(total))))
}

pub(crate) unsafe fn paint(mem: HDC, a: &App, t: &Theme, cw: i32, ch: i32, scroll: i32, ink: &mut Ink) {
    let p = |v: i32| v * a.dpi / 96;
    let rd = |v: i32| if t.square { 0 } else { p(v) };
    let lay = geometry(cw, a.dpi);
    let (snap, d) = (SNAP.with_borrow(Arc::clone), DISP.with_borrow(Disp::clone));
    let (level, bt, wu) = (bright::level(), bt::state(), wu::state());
    let lit_k = fx::FX.with_borrow_mut(|f| f.row_hover(a.hover));
    let night = fx::FX.with_borrow_mut(|f| f.knob(usize::MAX, d.night));
    let on = |r: &RECT| place(r, cw, a.dpi, scroll);
    let visible = |r: &RECT| r.bottom > p(HEAD) && r.top < ch;
    let label = |page: usize, want: &dyn Fn(&Row) -> bool| a.pages[page].rows.iter().find(|r| want(r)).and_then(find::label).unwrap_or_default();
    let above = |r: RECT, dy: i32| RECT { top: r.top - p(dy), bottom: r.top - p(dy) + p(20), ..r };
    let white = rgb(255, 255, 255);
    let icon = |page: usize| if t.square { t.accent } else if t.light { ICONS[page].1 } else { mix(ICONS[page].1, white, 0.35) };
    unsafe {
        glass::with_canvas(mem, |g| {
            for c in lay.cards.iter().map(on).filter(visible) {
                glass::card(g, c, t, rd(28));
            }
            for (i, (part, r)) in lay.parts.iter().enumerate() {
                let r = on(r);
                if !visible(&r) {
                    continue;
                }
                let lit = if a.hover == Some(i) { lit_k } else { 0.0 };
                let box_text = RECT { left: r.left + p(12), right: r.right - p(12), ..r };
                let row = above(r, 20);
                match *part {
                    Part::Title(page) => {
                        let name = match page {
                            NET_PAGE => t!("Сеть и устройства", "Network & devices", ar: "الشبكة والأجهزة", ja: "ネットワークとデバイス", pt: "Rede e dispositivos", zh: "网络和设备", cs: "Síť a zařízení", es: "Red y dispositivos", de: "Netzwerk und Geräte", fr: "Réseau et appareils", tr: "Ağ ve aygıtlar", tw: "網路與裝置", ko: "네트워크 및 장치", uk: "Мережа та пристрої", pl: "Sieć i urządzenia"),
                            _ => &a.pages[page].title,
                        };
                        ink.icon(16.0, ICONS[page].0, RECT { right: r.left + p(18), ..r }, icon(page), DT_LEFT);
                        ink.bold(14.5, name, RECT { left: r.left + p(26), right: r.right - p(20), ..r }, t.fg, DT_LEFT);
                        ink.icon(11.0, "\u{E76C}", r, mix(t.dim, t.accent, lit), DT_RIGHT);
                    }
                    Part::Bright => {
                        glass::slider(g, r.left, r.right, (r.top + r.bottom) / 2, level, glass::blue(t), t, a.dpi);
                        ink.body(13.5, brightness_text(), row, mix(t.dim, t.fg, 0.6), DT_LEFT);
                        ink.bold(13.5, &percent_text(level), row, t.fg, DT_RIGHT);
                    }
                    Part::Vol => {
                        glass::slider(g, r.left, r.right, (r.top + r.bottom) / 2, snap.volume, glass::sound(t), t, a.dpi);
                        ink.body(13.5, label(1, &|r| matches!(r, Row::Slider(_, Dial::Sound(audio::Src::Out), ..))), row, mix(t.dim, t.fg, 0.6), DT_LEFT);
                        ink.bold(13.5, &percent_text(snap.volume), row, t.fg, DT_RIGHT);
                    }
                    Part::Scale | Part::Out => {
                        glass::field(g, r, t, rd(16), lit);
                        let (value, name) = if *part == Part::Out {
                            (snap.out.as_str(), label(1, &|r| matches!(r, Row::Cycle(_, _, Op::OutDev))))
                        } else {
                            (d.scale.as_str(), label(0, &|r| matches!(r, Row::Cycle(_, _, Op::Scale))))
                        };
                        ink.body(13.5, value, RECT { right: box_text.right - p(18), ..box_text }, t.fg, DT_LEFT);
                        ink.icon(11.0, "\u{E70D}", box_text, t.dim, DT_RIGHT);
                        let name_at = if *part == Part::Out { above(r, 24) } else { RECT { left: 2 * r.left - r.right, right: r.left - p(8), ..r } };
                        ink.body(13.5, name, name_at, mix(t.dim, t.fg, 0.6), DT_LEFT);
                    }
                    Part::Hz(k) => {
                        let hz = d.rates[d.segs[k]];
                        if k == 0 {
                            let band = RECT { right: r.left + p(lay.cards[0].right - lay.cards[0].left - 2 * PAD), ..r };
                            glass::field(g, band, t, rd(16), 0.0);
                            ink.body(13.5, label(0, &|r| matches!(r, Row::Cycle(_, _, Op::Hz))), above(band, 24), mix(t.dim, t.fg, 0.6), DT_LEFT);
                        } else {
                            glass::fill_rounded_on(g, RECT { left: r.left, right: r.left + 1, top: r.top + p(8), bottom: r.bottom - p(8) }, t.fg, 0.16, 0);
                        }
                        let cur = d.cur.is_some_and(|c| c.hz == hz);
                        let cell = RECT { left: r.left + p(2), top: r.top + p(2), right: r.right - p(2), bottom: r.bottom - p(2) };
                        if cur {
                            glass::field(g, cell, t, rd(13), 1.0);
                        } else {
                            glass::fill_rounded_on(g, cell, t.fg, 0.07 * lit, rd(13));
                        }
                        let s = format!("{hz} Hz");
                        if cur { ink.bold(13.5, &s, r, t.fg, DT_CENTER) } else { ink.body(13.5, &s, r, mix(t.dim, t.fg, 0.4), DT_CENTER) }
                    }
                    Part::Night => {
                        ink.body(13.5, label(0, &|r| matches!(r, Row::Cycle(_, _, Op::Night))), r, t.fg, DT_LEFT);
                        glass::switch(g, r.right, (r.top + r.bottom) / 2, Some(night), t, a.dpi, true);
                        glass::fill_rounded_on(g, RECT { top: r.bottom + p(8), bottom: r.bottom + p(8) + 1, ..r }, t.fg, 0.12, 0);
                    }
                    Part::Res => {
                        glass::fill_rounded_on(g, r, t.fg, 0.07 * lit, rd(16));
                        let text = d.cur.map_or("?".into(), |c| {
                            let best = d.best == Some((c.w, c.h));
                            format!("{} × {}{}", c.w, c.h, if best { t!(" (рекомендуется)", " (Recommended)", ar: " (موصى به)", ja: " (推奨)", pt: " (recomendada)", zh: "（推荐）", cs: " (doporučeno)", es: " (recomendada)", de: " (empfohlen)", fr: " (recommandée)", tr: " (önerilen)", tw: "（建議）", ko: " (권장)", uk: " (рекомендовано)", pl: " (Zalecane)") } else { "" })
                        });
                        ink.body(13.5, &text, RECT { right: box_text.right - p(18), ..box_text }, t.fg, DT_LEFT);
                        ink.icon(11.0, "\u{E70D}", box_text, t.dim, DT_RIGHT);
                    }
                    Part::Disk => {
                        glass::field(g, r, t, rd(16), lit);
                        if let Some((letter, free, total)) = snap.disk.filter(|d| d.2 > 0) {
                            let used = (1.0 - free as f32 / total as f32).clamp(0.0, 1.0);
                            let full = RECT { right: r.left + ((r.right - r.left) as f32 * used) as i32, ..r };
                            glass::fill_rounded_on(g, full, if used > 0.92 { winrust_common::style::BAD } else { t.accent }, 0.38, rd(16));
                            ink.body(12.0, &disk_text(letter, free, total), RECT { left: r.left + p(8), right: r.right - p(4), ..r }, t.fg, DT_LEFT);
                        }
                    }
                    Part::Power => {
                        glass::field(g, r, t, rd(16), lit);
                        ink.body(12.0, &snap.power, RECT { left: r.left + p(8), right: r.right - p(4), ..r }, mix(t.dim, t.fg, 0.6), DT_LEFT);
                    }
                    Part::Net | Part::Bt => {
                        glass::field(g, r, t, rd(16), lit);
                        let net = *part == Part::Net;
                        let (glyph, text, dot) = if net {
                            match &snap.net {
                                Some(n) => (if n.wifi { "\u{E701}" } else { "\u{E839}" }, format!("{}: {}", if n.wifi { "Wi-Fi" } else { "Ethernet" }, n.name), Some(if n.good { winrust_common::style::GOOD } else { sidebar::warn(t) })),
                                None => ("\u{E774}", t!("Не подключено", "Not connected", ar: "غير متصل", ja: "未接続", pt: "Não conectado", zh: "未连接", cs: "Nepřipojeno", es: "No conectado", de: "Nicht verbunden", fr: "Non connecté", tr: "Bağlı değil", tw: "未連線", ko: "연결 안 됨", uk: "Не підключено", pl: "Nie połączono").into(), Some(t.off)),
                            }
                        } else {
                            let on: Vec<&str> = bt.paired.iter().filter(|d| d.connected).map(|d| d.name.as_str()).collect();
                            let s = match bt.bt {
                                None => t!("нет адаптера", "no adapter", ar: "لا يوجد محوّل", ja: "アダプターなし", pt: "sem adaptador", zh: "无适配器", cs: "žádný adaptér", es: "sin adaptador", de: "kein Adapter", fr: "aucun adaptateur", tr: "bağdaştırıcı yok", tw: "無介面卡", ko: "어댑터 없음", uk: "немає адаптера", pl: "brak karty sieciowej").into(),
                                Some(true) if !on.is_empty() => on.join(", "),
                                Some(b) => security::on_label(b),
                            };
                            ("\u{E702}", format!("Bluetooth: {s}"), None)
                        };
                        ink.icon(14.0, glyph, RECT { right: r.left + p(34), ..r }, icon(if net { NET_PAGE } else { BT_PAGE }), DT_CENTER);
                        ink.body(13.5, &text, RECT { left: r.left + p(36), right: r.right - p(28), ..r }, t.fg, DT_LEFT);
                        if let Some(c) = dot {
                            let (x, y) = (r.right - p(18), (r.top + r.bottom) / 2);
                            glass::fill_rounded_on(g, RECT { left: x - p(4), top: y - p(4), right: x + p(4), bottom: y + p(4) }, c, 1.0, rd(8));
                        }
                    }
                    Part::Update => {
                        let none = wu.busy.is_none() && wu.found.as_ref().is_some_and(|f| wu::available(f) == 0);
                        let text = match (&wu.busy, &wu.found, &snap.checked) {
                            (None, None, Some(day)) => tf!("Последняя проверка: {}", "Last checked: {}", ar: "آخر تحقق: {}", ja: "前回の確認: {}", pt: "Última verificação: {}", zh: "上次检查：{}", cs: "Poslední kontrola: {}", es: "Última comprobación: {}", de: "Letzte Prüfung: {}", fr: "Dernière vérification : {}", tr: "Son denetim: {}", tw: "上次檢查：{}", ko: "마지막 확인: {}", uk: "Остання перевірка: {}", pl: "Ostatnie sprawdzenie: {}", day),
                            _ => wu_status(&wu),
                        };
                        let r = RECT { right: (r.left + p(48) + text_width(mem, a.fonts[0], &text)).min(r.right), ..r };
                        if none { glass::chosen(g, r, t, rd(16)) } else { glass::field(g, r, t, rd(16), lit) }
                        ink.icon(14.0, if none { "\u{E73E}" } else { "\u{E895}" }, RECT { right: r.left + p(34), ..r }, if none { sidebar::good(t) } else { icon(WU_PAGE) }, DT_CENTER);
                        ink.body(13.5, &text, RECT { left: r.left + p(36), right: r.right - p(4), ..r }, t.fg, DT_LEFT);
                    }
                    Part::Check => {
                        let s = t!("Проверить", "Check now", ar: "التحقق الآن", ja: "今すぐ確認", pt: "Verificar agora", zh: "立即检查", cs: "Zkontrolovat", es: "Comprobar", de: "Jetzt prüfen", fr: "Vérifier", tr: "Şimdi denetle", tw: "立即檢查", ko: "지금 확인", uk: "Перевірити", pl: "Sprawdź teraz");
                        let r = RECT { left: (r.right - p(32) - text_width(mem, a.fonts[0], s)).max(r.left), ..r };
                        glass::field(g, r, t, rd(16), lit);
                        ink.body(13.5, s, r, if wu.busy.is_some() { t.dim } else { t.fg }, DT_CENTER);
                    }
                    Part::Tile(k) => {
                        let page = TILES[k];
                        glass::field(g, r, t, rd(18), lit);
                        let (sub, ok) = match page {
                            SECURITY_PAGE => (snap.secure.map(|ok| if ok { t!("Система защищена", "System protected", ar: "النظام محمي", ja: "システムは保護されています", pt: "Sistema protegido", zh: "系统受保护", cs: "Systém je chráněn", es: "Sistema protegido", de: "System geschützt", fr: "Système protégé", tr: "Sistem korunuyor", tw: "系統受保護", ko: "시스템이 보호됨", uk: "Систему захищено", pl: "System chroniony") } else { t!("Требует внимания", "Needs attention", ar: "يحتاج إلى انتباه", ja: "確認が必要です", pt: "Requer atenção", zh: "需要注意", cs: "Vyžaduje pozornost", es: "Requiere atención", de: "Aktion erforderlich", fr: "Attention requise", tr: "Dikkat gerekiyor", tw: "需要注意", ko: "주의 필요", uk: "Потребує уваги", pl: "Wymaga uwagi") }.to_string()), snap.secure),
                            SHORTCUTS_PAGE if snap.shortcuts > 0 => (Some(tf!("Активно: {}", "{} active", ar: "{} نشط", ja: "有効: {}", pt: "{} ativos", zh: "已启用 {} 个", cs: "Aktivních: {}", es: "{} activos", de: "{} aktiv", fr: "{} actifs", tr: "{} etkin", tw: "已啟用 {} 個", ko: "{}개 사용 중", uk: "Активних: {}", pl: "{} aktywnych", snap.shortcuts)), None),
                            _ => (None, None),
                        };
                        let color = match ok {
                            Some(true) => sidebar::good(t),
                            Some(false) => sidebar::warn(t),
                            None => icon(page),
                        };
                        ink.icon(18.0, ICONS[page].0, RECT { right: r.left + p(38), ..r }, color, DT_CENTER);
                        let tr = RECT { left: r.left + p(40), right: r.right - p(6), ..r };
                        if let Some(sub) = sub {
                            ink.body(13.5, &a.pages[page].title, RECT { top: r.top + p(6), bottom: r.top + p(26), ..tr }, t.fg, DT_LEFT);
                            ink.body(12.0, &sub, RECT { top: r.top + p(24), bottom: r.top + p(42), ..tr }, t.dim, DT_LEFT);
                        } else {
                            ink.body(13.5, &a.pages[page].title, tr, t.fg, DT_LEFT);
                        }
                    }
                }
            }
            if let Some(c) = lay.cards.last().map(on).filter(visible) {
                ink.bold(14.5, t!("Безопасность и настройки", "Security & settings", ar: "الأمان والإعدادات", ja: "セキュリティと設定", pt: "Segurança e ajustes", zh: "安全与设置", cs: "Zabezpečení a nastavení", es: "Seguridad y ajustes", de: "Sicherheit und Einstellungen", fr: "Sécurité et réglages", tr: "Güvenlik ve ayarlar", tw: "安全性與設定", ko: "보안 및 설정", uk: "Безпека та налаштування", pl: "Zabezpieczenia i ustawienia"), RECT { left: c.left + p(PAD), top: c.top + p(8), right: c.right - p(PAD), bottom: c.top + p(36) }, t.fg, DT_LEFT);
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn disk_text_includes_drive_letter_and_used_of_total() {
        assert_eq!(disk_text('C', 190 << 30, 1862 << 30), format!("C: {}", drive_used_text("1672", "1862 GB")));
        assert_eq!(disk_text('D', 600 << 30, 500 << 30), format!("D: {}", drive_used_text("0", "500 GB")));
    }
}
