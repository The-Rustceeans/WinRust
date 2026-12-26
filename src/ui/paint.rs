//! The window: the desktop, the footer and the popups over them.
use super::*;

/// Pixels per logical px: the screen's DPI, shrunk so the whole window fits the work area (small screens, big DPI).
pub(crate) fn scale() -> f32 {
    unsafe {
        let dc = GetDC(null_mut());
        let mut s = GetDeviceCaps(dc, LOGPIXELSX as i32) as f32 / 96.0;
        ReleaseDC(null_mut(), dc);
        let mut wa: RECT = zeroed();
        if SystemParametersInfoW(SPI_GETWORKAREA, 0, &mut wa as *mut _ as *mut _, 0) != 0 {
            let frame = GetSystemMetrics(SM_CYCAPTION) + 2 * GetSystemMetrics(SM_CYFIXEDFRAME) + 8;
            s = s.min(((wa.bottom - wa.top - frame) as f32 / WIN_H).min((wa.right - wa.left - 8) as f32 / WIN_W).max(0.5));
        }
        s
    }
}

pub(crate) unsafe fn paint(hwnd: HWND) {
    let mut ps: PAINTSTRUCT = zeroed();
    let hdc = BeginPaint(hwnd, &mut ps);
    let mut rc: RECT = zeroed();
    GetClientRect(hwnd, &mut rc);
    let (cw, ch) = (rc.right, rc.bottom);
    let mem = CreateCompatibleDC(hdc);
    let bmp = CreateCompatibleBitmap(hdc, cw, ch);
    let ob = SelectObject(mem, bmp);
    let s = scale();
    let bgb = CreateSolidBrush(BG);
    FillRect(mem, &rc, bgb);
    DeleteObject(bgb);
    let mut g = null_mut::<GpGraphics>();
    GdipCreateFromHDC(mem, &mut g);
    GdipSetSmoothingMode(g, SmoothingModeAntiAlias);
    let ui = Ui { dc: mem, g, s };
    let w = cw as f32 / s;
    let hover = HOVER.get();
    let hot = |id: usize| hover == Some(id);
    desk::paint(&ui, hover);

    // confirmation dialog over the dimmed window
    let dialog = DIALOG.with_borrow(|d| d.as_ref().map(|d| (d.title.clone(), d.text.clone(), d.ok.clone(), d.danger)));
    if let Some((title, text, ok_label, danger)) = dialog {
        ui.shape([0.0, 0.0, w, WIN_H + 1.0], 0.0, argb(0, 160));
        let (d, cancel, okb) = dialog_boxes(w);
        ui.round(d, 4.0, PANEL, BORDER);
        ui.shape([d[0], d[1], d[2], d[1] + 3.0], 0.0, argb(if danger { BAD } else { ACCENT }, 255));
        // the red of a danger is close to the accent: a warning sign tells them apart
        let tl = if danger { d[0] + 54.0 } else { d[0] + 24.0 };
        if danger {
            ui.text_in("\u{E7BA}", [d[0] + 24.0, d[1] + 22.0, tl, d[1] + 50.0], 20.0, 400, rgb(255, 204, 0), DT_LEFT | DT_VCENTER | DT_SINGLELINE, winrust_common::style::icon_face());
        }
        ui.text(&title, [tl, d[1] + 22.0, d[2] - 24.0, d[1] + 50.0], 16.0, 600, TEXT, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS);
        ui.text(&text, [d[0] + 24.0, d[1] + 60.0, d[2] - 24.0, cancel[1] - 14.0], 12.5, 400, DIM, DT_LEFT | DT_WORDBREAK | DT_EDITCONTROL | DT_END_ELLIPSIS);
        button(&ui, cancel, t!("Отмена", "Cancel", ar: "إلغاء الأمر", ja: "キャンセル", pt: "Cancelar", zh: "取消", es: "Cancelar", de: "Abbrechen", fr: "Annuler", tr: "İptal", tw: "取消", uk: "Скасувати", it: "Annulla"), 1, hot(ID_CANCEL));
        button(&ui, okb, &ok_label, if danger { 2 } else { 0 }, hot(ID_OK));
    }

    // settings panel of a plugin (topbar: the OneDrive icon, rust-search: Windows' own search, wintools: app list)
    if let Some(i) = SETTINGS.get() {
        ui.shape([0.0, 0.0, w, WIN_H + 1.0], 0.0, argb(0, 160));
        if PLUGINS[i].name == "wintools" {
            paint_wt_panel(&ui, w, i, hover);
        } else {
        let (d, _, closeb) = settings_boxes(w);
        ui.round(d, 4.0, PANEL, BORDER);
        ui.shape([d[0], d[1], d[2], d[1] + 3.0], 0.0, argb(ACCENT, 255));
        ui.text(&tf!("Настройки: {}", "{} settings", ar: "إعدادات {}", ja: "{} の設定", pt: "Configurações de {}", zh: "{} 设置", es: "Configuración de {}", de: "{}-Einstellungen", fr: "Paramètres de {}", tr: "{} ayarları", tw: "{} 設定", uk: "Налаштування: {}", it: "Impostazioni di {}", PLUGINS[i].title.get()), [d[0] + 24.0, d[1] + 22.0, d[2] - 24.0, d[1] + 50.0], 16.0, 600, TEXT, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS);
        let group = [d[0] + 24.0, d[1] + 72.0, d[2] - 24.0, d[1] + 72.0 + 64.0];
        let inner = rgb(56, 56, 56);
        ui.round(group, 3.0, inner, inner);
        let (sw, t) = (switch_box(w), group[1]);
        let (label, sub, on) = if PLUGINS[i].name == "rust-search" {
            (t!("Оставить поиск Windows включённым", "Keep Windows Search on", ar: "إبقاء Windows Search مفعّلًا", ja: "Windows 検索を有効のままにする", pt: "Manter a pesquisa do Windows ativa", zh: "保持 Windows 搜索启用", es: "Mantener activa la búsqueda de Windows", de: "Windows-Suche eingeschaltet lassen", fr: "Garder la recherche Windows active", tr: "Windows aramasını açık tut", tw: "保持 Windows 搜尋啟用", ko: "Windows 검색을 켜 둔 채로 사용", uk: "Залишити пошук Windows увімкненим", it: "Mantieni attivo Windows Search"), t!("Работает рядом с поиском WinRust, а не заменяется им", "It works next to WinRust's search instead of being replaced", ar: "يعمل بجانب بحث WinRust بدلًا من استبداله", ja: "置き換えずに、WinRust の検索と並べて使えます", pt: "Funciona ao lado da pesquisa da WinRust em vez de ser substituída", zh: "与 WinRust 搜索并存，而不是被取代", es: "Funciona junto a la búsqueda de WinRust en vez de ser reemplazada", de: "Sie läuft neben der WinRust-Suche, statt ersetzt zu werden", fr: "Elle fonctionne à côté de celle de WinRust au lieu d’être remplacée", tr: "WinRust aramasının yerine geçmesi yerine onunla birlikte çalışır", tw: "與 WinRust 搜尋並存，而不是被取代", ko: "WinRust 검색으로 바뀌지 않고 함께 작동합니다", uk: "Працює поруч із пошуком WinRust, а не замінюється ним", it: "Funziona accanto alla ricerca di WinRust invece di essere sostituito"), keep_windows_search())
        } else {
            (t!("Скрыть значок OneDrive", "Hide the OneDrive icon", ar: "إخفاء أيقونة OneDrive", ja: "OneDrive アイコンを隠す", pt: "Ocultar o ícone do OneDrive", zh: "隐藏 OneDrive 图标", es: "Ocultar el ícono de OneDrive", de: "OneDrive-Symbol ausblenden", fr: "Masquer l’icône OneDrive", tr: "OneDrive simgesini gizle", tw: "隱藏 OneDrive 圖示", uk: "Приховати значок OneDrive", it: "Nascondi l'icona di OneDrive"), t!("Синхронизация продолжает работать", "Sync keeps working", ar: "تستمر المزامنة في العمل", ja: "同期は引き続き動作します", pt: "A sincronização continua funcionando", zh: "同步功能仍可正常使用", es: "La sincronización sigue funcionando", de: "Die Synchronisierung läuft weiter", fr: "La synchronisation continue de fonctionner", tr: "Eşitleme çalışmaya devam eder", tw: "同步處理功能仍可正常運作", uk: "Синхронізація продовжує працювати", it: "La sincronizzazione continua a funzionare"), od_hidden())
        };
        ui.text(label, [group[0] + 16.0, t + 12.0, sw[0] - 12.0, t + 32.0], 14.0, 500, TEXT, DT_LEFT | DT_SINGLELINE | DT_VCENTER);
        ui.text(sub, [group[0] + 16.0, t + 32.0, sw[0] - 12.0, t + 52.0], 12.0, 400, DIM, DT_LEFT | DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS);
        switch(&ui, sw, on, BUSY.load(Relaxed));
        button(&ui, closeb, t!("Готово", "Done", ar: "تم", ja: "完了", pt: "Concluído", zh: "完成", es: "Listo", de: "Fertig", fr: "Terminé", tr: "Tamamlandı", tw: "完成", uk: "Готово", it: "Fine"), 0, hot(ID_CANCEL));
        }
    }

    GdipDeleteGraphics(g);
    BitBlt(hdc, 0, 0, cw, ch, mem, 0, 0, SRCCOPY);
    SelectObject(mem, ob);
    DeleteObject(bmp);
    DeleteDC(mem);
    EndPaint(hwnd, &ps);
}

// ---------- window ----------

pub(crate) unsafe fn footer(ui: &Ui, s: &State, hover: Option<usize>) {
    let hot = |id: usize| hover == Some(id);
    let icons = winrust_common::style::icon_face();
    ui.shape([0.0, DESK_H, WIN_W, WIN_H + 1.0], 0.0, argb(HEAD, 255));
    let link = |id: usize| if hot(id) { TEXT } else { LIT };
    let left = DT_LEFT | DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS;

    ui.text(&format!("WinRust {}", update::current()), [PAD, UP_T, PAD + 130.0, UP_T + LINK_H], 12.0, 400, lerp(DIM, HEAD, 0.15), left);
    if let Some(v) = update::NEWER.lock().unwrap().clone() {
        ui.text(&tf!("Новая версия {} ›", "New version {} ›", ar: "إصدار جديد {} ›", ja: "新しいバージョン {} ›", pt: "Nova versão {} ›", zh: "新版本 {} ›", es: "Nueva versión {} ›", de: "Neue Version {} ›", fr: "Nouvelle version {} ›", tr: "Yeni sürüm {} kapıda ›", tw: "新版本 {} ›", uk: "Нова версія {} ›", it: "Nuova versione {} ›", v), update_box(), 12.0, 600, link(ID_UPDATE), left);
    }
    match s.page {
        0 if s.upd => {}
        0 if rows().any(|i| INSTALLED[i].load(Relaxed)) => {
            ui.text(t!("Удалить WinRust", "Remove WinRust", ar: "إزالة WinRust", ja: "WinRust を削除", pt: "Remover a WinRust", zh: "移除 WinRust", es: "Quitar WinRust", de: "WinRust entfernen", fr: "Désinstaller WinRust", tr: "WinRust'u kaldır", tw: "移除 WinRust", ko: "WinRust 제거", uk: "Видалити WinRust", it: "Rimuovi WinRust"), rollback_box(), 13.0, 400, if hot(ID_ROLLBACK) { TEXT } else { rgb(255, 138, 128) }, left);
            if winrust_common::shortcuts::tool_exe().is_some() {
                ui.text(t!("Горячие клавиши…", "Shortcuts…", ar: "الاختصارات…", ja: "ショートカット…", pt: "Atalhos…", zh: "快捷键设置…", es: "Accesos directos.", tw: "快速鍵…", uk: "Гарячі клавіші…", it: "Scorciatoie…"), shortcuts_box(), 13.0, 600, link(ID_SHORTCUTS), left);
            }
        }
        0 => ui.text(t!("Попробовать 15 минут без установки", "Try for 15 minutes without installing", ar: "التجربة لمدة 15 دقيقة دون تثبيت", ja: "インストールせずに 15 分間試す", pt: "Testar por 15 minutos sem instalar", zh: "免安装试用 15 分钟", es: "Probar 15 minutos sin instalar", de: "15 Minuten ohne Installation testen", fr: "Essayer pendant 15 minutes sans installer", tr: "Yüklemeden 15 dakika dene", tw: "免安裝試用 15 分鐘", ko: "설치 없이 15분 동안 사용해 보기", uk: "Спробувати 15 хвилин без встановлення", it: "Prova per 15 minuti senza installare"), wide_link_box(), 13.0, 600, link(ID_TRY), left),
        3 if show_default_link() => ui.text(t!("Сделать Блокнот WinRust программой по умолчанию…", "Make WinRust Notepad the default app…", ar: "جعل WinRust Notepad التطبيق الافتراضي…", ja: "WinRust メモ帳を既定のアプリにする…", pt: "Definir o Bloco de Notas WinRust como padrão…", zh: "将 WinRust 记事本设为默认应用…", es: "Hacer de WinRust Bloc de notas la app predeterminada…", de: "WinRust Editor als Standard-App festlegen…", fr: "Faire de WinRust Bloc-notes l’app par défaut…", tr: "WinRust Not Defteri'ni varsayılan uygulama yap…", tw: "將 WinRust 記事本設為預設應用程式…", uk: "Зробити Блокнот WinRust програмою за замовчуванням…", it: "Imposta WinRust Blocco note come app predefinita…"), wide_link_box(), 13.0, 600, link(ID_DEFAULT_APPS), left),
        _ => {}
    }

    if s.page == 2 {
        // the bar along the footer's top edge: how many steps are behind, or a sweep when there are none to count
        let (a, b) = match s.steps.iter().position(|&(i, _)| i == s.job) {
            Some(q) if !REMOVING_ALL.get() => (0.0, (q as f32 + 0.5) / s.steps.len() as f32),
            _ => ((-0.3 + 1.3 * clock(1400)).max(0.0), (1.3 * clock(1400)).min(1.0)),
        };
        ui.shape([0.0, DESK_H, WIN_W, DESK_H + 5.0], 0.0, argb(rgb(52, 66, 82), 255));
        ui.shape([WIN_W * a, DESK_H, WIN_W * b, DESK_H + 5.0], 0.0, argb(ACCENT, 255));
        return;
    }
    let lb = lang_box();
    let open = LANG_OPEN.get().is_some();
    ui.round(lb, 4.0, if hot(ID_LANG) || open { rgb(38, 54, 72) } else { HEAD }, if open { LIT } else { rgb(82, 98, 116) });
    ui.text(i18n::lang().name(), [lb[0] + 10.0, lb[1], lb[2] - 26.0, lb[3]], 13.0, 400, TEXT, left);
    ui.text_in(if open { "\u{E70D}" } else { "\u{E70E}" }, [lb[2] - 22.0, lb[1], lb[2] - 8.0, lb[3]], 9.0, 400, DIM, DT_RIGHT | DT_SINGLELINE | DT_VCENTER, icons); // the list opens upwards
    if let Some((id, label)) = secondary() {
        button(ui, back_box(), label, 1, hot(id));
    }
    let (label, kind) = primary();
    button(ui, primary_box(), &label, kind, hot(ID_MAIN));
}
