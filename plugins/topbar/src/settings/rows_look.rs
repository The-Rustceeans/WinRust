//! Bar settings rows: theme/colors (section 0) and saved looks (section 1).

use super::*;

/// The theme and colours are picked in WinRust Settings. Tests walk every row, whatever this computer has installed.
pub(super) fn in_settings() -> bool {
    !cfg!(test) && crate::winrust_settings().is_some()
}

/// The sections' names: without the theme and colours, the first one says what is left in it.
pub(super) fn named(mut all: [(&'static str, &'static str, &'static str); 12]) -> [(&'static str, &'static str, &'static str); 12] {
    if in_settings() {
        all[0].1 = t!("Прозрачность и затемнение", "Transparency and dimming", ar: "الشفافية والتعتيم", ja: "透明度と減光", pt: "Transparência e escurecimento", zh: "透明与变暗", es: "Transparencia y atenuación", de: "Transparenz und Abdunkeln", fr: "Transparence et assombrissement", tr: "Saydamlık ve karartma", tw: "透明與變暗", ko: "투명도 및 어둡게", uk: "Прозорість і затемнення", it: "Trasparenza e attenuazione");
        all[0].2 = "";
    }
    all
}

pub(super) unsafe fn theme_rows() -> Vec<Row> {
    use i18n::style::{self as st, ALL, PALS};
    // where WinRust Settings is installed its Personalization picks the theme and colours; the bar alone keeps them here
    let own = !in_settings();
    let mut v = vec![head(t!("Тема", "Theme", ar: "السمة", ja: "テーマ", pt: "Tema", zh: "主题", es: "Tema", de: "Design", fr: "Thème", tr: "Tema", tw: "佈景主題", ko: "테마", uk: "Тема", it: "Tema"))];
    if own {
        if st::custom_colors().is_some() && !st::following_windows() {
            v.push(Row::new(t!("Цвета вашего вида остаются при смене темы", "Your look's colors stay on when you switch the theme", ar: "تبقى ألوان مظهرك مفعّلة عند تبديل السمة", ja: "テーマを切り替えても外観の色はそのままです", pt: "As cores da sua aparência continuam ao trocar o tema", zh: "切换主题时，外观的颜色保持不变", es: "Los colores de tu aspecto se mantienen al cambiar el tema", tw: "切換佈景主題時，外觀的色彩會維持不變", uk: "Кольори вашого вигляду залишаються під час зміни теми", fr: "Les couleurs de votre apparence restent quand vous changez de thème", de: "Die Farben Ihres Designs bleiben beim Wechsel des Themas erhalten", tr: "Temayı değiştirdiğinizde görünümünüzün renkleri kalır", it: "I colori del tuo aspetto restano attivi quando cambi tema"), Kind::Note, |_| {}));
        }
        for (k, &s) in ALL.iter().enumerate() {
            v.push(radio(style_name(s), s == style(), move || {
                st::set_style(s);
                relook(false);
            }).swatch(PALS[k].accent).hint(if s.beta() { "BETA" } else { "" }));
        }
        v.push(head(t!("Цвета поверх темы", "Colors on top of the theme", ar: "الألوان فوق السمة", ja: "テーマの上に適用する色", pt: "Cores sobre o tema", zh: "在主题之上的颜色", es: "Colores sobre el tema", de: "Farben über dem Design", fr: "Couleurs personnalisées par-dessus le thème", tr: "Temanın üstüne renk ekle", tw: "覆蓋於佈景主題上的色彩", ko: "테마 색상 사용자 지정", uk: "Кольори поверх теми", it: "Colori sopra il tema")));
        let names = [
            t!("Фон", "Background", ar: "الخلفية", ja: "背景", pt: "Fundo", zh: "背景", es: "Fondo", de: "Hintergrund", fr: "Arrière-plan", tr: "Arka plan", tw: "背景", ko: "배경", uk: "Тло", it: "Sfondo"),
            t!("Линии и рамки", "Lines and borders", ar: "الخطوط والحدود", ja: "線と枠", pt: "Linhas e bordas", zh: "线条与边框", es: "Líneas y bordes", de: "Linien und Rahmen", fr: "Lignes et bordures", tr: "Çizgiler ve kenarlıklar", tw: "線條與邊框", ko: "선 및 테두리", uk: "Лінії та рамки", it: "Linee e bordi"),
            t!("Наведение", "Hover", ar: "عند التمرير", ja: "ホバー", pt: "Passar o mouse", zh: "悬停", es: "Al pasar el puntero", fr: "Survol", tr: "Üzerine gelince", tw: "滑鼠停留時", ko: "마우스를 올렸을 때", uk: "Наведення", it: "Al passaggio"),
            t!("Нажатие и выбранное", "Pressed and selected", ar: "مضغوط ومحدد", ja: "押下中と選択中", pt: "Pressionado e selecionado", zh: "按下和选中", es: "Presionado y seleccionado", de: "Gedrückt und ausgewählt", fr: "Enfoncé et sélectionné", tr: "Basılı ve seçili", tw: "按下與選取", ko: "눌림 및 선택", uk: "Натиснуте та вибране", it: "Premuto e selezionato"),
            t!("Акцент", "Accent", ar: "لون التمييز", ja: "アクセント", pt: "Destaque", zh: "强调色", es: "Énfasis", de: "Akzent", fr: "Accentuation", tr: "Vurgu", tw: "強調色", ko: "강조색", uk: "Акцент", it: "Accento"),
            t!("Текст", "Text", ar: "النص", ja: "テキスト", pt: "Texto", zh: "文本", es: "Texto", fr: "Texte", tr: "Metin", tw: "文字", ko: "글자 크기", uk: "Текст", it: "Testo"),
            t!("Второстепенный текст", "Secondary text", ar: "النص الثانوي", ja: "補助テキスト", pt: "Texto secundário", zh: "次要文本", es: "Texto secundario", de: "Sekundärer Text", fr: "Texte secondaire", tr: "İkincil metin", tw: "次要文字", ko: "보조 텍스트", uk: "Другорядний текст", it: "Testo secondario"),
        ];
        let cur = st::custom_colors().unwrap_or([u32::MAX; 7]);
        let p = st::pal();
        let now = [p.bg, p.line, p.hover, p.active, p.accent, p.text, p.dim]; // what is shown now: the dialog starts there
        for (i, n) in names.into_iter().enumerate() {
            let mine = if cur[i] != u32::MAX { t!("свой", "custom", ar: "مخصص", ja: "カスタム", pt: "personalizada", zh: "自定义", es: "personalizado", de: "eigene", fr: "personnalisé", tr: "özel", tw: "自訂", ko: "사용자 지정", uk: "власний", it: "personalizzato") } else { "" };
            v.push(Row::new(n, Kind::Action, move |_| pick_color(i, now[i])).swatch(now[i]).hint(mine));
        }
        v.push(Row::new(t!("Вернуть цвета темы", "Back to the theme's colors", ar: "العودة إلى ألوان السمة", ja: "テーマの色に戻す", pt: "Voltar às cores do tema", zh: "恢复主题颜色", es: "Volver a los colores del tema", de: "Zurück zu den Farben des Designs", fr: "Rétablir les couleurs du thème", tr: "Temanın renklerine dön", tw: "還原為佈景主題色彩", ko: "테마 색상으로 되돌리기", uk: "Повернути кольори теми", it: "Torna ai colori del tema"), Kind::Danger, |_| {
            st::reset_custom();
            relook(false);
        }));
    } else {
        v.clear();
    }
    v.push(head(t!("Прозрачность", "Transparency", ar: "الشفافية", ja: "透明度", pt: "Transparência", zh: "透明度", es: "Transparencia", de: "Transparenz", fr: "Transparence", tr: "Saydamlık", tw: "透明度", ko: "투명도", uk: "Прозорість", it: "Trasparenza")));
    let opts: Vec<_> = st::OPACITIES.into_iter().map(|v| (v, pct(v))).collect();
    v.push(choice(t!("Непрозрачность панели", "Bar opacity", ar: "عتامة الشريط", ja: "バーの不透明度", pt: "Opacidade da barra", zh: "任务栏不透明度", es: "Opacidad de la barra", de: "Deckkraft der Leiste", fr: "Opacité de la barre", tr: "Çubuk opaklığı", tw: "工作列不透明度", ko: "작업 표시줄 불투명도", uk: "Непрозорість панелі", it: "Opacità della barra"), &opts, st::bar_opacity(), |v| {
        st::set_bar_opacity(v);
        relook(false);
    }));
    v.push(toggle(t!("Прозрачный фон превью окон", "Transparent preview background", ja: "プレビューの背景を透過", pt: "Fundo transparente nas prévias", zh: "透明预览背景", es: "Fondo transparente de la vista previa", tw: "視窗預覽透明背景", uk: "Прозорий фон попереднього перегляду вікон", ar: "خلفية معاينة شفافة", fr: "Fond transparent des aperçus", de: "Transparenter Hintergrund der Vorschau", tr: "Saydam önizleme arka planı", it: "Sfondo trasparente delle anteprime"), opt(Opt::PreviewGlass) != 0, || flip(Opt::PreviewGlass)));
    v.push(toggle(t!("Плоская панель", "Flat bar", ja: "フラットなタスクバー", pt: "Barra plana", zh: "扁平任务栏", cs: "Plochý panel", es: "Barra plana", de: "Flache Leiste", fr: "Barre plate", tr: "Düz çubuk", tw: "平面工作列", ko: "평면 작업 표시줄", uk: "Пласка панель", ar: "شريط مسطح", it: "Barra piatta"), opt(Opt::FlatBar) != 0, || {
        flip(Opt::FlatBar);
        relook(false);
        second::invalidate();
    }).hint(t!("Без полоски и подсветки у края", "No edge line or glow", ja: "縁の線と光沢なし", pt: "Sem linha nem brilho na borda", zh: "无边缘线条和光泽", cs: "Bez linky a záře u okraje", es: "Sin línea ni brillo en el borde", de: "Ohne Kantenlinie und Schimmer", fr: "Sans ligne ni reflet sur le bord", tr: "Kenar çizgisi ve parıltı olmadan", tw: "無邊緣線條與光澤", ko: "가장자리 선과 광택 없음", uk: "Без смужки й підсвічування біля краю", ar: "بلا خط حافة أو توهج", it: "Senza linea né alone sul bordo")));
    v.push(head(t!("Затемнение", "Dimming", ja: "減光", pt: "Escurecimento", zh: "自动变暗", cs: "Ztmavení", es: "Atenuación", de: "Abdunkeln", fr: "Assombrissement", tr: "Karartma", tw: "閒置變暗", ko: "어둡게 하기", uk: "Затемнення", ar: "التعتيم", it: "Attenuazione")));
    v.push(toggle(t!("Затемнять панель при простое", "Dim the taskbar when idle", ja: "アイドル時にタスクバーを暗くする", pt: "Escurecer a barra quando ociosa", zh: "空闲时调暗任务栏", cs: "Ztmavit panel při nečinnosti", es: "Atenuar la barra cuando está inactiva", de: "Leiste im Leerlauf abdunkeln", fr: "Assombrir la barre inactive", tr: "Boştayken çubuğu karart", tw: "閒置時調暗工作列", ko: "유휴 상태에서 작업 표시줄 어둡게 하기", uk: "Затемнювати панель під час простою", ar: "تعتيم شريط المهام عند الخمول", it: "Attenua la barra quando è inattiva"), crate::dim::enabled(), || {
        flip(Opt::DimIdle);
        relook(false);
    }).hint(t!("Снижает выгорание OLED; возвращается при наведении и открытии меню", "Helps prevent OLED burn-in; reveals on hover and open flyouts", ar: "يساعد على منع احتراق OLED؛ يظهر عند التمرير وفتح النوافذ المنبثقة", ja: "OLED の焼き付きを抑え、ホバーやメニュー表示で元に戻ります", pt: "Ajuda a evitar burn-in em OLED; volta ao passar o mouse e abrir menus", zh: "减少 OLED 烧屏；悬停或打开菜单时恢复亮度", cs: "Omezuje vypalování OLED; rozjasní se při najetí myší nebo otevření nabídky", es: "Ayuda a evitar el quemado en OLED; se ilumina al pasar el ratón y abrir menús", de: "Schont OLED-Displays; hellt sich beim Zeigen und Öffnen von Menüs auf", fr: "Limite le marquage OLED ; s'éclaircit au survol et à l'ouverture des menus", tr: "OLED yanmasını azaltır; üzerine gelince ve menüler açılınca aydınlanır", tw: "減少 OLED 烙印；游標懸停或開啟選單時恢復亮度", ko: "OLED 번인을 줄이고 마우스를 올리거나 메뉴를 열면 밝아집니다", uk: "Зменшує вигоряння OLED; відновлюється під час наведення та відкриття меню", it: "Aiuta a prevenire il burn-in degli OLED; ricompare al passaggio del mouse e con i riquadri aperti")));
    let strengths: Vec<(u32, String)> = crate::dim::STRENGTH_CHOICES.into_iter().map(|s| (s, pct(s))).collect();
    v.push(choice(t!("Степень затемнения", "Dim strength", ar: "قوة التعتيم", ja: "減光の強さ", pt: "Intensidade do escurecimento", zh: "变暗强度", cs: "Síla ztmavení", es: "Intensidad de atenuación", de: "Abdunklungsstärke", fr: "Intensité d'assombrissement", tr: "Karartma gücü", tw: "變暗強度", ko: "어둡기 강도", uk: "Ступінь затемнення", it: "Intensità dell'attenuazione"), &strengths, crate::dim::strength(), |s| {
        crate::set_opt(Opt::DimStrength, if s == crate::dim::DEFAULT_STRENGTH { 0 } else { s });
    }));
    let delays: Vec<(u32, String)> = crate::dim::DELAY_CHOICES
        .into_iter()
        .map(|(opt_v, ms)| {
            let label = if ms == 0 {
                t!("Сразу", "Immediately", ar: "فورًا", ja: "すぐ", pt: "Imediatamente", zh: "立即", cs: "Ihned", es: "Al instante", de: "Sofort", fr: "Immédiatement", tr: "Hemen", tw: "立即", ko: "즉시", uk: "Одразу", it: "Subito").to_string()
            } else {
                tf!("{} с", "{} s", ar: "{} ثانية", ja: "{} 秒", pt: "{} s", zh: "{} 秒", cs: "{} s", es: "{} s", de: "{} s", fr: "{} s", tr: "{} sn", tw: "{} 秒", ko: "{}초", uk: "{} с", it: "{} s", ms as f32 / 1000.0)
            };
            (opt_v, label)
        })
        .collect();
    v.push(choice(t!("Затемнять после ухода курсора", "Dim after the mouse leaves", ar: "التعتيم بعد مغادرة الماوس", ja: "ポインターが離れてから暗くするまで", pt: "Escurecer após o mouse sair", zh: "鼠标离开后延迟变暗", cs: "Ztmavit po opuštění myší", es: "Atenuar al retirar el ratón", de: "Nach Verlassen mit der Maus abdunkeln", fr: "Assombrir après le départ du curseur", tr: "Fare ayrıldıktan sonra karart", tw: "滑鼠離開後延遲變暗", ko: "마우스가 떠난 후 어둡게 하기", uk: "Затемнювати після відходу курсора", it: "Attenua dopo che il mouse si allontana"), &delays, crate::dim::delay_opt(), |opt_v| {
        crate::set_opt(Opt::DimDelay, opt_v);
    }));
    if let Some(exe) = crate::winrust_settings() {
        v.push(head("WinRust"));
        v.push(Row::new(crate::tip_text(crate::GEAR), Kind::Action, move |_| _ = i18n::launch::program(&exe.to_string_lossy())));
    }
    v
}

pub(super) unsafe fn saved_looks_rows() -> Vec<Row> {
    use i18n::style::{self as st, ALL, PALS, Theme};
    let list = st::themes();
    let now = Theme::current("");
    let mut v = vec![head(if list.is_empty() { t!("Пока пусто: настройте вид и сохраните", "None yet: set up a look and save it", ar: "لا شيء بعد: أعدّ مظهرًا واحفظه", ja: "まだありません: 外観を設定して保存してください", pt: "Nenhum ainda: monte uma aparência e salve", zh: "暂无：设置好外观后保存", es: "Ninguna todavía: crea una apariencia y guárdala", de: "Noch keine: Gestalten Sie ein Design und speichern Sie es", fr: "Aucune pour le moment : configurez une apparence et enregistrez-la", tr: "Henüz yok: bir görünüm ayarla ve kaydet", tw: "尚無外觀：設定好外觀後即可儲存", ko: "저장된 모양이 없습니다. 모양을 설정한 뒤 저장하세요.", uk: "Поки що порожньо: налаштуйте вигляд і збережіть", it: "Ancora nessuno: configura un aspetto e salvalo") } else { t!("Мои виды", "My looks", ar: "مظاهري", ja: "マイ外観", pt: "Minhas aparências", zh: "我的外观", es: "Mis aspectos", de: "Meine Designs", fr: "Mes apparences", tr: "Görünümlerim", tw: "我的外觀", ko: "내 모양", uk: "Мої вигляди", it: "I miei aspetti") })];
    let active = active_look(&list, &now);
    for (k, th) in list.iter().enumerate() {
        let accent = if th.colors[4] != u32::MAX { th.colors[4] } else { PALS[ALL.iter().position(|&s| s == th.style).unwrap_or(0)].accent };
        let same = active == Some(k);
        let hint = if same && th.style != now.style {
            tf!("{} (сейчас {})", "{} (now {})", ar: "{} (الآن {})", ja: "{} (現在 {})", pt: "{} (agora {})", zh: "{}（当前 {}）", es: "{} (ahora {})", tw: "{}（目前為 {}）", uk: "{} (зараз {})", fr: "{} (maintenant {})", de: "{} (jetzt {})", tr: "{} (şimdi {})", it: "{} (ora {})", style_name(th.style), style_name(now.style))
        } else {
            style_name(th.style).to_string()
        };
        let name = th.name.clone();
        v.push(radio(th.name.clone(), same, move || {
            if let Some(t) = st::themes().get(k) {
                t.apply();
                ACTIVE_LOOK.with(|a| *a.borrow_mut() = Some(name.clone()));
                relook(false);
            }
        }).swatch(accent).hint(hint));
    }
    // The Windows pair also works before the first custom look has been saved.
    {
        let names = st::windows_looks();
        v.push(head(t!("Как в Windows", "Follow Windows", ar: "اتباع Windows", ja: "Windows に合わせる", pt: "Seguir o Windows", zh: "跟随 Windows", es: "Seguir a Windows", tw: "跟隨 Windows", uk: "Як у Windows", fr: "Comme Windows", de: "Wie Windows", tr: "Windows'u izle", it: "Segui Windows")));
        for light in [true, false] {
            let label = if light { t!("Светлый", "Light", ar: "فاتح", ja: "ライト", pt: "Claro", zh: "浅色", es: "Claro", tw: "淺色", uk: "Світлий", fr: "Clair", de: "Hell", tr: "Açık", it: "Chiaro") } else { t!("Тёмный", "Dark", ar: "داكن", ja: "ダーク", pt: "Escuro", zh: "深色", es: "Oscuro", tw: "深色", uk: "Темний", fr: "Sombre", de: "Dunkel", tr: "Koyu", it: "Scuro") };
            let cur = if light { &names.light } else { &names.dark };
            let hint = if let Some(style) = st::WindowsLooks::builtin_style(cur) {
                style_name(style).to_string()
            } else if cur.is_empty() {
                t!("Выбрать…", "Choose…", ar: "اختيار…", ja: "選択…", pt: "Escolher…", zh: "选择…", tw: "選擇…", uk: "Вибрати…", cs: "Vybrat…", es: "Elegir…", de: "Auswählen…", fr: "Choisir…", tr: "Seç…", ko: "선택…", it: "Scegli…").to_string()
            } else { cur.clone() };
            v.push(Row::new(label, Kind::Action, move |_| {
                let mut choices: Vec<_> = st::themes().into_iter().map(|t| t.name).collect();
                choices.extend(ALL.iter().copied().map(st::WindowsLooks::builtin_key));
                let mut names = st::windows_looks();
                let slot = if light { &mut names.light } else { &mut names.dark };
                let next = choices.iter().position(|key| key == slot).map_or(0, |i| (i + 1) % choices.len());
                *slot = choices.swap_remove(next);
                let _ = st::set_windows_looks(&names);
                relook(true);
            }).hint(hint));
        }
        if names != st::WindowsLooks::default() {
            v.push(Row::new(t!("Использовать постоянный вид", "Use the fixed look", ar: "استخدام المظهر الثابت", ja: "固定の外観を使う", pt: "Usar aparência fixa", zh: "恢复固定外观", es: "Usar el aspecto fijo", tw: "改用單一外觀", uk: "Використовувати постійний вигляд", fr: "Utiliser l’apparence fixe", de: "Festes Design verwenden", tr: "Sabit görünümü kullan", it: "Usa l'aspetto fisso"), Kind::Action, |_| {
                let _ = st::set_windows_looks(&Default::default());
                relook(true);
            }));
        }
    }
    if !list.is_empty() {
        v.push(head("")); // the button on a card of its own
    }
    v.push(Row::new(t!("Запомнить то, что сейчас на экране", "Save what is on screen now", ar: "حفظ ما على الشاشة الآن", ja: "今の外観を保存", pt: "Salvar o que está na tela agora", zh: "保存当前外观", es: "Guardar lo que se ve ahora", de: "Aktuelle Ansicht speichern", fr: "Enregistrer l’apparence actuelle", tr: "Ekrandaki görünümü kaydet", tw: "儲存目前畫面外觀", ko: "현재 모양 저장", uk: "Зберегти те, що зараз на екрані", it: "Salva ciò che è ora sullo schermo"), Kind::Action, |_| {
        let mut list = st::themes();
        let name = |n: usize| tf!("Шаблон {}", "Template {}", ar: "القالب {}", ja: "テンプレート {}", pt: "Modelo {}", zh: "模板 {}", es: "Plantilla {}", de: "Vorlage {}", fr: "Modèle {}", tr: "Şablon {}", tw: "範本 {}", ko: "테마 {}", uk: "Шаблон {}", it: "Modello {}", n);
        let n = (1..).find(|&n| !list.iter().any(|t| t.name == name(n))).unwrap_or(1);
        list.push(Theme::current(&name(n)));
        st::save_themes(&list);
    }));
    v.push(Row::new(t!("Сохранить виды в файл…", "Export the looks to a file…", ar: "تصدير المظاهر إلى ملف…", ja: "外観をファイルに書き出す…", pt: "Exportar as aparências para um arquivo…", zh: "将外观导出到文件…", es: "Exportar los aspectos a un archivo…", de: "Designs in eine Datei exportieren…", fr: "Exporter les apparences vers un fichier…", tr: "Görünümleri bir dosyaya aktar…", tw: "將外觀匯出到檔案…", ko: "모양을 파일로 내보내기…", uk: "Зберегти вигляди у файл…", it: "Esporta gli aspetti in un file…"), Kind::Action, |_| {
        export_looks();
    }));
    v.push(Row::new(t!("Добавить виды из файла…", "Import looks from a file…", ar: "استيراد المظاهر من ملف…", ja: "外観をファイルから読み込む…", pt: "Importar aparências de um arquivo…", zh: "从文件导入外观…", es: "Importar aspectos de un archivo…", de: "Designs aus einer Datei importieren…", fr: "Importer des apparences depuis un fichier…", tr: "Görünümleri bir dosyadan al…", tw: "從檔案匯入外觀…", ko: "파일에서 모양 가져오기…", uk: "Імпортувати вигляди з файлу…", it: "Importa aspetti da un file…"), Kind::Action, |_| {
        import_looks();
    }));
    // every saved look has its own Share, Rename and Delete chips; Import and Rename open a text box in the row itself
    let field_hint = |f: &Field| -> String {
        if !f.error.is_empty() {
            f.error.clone()
        } else if f.mode == FieldMode::Import {
            t!("Вставьте код (Ctrl+V), Enter: импорт, Esc: отмена", "Paste the code (Ctrl+V), Enter: import, Esc: cancel", ar: "الصق الرمز (Ctrl+V)، Enter: استيراد، Esc: إلغاء", ja: "コードを貼り付け (Ctrl+V)、Enter: インポート、Esc: キャンセル", pt: "Cole o código (Ctrl+V), Enter: importar, Esc: cancelar", zh: "粘贴代码（Ctrl+V），Enter 导入，Esc 取消", es: "Pega el código (Ctrl+V), Intro: importar, Esc: cancelar", tw: "貼上代碼（Ctrl+V），Enter：匯入，Esc：取消", uk: "Вставте код (Ctrl+V), Enter: імпорт, Esc: скасувати", fr: "Collez le code (Ctrl+V), Entrée : importer, Échap : annuler", de: "Code einfügen (Strg+V), Eingabe: importieren, Esc: abbrechen", tr: "Kodu yapıştırın (Ctrl+V), Enter: içe aktar, Esc: iptal", it: "Incolla il codice (Ctrl+V), Invio: importa, Esc: annulla").to_string()
        } else {
            t!("Enter: сохранить, Esc: отмена", "Enter: save, Esc: cancel", ar: "Enter: حفظ، Esc: إلغاء", ja: "Enter: 保存、Esc: キャンセル", pt: "Enter: salvar, Esc: cancelar", zh: "Enter 保存，Esc 取消", es: "Intro: guardar, Esc: cancelar", tw: "Enter：儲存，Esc：取消", uk: "Enter: зберегти, Esc: скасувати", fr: "Entrée : enregistrer, Échap : annuler", de: "Eingabe: speichern, Esc: abbrechen", tr: "Enter: kaydet, Esc: iptal", it: "Invio: salva, Esc: annulla").to_string()
        }
    };
    let field = FIELD.with_borrow(|f| f.as_ref().map(|f| (f.mode, f.line.text.clone(), field_hint(f))));
    match &field {
        Some((FieldMode::Import, text, hint)) => {
            v.push(Row::new(text.clone(), Kind::Field, |_| {}).hint(hint.clone()));
        }
        _ => {
            v.push(Row::new(t!("Импортировать вид из кода", "Import a look from code", ar: "استيراد مظهر من رمز", ja: "コードから外観をインポート", pt: "Importar aparência de um código", zh: "从代码导入外观", es: "Importar un aspecto desde código", tw: "從代碼匯入外觀", uk: "Імпортувати вигляд із коду", fr: "Importer une apparence depuis un code", de: "Design aus Code importieren", tr: "Koddan görünüm içe aktar", it: "Importa un aspetto da un codice"), Kind::Action, |_| open_field(FieldMode::Import, String::new())));
        }
    }
    if !list.is_empty() {
        v.push(head(t!("Мои виды: поделиться, переименовать, удалить", "My looks: share, rename, delete", ar: "مظاهري: مشاركة وإعادة تسمية وحذف", ja: "マイ外観: 共有・名前の変更・削除", pt: "Minhas aparências: compartilhar, renomear, excluir", zh: "我的外观：分享、重命名、删除", es: "Mis aspectos: compartir, renombrar, eliminar", tw: "我的外觀：分享、重新命名、刪除", uk: "Мої вигляди: поділитися, перейменувати, видалити", fr: "Mes apparences : partager, renommer, supprimer", de: "Meine Designs: teilen, umbenennen, löschen", tr: "Görünümlerim: paylaş, yeniden adlandır, sil", it: "I miei aspetti: condividi, rinomina, elimina")));
        let now = Theme::current("");
        let active = active_look(&list, &now);
        for (k, th) in list.iter().enumerate() {
            if let Some((_, text, hint)) = field.as_ref().filter(|(m, _, _)| *m == FieldMode::Rename(k)) {
                v.push(Row::new(text.clone(), Kind::Field, |_| {}).hint(hint.clone()));
                continue;
            }
            let accent = if th.colors[4] != u32::MAX { th.colors[4] } else { PALS[ALL.iter().position(|&s| s == th.style).unwrap_or(0)].accent };
            let chips = vec![
                t!("Поделиться", "Share", ar: "مشاركة", ja: "共有", pt: "Compartilhar", zh: "分享", es: "Compartir", tw: "分享", uk: "Поділитися", fr: "Partager", de: "Teilen", tr: "Paylaş", it: "Condividi").to_string(),
                t!("Переименовать", "Rename", ar: "إعادة تسمية", ja: "名前を変更", pt: "Renomear", zh: "重命名", es: "Cambiar nombre", tw: "重新命名", uk: "Перейменувати", fr: "Renommer", de: "Umbenennen", tr: "Yeniden adlandır", it: "Rinomina").to_string(),
                t!("Удалить", "Delete", ar: "حذف", ja: "削除", pt: "Excluir", zh: "删除", es: "Eliminar", tw: "刪除", uk: "Видалити", fr: "Supprimer", de: "Löschen", tr: "Sil", it: "Elimina").to_string(),
            ];
            let (name, style) = (th.name.clone(), style_name(th.style));
            let on = active == Some(k);
            let hint = if COPIED.get() == Some(k) {
                t!("Скопировано", "Copied", ar: "نُسخ", ja: "コピーしました", pt: "Copiado", zh: "已复制", es: "Copiado", tw: "已複製", uk: "Скопійовано", fr: "Copié", de: "Kopiert", tr: "Kopyalandı", it: "Copiato").to_string()
            } else if on && th.style != now.style {
                tf!("{} (сейчас {})", "{} (now {})", ar: "{} (الآن {})", ja: "{} (現在 {})", pt: "{} (agora {})", zh: "{}（当前 {}）", es: "{} (ahora {})", tw: "{}（目前為 {}）", uk: "{} (зараз {})", fr: "{} (maintenant {})", de: "{} (jetzt {})", tr: "{} (şimdi {})", it: "{} (ora {})", style, style_name(now.style))
            } else {
                style.to_string()
            };
            v.push(Row::new(th.name.clone(), Kind::Choice(chips, None), move |opt| match opt {
                0 => {
                    if let Some(mut t) = st::themes().get(k).cloned() {
                        // the code carries the base theme that is on screen now, so the receiver matches
                        let cur = Theme::current("");
                        if look_is_on(&t, &cur) {
                            t.style = cur.style;
                        }
                        if super::hist::set_text(WIN.get(), &t.share_code()) {
                            COPIED.set(Some(k));
                        }
                    }
                }
                1 => open_field(FieldMode::Rename(k), name.clone()),
                2 => {
                    let mut list = st::themes();
                    if k < list.len() {
                        list.remove(k);
                        st::save_themes(&list);
                        relook(false);
                    }
                    COPIED.set(None);
                }
                _ => {}
            }).swatch(accent).hint(hint));
        }
    }
    v
}
