use super::{Theme, shape, text, text_w};
use crate::state::*;
use windows_sys::Win32::{
    Foundation::RECT,
    Graphics::Gdi::*,
};
use winrust_common::shortcuts as sc;
use winrust_common::style::mix;

fn scale_p(dpi: i32, v: i32) -> i32 {
    (v as f64 * dpi as f64 / 96.0).round() as i32
}

fn scale_pr(dpi: i32, r: [i32; 4]) -> RECT {
    RECT { left: scale_p(dpi, r[0]), top: scale_p(dpi, r[1]), right: scale_p(dpi, r[2]), bottom: scale_p(dpi, r[3]) }
}

fn scale_rd(dpi: i32, square: bool, v: i32) -> i32 {
    if square { 0 } else { scale_p(dpi, v) }
}

pub(super) unsafe fn draw_sidebar(mem: HDC, a: &App, t: &Theme, on_accent: u32, ch: i32, ch_log: i32) {
    let p = |v: i32| scale_p(a.dpi, v);
    let pr = |r: [i32; 4]| scale_pr(a.dpi, r);
    let rd = |v: i32| scale_rd(a.dpi, t.square, v);
    let (f_body, f_ico, f_sm, f_bold) = (a.fonts[0], a.fonts[2], a.fonts[3], a.fonts[4]);
        // sidebar
        shape(mem, RECT { left: 0, top: 0, right: p(SIDE_W), bottom: ch }, t.side, 0);
        shape(mem, RECT { left: p(SIDE_W) - 1, top: 0, right: p(SIDE_W), bottom: ch }, t.sep, 0);

        // search box
        let sr = pr(search_rect());
        let anim = smoothstep(a.search_anim);
        let search_hot = a.hover == Some(Hit::Search);
        let base_border = if search_hot { mix(t.sep, t.fg, 0.18) } else { t.sep };
        let base_fill = if search_hot { t.hover } else { t.card };
        let base_ico = if search_hot { mix(t.dim, t.fg, 0.35) } else { t.dim };
        let border = mix(base_border, t.accent, anim);
        let fill = mix(base_fill, mix(t.card, t.accent, 0.08), anim);
        let ico_col = mix(base_ico, t.accent, anim);
        shape(mem, sr, border, rd(12));
        shape(mem, RECT { left: sr.left + 1, top: sr.top + 1, right: sr.right - 1, bottom: sr.bottom - 1 }, fill, rd(10));
        if anim > 0.01 {
            let inset = if t.square { p(2) } else { p(6) };
            let half_w = (((sr.right - sr.left) - inset * 2).max(0) as f32 * anim * 0.5).round() as i32;
            let cx = (sr.left + sr.right) / 2;
            let bar_h = p(2).max(2);
            shape(mem, RECT { left: cx - half_w, top: sr.bottom - bar_h, right: cx + half_w, bottom: sr.bottom }, t.accent, if t.square { 0 } else { bar_h });
        }
        text(mem, f_ico, "\u{E721}", RECT { left: sr.left + p(10), top: sr.top, right: sr.left + p(28), bottom: sr.bottom }, ico_col, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
        let q_empty = a.query.is_empty();
        let q_str = if q_empty { t!("Поиск клавиш…", "Search shortcuts…", ar: "البحث في الاختصارات…", ja: "ショートカットを検索…", pt: "Pesquisar atalhos…", zh: "搜索快捷键…", es: "Buscar atajos…", tw: "搜尋快速鍵…", uk: "Пошук клавіш…", fr: "Rechercher un raccourci…", de: "Tastenkürzel suchen…", tr: "Kısayol ara…", it: "Cerca scorciatoie…") } else { a.query.as_str() };
        let (tx_l, tx_r) = (sr.left + p(32), sr.right - p(10));
        text(mem, f_sm, q_str, RECT { left: tx_l, top: sr.top, right: tx_r, bottom: sr.bottom }, if q_empty { t.dim } else { t.fg }, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS);
        if a.search_focused && a.search_caret_on {
            let tw = if q_empty { 0 } else { text_w(mem, f_sm, &a.query) };
            let pad = if q_empty { 0 } else { p(1) };
            let cx = (tx_l + tw + pad).min(tx_r);
            let cw = p(1).max(1);
            shape(mem, RECT { left: cx, top: sr.top + p(7), right: cx + cw, bottom: sr.bottom - p(7) }, t.accent, 0);
        }

        // nav items
        let tools = sidebar_tools(&a.installed, a.show_all);
        for idx in 0..=tools.len() {
            let r = pr(nav_rect(idx));
            let active = match idx {
                0 => a.nav.is_none(),
                i => a.nav == Some(tools[i - 1]),
            };
            let hot = a.hover == Some(Hit::Nav(idx));
            if active || hot {
                shape(mem, r, if active { t.sel } else { t.hover }, rd(12));
            }
            if active {
                shape(mem, RECT { left: r.left + p(2), top: r.top + p(7), right: r.left + p(5), bottom: r.bottom - p(7) }, t.accent, rd(4));
            }
            let (glyph, col, label, badge) = if idx == 0 {
                let n = customized_count(&a.table, None);
                ("\u{E765}", t.accent, t!("Все установленные", "All installed", ar: "الكل مثبّت", ja: "インストール済みすべて", pt: "Todos instalados", zh: "全部已安装", es: "Todos los instalados", tw: "全部已安裝", uk: "Усі встановлені", fr: "Tous les programmes", de: "Alle installierten", tr: "Tüm yüklü olanlar", it: "Tutti gli installati"), n)
            } else {
                let tl = tools[idx - 1];
                (tl.glyph(), tl.color(), tl.name(), customized_count(&a.table, Some(tl)))
            };
            let tile = RECT { left: r.left + p(10), top: r.top + p(6), right: r.left + p(32), bottom: r.top + p(28) };
            shape(mem, tile, col, rd(8));
            text(mem, f_ico, glyph, tile, contrast_on(col), DT_CENTER | DT_VCENTER | DT_SINGLELINE);
            let mut right_lim = r.right - p(8);
            if badge > 0 {
                let bs = badge.to_string();
                let bw = text_w(mem, f_sm, &bs) + p(12);
                let br = RECT { left: right_lim - bw, top: r.top + p(8), right: right_lim, bottom: r.bottom - p(8) };
                shape(mem, br, t.accent, rd(12));
                text(mem, f_bold, &bs, br, on_accent, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
                right_lim = br.left - p(6);
            } else if idx > 0 && !a.installed[tool_idx(tools[idx - 1])] {
                let ns = t!("нет", "off", ar: "إيقاف", ja: "未導入", pt: "off", zh: "未装", es: "sin instalar", tw: "未安裝", uk: "вимкнено", fr: "absent", de: "fehlt", tr: "yok", it: "assente");
                let nw = text_w(mem, f_sm, ns);
                text(mem, f_sm, ns, RECT { left: right_lim - nw, top: r.top, right: right_lim, bottom: r.bottom }, t.dim, DT_RIGHT | DT_VCENTER | DT_SINGLELINE);
                right_lim -= nw + p(6);
            }
            text(mem, f_body, label, RECT { left: tile.right + p(10), top: r.top, right: right_lim, bottom: r.bottom }, if active { t.fg } else { t.dim }, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS);
        }

        // show uninstalled toggle at bottom of sidebar
        let sar = pr(show_all_rect(ch_log));
        if a.hover == Some(Hit::ShowAll) {
            shape(mem, sar, t.hover, rd(10));
        }
        let chk = RECT { left: sar.left + p(8), top: sar.top + p(7), right: sar.left + p(24), bottom: sar.top + p(23) };
        shape(mem, chk, if a.show_all { t.accent } else { t.sep }, rd(4));
        if !a.show_all {
            shape(mem, RECT { left: chk.left + 1, top: chk.top + 1, right: chk.right - 1, bottom: chk.bottom - 1 }, t.card, rd(3));
        } else {
            text(mem, f_ico, "\u{E73E}", chk, on_accent, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
        }
        text(mem, f_sm, t!("Показать неустановленные", "Show uninstalled", ar: "إظهار غير المثبّتة", ja: "未インストールを表示", pt: "Mostrar não instalados", zh: "显示未安装工具", es: "Mostrar no instalados", tw: "顯示未安裝", uk: "Показати невстановлені", fr: "Afficher les non installés", de: "Nicht installierte anzeigen", tr: "Yüklü olmayanları göster", it: "Mostra i non installati"), RECT { left: chk.right + p(8), top: sar.top, right: sar.right - p(4), bottom: sar.bottom }, t.dim, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS);

}

pub(super) unsafe fn draw_header(mem: HDC, a: &App, t: &Theme, items: &[Item], cw_log: i32) {
    let p = |v: i32| scale_p(a.dpi, v);
    let pr = |r: [i32; 4]| scale_pr(a.dpi, r);
    let rd = |v: i32| scale_rd(a.dpi, t.square, v);
    let (f_title, f_sm, f_bold) = (a.fonts[1], a.fonts[3], a.fonts[4]);
        // main header
        let head_l = p(SIDE_W + 24);
        let act_count = items.iter().filter(|i| matches!(i, Item::Action(_))).count();
        let htitle = match a.nav {
            None => t!("Горячие клавиши", "Keyboard shortcuts", ar: "اختصارات لوحة المفاتيح", ja: "キーボードショートカット", pt: "Atalhos de teclado", zh: "快捷键设置", es: "Atajos de teclado", tw: "鍵盤快速鍵", uk: "Сполучення клавіш", fr: "Raccourcis clavier", de: "Tastenkürzel", tr: "Klavye kısayolları", it: "Scorciatoie da tastiera"),
            Some(tl) => tl.name(),
        };
        let rr_btn = pr(reset_scope_rect(cw_log));
        text(mem, f_title, htitle, RECT { left: head_l, top: p(10), right: rr_btn.left - p(12), bottom: p(40) }, t.fg, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS);
        let sub = tf!("{} действий · кликните строку, чтобы задать клавишу", "{} shortcuts · click a row to bind a key", ja: "{} 件のショートカット · 行をクリックして設定", pt: "{} atalhos · clique em uma linha para definir", zh: "{} 项快捷键 · 点击行即可录制按键", es: "{} atajos · haz clic en una fila para asignar una tecla", tw: "{} 個快速鍵 · 按一下項目即可錄製按鍵", uk: "{} дій · натисніть рядок, щоб призначити клавішу", ar: "{} اختصارًا · انقر صفًا لتعيين مفتاح", fr: "{} raccourcis · cliquez sur une ligne pour choisir une touche", de: "{} Tastenkürzel · zum Belegen auf eine Zeile klicken", tr: "{} kısayol · tuş atamak için bir satıra tıklayın", it: "{} scorciatoie · fai clic su una riga per assegnare un tasto", act_count);
        text(mem, f_sm, &sub, RECT { left: head_l, top: p(40), right: rr_btn.left - p(12), bottom: p(58) }, t.dim, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS);

        let rfill = if a.armed_reset { t.bad } else if a.hover == Some(Hit::ResetScope) { t.hover } else { t.card };
        shape(mem, rr_btn, if a.armed_reset { t.bad } else { t.sep }, rd(10));
        shape(mem, RECT { left: rr_btn.left + 1, top: rr_btn.top + 1, right: rr_btn.right - 1, bottom: rr_btn.bottom - 1 }, rfill, rd(9));
        let rlbl = if a.armed_reset { t!("Нажмите ещё раз", "Click again", ar: "انقر مرة أخرى", ja: "もう一度クリック", pt: "Clique novamente", zh: "再次点击确认", es: "Haz clic de nuevo", tw: "再按一下確認", uk: "Натисніть ще раз", fr: "Cliquez à nouveau", de: "Erneut klicken", tr: "Tekrar tıkla", it: "Fai di nuovo clic") } else { t!("Сбросить всё", "Reset defaults", ar: "إعادة تعيين الافتراضيات", ja: "既定に戻す", pt: "Restaurar padrão", zh: "恢复默认", es: "Restablecer", tw: "重設為預設值", uk: "Скинути все", fr: "Réinitialiser", de: "Zurücksetzen", tr: "Varsayılana dön", it: "Ripristina predefiniti") };
        text(mem, f_bold, rlbl, rr_btn, if a.armed_reset { 0x00FFFFFF } else { t.fg }, DT_CENTER | DT_VCENTER | DT_SINGLELINE);

}

pub(super) unsafe fn draw_list(mem: HDC, a: &App, t: &Theme, on_accent: u32, items: &[Item], cw: i32, ch: i32, cw_log: i32) {
    let p = |v: i32| scale_p(a.dpi, v);
    let pr = |r: [i32; 4]| scale_pr(a.dpi, r);
    let rd = |v: i32| scale_rd(a.dpi, t.square, v);
    let (f_body, f_ico, f_sm, f_bold, f_cap) = (a.fonts[0], a.fonts[2], a.fonts[3], a.fonts[4], a.fonts[5]);
        // scrollable list
        let clip_r = RECT { left: p(SIDE_W + 12), top: p(HEAD_H), right: cw - p(12), bottom: ch - p(FOOT_H) };
        let saved = SaveDC(mem);
        IntersectClipRect(mem, clip_r.left, clip_r.top, clip_r.right, clip_r.bottom);
        let mut y_log = HEAD_H + 8 - a.scroll;
        let row_l = SIDE_W + 24;
        let row_r = cw_log - 24;
        if items.is_empty() {
            text(mem, f_body, t!("Ничего не найдено. Установите инструменты или очистите поиск.", "Nothing matches. Install tools or clear the search.", ar: "لا توجد نتائج مطابقة. ثبّت الأدوات أو امسح البحث.", ja: "一致する項目がありません。ツールを導入するか検索をクリアしてください。", pt: "Nada encontrado. Instale ferramentas ou limpe a pesquisa.", zh: "没有匹配项。请先安装工具或清空搜索词。", es: "No hay coincidencias. Instala herramientas o borra la búsqueda.", tw: "找不到相符項目。請安裝工具或清除搜尋條件。", uk: "Нічого не знайдено. Встановіть інструменти або очистьте пошук.", fr: "Aucun résultat. Installez des programmes ou effacez la recherche.", de: "Keine Treffer. Installieren Sie Programme oder leeren Sie die Suche.", tr: "Sonuç yok. Programları yükle veya aramayı temizle.", it: "Nessuna corrispondenza. Installa gli strumenti o cancella la ricerca."), RECT { left: p(row_l), top: p(HEAD_H + 30), right: p(row_r), bottom: p(HEAD_H + 90) }, t.dim, DT_LEFT | DT_WORDBREAK);
        }
        for it in items {
            let h_log = item_height(it);
            let top = p(y_log);
            let bot = p(y_log + h_log);
            y_log += h_log;
            if bot < clip_r.top || top > clip_r.bottom {
                continue;
            }
            match *it {
                Item::Header(tl) => {
                    let dot = RECT { left: p(row_l), top: top + p(11), right: p(row_l + 12), bottom: top + p(23) };
                    shape(mem, dot, tl.color(), rd(6));
                    text(mem, f_bold, tl.name(), RECT { left: dot.right + p(8), top, right: p(row_r), bottom: bot }, t.dim, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS);
                }
                Item::Action(act) => {
                    let rr = RECT { left: p(row_l), top: top + p(3), right: p(row_r), bottom: bot - p(3) };
                    let is_rec = a.recording == Some(act);
                    let hot = a.hover == Some(Hit::Row(act)) || a.hover == Some(Hit::RowReset(act));
                    let fill = if is_rec { mix(t.card, t.accent, 0.14) } else if hot { t.hover } else { t.card };
                    shape(mem, rr, if is_rec { t.accent } else if a.row == Some(act) { t.fg } else { t.sep }, rd(12));
                    shape(mem, RECT { left: rr.left + 1, top: rr.top + 1, right: rr.right - 1, bottom: rr.bottom - 1 }, fill, rd(10));

                    let cur = a.table[act as usize];
                    let conflict = sc::conflict_for(act, cur, &a.table, true);
                    let scope = if act.global() { t!("Глобальная", "Global", ar: "عام", ja: "グローバル", pt: "Global", zh: "全局", es: "Global", tw: "全域", uk: "Глобальна", fr: "Partout", de: "Überall", tr: "Her yerde", it: "Globale") } else { t!("В окне", "In window", ar: "داخل النافذة", ja: "ウィンドウ内", pt: "Na janela", zh: "窗口内", es: "En la ventana", tw: "視窗內", uk: "У вікні", fr: "Dans la fenêtre", de: "Im Fenster", tr: "Pencerede", it: "Nella finestra") };
                    let left_end;

                    if is_rec {
                        let cb = pr(rec_cancel_rect(row_r, y_log - h_log, y_log));
                        let db = pr(rec_disable_rect(row_r, y_log - h_log, y_log));
                        let wb = pr(rec_win_rect(row_r, y_log - h_log, y_log));

                        shape(mem, wb, if a.rec_win || a.hover == Some(Hit::RecWin) { t.accent } else { t.sep }, rd(8));
                        shape(mem, RECT { left: wb.left + 1, top: wb.top + 1, right: wb.right - 1, bottom: wb.bottom - 1 }, if a.rec_win { t.accent } else { t.card }, rd(7));
                        text(mem, f_sm, "+Win", wb, if a.rec_win { on_accent } else { t.fg }, DT_CENTER | DT_VCENTER | DT_SINGLELINE);

                        shape(mem, db, if a.hover == Some(Hit::RecDisable) { t.bad } else { t.sep }, rd(8));
                        shape(mem, RECT { left: db.left + 1, top: db.top + 1, right: db.right - 1, bottom: db.bottom - 1 }, t.card, rd(7));
                        text(mem, f_sm, t!("Откл.", "Disable", ar: "تعطيل", ja: "無効", pt: "Desativar", zh: "禁用", es: "Desactivar", tw: "停用", uk: "Вимк.", fr: "Désactiver", de: "Aus", tr: "Kapat", it: "Disabilita"), db, t.fg, DT_CENTER | DT_VCENTER | DT_SINGLELINE);

                        shape(mem, cb, if a.hover == Some(Hit::RecCancel) { t.accent } else { t.sep }, rd(8));
                        shape(mem, RECT { left: cb.left + 1, top: cb.top + 1, right: cb.right - 1, bottom: cb.bottom - 1 }, t.card, rd(7));
                        text(mem, f_sm, t!("Отмена", "Cancel", ar: "إلغاء الأمر", ja: "中止", pt: "Cancelar", zh: "取消", es: "Cancelar", tw: "取消", uk: "Скасувати", fr: "Annuler", de: "Abbrechen", tr: "İptal", it: "Annulla"), cb, t.dim, DT_CENTER | DT_VCENTER | DT_SINGLELINE);

                        let mods = a.rec_mods | if a.rec_win { sc::MOD_WIN } else { 0 };
                        let preview = if mods == 0 {
                            t!("Нажмите клавишу…", "Press shortcut…", ar: "اضغط الاختصار…", ja: "キーを押す…", pt: "Pressione a tecla…", zh: "按下快捷键…", es: "Pulsa el atajo…", tw: "請按下按鍵…", uk: "Натисніть клавішу…", fr: "Appuyez sur les touches…", de: "Tasten drücken…", tr: "Tuşlara basın…", it: "Premi la scorciatoia…").to_string()
                        } else {
                            let mut parts = vec![];
                            for (m, n) in [(sc::MOD_WIN, "Win"), (sc::MOD_CONTROL, "Ctrl"), (sc::MOD_ALT, "Alt"), (sc::MOD_SHIFT, "Shift")] {
                                if mods & m != 0 { parts.push(n); }
                            }
                            format!("{} + …", parts.join(" + "))
                        };
                        left_end = wb.left - p(10) - (text_w(mem, f_bold, &preview) + p(12)).max(p(140));
                        text(mem, f_bold, &preview, RECT { left: left_end, top: rr.top, right: wb.left - p(10), bottom: rr.bottom }, t.accent, DT_RIGHT | DT_VCENTER | DT_SINGLELINE);
                    } else {
                        let mut rx = rr.right - p(10);
                        if cur != act.default() {
                            let rb = pr(row_reset_rect(row_r, y_log - h_log, y_log));
                            if a.hover == Some(Hit::RowReset(act)) {
                                shape(mem, rb, t.sep, rd(8));
                            }
                            text(mem, f_ico, "\u{E777}", rb, t.dim, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
                            rx = rb.left - p(6);
                        }
                        if cur.is_none() {
                            let ds = t!("Отключено", "Disabled", ar: "معطّل", ja: "無効", pt: "Desativado", zh: "已禁用", es: "Desactivado", tw: "已停用", uk: "Вимкнено", fr: "Désactivé", de: "Deaktiviert", tr: "Devre dışı", it: "Disattivato");
                            let dw = text_w(mem, f_sm, ds) + p(16);
                            let pill = RECT { left: rx - dw, top: rr.top + p(11), right: rx, bottom: rr.bottom - p(11) };
                            shape(mem, pill, t.sep, rd(8));
                            shape(mem, RECT { left: pill.left + 1, top: pill.top + 1, right: pill.right - 1, bottom: pill.bottom - 1 }, t.side, rd(7));
                            text(mem, f_sm, ds, pill, t.dim, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
                            left_end = pill.left - p(12);
                        } else {
                            let parts = cur.parts();
                            let border = if conflict.is_some() { t.warn } else if cur != act.default() { t.accent } else { t.sep };
                            let mut x = rx;
                            for (pi, part) in parts.iter().rev().enumerate() {
                                let pw = text_w(mem, f_cap, part).max(p(18)) + p(14);
                                let cap = RECT { left: x - pw, top: rr.top + p(11), right: x, bottom: rr.bottom - p(11) };
                                shape(mem, cap, border, rd(8));
                                shape(mem, RECT { left: cap.left + 1, top: cap.top + 1, right: cap.right - 1, bottom: cap.bottom - 1 }, t.side, rd(7));
                                text(mem, f_cap, part, cap, t.fg, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
                                x = cap.left - p(4);
                                if pi + 1 < parts.len() {
                                    let plus_w = p(10);
                                    text(mem, f_sm, "+", RECT { left: x - plus_w, top: rr.top, right: x, bottom: rr.bottom }, t.dim, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
                                    x -= plus_w + p(2);
                                }
                            }
                            left_end = x - p(10);
                        }
                    }

                    text(mem, f_body, act.label(), RECT { left: rr.left + p(14), top: rr.top + p(6), right: left_end, bottom: rr.top + p(27) }, t.fg, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS);
                    let sub_line = match conflict {
                        Some(o) => tf!("{} · ⚠ конфликт: {} ({})", "{} · ⚠ conflicts with {} ({})", ar: "{} · ⚠ يتعارض مع {} ({})", ja: "{} · ⚠ 競合: {} ({})", pt: "{} · ⚠ conflito com {} ({})", zh: "{} · ⚠ 冲突：{} ({})", es: "{} · ⚠ conflicto con {} ({})", tw: "{} · ⚠ 衝突：{} ({})", uk: "{} · ⚠ конфлікт із {} ({})", fr: "{} · ⚠ déjà pris par {} ({})", de: "{} · ⚠ Konflikt mit {} ({})", tr: "{} · ⚠ {} ({}) ile çakışıyor", it: "{} · ⚠ in conflitto con {} ({})", scope, o.tool().name(), o.label()),
                        None => scope.to_string(),
                    };
                    text(mem, f_sm, &sub_line, RECT { left: rr.left + p(14), top: rr.top + p(26), right: left_end, bottom: rr.bottom - p(4) }, if conflict.is_some() { t.warn } else { t.dim }, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS);
                }
            }
        }
        RestoreDC(mem, saved);

}

pub(super) unsafe fn draw_footer(mem: HDC, a: &App, t: &Theme, cw: i32, ch: i32) {
    let p = |v: i32| scale_p(a.dpi, v);
    let f_sm = a.fonts[3];
        // footer status bar
        shape(mem, RECT { left: p(SIDE_W), top: ch - p(FOOT_H), right: cw, bottom: ch - p(FOOT_H) + 1 }, t.sep, 0);
        let (fmsg, fcol) = match &a.status {
            Some((m, true)) => (m.as_str(), t.bad),
            Some((m, false)) => (m.as_str(), t.fg),
            None => (t!("Изменения применяются сразу · ПКМ для меню · Esc сбрасывает поиск", "Changes apply immediately · Right-click for menu · Esc clears search", ja: "変更は即座に反映 · 右クリックでメニュー · Esc で検索をクリア", pt: "Alterações valem na hora · Botão direito para menu · Esc limpa a pesquisa", zh: "修改立即生效（无需重启）· 右键打开菜单 · Esc 清空搜索", es: "Los cambios se aplican al instante · Clic derecho para el menú · Esc borra la búsqueda", tw: "變更立即生效 · 按右鍵開啟選單 · 按 Esc 清除搜尋", uk: "Зміни застосовуються одразу · ПКМ для меню · Esc скидає пошук", ar: "تُطبّق التغييرات فورًا · انقر بزر الفأرة الأيمن للقائمة · Esc يمسح البحث", fr: "Les changements sont immédiats · Clic droit : menu · Échap : effacer la recherche", de: "Änderungen gelten sofort · Rechtsklick: Menü · Esc leert die Suche", tr: "Değişiklikler hemen geçerli olur · Menü için sağ tıklayın · Esc aramayı temizler", it: "Le modifiche si applicano subito · Clic destro per il menu · Esc cancella la ricerca"), t.dim),
        };
        text(mem, f_sm, fmsg, RECT { left: p(SIDE_W + 24), top: ch - p(FOOT_H), right: cw - p(24), bottom: ch }, fcol, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS);
}
