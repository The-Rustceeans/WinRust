//! Tool and action catalog, default bindings, table parsing/formatting, and conflict checks.
use super::{MOD_ALT, MOD_CONTROL, MOD_SHIFT, MOD_WIN, Shortcut, sc};
use crate::t;
use std::path::PathBuf;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tool {
    Search,
    Topbar,
    Explorer,
    TaskMgr,
    PhotoView,
    WizTree,
}

pub const TOOLS: [Tool; 6] = [Tool::Search, Tool::Topbar, Tool::Explorer, Tool::TaskMgr, Tool::PhotoView, Tool::WizTree];

pub(crate) fn program_file(rel: &str) -> PathBuf {
    PathBuf::from(crate::launch::program_files_dir()).join(rel)
}

pub(crate) fn pf(rel: &str) -> bool {
    program_file(rel).is_file()
}

fn user_bin(exe: &str) -> bool {
    std::env::var_os("LOCALAPPDATA").is_some_and(|p| PathBuf::from(p).join(r"plugin-launcher\bin").join(exe).is_file())
}

impl Tool {
    pub fn id(self) -> &'static str {
        match self {
            Tool::Search => "rust-search",
            Tool::Topbar => "topbar",
            Tool::Explorer => "rust-explorer",
            Tool::TaskMgr => "rtaskmgr-win32",
            Tool::PhotoView => "photoview",
            Tool::WizTree => "wiztree",
        }
    }
    pub fn from_id(s: &str) -> Option<Tool> {
        TOOLS.into_iter().find(|t| t.id().eq_ignore_ascii_case(s.trim()))
    }
    pub fn name(self) -> &'static str {
        match self {
            Tool::Search => t!("Поиск (rust-search)", "Search (rust-search)", ar: "البحث (rust-search)", ja: "検索 (rust-search)", pt: "Pesquisa (rust-search)", zh: "文件搜索 (rust-search)", es: "Búsqueda (rust-search)", tw: "檔案搜尋 (rust-search)", uk: "Пошук (rust-search)", fr: "Recherche (rust-search)", de: "Suche (rust-search)", tr: "Arama (rust-search)", it: "Ricerca (rust-search)"),
            Tool::Topbar => t!("Панель и рабочий стол (topbar)", "Bar and desktop (topbar)", ar: "الشريط وسطح المكتب (topbar)", ja: "バーとデスクトップ (topbar)", pt: "Barra e área de trabalho (topbar)", zh: "任务栏与桌面 (topbar)", es: "Barra y escritorio (topbar)", tw: "工作列與桌面 (topbar)", uk: "Панель і робочий стіл (topbar)", fr: "Barre et bureau (topbar)", de: "Leiste und Desktop (topbar)", tr: "Çubuk ve masaüstü (topbar)", it: "Barra e desktop (topbar)"),
            Tool::Explorer => t!("Файловый менеджер (rust-explorer)", "File manager (rust-explorer)", ar: "مدير الملفات (rust-explorer)", ja: "ファイルマネージャー (rust-explorer)", pt: "Gerenciador de arquivos (rust-explorer)", zh: "文件管理器 (rust-explorer)", es: "Administrador de archivos (rust-explorer)", tw: "檔案管理員 (rust-explorer)", uk: "Файловий менеджер (rust-explorer)", fr: "Gestionnaire de fichiers (rust-explorer)", de: "Dateimanager (rust-explorer)", tr: "Dosya yöneticisi (rust-explorer)", it: "Gestore file (rust-explorer)"),
            Tool::TaskMgr => t!("Диспетчер задач (rtaskmgr)", "Task manager (rtaskmgr)", ar: "إدارة المهام (rtaskmgr)", ja: "タスクマネージャー (rtaskmgr)", pt: "Gerenciador de tarefas (rtaskmgr)", zh: "任务管理器 (rtaskmgr)", es: "Administrador de tareas (rtaskmgr)", tw: "工作管理員 (rtaskmgr)", uk: "Диспетчер завдань (rtaskmgr)", fr: "Gestionnaire des tâches (rtaskmgr)", de: "Task-Manager (rtaskmgr)", tr: "Görev yöneticisi (rtaskmgr)", it: "Gestione attività (rtaskmgr)"),
            Tool::PhotoView => t!("Просмотр фото (photoview)", "Photo viewer (photoview)", ar: "عارض الصور (photoview)", ja: "フォトビューアー (photoview)", pt: "Visualizador de fotos (photoview)", zh: "图片查看器 (photoview)", es: "Visor de fotos (photoview)", tw: "相片檢視器 (photoview)", uk: "Перегляд фото (photoview)", fr: "Visionneuse de photos (photoview)", de: "Fotoanzeige (photoview)", tr: "Fotoğraf görüntüleyici (photoview)", it: "Visualizzatore di foto (photoview)"),
            Tool::WizTree => t!("Анализ диска (wiztree)", "Disk analysis (wiztree)", ar: "تحليل القرص (wiztree)", ja: "ディスク分析 (wiztree)", pt: "Análise de disco (wiztree)", zh: "磁盘分析 (wiztree)", es: "Análisis de disco (wiztree)", tw: "磁碟分析 (wiztree)", uk: "Аналіз диска (wiztree)", fr: "Analyse du disque (wiztree)", de: "Datenträgeranalyse (wiztree)", tr: "Disk analizi (wiztree)", it: "Analisi del disco (wiztree)"),
        }
    }
    pub fn glyph(self) -> &'static str {
        match self {
            Tool::Search => "\u{E721}",
            Tool::Topbar => "\u{E700}",
            Tool::Explorer => "\u{E8B7}",
            Tool::TaskMgr => "\u{E9D9}",
            Tool::PhotoView => "\u{E91B}",
            Tool::WizTree => "\u{EDA2}",
        }
    }
    /// COLORREF, the same as the installer's tiles.
    pub fn color(self) -> u32 {
        let c = |r: u32, g: u32, b: u32| r | g << 8 | b << 16;
        match self {
            Tool::Search => c(10, 132, 255),
            Tool::Topbar => c(94, 92, 230),
            Tool::Explorer => c(255, 159, 10),
            Tool::TaskMgr => c(48, 209, 88),
            Tool::PhotoView => c(255, 55, 95),
            Tool::WizTree => c(191, 90, 242),
        }
    }
    pub fn is_installed(self) -> bool {
        match self {
            Tool::Search => pf(r"rs-search\rs.exe") || pf(r"rs-search\rs-launcher.exe"),
            Tool::Topbar => pf(r"topbar\topbar.exe") || user_bin("topbar.exe") || !crate::proc::pids("topbar.exe").is_empty(),
            Tool::Explorer => pf(r"rust-explorer\rust-explorer.exe") || pf(r"winrust-files\rs-files.exe") || user_bin("rust-explorer.exe"),
            Tool::TaskMgr => pf(r"rtaskmgr\rtaskmgr-win32.exe"),
            Tool::PhotoView => pf(r"photoview\photoview.exe"),
            Tool::WizTree => {
                pf(r"winrust-disk\wiztree.exe")
                    || std::fs::read(program_file(r"wiztree\wiztree.exe"))
                        .is_ok_and(|b| b.windows(12).any(|w| w == b"WinRust Disk"))
            }
        }
    }
}

macro_rules! actions {
    ($( $v:ident, $id:literal, $tool:ident, $global:literal, ($m:expr, $k:expr), ($ru:literal, $en:literal, $ja:literal, $pt:literal, $zh:literal, $tw:literal, $uk:literal, $es:literal, $fr:literal, $de:literal, $tr:literal, $ar:literal, $it:literal); )*) => {
        #[derive(Clone, Copy, PartialEq, Eq, Debug)]
        #[repr(usize)]
        pub enum Action { $($v),* }
        pub const ALL: [Action; [$(Action::$v),*].len()] = [$(Action::$v),*];
        impl Action {
            pub fn id(self) -> &'static str { match self { $(Action::$v => $id),* } }
            pub fn tool(self) -> Tool { match self { $(Action::$v => Tool::$tool),* } }
            /// A system-wide hotkey (else it works in the program's window only).
            pub fn global(self) -> bool { match self { $(Action::$v => $global),* } }
            pub fn default(self) -> Shortcut { match self { $(Action::$v => sc($m, $k)),* } }
            pub fn label(self) -> &'static str { match self { $(Action::$v => t!($ru, $en, ja: $ja, pt: $pt, zh: $zh, es: $es, tw: $tw, uk: $uk, fr: $fr, de: $de, tr: $tr, ar: $ar, it: $it)),* } }
        }
    };
}

use {MOD_ALT as A, MOD_CONTROL as C, MOD_SHIFT as S, MOD_WIN as W};

actions! {
    SearchOpen, "search.open", Search, true, (A, 0x20), ("Открыть поиск", "Open search", "検索を開く", "Abrir pesquisa", "打开文件搜索", "開啟檔案搜尋", "Відкрити пошук", "Abrir búsqueda", "Ouvrir la recherche", "Suche öffnen", "Aramayı aç", "فتح البحث", "Apri la ricerca");
    SearchWinS, "search.win_s", Search, true, (W, 0x53), ("Поиск (второй вариант)", "Open search (alternative)", "検索を開く（予備）", "Abrir pesquisa (alternativa)", "打开搜索（备用）", "開啟搜尋（備用）", "Відкрити пошук (запасний)", "Abrir búsqueda (alternativa)", "Ouvrir la recherche (autre)", "Suche öffnen (alternativ)", "Aramayı aç (alternatif)", "فتح البحث (بديل)", "Apri la ricerca (alternativa)");
    SearchRun, "search.run", Search, true, (W, 0x52), ("Окно «Выполнить»", "Open Run", "「ファイル名を指定して実行」を開く", "Abrir Executar", "打开运行框", "開啟「執行」視窗", "Вікно «Виконати»", "Abrir Ejecutar", "Ouvrir Exécuter", "Ausführen öffnen", "Çalıştır'ı aç", "فتح «تشغيل»", "Apri Esegui");
    SearchCopyPath, "search.copy_path", Search, false, (C | S, 0x43), ("Копировать путь", "Copy path", "パスをコピー", "Copiar caminho", "复制路径", "複製路徑", "Копіювати шлях", "Copiar ruta", "Copier le chemin", "Pfad kopieren", "Yolu kopyala", "نسخ المسار", "Copia percorso");
    ShellOpenFiles, "shell.open_files", Topbar, true, (W, 0x45), ("Открыть файловый менеджер", "Open the file manager", "ファイルマネージャーを開く", "Abrir gerenciador de arquivos", "打开文件管理器", "開啟檔案管理員", "Відкрити файловий менеджер", "Abrir el administrador de archivos", "Ouvrir le gestionnaire de fichiers", "Dateimanager öffnen", "Dosya yöneticisini aç", "فتح مدير الملفات", "Apri il file manager");
    ShellShowDesktop, "shell.show_desktop", Topbar, true, (W, 0x44), ("Показать рабочий стол", "Show the desktop", "デスクトップを表示", "Mostrar área de trabalho", "显示桌面", "顯示桌面", "Показати робочий стіл", "Mostrar el escritorio", "Afficher le bureau", "Desktop anzeigen", "Masaüstünü göster", "إظهار سطح المكتب", "Mostra il desktop");
    ShellOpenSettings, "shell.open_settings", Topbar, true, (W, 0x49), ("Открыть параметры", "Open settings", "設定を開く", "Abrir configurações", "打开设置", "開啟設定", "Відкрити параметри", "Abrir configuración", "Ouvrir les paramètres", "Einstellungen öffnen", "Ayarları aç", "فتح الإعدادات", "Apri le impostazioni");
    ShellOpenTerminal, "shell.open_terminal", Topbar, true, (W, 0x54), ("Открыть терминал", "Open terminal", "ターミナルを開く", "Abrir terminal", "打开终端", "開啟終端機", "Відкрити термінал", "Abrir terminal", "Ouvrir le terminal", "Terminal öffnen", "Terminali aç", "فتح الوحدة الطرفية", "Apri il terminale");
    BarScreenshot, "topbar.screenshot", Topbar, true, (0, 0x2C), ("Снимок экрана", "Screenshot", "スクリーンショット", "Captura de tela", "屏幕截图", "螢幕擷取畫面", "Знімок екрана", "Captura de pantalla", "Capture d’écran", "Bildschirmfoto", "Ekran görüntüsü", "لقطة الشاشة", "Screenshot");
    BarSnip, "topbar.snip", Topbar, true, (W | S, 0x53), ("Снимок области экрана", "Screen region snip", "画面の領域切り取り", "Captura de área da tela", "区域截图", "區域螢幕擷取", "Знімок ділянки екрана", "Captura de región de pantalla", "Capture d’une zone de l’écran", "Bildschirmausschnitt", "Ekran alanı yakalama", "قص منطقة من الشاشة", "Cattura di un'area dello schermo");
    BarPinClipboard, "topbar.pinclip", Topbar, true, (0, 0), ("Закрепить из буфера", "Pin clipboard", "貼り付けを固定", "Fixar área de transferência", "剪贴板贴图", "貼出剪貼簿內容", "Закріпити вміст буфера обміну", "Fijar portapapeles", "Épingler le presse-papiers", "Zwischenablage anheften", "Panoyu sabitle", "تثبيت الحافظة", "Fissa gli Appunti");
    BarPinsVisible, "topbar.pinsvisible", Topbar, true, (0, 0), ("Показать или скрыть снимки", "Show or hide pins", "貼り付けの表示", "Mostrar ou ocultar imagens", "隐藏或显示全部贴图", "顯示或隱藏所有貼圖", "Показати або приховати закріплені знімки", "Mostrar u ocultar imágenes fijadas", "Afficher ou masquer les épingles", "Angeheftetes ein- oder ausblenden", "Sabitlenenleri göster veya gizle", "إظهار العناصر المثبّتة أو إخفاؤها", "Mostra o nascondi le immagini fissate");
    BarPinsPass, "topbar.pinspass", Topbar, true, (0, 0), ("Пропускать щелчки", "Toggle pin click-through", "クリック透過", "Ignorar cliques", "切换贴图鼠标穿透", "切換貼圖滑鼠穿透", "Увімкнути або вимкнути пропускання клацань", "Alternar clics a través en imágenes fijadas", "Clics à travers les épingles", "Durch Angeheftetes klicken", "Sabitlenenlerin içinden tıklama", "تبديل النقر عبر العنصر المثبت", "Clic attraverso le immagini fissate");
    BarRecord, "topbar.record", Topbar, true, (W | S, 0x52), ("Запись экрана", "Screen recording", "画面録画", "Gravação de tela", "屏幕录制", "螢幕錄製", "Запис екрана", "Grabación de pantalla", "Enregistrement de l’écran", "Bildschirmaufnahme", "Ekran kaydı", "تسجيل الشاشة", "Registrazione dello schermo");
    BarClip, "topbar.clipboard", Topbar, true, (W, 0x56), ("История буфера обмена", "Clipboard history", "クリップボード履歴", "Histórico da área de transferência", "剪贴板历史", "剪貼簿歷程記錄", "Історія буфера обміну", "Historial del portapapeles", "Historique du presse-papiers", "Zwischenablageverlauf", "Pano geçmişi", "سجل الحافظة", "Cronologia degli Appunti");
    BarEmoji, "topbar.emoji", Topbar, true, (W, 0xBE), ("Панель эмодзи", "Emoji picker", "絵文字ピッカー", "Seletor de emojis", "表情符号面板", "表情符號面板", "Панель емодзі", "Selector de emojis", "Sélecteur d’emojis", "Emoji-Auswahl", "Emoji seçici", "منتقي الرموز التعبيرية", "Selettore di emoji");
    BarPowerMenu, "topbar.power_menu", Topbar, true, (W, 0x58), ("Меню опытного пользователя", "Power-user menu", "パワーユーザーメニュー", "Menu avançado", "高级用户菜单", "進階使用者選單", "Меню досвідченого користувача", "Menú de usuario avanzado", "Menu Win+X", "Win+X-Menü", "Win+X menüsü", "قائمة المستخدم المتقدم", "Menu utente esperto");
    BarToggle, "topbar.toggle", Topbar, true, (0, 0), ("Показать или скрыть панель задач", "Show or hide the taskbar", "タスクバーの表示 / 非表示", "Mostrar ou ocultar a barra de tarefas", "显示或隐藏任务栏", "顯示或隱藏工作列", "Показати або приховати панель завдань", "Mostrar u ocultar la barra de tareas", "Afficher ou masquer la barre des tâches", "Taskleiste ein- oder ausblenden", "Görev çubuğunu göster veya gizle", "إظهار شريط المهام أو إخفاؤه", "Mostra o nascondi la barra delle applicazioni");
    BarTile, "topbar.tile", Topbar, true, (W | A, 0x54), ("Разложить окна плиткой", "Tile the open windows", "開いているウィンドウを並べる", "Organizar janelas lado a lado", "平铺打开的窗口", "並排開啟的視窗", "Розкласти вікна плиткою", "Organizar en mosaico las ventanas abiertas", "Répartir les fenêtres ouvertes", "Offene Fenster anordnen", "Açık pencereleri döşe", "ترتيب النوافذ المفتوحة جنبًا إلى جنب", "Affianca le finestre aperte");
    BarSnapLeft, "topbar.snap_left", Topbar, true, (W, 0x25), ("Закрепить окно слева", "Snap window left", "ウィンドウを左にスナップ", "Ajustar janela à esquerda", "将窗口贴靠到左侧", "將視窗貼齊左側", "Закріпити вікно ліворуч", "Acoplar ventana a la izquierda", "Ancrer la fenêtre à gauche", "Fenster links andocken", "Pencereyi sola yasla", "إرساء النافذة لليسار", "Ancora la finestra a sinistra");
    BarSnapRight, "topbar.snap_right", Topbar, true, (W, 0x27), ("Закрепить окно справа", "Snap window right", "ウィンドウを右にスナップ", "Ajustar janela à direita", "将窗口贴靠到右侧", "將視窗貼齊右側", "Закріпити вікно праворуч", "Acoplar ventana a la derecha", "Ancrer la fenêtre à droite", "Fenster rechts andocken", "Pencereyi sağa yasla", "إرساء النافذة لليمين", "Ancora la finestra a destra");
    BarSnapUp, "topbar.snap_up", Topbar, true, (W, 0x26), ("Развернуть / вверх", "Snap window up / maximize", "ウィンドウを上にスナップ / 最大化", "Ajustar janela acima / maximizar", "将窗口贴靠到上方 / 最大化", "將視窗貼齊上方 / 最大化", "Розгорнути / вгору", "Acoplar ventana arriba / maximizar", "Ancrer la fenêtre en haut / agrandir", "Fenster oben andocken / maximieren", "Pencereyi yukarı yasla / büyüt", "إرساء النافذة لأعلى / تكبير", "Ancora la finestra in alto / ingrandisci");
    BarSnapDown, "topbar.snap_down", Topbar, true, (W, 0x28), ("Свернуть / вниз", "Snap window down / minimize", "ウィンドウを下にスナップ / 最小化", "Ajustar janela abaixo / minimizar", "将窗口贴靠到下方 / 最小化", "將視窗貼齊下方 / 最小化", "Згорнути / вниз", "Acoplar ventana abajo / minimizar", "Ancrer la fenêtre en bas / réduire", "Fenster unten andocken / minimieren", "Pencereyi aşağı yasla / küçült", "إرساء النافذة لأسفل / تصغير", "Ancora la finestra in basso / riduci a icona");
    BarMoveLeftMonitor, "topbar.move_monitor_left", Topbar, true, (W | S, 0x25), ("Переместить окно на левый монитор", "Move window to left monitor", "ウィンドウを左のモニターへ移動", "Mover janela para o monitor à esquerda", "将窗口移至左侧显示器", "將視窗移至左側顯示器", "Перемістити вікно на лівий монітор", "Mover la ventana al monitor izquierdo", "Déplacer la fenêtre vers l’écran de gauche", "Fenster auf den linken Monitor verschieben", "Pencereyi soldaki ekrana taşı", "نقل النافذة إلى الشاشة اليسرى", "Sposta la finestra sul monitor di sinistra");
    BarMoveRightMonitor, "topbar.move_monitor_right", Topbar, true, (W | S, 0x27), ("Переместить окно на правый монитор", "Move window to right monitor", "ウィンドウを右のモニターへ移動", "Mover janela para o monitor à direita", "将窗口移至右侧显示器", "將視窗移至右側顯示器", "Перемістити вікно на правий монітор", "Mover la ventana al monitor derecho", "Déplacer la fenêtre vers l’écran de droite", "Fenster auf den rechten Monitor verschieben", "Pencereyi sağdaki ekrana taşı", "نقل النافذة إلى الشاشة اليمنى", "Sposta la finestra sul monitor di destra");
    BarMinimizeAll, "topbar.minimize_all", Topbar, true, (W, 0x4D), ("Свернуть все окна", "Minimize all windows", "すべてのウィンドウを最小化", "Minimizar todas as janelas", "最小化所有窗口", "最小化所有視窗", "Згорнути всі вікна", "Minimizar todas las ventanas", "Réduire toutes les fenêtres", "Alle Fenster minimieren", "Tüm pencereleri küçült", "تصغير جميع النوافذ", "Riduci a icona tutte le finestre");
    BarRestoreAll, "topbar.restore_all", Topbar, true, (W | S, 0x4D), ("Восстановить свёрнутые окна", "Restore minimized windows", "最小化したウィンドウを元に戻す", "Restaurar janelas minimizadas", "还原已最小化的窗口", "還原已最小化的視窗", "Відновити згорнуті вікна", "Restaurar ventanas minimizadas", "Restaurer les fenêtres réduites", "Minimierte Fenster wiederherstellen", "Küçültülen pencereleri geri yükle", "استعادة النوافذ المصغرة", "Ripristina le finestre ridotte a icona");
    BarMinimizeOthers, "topbar.minimize_others", Topbar, true, (W, 0x24), ("Свернуть остальные окна", "Minimize all other windows", "他のすべてのウィンドウを最小化", "Minimizar todas as outras janelas", "最小化其他所有窗口", "最小化其他所有視窗", "Згорнути решту вікон", "Minimizar las demás ventanas", "Réduire toutes les autres fenêtres", "Alle anderen Fenster minimieren", "Diğer tüm pencereleri küçült", "تصغير جميع النوافذ الأخرى", "Riduci a icona tutte le altre finestre");
    BarHdr, "topbar.hdr", Topbar, true, (W | A, 0x42), ("Включить или выключить HDR", "Turn HDR on or off", "HDR のオン/オフ", "Ativar ou desativar o HDR", "打开或关闭 HDR", "開啟或關閉 HDR", "Увімкнути або вимкнути HDR", "Activar o desactivar HDR", "Activer ou désactiver le HDR", "HDR ein- oder ausschalten", "HDR'yi aç veya kapat", "تشغيل HDR أو إيقافه", "Attiva o disattiva l'HDR");
    Desktop1, "shell.desktop_1", Topbar, true, (W | C, 0x31), ("Рабочий стол 1", "Switch to desktop 1", "デスクトップ 1 に切り替え", "Ir para área de trabalho 1", "切换到桌面 1", "切換至桌面 1", "Робочий стіл 1", "Cambiar al escritorio 1", "Aller au bureau 1", "Zu Desktop 1 wechseln", "Masaüstü 1'e geç", "التبديل إلى سطح المكتب 1", "Passa al desktop 1");
    Desktop2, "shell.desktop_2", Topbar, true, (W | C, 0x32), ("Рабочий стол 2", "Switch to desktop 2", "デスクトップ 2 に切り替え", "Ir para área de trabalho 2", "切换到桌面 2", "切換至桌面 2", "Робочий стіл 2", "Cambiar al escritorio 2", "Aller au bureau 2", "Zu Desktop 2 wechseln", "Masaüstü 2'ye geç", "التبديل إلى سطح المكتب 2", "Passa al desktop 2");
    Desktop3, "shell.desktop_3", Topbar, true, (W | C, 0x33), ("Рабочий стол 3", "Switch to desktop 3", "デスクトップ 3 に切り替え", "Ir para área de trabalho 3", "切换到桌面 3", "切換至桌面 3", "Робочий стіл 3", "Cambiar al escritorio 3", "Aller au bureau 3", "Zu Desktop 3 wechseln", "Masaüstü 3'e geç", "التبديل إلى سطح المكتب 3", "Passa al desktop 3");
    DesktopPrev, "shell.desktop_prev", Topbar, true, (W, 0xC0), ("Предыдущий рабочий стол", "Previous desktop", "前のデスクトップ", "Área de trabalho anterior", "上一个桌面", "上一個桌面", "Попередній робочий стіл", "Escritorio anterior", "Bureau précédent", "Vorheriger Desktop", "Önceki masaüstü", "سطح المكتب السابق", "Desktop precedente");
    TilerToggle, "tiler.toggle", Topbar, true, (W | A, 0x59), ("Тайлер: включить или выключить", "Tiler: on or off", "タイラー：オン / オフ", "Mosaico: ligar ou desligar", "自动平铺：开 / 关", "自動並排：開 / 關", "Тайлер: увімкнути або вимкнути", "Mosaico: activar o desactivar", "Mosaïque : activer ou désactiver", "Kacheln: ein oder aus", "Döşeme: aç veya kapat", "التبليط: تشغيل أو إيقاف", "Affiancamento: attiva o disattiva");
    TilerLayout, "tiler.layout", Topbar, true, (W | A, 0x20), ("Тайлер: сменить раскладку", "Tiler: next layout", "タイラー：レイアウト切替", "Mosaico: trocar layout", "自动平铺：切换布局", "自動並排：切換版面", "Тайлер: інше розташування", "Mosaico: cambiar diseño", "Mosaïque : disposition suivante", "Kacheln: nächste Anordnung", "Döşeme: sonraki düzen", "التبليط: التخطيط التالي", "Affiancamento: layout successivo");
    TilerFloat, "tiler.float", Topbar, true, (W | A, 0x46), ("Тайлер: плавающее окно", "Tiler: float the window", "タイラー：ウィンドウを浮かせる", "Mosaico: janela flutuante", "自动平铺：窗口浮动", "自動並排：視窗浮動", "Тайлер: плаваюче вікно", "Mosaico: ventana flotante", "Mosaïque : fenêtre flottante", "Kacheln: Fenster schwebend", "Döşeme: pencereyi yüzdür", "التبليط: تعويم النافذة", "Affiancamento: finestra flottante");
    TilerFocusLeft, "tiler.focus_left", Topbar, true, (W | A, 0x25), ("Тайлер: фокус влево", "Tiler: focus left", "タイラー：左へ移る", "Mosaico: foco à esquerda", "自动平铺：焦点左移", "自動並排：焦點左移", "Тайлер: фокус ліворуч", "Mosaico: foco a la izquierda", "Mosaïque : focus à gauche", "Kacheln: Fokus nach links", "Döşeme: odak sola", "التبليط: التركيز لليسار", "Affiancamento: stato attivo a sinistra");
    TilerFocusRight, "tiler.focus_right", Topbar, true, (W | A, 0x27), ("Тайлер: фокус вправо", "Tiler: focus right", "タイラー：右へ移る", "Mosaico: foco à direita", "自动平铺：焦点右移", "自動並排：焦點右移", "Тайлер: фокус праворуч", "Mosaico: foco a la derecha", "Mosaïque : focus à droite", "Kacheln: Fokus nach rechts", "Döşeme: odak sağa", "التبليط: التركيز لليمين", "Affiancamento: stato attivo a destra");
    TilerFocusUp, "tiler.focus_up", Topbar, true, (W | A, 0x26), ("Тайлер: фокус вверх", "Tiler: focus up", "タイラー：上へ移る", "Mosaico: foco acima", "自动平铺：焦点上移", "自動並排：焦點上移", "Тайлер: фокус вгору", "Mosaico: foco arriba", "Mosaïque : focus en haut", "Kacheln: Fokus nach oben", "Döşeme: odak yukarı", "التبليط: التركيز لأعلى", "Affiancamento: stato attivo in alto");
    TilerFocusDown, "tiler.focus_down", Topbar, true, (W | A, 0x28), ("Тайлер: фокус вниз", "Tiler: focus down", "タイラー：下へ移る", "Mosaico: foco abaixo", "自动平铺：焦点下移", "自動並排：焦點下移", "Тайлер: фокус вниз", "Mosaico: foco abajo", "Mosaïque : focus en bas", "Kacheln: Fokus nach unten", "Döşeme: odak aşağı", "التبليط: التركيز لأسفل", "Affiancamento: stato attivo in basso");
    TilerMoveLeft, "tiler.move_left", Topbar, true, (W | A | S, 0x25), ("Тайлер: окно влево", "Tiler: move window left", "タイラー：ウィンドウを左へ", "Mosaico: mover para a esquerda", "自动平铺：窗口左移", "自動並排：視窗左移", "Тайлер: вікно ліворуч", "Mosaico: mover a la izquierda", "Mosaïque : déplacer à gauche", "Kacheln: Fenster nach links", "Döşeme: pencereyi sola taşı", "التبليط: نقل النافذة لليسار", "Affiancamento: sposta la finestra a sinistra");
    TilerMoveRight, "tiler.move_right", Topbar, true, (W | A | S, 0x27), ("Тайлер: окно вправо", "Tiler: move window right", "タイラー：ウィンドウを右へ", "Mosaico: mover para a direita", "自动平铺：窗口右移", "自動並排：視窗右移", "Тайлер: вікно праворуч", "Mosaico: mover a la derecha", "Mosaïque : déplacer à droite", "Kacheln: Fenster nach rechts", "Döşeme: pencereyi sağa taşı", "التبليط: نقل النافذة لليمين", "Affiancamento: sposta la finestra a destra");
    TilerMoveUp, "tiler.move_up", Topbar, true, (W | A | S, 0x26), ("Тайлер: окно вверх", "Tiler: move window up", "タイラー：ウィンドウを上へ", "Mosaico: mover para cima", "自动平铺：窗口上移", "自動並排：視窗上移", "Тайлер: вікно вгору", "Mosaico: mover arriba", "Mosaïque : déplacer en haut", "Kacheln: Fenster nach oben", "Döşeme: pencereyi yukarı taşı", "التبليط: نقل النافذة لأعلى", "Affiancamento: sposta la finestra in alto");
    TilerMoveDown, "tiler.move_down", Topbar, true, (W | A | S, 0x28), ("Тайлер: окно вниз", "Tiler: move window down", "タイラー：ウィンドウを下へ", "Mosaico: mover para baixo", "自动平铺：窗口下移", "自動並排：視窗下移", "Тайлер: вікно вниз", "Mosaico: mover abajo", "Mosaïque : déplacer en bas", "Kacheln: Fenster nach unten", "Döşeme: pencereyi aşağı taşı", "التبليط: نقل النافذة لأسفل", "Affiancamento: sposta la finestra in basso");
    TilerGapMore, "tiler.gap_more", Topbar, true, (W | A, 0xBB), ("Тайлер: отступы больше", "Tiler: wider gaps", "タイラー：間隔を広げる", "Mosaico: aumentar espaços", "自动平铺：增大间距", "自動並排：加大間距", "Тайлер: більші відступи", "Mosaico: más separación", "Mosaïque : augmenter les marges", "Kacheln: größere Abstände", "Döşeme: boşlukları artır", "التبليط: مسافات أوسع", "Affiancamento: spazi più larghi");
    TilerGapLess, "tiler.gap_less", Topbar, true, (W | A, 0xBD), ("Тайлер: отступы меньше", "Tiler: narrower gaps", "タイラー：間隔を狭める", "Mosaico: reduzir espaços", "自动平铺：减小间距", "自動並排：縮小間距", "Тайлер: менші відступи", "Mosaico: menos separación", "Mosaïque : réduire les marges", "Kacheln: kleinere Abstände", "Döşeme: boşlukları azalt", "التبليط: مسافات أضيق", "Affiancamento: spazi più stretti");
    TilerPromote, "tiler.promote", Topbar, true, (W | A, 0x0D), ("Тайлер: сделать главным", "Tiler: make it the main window", "タイラー：メインにする", "Mosaico: tornar principal", "自动平铺：设为主窗口", "自動並排：設為主視窗", "Тайлер: зробити головним", "Mosaico: hacer principal", "Mosaïque : définir comme principale", "Kacheln: zum Hauptfenster machen", "Döşeme: ana pencere yap", "التبليط: جعلها النافذة الرئيسية", "Affiancamento: rendila la finestra principale");
    TilerWider, "tiler.wider", Topbar, true, (W | A, 0xDD), ("Тайлер: главное окно шире", "Tiler: larger main window", "タイラー：メインを広げる", "Mosaico: aumentar a principal", "自动平铺：扩大主窗口", "自動並排：放大主視窗", "Тайлер: ширше головне вікно", "Mosaico: agrandar la principal", "Mosaïque : agrandir la principale", "Kacheln: Hauptfenster größer", "Döşeme: ana pencereyi büyüt", "التبليط: تكبير النافذة الرئيسية", "Affiancamento: finestra principale più grande");
    TilerNarrower, "tiler.narrower", Topbar, true, (W | A, 0xDB), ("Тайлер: главное окно уже", "Tiler: smaller main window", "タイラー：メインを狭める", "Mosaico: reduzir a principal", "自动平铺：缩小主窗口", "自動並排：縮小主視窗", "Тайлер: вужче головне вікно", "Mosaico: reducir la principal", "Mosaïque : réduire la principale", "Kacheln: Hauptfenster kleiner", "Döşeme: ana pencereyi küçült", "التبليط: تصغير النافذة الرئيسية", "Affiancamento: finestra principale più piccola");
    ExplorerNewTab, "explorer.new_tab", Explorer, false, (C, 0x54), ("Новая вкладка", "New tab", "新しいタブ", "Nova aba", "新建标签页", "新增分頁", "Нова вкладка", "Nueva pestaña", "Nouvel onglet", "Neuer Tab", "Yeni sekme", "علامة تبويب جديدة", "Nuova scheda");
    ExplorerCloseTab, "explorer.close_tab", Explorer, false, (C, 0x57), ("Закрыть вкладку", "Close tab", "タブを閉じる", "Fechar aba", "关闭标签页", "關閉分頁", "Закрити вкладку", "Cerrar pestaña", "Fermer l’onglet", "Tab schließen", "Sekmeyi kapat", "إغلاق علامة التبويب", "Chiudi scheda");
    ExplorerReopenTab, "explorer.reopen_tab", Explorer, false, (C | S, 0x54), ("Открыть закрытую вкладку", "Reopen closed tab", "閉じたタブを開く", "Reabrir aba fechada", "重新打开关闭的标签页", "重新開啟關閉的分頁", "Відкрити закриту вкладку", "Reabrir pestaña cerrada", "Rouvrir l’onglet fermé", "Geschlossenen Tab wieder öffnen", "Kapatılan sekmeyi yeniden aç", "إعادة فتح علامة التبويب المغلقة", "Riapri la scheda chiusa");
    ExplorerNextTab, "explorer.next_tab", Explorer, false, (C, 0x09), ("Следующая вкладка", "Next tab", "次のタブ", "Próxima aba", "下一个标签页", "下一個分頁", "Наступна вкладка", "Pestaña siguiente", "Onglet suivant", "Nächster Tab", "Sonraki sekme", "علامة التبويب التالية", "Scheda successiva");
    ExplorerNewFolder, "explorer.new_folder", Explorer, false, (C | S, 0x4E), ("Новая папка", "New folder", "新しいフォルダー", "Nova pasta", "新建文件夹", "新增資料夾", "Нова тека", "Nueva carpeta", "Nouveau dossier", "Neuer Ordner", "Yeni klasör", "مجلد جديد", "Nuova cartella");
    ExplorerSearch, "explorer.search", Explorer, false, (C, 0x46), ("Поиск в папке", "Search", "検索", "Pesquisar", "搜索", "搜尋", "Пошук у теці", "Buscar", "Rechercher", "Suchen", "Ara", "البحث", "Cerca");
    ExplorerAddress, "explorer.address", Explorer, false, (C, 0x4C), ("Адресная строка", "Address bar", "アドレスバー", "Barra de endereços", "地址栏", "位址列", "Адресний рядок", "Barra de direcciones", "Barre d’adresse", "Adressleiste", "Adres çubuğu", "شريط العناوين", "Barra degli indirizzi");
    ExplorerToggleHidden, "explorer.toggle_hidden", Explorer, false, (C, 0x48), ("Скрытые файлы", "Hidden files", "隠しファイル", "Arquivos ocultos", "显示/隐藏隐藏文件", "顯示/隱藏隱藏檔案", "Приховані файли", "Archivos ocultos", "Fichiers masqués", "Ausgeblendete Dateien", "Gizli dosyalar", "الملفات المخفية", "File nascosti");
    ExplorerToggleView, "explorer.toggle_view", Explorer, false, (C, 0x4D), ("Список / эскизы", "List / thumbnails", "一覧 / サムネイル", "Lista / miniaturas", "列表/缩略图视图", "清單 / 縮圖", "Список / ескізи", "Lista / miniaturas", "Liste / miniatures", "Liste / Miniaturansichten", "Liste / küçük resimler", "قائمة / صور مصغرة", "Elenco / anteprime");
    ExplorerRename, "explorer.rename", Explorer, false, (0, 0x71), ("Переименовать", "Rename", "名前の変更", "Renomear", "重命名", "重新命名", "Перейменувати", "Renombrar", "Renommer", "Umbenennen", "Yeniden adlandır", "إعادة تسمية", "Rinomina");
    ExplorerDelete, "explorer.delete", Explorer, false, (0, 0x2E), ("Удалить", "Delete", "削除", "Excluir", "删除", "刪除", "Видалити", "Eliminar", "Supprimer", "Löschen", "Sil", "حذف", "Elimina");
    ExplorerUndo, "explorer.undo", Explorer, false, (C, 0x5A), ("Отменить действие", "Undo", "元に戻す", "Desfazer", "撤销", "復原", "Скасувати дію", "Deshacer", "Annuler", "Rückgängig", "Geri al", "تراجع", "Annulla");
    ExplorerRedo, "explorer.redo", Explorer, false, (C, 0x59), ("Повторить действие", "Redo", "やり直す", "Refazer", "重做", "重做", "Повторити дію", "Rehacer", "Rétablir", "Wiederholen", "Yinele", "إعادة", "Ripeti");
    ExplorerCopyPath, "explorer.copy_path", Explorer, false, (C | S, 0x43), ("Копировать путь", "Copy path", "パスをコピー", "Copiar caminho", "复制路径", "複製路徑", "Копіювати шлях", "Copiar ruta", "Copier le chemin", "Pfad kopieren", "Yolu kopyala", "نسخ المسار", "Copia percorso");
    ExplorerPasteShortcut, "explorer.paste_shortcut", Explorer, false, (C | S, 0x56), ("Вставить ярлык", "Paste shortcut", "ショートカットの貼り付け", "Colar atalho", "粘贴快捷方式", "貼上捷徑", "Вставити ярлик", "Pegar acceso directo", "Coller le raccourci", "Verknüpfung einfügen", "Kısayol yapıştır", "لصق الاختصار", "Incolla collegamento");
    ExplorerRefresh, "explorer.refresh", Explorer, false, (0, 0x74), ("Обновить", "Refresh", "更新", "Atualizar", "刷新", "重新整理", "Оновити", "Actualizar", "Actualiser", "Aktualisieren", "Yenile", "التحديث", "Aggiorna");
    ExplorerQuickLook, "explorer.quick_look", Explorer, false, (0, 0x20), ("Быстрый просмотр", "Quick look", "クイックルック", "Visualização rápida", "快速预览", "快速預覽", "Швидкий перегляд", "Vista rápida", "Aperçu rapide", "Schnellansicht", "Hızlı bakış", "معاينة سريعة", "Anteprima rapida");
    ExplorerParent, "explorer.parent", Explorer, false, (0, 0x08), ("На уровень вверх", "Up one folder", "上のフォルダーへ", "Subir uma pasta", "返回上级文件夹", "移至上一層資料夾", "На рівень угору", "Subir una carpeta", "Dossier parent", "Übergeordneter Ordner", "Üst klasör", "الصعود مجلدًا واحدًا", "Cartella superiore");
    ExplorerBack, "explorer.back", Explorer, false, (A, 0x25), ("Назад", "Back", "戻る", "Voltar", "后退", "上一頁", "Назад", "Atrás", "Précédent", "Zurück", "Geri", "رجوع", "Indietro");
    ExplorerForward, "explorer.forward", Explorer, false, (A, 0x27), ("Вперёд", "Forward", "進む", "Avançar", "前进", "下一頁", "Уперед", "Adelante", "Suivant", "Vorwärts", "İleri", "إلى الأمام", "Avanti");
    ExplorerProperties, "explorer.properties", Explorer, false, (A, 0x0D), ("Свойства", "Properties", "プロパティ", "Propriedades", "属性", "內容", "Властивості", "Propiedades", "Propriétés", "Eigenschaften", "Özellikler", "خصائص", "Proprietà");
    ExplorerFullscreen, "explorer.fullscreen", Explorer, false, (0, 0x7A), ("Во весь экран", "Fullscreen", "全画面表示", "Tela cheia", "全屏", "全螢幕", "На весь екран", "Pantalla completa", "Plein écran", "Vollbild", "Tam ekran", "ملء الشاشة", "Schermo intero");
    TaskmgrToggle, "taskmgr.toggle", TaskMgr, true, (C | A, 0x54), ("Показать диспетчер задач", "Show the task manager", "タスクマネージャーを表示", "Mostrar gerenciador de tarefas", "唤起任务管理器", "顯示工作管理員", "Показати диспетчер завдань", "Mostrar el administrador de tareas", "Afficher le gestionnaire des tâches", "Task-Manager anzeigen", "Görev yöneticisini göster", "إظهار إدارة المهام", "Mostra il task manager");
    TaskmgrSearch, "taskmgr.search", TaskMgr, false, (C, 0x46), ("Поиск процесса", "Search", "プロセス検索", "Pesquisar processo", "搜索进程", "搜尋處理程序", "Пошук процесу", "Buscar proceso", "Rechercher", "Suchen", "Ara", "البحث", "Cerca");
    TaskmgrEndTask, "taskmgr.end_task", TaskMgr, false, (0, 0x2E), ("Снять задачу", "End task", "タスクの終了", "Finalizar tarefa", "结束任务", "結束工作", "Зняти завдання", "Finalizar tarea", "Fin de tâche", "Task beenden", "Görevi sonlandır", "إنهاء المهمة", "Termina attività");
    TaskmgrRefresh, "taskmgr.refresh", TaskMgr, false, (0, 0x74), ("Обновить", "Refresh", "更新", "Atualizar", "刷新", "重新整理", "Оновити", "Actualizar", "Actualiser", "Aktualisieren", "Yenile", "التحديث", "Aggiorna");
    PhotoNext, "photoview.next", PhotoView, false, (0, 0x27), ("Следующее фото", "Next picture", "次の画像", "Próxima foto", "下一张", "下一張相片", "Наступне фото", "Imagen siguiente", "Image suivante", "Nächstes Bild", "Sonraki resim", "الصورة التالية", "Immagine successiva");
    PhotoPrev, "photoview.prev", PhotoView, false, (0, 0x25), ("Предыдущее фото", "Previous picture", "前の画像", "Foto anterior", "上一张", "上一張相片", "Попереднє фото", "Imagen anterior", "Image précédente", "Vorheriges Bild", "Önceki resim", "الصورة السابقة", "Immagine precedente");
    PhotoFirst, "photoview.first", PhotoView, false, (0, 0x24), ("Первое фото", "First picture", "最初の画像", "Primeira foto", "第一张", "第一張相片", "Перше фото", "Primera imagen", "Première image", "Erstes Bild", "İlk resim", "الصورة الأولى", "Prima immagine");
    PhotoLast, "photoview.last", PhotoView, false, (0, 0x23), ("Последнее фото", "Last picture", "最後の画像", "Última foto", "最后一张", "最後一張相片", "Останнє фото", "Última imagen", "Dernière image", "Letztes Bild", "Son resim", "الصورة الأخيرة", "Ultima immagine");
    PhotoActualSize, "photoview.actual_size", PhotoView, false, (0, 0x31), ("Реальный размер", "Actual size", "実際のサイズ", "Tamanho real", "实际大小", "實際大小", "Реальний розмір", "Tamaño real", "Taille réelle", "Tatsächliche Größe", "Gerçek boyut", "الحجم الفعلي", "Dimensioni reali");
    PhotoFit, "photoview.fit", PhotoView, false, (0, 0x46), ("По размеру окна", "Fit to window", "ウィンドウに合わせる", "Ajustar à janela", "适应窗口", "符合視窗大小", "За розміром вікна", "Ajustar a la ventana", "Ajuster à la fenêtre", "An Fenster anpassen", "Pencereye sığdır", "ملاءمة النافذة", "Adatta alla finestra");
    PhotoRotateCw, "photoview.rotate_cw", PhotoView, false, (0, 0x52), ("Повернуть по часовой", "Rotate clockwise", "右に回転", "Girar no sentido horário", "顺时针旋转", "順時針旋轉", "Повернути за годинниковою", "Girar a la derecha", "Pivoter vers la droite", "Nach rechts drehen", "Sağa döndür", "التدوير باتجاه عقارب الساعة", "Ruota in senso orario");
    PhotoRotateCcw, "photoview.rotate_ccw", PhotoView, false, (S, 0x52), ("Повернуть против часовой", "Rotate counter-clockwise", "左に回転", "Girar no sentido anti-horário", "逆时针旋转", "逆時針旋轉", "Повернути проти годинникової", "Girar a la izquierda", "Pivoter vers la gauche", "Nach links drehen", "Sola döndür", "التدوير عكس اتجاه عقارب الساعة", "Ruota in senso antiorario");
    PhotoDelete, "photoview.delete", PhotoView, false, (0, 0x2E), ("Удалить фото", "Delete the picture", "画像を削除", "Excluir foto", "删除图片", "刪除相片", "Видалити фото", "Eliminar la imagen", "Supprimer l’image", "Bild löschen", "Resmi sil", "حذف الصورة", "Elimina l'immagine");
    DiskUp, "wiztree.up", WizTree, false, (0, 0x08), ("На уровень вверх", "Up one level", "上の階層へ", "Subir um nível", "返回上级", "移至上一層", "На рівень угору", "Subir un nivel", "Niveau supérieur", "Eine Ebene höher", "Bir düzey yukarı", "الصعود مستوى واحدًا", "Su di un livello");
    DiskRefresh, "wiztree.refresh", WizTree, false, (0, 0x74), ("Сканировать заново", "Rescan", "再スキャン", "Examinar novamente", "重新扫描", "重新掃描", "Сканувати заново", "Volver a analizar", "Analyser à nouveau", "Erneut scannen", "Yeniden tara", "إعادة الفحص", "Nuova analisi");
    DiskNextDrive, "wiztree.next_drive", WizTree, false, (0, 0x09), ("Следующий диск", "Next drive", "次のドライブ", "Próxima unidade", "下一个驱动器", "下一個磁碟機", "Наступний диск", "Unidad siguiente", "Lecteur suivant", "Nächstes Laufwerk", "Sonraki sürücü", "محرك الأقراص التالي", "Unità successiva");
}

pub type Table = [Shortcut; ALL.len()];

pub fn defaults() -> Table {
    ALL.map(Action::default)
}

/// The defaults with the lines of `text` laid over them. Junk lines and impossible combinations are skipped.
pub fn parse_table(text: &str) -> Table {
    let mut t = defaults();
    for l in text.lines() {
        let l = l.trim().trim_start_matches('\u{FEFF}');
        if l.starts_with('#') {
            continue;
        }
        let Some((id, v)) = l.split_once('=') else { continue };
        if let Some(a) = ALL.into_iter().find(|a| a.id() == id.trim()) {
            if let Some(s) = Shortcut::parse(v, a.global()) {
                t[a as usize] = s;
            }
        }
    }
    t
}

/// Commented reference of every shortcut, used when opening `shortcuts.txt` directly in an editor.
pub fn template_text(t: &Table) -> String {
    let mut out = String::from(
        "# WinRust keyboard shortcuts\n\
         # Remove the leading '#' on a line to set a shortcut, or set it to 'none' to disable.\n\
         # Example: search.open = Ctrl+Space\n",
    );
    for tool in TOOLS {
        out.push_str(&format!("\n# [{}]\n", tool.id()));
        for &act in &ALL {
            if act.tool() == tool {
                out.push_str(&format!("# {} = {}\n", act.id(), t[act as usize].format()));
            }
        }
    }
    out
}

/// Only what differs from the defaults.
pub fn format_table(t: &Table) -> String {
    ALL.into_iter().filter(|a| t[*a as usize] != a.default()).map(|a| format!("{} = {}\n", a.id(), t[a as usize].format())).collect()
}

/// The shortcut that `sc` for `act` would collide with: another one on the same key that can fire at the same time
/// (a global one, or one of the same program).
pub fn conflict_for(act: Action, s: Shortcut, t: &Table, only_installed: bool) -> Option<Action> {
    if s.is_none() {
        return None;
    }
    ALL.into_iter().find(|&o| o != act && t[o as usize] == s && (act.global() || o.global() || act.tool() == o.tool()) && (!only_installed || o.tool().is_installed()))
}
