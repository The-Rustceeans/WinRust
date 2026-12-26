//! Desktop background right-click menu.
use crate::*;
use super::{bin_hidden, desktop_label_size, desktop_scale, icons_hidden, set_desktop_label_size, set_desktop_scale, set_icons_hidden, toggle_bin_hidden, desktop_menu_theme, DESKTOP_SIZES, LABEL_SIZES};

/// "Show the full Windows menu on right-click" replaces WinRust's background menu with Windows'
/// on the desktop (#2584) and on right-clicked real folders (#2882); the 3-lines toolbar button
/// (`!from_right_click`) always opens WinRust's own folder settings menu.
fn use_shell_bg(desktop: bool, full_menu: bool, from_right_click: bool, real_dir: bool) -> bool {
    if desktop { full_menu } else { full_menu && from_right_click && real_dir }
}

/// True when `dir` is a real filesystem directory (not This PC, search results, Recycle Bin, ZIP archive, or MTP device).
fn is_real_folder_bg(dir: &Path, searching: bool) -> bool {
    !searching && !this_pc(dir) && !is_bin(dir) && zipx::split_zip(dir).is_none()
        && !sh::is_portable(&dir.to_path_buf()) && dir.is_absolute() && dir.is_dir()
}

/// Opens Windows' native background Shell context menu (desktop or real directory) and handles WinRust actions.
/// Returns `true` if the Shell menu ran, or `false` if busy/refused so the caller falls back to WinRust's menu.
#[allow(unsafe_op_in_unsafe_fn)]
unsafe fn try_shell_bg(h: HWND, dir: &Path, desktop: bool, at: Option<POINT>) -> bool {
    if sh::is_busy() { return false; }
    let extra = [(MENU_BG_FULL, full_menu_label())];
    let picked = if desktop { sh::show(h, &[], &extra, at, false) } else { sh::show_folder_bg(h, dir, &extra, at) };
    match picked {
        Ok(sh::MenuChoice::Custom(id)) if id == MENU_BG_FULL => flip_marker(&full_menu_marker()),
        Ok(sh::MenuChoice::Custom(id)) if id == MENU_PROPERTIES => properties(&dir.to_path_buf()),
        Ok(sh::MenuChoice::Paste) => { paste(h, &dir.to_path_buf()); reload(h); }
        Ok(sh::MenuChoice::Shell { mutates }) if !desktop => {
            if mutates { record_unsupported(); }
            reload(h);
        }
        Ok(_) => {}
        Err(_) => return false,
    }
    true
}

/// Right click on empty space: the folder's own menu.
#[allow(unsafe_op_in_unsafe_fn)]
pub(crate) unsafe fn bg_menu(h: HWND, at: Option<POINT>) {
    let dir = cur_dir();
    if this_pc(&dir) {
        let menu = CreatePopupMenu();
        menu::item(menu, 1, "\u{E72C}", t!("Обновить", "Refresh", ar: "التحديث", ja: "最新の情報に更新", pt: "Atualizar", zh: "刷新", es: "Actualizar", de: "Aktualisieren", fr: "Actualiser", tr: "Yenile", tw: "重新整理", uk: "Оновити", it: "Aggiornamento"), false);
        let views = CreatePopupMenu();
        viewmode::append(views);
        menu::submenu(menu, "\u{E890}", viewmode::title(), views);
        start_dir::append(menu, &dir);
        match menu::track(h, menu) as usize {
            0 => {}
            1 => { ui::nav_refresh(); reload_kept(h); }
            id if id >= ownstyle::FIRST => ownstyle::pick(h, id),
            id if (start_dir::FIRST..=start_dir::LAST).contains(&id) => start_dir::pick(h, id, &dir),
            id => viewmode::pick(h, id),
        }
        return;
    }
    let real_dir = is_real_folder_bg(&dir, ui::searching());
    let from_right_click = at.is_some();
    if use_shell_bg(desk(), full_menu_marker().exists(), from_right_click, real_dir) && try_shell_bg(h, &dir, desk(), at) {
        return;
    }
    let menu_at = at.or_else(|| { let mut pt = POINT::default(); GetCursorPos(&mut pt); Some(pt) });
    let m = CreatePopupMenu();
    let mut layouts_menu = layouts::Menu::default();
    let mut apps = super::app_menu::Menu::default();
    // One row per family: two kinds of "new", five ways to open a terminal here, six switches of how the desktop looks.
    // A column of nineteen equal rows is read from the top every time; each family is a submenu now.
    let disk = env::var_os("ProgramFiles").map(|p| PathBuf::from(p).join(r"winrust-disk\wiztree.exe")).filter(|p| p.is_file());
    let paste_lbl = t!("Вставить", "Paste", ar: "لصق", ja: "貼り付け", pt: "Colar", zh: "粘贴", es: "Pegar", de: "Einfügen", fr: "Coller", tr: "Yapıştır", tw: "貼上", uk: "Вставити", it: "Incolla");
    let new = CreatePopupMenu();
    let choices = newfile::populate(new);
    menu::submenu(m, "\u{E710}", new_label(), new);
    // Nothing usable on the clipboard: omit the paste rows instead of leaving dead grey entries at the top.
    if sh::can_paste() { menu::item(m, 3, "\u{E77F}", paste_lbl, false); }
    // Explorer's "Paste shortcut": a .lnk to each copied file or folder, right under Paste
    if sh::can_paste_link() && !in_zip() { menu::item(m, 48, "\u{E71B}", paste_shortcut_label(), false); }
    super::undo::menu::append(m);
    if console_dir(&cur_dir()) {
        let term = CreatePopupMenu();
        menu::item(term, 17, "\u{E756}", t!("Открыть командную строку здесь", "Open cmd here", ar: "فتح cmd هنا", ja: "ここでコマンド プロンプトを開く", pt: "Abrir cmd aqui", zh: "在此处打开命令提示符", es: "Abrir cmd aquí", de: "Eingabeaufforderung hier öffnen", fr: "Ouvrir l’invite de commandes ici", tr: "cmd'yi burada aç", tw: "在此處開啟命令提示字元", uk: "Відкрити командний рядок тут", it: "Apri cmd qui"), false);
        menu::item(term, 33, "\u{E7EF}", cmd_admin_label(), false);
        menu::item(term, 34, "\u{E7EF}", ps_admin_label(), false);
        if wt().is_some() { menu::item(term, 18, "\u{E756}", term_label(), false); }
        if code().is_some() { menu::item(term, 19, "\u{E943}", code_label(), false); }
        menu::submenu(m, "\u{E756}", t!("Терминал", "Terminal", ar: "الوحدة الطرفية", ja: "ターミナル", pt: "Terminal", zh: "在终端中打开", es: "Terminal", de: "Terminal", fr: "Terminal", tr: "Terminal", tw: "在終端機中開啟", uk: "Термінал", it: "Terminale"), term);
    }
    menu::sep(m);
    if !desk() {
        let sort = CreatePopupMenu();
        let (col, asc) = (SORT_COL.load(Relaxed), SORT_ASC.load(Relaxed));
        // columns of sort_rows: 0 name, 1 modified, 2 type, 3 size
        let cols = [
            (0usize, "\u{E8D2}", t!("По имени", "Name", ar: "الاسم", ja: "名前", pt: "Nome", zh: "名称", es: "Nombre", fr: "Nom", tr: "Ad", tw: "名稱", uk: "За назвою", it: "Nome")),
            (1, "\u{E787}", t!("По дате изменения", "Date modified", ar: "تاريخ التعديل", ja: "更新日時", pt: "Data de modificação", zh: "修改日期", es: "Fecha de modificación", de: "Änderungsdatum", fr: "Date de modification", tr: "Değiştirilme tarihi", tw: "修改日期", uk: "За датою зміни", it: "Ultima modifica")),
            (2, "\u{E7C3}", t!("По типу", "Type", ar: "النوع", ja: "種類", pt: "Tipo", zh: "类型", es: "Tipo", de: "Typ", tr: "Tür", tw: "類型", uk: "За типом", it: "Tipo")),
            (3, "\u{E9D9}", t!("По размеру", "Size", ar: "الحجم", ja: "サイズ", pt: "Tamanho", zh: "大小", es: "Tamaño", de: "Größe", fr: "Taille", tr: "Boyut", tw: "大小", uk: "За розміром", it: "Dimensione")),
        ];
        for (c, glyph, lbl) in cols { menu::item(sort, 20 + c, glyph, lbl, col == c); }
        menu::sep(sort);
        menu::item(sort, 30, "\u{E74A}", t!("По возрастанию", "Ascending", ar: "تصاعدي", ja: "昇順", pt: "Crescente", zh: "升序", es: "Ascendente", de: "Aufsteigend", fr: "Croissant", tr: "Artan", tw: "遞增", uk: "За зростанням", it: "Crescente"), asc);
        menu::item(sort, 31, "\u{E74B}", t!("По убыванию", "Descending", ar: "تنازلي", ja: "降順", pt: "Decrescente", zh: "降序", es: "Descendente", de: "Absteigend", fr: "Décroissant", tr: "Azalan", tw: "遞減", uk: "За спаданням", it: "Decrescente"), !asc);
        menu::sep(sort);
        menu::item(sort, 14, "\u{E8B7}", t!("Папки сверху", "Folders first", ar: "المجلدات أولًا", ja: "フォルダーを先頭に表示", pt: "Pastas primeiro", zh: "文件夹优先", es: "Carpetas primero", de: "Ordner zuerst", fr: "Dossiers en premier", tr: "Önce klasörler", tw: "資料夾優先", uk: "Теки зверху", it: "Prima le cartelle"), !mixed_marker().exists());
        if !ui::searching() && !this_pc(&cur_dir()) {
            menu::item(sort, 65, "\u{E8B3}", t!("Так во всех папках", "Use this order in all folders", ar: "استخدام هذا الترتيب في كل المجلدات", ja: "すべてのフォルダーに適用", pt: "Usar esta ordem em todas as pastas", zh: "应用到所有文件夹", cs: "Použít ve všech složkách", es: "Usar este orden en todas las carpetas", de: "Diese Sortierung für alle Ordner", fr: "Utiliser ce tri dans tous les dossiers", tr: "Tüm klasörlerde bu sıralamayı kullan", tw: "套用到所有資料夾", ko: "모든 폴더에 적용", uk: "Так в усіх теках", it: "Usa questo ordine in tutte le cartelle"), false);
        }
        let views = CreatePopupMenu();
        viewmode::append(views);
        menu::submenu(m, "\u{E890}", viewmode::title(), views);
        menu::submenu(m, "\u{E8CB}", t!("Сортировка", "Sort by", ar: "فرز حسب", ja: "並べ替え", pt: "Classificar por", zh: "排序方式", es: "Ordenar por", de: "Sortieren nach", fr: "Trier par", tr: "Sırala", tw: "排序方式", uk: "Сортування", it: "Ordina per"), sort);
        menu::item(m, 15, "\u{E91B}", t!("Предпросмотр при наведении", "Preview on hover", ar: "معاينة عند التمرير", ja: "ポイントしてプレビュー", pt: "Pré-visualizar ao passar o mouse", zh: "悬停预览", es: "Vista previa al pasar el ratón", de: "Vorschau beim Zeigen", fr: "Aperçu au survol", tr: "Üzerine gelince önizle", tw: "滑鼠游標停留時預覽", uk: "Попередній перегляд при наведенні", it: "Anteprima al passaggio del mouse"), !preview::is_off());
        // the same switch as Ctrl+H, here because nobody finds the shortcut (#264)
        menu::item(m, 16, "\u{E7B3}", t!("Скрытые элементы", "Hidden items", ar: "العناصر المخفية", ja: "隠しファイル", pt: "Itens ocultos", zh: "隐藏的项目", es: "Elementos ocultos", de: "Ausgeblendete Elemente", fr: "Éléments masqués", tr: "Gizli öğeler", tw: "隱藏的項目", uk: "Приховані елементи", it: "Elementi nascosti"), SHOW_HIDDEN.load(Relaxed));
        if SHOW_HIDDEN.load(Relaxed) {
            menu::item(m, 66, "\u{E72E}", t!("Защищённые системные файлы", "Protected operating system files", ar: "ملفات نظام التشغيل المحمية", ja: "保護されたオペレーティング システム ファイル", pt: "Arquivos protegidos do sistema operacional", zh: "受保护的操作系统文件", cs: "Chráněné soubory operačního systému", es: "Archivos protegidos del sistema operativo", de: "Geschützte Systemdateien", fr: "Fichiers protégés du système d’exploitation", tr: "Korunan işletim sistemi dosyaları", tw: "受保護的作業系統檔案", ko: "보호된 운영 체제 파일", uk: "Захищені системні файли", it: "File protetti del sistema operativo"), SHOW_SYSTEM.load(Relaxed));
        }
        menu::item(m, 13, "\u{E81C}", t!("Группировать по дате", "Group by date", ar: "تجميع حسب التاريخ", ja: "日付でグループ化", pt: "Agrupar por data", zh: "按日期分组", es: "Agrupar por fecha", de: "Nach Datum gruppieren", fr: "Grouper par date", tr: "Tarihe göre grupla", tw: "依日期分組", uk: "Групувати за датою", it: "Raggruppa per data"), group_by(&cur_dir()) == Some(Group::Date));
        menu::item(m, 58, "\u{E7C3}", t!("Группировать по типу", "Group by type", ar: "تجميع حسب النوع", ja: "種類でグループ化", pt: "Agrupar por tipo", zh: "按类型分组", es: "Agrupar por tipo", de: "Nach Typ gruppieren", fr: "Grouper par type", tr: "Türe göre grupla", tw: "依類型分組", ko: "유형별로 그룹화", uk: "Групувати за типом", it: "Raggruppa per tipo"), group_by(&cur_dir()) == Some(Group::Type));
        menu::item(m, 32, "\u{E737}", t!("Все папки в одном окне", "All folders in one window", ar: "كل المجلدات في نافذة واحدة", ja: "すべてのフォルダーを 1 つのウィンドウで", pt: "Todas as pastas em uma janela", zh: "所有文件夹使用同一窗口", es: "Todas las carpetas en una ventana", de: "Alle Ordner in einem Fenster", fr: "Tous les dossiers dans une seule fenêtre", tr: "Tüm klasörler tek pencerede", tw: "所有資料夾使用同一視窗", uk: "Усі теки в одному вікні", it: "Tutte le cartelle in un'unica finestra"), single_marker().exists());
        start_dir::append(m, &cur_dir());
        menu::item(m, 47, "\u{E9D9}", t!("Автовычисление размеров папок", "Auto-calculate folder sizes", ar: "حساب أحجام المجلدات تلقائيًا", ja: "フォルダーサイズを自動計算", pt: "Calcular tamanho das pastas automaticamente", zh: "自动计算文件夹大小", es: "Calcular tamaño de carpetas automáticamente", de: "Ordnergrößen automatisch berechnen", fr: "Calculer automatiquement la taille des dossiers", tr: "Klasör boyutlarını otomatik hesapla", tw: "自動計算資料夾大小", ko: "폴더 크기 자동 계산", cs: "Automaticky počítat velikost složek", uk: "Автоматично обчислювати розміри тек", it: "Calcola automaticamente le dimensioni delle cartelle"), auto_sizes_marker().exists());
        menu::item(m, 49, "\u{E8B7}", t!("Открывать .zip файлы приложением по умолчанию", "Open .zip files with the default app", ar: "فتح ملفات .zip بالتطبيق الافتراضي", ja: ".zip ファイルを既定のアプリで開く", pt: "Abrir arquivos .zip com o aplicativo padrão", zh: "使用默认应用打开 .zip 文件", cs: "Otevírat soubory .zip ve výchozí aplikaci", es: "Abrir archivos .zip con la aplicación predeterminada", de: ".zip-Dateien mit der Standard-App öffnen", fr: "Ouvrir les fichiers .zip avec l’application par défaut", tr: ".zip dosyalarını varsayılan uygulamayla aç", tw: "使用預設應用程式開啟 .zip 檔案", ko: "기본 앱으로 .zip 파일 열기", uk: "Відкривати .zip файли програмою за замовчуванням", it: "Apri i file .zip con l'app predefinita"), zip_default_app());
        menu::item(m, 63, "\u{E74D}", ask_delete::label(), ask_delete::on());
        menu::item(m, 57, "\u{E712}", full_menu_label(), full_menu_marker().exists());
        menu::sep(m);
        if can_calc_folder_sizes(&cur_dir()) && ST.with_borrow(|st| st.rows.iter().chain(st.hidden.iter().flatten()).any(|r| r.dir && !r.hdr)) {
            menu::item(m, 46, "\u{E9D9}", calc_all_sizes_label(), false);
        }
        menu::item(m, 4, "\u{E72C}", t!("Обновить", "Refresh", ar: "التحديث", ja: "最新の情報に更新", pt: "Atualizar", zh: "刷新", es: "Actualizar", de: "Aktualisieren", fr: "Actualiser", tr: "Yenile", tw: "重新整理", uk: "Оновити", it: "Aggiornamento"), false);
        if disk.is_some() { menu::item(m, 6, "\u{EDA2}", t!("Занятое место (WinRust Disk)", "Disk usage (WinRust Disk)", ar: "استخدام القرص (WinRust Disk)", ja: "ディスク使用量 (WinRust Disk)", pt: "Uso do disco (WinRust Disk)", zh: "磁盘占用（WinRust Disk）", es: "Uso del disco (WinRust Disk)", de: "Speicherbelegung (WinRust Disk)", fr: "Utilisation du disque (WinRust Disk)", tr: "Disk kullanımı (WinRust Disk)", tw: "磁碟使用量（WinRust Disk）", uk: "Зайняте місце (WinRust Disk)", it: "Utilizzo del disco (WinRust Disk)"), false); }
        menu::item(m, 5, "\u{E946}", t!("Свойства", "Properties", ar: "خصائص", ja: "プロパティ", pt: "Propriedades", zh: "属性", es: "Propiedades", de: "Eigenschaften", fr: "Propriétés", tr: "Özellikler", tw: "內容", uk: "Властивості", it: "Proprietà"), false);
        if real_dir { menu::item(m, MENU_MORE as usize, "\u{E712}", more_label(), false); }
    } else {
        let sort = CreatePopupMenu();
        menu::item(sort, 8, "\u{E8D2}", t!("Упорядочить значки по имени", "Sort icons by name", ar: "فرز الرموز حسب الاسم", ja: "名前順にアイコンを並べ替え", pt: "Classificar ícones por nome", zh: "按名称排列图标", es: "Ordenar íconos por nombre", de: "Symbole nach Name sortieren", fr: "Trier les icônes par nom", tr: "Simgeleri ada göre sırala", tw: "依名稱排列圖示", uk: "Упорядкувати значки за назвою", it: "Ordina le icone per nome"), false);
        menu::item(sort, 9, "\u{E787}", t!("Упорядочить значки по дате", "Sort icons by date", ar: "فرز الرموز حسب التاريخ", ja: "日付順にアイコンを並べ替え", pt: "Classificar ícones por data", zh: "按日期排列图标", es: "Ordenar íconos por fecha", de: "Symbole nach Datum sortieren", fr: "Trier les icônes par date", tr: "Simgeleri tarihe göre sırala", tw: "依日期排列圖示", uk: "Упорядкувати значки за датою", it: "Ordina le icone per data"), false);
        menu::item(sort, 12, "\u{E7C3}", t!("Упорядочить значки по типу", "Sort icons by type", ar: "فرز الرموز حسب النوع", ja: "種類順にアイコンを並べ替え", pt: "Classificar ícones por tipo", zh: "按类型排列图标", cs: "Seřadit ikony podle typu", es: "Ordenar íconos por tipo", de: "Symbole nach Typ sortieren", fr: "Trier les icônes par type", tr: "Simgeleri türe göre sırala", tw: "依類型排列圖示", ko: "종류별로 아이콘 정렬", uk: "Упорядкувати значки за типом", it: "Ordina le icone per tipo"), false);
        menu::item(sort, 10, "\u{E9D9}", t!("Упорядочить значки по размеру", "Sort icons by size", ar: "فرز الرموز حسب الحجم", ja: "サイズ順にアイコンを並べ替え", pt: "Classificar ícones por tamanho", zh: "按大小排列图标", es: "Ordenar íconos por tamaño", de: "Symbole nach Größe sortieren", fr: "Trier les icônes par taille", tr: "Simgeleri boyuta göre sırala", tw: "依大小排列圖示", uk: "Упорядкувати значки за розміром", it: "Ordina le icone per dimensione"), false);
        menu::submenu(m, "\u{E8CB}", t!("Сортировка", "Sort by", ar: "فرز حسب", ja: "並べ替え", pt: "Classificar por", zh: "排序方式", es: "Ordenar por", de: "Sortieren nach", fr: "Trier par", tr: "Sırala", tw: "排序方式", uk: "Сортування", it: "Ordina per"), sort);
        let view = CreatePopupMenu();
        let sizes = CreatePopupMenu();
        // Explorer's three names, plus the step between that only we have
        for (id, size, name) in [(43usize, 125, Some(viewmode::large_label())), (42, 100, Some(viewmode::medium_label())), (41, 85, None), (40, 75, Some(viewmode::small_label()))] {
            menu::item(sizes, id, "\u{E8A9}", &name.map_or_else(|| format!("{size}%"), |n| format!("{n} ({size}%)")), desktop_scale() == size);
        }
        menu::submenu(view, "\u{E8A9}", t!("Размер значков рабочего стола", "Desktop icon size", ar: "حجم رموز سطح المكتب", ja: "デスクトップ アイコンのサイズ", pt: "Tamanho dos ícones da área de trabalho", zh: "桌面图标大小", es: "Tamaño de los iconos del escritorio", de: "Größe der Desktopsymbole", fr: "Taille des icônes du bureau", tr: "Masaüstü simge boyutu", tw: "桌面圖示大小", uk: "Розмір значків робочого стола", it: "Dimensione delle icone del desktop"), sizes);
        let labels = CreatePopupMenu();
        for (id, size, name) in [
            (62usize, 125, t!("Крупный", "Large", ar: "كبير", ja: "大", pt: "Grande", zh: "大", cs: "Velká", es: "Grande", de: "Groß", fr: "Grande", tr: "Büyük", tw: "大", ko: "크게", uk: "Великий", it: "Grande")),
            (61, 100, t!("Обычный", "Normal", ar: "عادي", ja: "標準", pt: "Normal", zh: "正常", cs: "Normální", es: "Normal", de: "Normal", fr: "Normale", tr: "Normal", tw: "標準", ko: "보통", uk: "Звичайний", it: "Normale")),
            (60, 85, t!("Мелкий", "Small", ar: "صغير", ja: "小", pt: "Pequeno", zh: "小", cs: "Malá", es: "Pequeño", de: "Klein", fr: "Petite", tr: "Küçük", tw: "小", ko: "작게", uk: "Дрібний", it: "Piccola")),
        ] {
            menu::item(labels, id, "\u{E8D2}", name, desktop_label_size() == size);
        }
        menu::submenu(view, "\u{E8D2}", t!("Размер подписей значков", "Icon label size", ar: "حجم تسمية الرمز", ja: "アイコン名の文字サイズ", pt: "Tamanho do texto dos ícones", zh: "图标文字大小", cs: "Velikost popisků ikon", es: "Tamaño del texto de los iconos", de: "Größe der Symbolbeschriftung", fr: "Taille du texte des icônes", tr: "Simge yazısı boyutu", tw: "圖示文字大小", ko: "아이콘 글자 크기", uk: "Розмір підписів значків", it: "Dimensione delle etichette delle icone"), labels);
        menu::item(view, 67, "\u{E8D2}", super::shadow::label(), super::shadow::desktop_label_shadows());
        menu::item(view, 11, "\u{E80A}", t!("Выровнять значки", "Arrange icons", ar: "ترتيب الرموز", ja: "アイコンの整列", pt: "Alinhar ícones", zh: "排列图标", es: "Organizar íconos", de: "Symbole anordnen", fr: "Organiser les icônes", tr: "Simgeleri düzenle", tw: "排列圖示", uk: "Упорядкувати значки", it: "Disponi icone"), false);
        menu::item(view, 69, "\u{E8CB}", t!("Динамическая автосортировка", "Dynamic auto-sort", zh: "动态自动排序", tw: "動態自動排序", it: "Ordinamento automatico dinamico"), desk::autosort::enabled());
        let lbl = if icons_hidden() { t!("Показать значки рабочего стола", "Show desktop icons", ar: "إظهار رموز سطح المكتب", ja: "デスクトップ アイコンを表示", pt: "Mostrar ícones da área de trabalho", zh: "显示桌面图标", es: "Mostrar íconos del escritorio", de: "Desktopsymbole anzeigen", fr: "Afficher les icônes du bureau", tr: "Masaüstü simgelerini göster", tw: "顯示桌面圖示", uk: "Показувати значки робочого стола", it: "Mostra le icone del desktop") } else { t!("Скрыть значки рабочего стола", "Hide desktop icons", ar: "إخفاء رموز سطح المكتب", ja: "デスクトップ アイコンを非表示", pt: "Ocultar ícones da área de trabalho", zh: "隐藏桌面图标", es: "Ocultar íconos del escritorio", de: "Desktopsymbole ausblenden", fr: "Masquer les icônes du bureau", tr: "Masaüstü simgelerini gizle", tw: "隱藏桌面圖示", uk: "Приховати значки робочого стола", it: "Nascondi le icone del desktop") };
        menu::item(view, 7, "\u{E7B3}", lbl, false);
        menu::item(view, 45, "\u{E74D}", t!("Показать корзину", "Show Recycle Bin", ar: "إظهار سلة المحذوفات", ja: "ごみ箱を表示", pt: "Mostrar Lixeira", zh: "显示回收站", es: "Mostrar Papelera de reciclaje", de: "Papierkorb anzeigen", fr: "Afficher la Corbeille", tr: "Geri Dönüşüm Kutusu'nu göster", tw: "顯示資源回收筒", ko: "휴지통 표시", uk: "Показати Кошик", it: "Mostra il Cestino"), !bin_hidden());
        menu::item(view, 63, "\u{E74D}", ask_delete::label(), ask_delete::on());
        menu::item(view, viewmode::ICONS_ONLY, "\u{E8A5}", icons_only::label(), icons_only::on());
        menu::item(view, 44, "\u{E790}", t!("Стиль WinRust для меню значков", "Use WinRust theme for icon menus", ar: "استخدام سمة WinRust لقوائم الرموز",
            ja: "アイコンのメニューに WinRust テーマを使う", pt: "Usar o tema WinRust nos menus dos ícones",
            zh: "图标右键菜单使用 WinRust 主题", es: "Usar el tema de WinRust para los menús de iconos",
            de: "WinRust-Design für Symbolmenüs verwenden", fr: "Utiliser le thème WinRust pour les menus d’icônes",
            tr: "Simge menüleri için WinRust temasını kullan", tw: "圖示選單使用 WinRust 佈景主題",
            ko: "아이콘 메뉴에 WinRust 테마 사용", uk: "Стиль WinRust для меню значків", it: "Usa il tema WinRust per i menu delle icone"), desktop_menu_theme().exists());
        let program = folder_program();
        menu::item(view, 64, "\u{E8B7}", &folder_program_label(program.as_deref()), program.is_some());
        menu::item(view, 57, "\u{E712}", full_menu_label(), full_menu_marker().exists());
        menu::submenu(m, "\u{E890}", t!("Просмотр", "View", ar: "عرض", ja: "表示", pt: "Exibir", zh: "查看", es: "Ver", de: "Ansicht", fr: "Affichage", tr: "Görünüm", tw: "檢視", uk: "Перегляд", it: "Visualizza"), view);
        layouts_menu.append(m, layouts::Store::local());
        apps.append(m);
        menu::sep(m);
        menu::item(m, 4, "\u{E72C}", t!("Обновить", "Refresh", ar: "التحديث", ja: "最新の情報に更新", pt: "Atualizar", zh: "刷新", es: "Actualizar", de: "Aktualisieren", fr: "Actualiser", tr: "Yenile", tw: "重新整理", uk: "Оновити", it: "Aggiornamento"), false);
        if disk.is_some() { menu::item(m, 6, "\u{EDA2}", t!("Занятое место (WinRust Disk)", "Disk usage (WinRust Disk)", ar: "استخدام القرص (WinRust Disk)", ja: "ディスク使用量 (WinRust Disk)", pt: "Uso do disco (WinRust Disk)", zh: "磁盘占用（WinRust Disk）", es: "Uso del disco (WinRust Disk)", de: "Speicherbelegung (WinRust Disk)", fr: "Utilisation du disque (WinRust Disk)", tr: "Disk kullanımı (WinRust Disk)", tw: "磁碟使用量（WinRust Disk）", uk: "Зайняте місце (WinRust Disk)", it: "Utilizzo del disco (WinRust Disk)"), false); }
        menu::item(m, 5, "\u{E946}", t!("Свойства", "Properties", ar: "خصائص", ja: "プロパティ", pt: "Propriedades", zh: "属性", es: "Propiedades", de: "Eigenschaften", fr: "Propriétés", tr: "Özellikler", tw: "內容", uk: "Властивості", it: "Proprietà"), false);
        menu::sep(m);
        menu::item(m, 56, "\u{E710}", t!("Новый фенс", "New fence", ja: "フェンスを新規作成", pt: "Nova cerca", zh: "新建收纳格", es: "Nueva valla", de: "Neuer Fence", fr: "Nouvelle fence", tr: "Yeni çit", tw: "新建收納格", ko: "새 펜스", uk: "Новий фенс", it: "Nuova fence"), false);
        menu::sep(m);
        menu::item(m, 35, "\u{E7F4}", t!("Параметры экрана", "Display settings", ar: "إعدادات العرض", ja: "ディスプレイ設定", pt: "Configurações de exibição", zh: "显示设置", es: "Configuración de pantalla", de: "Anzeigeeinstellungen", fr: "Paramètres d’affichage", tr: "Ekran ayarları", tw: "顯示設定", uk: "Параметри екрана", it: "Impostazioni schermo"), false);
        menu::item(m, 36, "\u{E771}", t!("Персонализация", "Personalize", ar: "إضفاء طابع شخصي", ja: "個人用設定", pt: "Personalizar", zh: "个性化", es: "Personalizar", de: "Anpassen", fr: "Personnaliser", tr: "Kişiselleştir", tw: "個人化", uk: "Персоналізація", it: "Personalizza"), false);
    }
    let id = menu::track_at(h, m, at);
    if apps.run(h, id) || choices.run_at(h, id, at) { return; }
    let dir = cur_dir();
    match id {
        90 | 91 | 1000.. if desk() => return layouts_menu.run(h, id),
        69 if desk() => {
            if desk::autosort::enabled() { desk::autosort::disable(); return; }
            let list = ST.with_borrow(|st| st.list);
            let before = desk::snapshot(list).0;
            if !layouts::before_arrange(h) { return; }
            let rule = desk::autosort::enable();
            SORT_COL.store(rule.col, Relaxed);
            SORT_ASC.store(rule.asc, Relaxed);
            reload(h);
            let after = desk::snapshot(list).0;
            super::undo::record_layout(before, after);
            return;
        }
        7 => return set_icons_hidden(!icons_hidden()), // the list is still filled: no reload (#267)
        46 => { calc_dir_folder_sizes(h, false, None); return; }
        47 => {
            flip_marker(&auto_sizes_marker());
            if auto_sizes_marker().exists() {
                maybe_auto_calc_folder_sizes(h, &dir);
            } else {
                cancel_dir_sizes();
            }
            return;
        }
        45 => toggle_bin_hidden(), // the reload below adds or removes the Recycle Bin row (#1073)
        56 => { fences::create(h, Some(at)); return; } // a new fence next to the pointer
        _ if (viewmode::FIRST..=viewmode::CHECKS).contains(&(id as usize)) => return viewmode::pick(h, id as usize),
        _ if (ownstyle::FIRST..=ownstyle::LAST).contains(&(id as usize)) => return ownstyle::pick(h, id as usize),
        _ if (start_dir::FIRST..=start_dir::LAST).contains(&(id as usize)) => return start_dir::pick(h, id as usize, &dir),
        44 => return flip_marker(&desktop_menu_theme()),
        49 => return flip_marker(&zip_default_marker()),
        63 => return ask_delete::flip(),
        57 => return flip_marker(&full_menu_marker()),
        64 => return switch_folder_program(h),
        16 => toggle_show_hidden(), // the reload below lists them
        66 => toggle_show_system(),
        17 => open_cmd(&dir),
        33 | 34 => return open_admin(h, &dir, id == 34),
        35 => return winrust_common::settings::open("ms-settings:display"),
        36 => return winrust_common::settings::open("ms-settings:personalization"),
        20..=23 | 30 | 31 if !desk() && ui::searching() => { // the hits in place: a reload would close the search
            let (col, asc) = if id < 30 { (id as usize - 20, SORT_ASC.load(Relaxed)) } else { (SORT_COL.load(Relaxed), id == 30) };
            return sort_column(h, ST.with_borrow(|st| st.list), col, asc);
        }
        20..=23 => { SORT_COL.store(id as usize - 20, Relaxed); folders::remember_sort(h, &dir); } // the reload below sorts again
        30 | 31 => { SORT_ASC.store(id == 30, Relaxed); folders::remember_sort(h, &dir); }
        65 => folders::sort_everywhere(h),
        13 => flip_group(&dir, Group::Date),
        58 => flip_group(&dir, Group::Type),
        14 => flip_marker(&mixed_marker()),
        15 => { flip_marker(&preview::off_marker()); preview::reset_off_cache(); }
        18 => open_term(h, &dir),
        19 => open_code(h, std::slice::from_ref(&dir)),
        32 => flip_marker(&single_marker()),
        40..=43 => set_desktop_scale(DESKTOP_SIZES[id as usize - 40]), // keep saved icon positions, mapped to the new grid
        60..=62 if desk() => set_desktop_label_size(LABEL_SIZES[id as usize - 60]),
        67 if desk() => return super::shadow::toggle(h, ST.with_borrow(|st| st.list)),
        8..=12 => { // the saved cells are dropped: reload lays every icon out again, down the columns in sort order
            let list = ST.with_borrow(|st| st.list);
            let before = desk::snapshot(list).0;
            if !layouts::before_arrange(h) { return; }
            if let Some(col) = listing::desk_sort_col(id) { SORT_COL.store(col, Relaxed); SORT_ASC.store(true, Relaxed); }
            desk::autosort::note_sort(listing::desk_sort_col(id), true);
            reload(h);
            let after = desk::snapshot(list).0;
            super::undo::record_layout(before, after);
            return;
        }
        6 => { // wiztree takes the drive letter and asks for admin rights itself
            let drive: String = dir.to_string_lossy().chars().take(2).collect();
            if let Some(exe) = disk { let _ = std::process::Command::new(exe).arg(drive).spawn(); }
        }
        3 => return paste_here(h, &dir),
        48 => {
            let made = paste_shortcuts(h, &dir);
            reload(h);
            if !desk() && !made.is_empty() { select_paths(&made); }
            return;
        }
        28 => return undo_last(h),
        29 => return redo_last(h),
        5 => properties(&dir),
        id if id == MENU_MORE as i32 && !desk() && real_dir => {
            try_shell_bg(h, &dir, false, menu_at);
            return;
        }
        _ => {}
    }
    if id != 0 { reload_kept(h); }
    if id == 23 && !desk() { calc_dir_folder_sizes(h, true, None); }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn full_windows_menu_applies_to_desktop_and_right_clicked_real_folders() {
        // Desktop background (#2584): follows full_menu regardless of click source or real_dir.
        assert!(use_shell_bg(true, true, true, true));
        assert!(use_shell_bg(true, true, false, false));
        assert!(!use_shell_bg(true, false, true, true));
        assert!(!use_shell_bg(true, false, false, false));
        // Folder background (#2882): requires full_menu, right-click (not 3-lines toolbar button), and a real directory.
        assert!(use_shell_bg(false, true, true, true));
        assert!(!use_shell_bg(false, false, true, true));
        assert!(!use_shell_bg(false, true, false, true)); // 3-lines button keeps WinRust's own folder settings menu
        assert!(!use_shell_bg(false, true, true, false)); // virtual / zip / This PC / search view stays on WinRust's menu
        assert!(!use_shell_bg(false, false, false, false));
    }

    #[test]
    fn real_folder_bg_excludes_virtual_zip_and_search_views() {
        let dir = std::env::temp_dir().join(format!("rx-real-folder-bg-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let zip_inner = dir.join("archive.zip").join("sub");
        fs::write(dir.join("archive.zip"), b"PK").unwrap();

        assert!(is_real_folder_bg(&dir, false));
        assert!(!is_real_folder_bg(&dir, true)); // search results view
        assert!(!is_real_folder_bg(Path::new(THIS_PC), false));
        assert!(!is_real_folder_bg(Path::new(BIN), false));
        assert!(!is_real_folder_bg(&zip_inner, false));
        assert!(!is_real_folder_bg(&PathBuf::from(sh::PORTABLE).join("Phone"), false));
        assert!(!is_real_folder_bg(&dir.join("missing"), false));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn bg_menu_ids_are_disjoint_from_viewmode_and_ownstyle() {
        let bg_ids: &[usize] = &[
            1, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19,
            20, 21, 22, 23, 30, 31, 32, 33, 34, 35, 36, 40, 41, 42, 43, 44,
            45, 46, 47, 48, 49, 57, 58, 60, 61, 62, 63, 64, 65, 66, 90, 91,
        ];
        for &id in bg_ids {
            assert!(!(viewmode::FIRST..=viewmode::CHECKS).contains(&id), "bg_menu id {id} collides with viewmode");
            assert!(!(ownstyle::FIRST..=ownstyle::LAST).contains(&id), "bg_menu id {id} collides with ownstyle");
        }
        assert!((viewmode::FIRST..=viewmode::CHECKS).contains(&viewmode::ICONS_ONLY));
        assert!(!(ownstyle::FIRST..=ownstyle::LAST).contains(&viewmode::ICONS_ONLY));
    }
}
