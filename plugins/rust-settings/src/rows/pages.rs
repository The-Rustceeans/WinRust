//! Hardware/storage About rows and static page definitions.

use super::*;

/// The processor model from the registry ("" when Windows does not say).
pub(crate) fn cpu_name() -> String {
    sys::string(HKEY_LOCAL_MACHINE, r"HARDWARE\DESCRIPTION\System\CentralProcessor\0", "ProcessorNameString").map(|s| s.trim().to_string()).unwrap_or_default()
}

/// RelationProcessorCore records among the relationships of a GetLogicalProcessorInformationEx buffer.
pub(crate) fn core_records(rels: &[i32]) -> u32 {
    rels.iter().filter(|&&r| r == RelationProcessorCore).count() as u32
}

/// Physical cores, counted from the RelationProcessorCore records (0 when the call fails).
pub(crate) fn cpu_cores() -> u32 {
    let mut len = 0u32;
    unsafe { GetLogicalProcessorInformationEx(RelationProcessorCore, std::ptr::null_mut(), &mut len) };
    if len == 0 {
        return 0;
    }
    let mut buf = vec![0u8; len as usize];
    if unsafe { GetLogicalProcessorInformationEx(RelationProcessorCore, buf.as_mut_ptr().cast(), &mut len) } == 0 {
        return 0;
    }
    // records are as long as their Size says, shorter than the struct (a core's is 48 bytes, the struct 80): read only the
    // Relationship and Size at the head of each, or the last core is lost
    let (mut rels, mut off) = (vec![], 0usize);
    let field = |o: usize| u32::from_le_bytes(buf[o..o + 4].try_into().unwrap());
    while off + 8 <= len as usize {
        let size = field(off + 4) as usize;
        if size < 8 || off + size > len as usize {
            break;
        }
        rels.push(field(off) as i32);
        off += size;
    }
    core_records(&rels)
}

/// Logical processors on the machine, across all processor groups (0 when the call fails).
pub(crate) fn logical_processors() -> u32 {
    use windows_sys::Win32::System::Threading::{ALL_PROCESSOR_GROUPS, GetActiveProcessorCount};
    unsafe { GetActiveProcessorCount(ALL_PROCESSOR_GROUPS) }
}

/// "Intel Core i7 (ядер: 8, логических процессоров: 16)"; a count the system did not give is left out.
pub(crate) fn cpu_text(name: &str, cores: u32, logical: u32) -> String {
    let name = if name.trim().is_empty() { "?" } else { name };
    match (cores, logical) {
        (0, 0) => name.to_string(),
        (c, 0) => tf!("{} (ядер: {})", "{} (cores: {})", ar: "{} (النوى: {})", ja: "{} (コア: {})", pt: "{} (núcleos: {})", zh: "{}（核心：{}）", es: "{} (núcleos: {})", de: "{} (Kerne: {})", fr: "{} (cœurs : {})", tr: "{} (çekirdek: {})", tw: "{}（核心：{}）", uk: "{} (ядер: {})", it: "{} (core: {})", name, c),
        (0, l) => tf!("{} (логических процессоров: {})", "{} (logical processors: {})", ar: "{} (المعالجات المنطقية: {})", ja: "{} (論理プロセッサ: {})", pt: "{} (processadores lógicos: {})", zh: "{}（逻辑处理器：{}）", es: "{} (procesadores lógicos: {})", de: "{} (logische Prozessoren: {})", fr: "{} (processeurs logiques : {})", tr: "{} (mantıksal işlemci: {})", tw: "{}（邏輯處理器：{}）", uk: "{} (логічних процесорів: {})", it: "{} (processori logici: {})", name, l),
        (c, l) => tf!("{} (ядер: {}, логических процессоров: {})", "{} (cores: {}, logical processors: {})", ar: "{} (النوى: {}، المعالجات المنطقية: {})", ja: "{} (コア: {}、論理プロセッサ: {})", pt: "{} (núcleos: {}, processadores lógicos: {})", zh: "{}（核心：{}，逻辑处理器：{}）", es: "{} (núcleos: {}, procesadores lógicos: {})", de: "{} (Kerne: {}, logische Prozessoren: {})", fr: "{} (cœurs : {}, processeurs logiques : {})", tr: "{} (çekirdek: {}, mantıksal işlemci: {})", tw: "{}（核心：{}，邏輯處理器：{}）", uk: "{} (ядер: {}, логічних процесорів: {})", it: "{} (core: {}, processori logici: {})", name, c, l),
    }
}

/// "Диск C:", the name of a drive's row (System and About).
pub(super) fn drive_name(l: char) -> String {
    tf!("Диск {}:", "Drive {}:", ar: "محرك الأقراص {}:", ja: "ドライブ {}:", pt: "Unidade {}:", zh: "驱动器 {}:", es: "Unidad {}:", de: "Laufwerk {}:", fr: "Lecteur {}\u{00a0}:", tr: "Sürücü {}:", tw: "磁碟機 {}:", uk: "Диск {}:", it: "Unità {}:", l)
}

/// "300.0 GB из 500.0 GB занято" for one fixed drive.
pub(crate) fn drive_used(free: u64, total: u64) -> String {
    drive_used_text(&power::size(total.saturating_sub(free)), &power::size(total))
}

pub(crate) fn drive_used_text(used: &str, total: &str) -> String {
    tf!("{} из {} занято", "{} of {} used", ar: "{} من {} مستخدم", ja: "{1} 中 {0} を使用", pt: "{} de {} usado", zh: "已用 {} / 共 {}", es: "{} de {} en uso", de: "{} von {} belegt", fr: "{} sur {} utilisés", tr: "{} dolu / {} toplam", tw: "已用 {} / 共 {}", uk: "{} із {} зайнято", it: "{} di {} usati", used, total)
}

/// The Storage section of About: one row per fixed drive with how much of it is used.
pub(crate) fn about_storage_rows() -> Vec<Row> {
    let drives = power::drives();
    if drives.is_empty() {
        return vec![];
    }
    let mut rows = vec![Row::Header(t!("Хранилище", "Storage", ar: "التخزين", ja: "ストレージ", pt: "Armazenamento", zh: "存储", es: "Almacenamiento", de: "Speicher", fr: "Stockage", tr: "Depolama", tw: "儲存空間", uk: "Сховище", it: "Archiviazione").into())];
    rows.extend(drives.into_iter().map(|(l, free, total)| Row::Info(drive_name(l), drive_used(free, total))));
    rows
}

pub(crate) fn pages() -> Vec<Page> {
    pages_for(|_| true)
}

/// Every page with its title; the rows only of those `build` asks for: reading all of them was a third of the start.
pub(crate) fn pages_for(build: impl Fn(usize) -> bool) -> Vec<Page> {
    let rows = |i: usize, read: &dyn Fn() -> Vec<Row>| if build(i) { read() } else { vec![] };
    let reg = |n| sys::string(HKEY_LOCAL_MACHINE, NT, n).unwrap_or_default();
    let build: u32 = reg("CurrentBuild").parse().unwrap_or(0);
    let mut mem: MEMORYSTATUSEX = unsafe { std::mem::zeroed() };
    mem.dwLength = size_of::<MEMORYSTATUSEX>() as u32;
    let ram = if unsafe { GlobalMemoryStatusEx(&mut mem) } != 0 { gb(mem.ullTotalPhys) } else { "?".into() };
    let cpu = cpu_text(&cpu_name(), cpu_cores(), logical_processors());
    let head = |s: &str| Row::Header(s.into());
    vec![
        Page { title: t!("Экран", "Display", ja: "ディスプレイ", pt: "Tela", zh: "显示器", es: "Pantalla", de: "Bildschirm", fr: "Écran", tr: "Ekran", tw: "顯示器", ko: "디스플레이", uk: "Екран", ar: "العرض", it: "Schermo").into(), rows: rows(0, &display_rows) },
        Page { title: t!("Звук", "Sound", ja: "サウンド", pt: "Som", zh: "声音", es: "Sonido", fr: "Son", tr: "Ses", tw: "音效", ko: "소리", uk: "Звук", ar: "الصوت", it: "Audio").into(), rows: rows(1, &sound_rows) },
        Page { title: t!("Питание и диски", "Power & storage", ja: "電源とストレージ", pt: "Energia e armazenamento", zh: "电源和存储", es: "Energía y almacenamiento", de: "Energie und Speicher", fr: "Alimentation et stockage", tr: "Güç ve depolama", tw: "電源與儲存空間", ko: "전원 및 저장소", uk: "Живлення та диски", ar: "الطاقة والتخزين", it: "Alimentazione e archiviazione").into(), rows: rows(2, &power_rows) },
        Page { title: t!("Сеть", "Network", ja: "ネットワーク", pt: "Rede", zh: "网络", es: "Red", de: "Netzwerk", fr: "Réseau", tr: "Ağ", tw: "網路", ko: "네트워크", uk: "Мережа", ar: "الشبكة", it: "Rete").into(), rows: rows(NET_PAGE, &network_rows) },
        Page { title: "Bluetooth".into(), rows: rows(BT_PAGE, &bt_rows) },
        Page { title: t!("Приложения", "Apps", ja: "アプリ", pt: "Apps", zh: "应用", es: "Aplicaciones", fr: "Applications", tr: "Uygulamalar", tw: "應用程式", ko: "앱", uk: "Програми", ar: "التطبيقات", it: "App").into(), rows: vec![] }, // read when the page opens
        Page { title: t!("Приложения по умолчанию", "Default apps", ja: "既定のアプリ", pt: "Aplicativos padrão", zh: "默认应用", es: "Aplicaciones predeterminadas", de: "Standard-Apps", fr: "Applications par défaut", tr: "Varsayılan uygulamalar", tw: "預設應用程式", ko: "기본 앱", uk: "Програми за замовчуванням", ar: "التطبيقات الافتراضية", it: "App predefinite").into(), rows: vec![] }, // read live
        Page { title: t!("Центр обновления", "Windows Update", ja: "Windows Update", pt: "Windows Update", zh: "Windows 更新", es: "Windows Update", ko: "Windows 업데이트", tw: "Windows Update", uk: "Центр оновлення", ar: "Windows Update", fr: "Windows Update", de: "Windows Update", tr: "Windows Update", it: "Windows Update").into(), rows: rows(WU_PAGE, &wu_rows) },
        Page {
            title: t!("Персонализация", "Personalization", ja: "個人用設定", pt: "Personalização", zh: "个性化", es: "Personalización", de: "Personalisierung", fr: "Personnalisation", tr: "Kişiselleştirme", tw: "個人化", ko: "개인 설정", uk: "Персоналізація", ar: "التخصيص", it: "Personalizzazione").into(),
            rows: rows(PERSONAL_PAGE, &|| {
                let mut rows = vec![head(t!("Стиль WinRust", "WinRust style", ja: "WinRust のスタイル", pt: "Estilo WinRust", zh: "WinRust 风格", es: "Estilo WinRust", de: "WinRust-Stil", fr: "Style WinRust", tr: "WinRust stili", tw: "WinRust 風格", ko: "WinRust 스타일", uk: "Стиль WinRust", ar: "نمط WinRust", it: "Stile WinRust"))];
                rows.extend((0..look::GALLERY_SLOTS).map(Row::Styles));
                rows.push(head(t!("Свои цвета", "Your colors", ar: "ألوانك", ja: "カスタム カラー", pt: "Suas cores", zh: "自定义颜色", es: "Tus colores", de: "Eigene Farben", fr: "Vos couleurs", tr: "Renkleriniz", tw: "自訂色彩", ko: "사용자 색상", uk: "Власні кольори", it: "I tuoi colori")));
                rows.extend((0..2).map(Row::Swatches));
                rows.push(Row::Item(t!("Вернуть цвета темы", "Back to the theme's colors", ar: "العودة إلى ألوان السمة", ja: "テーマの色に戻す", pt: "Voltar às cores do tema", zh: "恢复主题颜色", es: "Volver a los colores del tema", de: "Zurück zu den Farben des Designs", fr: "Rétablir les couleurs du thème", tr: "Temanın renklerine dön", tw: "還原為佈景主題色彩", ko: "테마 색상으로 되돌리기", uk: "Повернути кольори теми", it: "Torna ai colori del tema").into(), String::new(), Cmd::ResetColors));
                rows.extend(look::personal_rows());
                rows.push(head(t!("Окна", "Windows", ja: "ウィンドウ", pt: "Janelas", zh: "窗口", es: "Ventanas", de: "Fenster", fr: "Fenêtres", tr: "Pencereler", tw: "視窗", ko: "창", uk: "Вікна", it: "Finestre")));
                rows.push(topbar_opts::tiler::row());
                rows.extend([
                head(t!("Оформление", "Appearance", ar: "المظهر", ja: "外観", pt: "Aparência", zh: "外观", es: "Apariencia", de: "Darstellung", fr: "Apparence", tr: "Görünüm", tw: "外觀", ko: "모양", uk: "Оформлення", it: "Aspetto")),
                toggle_row(t!("Тёмная тема для приложений", "Dark theme for apps", ar: "السمة الداكنة للتطبيقات", ja: "アプリのダーク テーマ", pt: "Tema escuro para apps", zh: "应用深色主题", es: "Tema oscuro para las aplicaciones", de: "Dunkles Design für Apps", fr: "Thème sombre pour les applications", tr: "Uygulamalar için koyu tema", tw: "應用程式深色主題", ko: "앱에 어두운 테마 사용", uk: "Темна тема для програм", it: "Tema scuro per le app"), PERSONALIZE, "AppsUseLightTheme", 0, 1),
                toggle_row(t!("Тёмная тема для системы", "Dark theme for the system", ar: "السمة الداكنة للنظام", ja: "システムのダーク テーマ", pt: "Tema escuro para o sistema", zh: "系统深色主题", es: "Tema oscuro para el sistema", de: "Dunkles Design für das System", fr: "Thème sombre pour le système", tr: "Sistem için koyu tema", tw: "系統深色主題", ko: "시스템에 어두운 테마 사용", uk: "Темна тема для системи", it: "Tema scuro per il sistema"), PERSONALIZE, "SystemUsesLightTheme", 0, 1),
                toggle_row(t!("Эффекты прозрачности", "Transparency effects", ar: "تأثيرات الشفافية", ja: "透明効果", pt: "Efeitos de transparência", zh: "透明效果", es: "Efectos de transparencia", de: "Transparenzeffekte", fr: "Effets de transparence", tr: "Saydamlık efektleri", tw: "透明效果", ko: "투명 효과", uk: "Ефекти прозорості", it: "Effetti di trasparenza"), PERSONALIZE, "EnableTransparency", 1, 1),
                toggle_row(t!("Акцентный цвет на заголовках окон", "Accent color on title bars", ar: "لون التمييز على أشرطة العناوين", ja: "タイトル バーにアクセント カラーを表示", pt: "Cor de destaque nas barras de título", zh: "标题栏上的强调色", es: "Color de énfasis en las barras de título", de: "Akzentfarbe auf Titelleisten", fr: "Couleur d’accentuation des barres de titre", tr: "Başlık çubuklarında vurgu rengi", tw: "標題列上的輔色", uk: "Колір акценту на заголовках вікон", it: "Colore principale sulle barre del titolo"), r"Software\Microsoft\Windows\DWM", "ColorPrevalence", 1, 0),
                Row::Item(t!("Шрифт интерфейса…", "UI font…", ar: "خط واجهة المستخدم…", ja: "UI フォント…", pt: "Fonte da interface…", zh: "界面字体…", es: "Fuente de la interfaz…", de: "UI-Schriftart …", fr: "Police de l’interface…", tr: "Arayüz yazı tipi…", tw: "介面字型…", ko: "UI 글꼴…", uk: "Шрифт інтерфейсу…", it: "Carattere dell'interfaccia…").into(), winrust_common::style::ui_face().to_string(), Cmd::UiFont),
                Row::Item(t!("Сбросить шрифт интерфейса", "Reset UI font", ar: "إعادة تعيين خط واجهة المستخدم", ja: "UI フォントをリセット", pt: "Redefinir fonte da interface", zh: "重置界面字体", es: "Restablecer fuente de la interfaz", de: "UI-Schriftart zurücksetzen", fr: "Réinitialiser la police de l’interface", tr: "Arayüz yazı tipini sıfırla", tw: "重設介面字型", ko: "UI 글꼴 재설정", uk: "Скинути шрифт інтерфейсу", it: "Reimposta carattere dell'interfaccia").into(), t!("По умолчанию", "Default", ar: "افتراضي", zh: "默认", es: "Predeterminado", tw: "預設", uk: "За замовчуванням", fr: "Par défaut", de: "Standard", tr: "Varsayılan", it: "Predefinito").into(), Cmd::ResetUiFont),
                    head(t!("Язык", "Language", ar: "اللغة", ja: "言語", pt: "Idioma", zh: "语言", es: "Idioma", de: "Sprache", fr: "Langue", tr: "Dil", tw: "語言", ko: "언어", uk: "Мова", it: "Lingua")),
                Row::Cycle(t!("Язык интерфейса", "Interface language", ar: "لغة الواجهة", ja: "表示言語", pt: "Idioma da interface", zh: "界面语言", es: "Idioma de la interfaz", de: "Sprache der Oberfläche", fr: "Langue de l’interface", tr: "Arayüz dili", tw: "介面語言", ko: "인터페이스 언어", uk: "Мова інтерфейсу", it: "Lingua dell'interfaccia").into(), lang_text, Op::UiLang),
                ]);
                rows
            }),
        },
        Page {
            title: t!("Обои", "Wallpapers", ar: "الخلفيات", ja: "壁紙", pt: "Papéis de parede", zh: "壁纸", es: "Fondos", de: "Hintergründe", fr: "Fonds d’écran", tr: "Duvar kâğıtları", tw: "桌布", ko: "배경 화면", uk: "Шпалери", it: "Sfondi").into(),
            rows: rows(WALL_PAGE, &|| {
                let mut rows = vec![head(t!("Фон рабочего стола", "Desktop background", ar: "خلفية سطح المكتب", ja: "デスクトップの背景", pt: "Plano de fundo", zh: "桌面背景", es: "Fondo de escritorio", de: "Desktophintergrund", fr: "Arrière-plan du bureau", tr: "Masaüstü arka planı", tw: "桌面背景", ko: "바탕 화면 배경", uk: "Тло робочого стола", it: "Sfondo del desktop"))];
            rows.extend((0..4).map(Row::Preview));
            rows.extend(backdrop::row());
            rows.extend([
                Row::Item(t!("Выбрать картинку…", "Choose a picture…", ar: "اختيار صورة…", ja: "画像を選択…", pt: "Escolher imagem…", zh: "选择图片…", es: "Elegir una imagen…", de: "Bild auswählen …", fr: "Choisir une image…", tr: "Bir resim seç…", tw: "選擇圖片…", ko: "사진 선택…", uk: "Вибрати зображення…", it: "Scegli un'immagine…").into(), String::new(), Cmd::Wallpaper),
                Row::Cycle(t!("Сплошной цвет…", "Solid color…", ar: "لون ثابت…", ja: "単色…", pt: "Cor sólida…", zh: "纯色…", es: "Color sólido…", de: "Volltonfarbe …", fr: "Couleur unie…", tr: "Düz renk…", tw: "純色…", ko: "단색…", uk: "Суцільний колір…", it: "Tinta unita…").into(), wall::color_text, Op::DeskColor),
            ]);
            rows.extend(wall::link::rows());
            rows.extend(wall::lock::rows());
                rows.extend(live::rows());
                rows
            }),
        },
        Page { title: t!("Панель задач", "Topbar", ar: "Topbar", ja: "トップバー", pt: "Topbar", zh: "任务栏", es: "Barra superior", de: "Topbar", fr: "Barre supérieure", tr: "Üst çubuk", tw: "工作列", ko: "상단 표시줄", uk: "Панель завдань", it: "Topbar").into(), rows: rows(TOPBAR_PAGE, &topbar_opts::rows) },
        Page { title: t!("Меню правой кнопки", "Right-click menu", ar: "قائمة النقر بزر الماوس الأيمن", ja: "右クリック メニュー", pt: "Menu do botão direito", zh: "右键菜单", es: "Menú contextual", de: "Kontextmenü", fr: "Menu contextuel", tr: "Sağ tık menüsü", tw: "右鍵選單", ko: "마우스 오른쪽 버튼 메뉴", uk: "Меню правої кнопки", it: "Menu del tasto destro").into(), rows: rows(MENU_PAGE, &menu_rows) },
        Page { title: t!("Безопасность", "Security", ar: "الأمان", ja: "セキュリティ", pt: "Segurança", zh: "安全", es: "Seguridad", de: "Sicherheit", fr: "Sécurité", tr: "Güvenlik", tw: "安全性", ko: "보안", uk: "Безпека", it: "Sicurezza").into(), rows: rows(SECURITY_PAGE, &security::rows) },
        Page { title: t!("Горячие клавиши", "Shortcuts", ar: "الاختصارات", ja: "ショートカット", pt: "Atalhos", zh: "快捷键", es: "Atajos", tw: "快速鍵", uk: "Гарячі клавіші", fr: "Raccourcis", de: "Tastenkürzel", tr: "Kısayollar", it: "Scorciatoie").into(), rows: rows(SHORTCUTS_PAGE, &shortcuts_rows) },
        Page { title: t!("Обновления WinRust", "WinRust Updates", ar: "تحديثات WinRust", ja: "WinRust 更新", pt: "Atualizações do WinRust", zh: "WinRust 更新", es: "Actualizaciones de WinRust", de: "WinRust-Updates", fr: "Mises à jour WinRust", tr: "WinRust Güncellemeleri", tw: "WinRust 更新", ko: "WinRust 업데이트", uk: "Оновлення WinRust", it: "Aggiornamenti di WinRust").into(), rows: rows(WINRUST_UPDATE_PAGE, &winrust_update_rows) },
        Page {
            title: t!("О системе", "About", ja: "バージョン情報", pt: "Sobre", zh: "关于", es: "Acerca de", de: "Info", fr: "À propos", tr: "Hakkında", tw: "關於", ko: "정보", uk: "Про систему", ar: "حول", it: "Informazioni").into(),
            rows: rows(ABOUT_PAGE, &|| {
                let mut rows = vec![
                    head(t!("Устройство", "Device", ja: "デバイス", pt: "Dispositivo", zh: "设备", es: "Dispositivo", de: "Gerät", fr: "Appareil", tr: "Aygıt", tw: "裝置", uk: "Пристрій", ar: "الجهاز", it: "Dispositivo")),
                    Row::Info(t!("Имя компьютера", "Computer name", ja: "コンピューター名", pt: "Nome do computador", zh: "计算机名", es: "Nombre del equipo", de: "Computername", fr: "Nom de l’ordinateur", tr: "Bilgisayar adı", tw: "電腦名稱", uk: "Ім'я комп'ютера", ar: "اسم الكمبيوتر", it: "Nome del computer").into(), std::env::var("COMPUTERNAME").unwrap_or_default()),
                    Row::Info(t!("Процессор", "Processor", ja: "プロセッサ", pt: "Processador", zh: "处理器", es: "Procesador", de: "Prozessor", fr: "Processeur", tr: "İşlemci", tw: "處理器", uk: "Процесор", ar: "المعالج", it: "Processore").into(), cpu.clone()),
                    Row::Info(t!("Оперативная память", "Memory", ja: "メモリ", pt: "Memória", zh: "内存", es: "Memoria", de: "Arbeitsspeicher", fr: "Mémoire", tr: "Bellek", tw: "記憶體", uk: "Оперативна пам'ять", ar: "الذاكرة", it: "Memoria").into(), ram.clone()),
                ];
                rows.extend(about_storage_rows());
                rows.extend([
                    head("Windows"),
                    Row::Info(t!("Выпуск", "Edition", ar: "الطبعة", ja: "エディション", pt: "Edição", zh: "发行版", es: "Edición", fr: "Édition", tr: "Sürüm", tw: "發行版本", uk: "Випуск", it: "Edizione").into(), os_name(&reg("ProductName"), build)),
                    Row::Info(t!("Версия", "Version", ar: "الإصدار", ja: "バージョン", pt: "Versão", zh: "版本", es: "Versión", tr: "Versiyon", tw: "版本", uk: "Версія", fr: "Version", de: "Version", tr: "Sürüm", it: "Versione").into(), reg("DisplayVersion")),
                    Row::Info(t!("Сборка", "Build", ar: "البنية", ja: "ビルド", pt: "Compilação", zh: "内部版本", es: "Compilación", fr: "Numéro de build", tr: "Derleme", tw: "組建", uk: "Збірка", it: "Build").into(), reg("CurrentBuild")),
                    head("WinRust"),
                    Row::Info(t!("Версия", "Version", ar: "الإصدار", ja: "バージョン", pt: "Versão", zh: "版本", es: "Versión", tr: "Versiyon", tw: "版本", uk: "Версія", fr: "Version", de: "Version", tr: "Sürüm", it: "Versione").into(), winrust_version()),
                    // About keeps installed version visible; update controls live on the WinRust Updates page.
                ]);
                rows
            }),
        },
    ]
}

/// The topbar is installed: only it reads the list of displays without a taskbar and exposes its page.
pub(crate) fn topbar_installed() -> bool {
    std::path::PathBuf::from(std::env::var("ProgramFiles").unwrap_or_else(|_| r"C:\Program Files".into())).join(r"topbar\topbar.exe").is_file()
}

pub(crate) fn page_visible_with(page: usize, has_topbar: bool) -> bool {
    page != TOPBAR_PAGE || has_topbar
}

pub(crate) fn page_visible(page: usize) -> bool {
    page_visible_with(page, topbar_installed())
}
