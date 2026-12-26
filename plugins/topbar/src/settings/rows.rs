//! Bar settings: section row dispatch and policy lock banner.

use super::*;

pub(super) unsafe fn rows(s: usize) -> Vec<Row> {
    let mut v = match s {
        0 => rows_look::theme_rows(),
        1 => rows_look::saved_looks_rows(),
        2 => rows_bar::position_rows(),
        3 => rows_bar::buttons_rows(),
        4 => rows_extra::windows_rows(),
        5 => rows_extra::island_rows(),
        6 => shot_rows(),
        7 => rows_extra::language_rows(),
        9 => rows_extra::barmenu_rows(),
        10 => clock_format::rows(),
        about::SECTION => about::rows(),
        _ => rows_extra::reset_rows(),
    };
    if s == 8 { v.splice(..0, snapshot::rows()); }
    if bar_settings_locked() && s != 7 && s != about::SECTION {
        v.insert(0, Row::new(t!("Настройки панели заблокированы политикой (NoSetTaskbar)", "Bar settings are locked by policy (NoSetTaskbar)", ar: "إعدادات الشريط مقفلة بموجب السياسة (NoSetTaskbar)", ja: "ポリシー (NoSetTaskbar) によりバー設定はロックされています", pt: "Configurações da barra bloqueadas pela política (NoSetTaskbar)", zh: "任务栏设置已被策略 (NoSetTaskbar) 锁定", es: "La configuración de la barra está bloqueada por directiva (NoSetTaskbar)", tw: "工作列設定已由原則 (NoSetTaskbar) 鎖定", uk: "Налаштування панелі заблоковано політикою (NoSetTaskbar)", fr: "Réglages de la barre verrouillés par une stratégie (NoSetTaskbar)", de: "Leisteneinstellungen sind per Richtlinie gesperrt (NoSetTaskbar)", tr: "Çubuk ayarları ilkeyle kilitli (NoSetTaskbar)", it: "Le impostazioni della barra sono bloccate da un criterio (NoSetTaskbar)"), Kind::Note, |_| {}));
    }
    v
}

/// Start menu power/session button visibility switches (backed by the `Opt::HideStartPower` bitmask).
pub(super) fn start_power_rows() -> Vec<Row> {
    let mask = crate::opt(Opt::HideStartPower);
    let mut v = vec![head(t!(
        "Кнопки питания в меню Пуск",
        "Start menu power buttons",
        ja: "スタートメニューの電源ボタン",
        pt: "Botões de energia no menu Iniciar",
        zh: "开始菜单电源按钮",
        cs: "Tlačítka napájení v nabídce Start",
        es: "Botones de energía en el menú Inicio",
        de: "Ein/Aus-Schaltflächen im Startmenü",
        fr: "Boutons d’alimentation du menu Démarrer",
        tr: "Başlat menüsü güç düğmeleri",
        tw: "開始功能表電源按鈕",
        ko: "시작 메뉴 전원 단추",
        uk: "Кнопки живлення в меню Пуск"
    ,
        it: "Pulsanti di alimentazione del menu Start"))];
    for &id in crate::fly::base_power_order() {
        let (_, label) = crate::fly::power_face(id);
        v.push(toggle(label, crate::start_power_shown(mask, id), move || {
            let next = crate::toggle_power_bit(crate::opt(Opt::HideStartPower), id);
            crate::set_opt(Opt::HideStartPower, next);
            crate::fly::preview_start_settings();
            unsafe { relook(false) };
        }));
    }
    v
}

pub(super) unsafe fn start_logo_row() -> Row {
    let logos = [
        (0u32, t!("Как в теме", "Follow theme", ja: "テーマに従う", pt: "Seguir tema", zh: "跟随主题", cs: "Podle motivu", es: "Seguir tema", de: "Wie Design", fr: "Selon le thème", tr: "Temaya göre", tw: "跟隨佈景主題", ko: "테마에 따름", uk: "Як у темі", it: "Segui il tema").to_string()),
        (1, t!("Windows 10", "Windows 10", ja: "Windows 10", pt: "Windows 10", zh: "Windows 10", cs: "Windows 10", es: "Windows 10", de: "Windows 10", fr: "Windows 10", tr: "Windows 10", tw: "Windows 10", ko: "Windows 10", uk: "Windows 10", it: "Windows 10").to_string()),
        (2, t!("Windows 11", "Windows 11", ja: "Windows 11", pt: "Windows 11", zh: "Windows 11", cs: "Windows 11", es: "Windows 11", de: "Windows 11", fr: "Windows 11", tr: "Windows 11", tw: "Windows 11", ko: "Windows 11", uk: "Windows 11", it: "Windows 11").to_string()),
    ];
    let cur = crate::paint::StartLogoStyle::from_opt(crate::opt(Opt::StartLogo)) as u32;
    choice(
        t!("Логотип кнопки «Пуск»", "Start button logo", ja: "スタート ボタンのロゴ", pt: "Logotipo do botão Iniciar", zh: "开始按钮图标", cs: "Logo tlačítka Start", es: "Logotipo del botón Inicio", de: "Start-Schaltflächenlogo", fr: "Logo du bouton Démarrer", tr: "Başlat düğmesi logosu", tw: "「開始」按鈕圖示", ko: "시작 버튼 로고", uk: "Логотип кнопки «Пуск»", it: "Logo del pulsante Start"),
        &logos,
        cur,
        |v| {
            crate::set_opt(Opt::StartLogo, v);
            second::invalidate();
            relook(false);
        },
    )
}
