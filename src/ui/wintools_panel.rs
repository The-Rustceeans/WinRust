//! The `wintools` tile customize pill and 8-app sub-selection overlay panel.
use super::*;
use winrust_common::wintools::WtTool;

pub(crate) const ID_WT_TOOL: usize = 200; // + 0..8: individual app checkbox in the wintools panel
pub(crate) const ID_WT_TOGGLE_ALL: usize = 210; // "Select all" / "Clear all" in the wintools panel
pub(crate) const ID_WT_PILL: usize = 211; // clickable "Choose apps / N of 8" pill on the wintools tile

pub(crate) fn wt_panel_boxes(w: f32) -> (Box4, Box4, Box4) {
    panel_boxes(w, 376.0)
}

pub(crate) fn wt_tool_box(w: f32, index: usize) -> Box4 {
    let (d, _, _) = wt_panel_boxes(w);
    let col = (index / 4) as f32;
    let row = (index % 4) as f32;
    let gap_x = 12.0;
    let gap_y = 8.0;
    let cell_w = (d[2] - d[0] - 48.0 - gap_x) / 2.0;
    let cell_h = 48.0;
    let x = d[0] + 24.0 + col * (cell_w + gap_x);
    let y = d[1] + 82.0 + row * (cell_h + gap_y);
    [x, y, x + cell_w, y + cell_h]
}

pub(crate) fn wt_toggle_all_box(w: f32) -> Box4 {
    let (d, _, closeb) = wt_panel_boxes(w);
    [d[0] + 24.0, closeb[1], d[0] + 24.0 + 170.0, closeb[3]]
}

/// Compact customize pill on the `wintools` desktop tile (only visible on page 0 outside update mode).
pub(crate) fn wt_pill_box() -> Box4 {
    let b = part_box("wintools");
    [b[0] + 10.0, b[3] - 43.0, b[2] - 10.0, b[3] - 23.0]
}

pub(crate) fn settings_panel_rect(w: f32, i: usize) -> Box4 {
    if PLUGINS[i].name == "wintools" {
        wt_panel_boxes(w).0
    } else {
        settings_boxes(w).0
    }
}

pub(crate) unsafe fn close_settings_if_outside(hwnd: HWND, lp: isize) {
    let Some(i) = SETTINGS.get() else { return };
    let (x, y) = ((lp & 0xFFFF) as i16 as f32, ((lp >> 16) & 0xFFFF) as i16 as f32);
    let mut rc: RECT = zeroed();
    let s = scale();
    GetClientRect(hwnd, &mut rc);
    let b = settings_panel_rect(rc.right as f32 / s, i);
    if x < b[0] * s || x > b[2] * s || y < b[1] * s || y > b[3] * s {
        SETTINGS.set(None);
        HOVER.set(None);
        InvalidateRect(hwnd, null(), 0);
    }
}

pub(crate) fn hit_settings_panel(w: f32, i: usize, inside: impl Fn(Box4) -> bool) -> Option<usize> {
    if PLUGINS[i].name == "wintools" {
        return hit_wt_panel(w, inside);
    }
    let (_, _, closeb) = settings_boxes(w);
    if inside(switch_box(w)) { Some(ID_SWITCH) } else if inside(closeb) { Some(ID_CANCEL) } else { None }
}

pub(crate) unsafe fn click_settings_panel(hwnd: HWND, i: usize, id: usize) {
    if PLUGINS[i].name == "wintools" {
        if click_wt_panel(id) {
            MSG.lock().unwrap().0.clear();
        }
    } else if id == ID_SWITCH && PLUGINS[i].name == "rust-search" {
        switch_windows_search(hwnd);
    } else if id == ID_SWITCH {
        if let Err(e) = set_od_hidden(!od_hidden()) {
            *MSG.lock().unwrap() = (tf!("Ошибка: {e}", "Error: {e}", ja: "エラー: {e}", pt: "Erro: {e}", zh: "错误：{e}", es: "Error: {e}", de: "Fehler: {e}", fr: "Erreur\u{00a0}: {e}", tr: "Hata: {e}", tw: "錯誤：{e}", uk: "Помилка: {e}", it: "Errore: {e}"), false);
        }
    } else if id == ID_CANCEL {
        SETTINGS.set(None);
    }
    HOVER.set(None);
    InvalidateRect(hwnd, null(), 0);
}

pub(crate) fn hit_wt_panel(w: f32, inside: impl Fn(Box4) -> bool) -> Option<usize> {
    let (_, _, closeb) = wt_panel_boxes(w);
    if inside(closeb) {
        return Some(ID_CANCEL);
    }
    if inside(wt_toggle_all_box(w)) {
        return Some(ID_WT_TOGGLE_ALL);
    }
    for idx in 0..WtTool::ALL.len() {
        if inside(wt_tool_box(w, idx)) {
            return Some(ID_WT_TOOL + idx);
        }
    }
    None
}

pub(crate) fn click_wt_panel(id: usize) -> bool {
    if (ID_WT_TOOL..ID_WT_TOOL + WtTool::ALL.len()).contains(&id) {
        let tool = WtTool::ALL[id - ID_WT_TOOL];
        wt_toggle_tool(tool);
        return true;
    }
    if id == ID_WT_TOGGLE_ALL {
        wt_toggle_all();
        return true;
    }
    if id == ID_CANCEL {
        SETTINGS.set(None);
        return true;
    }
    false
}

/// Subtitle shown when hovering the `wintools` tile with a custom subset picked.
pub(crate) fn wt_hover_desc(default_desc: &str) -> String {
    let sel = wt_selected();
    if sel.is_empty() || sel.is_all() {
        return default_desc.to_string();
    }
    let list = sel.tools().into_iter().map(WtTool::label).collect::<Vec<_>>().join(", ");
    let n = sel.count();
    tf!(
        "Выбрано ({n} из 8): {list}. Нажмите на кнопку выбора на карточке, чтобы изменить список.",
        "Selected ({n} of 8): {list}. Click the pill or gear on the card to change the apps.",
        ja: "選択中 ({n} / 8): {list}。カードのボタンまたは歯車をクリックして変更できます。",
        pt: "Selecionados ({n} de 8): {list}. Clique no botão ou na engrenagem do cartão para alterar.",
        zh: "已选择（{n} / 8）：{list}。点击卡片上的按钮或齿轮即可修改。",
        cs: "Vybráno ({n} z 8): {list}. Seznam změníte kliknutím na tlačítko nebo ozubené kolečko na kartě.",
        es: "Seleccionadas ({n} de 8): {list}. Haz clic en el botón o el engranaje de la tarjeta para cambiarlas.",
        de: "Ausgewählt ({n} von 8): {list}. Klicken Sie auf die Schaltfläche oder das Zahnrad, um die Apps zu ändern.",
        fr: "Sélectionnées ({n} sur 8) : {list}. Cliquez sur le bouton ou l’engrenage de la carte pour modifier.",
        tr: "Seçili ({n} / 8): {list}. Listeyi değiştirmek için karttaki düğmeye veya dişliye tıklayın.",
        tw: "已選取（{n} / 8）：{list}。點選卡片上的按鈕或齒輪即可變更應用程式。",
        ko: "선택됨 ({n} / 8): {list}. 카드의 버튼이나 톱니바퀴를 클릭해 앱을 변경할 수 있습니다.",
        uk: "Вибрано ({n} із 8): {list}. Натисніть кнопку або шестерню на картці, щоб змінити список.",
        it: "Selezionate ({n} di 8): {list}. Fai clic sulla pillola o sull'ingranaggio della scheda per cambiare le app."
    )
}

pub(crate) unsafe fn paint_wt_pill(ui: &Ui, on: bool, hot: bool) {
    let b = wt_pill_box();
    let sel = wt_selected();
    let count = sel.count();
    let label = if count == 0 {
        t!("Выбрать приложения ▾", "Choose apps ▾", ja: "アプリを選択 ▾", pt: "Escolher apps ▾", zh: "选择应用 ▾", cs: "Vybrat aplikace ▾", es: "Elegir apps ▾", de: "Apps wählen ▾", fr: "Choisir les apps ▾", tr: "Uygulama seç ▾", tw: "選擇應用程式 ▾", ko: "앱 선택 ▾", uk: "Вибрати програми ▾", it: "Scegli le app ▾").to_string()
    } else if count == WtTool::ALL.len() {
        t!("Все 8 приложений ▾", "All 8 apps ▾", ja: "全 8 アプリ ▾", pt: "Todos os 8 apps ▾", zh: "全部 8 个应用 ▾", cs: "Všech 8 aplikací ▾", es: "Las 8 apps ▾", de: "Alle 8 Apps ▾", fr: "Les 8 apps ▾", tr: "8 uygulamanın tümü ▾", tw: "全部 8 個應用程式 ▾", ko: "모든 8개 앱 ▾", uk: "Усі 8 програм ▾", it: "Tutte le 8 app ▾").to_string()
    } else {
        tf!("{count} из 8 приложений ▾", "{count} of 8 apps ▾", ja: "{count} / 8 アプリ ▾", pt: "{count} de 8 apps ▾", zh: "已选 {count} / 8 项 ▾", cs: "{count} z 8 aplikací ▾", es: "{count} de 8 apps ▾", de: "{count} von 8 Apps ▾", fr: "{count} sur 8 apps ▾", tr: "{count} / 8 uygulama ▾", tw: "已選 {count} / 8 項 ▾", ko: "{count} / 8개 앱 ▾", uk: "{count} із 8 програм ▾", it: "{count} di 8 app ▾")
    };
    let (fill, line, fg) = match (on, hot) {
        (true, true) => (rgb(66, 74, 82), ACCENT, ON_ACCENT),
        (true, false) => (rgb(44, 49, 54), rgb(76, 84, 92), SOFT),
        (false, true) => (rgb(206, 214, 222), ACCENT, INK),
        (false, false) => (rgb(218, 223, 228), rgb(186, 193, 200), INK),
    };
    ui.round(b, 4.0, fill, line);
    ui.text(&label, [b[0] + 6.0, b[1], b[2] - 6.0, b[3]], 10.5, 600, fg, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS);
}

pub(crate) unsafe fn paint_wt_panel(ui: &Ui, w: f32, i: usize, hover: Option<usize>) {
    let hot = |id: usize| hover == Some(id);
    let sel = wt_selected();
    let count = sel.count();
    let (d, _, closeb) = wt_panel_boxes(w);
    ui.round(d, 4.0, PANEL, BORDER);
    ui.shape([d[0], d[1], d[2], d[1] + 3.0], 0.0, argb(ACCENT, 255));
    ui.text(PLUGINS[i].title.get(), [d[0] + 24.0, d[1] + 20.0, d[2] - 24.0, d[1] + 48.0], 16.0, 600, TEXT, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS);
    let sub = tf!(
        "Выбрано: {count} из 8. Неотмеченные приложения не устанавливаются (или удаляются).",
        "Selected: {count} of 8. Unchecked apps are skipped or removed.",
        ja: "選択中: {count} / 8。チェックを外したアプリはインストールされません (または削除されます)。",
        pt: "Selecionados: {count} de 8. Apps desmarcados são ignorados ou removidos.",
        zh: "已选择：{count} / 8。未勾选的应用将被跳过或移除。",
        cs: "Vybráno: {count} z 8. Nezaškrtnuté aplikace budou přeskočeny nebo odebrány.",
        es: "Seleccionadas: {count} de 8. Las aplicaciones sin marcar se omiten o se quitan.",
        de: "Ausgewählt: {count} von 8. Nicht markierte Apps werden übersprungen oder entfernt.",
        fr: "Sélectionnées : {count} sur 8. Les applications décochées sont ignorées ou supprimées.",
        tr: "Seçili: {count} / 8. İşaretli olmayan uygulamalar atlanır veya kaldırılır.",
        tw: "已選取：{count} / 8。未勾選的應用程式將略過或移除。",
        ko: "선택됨: {count} / 8. 선택 해제된 앱은 건너뛰거나 제거됩니다.",
        uk: "Вибрано: {count} із 8. Непозначені програми буде пропущено або видалено.",
        it: "Selezionate: {count} di 8. Le app non spuntate vengono saltate o rimosse."
    );
    ui.text(&sub, [d[0] + 24.0, d[1] + 50.0, d[2] - 24.0, d[1] + 72.0], 12.0, 400, DIM, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS);

    let start_only = t!(
        "Только ярлык в меню Пуск",
        "Start menu shortcut only",
        ja: "スタート メニューのショートカットのみ",
        pt: "Apenas atalho no menu Iniciar",
        zh: "仅开始菜单快捷方式",
        cs: "Pouze zástupce v nabídce Start",
        es: "Solo acceso directo en Inicio",
        de: "Nur Startmenü-Verknüpfung",
        fr: "Raccourci du menu Démarrer uniquement",
        tr: "Yalnızca Başlat menüsü kısayolu",
        tw: "僅開始功能表捷徑",
        ko: "시작 메뉴 바로 가기만 추가",
        uk: "Лише ярлик у меню Пуск",
        it: "Solo collegamento nel menu Start"
    );

    for (idx, tool) in WtTool::ALL.into_iter().enumerate() {
        let cell = wt_tool_box(w, idx);
        let checked = sel.has(tool);
        let is_hot = hot(ID_WT_TOOL + idx);
        let fill = if is_hot { rgb(62, 62, 66) } else { rgb(52, 52, 54) };
        let line = if checked { lerp(ACCENT, fill, 0.45) } else if is_hot { rgb(96, 96, 102) } else { rgb(66, 66, 70) };
        ui.round(cell, 4.0, fill, line);

        let cy = (cell[1] + cell[3]) / 2.0;
        let cb = [cell[0] + 14.0, cy - 9.0, cell[0] + 32.0, cy + 9.0];
        if checked {
            ui.round(cb, 3.0, ACCENT, ACCENT);
            ui.text_in("\u{E73E}", cb, 11.0, 600, ON_ACCENT, DT_CENTER | DT_VCENTER | DT_SINGLELINE, winrust_common::style::icon_face());
        } else {
            ui.round(cb, 3.0, rgb(34, 34, 36), rgb(108, 108, 114));
        }

        let tx = cell[0] + 44.0;
        ui.text(tool.label(), [tx, cell[1] + 6.0, cell[2] - 12.0, cell[1] + 26.0], 13.0, 600, TEXT, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS);
        let hint = tool.replaces_hint().unwrap_or(start_only);
        ui.text(hint, [tx, cell[1] + 26.0, cell[2] - 12.0, cell[3] - 5.0], 11.0, 400, DIM, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS);
    }

    let toggle_label = if sel.is_all() {
        t!("Снять все", "Clear all", ja: "すべて解除", pt: "Desmarcar tudo", zh: "全部取消", cs: "Zrušit vše", es: "Quitar todo", de: "Alle abwählen", fr: "Tout décocher", tr: "Tümünü temizle", tw: "全部取消", ko: "모두 해제", uk: "Зняти все", it: "Cancella tutto")
    } else {
        t!("Выбрать все", "Select all", ja: "すべて選択", pt: "Selecionar tudo", zh: "全选", cs: "Vybrat vše", es: "Seleccionar todo", de: "Alle auswählen", fr: "Tout sélectionner", tr: "Tümünü seç", tw: "全選", ko: "모두 선택", uk: "Вибрати все", it: "Seleziona tutto")
    };
    button(ui, wt_toggle_all_box(w), toggle_label, 1, hot(ID_WT_TOGGLE_ALL));
    button(ui, closeb, t!("Готово", "Done", ja: "完了", pt: "Concluído", zh: "完成", es: "Listo", de: "Fertig", fr: "Terminé", tr: "Tamamlandı", tw: "完成", uk: "Готово", it: "Fine"), 0, hot(ID_CANCEL));
}
