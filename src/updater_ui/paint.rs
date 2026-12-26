use super::layout::{*, ID_CHECK, ID_UPDATE};
use crate::*;

// ---------- formatting & drawing helpers ----------

fn fmt_age(secs: Option<u64>) -> String {
    let Some(ts) = secs else {
        return t!("Не проверялось", "Never checked", ar: "لم يُتحقق قط", ja: "未確認", pt: "Nunca verificado", zh: "从未检查", es: "Nunca comprobado", de: "Nie geprüft", fr: "Jamais vérifié", tr: "Hiç denetlenmedi", tw: "從未檢查", ko: "확인한 적 없음", uk: "Ще не перевірялося", pl: "Nigdy nie sprawdzano").into();
    };
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(ts, |d| d.as_secs());
    let diff = now.saturating_sub(ts);
    if diff < 60 {
        t!("только что", "just now", ar: "الآن", ja: "たった今", pt: "agora mesmo", zh: "刚刚", es: "justo ahora", de: "gerade eben", fr: "à l’instant", tr: "az önce", tw: "剛剛", ko: "방금", uk: "щойно", pl: "przed chwilą").into()
    } else if diff < 3600 {
        tf!("{} мин назад", "{} min ago", ar: "قبل {} دقيقة", ja: "{} 分前", pt: "há {} min", zh: "{} 分钟前", es: "hace {} min", de: "vor {} Min.", fr: "il y a {} min", tr: "{} dk önce", tw: "{} 分鐘前", ko: "{}분 전", uk: "{} хв тому", pl: "{} min temu", diff / 60)
    } else {
        tf!("{} ч назад", "{} hr ago", ar: "قبل {} ساعة", ja: "{} 時間前", pt: "há {} h", zh: "{} 小时前", es: "hace {} h", de: "vor {} Std.", fr: "il y a {} h", tr: "{} sa önce", tw: "{} 小時前", ko: "{}시간 전", uk: "{} год тому", pl: "{} godz. temu", diff / 3600)
    }
}

pub(super) fn restart_banner(count: usize) -> String {
    if count == 1 {
        t!(
            "1 приложение нужно перезапустить, чтобы применить обновление. Выберите ниже или нажмите «Перезапустить все».",
            "1 running app needs to restart to apply the update. Select it below or click Restart all.", ar: "يحتاج تطبيق واحد قيد التشغيل إلى إعادة التشغيل لتطبيق التحديث. حدّده أدناه أو انقر على إعادة تشغيل الكل.",
            ja: "更新を適用するには、実行中のアプリ 1 件の再起動が必要です。下で選択するか「すべて再起動」を押してください。",
            pt: "1 app em execução precisa reiniciar para aplicar a atualização. Selecione abaixo ou clique em Reiniciar tudo.",
            zh: "有 1 个正在运行的应用需要重启以应用更新。请在下方选择或点击“全部重启”。",
            es: "1 aplicación en ejecución debe reiniciarse para aplicar la actualización. Selecciónala abajo o pulsa Reiniciar todo.",
            de: "1 laufende App muss neu gestartet werden, um das Update anzuwenden. Unten auswählen oder „Alle neu starten“ klicken.",
            fr: "1 application en cours doit redémarrer pour appliquer la mise à jour. Sélectionnez-la ci-dessous ou cliquez sur Tout redémarrer.",
            tr: "Güncellemeyi uygulamak için çalışan 1 uygulamanın yeniden başlatılması gerekiyor. Aşağıdan seçin veya Tümünü yeniden başlat’a tıklayın.",
            tw: "有 1 個正在執行的應用程式需要重新啟動才能套用更新。請在下方勾選，或按一下「全部重新啟動」。",
            ko: "업데이트를 적용하려면 실행 중인 앱 1개를 다시 시작해야 합니다. 아래에서 선택하거나 ‘모두 다시 시작’을 클릭하세요.", uk: "1 запущену програму потрібно перезапустити, щоб застосувати оновлення. Виберіть її нижче або натисніть «Перезапустити всі».", pl: "1 uruchomiona aplikacja wymaga ponownego uruchomienia, aby zastosować aktualizację. Zaznacz ją poniżej lub kliknij Uruchom ponownie wszystkie."
        ).into()
    } else {
        tf!(
            "Нужно перезапустить приложений: {count}, чтобы применить обновление. Выберите ниже или нажмите «Перезапустить все».",
            "{count} running apps need to restart to apply the update. Select which to restart below or click Restart all.", ar: "تحتاج {count} تطبيقات قيد التشغيل إلى إعادة التشغيل لتطبيق التحديث. حدّد ما تريد إعادة تشغيله أدناه أو انقر على إعادة تشغيل الكل.",
            ja: "更新を適用するには、実行中のアプリ {count} 件の再起動が必要です。下で選択するか「すべて再起動」を押してください。",
            pt: "{count} apps em execução precisam reiniciar para aplicar a atualização. Escolha abaixo ou clique em Reiniciar tudo.",
            zh: "有 {count} 个正在运行的应用需要重启以应用更新。请在下方选择或点击“全部重启”。",
            es: "{count} aplicaciones en ejecución deben reiniciarse para aplicar la actualización. Selecciónalas abajo o pulsa Reiniciar todo.",
            de: "{count} laufende Apps müssen neu gestartet werden, um das Update anzuwenden. Unten auswählen oder „Alle neu starten“ klicken.",
            fr: "{count} applications en cours doivent redémarrer pour appliquer la mise à jour. Sélectionnez-les ci-dessous ou cliquez sur Tout redémarrer.",
            tr: "Güncellemeyi uygulamak için çalışan {count} uygulamanın yeniden başlatılması gerekiyor. Aşağıdan seçin veya Tümünü yeniden başlat’a tıklayın.",
            tw: "有 {count} 個正在執行的應用程式需要重新啟動才能套用更新。請在下方勾選，或按一下「全部重新啟動」。",
            ko: "업데이트를 적용하려면 실행 중인 앱 {count}개를 다시 시작해야 합니다. 아래에서 선택하거나 ‘모두 다시 시작’을 클릭하세요.", uk: "Потрібно перезапустити програм: {count}, щоб застосувати оновлення. Виберіть нижче або натисніть «Перезапустити всі».", pl: "Aplikacje wymagające ponownego uruchomienia, aby zastosować aktualizację: {count}. Zaznacz je poniżej lub kliknij Uruchom ponownie wszystkie."
        )
    }
}

unsafe fn round_fill(g: *mut GpGraphics, b: Box4, rad: f32, color: u32) {
    let s = SCALE.get();
    let (x, y, w, h) = (b[0] * s, b[1] * s, (b[2] - b[0]) * s, (b[3] - b[1]) * s);
    let d = (rad * 2.0 * s).min(h).min(w).max(0.01);
    let mut path = null_mut::<GpPath>();
    GdipCreatePath(FillModeAlternate, &mut path);
    GdipAddPathArc(path, x, y, d, d, 180.0, 90.0);
    GdipAddPathArc(path, x + w - d, y, d, d, 270.0, 90.0);
    GdipAddPathArc(path, x + w - d, y + h - d, d, d, 0.0, 90.0);
    GdipAddPathArc(path, x, y + h - d, d, d, 90.0, 90.0);
    GdipClosePathFigure(path);
    let mut br = null_mut::<GpSolidFill>();
    GdipCreateSolidFill(argb(color, 255), &mut br);
    GdipFillPath(g, br as *mut GpBrush, path);
    GdipDeleteBrush(br as *mut GpBrush);
    GdipDeletePath(path);
}

unsafe fn round_box(g: *mut GpGraphics, b: Box4, rad: f32, fill: u32, line: u32) {
    if line != fill {
        round_fill(g, b, rad, line);
        let i = 1.0 / SCALE.get();
        round_fill(g, [b[0] + i, b[1] + i, b[2] - i, b[3] - i], rad - i, fill);
    } else {
        round_fill(g, b, rad, fill);
    }
}

unsafe fn draw_txt(dc: HDC, s: &str, b: Box4, size: f32, wt: i32, color: u32, flags: u32) {
    let f = CreateFontW(-px(size), 0, 0, 0, wt, 0, 0, 0, 1, 0, 0, 5, 0, wide(winrust_common::style::sans_face()).as_ptr());
    let of = SelectObject(dc, f);
    SetTextColor(dc, color);
    SetBkMode(dc, TRANSPARENT as i32);
    let mut r = RECT { left: px(b[0]), top: px(b[1]), right: px(b[2]), bottom: px(b[3]) };
    DrawTextW(dc, wide(s).as_ptr(), -1, &mut r, flags | DT_NOPREFIX);
    SelectObject(dc, of);
    DeleteObject(f);
}

unsafe fn draw_check(g: *mut GpGraphics, dc: HDC, b: Box4, checked: bool) {
    if checked {
        round_box(g, b, 3.0, ACCENT, ACCENT);
        draw_txt(dc, "\u{2713}", b, 11.0, 700, rgb(18, 18, 18), DT_CENTER | DT_SINGLELINE | DT_VCENTER);
    } else {
        round_box(g, b, 3.0, rgb(32, 32, 32), rgb(110, 110, 110));
    }
}

pub(super) unsafe fn paint(hwnd: HWND) {
    let mut ps: PAINTSTRUCT = zeroed();
    let dc = BeginPaint(hwnd, &mut ps);
    let mut rc = RECT::default();
    GetClientRect(hwnd, &mut rc);
    let (cw, ch) = (rc.right, rc.bottom);
    if cw <= 0 || ch <= 0 {
        EndPaint(hwnd, &ps);
        return;
    }
    let mem = CreateCompatibleDC(dc);
    let bmp = CreateCompatibleBitmap(dc, cw, ch);
    let old = SelectObject(mem, bmp);
    let mut g = null_mut::<GpGraphics>();
    GdipCreateFromHDC(mem, &mut g);
    GdipSetSmoothingMode(g, SmoothingModeAntiAlias);

    let snap = ST.with_borrow(|c| c.as_ref().map(|a| a.lock().unwrap().clone())).unwrap_or_default();
    #[cfg(debug_assertions)]
    let is_demo = snap.demo;
    #[cfg(not(debug_assertions))]
    let is_demo = false;
    let State {
        busy, has_error, status, latest, checked, auto_on, notify_on,
        prog_active, prog_label, prog_pct,
        components, row_state, restart_needed, restart_checked, hover, ..
    } = snap;
    let restart_mode = !restart_needed.is_empty();
    let sel_count = restart_needed.iter().filter(|id| restart_checked.contains(*id)).count();

    // Background & top header
    let bg_br = CreateSolidBrush(BG);
    FillRect(mem, &rc, bg_br);
    DeleteObject(bg_br);
    let head = RECT { left: 0, top: 0, right: cw, bottom: px(64.0) };
    let hbr = CreateSolidBrush(rgb(24, 24, 24));
    FillRect(mem, &head, hbr);
    DeleteObject(hbr);
    let abr = CreateSolidBrush(ACCENT);
    FillRect(mem, &RECT { left: 0, top: px(63.0), right: cw, bottom: px(65.0) }, abr);
    DeleteObject(abr);

    let title = if is_demo { "WinRust Updater (Demo)" } else { "WinRust Updater" };
    draw_txt(mem, title, [24.0, 12.0, UW_W - 24.0, 38.0], 19.0, 600, TEXT, DT_LEFT | DT_SINGLELINE | DT_VCENTER);
    let ver_line = tf!("Установлена версия {} · Проверка: {}", "Installed {} · Last check: {}", ar: "المثبّت {} · آخر تحقق: {}", ja: "インストール済み {} · 最終確認: {}", pt: "Instalado {} · Última verificação: {}", zh: "已安装 {} · 上次检查：{}", es: "Instalado {} · Última comprobación: {}", de: "Installiert {} · Letzte Prüfung: {}", fr: "Installé {} · Dernière vérification : {}", tr: "Kurulu {} · Son denetim: {}", tw: "已安裝 {} · 上次檢查：{}", ko: "설치됨 {} · 마지막 확인: {}", uk: "Встановлена версія {} · Перевірка: {}", pl: "Zainstalowano {} · Ostatnie sprawdzenie: {}", update::tracked_version(), fmt_age(checked));
    draw_txt(mem, &ver_line, [24.0, 38.0, UW_W - 24.0, 58.0], 12.0, 400, DIM, DT_LEFT | DT_SINGLELINE | DT_VCENTER);

    // Status banner (2-line wrapped): red on error, amber when apps need restart, green on update available
    let (sc_border, status_fg) = if has_error {
        (BAD, BAD)
    } else if restart_mode {
        (WARN_AMBER, WARN_AMBER)
    } else if latest.is_some() {
        (ACCENT, GOOD)
    } else {
        (BORDER, TEXT)
    };
    let sb = status_box();
    round_box(g, sb, 6.0, PANEL, sc_border);
    draw_txt(mem, &status, [sb[0] + 12.0, sb[1] + 5.0, sb[2] - 12.0, sb[3] - 5.0], 11.8, 400, status_fg, DT_LEFT | DT_WORDBREAK | DT_END_ELLIPSIS);

    // Auto-update toggle row
    let auto_bg = if hover == Some(ID_AUTO) { lerp(PANEL, TEXT, 0.04) } else { PANEL };
    let ab = row_auto();
    round_box(g, ab, 6.0, auto_bg, BORDER);
    draw_txt(mem, t!("Автопроверка обновлений", "Automatic background checks", ar: "عمليات تحقق تلقائية في الخلفية", ja: "バックグラウンド自動確認", pt: "Verificação automática", zh: "后台自动检查", es: "Comprobación automática en segundo plano", de: "Automatische Hintergrundprüfung", fr: "Vérifications automatiques en arrière-plan", tr: "Arka planda otomatik denetim", tw: "背景自動檢查", ko: "백그라운드 자동 확인", uk: "Автоматична перевірка оновлень", pl: "Automatyczne sprawdzanie w tle"), [36.0, ab[1] + 4.0, UW_W - 92.0, ab[1] + 24.0], 13.0, 600, TEXT, DT_LEFT | DT_SINGLELINE | DT_VCENTER);
    draw_txt(mem, t!("При запуске и каждый час, когда есть интернет (без значка в трее)", "At boot and hourly when online (no tray icon)", ar: "عند الإقلاع وكل ساعة عند الاتصال (دون أيقونة في علبة النظام)", ja: "起動時とオンライン時に 1 時間ごと (トレイなし)", pt: "Ao iniciar e a cada hora quando online (sem ícone na bandeja)", zh: "启动时及联网后每小时检查（无托盘图标）", es: "Al iniciar y cada hora con conexión (sin icono en la bandeja)", de: "Beim Start und stündlich bei Verbindung (kein Tray-Symbol)", fr: "Au démarrage et toutes les heures en ligne (sans icône)", tr: "Açılışta ve çevrimiçiyken saatlik (tepsi simgesi yok)", tw: "開機時及連線後每小時檢查（無系統匣圖示）", ko: "부팅 시 및 온라인 상태일 때 매시간 (트레이 아이콘 없음)", uk: "Під час запуску та щогодини, коли є інтернет (без значка в треї)", pl: "Przy starcie i co godzinę online (bez ikony w zasobniku)"), [36.0, ab[1] + 22.0, UW_W - 92.0, ab[1] + 41.0], 11.5, 400, DIM, DT_LEFT | DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS);
    let tr = [UW_W - 76.0, ab[1] + 13.0, UW_W - 36.0, ab[1] + 31.0];
    round_box(g, tr, 9.0, if auto_on { ACCENT } else { rgb(70, 70, 70) }, if auto_on { ACCENT } else { BORDER });
    let kx = if auto_on { tr[2] - 11.0 } else { tr[0] + 11.0 };
    round_fill(g, [kx - 6.0, tr[1] + 3.0, kx + 6.0, tr[1] + 15.0], 6.0, TEXT);

    // Notify-only toggle row (parity with WinRust Settings)
    let notify_bg = if hover == Some(ID_NOTIFY) { lerp(PANEL, TEXT, 0.04) } else { PANEL };
    let nb = row_notify();
    round_box(g, nb, 6.0, notify_bg, BORDER);
    draw_txt(mem, t!("Только уведомлять (спрашивать перед установкой)", "Notify only (ask before installing)", ar: "الإعلام فقط (السؤال قبل التثبيت)", ja: "通知のみ (インストール前に確認)", pt: "Apenas notificar (perguntar antes de instalar)", zh: "仅通知（安装前询问）", es: "Solo notificar (preguntar antes de instalar)", de: "Nur benachrichtigen (vor Installation fragen)", fr: "Notifier seulement (demander avant d’installer)", tr: "Yalnızca bildir (yüklemeden önce sor)", tw: "僅通知（安裝前詢問）", ko: "알림만 표시 (설치 전 확인)", uk: "Лише сповіщати (питати перед встановленням)", pl: "Tylko powiadamiaj (pytaj przed instalacją)"), [36.0, nb[1] + 4.0, UW_W - 92.0, nb[1] + 24.0], 13.0, 600, TEXT, DT_LEFT | DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS);
    draw_txt(mem, t!("Показывать уведомление вместо тихой автоустановки", "Show an update notification instead of installing silently", ar: "إظهار إشعار بالتحديث بدلًا من التثبيت الصامت", ja: "自動インストールせず通知を表示します", pt: "Mostrar notificação em vez de instalar silenciosamente", zh: "显示更新通知而不是静默自动安装", es: "Mostrar una notificación en lugar de instalar en silencio", de: "Benachrichtigung anzeigen statt still zu installieren", fr: "Afficher une notification au lieu d’installer silencieusement", tr: "Sessizce yüklemek yerine güncelleme bildirimi göster", tw: "顯示更新通知而非靜默自動安裝", ko: "자동 설치 대신 업데이트 알림 표시", uk: "Показувати сповіщення замість тихого автовстановлення", pl: "Pokazuj powiadomienie o aktualizacji zamiast instalować po cichu"), [36.0, nb[1] + 22.0, UW_W - 92.0, nb[1] + 41.0], 11.5, 400, DIM, DT_LEFT | DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS);
    let ntr = [UW_W - 76.0, nb[1] + 13.0, UW_W - 36.0, nb[1] + 31.0];
    round_box(g, ntr, 9.0, if notify_on { ACCENT } else { rgb(70, 70, 70) }, if notify_on { ACCENT } else { BORDER });
    let nkx = if notify_on { ntr[2] - 11.0 } else { ntr[0] + 11.0 };
    round_fill(g, [nkx - 6.0, ntr[1] + 3.0, nkx + 6.0, ntr[1] + 15.0], 6.0, TEXT);

    // Single clean progress bar matching WinRust Setup (label left, lime percentage right, 1 bar below)
    if prog_active {
        draw_txt(mem, &prog_label, [24.0, 226.0, UW_W - 84.0, 246.0], 12.0, 400, TEXT, DT_LEFT | DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS);
        draw_txt(mem, &format!("{prog_pct}%"), [UW_W - 80.0, 226.0, UW_W - 24.0, 246.0], 12.0, 600, ACCENT, DT_RIGHT | DT_SINGLELINE | DT_VCENTER);
        let bar_l = 24.0;
        let bar_r = UW_W - 24.0;
        let bar_t = 250.0;
        let bar_b = 257.0;
        round_fill(g, [bar_l, bar_t, bar_r, bar_b], 3.0, rgb(56, 56, 56));
        if prog_pct > 0 {
            let fill_r = (bar_l + (bar_r - bar_l) * (prog_pct.min(100) as f32 / 100.0)).max(bar_l + 6.0);
            round_fill(g, [bar_l, bar_t, fill_r.min(bar_r), bar_b], 3.0, ACCENT);
        }
    } else {
        let sec_title = if restart_mode {
            t!("Компоненты — отметьте, какие перезапустить", "Installed components — select apps to restart", ar: "المكونات المثبّتة — حدّد التطبيقات لإعادة تشغيلها", ja: "コンポーネント — 再起動するアプリを選択", pt: "Componentes — escolha quais reiniciar", zh: "已安装组件 — 选择要重启的应用", es: "Componentes instalados — elige cuáles reiniciar", de: "Installierte Komponenten — Apps zum Neustart wählen", fr: "Composants installés — choisissez les applications à redémarrer", tr: "Kurulu bileşenler — yeniden başlatılacakları seçin", tw: "已安裝元件 — 選擇要重新啟動的應用程式", ko: "설치된 구성 요소 — 다시 시작할 앱 선택", uk: "Компоненти — виберіть, які перезапустити", pl: "Zainstalowane składniki — wybierz aplikacje do ponownego uruchomienia")
        } else {
            t!("Установленные компоненты", "Installed components", ar: "المكونات المثبّتة", ja: "インストール済みコンポーネント", pt: "Componentes instalados", zh: "已安装组件", es: "Componentes instalados", de: "Installierte Komponenten", fr: "Composants installés", tr: "Kurulu bileşenler", tw: "已安裝元件", ko: "설치된 구성 요소", uk: "Встановлені компоненти", pl: "Zainstalowane składniki")
        };
        draw_txt(mem, sec_title, [24.0, 224.0, UW_W - 24.0, 246.0], 12.5, 600, if restart_mode { WARN_AMBER } else { DIM }, DT_LEFT | DT_SINGLELINE | DT_VCENTER);
    }

    // Component list (clean rows — no per-row % spam or mini bars)
    let lb = list_box(prog_active);
    round_box(g, lb, 6.0, PANEL, BORDER);
    if components.is_empty() {
        draw_txt(mem, t!("Компоненты WinRust не найдены", "No WinRust components installed", ar: "لا توجد مكونات WinRust مثبّتة", ja: "WinRust コンポーネントが見つかりません", pt: "Nenhum componente instalado", zh: "未找到已安装的 WinRust 组件", es: "No hay componentes de WinRust instalados", de: "Keine WinRust-Komponenten installiert", fr: "Aucun composant WinRust installé", tr: "Kurulu WinRust bileşeni yok", tw: "找不到已安裝的 WinRust 元件", ko: "설치된 WinRust 구성 요소가 없습니다", uk: "Компоненти WinRust не знайдено", pl: "Brak zainstalowanych składników WinRust"), [36.0, lb[1] + 10.0, UW_W - 36.0, lb[1] + 38.0], 13.0, 400, DIM, DT_LEFT | DT_SINGLELINE | DT_VCENTER);
    } else {
        let rh = row_h();
        let max_rows = max_visible_rows(prog_active);
        for (i, (id, label)) in components.iter().take(max_rows).enumerate() {
            let rr = row_rect(i, prog_active);
            let y0 = rr[1];
            let needs_r = restart_needed.contains(id);
            let rs = row_state.get(id).copied();
            if needs_r && hover == Some(ID_ROW_BASE + i) {
                round_fill(g, rr, 4.0, lerp(PANEL, TEXT, 0.05));
            }
            if i > 0 {
                let sbr = CreateSolidBrush(rgb(52, 52, 52));
                FillRect(mem, &RECT { left: px(36.0), top: px(y0), right: px(UW_W - 36.0), bottom: px(y0) + 1 }, sbr);
                DeleteObject(sbr);
            }
            let label_x = if needs_r {
                draw_check(g, mem, [36.0, y0 + 4.5, 50.0, y0 + 18.5], restart_checked.contains(id));
                58.0
            } else if rs == Some(RowBadge::Updating) {
                draw_txt(mem, "\u{25B8}", [35.0, y0, 50.0, y0 + rh], 12.5, 600, ACCENT, DT_LEFT | DT_SINGLELINE | DT_VCENTER);
                54.0
            } else {
                38.0
            };
            draw_txt(mem, label, [label_x, y0, UW_W - 180.0, y0 + rh], 12.0, 400, TEXT, DT_LEFT | DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS);
            let (badge, badge_color) = match rs {
                Some(RowBadge::Updating) => (t!("Обновление…", "Updating…", ar: "جارٍ التحديث…", ja: "更新中…", pt: "Atualizando…", zh: "正在更新…", es: "Actualizando…", de: "Wird aktualisiert…", fr: "Mise à jour…", tr: "Güncelleniyor…", tw: "正在更新…", ko: "업데이트 중…", uk: "Оновлення…", pl: "Aktualizowanie…"), DIM),
                Some(RowBadge::Waiting) => (t!("Ожидание", "Waiting", ar: "في الانتظار", ja: "待機中", pt: "Aguardando", zh: "等待中", es: "En espera", de: "Wartend", fr: "En attente", tr: "Bekliyor", tw: "等待中", ko: "대기 중", uk: "Очікування", pl: "Oczekiwanie"), DIM),
                Some(RowBadge::Updated) => (t!("Обновлено", "Updated", ar: "حُدّث", ja: "更新済み", pt: "Atualizado", zh: "已更新", es: "Actualizado", de: "Aktualisiert", fr: "Mis à jour", tr: "Güncellendi", tw: "已更新", ko: "업데이트됨", uk: "Оновлено", pl: "Zaktualizowano"), GOOD),
                Some(RowBadge::Restarted) => (t!("Перезапущено", "Restarted", ar: "أُعيد تشغيله", ja: "再起動済み", pt: "Reiniciado", zh: "已重启", es: "Reiniciado", de: "Neu gestartet", fr: "Redémarré", tr: "Yeniden başlatıldı", tw: "已重新啟動", ko: "다시 시작됨", uk: "Перезапущено", pl: "Uruchomiono ponownie"), GOOD),
                Some(RowBadge::Failed) => (t!("Ошибка", "Failed", ar: "فشل", ja: "失敗", pt: "Falhou", zh: "失败", es: "Error", de: "Fehlgeschlagen", fr: "Échec", tr: "Başarısız", tw: "失敗", ko: "실패", uk: "Помилка", pl: "Niepowodzenie"), BAD),
                None if needs_r => (t!("Нужен перезапуск", "Restart needed", ar: "يلزم إعادة التشغيل", ja: "再起動が必要", pt: "Reinício necessário", zh: "需要重启", es: "Reinicio necesario", de: "Neustart erforderlich", fr: "Redémarrage requis", tr: "Yeniden başlatma gerekli", tw: "需要重新啟動", ko: "다시 시작 필요", uk: "Потрібен перезапуск", pl: "Wymaga ponownego uruchomienia"), WARN_AMBER),
                None if latest.is_some() => (t!("Есть обновление", "Update available", ar: "يتوفر تحديث", ja: "更新あり", pt: "Atualização", zh: "有更新", es: "Actualización", de: "Update verfügbar", fr: "Mise à jour", tr: "Güncelleme var", tw: "有可用更新", ko: "업데이트 가능", uk: "Є оновлення", pl: "Dostępna aktualizacja"), GOOD),
                None => (t!("Установлено", "Installed", ar: "المثبتة", ja: "インストール済み", pt: "Instalado", zh: "已安装", es: "Instalado", de: "Installiert", fr: "Installé", tr: "Yüklü", tw: "已安裝", ko: "설치됨", uk: "Встановлено", pl: "Zainstalowano"), DIM),
            };
            draw_txt(mem, badge, [UW_W - 180.0, y0, UW_W - 38.0, y0 + rh], 11.5, 400, badge_color, DT_RIGHT | DT_SINGLELINE | DT_VCENTER);
        }
    }

    // Bottom buttons
    let cb = btn_check(restart_mode);
    let check_bg = if busy { rgb(48, 48, 48) } else if hover == Some(ID_CHECK) { lerp(PANEL, TEXT, 0.08) } else { PANEL };
    round_box(g, cb, 6.0, check_bg, BORDER);
    draw_txt(mem, if busy { t!("Проверка…", "Working…", ar: "جارٍ العمل…", ja: "処理中…", pt: "Aguarde…", zh: "处理中…", es: "Procesando…", de: "Bitte warten…", fr: "En cours…", tr: "İşleniyor…", tw: "處理中…", ko: "처리 중…", uk: "Перевірка…", pl: "W toku…") } else { t!("Проверить", "Check", ar: "تحقق", ja: "確認", pt: "Verificar", zh: "检查更新", es: "Comprobar", de: "Prüfen", fr: "Vérifier", tr: "Denetle", tw: "檢查更新", ko: "확인", uk: "Перевірити", pl: "Sprawdź") }, cb, 12.5, 600, if busy { DIM } else { TEXT }, DT_CENTER | DT_SINGLELINE | DT_VCENTER);

    if restart_mode {
        let can_sel = !busy && sel_count > 0;
        let sb_rect = btn_restart_sel();
        let sel_bg = if !can_sel { rgb(48, 48, 48) } else if hover == Some(ID_RESTART_SEL) { lerp(PANEL, TEXT, 0.08) } else { PANEL };
        round_box(g, sb_rect, 6.0, sel_bg, if can_sel { WARN_AMBER } else { BORDER });
        let sel_txt = tf!("Перезапустить ({sel_count})", "Restart selected ({sel_count})", ar: "إعادة تشغيل المحددة ({sel_count})", ja: "選択を再起動 ({sel_count})", pt: "Reiniciar ({sel_count})", zh: "重启所选 ({sel_count})", es: "Reiniciar ({sel_count})", de: "Auswahl ({sel_count})", fr: "Redémarrer ({sel_count})", tr: "Seçileni ({sel_count})", tw: "重新啟動所選 ({sel_count})", ko: "선택 다시 시작 ({sel_count})", uk: "Перезапустити ({sel_count})", pl: "Uruchom ponownie wybrane ({sel_count})");
        draw_txt(mem, &sel_txt, sb_rect, 12.0, 600, if can_sel { WARN_AMBER } else { DIM }, DT_CENTER | DT_SINGLELINE | DT_VCENTER);

        let can_all = !busy;
        let ab_rect = btn_restart_all();
        let all_bg = if !can_all { rgb(48, 48, 48) } else if hover == Some(ID_RESTART_ALL) { lerp(ACCENT, TEXT, 0.14) } else { ACCENT };
        round_box(g, ab_rect, 6.0, all_bg, if can_all { all_bg } else { BORDER });
        draw_txt(mem, t!("Перезапустить все", "Restart all", ar: "إعادة تشغيل الكل", ja: "すべて再起動", pt: "Reiniciar tudo", zh: "全部重启", es: "Reiniciar todo", de: "Alle neu starten", fr: "Tout redémarrer", tr: "Tümünü başlat", tw: "全部重新啟動", ko: "모두 다시 시작", uk: "Перезапустити всі", pl: "Uruchom ponownie wszystkie"), ab_rect, 12.0, 600, if can_all { rgb(20, 20, 20) } else { DIM }, DT_CENTER | DT_SINGLELINE | DT_VCENTER);
    } else {
        let can_upd = !busy && latest.is_some();
        let upd_bg = if !can_upd { rgb(48, 48, 48) } else if hover == Some(ID_UPDATE) { lerp(ACCENT, TEXT, 0.14) } else { ACCENT };
        round_box(g, btn_update(), 6.0, upd_bg, if can_upd { upd_bg } else { BORDER });
        draw_txt(mem, t!("Обновить", "Update now", ar: "التحديث الآن", ja: "今すぐ更新", pt: "Atualizar", zh: "立即更新", es: "Actualizar", de: "Aktualisieren", fr: "Mettre à jour", tr: "Şimdi güncelle", tw: "立即更新", ko: "지금 업데이트", uk: "Оновити", pl: "Zaktualizuj teraz"), btn_update(), 13.0, 600, if can_upd { rgb(20, 20, 20) } else { DIM }, DT_CENTER | DT_SINGLELINE | DT_VCENTER);
    }

    GdipDeleteGraphics(g);
    BitBlt(dc, 0, 0, cw, ch, mem, 0, 0, SRCCOPY);
    SelectObject(mem, old);
    DeleteObject(bmp);
    DeleteDC(mem);
    EndPaint(hwnd, &ps);
}
