//! Bar settings: screenshot hotkeys, capture config, and rows.

use super::*;

mod names;
pub(super) use names::save_prefix;

pub(super) fn snip_toggle_label(snip: i18n::shortcuts::Shortcut, shot: i18n::shortcuts::Shortcut) -> String {
    match (snip.is_none(), shot.is_none()) {
        (true, true) => t!("Перехватывать снимки экрана", "Intercept screenshots", ar: "اعتراض لقطات الشاشة", ja: "スクリーンショットを横取り", pt: "Interceptar capturas de tela", zh: "接管截图", es: "Interceptar capturas de pantalla", tw: "接管截圖", uk: "Перехоплювати знімки екрана", fr: "Intercepter les captures d’écran", de: "Bildschirmfotos abfangen", tr: "Ekran görüntülerini yakala", it: "Intercetta gli screenshot").into(),
        (true, false) => tf!("Перехватывать {}", "Intercept {}", ar: "اعتراض {}", ja: "{} を横取り", pt: "Interceptar {}", zh: "接管 {}", es: "Interceptar {}", tw: "接管 {}", uk: "Перехоплювати {}", fr: "Intercepter {}", de: "{} abfangen", tr: "{} yakala", it: "Intercetta {}", shot.format()),
        (false, true) => tf!("Перехватывать {}", "Intercept {}", ar: "اعتراض {}", ja: "{} を横取り", pt: "Interceptar {}", zh: "接管 {}", es: "Interceptar {}", tw: "接管 {}", uk: "Перехоплювати {}", fr: "Intercepter {}", de: "{} abfangen", tr: "{} yakala", it: "Intercetta {}", snip.format()),
        (false, false) => tf!("Перехватывать {} / {}", "Intercept {} / {}", ar: "اعتراض {} / {}", ja: "{} / {} を横取り", pt: "Interceptar {} / {}", zh: "接管 {} / {}", es: "Interceptar {} / {}", tw: "接管 {} / {}", uk: "Перехоплювати {} / {}", fr: "Intercepter {} / {}", de: "{} / {} abfangen", tr: "{} / {} yakala", it: "Intercetta {} / {}", snip.format(), shot.format()),
    }
}


/// The settings window while it waits for a new screenshot hotkey (0: it does not).
static RECORD_SLOT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
static RECORD: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

thread_local! {
    /// Conflict message from the last rejected screenshot shortcut recording.
    static SHOT_CONFLICT: RefCell<Option<String>> = const { RefCell::new(None) };
}

/// Rejects a screenshot shortcut assignment if it collides with another active shortcut.
pub(super) fn check_screenshot_shortcut(action: i18n::shortcuts::Action, s: i18n::shortcuts::Shortcut, table: &i18n::shortcuts::Table, only_installed: bool) -> Result<(), i18n::shortcuts::Action> {
    match i18n::shortcuts::conflict_for(action, s, table, only_installed) {
        Some(other) => Err(other),
        None => Ok(()),
    }
}

/// Formats the localized conflict message shown when a recorded screenshot shortcut is rejected.
pub(super) fn shot_conflict_msg(other: i18n::shortcuts::Action) -> String {
    tf!(
        "Конфликт: уже занято действием «{}» ({})",
        "Conflict: already used by \"{}\" ({})", ar: "تعارض: مستخدم بالفعل بواسطة \"{}\" ({})",
        ja: "競合: 「{}」({}) で使用中",
        pt: "Conflito: já usado por \"{}\" ({})",
        zh: "冲突：已被「{}」({}) 占用", es: "Conflicto: ya en uso por «{}» ({})",
        tw: "衝突：已被「{}」({}) 使用", uk: "Конфлікт: уже зайнято дією «{}» ({})", fr: "Conflit : déjà utilisé par « {} » ({})", de: "Konflikt: bereits von „{}“ verwendet ({})", tr: "Çakışma: \"{}\" tarafından zaten kullanılıyor ({})", it: "Conflitto: già usata da \"{}\" ({})",
        other.label(),
        other.tool().name()
    )
}

/// The keyboard hook's key press, while the settings wait for a new hotkey: true = taken. Esc keeps the old one.
pub(crate) unsafe fn record_key(vk: u32) -> bool {
    let h = RECORD.load(Relaxed) as HWND;
    // modifiers come with the key that follows them
    if h.is_null() || matches!(vk, 0x10..=0x12 | 0x5B | 0x5C | 0xA0..=0xA5 | 0xE8) {
        return false;
    }
    if GetForegroundWindow() != h {
        RECORD.store(0, Relaxed); // the window was left or closed: every key is the user's again
        return false;
    }
    let held = |k: u16| GetAsyncKeyState(k as i32) < 0;
    let set = [(VK_CONTROL, shotcfg::CTRL), (VK_SHIFT, shotcfg::SHIFT), (VK_MENU, shotcfg::ALT), (VK_LWIN, shotcfg::WIN), (VK_RWIN, shotcfg::WIN)]
        .into_iter().filter(|&(k, _)| held(k)).fold(vk, |s, (_, bit)| s | bit);
    if !matches!(vk as u16, VK_ESCAPE | VK_BACK | VK_DELETE) && !shotcfg::hotkey_allowed(set) { return true; }
    RECORD.store(0, Relaxed);
    PostMessageW(h, WM_APP + 86, set as usize, 0);
    true
}

const SHOT_KEYS: [i18n::shortcuts::Action; 5] = {
    use i18n::shortcuts::Action::*;
    [BarScreenshot, BarSnip, BarPinClipboard, BarPinsVisible, BarPinsPass]
};

pub(super) unsafe fn commit_key(h: HWND, set: u32) {
    use i18n::shortcuts as sc;
    let action = SHOT_KEYS[RECORD_SLOT.load(Relaxed)];
    let key = match (set & 255) as u16 {
        VK_ESCAPE => { InvalidateRect(h, null(), 0); return; }
        VK_DELETE | VK_BACK => sc::NONE,
        _ => shotcfg::to_shortcut(set),
    };
    let result = check_screenshot_shortcut(action, key, &sc::snapshot(), true)
        .map_err(shot_conflict_msg).and_then(|_| sc::set(action, key));
    if result.is_ok() && action == sc::Action::BarScreenshot { crate::set_opt(Opt::ShotKey, 0); }
    SHOT_CONFLICT.with(|c| *c.borrow_mut() = result.err());
    InvalidateRect(h, null(), 0);
}

fn key_row(index: usize) -> Row {
    let action = SHOT_KEYS[index];
    let key = if RECORD_SLOT.load(Relaxed) == index && RECORD.load(Relaxed) != 0 {
        t!("Нажмите клавиши… (Esc: отмена)", "Press the keys… (Esc cancels)", ar: "اضغط المفاتيح… (Esc يلغي)", ja: "キーを押してください… (Esc で中止)", pt: "Pressione as teclas… (Esc cancela)", zh: "请按键…（Esc 取消）", cs: "Stiskněte klávesy… (Esc zruší)", es: "Pulsa las teclas… (Esc para cancelar)", de: "Tasten drücken… (Esc zum Abbrechen)", fr: "Appuyez sur les touches… (Échap pour annuler)", tr: "Tuşlara basın… (Esc ile iptal)", tw: "請按下按鍵…（按 Esc 取消）", ko: "키를 누르세요… (Esc로 취소)", uk: "Натисніть клавіші… (Esc: скасувати)", it: "Premi i tasti… (Esc annulla)").to_string()
    } else {
        SHOT_CONFLICT.with_borrow(|m| m.clone()).filter(|_| RECORD_SLOT.load(Relaxed) == index)
            .unwrap_or_else(|| i18n::shortcuts::get(action).display())
    };
    Row::new(action.label(), Kind::Action, move |_| {
        SHOT_CONFLICT.with(|c| *c.borrow_mut() = None);
        RECORD_SLOT.store(index, Relaxed);
        RECORD.store(WIN.get() as usize, Relaxed);
    }).hint(key)
}

const SHOT_TEMPLATE: &str = "\
# WinRust screenshots. Save the file and the next screenshot uses it.
# folder = D:\\Screenshots
# name: %Y %m %d %H %M %S, %window (the program in front), %%
name = Screenshot %Y-%m-%d %H-%M-%S
#
# Upload (switched on in Bar settings > Screenshots). Nothing is sent while there is no url.
# method = POST            (GET, POST, PUT, PATCH)
# body = multipart         (multipart, form, json, xml, binary)
# file_field = file        (multipart: the field the picture goes in)
# field.NAME = value       (multipart and form fields; in form, %base64 is the picture)
# header.NAME = value
# template = {\"image\":\"%base64\",\"name\":\"%name\"}     (the json / xml body)
# link = attachments.0.url (where the address is in a JSON answer; empty: the whole answer is the address)
#
# catbox.moe:
# url = https://catbox.moe/user/api.php
# file_field = fileToUpload
# field.reqtype = fileupload
# field.userhash = your hash
#
# Discord webhook (keep ?wait=true, or Discord answers nothing):
# url = https://discord.com/api/webhooks/ID/TOKEN?wait=true
# link = attachments.0.url
";

/// The text to change and write back. None when the file exists but cannot be read exactly: writing would lose the user's settings.
fn shot_text() -> Option<String> {
    match std::fs::read(shot::cfg_file()) {
        Ok(b) => shotcfg::exact(&b),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Some(SHOT_TEMPLATE.replace('\n', "\r\n")),
        Err(_) => None,
    }
}

/// Opens the tray hide list (one exe name or icon GUID per line) in Notepad, writing a template on first use.
pub(super) unsafe fn edit_hide_file() {
    let file = appdata_file("topbar-hide-tray-icons.txt");
    if !file.is_file() {
        let _ = std::fs::write(&file, "# Tray icons to hide, one per line: an exe name (steam.exe) or a GUID as 32 hex digits.\n# Restart the bar to apply.\n");
    }
    let notepad = std::path::PathBuf::from(std::env::var_os("SystemRoot").unwrap_or_default()).join(r"System32\notepad.exe");
    i18n::launch::executable_args(&notepad, &[&file.to_string_lossy()]);
}

/// Opens topbar-shot.txt in Notepad, in the user's own session (the bar runs elevated).
unsafe fn edit_shot_file() {
    let file = shot::cfg_file();
    if !file.is_file() {
        if let Some(text) = shot_text() { let _ = std::fs::write(&file, text); }
    }
    let notepad = std::path::PathBuf::from(std::env::var_os("SystemRoot").unwrap_or_default()).join(r"System32\notepad.exe");
    i18n::launch::executable_args(&notepad, &[&file.to_string_lossy()]);
}

unsafe fn pick_folder(owner: HWND) -> Option<String> {
    use windows::Win32::{System::Com::*, UI::Shell::*};
    let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
    let d: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;
    d.SetOptions(d.GetOptions().ok()? | FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM).ok()?;
    d.Show(Some(windows::Win32::Foundation::HWND(owner as _))).ok()?;
    let path = d.GetResult().ok()?.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
    let out = path.to_string().ok();
    CoTaskMemFree(Some(path.0 as _));
    out
}

/// The "Screenshots" section.
pub(super) unsafe fn shot_rows() -> Vec<Row> {
    let c = shot::cfg();
    let on = |o: Opt| crate::opt(o) == 0;
    let mut v = vec![
        head(t!("Горячая клавиша", "Hotkey", ar: "مفتاح الاختصار", ja: "ホットキー", pt: "Atalho", zh: "快捷键", es: "Atajo", tw: "快速鍵", uk: "Гаряча клавіша", fr: "Raccourci", de: "Tastenkürzel", tr: "Kısayol", it: "Scorciatoia")),
        toggle(snip_toggle_label(i18n::shortcuts::get(i18n::shortcuts::Action::BarSnip), i18n::shortcuts::get(i18n::shortcuts::Action::BarScreenshot)), on(Opt::NoSnip), || flip(Opt::NoSnip)),
        key_row(0), key_row(1), key_row(2), key_row(3), key_row(4),
        Row::new(t!("Backspace очищает, Esc отменяет.", "Backspace clears, Esc cancels. Alt+PrtSc captures the active window.", ar: "Backspace يمسح، Esc يلغي. Alt+PrtSc يلتقط النافذة النشطة.", ja: "Backspace でクリア、Esc でキャンセル。Alt+PrtSc でアクティブなウィンドウを撮影。", pt: "Backspace limpa e Esc cancela. Alt+PrtSc captura a janela ativa.", zh: "点击录键，支持 F1、F3。退格或 Delete 清空，Esc 取消。Alt+PrtSc 截当前窗口。", cs: "Backspace vymaže, Esc zruší. Alt+PrtSc zachytí aktivní okno.", es: "Retroceso borra, Esc cancela. Alt+PrtSc captura la ventana activa.", de: "Rücktaste löscht, Esc bricht ab. Alt+PrtSc erfasst das aktive Fenster.", fr: "Retour arrière efface, Échap annule. Alt+PrtSc capture la fenêtre active.", tr: "Backspace temizler, Esc iptal eder. Alt+PrtSc etkin pencereyi yakalar.", tw: "按 Backspace 清除，Esc 取消。Alt+PrtSc 擷取使用中的視窗。", ko: "Backspace로 지우고 Esc로 취소합니다. Alt+PrtSc로 활성 창을 캡처합니다.", it: "Backspace cancella, Esc annulla. Alt+Stamp acquisisce la finestra attiva."), Kind::Note, |_| {}),
        Row::new(t!("Закрепить из буфера", "Pin clipboard now", ar: "تثبيت الحافظة الآن", ja: "クリップボードの内容を今すぐピン留め", pt: "Fixar conteúdo da área de transferência agora", zh: "立即贴出剪贴板图片或文字", cs: "Připnout obsah schránky hned", es: "Fijar ahora el contenido del portapapeles", de: "Inhalt der Zwischenablage jetzt anheften", fr: "Épingler le contenu du presse-papiers", tr: "Pano içeriğini şimdi sabitle", tw: "立即釘選剪貼簿內容", ko: "클립보드 내용 바로 고정", it: "Fissa ora gli Appunti"), Kind::Action, |_| clip::pin::global(6)),
        Row::new(t!("Показать или скрыть снимки", "Show or hide pins", ar: "إظهار العناصر المثبّتة أو إخفاؤها", ja: "ピン留めを表示／非表示", pt: "Mostrar ou ocultar imagens fixadas", zh: "隐藏或显示全部贴图", cs: "Zobrazit nebo skrýt připnuté obrázky", es: "Mostrar u ocultar imágenes fijadas", de: "Angeheftete Bilder ein- oder ausblenden", fr: "Afficher ou masquer les images épinglées", tr: "Sabitlenmiş görüntüleri göster veya gizle", tw: "顯示或隱藏貼圖", ko: "고정 이미지 표시 또는 숨기기", it: "Mostra o nascondi le immagini fissate"), Kind::Action, |_| clip::pin::global(7)),
        Row::new(t!("Снять прозрачность мыши", "Restore mouse input on all pins", ar: "استعادة إدخال الماوس على كل العناصر المثبّتة", ja: "すべてのピン留めでマウス操作を元に戻す", pt: "Reativar o mouse em todas as imagens fixadas", zh: "恢复全部贴图的鼠标操作", cs: "Obnovit ovládání myší u všech připnutých obrázků", es: "Restaurar el uso del ratón en todas las imágenes fijadas", de: "Maussteuerung für alle angehefteten Bilder wieder aktivieren", fr: "Réactiver la souris sur toutes les images épinglées", tr: "Tüm sabitlenmiş görüntülerde fare girişini geri yükle", tw: "還原所有貼圖的滑鼠操作", ko: "모든 고정 이미지의 마우스 입력 복원", it: "Ripristina l'input del mouse su tutte le immagini fissate"), Kind::Action, |_| clip::pin::global(9)),
        toggle(t!("Лупа", "Pixel magnifier", ar: "مكبّر البكسل", ja: "ピクセル拡大鏡", pt: "Lupa de pixels", zh: "像素放大镜", cs: "Lupa pixelů", es: "Lupa de píxeles", de: "Pixellupe", fr: "Loupe de pixels", tr: "Piksel büyüteci", tw: "像素放大鏡", ko: "픽셀 돋보기", it: "Lente dei pixel"), !on(Opt::ShotLens), || flip(Opt::ShotLens)),
        choice(t!("Цвет по C", "Color copied by C", ar: "اللون المنسوخ بواسطة C", ja: "C でコピーする色の形式", pt: "Formato de cor copiado com C", zh: "按 C 复制色值", cs: "Formát barvy kopírované klávesou C", es: "Formato de color al pulsar C", de: "Farbformat beim Kopieren mit C", fr: "Format de couleur copié avec C", tr: "C ile kopyalanan renk biçimi", tw: "按 C 複製的色彩格式", ko: "C로 복사할 색상 형식", it: "Colore copiato con C"), &[(0, "HEX (#FFFFFF)".into()), (1, "RGB(255, 255, 255)".into())], crate::opt(Opt::ColorRgb), |v| crate::set_opt(Opt::ColorRgb, v)),
        Row::new(t!("Стрелки двигают область", "Arrows move, Shift or Ctrl adjusts edges", ar: "الأسهم تحرّك، Shift أو Ctrl يضبط الحواف", ja: "方向キーで移動し、Shift または Ctrl を押しながら方向キーで端を調整", pt: "As setas movem a seleção. Use Shift ou Ctrl para ajustar as bordas.", zh: "方向键逐像素移动选区，按住 Shift 调右边或下边，按住 Ctrl 调左边或上边。", cs: "Šipky posouvají výběr, se Shiftem nebo Ctrl upravují okraje.", es: "Las flechas mueven la selección. Usa Mayús o Ctrl para ajustar los bordes.", de: "Pfeiltasten verschieben, mit Umschalt oder Strg die Kanten anpassen", fr: "Les flèches déplacent la sélection, avec Maj ou Ctrl elles ajustent les bords.", tr: "Oklarla taşıyın, Shift veya Ctrl ile kenarları ayarlayın", tw: "方向鍵移動選取範圍，搭配 Shift 或 Ctrl 調整邊界", ko: "방향키로 이동하고 Shift 또는 Ctrl을 누른 채 가장자리를 조정합니다", it: "Le frecce spostano, Shift o Ctrl regolano i bordi"), Kind::Note, |_| {}),
        choice(t!("После снимка", "Screenshot confirmation", ar: "تأكيد لقطة الشاشة", ja: "スクリーンショットの完了通知", pt: "Confirmação da captura de tela", zh: "截图成功提示", cs: "Potvrzení pořízení snímku", es: "Confirmación de captura de pantalla", de: "Screenshot-Bestätigung", fr: "Confirmation de capture d’écran", tr: "Ekran görüntüsü bildirimi", tw: "擷取成功提示", ko: "스크린샷 완료 알림", it: "Conferma dello screenshot"), &[(0, t!("Превью", "Preview", ar: "معاينة", ja: "プレビュー", pt: "Prévia", zh: "预览卡片", cs: "Náhled", es: "Vista previa", de: "Vorschau", fr: "Aperçu", tr: "Önizleme", tw: "預覽", ko: "미리 보기", it: "Anteprima").into()), (2, t!("Кратко", "Brief", ar: "موجز", ja: "簡易通知", pt: "Breve", zh: "轻提示", cs: "Krátké oznámení", es: "Breve", de: "Kurzhinweis", fr: "Avis bref", tr: "Kısa bildirim", tw: "簡短提示", ko: "간단한 알림", it: "Breve").into()), (1, t!("Нет", "Off", ar: "إيقاف", ja: "オフ", pt: "Desativada", zh: "关闭", cs: "Vypnuto", es: "Desactivada", de: "Aus", fr: "Désactivée", tr: "Kapalı", tw: "關閉", ko: "끄기", it: "Disattivata").into())], crate::opt(Opt::ShotHint), |v| crate::set_opt(Opt::ShotHint, v)),
        toggle(t!("Автоматически копировать скриншоты", "Automatically copy screenshots", ar: "نسخ لقطات الشاشة تلقائيًا", ja: "スクリーンショットを自動コピー", pt: "Copiar capturas de tela automaticamente", zh: "自动复制截图", cs: "Automaticky kopírovat snímky obrazovky", es: "Copiar capturas de pantalla automáticamente", de: "Screenshots automatisch kopieren", fr: "Copier automatiquement les captures d’écran", tr: "Ekran görüntülerini otomatik kopyala", tw: "自動複製截圖", ko: "스크린샷 자동 복사", uk: "Автоматично копіювати знімки екрана", it: "Copia automaticamente gli screenshot"), !on(Opt::ShotAutoCopy), || flip(Opt::ShotAutoCopy)).hint(t!("Сразу копировать скриншоты в буфер обмена и показывать уведомление для редактирования.", "Copy screenshots to the clipboard immediately and show a notification to edit them.", ar: "انسخ لقطات الشاشة إلى الحافظة فورًا واعرض إشعارًا لتحريرها.", ja: "スクリーンショットをすぐにクリップボードへコピーし、編集用の通知を表示します。", pt: "Copiar capturas de tela imediatamente para a área de transferência e mostrar uma notificação para editá-las.", zh: "立即将截图复制到剪贴板，并显示用于编辑的通知。", cs: "Ihned zkopírovat snímky do schránky a zobrazit oznámení pro jejich úpravu.", es: "Copia las capturas al portapapeles de inmediato y muestra una notificación para editarlas.", de: "Screenshots sofort in die Zwischenablage kopieren und eine Benachrichtigung zum Bearbeiten anzeigen.", fr: "Copie immédiatement les captures dans le presse-papiers et affiche une notification pour les modifier.", tr: "Ekran görüntülerini hemen panoya kopyala ve düzenlemek için bildirim göster.", tw: "立即將截圖複製到剪貼簿，並顯示用於編輯的通知。", ko: "스크린샷을 즉시 클립보드에 복사하고 편집할 수 있는 알림을 표시합니다.", uk: "Одразу копіювати знімки екрана в буфер обміну та показувати сповіщення для редагування.", it: "Copia subito gli screenshot negli Appunti e mostra una notifica per modificarli.")),
        toggle(t!("PrtSc и при запущенном Проводнике", "PrtSc under Explorer too", ar: "PrtSc مع Explorer أيضًا", ja: "エクスプローラー起動中も PrtSc", pt: "PrtSc também com o Explorer", zh: "资源管理器运行时也接管 PrtSc", es: "PrtSc también con el Explorador activo", tw: "檔案總管執行時也接管 PrtSc", uk: "PrtSc і коли запущено Провідник", fr: "Impr. écran aussi avec l’Explorateur", de: "Druck-Taste auch unter dem Explorer", tr: "PrtSc Gezgin altında da", it: "Stamp anche con Explorer"), !on(Opt::ShotAlways), || flip(Opt::ShotAlways)),
        toggle(t!("Клавиша снимка выбирает область", "The key captures a region", ar: "المفتاح يلتقط منطقة", ja: "PrtSc で範囲を切り取る", pt: "PrtSc captura uma região", zh: "PrtSc 截取所选区域", es: "ImprPant captura una región", de: "PrtSc erfasst einen Bereich", fr: "PrtSc capture une zone", tr: "PrtSc bir bölgeyi yakalar", tw: "按 PrtSc 擷取選取區域", ko: "PrtSc 키로 선택 영역 캡처", uk: "Клавіша знімка вибирає область", it: "Il tasto acquisisce un'area"), crate::prtsc_region(), || crate::set_opt(Opt::PrtScRegion, if crate::prtsc_region() { 2 } else { 1 })).hint(t!("Кнопка острова тоже", "Island button too", ar: "زر الجزيرة أيضًا", ja: "アイランドのボタンも", pt: "Botão da ilha também", zh: "岛按钮也适用", es: "También el botón de la isla", de: "Auch die Insel-Schaltfläche", fr: "Aussi le bouton de l’île", tr: "Ada düğmesi de", tw: "島嶼按鈕也適用", ko: "아일랜드 버튼도", uk: "Кнопка острова також", it: "Anche il pulsante dell'isola")),
        toggle(t!("Клавиша снимка открывает «Ножницы» Windows", "The key opens Windows' Snipping Tool", ar: "المفتاح يفتح أداة القصاصة في Windows", ja: "PrtSc で Windows の Snipping Tool を開く", pt: "PrtSc abre a Ferramenta de Captura do Windows", zh: "PrtSc 打开 Windows 截图工具", es: "ImprPant abre Recortes de Windows", de: "PrtSc öffnet das Snipping Tool von Windows", fr: "PrtSc ouvre l’Outil Capture d’écran de Windows", tr: "PrtSc, Windows Ekran Alıntısı Aracı’nı açar", tw: "按 PrtSc 開啟 Windows 剪取工具", ko: "PrtSc 키로 Windows 캡처 도구 열기", uk: "Клавіша знімка відкриває «Ножиці» Windows", it: "Il tasto apre lo Strumento di cattura di Windows"), !on(Opt::PrtScWindows), || flip(Opt::PrtScWindows)).hint(t!("Кнопка острова тоже", "Island button too", ar: "زر الجزيرة أيضًا", ja: "アイランドのボタンも", pt: "Botão da ilha também", zh: "岛按钮也适用", es: "También el botón de la isla", de: "Auch die Insel-Schaltfläche", fr: "Aussi le bouton de l’île", tr: "Ada düğmesi de", tw: "島嶼按鈕也適用", ko: "아일랜드 버튼도", uk: "Кнопка острова також", it: "Anche il pulsante dell'isola")),
        head(t!("Куда сохранять", "Where it goes", ar: "إلى أين يذهب", ja: "保存先", pt: "Destino", zh: "保存位置", es: "Dónde se guarda", tw: "儲存位置", uk: "Куди зберігати", fr: "Destination", de: "Ziel", tr: "Nereye", it: "Dove va")),
        toggle(t!("В буфер обмена", "To the clipboard", ar: "إلى الحافظة", ja: "クリップボードへ", pt: "Para a área de transferência", zh: "复制到剪贴板", es: "Al portapapeles", tw: "複製到剪貼簿", uk: "До буфера обміну", fr: "Dans le presse-papiers", de: "In die Zwischenablage", tr: "Panoya", it: "Negli Appunti"), on(Opt::ShotNoClip), || {
            flip(Opt::ShotNoClip);
            if crate::opt(Opt::ShotNoClip) != 0 {
                crate::set_opt(Opt::ShotNoFile, 0); // a screenshot has to go somewhere
            }
        }),
        toggle(t!("В файл", "To a file", ar: "إلى ملف", ja: "ファイルへ", pt: "Para um arquivo", zh: "保存为文件", es: "A un archivo", tw: "儲存為檔案", uk: "У файл", fr: "Dans un fichier", de: "In eine Datei", tr: "Dosyaya", it: "In un file"), on(Opt::ShotNoFile), || {
            flip(Opt::ShotNoFile);
            if crate::opt(Opt::ShotNoFile) != 0 {
                crate::set_opt(Opt::ShotNoClip, 0);
            }
        }),
        Row::new(t!("Папка", "Folder", ar: "المجلد", ja: "フォルダー", pt: "Pasta", zh: "文件夹", es: "Carpeta", tw: "資料夾", uk: "Тека", fr: "Dossier", de: "Ordner", tr: "Klasör", it: "Cartella"), Kind::Action, |_| {
            if let Some(path) = pick_folder(WIN.get()) {
                if let Some(text) = shot_text() { let _ = std::fs::write(shot::cfg_file(), shotcfg::with_line(&text, "folder", &path)); }
            }
        }).hint(shot::folder(&c).to_string_lossy()),
    ];
    names::rows(&mut v, &c.name);
    v.extend([
        Row::new(t!("Шаблон имени и загрузка (текстовый файл)", "Name template and upload (text file)", ar: "قالب الاسم والرفع (ملف نصي)", ja: "ファイル名とアップロード (テキスト)", pt: "Nome do arquivo e envio (arquivo de texto)", zh: "文件名模板与上传（文本文件）", es: "Plantilla de nombre y subida (archivo de texto)", tw: "檔名範本與上傳（文字檔）", uk: "Шаблон імені та завантаження (текстовий файл)", fr: "Modèle de nom et envoi (fichier texte)", de: "Namensvorlage und Hochladen (Textdatei)", tr: "Ad şablonu ve karşıya yükleme (metin dosyası)", it: "Modello del nome e caricamento (file di testo)"), Kind::Action, |_| edit_shot_file()).hint(if c.name.is_empty() { shotcfg::DEFAULT_NAME.to_string() } else { c.name.clone() }),
        head(t!("Формат", "Format", ar: "التنسيق", ja: "形式", pt: "Formato", zh: "格式", es: "Formato", tw: "格式", uk: "Формат", fr: "Format", de: "Format", tr: "Biçim", it: "Formato")),
        choice(t!("Формат файла", "File format", ar: "تنسيق الملف", ja: "ファイル形式", pt: "Formato do arquivo", zh: "文件格式", es: "Formato de archivo", tw: "檔案格式", uk: "Формат файлу", fr: "Format du fichier", de: "Dateiformat", tr: "Dosya biçimi", it: "Formato del file"), &[(0, "PNG".to_string()), (1, "JPG".to_string()), (2, "WEBP".to_string())], crate::opt(Opt::ShotFormat), |f| crate::set_opt(Opt::ShotFormat, f)),
    ]);
    if crate::opt(Opt::ShotFormat) == 1 {
        let q: Vec<_> = [60u32, 75, 85, 90, 95, 100].into_iter().map(|q| (q, q.to_string())).collect();
        v.push(choice(t!("Качество JPG", "JPG quality", ar: "جودة JPG", ja: "JPG の品質", pt: "Qualidade do JPG", zh: "JPG 质量", es: "Calidad JPG", tw: "JPG 品質", uk: "Якість JPG", fr: "Qualité JPG", de: "JPG-Qualität", tr: "JPG kalitesi", it: "Qualità JPG"), &q, match crate::opt(Opt::ShotQuality) { 0 => 90, q => q }, |q| crate::set_opt(Opt::ShotQuality, q)));
    }
    v.push(head(t!("Запись экрана", "Screen recording", ar: "تسجيل الشاشة", ja: "画面録画", pt: "Gravação de tela", zh: "屏幕录制", cs: "Nahrávání obrazovky", es: "Grabación de pantalla", de: "Bildschirmaufnahme", fr: "Enregistrement d’écran", tr: "Ekran kaydı", tw: "螢幕錄影", ko: "화면 녹화", uk: "Запис екрана", it: "Registrazione dello schermo")));
    v.push(toggle(t!("Записывать звук компьютера", "Record the computer's sound", ar: "تسجيل صوت الكمبيوتر", ja: "PC の音声も録音", pt: "Gravar o som do computador", zh: "录制电脑声音", cs: "Nahrávat zvuk počítače", es: "Grabar el sonido del equipo", de: "Ton des Computers aufnehmen", fr: "Enregistrer le son de l’ordinateur", tr: "Bilgisayarın sesini kaydet", tw: "錄製電腦聲音", ko: "컴퓨터 소리 녹음", uk: "Записувати звук комп'ютера", it: "Registra l'audio del computer"), on(Opt::RecNoSound), || flip(Opt::RecNoSound)).hint(i18n::shortcuts::get(i18n::shortcuts::Action::BarRecord).display()));
    v.push(toggle(t!("Записывать микрофон", "Record the microphone", ar: "تسجيل الميكروفون", ja: "マイクも録音", pt: "Gravar o microfone", zh: "录制麦克风", cs: "Nahrávat mikrofon", es: "Grabar el micrófono", de: "Mikrofon aufnehmen", fr: "Enregistrer le micro", tr: "Mikrofonu kaydet", tw: "錄製麥克風", ko: "마이크 녹음", uk: "Записувати мікрофон", it: "Registra il microfono"), !on(Opt::RecMic), || flip(Opt::RecMic)));
    v.push(head(t!("Загрузка на сервер", "Upload", ar: "رفع", ja: "アップロード", pt: "Envio", zh: "上传", es: "Subir", tw: "上傳", uk: "Завантаження на сервер", fr: "Envoi", de: "Hochladen", tr: "Karşıya yükleme", it: "Caricamento")));
    let url = if c.url.is_empty() { t!("Адрес не задан (в текстовом файле)", "No address yet (in the text file)", ar: "لا يوجد عنوان بعد (في الملف النصي)", ja: "URL 未設定 (テキストファイル)", pt: "Sem endereço (no arquivo de texto)", zh: "未设置网址（见文本文件）", es: "Sin dirección aún (en el archivo de texto)", tw: "尚未設定網址（見文字檔）", uk: "Адресу не задано (у текстовому файлі)", fr: "Aucune adresse pour l’instant (dans le fichier texte)", de: "Noch keine Adresse (in der Textdatei)", tr: "Henüz adres yok (metin dosyasında)", it: "Ancora nessun indirizzo (nel file di testo)").to_string() } else { c.url.split("://").nth(1).and_then(|r| r.split('/').next()).unwrap_or("").to_string() };
    v.push(toggle(t!("Загружать каждый снимок", "Upload every screenshot", ar: "رفع كل لقطة شاشة", ja: "撮影のたびにアップロード", pt: "Enviar cada captura", zh: "每次截图后上传", es: "Subir cada captura", tw: "每次截圖後上傳", uk: "Завантажувати кожен знімок", fr: "Envoyer chaque capture d’écran", de: "Jedes Bildschirmfoto hochladen", tr: "Her ekran görüntüsünü yükle", it: "Carica ogni screenshot"), !on(Opt::ShotUpload), || flip(Opt::ShotUpload)).hint(url));
    use crate::clip::toolbar;
    let mut prev = None;
    for (index, (label, tool, visible)) in toolbar::buttons().into_iter().enumerate() {
        if prev != Some(tool) {
            v.push(head(if tool { t!("Панель снимка: разметка", "Screenshot toolbar: annotation tools", ar: "شريط أدوات لقطة الشاشة: أدوات التعليق التوضيحي", zh: "截图工具栏 · 标注工具", tw: "擷取工具列 · 標註工具", ja: "スクリーンショットツールバー：注釈ツール", pt: "Barra de captura: anotações", cs: "Panel snímku: anotace", es: "Barra de captura: anotaciones", de: "Screenshot-Leiste: Anmerkungen", fr: "Barre de capture : annotations", tr: "Ekran görüntüsü araç çubuğu: işaretleme", ko: "스크린샷 도구 모음 · 주석", uk: "Панель знімка: розмітка", it: "Barra degli screenshot: strumenti di annotazione") } else { t!("Панель снимка: действия", "Screenshot toolbar: actions", ar: "شريط أدوات لقطة الشاشة: الإجراءات", zh: "截图工具栏 · 操作", tw: "擷取工具列 · 動作", ja: "スクリーンショットツールバー：操作", pt: "Barra de captura: ações", cs: "Panel snímku: akce", es: "Barra de captura: acciones", de: "Screenshot-Leiste: Aktionen", fr: "Barre de capture : actions", tr: "Ekran görüntüsü araç çubuğu: işlemler", ko: "스크린샷 도구 모음 · 작업", uk: "Панель знімка: дії", it: "Barra degli screenshot: azioni") }));
            prev = Some(tool);
        }
        let toggle = if visible { t!("Скрыть", "Hide", ar: "إخفاء", zh: "隐藏", tw: "隱藏", ja: "非表示", pt: "Ocultar", cs: "Skrýt", es: "Ocultar", de: "Ausblenden", fr: "Masquer", tr: "Gizle", ko: "숨기기", uk: "Приховати", it: "Nascondi") } else { t!("Показать", "Show", ar: "إظهار", zh: "显示", tw: "顯示", ja: "表示", pt: "Mostrar", cs: "Zobrazit", es: "Mostrar", de: "Einblenden", fr: "Afficher", tr: "Göster", ko: "표시", uk: "Показати", it: "Mostra") };
        let chips = vec!["←".into(), "→".into(), toggle.into()];
        v.push(Row::new(label, Kind::Choice(chips, None), move |op| toolbar::change(index, op)));
    }
    v.push(Row::new(t!("Сбросить панель снимка", "Reset screenshot toolbar", ar: "إعادة تعيين شريط أدوات لقطة الشاشة", zh: "恢复截图工具栏默认顺序和显隐", tw: "還原擷取工具列預設順序與顯示狀態", ja: "スクリーンショットツールバーをリセット", pt: "Redefinir barra de captura", cs: "Obnovit výchozí panel snímku", es: "Restablecer barra de captura", de: "Screenshot-Leiste zurücksetzen", fr: "Réinitialiser la barre de capture", tr: "Ekran görüntüsü araç çubuğunu sıfırla", ko: "스크린샷 도구 모음 초기화", uk: "Скинути панель знімка", it: "Reimposta la barra degli screenshot"), Kind::Action, |_| toolbar::reset()));
    v
}
