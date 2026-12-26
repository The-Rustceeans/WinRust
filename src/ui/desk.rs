//! The page: a small Windows desktop. Every component is a window on it (topbar is the taskbar): a click swaps the grey
use super::*;

pub(crate) const LIT: u32 = rgb(255, 150, 125); // the accent as text on a dark ground
pub(crate) const SOFT: u32 = rgb(222, 232, 242); // small text on the desktop and the footer
pub(crate) const INK: u32 = rgb(52, 59, 66); // text on a grey, not chosen part
pub(crate) const GREY: u32 = rgb(154, 163, 173);

/// How a component looks now.
pub(crate) struct Look {
    pub(crate) on: bool,                                // the WinRust part, not the grey Windows one
    pub(crate) word: Option<(&'static str, bool)>,      // its state, true = something goes away or failed
    pub(crate) faded: bool,                             // cannot be clicked in this mode
    pub(crate) now: bool,                               // the running step
}

/// Everything `look` needs, read once per paint.
pub(crate) struct State {
    pub(crate) page: u8,
    pub(crate) upd: bool,
    pub(crate) rm: Vec<usize>,
    pub(crate) add: Vec<usize>,
    pub(crate) steps: Vec<(usize, bool)>,
    pub(crate) results: Vec<(usize, bool, Option<String>)>,
    pub(crate) job: usize,
}
impl State {
    pub(crate) fn read() -> State {
        let (rm, add) = diff();
        State { page: PAGE.get(), upd: UPD_ONLY.get(), rm, add, steps: STEPS.lock().unwrap().clone(), results: RESULTS.lock().unwrap().clone(), job: JOB.load(Relaxed) }
    }

    pub(crate) fn look(&self, i: usize) -> Look {
        let installed = INSTALLED[i].load(Relaxed);
        let here = || if PLUGINS[i].group != CLEANUP { t!("Установлен", "Installed", ar: "المثبتة", ja: "インストール済み", pt: "Instalado", zh: "已安装", es: "Instalado", de: "Installiert", fr: "Installé", tr: "Yüklü", tw: "已安裝", uk: "Установлено", it: "Installata") } else { t!("Применён", "Applied", ar: "تم التطبيق", ja: "適用済み", pt: "Aplicado", zh: "已应用", es: "Aplicado", de: "Angewendet", fr: "Appliqué", tr: "Uygulandı", tw: "已套用", uk: "Застосовано", it: "Applicato") };
        let mut l = Look { on: installed, word: None, faded: false, now: false };
        if self.page != 0 {
            if let Some((_, install, err)) = self.results.iter().find(|r| r.0 == i) {
                l.word = Some(match err {
                    Some(_) => (t!("Ошибка", "Failed", ar: "فشل", ja: "失敗", pt: "Falhou", zh: "失败", es: "Falló", de: "Fehlgeschlagen", fr: "Échec", tr: "Başarısız", tw: "失敗", uk: "Помилка", it: "Non riuscito"), true),
                    None if *install => (here(), false),
                    None => (t!("Удалён", "Removed", ar: "أُزيل", ja: "削除済み", pt: "Removido", zh: "已移除", es: "Quitado", de: "Entfernt", fr: "Supprimé", tr: "Kaldırıldı", tw: "已移除", uk: "Видалено", it: "Rimosso"), false),
                });
            } else if let Some(&(_, install)) = self.steps.iter().find(|s| s.0 == i) {
                l.now = self.job == i;
                l.word = Some((if !l.now { t!("В очереди", "Queued", ar: "في الانتظار", ja: "待機中", pt: "Na fila", zh: "已排队", es: "En cola", de: "In der Warteschlange", fr: "En attente", tr: "Sırada", tw: "已排入佇列", uk: "У черзі", it: "In coda") } else if install { t!("Установка…", "Installing…", ar: "جارٍ التثبيت…", ja: "インストール中…", pt: "Instalando…", zh: "正在安装…", es: "Instalando…", de: "Installation läuft …", fr: "Installation…", tr: "Yükleniyor…", tw: "正在安裝…", uk: "Установлення…", it: "Installazione…") } else { t!("Удаление…", "Removing…", ar: "جارٍ الإزالة…", ja: "削除中…", pt: "Removendo…", zh: "正在移除…", es: "Quitando…", de: "Wird entfernt …", fr: "Suppression…", tr: "Kaldırılıyor…", tw: "正在移除…", uk: "Видалення…", it: "Rimozione…") }, false));
            }
        } else if self.upd {
            let stale = STALE[i].load(Relaxed);
            l.faded = !stale;
            l.on = if stale { PICK[i].load(Relaxed) } else { installed };
            if installed && PLUGINS[i].bulk {
                l.word = Some((if !stale { t!("Актуально", "Up to date", ar: "محدّث", ja: "最新です", pt: "Atualizado", zh: "已是最新", es: "Al día", de: "Aktuell", fr: "À jour", tr: "Güncel", tw: "已是最新版本", ko: "최신 상태입니다", uk: "Актуально", it: "Aggiornato") } else if l.on { t!("Будет обновлён", "Will be updated", ar: "سيُحدّث", ja: "更新されます", pt: "Será atualizado", zh: "将被更新", es: "Se actualizarán", tw: "將會更新", uk: "Буде оновлено", it: "Verrà aggiornato") } else { t!("Не меняется", "Left as it is", ar: "تُرك كما هو", ja: "変更なし", pt: "Fica como está", zh: "保持不变", es: "Se deja como está", tw: "保持不變", uk: "Не змінюється", it: "Lasciato com'è") }, false));
            }
        } else {
            l.on = SELECTED[i].load(Relaxed);
            l.word = if self.rm.contains(&i) {
                Some((t!("Будет удалён", "Will be removed", ar: "سيُزال", ja: "削除されます", pt: "Será removido", zh: "将被移除", es: "Se quitará", de: "Wird entfernt", fr: "Sera supprimé", tr: "Kaldırılacak", tw: "將會移除", uk: "Буде видалено", it: "Verrà rimosso"), true))
            } else if self.add.contains(&i) {
                let msg = if PLUGINS[i].name == "wintools" && wt_action() == WtAction::Reconfigure {
                    t!("Будет обновлён", "Will be updated", ja: "更新されます", pt: "Será atualizado", zh: "将被更新", es: "Se actualizarán", tw: "將會更新", uk: "Буде оновлено", it: "Verrà aggiornato")
                } else {
                    t!("Будет установлен", "Will be installed", ar: "سيُثبّت", ja: "インストールされます", pt: "Será instalado", zh: "将被安装", es: "Se instalará", de: "Wird installiert", fr: "Sera installé", tr: "Yüklenecek", tw: "將會安裝", uk: "Буде встановлено", it: "Verrà installato")
                };
                Some((msg, false))
            } else {
                installed.then(|| (here(), false))
            };
        }
        l
    }
}

/// The component under the point: its window, or the taskbar.
pub(super) fn part_at(inside: impl Fn(Box4) -> bool) -> Option<usize> {
    rows().find(|&i| inside(part_box(PLUGINS[i].name)))
}

pub(crate) fn part_box(name: &str) -> Box4 {
    place(name).unwrap_or(if name == "topbar" { [0.0, BAR_T, DESK_W, DESK_H] } else { [0.0; 4] })
}

/// The settings gear: at the right end of the taskbar, in a window's caption before the tick.
pub(super) fn gear_box(name: &str) -> Box4 {
    match place(name) {
        Some(b) => [b[2] - 49.0, b[1], b[2] - 27.0, b[1] + 25.0],
        None => [DESK_W - 44.0, BAR_T + 8.0, DESK_W - 14.0, DESK_H - 8.0],
    }
}

/// The plugin whose gear is under the point.
pub(super) fn gear_at(inside: impl Fn(Box4) -> bool) -> Option<usize> {
    rows().find(|&i| PLUGINS[i].settings && inside(gear_box(PLUGINS[i].name)))
}

/// The primary button: its label and kind (see `button`).
pub(super) fn primary() -> (String, u8) {
    if PAGE.get() == 3 {
        return (t!("Закрыть", "Close", ar: "إغلاق", ja: "閉じる", pt: "Fechar", zh: "关闭", es: "Cerrar", de: "Schließen", fr: "Fermer", tr: "Kapat", tw: "關閉", uk: "Закрити", it: "Chiudi").into(), 0);
    }
    if UPD_ONLY.get() {
        let n_pick = picked().len();
        return if n_pick == 0 { (t!("Ничего не выбрано", "Nothing selected", ar: "لم يُحدّد شيء", ja: "未選択", pt: "Nada selecionado", zh: "未选择", es: "No hay nada seleccionado", tw: "未選取任何項目", uk: "Нічого не вибрано", it: "Nessuna selezione").into(), 3) } else { (tf!("Обновить ({n_pick})", "Update ({n_pick})", ar: "تحديث ({n_pick})", ja: "更新 ({n_pick})", pt: "Atualizar ({n_pick})", zh: "更新（{n_pick}）", es: "Actualizar ({n_pick})", tw: "更新（{n_pick}）", uk: "Оновити ({n_pick})", it: "Aggiorna ({n_pick})"), 0) };
    }
    let (rm, add) = diff();
    match (rm.len(), add.len()) {
        (0, 0) if !rows().any(|i| INSTALLED[i].load(Relaxed)) => (t!("Ничего не выбрано", "Nothing selected", ar: "لم يُحدّد شيء", ja: "未選択", pt: "Nada selecionado", zh: "未选择", es: "No hay nada seleccionado", tw: "未選取任何項目", uk: "Нічого не вибрано", it: "Nessuna selezione").into(), 3),
        (0, 0) if any_stale() => (t!("Обновить…", "Update…", ar: "تحديث…", ja: "更新…", pt: "Atualizar…", zh: "更新…", es: "Actualización.", tw: "更新…", uk: "Оновити…", it: "Aggiorna…").into(), 0), // not a dead button on an installed set (#932)
        (0, 0) => (t!("Всё актуально", "Up to date", ar: "محدّث", ja: "最新です", pt: "Atualizado", zh: "已是最新", es: "Al día", de: "Aktuell", fr: "À jour", tr: "Güncel", tw: "已是最新版本", ko: "최신 상태입니다", uk: "Усе актуально", it: "Aggiornato").into(), 3),
        (0, 1) if wt_action() == WtAction::Reconfigure && wt_index() == Some(add[0]) => (t!("Применить", "Apply", ja: "適用", pt: "Aplicar", zh: "应用", es: "Aplicar", de: "Anwenden", fr: "Appliquer", tr: "Uygula", tw: "套用", uk: "Застосувати", it: "Applica").into(), 0),
        (0, a) => (tf!("Установить ({a})", "Install ({a})", ar: "تثبيت ({a})", ja: "インストール ({a})", pt: "Instalar ({a})", zh: "安装（{a}）", es: "Instalar ({a})", de: "Installieren ({a})", fr: "Installer ({a})", tr: "Yükle ({a})", tw: "安裝（{a}）", uk: "Установити ({a})", it: "Installa ({a})"), 0),
        (r, 0) => (tf!("Удалить ({r})", "Remove ({r})", ar: "إزالة ({r})", ja: "削除 ({r})", pt: "Remover ({r})", zh: "移除（{r}）", es: "Quitar ({r})", de: "Entfernen ({r})", fr: "Supprimer ({r})", tr: "Kaldır ({r})", tw: "移除（{r}）", uk: "Видалити ({r})", it: "Rimuovi ({r})"), 2),
        (r, a) => (tf!("Применить +{a} −{r}", "Apply +{a} −{r}", ar: "تطبيق +{a} −{r}", ja: "適用 +{a} −{r}", pt: "Aplicar +{a} −{r}", zh: "应用 +{a} −{r}", es: "Aplicar +{a} −{r}", de: "Anwenden +{a} −{r}", fr: "Appliquer +{a} −{r}", tr: "Uygula +{a} -{r}", tw: "套用 +{a} −{r}", uk: "Застосувати +{a} −{r}", it: "Applica +{a} −{r}"), 0),
    }
}

/// The button left of the primary one: (id, label).
pub(super) fn secondary() -> Option<(usize, &'static str)> {
    match PAGE.get() {
        3 => Some((ID_BACK, t!("К параметрам", "Options", ar: "الخيارات", ja: "オプション", pt: "Opções", zh: "选项", es: "Opciones", de: "Zu den Optionen", tr: "Seçenekler", tw: "選項", uk: "До параметрів", it: "Opzioni"))),
        0 if UPD_ONLY.get() => Some((ID_BACK, t!("Назад", "Back", ar: "رجوع", ja: "戻る", pt: "Voltar", zh: "上一步", es: "Atrás", de: "Zurück", fr: "Retour", tr: "Geri", tw: "上一步", ko: "뒤로", uk: "Назад", it: "Indietro"))),
        0 if any_stale() && diff() != (vec![], vec![]) => Some((ID_UPD_PAGE, t!("Обновить…", "Update…", ar: "تحديث…", ja: "更新…", pt: "Atualizar…", zh: "更新…", es: "Actualización.", tw: "更新…", uk: "Оновити…", it: "Aggiorna…"))), // else the primary button is this one
        _ => None,
    }
}

pub(super) unsafe fn paint(ui: &Ui, hover: Option<usize>) {
    let s = State::read();
    ui.gradient([0.0, 0.0, DESK_W, DESK_H], rgb(15, 42, 71), rgb(40, 112, 160));
    for i in rows().filter(|&i| place(PLUGINS[i].name).is_some()) {
        window(ui, i, &s.look(i), hover == Some(ID_CHECK + i));
        if PLUGINS[i].name == "wintools" && s.page == 0 && !s.upd {
            paint_wt_pill(ui, s.look(i).on, hover == Some(ID_WT_PILL));
        }
        if PLUGINS[i].settings && s.page == 0 && !s.upd {
            let fg = match (s.look(i).on, hover == Some(ID_GEAR + i)) {
                (true, false) => ON_ACCENT,
                (false, true) => ACCENT,
                _ => INK,
            };
            ui.text_in("\u{E713}", gear_box(PLUGINS[i].name), 12.0, 400, fg, DT_CENTER | DT_VCENTER | DT_SINGLELINE, winrust_common::style::icon_face());
        }
    }
    if let Some(i) = PLUGINS.iter().position(|p| p.name == "topbar") {
        taskbar(ui, i, &s, hover);
    }
    let over = if hover == Some(ID_WT_PILL) { wt_index() } else { hover.filter(|&h| (ID_CHECK..ID_CHECK + PLUGINS.len()).contains(&h)).map(|h| h - ID_CHECK) };
    headline(ui, &s, over);
    footer(ui, &s, hover);
}

/// 0..1 and back, for the outline of the running step.
pub(crate) fn pulse() -> f32 {
    let t = clock(1200);
    if t < 0.5 { t * 2.0 } else { 2.0 - t * 2.0 }
}

/// Position inside a repeating `ms` long cycle, 0..1.
pub(crate) fn clock(ms: u128) -> f32 {
    (std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis()) % ms) as f32 / ms as f32
}

pub(crate) unsafe fn window(ui: &Ui, i: usize, l: &Look, hot: bool) {
    let p = &PLUGINS[i];
    let b = part_box(p.name);
    let grow = |d: f32| [b[0] - d, b[1] - d, b[2] + d, b[3] + d];
    let bad = l.word.is_some_and(|w| w.1);
    ui.shape([b[0] - 1.0, b[1] + 3.0, b[2] + 1.0, b[3] + 5.0], 8.0, argb(0, 70));
    if l.now {
        ui.shape(grow(3.0), 9.0, argb(rgb(255, 255, 255), 90 + (165.0 * pulse()) as u8));
    } else if bad {
        ui.shape(grow(3.0), 9.0, argb(rgb(255, 138, 128), 255));
    } else if hot {
        ui.shape(grow(2.0), 8.0, argb(rgb(255, 255, 255), 200));
    }
    let (body, cap, fg) = if l.on { (rgb(28, 31, 34), ACCENT, ON_ACCENT) } else { (rgb(233, 236, 239), rgb(211, 216, 221), INK) };
    // the caption: one line, or two when the name is long
    let name = p.title.get();
    let cap_r = b[2] - if p.settings { 49.0 } else { 25.0 };
    let cap_h = if ui.width(name, 12.0, 600) > cap_r - b[0] - 9.0 { 38.0 } else { 25.0 };
    ui.shape([b[0], b[1] + 10.0, b[2], b[3]], 7.0, argb(body, 255));
    ui.shape([b[0], b[1], b[2], b[1] + cap_h], 7.0, argb(cap, 255));
    ui.shape([b[0], b[1] + 10.0, b[2], b[1] + cap_h], 0.0, argb(cap, 255)); // square lower corners
    let one_line = if cap_h > 30.0 { DT_WORDBREAK | DT_EDITCONTROL } else { DT_SINGLELINE | DT_VCENTER };
    let top = if cap_h > 30.0 { 3.0 } else { 0.0 };
    ui.text(name, [b[0] + 9.0, b[1] + top, cap_r, b[1] + cap_h], 12.0, 600, fg, DT_LEFT | DT_END_ELLIPSIS | one_line);
    ui.text_in(mark(l), [b[2] - 25.0, b[1], b[2] - 7.0, b[1] + 25.0], 11.0, 400, fg, DT_CENTER | DT_VCENTER | DT_SINGLELINE, winrust_common::style::icon_face());
    let foot = if p.name == "wintools" && PAGE.get() == 0 && !UPD_ONLY.get() { 46.0 } else if l.word.is_some() { 22.0 } else { 8.0 };
    art(ui, p, [b[0] + 8.0, b[1] + cap_h + 6.0, b[2] - 8.0, b[3] - foot], l.on);
    if let Some((word, bad)) = l.word {
        ui.text(word, [b[0] + 6.0, b[3] - 21.0, b[2] - 6.0, b[3] - 4.0], 11.0, 600, word_color(l.on, bad), DT_CENTER | DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS);
    }
    if l.faded {
        ui.shape(b, 7.0, argb(rgb(22, 62, 98), 170));
    }
}

pub(crate) fn mark(l: &Look) -> &'static str {
    if l.on { "\u{E73E}" } else { "\u{E710}" } // tick, plus
}

pub(crate) fn word_color(on: bool, bad: bool) -> u32 {
    match (on, bad) {
        (true, true) => rgb(255, 138, 128),
        (true, false) => LIT,
        (false, true) => rgb(176, 28, 20),
        (false, false) => INK,
    }
}

pub(crate) unsafe fn taskbar(ui: &Ui, i: usize, s: &State, hover: Option<usize>) {
    let (l, b, icons) = (s.look(i), part_box("topbar"), winrust_common::style::icon_face());
    let hot = hover == Some(ID_CHECK + i);
    let (bg, fg) = if l.on { (rgb(21, 24, 27), LIT) } else { (rgb(227, 232, 238), INK) };
    ui.shape(b, 0.0, argb(if hot { lerp(bg, GREY, 0.25) } else { bg }, 255));
    if l.now {
        ui.shape([b[0], b[1], b[2], b[1] + 3.0], 0.0, argb(rgb(255, 255, 255), 90 + (165.0 * pulse()) as u8));
    }
    ui.text_in(mark(&l), [14.0, b[1], 32.0, b[3]], 12.0, 400, fg, DT_CENTER | DT_VCENTER | DT_SINGLELINE, icons);
    let name = format!("{} · {}", PLUGINS[i].title.get(), if l.on { "WinRust" } else { "Windows" });
    ui.text(&name, [40.0, b[1], 390.0, b[3]], 13.0, 600, fg, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS);
    for (k, g) in ["\u{E80A}", "\u{E721}", "\u{E8B7}", "\u{E774}", "\u{E715}"].into_iter().enumerate() {
        let x = DESK_W / 2.0 + (k as f32 - 2.0) * 36.0;
        ui.text_in(g, [x - 14.0, b[1], x + 14.0, b[3]], 17.0, 400, fg, DT_CENTER | DT_VCENTER | DT_SINGLELINE, icons);
    }
    let gear = gear_box("topbar");
    if let Some((word, bad)) = l.word {
        ui.text(word, [600.0, b[1], gear[0] - 8.0, b[3]], 12.0, 600, word_color(l.on, bad), DT_RIGHT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS);
    }
    if l.faded {
        ui.shape(b, 0.0, argb(rgb(22, 62, 98), 170));
    }
    if s.page == 0 && !s.upd {
        ui.text_in("\u{E713}", gear, 15.0, 400, if hover == Some(ID_GEAR + i) { ACCENT } else { fg }, DT_CENTER | DT_VCENTER | DT_SINGLELINE, icons);
    }
}

/// The headline under the windows and the lines below it: what the pointed component does, else what will or did happen.
pub(crate) unsafe fn headline(ui: &Ui, s: &State, over: Option<usize>) {
    let (msg, ok) = MSG.lock().unwrap().clone();
    let all = REMOVING_ALL.get();
    let red = rgb(255, 176, 168);
    let (head, sub, fg) = match s.page {
        0 => {
            let head = if s.upd { t!("Обновление", "Update", ja: "更新", pt: "Atualização", zh: "更新", es: "Actualizar", tw: "更新", uk: "Оновлення", ar: "التحديث", it: "Aggiorna") } else { t!("Щёлкните по тому, что хотите заменить", "Click what you want to replace", ja: "置き換えたいものをクリックしてください", pt: "Clique no que você quer substituir", zh: "点击想要替换的部分", cs: "Klikněte na to, co chcete nahradit", es: "Haz clic en lo que quieras reemplazar", de: "Klicken Sie auf das, was ersetzt werden soll", fr: "Cliquez sur ce que vous voulez remplacer", tr: "Değiştirmek istediğinize tıklayın", tw: "點選想要取代的部分", ko: "바꾸고 싶은 것을 클릭하세요", uk: "Клацніть те, що хочете замінити", ar: "انقر على ما تريد استبداله", it: "Fai clic su ciò che vuoi sostituire") };
            let (sub, fg) = if let Some(i) = over {
                let d = if PLUGINS[i].name == "wintools" { wt_hover_desc(PLUGINS[i].desc.get()) } else { kept_text(PLUGINS[i].name).unwrap_or(PLUGINS[i].desc.get()).to_string() };
                (d, SOFT)
            } else if !msg.is_empty() {
                (msg, if ok { SOFT } else { red })
            } else if !winrust_common::proc::elevated() {
                (t!("Нет прав администратора: запустите от имени администратора", "Not an administrator: run the installer as administrator", ar: "لست مسؤولًا: شغّل المثبّت كمسؤول", ja: "管理者ではありません: 管理者として実行してください", pt: "Sem direitos de administrador: execute como administrador", zh: "没有管理员权限：请以管理员身份运行", es: "Sin permisos de administrador: ejecuta el instalador como administrador", de: "Kein Administrator: Starten Sie das Setup als Administrator", fr: "Vous n’êtes pas administrateur : relancez l’installeur en tant qu’administrateur", tr: "Yönetici izni yok: kurucuyu yönetici olarak aç", tw: "沒有系統管理員權限：請以系統管理員身分執行安裝程式", ko: "관리자 권한이 없습니다. 설치 프로그램을 관리자 권한으로 실행하세요.", uk: "Немає прав адміністратора: запустіть від імені адміністратора", it: "Non sei amministratore: esegui l'installer come amministratore").into(), red)
            } else if s.upd {
                (t!("Отмеченное обновится из этой версии установщика. Настройки сохраняются.", "The ticked components are updated from this installer. Settings are kept.", ar: "تُحدّث المكونات المحددة من هذا المثبّت. وتبقى الإعدادات كما هي.", ja: "チェックしたものをこのインストーラーから更新します。設定は保持されます。", pt: "Os marcados são atualizados a partir deste instalador. As configurações são mantidas.", zh: "勾选的组件将用此安装程序更新，设置会保留。", es: "Los componentes marcados se actualizan desde este instalador. La configuración se conserva.", tw: "已勾選的元件將由此安裝程式進行更新，設定將會保留。", uk: "Позначені компоненти оновляться з цієї версії інсталятора. Параметри зберігаються.", it: "I componenti selezionati vengono aggiornati da questo installer. Le impostazioni vengono mantenute.").into(), SOFT)
            } else if s.add.is_empty() {
                (t!("Наведите на компонент, чтобы прочитать, что он меняет.", "Point at a component to read what it changes.", ar: "أشِر إلى مكوّن لقراءة ما يغيّره.", ja: "コンポーネントにポインターを合わせると、何が変わるかが表示されます。", pt: "Aponte para um componente para ler o que ele altera.", zh: "将指针移到组件上，即可查看它会更改什么。", es: "Pasa el puntero por un componente para leer qué cambia.", de: "Zeigen Sie auf eine Komponente, um zu lesen, was sie ändert.", fr: "Survolez un composant pour voir les modifications qu’il apporte.", tr: "Neyi değiştirdiğini görmek için bileşenin üzerine gel.", tw: "將游標移至元件上方，即可檢視其變更內容。", uk: "Наведіть на компонент, щоб прочитати, що він змінює.", it: "Passa il puntatore su un componente per leggere cosa modifica.").into(), SOFT)
            } else if s.add.iter().any(|&i| PLUGINS[i].name == "purge") {
                (t!("Удалённые приложения Windows не вернуть. Остальное можно отменить.", "The removed Windows apps do not come back. Everything else can be undone.", ar: "لا تعود تطبيقات Windows المزالة. ويمكن التراجع عن كل ما عداها.", ja: "削除した Windows アプリは元に戻せません。それ以外は元に戻せます。", pt: "Os apps do Windows removidos não voltam. O resto pode ser desfeito.", zh: "移除的 Windows 应用无法恢复，其他更改都可以撤销。", cs: "Odebrané aplikace Windows se nevrátí. Vše ostatní lze vrátit zpět.", es: "Las aplicaciones de Windows quitadas no vuelven. Lo demás se puede deshacer.", de: "Entfernte Windows-Apps kommen nicht zurück. Alles andere lässt sich rückgängig machen.", fr: "Les applications Windows supprimées ne reviennent pas. Le reste peut être annulé.", tr: "Kaldırılan Windows uygulamaları geri gelmez. Geri kalan her şey geri alınabilir.", tw: "移除的 Windows 應用程式無法復原，其他變更都可以還原。", ko: "제거한 Windows 앱은 되돌릴 수 없습니다. 나머지는 모두 되돌릴 수 있습니다.", uk: "Видалені програми Windows не повернути. Решту можна скасувати.", it: "Le app di Windows rimosse non tornano. Tutto il resto si può annullare.").into(), red)
            } else if s.rm.is_empty() && s.add.iter().all(|&i| PLUGINS[i].group == APPS) {
                (t!("Windows не меняется, добавятся только программы.", "Windows stays as it is, only programs are added.", ar: "يبقى Windows كما هو، وتُضاف البرامج فقط.", ja: "Windows は変更されず、プログラムが追加されるだけです。", pt: "O Windows não muda, só são adicionados programas.", zh: "Windows 保持不变，只会添加程序。", cs: "Windows se nemění, pouze přibudou programy.", es: "Windows no cambia, solo se agregan programas.", de: "Windows bleibt unverändert, es kommen nur Programme hinzu.", fr: "Windows ne change pas, seuls des programmes sont ajoutés.", tr: "Windows değişmez, yalnızca programlar eklenir.", tw: "Windows 保持不變，只會新增程式。", ko: "Windows는 그대로이고 프로그램만 추가됩니다.", uk: "Windows не змінюється, додадуться лише програми.", it: "Windows resta com'è, vengono solo aggiunti programmi.").into(), SOFT)
            } else {
                (t!("Части Windows изменятся. Всё можно вернуть.", "Parts of Windows will change. All of it can be undone.", ar: "ستتغير أجزاء من Windows. ويمكن التراجع عن كل ذلك.", ja: "Windows の一部が変わります。すべて元に戻せます。", pt: "Partes do Windows vão mudar. Tudo pode ser desfeito.", zh: "Windows 的部分组件会改变，全部可以恢复。", cs: "Části Windows se změní. Vše lze vrátit zpět.", es: "Cambiarán partes de Windows. Todo se puede deshacer.", de: "Teile von Windows ändern sich. Alles lässt sich rückgängig machen.", fr: "Des parties de Windows vont changer. Tout peut être annulé.", tr: "Windows'un bazı parçaları değişecek. Hepsi geri alınabilir.", tw: "Windows 的部分元件會改變，全部可以還原。", ko: "Windows의 일부가 바뀝니다. 모두 되돌릴 수 있습니다.", uk: "Частини Windows зміняться. Усе можна повернути.", it: "Alcune parti di Windows cambieranno. Tutto si può annullare.").into(), SOFT)
            };
            (head, sub, fg)
        }
        2 => {
            let head = if all { t!("Удаление WinRust", "Removing WinRust", ar: "جارٍ إزالة WinRust", ja: "WinRust を削除しています", pt: "Removendo a WinRust", zh: "正在移除 WinRust", es: "Quitando WinRust", de: "WinRust wird entfernt", fr: "Désinstallation de WinRust", tr: "WinRust kaldırılıyor", tw: "正在移除 WinRust", uk: "Видалення WinRust", it: "Rimozione di WinRust") } else { t!("Установка WinRust", "Installing WinRust", ar: "جارٍ تثبيت WinRust", ja: "WinRust をインストールしています", pt: "Instalando a WinRust", zh: "正在安装 WinRust", es: "Instalando WinRust", de: "WinRust wird installiert", fr: "Installation de WinRust", tr: "WinRust yükleniyor", tw: "正在安裝 WinRust", uk: "Установлення WinRust", it: "Installazione di WinRust") };
            let now = match s.steps.iter().position(|&(i, _)| i == s.job) {
                _ if all => t!("Возвращаются стандартные части Windows…", "Bringing the stock Windows parts back…", ar: "جارٍ إعادة أجزاء Windows الأصلية…", ja: "Windows 標準の部品を戻しています…", pt: "Trazendo de volta as partes originais do Windows…", zh: "正在恢复系统自带的 Windows 部件…", es: "Devolviendo las partes originales de Windows…", de: "Die Standardteile von Windows werden wiederhergestellt …", fr: "Restauration des composants Windows d’origine…", tr: "Windows'un kendi bileşenleri geri getiriliyor…", tw: "正在還原 Windows 原廠元件…", uk: "Повертаються стандартні компоненти Windows…", it: "Ripristino delle parti originali di Windows…").to_string(),
                Some(q) => format!("{}: {}  ({} / {})", if s.steps[q].1 { t!("Устанавливается", "Installing", ar: "جارٍ التثبيت", ja: "インストール中", pt: "Instalando", zh: "正在安装", es: "Instalando", de: "Wird installiert", fr: "Installation en cours", tr: "Yükleniyor", tw: "正在安裝", uk: "Встановлюється", it: "Installazione") } else { t!("Удаляется", "Removing", ar: "جارٍ الإزالة", ja: "削除中", pt: "Removendo", zh: "正在移除", es: "Quitando", de: "Wird entfernt", fr: "Suppression", tr: "Kaldırılıyor", tw: "正在移除", uk: "Видаляється", it: "Rimozione") }, PLUGINS[s.job].title.get(), q + 1, s.steps.len()),
                None => t!("Подготовка и точка восстановления…", "Preparing and making a restore point…", ar: "جارٍ التحضير وإنشاء نقطة استعادة…", ja: "準備と復元ポイントの作成中…", pt: "Preparando e criando um ponto de restauração…", zh: "正在准备并创建还原点…", es: "Preparando y creando un punto de restauración…", de: "Vorbereitung und Erstellen eines Wiederherstellungspunkts …", fr: "Préparation et création d’un point de restauration…", tr: "Hazırlanıyor ve geri yükleme noktası oluşturuluyor…", tw: "正在準備並建立還原點…", uk: "Підготовка й створення точки відновлення…", it: "Preparazione e creazione di un punto di ripristino…").to_string(),
            };
            (head, format!("{now}\n{}", t!("Не закрывайте окно до конца. Экран может мигнуть, пока меняются части Windows.", "Keep the window open until it finishes. The screen may flicker while Windows parts are swapped.", ar: "أبقِ النافذة مفتوحة حتى ينتهي. قد تومض الشاشة أثناء تبديل أجزاء Windows.", ja: "完了するまでウィンドウを閉じないでください。Windows の部品を入れ替える間、画面がちらつくことがあります。", pt: "Mantenha a janela aberta até terminar. A tela pode piscar enquanto partes do Windows são trocadas.", zh: "完成之前请不要关闭窗口。替换 Windows 部件时屏幕可能会闪烁。", es: "Deja la ventana abierta hasta que termine. La pantalla puede parpadear mientras se cambian partes de Windows.", de: "Lassen Sie das Fenster geöffnet, bis der Vorgang abgeschlossen ist. Der Bildschirm kann flackern, während Windows-Teile ausgetauscht werden.", fr: "Gardez cette fenêtre ouverte jusqu’à la fin. L’écran peut clignoter pendant le remplacement des composants Windows.", tr: "İşlem bitene kadar pencereyi açık tut. Windows bileşenleri değişirken ekran titreyebilir.", tw: "完成前請勿關閉此視窗。取代 Windows 元件時，螢幕可能會閃爍。", uk: "Не закривайте вікно до завершення. Екран може блимнути, поки замінюються компоненти Windows.", it: "Tieni aperta la finestra fino al termine. Lo schermo potrebbe sfarfallare mentre vengono sostituite parti di Windows.")), SOFT)
        }
        _ => {
            let head = match (ok, all) {
                (true, true) => t!("WinRust удалён", "WinRust has been removed", ar: "أُزيل WinRust", ja: "WinRust を削除しました", pt: "A WinRust foi removida", zh: "WinRust 已移除", es: "WinRust se ha quitado", de: "WinRust wurde entfernt", fr: "WinRust a été désinstallé", tr: "WinRust kaldırıldı", tw: "WinRust 已移除", uk: "WinRust видалено", it: "WinRust è stato rimosso"),
                (true, false) => t!("Установка WinRust завершена", "WinRust setup has finished", ar: "انتهى إعداد WinRust", ja: "WinRust のセットアップが完了しました", pt: "A instalação da WinRust terminou", zh: "WinRust 安装已完成", es: "La instalación de WinRust ha terminado", de: "Das WinRust-Setup ist abgeschlossen", fr: "L’installation de WinRust est terminée", tr: "WinRust kurulumu tamamlandı", tw: "WinRust 安裝已完成", uk: "Установлення WinRust завершено", it: "L'installazione di WinRust è terminata"),
                (false, _) => t!("Готово, но не всё получилось", "Finished, but not everything worked", ar: "انتهى، لكن لم ينجح كل شيء", ja: "完了しましたが、一部失敗しました", pt: "Concluído, mas nem tudo funcionou", zh: "已完成，但有部分失败", es: "Terminó, pero no todo funcionó", de: "Abgeschlossen, aber nicht alles hat funktioniert", fr: "Terminé, mais certaines opérations ont échoué", tr: "Bitti ama bazı şeyler yolunda gitmedi", tw: "已完成，但部分項目發生問題", uk: "Завершено, але не все вдалося", it: "Terminato, ma non tutto ha funzionato"),
            };
            let sub = if !ok {
                // the pointed component's own error, else all of them
                over.and_then(|i| s.results.iter().find(|r| r.0 == i)).and_then(|r| r.2.clone()).unwrap_or(msg)
            } else if all {
                t!("Вернулись поиск Windows, стандартный диспетчер задач, панель задач и Проводник.", "Windows Search, the stock Task Manager, the taskbar and Explorer are back.", ar: "عاد Windows Search وإدارة المهام الأصلية وشريط المهام ومستكشف الملفات.", ja: "Windows 検索、標準のタスク マネージャー、タスクバー、エクスプローラーが戻りました。", pt: "A Pesquisa do Windows, o Gerenciador de Tarefas padrão, a barra de tarefas e o Explorer voltaram.", zh: "Windows 搜索、系统任务管理器、任务栏和资源管理器都已恢复。", es: "Volvieron la Búsqueda de Windows, el Administrador de tareas original, la barra de tareas y el Explorador.", de: "Die Windows-Suche, der Standard-Task-Manager, die Taskleiste und der Explorer sind wieder da.", fr: "La recherche Windows, le Gestionnaire des tâches, la barre des tâches et l’Explorateur sont restaurés.", tr: "Windows Arama, eski Görev Yöneticisi, görev çubuğu ve Explorer geri geldi.", tw: "Windows Search、系統工作管理員、工作列與檔案總管皆已還原。", uk: "Повернулися пошук Windows, стандартний диспетчер завдань, панель завдань і Провідник.", it: "Windows Search, la Gestione attività originale, la barra delle applicazioni ed Explorer sono tornati.").to_string()
            } else {
                format!("{}\n{msg}", t!("Компоненты уже работают. Перезагрузка не обязательна.", "The components are already running. No restart is needed.", ar: "المكونات تعمل بالفعل. لا حاجة إلى إعادة التشغيل.", ja: "コンポーネントはすでに動作しています。再起動は不要です。", pt: "Os componentes já estão funcionando. Não é preciso reiniciar.", zh: "组件已在运行，无需重启。", es: "Los componentes ya están en marcha. No hace falta reiniciar.", de: "Die Komponenten laufen bereits. Ein Neustart ist nicht nötig.", fr: "Les composants sont déjà actifs. Aucun redémarrage n’est nécessaire.", tr: "Bileşenler çalışıyor. Yeniden başlatmana gerek yok.", tw: "元件已在執行中，無須重新啟動。", uk: "Компоненти вже працюють. Перезавантаження не обов'язкове.", it: "I componenti sono già in esecuzione. Non serve riavviare."))
            };
            (head, sub, if ok { SOFT } else { red })
        }
    };
    ui.text(head, [40.0, SAY_T, DESK_W - 40.0, SAY_T + 30.0], 21.0, 600, TEXT, DT_CENTER | DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS);
    ui.text(&sub, [60.0, SAY_T + 32.0, DESK_W - 60.0, BAR_T - 4.0], 13.0, 400, fg, DT_CENTER | DT_WORDBREAK | DT_EDITCONTROL | DT_END_ELLIPSIS);
}
