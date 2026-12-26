//! Hit testing, clicks and the window procedure.
use super::*;

/// Clickable thing under the cursor (ID_*). While a panel is up only its buttons count; while a job runs nothing does.
pub(crate) unsafe fn hit(hwnd: HWND, lp: isize) -> Option<usize> {
    let (x, y) = ((lp & 0xFFFF) as i16 as f32, ((lp >> 16) & 0xFFFF) as i16 as f32);
    let mut rc: RECT = zeroed();
    let s = scale();
    GetClientRect(hwnd, &mut rc);
    let w = rc.right as f32 / s;
    let inside = |b: Box4| x >= b[0] * s && x <= b[2] * s && y >= b[1] * s && y <= b[3] * s;
    if let Some(i) = SETTINGS.get() {
        return hit_settings_panel(w, i, inside);
    }
    if DIALOG.with_borrow(|d| d.is_some()) {
        let (_, cancel, ok) = dialog_boxes(w);
        return if inside(ok) { Some(ID_OK) } else if inside(cancel) { Some(ID_CANCEL) } else { None };
    }
    if BUSY.load(Relaxed) {
        return None;
    }
    if inside(lang_box()) {
        return Some(ID_LANG);
    }
    if update::NEWER.lock().unwrap().is_some() && inside(update_box()) {
        return Some(ID_UPDATE);
    }
    let n_inst = rows().any(|i| INSTALLED[i].load(Relaxed));
    match PAGE.get() {
        0 => {
            let upd = UPD_ONLY.get();
            if let Some(i) = desk::gear_at(inside).filter(|_| !upd) {
                return Some(ID_GEAR + i);
            }
            if !upd && inside(wt_pill_box()) {
                return Some(ID_WT_PILL);
            }
            if let Some(i) = desk::part_at(inside) {
                return (!upd || STALE[i].load(Relaxed)).then_some(ID_CHECK + i);
            }
            if !upd && n_inst && inside(rollback_box()) {
                return Some(ID_ROLLBACK);
            }
            if !upd && n_inst && winrust_common::shortcuts::tool_exe().is_some() && inside(shortcuts_box()) {
                return Some(ID_SHORTCUTS);
            }
            if !upd && !n_inst && inside(wide_link_box()) {
                return Some(ID_TRY);
            }
            if inside(back_box()) {
                return desk::secondary().map(|(id, _)| id);
            }
            (inside(primary_box()) && desk::primary().1 != 3).then_some(ID_MAIN)
        }
        3 => {
            // a failed component shows its own error when pointed at
            if let Some(i) = desk::part_at(inside) {
                return RESULTS.lock().unwrap().iter().any(|r| r.0 == i && r.2.is_some()).then_some(ID_CHECK + i);
            }
            if show_default_link() && inside(wide_link_box()) {
                return Some(ID_DEFAULT_APPS);
            }
            if inside(back_box()) {
                return Some(ID_BACK);
            }
            inside(primary_box()).then_some(ID_MAIN)
        }
        _ => None,
    }
}

/// Runs `job` off the UI thread; its Ok/Err text becomes the status line and the done page follows. `which` = plugin
/// index, n = rollback.
pub(crate) unsafe fn click(hwnd: HWND, id: usize) {
    if let Some(i) = SETTINGS.get() {
        click_settings_panel(hwnd, i, id);
        return;
    }
    if id == ID_OK || id == ID_CANCEL {
        return close_dialog(hwnd, id == ID_OK);
    }
    if BUSY.load(Relaxed) {
        return;
    }
    let repaint = || InvalidateRect(hwnd, null(), 0);
    match (PAGE.get(), id) {
        (_, ID_LANG) => {
            open_lang_list(hwnd);
            HOVER.set(None);
            repaint();
        }
        (_, ID_UPDATE) => {
            let _ = Command::new(winrust_common::launch::system_program("explorer.exe")).arg(format!("{}/latest", update::BASE)).spawn();
        }
        (_, ID_SHORTCUTS) => {
            let _ = winrust_common::shortcuts::open_tool(None);
        }
        (0, ID_UPD_PAGE) => {
            open_update_page();
            repaint();
        }
        (0, ID_MAIN) if !UPD_ONLY.get() && diff() == (vec![], vec![]) && any_stale() => {
            open_update_page();
            repaint();
        }
        (0, ID_TRY) => {
            // its own process: the trial outlives this window and always puts the taskbar back
            match env::current_exe().and_then(|e| Command::new(e).arg("try").spawn()) {
                Ok(_) => { ShowWindow(hwnd, SW_MINIMIZE); }
                Err(e) => *MSG.lock().unwrap() = (tf!("Ошибка: {e}", "Error: {e}", ar: "خطأ: {e}", ja: "エラー: {e}", pt: "Erro: {e}", zh: "错误：{e}", es: "Error: {e}", de: "Fehler: {e}", fr: "Erreur : {e}", tr: "Hata: {e}", tw: "錯誤：{e}", uk: "Помилка: {e}", it: "Errore: {e}"), false),
            }
            repaint();
        }
        (0, ID_ROLLBACK) => ask(hwnd, Dialog {
            title: t!("Удалить WinRust?", "Remove WinRust?", ar: "هل تريد إزالة WinRust؟", ja: "WinRust を削除しますか?", pt: "Remover a WinRust?", zh: "移除 WinRust？", es: "¿Quitar WinRust?", de: "WinRust entfernen?", fr: "Désinstaller WinRust ?", tr: "WinRust kaldırılsın mı?", tw: "要移除 WinRust 嗎？", uk: "Видалити WinRust?", it: "Rimuovere WinRust?").into(),
            text: t!("Все компоненты будут удалены. Вернутся поиск Windows, стандартный диспетчер задач, панель задач и обычный Проводник.", "All components will be removed. Windows Search, the stock Task Manager, the taskbar and regular Explorer come back.", ar: "ستُزال كل المكونات. وسيعود Windows Search وإدارة المهام الأصلية وشريط المهام ومستكشف الملفات العادي.", ja: "すべてのコンポーネントが削除されます。Windows 検索、標準のタスク マネージャー、タスクバー、通常のエクスプローラーが元に戻ります。", pt: "Todos os componentes serão removidos. A Pesquisa do Windows, o Gerenciador de Tarefas padrão, a barra de tarefas e o Explorer comum voltam.", zh: "所有组件都将被移除。Windows 搜索、系统自带的任务管理器、任务栏和常规资源管理器都会恢复。", es: "Se quitarán todos los componentes. Vuelven la Búsqueda de Windows, el Administrador de tareas original, la barra de tareas y el Explorador normal.", de: "Alle Komponenten werden entfernt. Die Windows-Suche, der Standard-Task-Manager, die Taskleiste und der normale Explorer kommen zurück.", fr: "Tous les composants seront supprimés. La recherche Windows, le Gestionnaire des tâches, la barre des tâches et l’Explorateur seront restaurés.", tr: "Tüm bileşenler kaldırılacak. Windows Arama, yerleşik Görev Yöneticisi, görev çubuğu ve normal Explorer geri gelecek.", tw: "所有元件都將被移除。Windows Search、系統內建的工作管理員、工作列與標準檔案總管將會還原。", uk: "Усі компоненти буде видалено. Повернуться пошук Windows, стандартний диспетчер завдань, панель завдань і звичайний Провідник.", it: "Tutti i componenti verranno rimossi. Tornano Windows Search, Gestione attività di Windows, la barra delle applicazioni ed Esplora file di Windows.").into(),
            ok: t!("Удалить всё", "Remove all", ar: "إزالة الكل", ja: "すべて削除", pt: "Remover tudo", zh: "全部移除", es: "Quitar todo", de: "Alles entfernen", fr: "Tout supprimer", tr: "Hepsini kaldır", tw: "全部移除", uk: "Видалити все", it: "Rimuovi tutto").into(),
            danger: true,
            act: Act::Rollback,
        }),
        (0, ID_BACK) => {
            UPD_ONLY.set(false);
            HOVER.set(None);
            repaint();
        }
        (0, ID_WT_PILL) => {
            if let Some(wt) = wt_index() { SETTINGS.set(Some(wt)); HOVER.set(None); repaint(); }
        }
        (0, i) if (ID_GEAR..ID_CHECK).contains(&i) => {
            SETTINGS.set(Some(i - ID_GEAR));
            HOVER.set(None);
            repaint();
        }
        (0, i) if i >= ID_CHECK && UPD_ONLY.get() => {
            let i = i - ID_CHECK;
            if STALE[i].load(Relaxed) {
                PICK[i].fetch_xor(true, Relaxed);
            }
            repaint();
        }
        (0, ID_MAIN) if UPD_ONLY.get() => {
            ask(hwnd, Dialog {
                title: t!("Обновить выбранные?", "Update the selected?", ar: "هل تريد تحديث المحددة؟", ja: "選択したものを更新しますか?", pt: "Atualizar os selecionados?", zh: "更新所选项目？", es: "¿Actualizar lo seleccionado?", tw: "要更新所選項目嗎？", uk: "Оновити вибрані?", it: "Aggiornare i selezionati?").into(),
                text: tf!("Будут обновлены из этой версии установщика: {}. Остальные компоненты не трогаются, настройки сохраняются.", "Updated from this installer: {}. The other components are left alone, settings are kept.", ar: "حُدّثت من هذا المثبّت: {}. وتُترك المكونات الأخرى كما هي، وتبقى الإعدادات.", ja: "このインストーラーから更新: {}。他のコンポーネントは変更されず、設定は保持されます。", pt: "Atualizados a partir deste instalador: {}. Os outros componentes ficam como estão, as configurações são mantidas.", zh: "将用此安装程序更新：{}。其他组件保持不变，设置会保留。", es: "Actualizado desde este instalador: {}. Los demás componentes se dejan como están, la configuración se conserva.", tw: "將由此安裝程式更新：{}。其他元件保持不變，設定將會保留。", uk: "Буде оновлено з цієї версії інсталятора: {}. Інші компоненти залишаться без змін, налаштування збережуться.", it: "Aggiornati da questo installer: {}. Gli altri componenti non vengono toccati, le impostazioni vengono mantenute.", names(&picked())),
                ok: t!("Обновить", "Update", ar: "التحديث", ja: "更新", pt: "Atualizar", zh: "更新", es: "Actualizar", tw: "更新", uk: "Оновити", it: "Aggiorna").into(),
                danger: false,
                act: Act::UpdatePicked,
            })
        }
        (0, i) if (ID_CHECK..ID_CHECK + PLUGINS.len()).contains(&i) => {
            let i = i - ID_CHECK;
            if !locked(i) {
                MSG.lock().unwrap().0.clear(); // an old error would hide what the choice does
                let on = if PLUGINS[i].name == "wintools" { wt_toggle_bundle() } else { !SELECTED[i].fetch_xor(true, Relaxed) };
                let link = linked(PLUGINS[i].name, on).and_then(|(other, v)| Some((PLUGINS.iter().position(|p| p.name == other)?, v)));
                let (set, memory) = drag(DRAGGED.get(), i, link, |o| SELECTED[o].load(Relaxed));
                if let Some((o, v)) = set {
                    SELECTED[o].store(v, Relaxed);
                }
                DRAGGED.set(memory);
            }
            repaint();
        }
        (0, ID_MAIN) => {
            let (rm, add) = diff();
            if rm.is_empty() && add.iter().all(|&i| replaces_nothing(PLUGINS[i].name)) {
                let h = hwnd as isize;
                return start(hwnd, STARTING, move || apply(h)); // nothing in Windows changes: no questions
            }
            let mut text = String::new();
            if !add.is_empty() {
                text.push_str(&tf!("Будет установлено: {}.", "To be installed: {}.", ar: "ستُثبّت: {}.", ja: "インストールされるもの: {}。", pt: "Serão instalados: {}.", zh: "将安装：{}。", es: "Se instalará: {}.", de: "Wird installiert: {}.", fr: "À installer : {}.", tr: "Yüklenecek: {}.", tw: "將安裝：{}。", uk: "Буде встановлено: {}.", it: "Da installare: {}.", names(&add)));
            }
            if !rm.is_empty() {
                if !text.is_empty() {
                    text.push('\n');
                }
                text.push_str(&tf!("Будет удалено: {} (вернутся стандартные части Windows).", "To be removed: {} (the stock Windows parts come back).", ar: "ستُزال: {} (وتعود أجزاء Windows الأصلية).", ja: "削除されるもの: {} (Windows 標準の部品が元に戻ります)。", pt: "Serão removidos: {} (as partes originais do Windows voltam).", zh: "将移除：{}（系统自带的 Windows 部件会恢复）。", es: "Se quitará: {} (vuelven las partes originales de Windows).", de: "Wird entfernt: {} (die Standardteile von Windows kommen zurück).", fr: "À supprimer : {} (les composants Windows d’origine seront restaurés).", tr: "Kaldırılacak: {} (Windows'un kendi bileşenleri geri gelir).", tw: "將移除：{}（Windows 原廠元件將會還原）。", uk: "Буде видалено: {} (повернуться стандартні компоненти Windows).", it: "Da rimuovere: {} (tornano le parti originali di Windows).", names(&rm)));
            }
            // what the big ones change gets its own warning
            let mut big: Vec<usize> = add.iter().copied().filter(|&i| PLUGINS[i].name == RUST_EXPLORER || !PLUGINS[i].bulk).collect();
            big.sort_by_key(|&i| PLUGINS[i].name != "purge"); // the one that cannot be undone is read first
            for i in big {
                let warn = if PLUGINS[i].name == "wintools" { wt_warning(wt_selected(), PLUGINS[i].warn.get()) } else { PLUGINS[i].warn.get().to_string() };
                text.push_str(&format!("\n\n{}: {warn}", PLUGINS[i].title.get()));
                if let Some(note) = (PLUGINS[i].name == RUST_EXPLORER).then(rx_guests_note).flatten() {
                    text.push_str(&format!("\n{note}"));
                }
            }
            if !add.is_empty() {
                text.push_str(t!("\n\nТочка восстановления создаётся, если включена защита системы.", "\n\nA restore point is made if System Protection is on.", ar: "\n\nتُنشأ نقطة استعادة إذا كانت حماية النظام مفعّلة.", ja: "\n\nシステムの保護が有効なら復元ポイントを作成します。", pt: "\n\nUm ponto de restauração é criado se a Proteção do Sistema estiver ativa.", zh: "\n\n如果已开启系统保护，安装前会创建还原点。", es: "\n\nSe crea un punto de restauración si la Protección del sistema está activada.", de: "\n\nEin Wiederherstellungspunkt wird erstellt, wenn der Systemschutz aktiviert ist.", fr: "\n\nUn point de restauration est créé si la protection du système est activée.", tr: "\n\nSistem Koruması açıksa geri yükleme noktası oluşturulur.", tw: "\n\n如果已開啟系統保護，將會建立還原點。", uk: "\n\nТочка відновлення створюється, якщо увімкнено захист системи.", it: "\n\nViene creato un punto di ripristino se Protezione sistema è attiva."));
            }
            let purge = add.iter().any(|&i| PLUGINS[i].name == "purge");
            let (title, ok, danger) = if purge {
                (t!("Удалить приложения навсегда?", "Remove apps for good?", ar: "هل تريد إزالة التطبيقات نهائيًا؟", ja: "アプリを完全に削除しますか?", pt: "Remover os apps de vez?", zh: "永久删除应用？", es: "¿Quitar las aplicaciones para siempre?", de: "Apps dauerhaft entfernen?", fr: "Supprimer définitivement les applications ?", tr: "Uygulamalar kalıcı olarak silinsin mi?", tw: "要永久移除應用程式嗎？", uk: "Видалити програми назавжди?", it: "Rimuovere le app per sempre?"), t!("Удалить навсегда", "Remove for good", ar: "إزالة نهائية", ja: "完全に削除", pt: "Remover de vez", zh: "永久删除", es: "Quitar para siempre", de: "Dauerhaft entfernen", fr: "Supprimer définitivement", tr: "Kalıcı olarak sil", tw: "永久移除", uk: "Видалити назавжди", it: "Rimuovi per sempre"), true)
            } else if add.is_empty() {
                (t!("Удалить выбранное?", "Remove the selected?", ar: "هل تريد إزالة المحددة؟", ja: "選択したものを削除しますか?", pt: "Remover os selecionados?", zh: "移除所选项目？", es: "¿Quitar lo seleccionado?", de: "Auswahl entfernen?", fr: "Supprimer les éléments sélectionnés ?", tr: "Seçilenler kaldırılsın mı?", tw: "要移除選取的項目嗎？", uk: "Видалити вибране?", it: "Rimuovere i selezionati?"), t!("Удалить", "Remove", ar: "إزالة", ja: "削除", pt: "Remover", zh: "移除", es: "Quitar", de: "Entfernen", fr: "Supprimer", tr: "Kaldır", tw: "移除", uk: "Видалити", it: "Rimuovi"), true)
            } else if rm.is_empty() {
                (t!("Установить выбранное?", "Install the selected?", ar: "هل تريد تثبيت المحددة؟", ja: "選択したものをインストールしますか?", pt: "Instalar os selecionados?", zh: "安装所选项目？", es: "¿Instalar lo seleccionado?", de: "Auswahl installieren?", fr: "Installer les éléments sélectionnés ?", tr: "Seçilenler yüklensin mi?", tw: "要安裝選取的項目嗎？", uk: "Установити вибране?", it: "Installare i selezionati?"), t!("Установить", "Install", ar: "تثبيت", ja: "インストール", pt: "Instalar", zh: "安装", es: "Instalar", de: "Installieren", fr: "Installer", tr: "Yükle", tw: "安裝", ko: "설치", uk: "Установити", it: "Installa"), false)
            } else {
                (t!("Применить изменения?", "Apply the changes?", ar: "هل تريد تطبيق التغييرات؟", ja: "変更を適用しますか?", pt: "Aplicar as alterações?", zh: "应用更改？", es: "¿Aplicar los cambios?", de: "Änderungen anwenden?", fr: "Appliquer les modifications ?", tr: "Değişiklikler uygulansın mı?", tw: "要套用變更嗎？", uk: "Застосувати зміни?", it: "Applicare le modifiche?"), t!("Применить", "Apply", ar: "تطبيق", ja: "適用", pt: "Aplicar", zh: "应用", es: "Aplicar", de: "Anwenden", fr: "Appliquer", tr: "Uygula", tw: "套用", uk: "Застосувати", it: "Applica"), false)
            };
            ask(hwnd, Dialog { title: title.into(), text, ok: ok.into(), danger, act: Act::InstallAll });
        }
        (3, ID_DEFAULT_APPS) => {
            // the installer runs elevated: explorer.exe opens Settings as the desktop user; one click there sets the default
            // RegisteredApplications keeps the English name in every UI language
            let uri = winrust_common::settings::default_apps_uri("WinRust Notepad");
            let _ = Command::new(winrust_common::launch::system_program("explorer.exe")).arg(uri).spawn();
        }
        (3, ID_BACK) => {
            reset_selection();
            MSG.lock().unwrap().0.clear();
            PAGE.set(0);
            HOVER.set(None);
            repaint();
        }
        (3, ID_MAIN) => {
            DestroyWindow(hwnd);
        }
        _ => {}
    }
}

pub(crate) unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_PAINT => paint(hwnd),
        WM_ERASEBKGND => return 1,
        WM_MOUSEMOVE => {
            let h = hit(hwnd, lp);
            if h != HOVER.get() {
                HOVER.set(h);
                InvalidateRect(hwnd, null(), 0);
            }
            let mut t = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: hwnd, dwHoverTime: 0 };
            TrackMouseEvent(&mut t);
        }
        WM_SETCURSOR if (lp & 0xFFFF) as u32 == HTCLIENT => {
            SetCursor(LoadCursorW(null_mut(), if HOVER.get().is_some() { IDC_HAND } else { IDC_ARROW }));
            return 1;
        }
        WM_MOUSELEAVE => {
            HOVER.set(None);
            InvalidateRect(hwnd, null(), 0);
        }
        WM_LBUTTONUP => {
            if let Some(i) = hit(hwnd, lp) {
                click(hwnd, i);
            } else if SETTINGS.get().is_some() {
                close_settings_if_outside(hwnd, lp);
            }
        }
        WM_KEYDOWN if SETTINGS.get().is_some() && wp as u16 == VK_ESCAPE => {
            SETTINGS.set(None);
            InvalidateRect(hwnd, null(), 0);
        }
        WM_KEYDOWN if DIALOG.with_borrow(|d| d.is_some()) => match wp as u16 {
            VK_ESCAPE => close_dialog(hwnd, false),
            VK_RETURN if DIALOG.with_borrow(|d| d.as_ref().is_some_and(|d| !d.danger)) => close_dialog(hwnd, true), // a dangerous one needs the click

            _ => {}
        },
        WM_LANG_DONE => lang_changed(hwnd, wp != 0),
        WM_DONE => finished(hwnd),
        WM_TIMER if wp == 1 => {
            InvalidateRect(hwnd, null(), 0); // the progress page's animation
        }
        WM_CLOSE if BUSY.load(Relaxed) => {} // closing mid-install would leave the system half-changed
        WM_DESTROY => {
            LANG_OPEN.with(|o| {
                if let Some(h) = o.take() {
                    DestroyWindow(h);
                }
            });
            PostQuitMessage(0)
        }
        _ => return DefWindowProcW(hwnd, msg, wp, lp),
    }
    0
}
