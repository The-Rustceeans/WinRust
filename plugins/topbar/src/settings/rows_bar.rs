//! Bar settings rows: position/size (section 2) and bar buttons (section 3).
use super::*;

pub(super) unsafe fn position_rows() -> Vec<Row> {
    use i18n::style::{self as st, Side};
    let sides: Vec<_> = [Side::Bottom, Side::Top, Side::Left, Side::Right].into_iter().map(|s| (s, side_name(s).to_string())).collect();
    let sizes: Vec<_> = st::BAR_SIZES.iter().map(|&n| (n, size_name(n).to_string())).collect();
    let icons: Vec<_> = [50u8, 60, 70, 80, 90, 100].into_iter().map(|v| (v, pct(v))).collect();
    let mut app_icons = vec![(0u32, t!("Авто", "Auto", ar: "تلقائي", ja: "自動", pt: "Auto", zh: "自动", es: "Automático", tw: "自動", uk: "Авто", fr: "Auto", de: "Auto", tr: "Otomatik", it: "Auto").to_string())];
    app_icons.extend(crate::APP_ICON_SIZES.iter().map(|&v| (v, format!("{v} px"))));
    let system_icons: Vec<_> = crate::status::themes::NAMES.iter().enumerate().map(|(i, s)| (i as u32, s.to_string())).collect();
    let mut nav_icons = app_icons.clone();
    nav_icons[0].1 = t!("Как у значков", "Use Icons", ar: "استخدام الأيقونات", ja: "連動", pt: "Seguir ícones", zh: "跟随原设置", es: "Usar iconos", de: "Wie Symbole", fr: "Selon les icônes", tr: "Simgeler gibi", tw: "跟隨原設定", ko: "아이콘 기준", uk: "Як у значків", it: "Come le icone").to_string();
    let nav = crate::opt(Opt::NavigationIconPx);
    let texts: Vec<_> = [85u32, 100, 110, 125].into_iter().map(|v| (v, pct(v))).collect();
    // room around the app icons (SPACING_AIR), narrowest first
    let spacings: Vec<(u32, String)> = [
        (1, t!("Плотно", "Tight", ar: "ضيّق", ja: "狭い", pt: "Apertado", zh: "紧凑", es: "Estrecho", de: "Eng", fr: "Serré", tr: "Sıkı", tw: "緊密", ko: "좁게", uk: "Щільно", it: "Stretta")),
        (2, t!("Чуть плотнее", "Tighter", ar: "أضيق", ja: "やや狭い", pt: "Um pouco apertado", zh: "稍紧", es: "Algo estrecho", de: "Etwas enger", fr: "Plus serré", tr: "Biraz sıkı", tw: "稍緊", ko: "약간 좁게", uk: "Щільніше", it: "Più stretta")),
        (0, t!("Обычно", "Normal", ar: "عادي", ja: "標準", pt: "Normal", ar: "عادي", zh: "正常", es: "Normal", ar: "عادي", de: "Normal", ar: "عادي", fr: "Normal", ar: "عادي", tr: "Normal", ar: "عادي", tw: "正常", ko: "보통", uk: "Звичайно", it: "Normale")),
        (3, t!("Шире", "Wide", ar: "واسع", ja: "広い", pt: "Largo", zh: "宽", es: "Amplio", de: "Weit", fr: "Large", tr: "Geniş", tw: "寬", ko: "넓게", uk: "Ширше", it: "Larga")),
        (4, t!("Очень широко", "Very wide", ar: "واسع جدًا", ja: "とても広い", pt: "Muito largo", zh: "很宽", es: "Muy amplio", de: "Sehr weit", fr: "Très large", tr: "Çok geniş", tw: "很寬", ko: "아주 넓게", uk: "Дуже широко", it: "Molto larga")),
    ].into_iter().map(|(v, n)| (v, n.to_string())).collect();
    let mut rows = vec![
        head(t!("Положение", "Position", ar: "الموضع", ja: "位置", pt: "Posição", zh: "位置", es: "Posición", tr: "Konum", tw: "位置", ko: "위치", uk: "Положення", fr: "Position", de: "Position", tr: "Konum", it: "Posizione")),
        Row::new(String::new(), Kind::PosPicker, move |k| {
            if let Some(&(s, _)) = sides.get(k) {
                st::set_side(s);
                refresh_buttons();
                second::invalidate();
                relook(true);
            }
        }),
        choice(t!("Прятать панель, пока она не нужна", "Hide the bar until needed", ar: "إخفاء الشريط حتى الحاجة إليه", ja: "必要なときだけバーを表示", pt: "Esconder a barra até ser necessária", zh: "不用时隐藏任务栏", es: "Ocultar la barra hasta que haga falta", de: "Leiste ausblenden, bis sie gebraucht wird", fr: "Masquer la barre jusqu’à ce qu’elle soit nécessaire", tr: "Gerekene kadar çubuğu gizle", tw: "不使用時自動隱藏工作列", ko: "필요할 때까지 작업 표시줄 숨기기", uk: "Ховати панель, доки вона не потрібна", it: "Nascondi la barra finché non serve"), &[
            (st::AutoHide::Off, t!("Нет", "Off", ar: "إيقاف", ja: "オフ", pt: "Não", zh: "关闭", es: "No", de: "Aus", fr: "Non", tr: "Kapalı", tw: "關閉", ko: "끔", uk: "Вимк.", it: "No").to_string()),
            (st::AutoHide::Smart, t!("Под окном", "Under windows", ar: "أسفل النوافذ", ja: "重なる時", pt: "Sob janelas", zh: "被遮挡时", es: "Bajo ventanas", de: "Bei Fenstern", fr: "Sous fenêtre", tr: "Pencerede", tw: "被遮擋時", ko: "창에 가릴 때", uk: "Під вікном", it: "Sotto le finestre").to_string()),
            (st::AutoHide::Always, t!("Всегда", "Always", ar: "دائمًا", ja: "常に", pt: "Sempre", zh: "始终", es: "Siempre", de: "Immer", fr: "Toujours", tr: "Her zaman", tw: "一律", ko: "항상", uk: "Завжди", it: "Sempre").to_string()),
        ], st::autohide_mode(), |m| {
            st::set_autohide_mode(m); // the reserved strip comes or goes with it
            relook(true);
        }),
    ];
    if crate::vert() {
        rows.insert(2, toggle(t!("Заголовки окон на боковой панели", "Window titles on the side bar", ar: "عناوين النوافذ على الشريط الجانبي", ja: "サイドバーにウィンドウのタイトルを表示", pt: "Títulos das janelas na barra lateral", zh: "侧边任务栏显示窗口标题", es: "Títulos de las ventanas en la barra lateral", de: "Fenstertitel in der seitlichen Leiste", fr: "Titres des fenêtres sur la barre latérale", tr: "Yan çubukta pencere başlıkları", tw: "側邊工作列顯示視窗標題", ko: "세로 작업 표시줄에 창 제목 표시", uk: "Заголовки вікон на бічній панелі", it: "Titoli delle finestre sulla barra laterale"), crate::opt(Opt::SideTitles) != 0, || {
            flip(Opt::SideTitles);
            refresh_buttons();
            second::invalidate();
            relook(true);
        }).hint(t!("Панель становится шире, у каждого окна своя строка", "The bar gets wider, each window has a row of its own", ar: "يصبح الشريط أعرض، ولكل نافذة صفها الخاص", ja: "バーが広がり、ウィンドウごとに 1 行になります", pt: "A barra fica mais larga e cada janela tem a sua linha", zh: "任务栏会变宽，每个窗口单独占一行", es: "La barra se ensancha y cada ventana tiene su propia fila", de: "Die Leiste wird breiter, jedes Fenster hat eine eigene Zeile", fr: "La barre s’élargit, chaque fenêtre a sa propre ligne", tr: "Çubuk genişler, her pencerenin kendi satırı olur", tw: "工作列會變寬，每個視窗各佔一列", ko: "표시줄이 넓어지고 창마다 한 줄씩 표시됩니다", uk: "Панель стає ширшою, кожне вікно має власний рядок", it: "La barra si allarga, ogni finestra ha una riga tutta sua")));
    }
    if st::autohide() {
        // 1 ms is "immediately" (0 in the file still means unset: the 2 s default); listed first
        let mut delays: Vec<(u32, String)> = vec![(1, t!("Сразу", "Immediately", ar: "فورًا", ja: "すぐに", pt: "Imediatamente", zh: "立即", es: "Inmediatamente", de: "Sofort", fr: "Immédiatement", tr: "Hemen", tw: "立即", ko: "즉시", it: "Subito").to_string())];
        delays.extend([500u32, 1000, 2000, 5000].into_iter().map(|ms| (ms, tf!("{} с", "{} s", ar: "{} ثانية", ja: "{} 秒", pt: "{} s", zh: "{} 秒", cs: "{} s", es: "{} s", de: "{} s", fr: "{} s", tr: "{} sn", tw: "{} 秒", ko: "{}초", uk: "{} с", it: "{} s", ms as f32 / 1000.0))));
        rows.push(choice(t!("Прятать, если включено, через", "When hiding is on, hide after", ar: "عند تشغيل الإخفاء، الإخفاء بعد", ja: "自動的に隠すまでの時間", pt: "Com ocultação ativa, esconder após", zh: "启用隐藏时，延迟", es: "Con la ocultación activa, ocultar tras", de: "Wenn Ausblenden aktiv ist, ausblenden nach", fr: "Délai avant masquage automatique", tr: "Gizleme açıkken şu süre sonra gizle", tw: "啟用自動隱藏時，延遲隱藏", ko: "자동 숨김 대기 시간", uk: "Ховати, якщо ввімкнено, через", cs: "Při zapnutém skrývání skrýt po", it: "Quando il nascondimento è attivo, nascondi dopo"), &delays, match crate::opt(Opt::HideDelay) { 0 => 2000, v => v }, |ms| {
            crate::set_opt(Opt::HideDelay, if ms == 2000 { 0 } else { ms })
        }));
        rows.push(hide_slide_row());
    }
    rows.extend([
        head(t!("Размер и отступы", "Size & spacing", ar: "الحجم والتباعد", zh: "大小与间距", tw: "大小與間距", es: "Tamaño y espaciado", ja: "サイズと間隔", pt: "Tamanho e espaçamento", uk: "Розмір і відступи", fr: "Taille et espacement", de: "Größe und Abstand", tr: "Boyut ve aralık", it: "Dimensione e spaziatura")),
        choice(t!("Размер панели", "Bar size", ar: "حجم الشريط", ja: "バーのサイズ", pt: "Tamanho da barra", zh: "任务栏大小", es: "Tamaño de la barra", de: "Größe der Leiste", fr: "Taille de la barre", tr: "Çubuk boyutu", tw: "工作列大小", ko: "작업 표시줄 크기", uk: "Розмір панелі", it: "Dimensione della barra"), &sizes, st::bar_size(), |n| { st::set_bar_size(n); relook(true); }),
        toggle(t!("Сжимать панель по значкам", "Shrink bar to fit icons", ar: "تقليص الشريط ليناسب الأيقونات", ja: "内容に合わせた幅", pt: "Ajustar largura aos ícones", zh: "宽度随图标收缩", es: "Ajustar barra a los iconos", tw: "寬度隨圖示收縮", uk: "Стискати панель за значками", fr: "Réduire la barre à la largeur des icônes", de: "Leiste an die Symbole anpassen", tr: "Çubuğu simgelere göre daralt", it: "Restringi la barra alla larghezza delle icone"), crate::opt(Opt::FitContent) != 0, || { flip(Opt::FitContent); relook(true); }),
        choice(t!("Расстояние между значками", "Space between icons", ar: "المسافة بين الأيقونات", ja: "アイコンの間隔", pt: "Espaço entre os ícones", zh: "图标间距", es: "Espacio entre iconos", de: "Abstand zwischen Symbolen", fr: "Espace entre les icônes", tr: "Simgeler arası boşluk", tw: "圖示間距", ko: "아이콘 간격", uk: "Відстань між значками", it: "Spazio tra le icone"), &spacings, crate::opt(Opt::Spacing), |v| { crate::set_opt(Opt::Spacing, v); second::invalidate(); relook(true); }),
        choice(t!("Размер текста панели", "Bar text size", ar: "حجم نص الشريط", ja: "バーの文字サイズ", pt: "Tamanho do texto da barra", zh: "任务栏文字大小", es: "Tamaño del texto de la barra", tw: "工作列文字大小", uk: "Розмір тексту панелі", fr: "Taille du texte de la barre", de: "Textgröße der Leiste", tr: "Çubuk metin boyutu", it: "Dimensione del testo della barra"), &texts, match crate::opt(Opt::FontPct) { 0 => 100, p => p }, |v| { crate::set_opt(Opt::FontPct, if v == 100 { 0 } else { v }); relook(false); }),
        head(t!("Значки и индикаторы", "Icons & indicators", ar: "الأيقونات والمؤشرات", zh: "图标与指示器", tw: "圖示與指示器", es: "Iconos e indicadores", ja: "アイコンとインジケーター", pt: "Ícones e indicadores", uk: "Значки та індикатори", fr: "Icônes et repères", de: "Symbole und Markierungen", tr: "Simgeler ve göstergeler", it: "Icone e indicatori")),
        choice(t!("Значки", "Icons", ar: "الأيقونات", ja: "アイコン", pt: "Ícones", zh: "图标", es: "Iconos", de: "Symbole", fr: "Icônes", tr: "Simgeler", tw: "圖示", ko: "아이콘", uk: "Значки", it: "Icone"), &icons, st::icon_size(), |v| {
            st::set_icon_size(v);
            reload_icons();
            second::invalidate();
            relook(false);
        }),
        choice(t!("Значки кнопок панели", "Taskbar button icons", ar: "أيقونات أزرار شريط المهام", ja: "タスク バーのボタン アイコン", pt: "Ícones dos botões", zh: "任务栏按钮图标", es: "Iconos de los botones", de: "Taskleistensymbole", fr: "Icônes des boutons", tr: "Görev çubuğu düğmeleri", tw: "工作列按鈕圖示", ko: "작업 표시줄 단추 아이콘", uk: "Значки кнопок панелі завдань", it: "Icone dei pulsanti della barra"),
            &nav_icons, if crate::APP_ICON_SIZES.contains(&nav) { nav } else { 0 }, |v| {
                crate::set_opt(Opt::NavigationIconPx, v);
                second::invalidate();
                relook(false);
            }),
        start_logo_row(),
        choice(t!("Значки трея", "Tray icons", ar: "أيقونات منطقة الإعلام", ja: "トレイ アイコン", pt: "Ícones da bandeja", zh: "托盘图标", es: "Iconos de la bandeja", de: "Infobereichsymbole", fr: "Icônes de notification", tr: "Sistem tepsisi simgeleri", tw: "系統匣圖示", ko: "트레이 아이콘", uk: "Значки трея", it: "Icone dell'area di notifica"), &[(0u32, "16 px".to_string()), (18, "18 px".to_string()), (20, "20 px".to_string()), (22, "22 px".to_string())], crate::opt(Opt::TrayIconPx), |v| {
            crate::set_opt(Opt::TrayIconPx, v);
            second::invalidate();
            let popup = TRAYFLY.get();
            if !popup.is_null() { InvalidateRect(popup, null(), 0); }
            relook(false);
        }),
        choice(t!("Значки программ", "App icons", ar: "أيقونات التطبيقات", ja: "アプリのアイコン", pt: "Ícones dos aplicativos", zh: "应用图标", es: "Iconos de las apps", tw: "應用程式圖示", uk: "Значки програм", fr: "Icônes des applications", de: "App-Symbole", tr: "Uygulama simgeleri", it: "Icone delle app"), &app_icons, crate::opt(Opt::AppIconPx), |v| {
            crate::set_opt(Opt::AppIconPx, v);
            reload_icons();
            refresh_buttons();
            second::invalidate();
            relook(false);
        }),
        toggle(t!("Коррекция контраста значков", "Icon contrast correction", ar: "تصحيح تباين الأيقونات", ja: "アイコンのコントラスト補正", pt: "Correção de contraste dos ícones", zh: "图标对比度校正", es: "Corrección de contraste de iconos", de: "Kontrastkorrektur für Symbole", fr: "Correction du contraste des icônes", tr: "Simge kontrast düzeltmesi", tw: "圖示對比度校正", ko: "아이콘 대비 보정", uk: "Корекція контрасту значків", it: "Correzione del contrasto delle icone"), crate::opt(Opt::NoIconContrast) == 0, || {
            flip(Opt::NoIconContrast);
            second::invalidate();
            relook(false);
        }).hint(t!("Меняются только одноцветные значки", "Only single-colour icons are adjusted", ar: "تُضبط الأيقونات أحادية اللون فقط", ja: "単色のアイコンのみ調整します", pt: "Somente ícones de uma cor são ajustados", zh: "仅调整单色图标", es: "Solo se ajustan los iconos de un solo color", tw: "僅調整單色圖示", uk: "Змінюються лише одноколірні значки", fr: "Seules les icônes d’une seule couleur sont ajustées", de: "Nur einfarbige Symbole werden angepasst", tr: "Yalnızca tek renkli simgeler ayarlanır", it: "Vengono regolate solo le icone monocromatiche")),
        choice(t!("Уведомления приложений", "App attention", ar: "تنبيه التطبيق", ja: "アプリの通知表示", pt: "Alertas de aplicativos", zh: "消息提醒", es: "Avisos de aplicaciones", tw: "訊息提醒", uk: "Сповіщення програм", fr: "Alertes des applications", de: "Hinweise der Apps", tr: "Uygulama uyarıları", it: "Richiesta di attenzione delle app"), &[
            (0, t!("Постоянная подсветка", "Steady", ar: "ثابت", ja: "点灯", pt: "Destaque fixo", zh: "持续亮起", es: "Fijo", tw: "持續亮起", uk: "Постійне підсвічування", fr: "Fixe", de: "Dauerhaft", tr: "Sabit", it: "Fisso").to_string()),
            (1, t!("Мигание", "Blink", ar: "الوميض", ja: "点滅", pt: "Piscar", zh: "闪烁提醒", es: "Parpadeo", tw: "閃爍提醒", uk: "Блимання", fr: "Clignotant", de: "Blinkend", tr: "Yanıp sönen", it: "Lampeggiante").to_string()),
            (2, t!("Выкл.", "Off", ar: "إيقاف", ja: "オフ", pt: "Desativado", zh: "完全关闭", es: "Desactivado", tw: "完全關閉", uk: "Вимк.", fr: "Désactivé", de: "Aus", tr: "Kapalı", it: "Disattivato").to_string()),
        ], crate::opt(Opt::Attention), |v| crate::set_opt(Opt::Attention, v)),
        choice(t!("Метка запущенной программы", "Running app mark", ar: "علامة التطبيق قيد التشغيل", ja: "実行中のアプリの印", pt: "Marca de app em execução", zh: "运行中应用的标记", es: "Marca de aplicación en ejecución", tw: "執行中應用程式的標記", uk: "Позначка запущеної програми", fr: "Repère des applications ouvertes", de: "Markierung geöffneter Apps", tr: "Açık uygulama işareti", it: "Indicatore delle app in esecuzione"), &[
            (0, t!("Полоска", "Pill", ar: "كبسولة", ja: "ピル", pt: "Pílula", zh: "短条", es: "Cápsula", tw: "短條", uk: "Смужка", fr: "Pastille", de: "Pille", tr: "Hap", it: "Pillola").to_string()),
            (1, t!("Точка", "Dot", ar: "نقطة", ja: "ドット", pt: "Ponto", zh: "圆点", es: "Punto", tw: "圓點", uk: "Крапка", fr: "Point", de: "Punkt", tr: "Nokta", it: "Punto").to_string()),
            (2, t!("Широкая", "Wide", ar: "واسع", ja: "ワイド", pt: "Larga", zh: "长条", es: "Amplio", tw: "寬條", uk: "Широка", fr: "Large", de: "Weit", tr: "Geniş", it: "Larga").to_string()),
            (3, t!("Нет", "None", ar: "لا شيء", ja: "なし", pt: "Nenhuma", zh: "无", es: "No hay", tw: "無", uk: "Немає", fr: "Aucun", de: "Keine", tr: "Yok", it: "Nessuno").to_string()),
        ], crate::opt(Opt::IndicatorStyle), |v| {
            crate::set_opt(Opt::IndicatorStyle, v);
            second::invalidate();
            relook(false);
        }),
        choice(t!("Системные значки", "System icon theme", ar: "سمة أيقونات النظام", ja: "システムアイコン", pt: "Tema dos ícones do sistema", zh: "系统图标主题", es: "Tema de iconos del sistema", de: "Systemsymbole", fr: "Thème des icônes système", tr: "Sistem simgeleri", tw: "系統圖示主題", ko: "시스템 아이콘 테마", uk: "Тема системних значків", it: "Tema delle icone di sistema"), &system_icons, crate::opt(Opt::SystemIcons), |v| {
            crate::set_opt(Opt::SystemIcons, v);
            second::invalidate();
            relook(false);
        }),
        toggle(t!("Анимация батареи при зарядке", "Animate the battery while charging", ar: "تحريك البطارية أثناء الشحن", ja: "充電中にバッテリーをアニメーション表示", pt: "Animar a bateria durante o carregamento", zh: "充电时显示电池动画", cs: "Animovat baterii při nabíjení", es: "Animar la batería durante la carga", de: "Akku beim Laden animieren", fr: "Animer la batterie pendant la charge", tr: "Şarj olurken pili canlandır", tw: "充電時顯示電池動畫", ko: "충전 중 배터리 애니메이션 표시", uk: "Анімація батареї під час заряджання", it: "Anima la batteria durante la ricarica"), crate::opt(Opt::NoChargeAnim) == 0, || {
            flip(Opt::NoChargeAnim);
            relook(false);
        }),
    ]);
    if (st::autohide() && !matches!(st::style(), Style::Dock | Style::Mac)) || (!matches!(st::style(), Style::Dock | Style::Mac) && st::side() == Side::Bottom) || (crate::dock() && !crate::mac_dock() && !st::autohide()) {
        rows.push(head(t!("Плавающий док", "Floating dock", ar: "رصيف عائم", zh: "悬浮停靠栏", tw: "浮動 Dock", es: "Dock flotante", ja: "フローティングドック", pt: "Doca flutuante", uk: "Плавучий док", fr: "Dock flottant", de: "Schwebendes Dock", tr: "Yüzen dock", it: "Dock flottante")));
    }
    if st::autohide() && !matches!(st::style(), Style::Dock | Style::Mac) {
        rows.push(toggle(t!("Плавающая панель", "Floating bar", ar: "شريط عائم", ja: "フローティングバー", pt: "Barra flutuante", zh: "悬浮任务栏", es: "Barra flotante", fr: "Barre flottante", tw: "浮動工作列", uk: "Плавальна панель", it: "Barra flottante"), st::floating(), || {
            st::set_floating(!st::floating());
            relook(true);
        }));
    }
    // the floating dock works without auto-hide: windows keep the whole screen and the bar floats over them
    if !matches!(st::style(), Style::Dock | Style::Mac) && st::side() == Side::Bottom {
        rows.push(toggle(t!("Плавающий док: панель парит над окнами во весь экран", "Floating dock: the bar floats over full-screen windows", ar: "قاعدة عائمة: يطفو الشريط فوق النوافذ بملء الشاشة", ja: "フローティングドック: 全画面ウィンドウの上にバーを浮かせる", pt: "Doca flutuante: a barra flutua sobre janelas em tela cheia", zh: "悬浮停靠栏：任务栏悬浮在占满全屏的窗口上方", es: "Dock flotante: la barra flota sobre ventanas a pantalla completa", fr: "Dock flottant : la barre flotte au-dessus des fenêtres plein écran", de: "Floating Dock: Leiste schwebt über bildfüllenden Fenstern", ko: "플로팅 도크: 전체 화면 창 위에 작업 표시줄이 떠 있음", tw: "浮動 Dock：工作列浮動於全螢幕視窗上方", uk: "Плавучий док: панель ширяє над вікнами на весь екран", it: "Dock flottante: la barra resta sopra le finestre a schermo intero"), crate::opt(Opt::FloatDock) != 0, || {
            flip(Opt::FloatDock);
            relook(true);
        }));
    }
    // Oxid has its own setting for this; a bar that hides keeps no space
    if crate::dock() && !crate::mac_dock() && !st::autohide() {
        rows.push(toggle(t!("Окна не заходят под плавающий док", "Windows stop above the floating dock", ar: "تتوقف النوافذ فوق Dock العائم", ja: "ウィンドウをフローティングドックの上までにする", pt: "As janelas param acima da doca flutuante", zh: "窗口不延伸到悬浮停靠栏下方", es: "Las ventanas terminan encima del dock flotante", fr: "Les fenêtres s’arrêtent au-dessus du dock flottant", de: "Fenster enden über dem schwebenden Dock", tr: "Pencereler yüzen dock'un üstünde biter", ko: "창이 플로팅 도크 위에서 끝남", tw: "視窗不延伸到浮動 Dock 下方", uk: "Вікна не заходять під плавучий док", it: "Le finestre si fermano sopra il dock flottante"), crate::opt(Opt::DockSpace) != 0, || {
            flip(Opt::DockSpace);
            relook(true);
        }));
    }
    rows
}

pub(super) fn hide_slide_row() -> Row {
    use crate::anim::SlideSpeed;
    choice(t!("Анимация выдвижения", "Slide animation", ja: "スライドアニメーション", pt: "Animação de deslize", zh: "滑动动画", cs: "Animace vysunutí", es: "Animación de deslizamiento", de: "Gleit-Animation", fr: "Animation de glissement", tr: "Kayma animasyonu", tw: "滑動動畫", ko: "슬라이드 애니메이션", uk: "Анімація висунення", it: "Animazione di scorrimento"), &[
        (SlideSpeed::Normal, t!("Обычная", "Normal", ja: "標準", pt: "Normal", zh: "正常", cs: "Normální", es: "Normal", de: "Normal", fr: "Normale", tr: "Normal", tw: "正常", ko: "보통", uk: "Звичайна", it: "Normale").to_string()),
        (SlideSpeed::Fast, t!("Быстрая", "Fast", ja: "速い", pt: "Rápida", zh: "快", cs: "Rychlá", es: "Rápida", de: "Schnell", fr: "Rapide", tr: "Hızlı", tw: "快", ko: "빠르게", uk: "Швидка", it: "Veloce").to_string()),
        (SlideSpeed::Off, t!("Выкл.", "Off", ja: "オフ", pt: "Desativada", zh: "关闭", cs: "Vypnuto", es: "Desactivada", de: "Aus", fr: "Désactivée", tr: "Kapalı", tw: "關閉", ko: "끔", uk: "Вимк.", it: "Disattivata").to_string()),
    ], crate::anim::slide_speed(), |v| crate::set_opt(Opt::HideSlide, v as u32))
}

pub(super) unsafe fn buttons_rows() -> Vec<Row> {
    use i18n::style as st;
    let tb = |f: fn()| move || {
        f();
        relook(true);
    };
    let cpu = [
        (0, t!("Выкл.", "Off", ar: "إيقاف", ja: "オフ", pt: "Desligado", zh: "关", es: "Desactivado", tw: "關閉", ko: "끔", uk: "Вимк.", fr: "Désactivé", de: "Aus", tr: "Kapalı", it: "Disattivato").to_string()),
        (1, t!("Проценты (%)", "Percent (%)", ar: "النسبة المئوية (%)", zh: "百分比 (%)", tw: "百分比 (%)", es: "Porcentaje (%)", ja: "パーセント (%)", pt: "Porcentagem (%)", uk: "Відсотки (%)", fr: "Pourcentage (%)", de: "Prozent (%)", tr: "Yüzde (%)", it: "Percentuale (%)").to_string()),
        (2, t!("График", "Graph", ar: "رسم بياني", ja: "グラフ", pt: "Gráfico", zh: "波形", es: "Gráfico", tw: "圖表", uk: "Графік", fr: "Graphique", de: "Diagramm", tr: "Grafik", it: "Grafico").to_string()),
    ];
    let align = [(false, t!("По центру, как в Windows 11", "Centered, like Windows 11", ar: "في المنتصف، مثل Windows 11", ja: "中央 (Windows 11 風)", pt: "No centro, como no Windows 11", zh: "居中，如同 Windows 11", es: "Al centro (Windows 11)", de: "Zentriert wie in Windows 11", fr: "Centré, comme dans Windows 11", tr: "Windows 11 gibi ortada", tw: "置中，如同 Windows 11", ko: "가운데 정렬 (Windows 11 방식)", uk: "По центру, як у Windows 11", it: "Al centro, come in Windows 11").to_string()), (true, t!("Слева, как в Windows 10", "On the left, like Windows 10", ar: "على اليسار، مثل Windows 10", ja: "左 (Windows 10 風)", pt: "À esquerda, como no Windows 10", zh: "靠左，如同 Windows 10", es: "A la izquierda (Windows 10)", de: "Links wie in Windows 10", fr: "À gauche, comme dans Windows 10", tr: "Windows 10 gibi solda", tw: "靠左，如同 Windows 10", ko: "왼쪽 정렬 (Windows 10 방식)", uk: "Ліворуч, як у Windows 10", it: "A sinistra, come in Windows 10").to_string())];
    let start = [(false, t!("Вместе с кнопками программ", "With the app buttons", ar: "مع أزرار التطبيقات", ja: "アプリのボタンと一緒", pt: "Junto com os botões dos aplicativos", zh: "与应用按钮在一起", es: "Junto a los botones de las apps", de: "Zusammen mit den App-Schaltflächen", fr: "Avec les boutons des applications", tr: "Uygulama düğmeleriyle birlikte", tw: "與應用程式按鈕在一起", ko: "앱 버튼과 함께 배치", uk: "Разом із кнопками програм", it: "Con i pulsanti delle app").to_string()), (true, t!("Отдельно, в самом углу", "On its own, in the corner", ar: "وحده، في الزاوية", ja: "単独で隅に配置", pt: "Sozinho, no canto", zh: "单独放在角落", es: "Aparte, en la esquina", de: "Für sich, in der Ecke", fr: "À part, dans le coin", tr: "Köşede tek başına", tw: "獨立放在角落", ko: "모서리에 따로 배치", uk: "Окремо, у самому кутку", it: "Da solo, nell'angolo").to_string())];
    let program = crate::start_program::chosen();
    let mut rows = vec![
        head(t!("Где стоят", "Where they sit", ar: "مكانها", ja: "配置", pt: "Onde ficam", zh: "位置", es: "Dónde van", de: "Wo sie stehen", fr: "Leur position", tr: "Nerede dursunlar?", tw: "位置", ko: "배치", uk: "Де розташовані", it: "Dove stanno")),
        choice(t!("Кнопки программ", "App buttons", ar: "أزرار التطبيقات", ja: "アプリのボタン", pt: "Botões dos aplicativos", zh: "应用按钮", es: "Botones de las apps", de: "App-Schaltflächen", fr: "Boutons des applications", tr: "Uygulama düğmeleri", tw: "應用程式按鈕", ko: "앱 버튼", uk: "Кнопки програм", it: "Pulsanti delle app"), &align, st::align_left(), |on| {
            st::set_align_left(on);
            relook(true);
        }),
        choice(t!("Кнопка Пуск", "Start button", ar: "زر ابدأ", ja: "スタート ボタン", pt: "Botão Iniciar", zh: "开始按钮", es: "Botón Inicio", de: "Start-Schaltfläche", fr: "Bouton Démarrer", tr: "Başlat düğmesi", tw: "「開始」按鈕", ko: "시작 버튼", uk: "Кнопка «Пуск»", it: "Pulsante Start"), &start, st::start_left(), |on| {
            st::set_start_left(on);
            relook(true);
        }),
        toggle(t!("Пуск перед поиском и задачами", "Start before Search and Task View", ar: "ابدأ قبل البحث وعرض المهام", ja: "スタートを検索とタスク ビューの前に", pt: "Iniciar antes da Pesquisa e da Visão de Tarefas", zh: "开始按钮在搜索和任务视图之前", es: "Inicio antes de Buscar y Vista de tareas", de: "Start vor Suche und Aufgabenansicht", fr: "Démarrer avant Recherche et Affichage des tâches", tr: "Başlat, Arama ve Görev Görünümü'nden önce", tw: "「開始」按鈕位於「搜尋」和「工作檢視」之前", ko: "시작 버튼을 검색 및 작업 보기 앞에 배치", uk: "Пуск перед пошуком і завданнями", it: "Start prima di Ricerca e Visualizzazione attività"), crate::opt(Opt::StartFirst) != 0, tb(|| flip(Opt::StartFirst))),
        toggle(t!("Не группировать окна (показывать заголовки)", "Never combine taskbar buttons (show labels)", ar: "عدم تجميع أزرار شريط المهام أبدًا (إظهار التسميات)", ja: "タスクバーのボタンを結合しない（ラベルを表示）", pt: "Nunca combinar botões (mostrar títulos)", zh: "从不合并任务栏按钮（显示标题）", es: "No combinar nunca los botones de la barra (mostrar etiquetas)", fr: "Ne pas combiner les boutons de la barre des tâches (afficher les libellés)", ko: "작업 표시줄 단추를 합치지 않음 (레이블 표시)", tw: "永不合併工作列按鈕（顯示標籤）", uk: "Не групувати вікна (показувати заголовки)", it: "Non combinare mai i pulsanti della barra (mostra le etichette)"), crate::opt(Opt::NeverCombine) != 0, || {
            flip(Opt::NeverCombine);
            refresh_buttons();
            second::invalidate();
            relook(true);
        }),
        head(t!("Меню Пуск", "Start menu", ar: "قائمة ابدأ", zh: "开始菜单", tw: "開始功能表", es: "Menú Inicio", ja: "スタート メニュー", pt: "Menu Iniciar", uk: "Меню Пуск", fr: "Menu Démarrer", de: "Startmenü", tr: "Başlat menüsü", it: "Menu Start")),
        toggle(t!("Скрывать пустую строку поиска в Пуске", "Hide the empty search box in Start", ar: "إخفاء مربع البحث الفارغ في قائمة ابدأ", ja: "スタートの空の検索欄を隠す", pt: "Ocultar a caixa de pesquisa vazia no Iniciar", zh: "隐藏开始菜单搜索框（输入时显示）", cs: "Skrýt prázdné hledání v nabídce Start", es: "Ocultar el cuadro de búsqueda vacío en Inicio", de: "Leeres Suchfeld im Startmenü ausblenden", fr: "Masquer le champ de recherche vide dans Démarrer", tr: "Başlat'ta boş arama kutusunu gizle", tw: "隱藏開始功能表的空白搜尋框", ko: "시작 메뉴의 빈 검색 상자 숨기기", uk: "Приховувати порожній рядок пошуку в Пуску", it: "Nascondi la casella di ricerca vuota in Start"), crate::opt(Opt::NoStartSearch) != 0, tb(|| {
            flip(Opt::NoStartSearch);
            crate::fly::preview_start_settings();
        })),
        toggle(t!("Закреплённые приложения в меню Пуск", "Pinned apps in Start", ar: "التطبيقات المثبّتة في قائمة ابدأ", ja: "スタートのピン留め済みアプリ", pt: "Aplicativos fixados no Iniciar", zh: "开始菜单中的固定应用", cs: "Připnuté aplikace v nabídce Start", es: "Aplicaciones ancladas en Inicio", de: "Angeheftete Apps in Start", fr: "Applications épinglées dans Démarrer", tr: "Başlat'ta sabitlenen uygulamalar", tw: "開始功能表中的釘選應用程式", ko: "시작 메뉴의 고정된 앱", uk: "Закріплені програми в меню «Пуск»", it: "App fissate in Start"), crate::opt(Opt::NoStartPins) == 0, tb(|| {
            flip(Opt::NoStartPins);
            unsafe { crate::fly::pinned_page_option_changed() };
            crate::fly::preview_start_settings();
        })),
    ];
    rows.extend(start_power_rows());
    rows.extend([
        head(t!("Кнопки панели", "Taskbar buttons", ar: "أزرار شريط المهام", zh: "任务栏按钮", tw: "工作列按鈕", es: "Botones de la barra", ja: "バーのボタン", pt: "Botões da barra", uk: "Кнопки панелі", fr: "Boutons de la barre des tâches", de: "Schaltflächen der Taskleiste", tr: "Görev çubuğu düğmeleri", it: "Pulsanti della barra")),
        toggle(t!("Поиск", "Search", ar: "البحث", ja: "検索", pt: "Pesquisa", zh: "搜索", es: "Buscar", de: "Suche", fr: "Recherche", tr: "Ara", tw: "搜尋", ko: "검색", uk: "Пошук", it: "Ricerca"), crate::opt(Opt::NoSearch) == 0, tb(|| flip(Opt::NoSearch))),
    ]);
    if crate::opt(Opt::NoSearch) == 0 {
        rows.push(toggle(t!("Широкое поле поиска", "Wide search field", ar: "حقل بحث واسع", ja: "幅の広い検索ボックス", pt: "Campo de pesquisa largo", zh: "宽搜索框", es: "Campo de búsqueda ancho", de: "Breites Suchfeld", fr: "Champ de recherche large", tr: "Geniş arama alanı", tw: "寬搜尋方塊", ko: "넓은 검색창", uk: "Широке поле пошуку", cs: "Široké pole hledání", it: "Campo di ricerca largo"), crate::opt(Opt::SearchPill) != 0, tb(|| flip(Opt::SearchPill))));
    }
    let qhint = if crate::opt(Opt::NoNet) != 0 && crate::opt(Opt::NoSound) != 0 {
        t!("Оба скрыты: «Быстрые параметры» в ПКМ-меню и по Win+A", "Both hidden: Quick settings stays in bar menu or Win+A", ar: "كلاهما مخفي: تبقى الإعدادات السريعة في قائمة الشريط أو عبر Win+A", zh: "两者皆隐藏：快速设置仍在右键菜单或 Win+A", tw: "兩者皆隱藏：快速設定仍在右鍵選單或 Win+A", es: "Ambos ocultos: Configuración rápida sigue en el menú o Win+A", ja: "両方非表示: クイック設定は右クリックまたは Win+A", pt: "Ambos ocultos: Configurações rápidas seguem no menu ou Win+A", uk: "Обидва приховані: «Швидкі параметри» в меню ПКМ або Win+A", fr: "Les deux masquées : les paramètres rapides restent dans le menu de la barre ou avec Win+A", de: "Beide ausgeblendet: Schnelleinstellungen bleiben im Leistenmenü oder über Win+A", tr: "İkisi de gizli: Hızlı ayarlar çubuk menüsünde veya Win+A ile kalır", it: "Entrambe nascoste: le impostazioni rapide restano nel menu della barra o con Win+A")
    } else {
        t!("Другой значок тоже открывает «Быстрые параметры» (Win+A)", "The other icon still opens Quick settings (Win+A)", ar: "ما تزال الأيقونة الأخرى تفتح الإعدادات السريعة (Win+A)", zh: "另一个图标仍可打开快速设置 (Win+A)", tw: "另一個圖示仍可開啟快速設定 (Win+A)", es: "El otro icono sigue abriendo Configuración rápida (Win+A)", ja: "もう一方のアイコンからもクイック設定を開けます", pt: "O outro ícone ainda abre Configurações rápidas (Win+A)", uk: "Інший значок теж відкриває «Швидкі параметри» (Win+A)", fr: "L’autre icône ouvre toujours les paramètres rapides (Win+A)", de: "Das andere Symbol öffnet weiterhin die Schnelleinstellungen (Win+A)", tr: "Diğer simge Hızlı ayarları açmaya devam eder (Win+A)", it: "L'altra icona apre comunque le impostazioni rapide (Win+A)")
    };
    rows.extend([
        toggle(t!("Представление задач", "Task View", ar: "عرض المهام", ja: "タスク ビュー", pt: "Visão de Tarefas", zh: "任务视图", es: "Vista de tareas", de: "Aufgabenansicht", fr: "Affichage des tâches", tr: "Görev Görünümü", tw: "工作檢視", ko: "작업 보기", uk: "Подання завдань", it: "Visualizzazione attività"), crate::opt(Opt::NoTaskView) == 0, tb(|| flip(Opt::NoTaskView))),
        toggle(t!("Кнопки перезагрузки и выключения", "Restart and shut down buttons", ar: "زرا إعادة التشغيل وإيقاف التشغيل", ja: "再起動とシャットダウンのボタン", pt: "Botões de reiniciar e desligar", zh: "重启和关机按钮", es: "Botones de reiniciar y apagar", de: "Schaltflächen für Neustart und Herunterfahren", fr: "Boutons Redémarrer et Arrêter", tr: "Yeniden başlat ve kapat düğmeleri", tw: "重新啟動與關機按鈕", ko: "다시 시작 및 종료 버튼", uk: "Кнопки перезавантаження та вимкнення", it: "Pulsanti di riavvio e arresto"), crate::power_shown(), tb(|| crate::set_power_shown(!crate::power_shown()))),
        toggle(t!("Кнопка гибернации на панели", "Hibernate button on the bar", ar: "زر الإسبات على الشريط", ja: "バーの休止状態ボタン", pt: "Botão Hibernar na barra", zh: "任务栏上的休眠按钮", cs: "Tlačítko hibernace na liště", es: "Botón Hibernar en la barra", de: "Ruhezustand-Schaltfläche in der Leiste", fr: "Bouton Veille prolongée sur la barre", tr: "Çubukta hazırda beklet düğmesi", tw: "工作列上的休眠按鈕", ko: "작업 표시줄의 최대 절전 모드 버튼", uk: "Кнопка гібернації на панелі", it: "Pulsante Iberna sulla barra"), crate::opt(Opt::NoBarHibernate) == 0, tb(|| flip(Opt::NoBarHibernate))),
        {
            let orders = [[POW_R, POW_H, POW_S], [POW_R, POW_S, POW_H], [POW_H, POW_R, POW_S], [POW_H, POW_S, POW_R], [POW_S, POW_H, POW_R], [POW_S, POW_R, POW_H]];
            let cur_seq = orders[crate::opt(Opt::PowerOrder).min(5) as usize];
            let chips: Vec<String> = cur_seq.iter().map(|&k| crate::power_name(k).to_string()).collect();
            Row::new(t!("Порядок кнопок питания", "Power button order", ar: "ترتيب أزرار الطاقة", tw: "電源按鈕順序", zh: "电源按钮顺序", es: "Orden de los botones de energía", uk: "Порядок кнопок живлення", fr: "Ordre des boutons d’alimentation", de: "Reihenfolge der Ein/Aus-Schaltflächen", tr: "Güç düğmelerinin sırası", it: "Ordine dei pulsanti di alimentazione"), Kind::Choice(chips, None), move |slot| {
                let mut next = cur_seq; next.swap(slot.min(2), (slot.min(2) + 1) % 3);
                if let Some(pos) = orders.iter().position(|o| *o == next) { crate::set_opt(Opt::PowerOrder, pos as u32); relook(true); }
            }).hint(t!("Нажмите кнопку, чтобы сдвинуть", "Click to move right", ar: "انقر للنقل إلى اليمين", zh: "点击向右移动", tw: "按一下向右移動", es: "Clic para mover a la derecha", ja: "クリックで右へ移動", pt: "Clique para mover à direita", uk: "Натисніть, щоб зсунути праворуч", fr: "Cliquez pour déplacer à droite", de: "Klicken, um nach rechts zu verschieben", tr: "Sağa taşımak için tıklayın", it: "Fai clic per spostare a destra"))
        },
        toggle(t!("Подтверждать действия питания", "Confirm power actions", ja: "電源操作を確認する", pt: "Confirmar ações de energia", zh: "确认电源操作", cs: "Potvrzovat akce napájení", es: "Confirmar acciones de energía", de: "Energieaktionen bestätigen", fr: "Confirmer les actions d’alimentation", tr: "Güç işlemlerini onayla", tw: "確認電源操作", ko: "전원 작업 확인", uk: "Підтверджувати дії живлення", it: "Conferma le azioni di alimentazione"), crate::power_confirm(), || flip(Opt::NoPowerConfirm)).hint(t!("Спрашивать перед выключением, перезагрузкой, сном и гибернацией", "Ask before shut down, restart, sleep, and hibernate", ja: "シャットダウン、再起動、スリープ、休止状態の前に確認します", pt: "Perguntar antes de desligar, reiniciar, suspender e hibernar", zh: "在关机、重启、睡眠和休眠前询问", cs: "Ptát se před vypnutím, restartem, uspáním a hibernací", es: "Preguntar antes de apagar, reiniciar, suspender e hibernar", de: "Vor Herunterfahren, Neustart, Energiesparen und Ruhezustand fragen", fr: "Demander avant d’arrêter, redémarrer, mettre en veille ou en veille prolongée", tr: "Kapatma, yeniden başlatma, uyku ve hazırda bekletme öncesinde sor", tw: "在關機、重新啟動、睡眠和休眠前詢問", ko: "종료, 다시 시작, 절전 및 최대 절전 모드 전에 확인", uk: "Запитувати перед вимкненням, перезавантаженням, сном і гібернацією", it: "Chiedi prima di arrestare, riavviare, sospendere e ibernare")),
        toggle(t!("Баннер магазина модов в Пуске", "Mod store banner in Start", ar: "لافتة متجر الإضافات في قائمة ابدأ", ja: "スタートの MOD ストア バナー", pt: "Faixa da loja de mods no Iniciar", zh: "开始菜单里的模组商店横幅", es: "Banner de la tienda de mods en Inicio", de: "Mod-Store-Banner im Start", fr: "Bannière de la boutique de mods dans Démarrer", tr: "Başlat'ta mod mağazası afişi", tw: "「開始」功能表中的模組商店橫幅", ko: "시작 메뉴의 모드 스토어 배너", uk: "Банер крамниці модів у Пуску", it: "Banner dello store delle mod in Start"), crate::opt(Opt::NoStore) == 0, tb(|| flip(Opt::NoStore))),
        toggle(t!("Пуск плиткой, как в Windows 11", "Start as a grid, like Windows 11", ar: "قائمة ابدأ كشبكة، مثل Windows 11", ja: "スタートをグリッド表示 (Windows 11 風)", pt: "Iniciar em grade, como no Windows 11", zh: "开始菜单网格布局，如同 Windows 11", es: "Inicio en cuadrícula, como Windows 11", tw: "「開始」功能表以格狀顯示，如同 Windows 11", uk: "Пуск плиткою, як у Windows 11", fr: "Démarrer en grille, comme Windows 11", de: "Start als Raster, wie Windows 11", tr: "Windows 11 gibi ızgara biçiminde Başlat", it: "Start a griglia, come in Windows 11"), crate::opt(Opt::StartGrid) != 0, tb(|| flip(Opt::StartGrid))),
        toggle(t!("Двухколоночный Пуск, как в Windows 7", "Two-column Start, like Windows 7", ja: "2 列スタートメニュー (Windows 7 風)", pt: "Iniciar em duas colunas, como no Windows 7", zh: "双栏开始菜单，如同 Windows 7", es: "Inicio de dos columnas, como Windows 7", tw: "雙欄「開始」功能表，如同 Windows 7", ko: "Windows 7 스타일 2열 시작 메뉴", uk: "Двоколонковий Пуск, як у Windows 7", fr: "Démarrer en deux colonnes, comme Windows 7", de: "Zweispaltiges Startmenü, wie Windows 7", tr: "Windows 7 gibi iki sütunlu Başlat", it: "Start a due colonne, come in Windows 7"), crate::start_win7(), tb(|| { if !crate::win7() { flip(Opt::StartWin7); } })).hint(if crate::win7() { t!("включено стилем Windows 7", "on with the Windows 7 style", ja: "Windows 7 スタイルで有効", pt: "ativo com o estilo Windows 7", zh: "Windows 7 风格下已启用", es: "activo con el estilo Windows 7", tw: "Windows 7 風格下已啟用", ko: "Windows 7 스타일에서 켜짐", uk: "увімкнено стилем Windows 7", fr: "activé avec le style Windows 7", de: "im Windows-7-Stil aktiv", tr: "Windows 7 stiliyle etkin", it: "attivo con lo stile Windows 7") } else { "" }),
        choice(t!("Недавние приложения в Пуске", "Recent apps in Start", ar: "التطبيقات الحديثة في قائمة ابدأ", zh: "开始菜单的最近应用", es: "Aplicaciones recientes en Inicio", tw: "開始功能表的最近應用程式", uk: "Нещодавні програми в Пуску", fr: "Applications récentes dans Démarrer", de: "Zuletzt verwendete Apps im Start", tr: "Başlat'ta son kullanılan uygulamalar", it: "App recenti in Start"), &[
            (crate::StartRecentLayout::Off, t!("Выкл", "Off", ar: "إيقاف", zh: "关闭", es: "Desactivado", tw: "關閉", uk: "Вимк", fr: "Désactivé", de: "Aus", tr: "Kapalı", it: "Disattivato").into()),
            (crate::StartRecentLayout::Horizontal, t!("Значки в ряд", "Horizontal icons", ar: "أيقونات أفقية", zh: "横排图标", es: "Iconos horizontales", tw: "橫排圖示", uk: "Значки в ряд", fr: "Icônes en ligne", de: "Symbole nebeneinander", tr: "Yatay simgeler", it: "Icone orizzontali").into()),
            (crate::StartRecentLayout::Vertical, t!("Список", "Vertical list", ar: "قائمة عمودية", zh: "竖排列表", es: "Lista vertical", tw: "直向清單", uk: "Список", fr: "Liste verticale", de: "Senkrechte Liste", tr: "Dikey liste", it: "Elenco verticale").into()),
        ], crate::start_recent_layout(), crate::fly::set_windows_recent_layout)
            .hint(t!("Только приложения из этого меню. История очищается при выключении настройки или выходе панели.", "Only apps opened from this Start menu. Off or exiting the bar clears this session's history.", ar: "التطبيقات المفتوحة من قائمة ابدأ هذه فقط. إيقاف هذا أو الخروج من الشريط يمسح محفوظات هذه الجلسة.", zh: "仅记录从此开始菜单打开的应用。关闭此设置或退出任务栏会清空本次记录。", es: "Solo las aplicaciones abiertas desde este menú Inicio. Al desactivarlo o salir de la barra se borra el historial de esta sesión.", tw: "僅記錄從此開始功能表開啟的應用程式。關閉此設定或結束工作列會清除這次的記錄。", uk: "Лише програми з цього меню «Пуск». Історія очищується після вимкнення параметра або виходу з панелі.", fr: "Seulement les applications ouvertes depuis ce menu Démarrer. Désactiver ou quitter la barre efface l’historique de la session.", de: "Nur Apps, die über dieses Startmenü geöffnet wurden. Ausschalten oder Beenden der Leiste löscht den Verlauf der Sitzung.", tr: "Yalnızca bu Başlat menüsünden açılan uygulamalar. Kapatmak veya çubuktan çıkmak bu oturumun geçmişini siler.", it: "Solo le app aperte da questo menu Start. Disattivando l'opzione o chiudendo la barra si cancella la cronologia di questa sessione.")),
        // off: every shortcut of the Start menu folders, manuals and uninstallers too, as before
        toggle(t!("Список приложений как в Пуске Windows", "App list like Windows' Start", ar: "قائمة تطبيقات مثل قائمة ابدأ في Windows", ja: "Windows のスタートと同じアプリ一覧", pt: "Lista de apps como no Iniciar do Windows", zh: "应用列表与 Windows 开始菜单一致", es: "Lista de aplicaciones como en el Inicio de Windows", de: "App-Liste wie im Windows-Start", fr: "Liste d’applications comme dans Démarrer de Windows", tr: "Windows Başlat'taki gibi uygulama listesi", tw: "應用程式清單與 Windows 開始功能表一致", ko: "Windows 시작 메뉴와 같은 앱 목록", uk: "Список програм як у меню «Пуск» Windows", it: "Elenco delle app come nello Start di Windows"), crate::opt(Opt::StartAll) == 0, tb(|| {
            flip(Opt::StartAll);
            crate::shared::spawn(crate::fly::load_apps); // the list follows at once
        })),
        head(t!("Системный трей", "System tray", ar: "منطقة إعلام النظام", zh: "系统托盘", tw: "系統匣", es: "Bandeja del sistema", ja: "システム トレイ", pt: "Bandeja do sistema", uk: "Системний трей", fr: "Zone de notification", de: "Infobereich", tr: "Sistem tepsisi", it: "Area di notifica")),
        toggle(t!("Число непрочитанных у Discord", "Discord's unread count", ar: "عدد غير المقروء في Discord", ja: "Discord の未読数", pt: "Contagem de não lidas do Discord", zh: "Discord 未读数", es: "Contador de no leídos de Discord", tw: "Discord 未讀數", uk: "Кількість непрочитаних у Discord", fr: "Messages non lus de Discord", de: "Ungelesene Discord-Nachrichten", tr: "Discord'un okunmamış sayısı", it: "Contatore dei messaggi non letti di Discord"), crate::opt(Opt::NoDiscordCount) == 0, tb(|| flip(Opt::NoDiscordCount))),
        toggle(t!("Сенсорная клавиатура", "Touch keyboard", ar: "لوحة مفاتيح اللمس", ja: "タッチ キーボード", pt: "Teclado virtual", zh: "触摸键盘", es: "Teclado táctil", de: "Touchtastatur", fr: "Clavier tactile", tr: "Dokunmatik klavye", tw: "觸控式鍵盤", ko: "터치 키보드", uk: "Сенсорна клавіатура", it: "Tastiera virtuale"), crate::opt(Opt::Keyboard) != 0, tb(|| flip(Opt::Keyboard))),
        toggle(t!("Раскладка клавиатуры (РУС, ENG…)", "Keyboard layout label (ENG, DEU…)", ar: "تسمية تخطيط لوحة المفاتيح (ENG، DEU…)", ja: "キーボード レイアウトの表示 (ENG、DEU…)", pt: "Indicador do layout do teclado (POR, ENG…)", zh: "键盘布局标识（中、ENG…）", es: "Indicador de distribución del teclado (ESP, ENG…)", de: "Tastaturlayout-Anzeige (DEU, ENG…)", fr: "Indicateur de disposition du clavier (FRA, ENG…)", tr: "Klavye düzeni göstergesi (TUR, ENG…)", tw: "鍵盤配置標示 (中、ENG…)", ko: "키보드 레이아웃 표시 (한, ENG…)", uk: "Розкладка клавіатури (УКР, ENG…)", it: "Etichetta del layout di tastiera (ENG, DEU…)"), crate::opt(Opt::NoLang) == 0, tb(|| flip(Opt::NoLang))),
        toggle(t!("Значок сети", "Network icon", ar: "أيقونة الشبكة", ja: "ネットワーク アイコン", pt: "Ícone de rede", zh: "网络图标", es: "Icono de red", de: "Netzwerksymbol", fr: "Icône réseau", tr: "Ağ simgesi", tw: "網路圖示", ko: "네트워크 아이콘", uk: "Значок мережі", it: "Icona della rete"), crate::opt(Opt::NoNet) == 0, tb(|| flip(Opt::NoNet))).hint(qhint),
        toggle(t!("Значок звука", "Sound icon", ar: "أيقونة الصوت", ja: "音量アイコン", pt: "Ícone de som", zh: "声音图标", es: "Icono de sonido", tw: "音效圖示", uk: "Значок звуку", fr: "Icône du son", de: "Lautsprechersymbol", tr: "Ses simgesi", it: "Icona dell'audio"), crate::opt(Opt::NoSound) == 0, tb(|| flip(Opt::NoSound))).hint(qhint),
        toggle(t!("Заряд подключённых устройств", "Connected device batteries", ar: "بطارية الأجهزة المتصلة", ja: "接続デバイスのバッテリー", pt: "Bateria de dispositivos conectados", zh: "已连接设备电量", es: "Batería de dispositivos conectados", de: "Akku verbundener Geräte", fr: "Batterie des appareils connectés", tr: "Bağlı cihaz pilleri", tw: "已連線裝置電量", ko: "연결된 장치 배터리", uk: "Заряд підключених пристроїв", it: "Batterie dei dispositivi connessi"), crate::opt(Opt::NoDeviceBattery) == 0, tb(|| flip(Opt::NoDeviceBattery))).hint(t!("мыши, наушники, клавиатуры, геймпады Bluetooth", "Bluetooth mice, headphones, keyboards, controllers", ar: "فأرات وسماعات ولوحات مفاتيح ووحدات تحكم Bluetooth", ja: "Bluetooth マウス、ヘッドホン、キーボード、コントローラー", pt: "mouses, fones, teclados e controles Bluetooth", zh: "蓝牙鼠标、耳机、键盘、手柄等", es: "ratones, auriculares, teclados y mandos Bluetooth", de: "Bluetooth-Mäuse, Kopfhörer, Tastaturen, Controller", fr: "souris, casques, claviers et manettes Bluetooth", tr: "Bluetooth fare, kulaklık, klavye ve kumandalar", tw: "藍牙滑鼠、耳機、鍵盤、手把等", ko: "Bluetooth 마우스, 헤드폰, 키보드, 컨트롤러", uk: "миші, навушники, клавіатури, геймпади Bluetooth", it: "Mouse, cuffie, tastiere e controller Bluetooth")),
        toggle(t!("Отдельные всплывающие панели звука и сети (Windows 10)", "Separate volume & network flyouts (Windows 10)", ja: "音量とネットワークのフライアウトを分離 (Windows 10)", pt: "Painéis separados de volume e rede (Windows 10)", zh: "分离音量和网络弹出面板（Windows 10 风格）", cs: "Oddělené panely hlasitosti a sítě (Windows 10)", es: "Paneles separados de volumen y red (Windows 10)", de: "Getrennte Lautstärke- und Netzwerk-Flyouts (Windows 10)", fr: "Panneaux séparés pour le volume et le réseau (Windows 10)", tr: "Ayrı ses ve ağ açılır panelleri (Windows 10)", tw: "分離音量與網路快顯面板（Windows 10 風格）", ko: "볼륨 및 네트워크 플라이아웃 분리 (Windows 10)", uk: "Окремі спливні панелі звуку та мережі (Windows 10)", it: "Riquadri separati per volume e rete (Windows 10)"), crate::opt(Opt::ClassicFlyouts) != 0, tb(|| flip(Opt::ClassicFlyouts))).hint(t!("Звук открывает компактный ползунок, сеть — Wi-Fi, батарея и Win+A — Быстрые параметры", "Volume opens a compact slider, network opens Wi-Fi, battery & Win+A open Quick settings", ja: "音量はコンパクトなスライダー、ネットワークは Wi-Fi、バッテリーと Win+A はクイック設定を開きます", pt: "Volume abre controle compacto, rede abre Wi-Fi, bateria e Win+A abrem Configurações rápidas", zh: "音量打开精简滑块，网络打开 Wi-Fi，电池与 Win+A 打开快速设置", cs: "Hlasitost otevře kompaktní posuvník, síť Wi-Fi, baterie a Win+A Rychlé nastavení", es: "Volumen abre un control compacto, red abre Wi-Fi, batería y Win+A abren Configuración rápida", de: "Ton öffnet kompakten Regler, Netzwerk öffnet WLAN, Akku & Win+A öffnen Schnelleinstellungen", fr: "Le son ouvre un curseur compact, le réseau ouvre le Wi-Fi, la batterie et Win+A ouvrent les Paramètres rapides", tr: "Ses kompakt kaydırıcıyı, ağ Wi-Fi'yi, pil ve Win+A Hızlı ayarları açar", tw: "音量開啟精簡滑桿，網路開啟 Wi-Fi，電池與 Win+A 開啟快速設定", ko: "볼륨은 간단한 슬라이더, 네트워크는 Wi-Fi, 배터리와 Win+A는 빠른 설정을 엽니다", uk: "Звук відкриває компактний повзунок, мережа — Wi-Fi, батарея та Win+A — Швидкі параметри", it: "Il volume apre un cursore compatto, la rete apre il Wi-Fi, la batteria e Win+A aprono le impostazioni rapide")),
        // Windows 10's "Always show all icons" is its default, Windows 11's per-icon choices seed the list instead
        toggle(t!("Все значки трея на панели", "Every tray icon on the bar", ar: "كل أيقونات منطقة الإعلام على الشريط", ja: "すべてのトレイ アイコンをバーに表示", pt: "Todos os ícones da bandeja na barra", zh: "所有托盘图标都显示在任务栏上", es: "Todos los iconos de la bandeja en la barra", tw: "在工作列上顯示所有系統匣圖示", uk: "Усі значки трею на панелі", fr: "Toutes les icônes de notification sur la barre", de: "Alle Infobereichsymbole in der Leiste", tr: "Tüm sistem tepsisi simgeleri çubukta", it: "Tutte le icone dell'area di notifica sulla barra"), st::tray_all(), tb(|| st::set_tray_all(!st::tray_all()))),
        // this window stays one right click on the bar away
        toggle(t!("Шестерёнка", "Settings gear", ar: "ترس الإعدادات", ja: "設定の歯車", pt: "Engrenagem", zh: "设置齿轮", es: "Engranaje de configuración", de: "Zahnrad für Einstellungen", fr: "Engrenage des paramètres", tr: "Ayar dişlisi", tw: "設定齒輪圖示", ko: "설정 톱니바퀴", uk: "Шестірня", it: "Ingranaggio delle impostazioni"), crate::opt(Opt::NoGear) == 0, tb(|| flip(Opt::NoGear))).hint(t!("эти настройки есть и по ПКМ на панели", "also on right-click on the bar", ar: "أيضًا عند النقر الأيمن على الشريط", ja: "バーの右クリックでも開けます", pt: "também no botão direito da barra", zh: "右键任务栏也可打开", es: "también con clic derecho en la barra", de: "auch per Rechtsklick auf die Leiste", fr: "également par clic droit sur la barre", tr: "çubuğun sağ tık menüsünde de var", tw: "在工作列上按右鍵也可開啟", ko: "작업 표시줄을 우클릭해도 열 수 있습니다", uk: "ці налаштування також є по ПКМ на панелі", it: "anche con il clic destro sulla barra")),
        toggle(t!("Корзина на панели", "Recycle Bin button", ar: "زر سلة المحذوفات", ja: "ごみ箱ボタン", pt: "Botão da Lixeira", zh: "回收站按钮", es: "Botón de la Papelera", de: "Papierkorb-Schaltfläche", fr: "Bouton Corbeille", tr: "Geri Dönüşüm Kutusu düğmesi", tw: "資源回收筒按鈕", ko: "휴지통 버튼", uk: "Кошик на панелі", it: "Pulsante Cestino"), crate::opt(Opt::RecycleBin) != 0, tb(|| flip(Opt::RecycleBin))),
        // the hide list is a text file: one exe name or icon GUID per line (#1214)
        Row::new(t!("Скрытые значки трея (текстовый файл)", "Hidden tray icons (text file)", ar: "أيقونات علبة النظام المخفية (ملف نصي)", ja: "非表示にするトレイ アイコン (テキスト ファイル)", pt: "Ícones da bandeja ocultos (arquivo de texto)", zh: "隐藏的托盘图标（文本文件）", es: "Iconos de bandeja ocultos (archivo de texto)", de: "Ausgeblendete Taskleistensymbole (Textdatei)", fr: "Icônes de la barre masquées (fichier texte)", tr: "Gizlenen tray simgeleri (metin dosyası)", tw: "隱藏的通知列圖示 (文字檔)", ko: "숨길 트레이 아이콘 (텍스트 파일)", uk: "Приховані значки трея (текстовий файл)", it: "Icone dell'area di notifica nascoste (file di testo)"), Kind::Action, |_| edit_hide_file()).hint(t!("по одному имени программы или GUID на строку", "one exe name or GUID per line", ar: "اسم exe واحد أو GUID في كل سطر", ja: "行ごとに 1 つの exe 名または GUID", pt: "um nome exe ou GUID por linha", zh: "每行一个程序名或 GUID", es: "un nombre exe o GUID por línea", de: "ein exe-Name oder eine GUID pro Zeile", fr: "un nom exe ou un GUID par ligne", tr: "satır başına bir exe adı veya GUID", tw: "每行一個程式名稱或 GUID", ko: "줄마다 exe 이름 또는 GUID 하나", uk: "по одній назві exe або GUID на рядок", it: "un nome di exe o un GUID per riga")),
        head(t!("Параметры", "Settings", ar: "الإعدادات", ja: "設定", pt: "Configurações", zh: "设置", es: "Configuración", de: "Einstellungen", fr: "Paramètres", tw: "設定", uk: "Параметри", it: "Impostazioni")),
        choice(t!("Пуск и клавиша Win открывают", "Start and the Win key open", ar: "قائمة ابدأ ومفتاح Win يفتحان", ja: "スタートと Win キーで開くもの", pt: "Iniciar e a tecla Win abrem", zh: "“开始”按钮和 Win 键打开", es: "Inicio y la tecla Win abren", de: "Start und die Win-Taste öffnen", fr: "Démarrer et la touche Win ouvrent", tr: "Başlat ve Win tuşu şunu açar", tw: "「開始」按鈕和 Win 鍵開啟", ko: "시작 버튼과 Win 키로 열기", uk: "Пуск і клавіша Win відкривають", it: "Start e il tasto Win aprono"),
            &[(false, t!("Пуск WinRust", "WinRust's Start", ar: "قائمة ابدأ في WinRust", ja: "WinRust のスタート", pt: "Iniciar do WinRust", zh: "WinRust 开始菜单", es: "Inicio de WinRust", de: "WinRust-Start", fr: "Démarrer de WinRust", tr: "WinRust Başlat", tw: "WinRust 開始功能表", ko: "WinRust 시작 메뉴", uk: "Пуск WinRust", it: "Lo Start di WinRust").to_string()), (true, t!("Другая программа…", "Another program…", ar: "برنامج آخر…", ja: "別のプログラム…", pt: "Outro programa…", zh: "其他程序…", es: "Otro programa…", de: "Anderes Programm…", fr: "Un autre programme…", tr: "Başka bir program…", tw: "其他程式…", ko: "다른 프로그램…", uk: "Інша програма…", it: "Un altro programma…").to_string())],
            program.is_some(), |other| {
                if !other {
                    crate::set_opt(Opt::StartProgram, 0);
                } else if let Some(exe) = unsafe { pick_file(WIN.get(), false, "*.exe\0*.exe\0", "exe", "") } {
                    crate::start_program::choose(&exe);
                }
            }).hint(program.map(|(exe, args)| format!("{exe} {args}")).unwrap_or_default()),
        choice(t!("Win+I открывает", "Win+I opens", ar: "Win+I يفتح", ja: "Win+I で開くもの", pt: "Win+I abre", zh: "Win+I 打开", es: "Win+I abre", de: "Win+I öffnet", fr: "Win+I ouvre", tw: "按下 Win+I 時開啟", uk: "Win+I відкриває", it: "Win+I apre"),
            &[(false, t!("Параметры WinRust", "WinRust Settings", ar: "إعدادات WinRust", tw: "WinRust 設定", uk: "Параметри WinRust", es: "Configuración de WinRust", fr: "Paramètres de WinRust", de: "WinRust-Einstellungen", tr: "WinRust Ayarları", it: "Impostazioni di WinRust").to_string()), (true, t!("Параметры Windows", "Windows Settings", ar: "إعدادات Windows", ja: "Windows の設定", pt: "Configurações do Windows", zh: "Windows 设置", es: "Configuración de Windows", de: "Windows-Einstellungen", fr: "Paramètres Windows", tw: "Windows 設定", uk: "Параметри Windows", it: "Impostazioni di Windows").to_string())],
            winrust_common::settings::native(), winrust_common::settings::set_native),
        choice(t!("Сочетание Win+D (рабочий стол)", "Show desktop shortcut (Win+D)", ar: "اختصار إظهار سطح المكتب (Win+D)", ja: "デスクトップの表示ショートカット (Win+D)", pt: "Atalho Mostrar área de trabalho (Win+D)", zh: "显示桌面快捷键 (Win+D)", cs: "Zkratka Zobrazit plochu (Win+D)", es: "Atajo Mostrar escritorio (Win+D)", de: "Tastenkürzel Desktop anzeigen (Win+D)", fr: "Raccourci Afficher le bureau (Win+D)", tr: "Masaüstünü göster kısayolu (Win+D)", tw: "顯示桌面快速鍵 (Win+D)", ko: "바탕 화면 보기 단축키 (Win+D)", uk: "Сполучення Win+D (робочий стіл)", it: "Scorciatoia Mostra desktop (Win+D)"),
            &[(false, t!("Все мониторы", "All monitors", ar: "كل الشاشات", ja: "すべてのモニター", pt: "Todos os monitores", zh: "所有显示器", cs: "Všechny monitory", es: "Todos los monitores", de: "Alle Monitore", fr: "Tous les écrans", tr: "Tüm monitörler", tw: "所有顯示器", ko: "모든 모니터", uk: "Усі монітори", it: "Tutti i monitor").to_string()), (true, t!("Только основной монитор", "Primary monitor only", ar: "الشاشة الأساسية فقط", ja: "メイン モニターのみ", pt: "Apenas o monitor principal", zh: "仅主显示器", cs: "Jen hlavní monitor", es: "Solo el monitor principal", de: "Nur Hauptmonitor", fr: "Écran principal uniquement", tr: "Yalnızca ana monitör", tw: "僅主要顯示器", ko: "주 모니터만", uk: "Лише основний монітор", it: "Solo monitor principale").to_string())],
            winrust_common::desktop::primary_only(), winrust_common::desktop::set_primary_only),
        head(t!("Виджеты", "Widgets", ar: "الأدوات المصغّرة", ja: "ウィジェット", pt: "Widgets", zh: "小组件", es: "Widgets", tr: "Araçlar", tw: "小工具", ko: "위젯", uk: "Віджети", fr: "Widgets", de: "Widgets", tr: "Pencere öğeleri", it: "Widget")),
        choice(t!("Загрузка процессора", "Processor load", ar: "حِمل المعالج", ja: "CPU 使用率", pt: "Uso do processador", zh: "处理器占用", es: "Carga del procesador", de: "Prozessorauslastung", fr: "Charge du processeur", tr: "İşlemci yükü", tw: "處理器使用率", ko: "CPU 사용량", uk: "Завантаження процесора", it: "Carico del processore"), &cpu, crate::opt(Opt::CpuWidget), |v| {
            crate::set_opt(Opt::CpuWidget, v); crate::widgets::poll(); relook(true);
        }),
        toggle(t!("Занятая память", "Memory in use", ar: "الذاكرة قيد الاستخدام", ja: "メモリ使用率", pt: "Memória em uso", zh: "内存占用", es: "Memoria en uso", de: "Belegter Arbeitsspeicher", fr: "Mémoire utilisée", tr: "Kullanılan bellek", tw: "記憶體使用率", ko: "메모리 사용량", uk: "Зайнята пам'ять", it: "Memoria in uso"), crate::opt(Opt::MemWidget) != 0, tb(|| {
            flip(Opt::MemWidget); crate::widgets::poll();
        })),
        toggle(t!("Загрузка видеокарты", "Graphics card load", ar: "حِمل بطاقة الرسومات", ja: "GPU 使用率", pt: "Uso da placa de vídeo", zh: "显卡占用", es: "Carga de la GPU", de: "GPU-Auslastung", fr: "Charge du GPU", tr: "Ekran kartı yükü", tw: "GPU 使用率", ko: "GPU 사용량", uk: "Завантаження відеокарти", it: "Carico della scheda grafica"), crate::opt(Opt::GpuWidget) != 0, tb(|| {
            flip(Opt::GpuWidget); crate::widgets::poll();
        })),
        choice(t!("Скорость сети", "Network speed", ar: "سرعة الشبكة", ja: "ネットワーク速度", pt: "Velocidade da rede", zh: "网速", es: "Velocidad de red", de: "Netzwerkgeschwindigkeit", fr: "Débit réseau", tr: "Ağ hızı", tw: "網路速度", ko: "네트워크 속도", uk: "Швидкість мережі", it: "Velocità della rete"), &[(0, cpu[0].1.clone()), (1, t!("Авто", "Auto", ja: "自動", pt: "Auto", zh: "自动", es: "Automático", de: "Auto", fr: "Auto", tr: "Otomatik", tw: "自動", ko: "자동", uk: "Авто", it: "Auto").into()), (2, "MB/s".into()), (3, "Mb/s".into())], match crate::opt(Opt::NetWidget) { 0 => 0, 2 => 2, 3 => 3, _ => 1 }, |v| {
            crate::set_opt(Opt::NetWidget, v); crate::widgets::poll(); crate::island::update(); relook(true);
        }),
        // compact: the two readings share one pill, CPU over RAM, instead of two pills of the row
        toggle(t!("CPU и RAM в одной кнопке", "Compact CPU and RAM", ar: "CPU وRAM مضغوطان", ja: "CPU と RAM を 1 枚に", pt: "CPU e RAM compactos", zh: "CPU 与 RAM 合并为一张卡片", es: "CPU y RAM compactos", de: "CPU und RAM kompakt", fr: "CPU et RAM compacts", tr: "Kompakt CPU ve RAM", tw: "CPU 與 RAM 合併為一張卡片", ko: "CPU·RAM 한 장으로", uk: "CPU і RAM в одній кнопці", it: "CPU e RAM compatte"), crate::opt(Opt::CompactStats) != 0, tb(|| {
            flip(Opt::CompactStats); crate::widgets::poll(); relook(true);
        })).hint(t!("одна кнопка: процессор над памятью", "one pill: the processor over the memory", ar: "كبسولة واحدة: المعالج فوق الذاكرة", ja: "1 枚に: CPU の上にメモリ", pt: "um cartão: CPU sobre a memória", zh: "一张卡片：处理器在上，内存在下", es: "una tarjeta: CPU sobre la memoria", de: "eine Karte: Prozessor über dem Speicher", fr: "une carte : CPU au-dessus de la mémoire", tr: "tek kart: işlemci belleğin üstünde", tw: "一張卡片：處理器在上，記憶體在下", ko: "한 장: CPU 위, 메모리 아래", uk: "одна кнопка: процесор над пам'яттю", it: "una sola pillola: il processore sopra la memoria")),
    ]);
    rows
}
