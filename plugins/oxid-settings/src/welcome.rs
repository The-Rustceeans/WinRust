//! The welcome page: the five choices that shape the dock most, a few things that are good to know, and the dock's
//! preview under them. The bar opens it once after a first install (`oxid-settings --welcome`); "Welcome page" in the
//! sidebar of the settings brings it back.
//!
//! Nothing is written until something is chosen: what the page shows first is what the dock already is, the defaults
//! of `st::GLASS_DEFAULT`.

use super::*;
use rust_glass::context::HostCommand;

/// The window the page opens in: room for every choice without scrolling.
pub(crate) const WINDOW: (f32, f32) = (880.0, 680.0);

/// The three sizes offered here, as places in `st::DOCK_HEIGHTS` and `st::DOCK_ICONS`: S, M and XL of the settings.
const SIZES: [usize; 3] = [1, 2, 4];

fn tips() -> [(Icon, Color, &'static str); 5] {
    [
        (Icon::Gear, Color::INDIGO, t!("Нажмите правой кнопкой по доку и выберите «Настройки Oxid», чтобы вернуться к этим параметрам.", "Right-click the dock and choose Oxid settings to come back to all of this.", ar: "انقر بزر الماوس الأيمن على شريط الإرساء واختر إعدادات Oxid للعودة إلى كل هذا.", zh: "右击停靠栏，选择「Oxid 设置」即可再次打开此页。", es: "Haga clic derecho en el dock y elija Configuración de Oxid para volver a todo esto.", tw: "在 Dock 上按右鍵並選擇「Oxid 設定」，即可隨時回到這些設定。", uk: "Натисніть правою кнопкою на док і виберіть «Налаштування Oxid», щоб повернутися до цих параметрів.", it: "Fai clic destro sul dock e scegli Impostazioni di Oxid per tornare a tutto questo.")),
        (Icon::Camera, Color::BLUE, t!("Print Screen позволяет выбрать область экрана. Нажмите на уведомление после снимка, чтобы сделать пометки.", "Print Screen lets you pick an area. Click the notice that follows to mark the picture up.", ar: "يتيح لك Print Screen اختيار منطقة. انقر على الإشعار الذي يليه للتعليق على الصورة.", zh: "按 Print Screen 选取截图区域，点击截图提示可继续标注。", es: "Impr Pant le deja elegir un área. Haga clic en el aviso que aparece para marcar la imagen.", tw: "按下 Print Screen 可選取擷取區域。通知出現後，按一下通知即可在圖片上加上標記。", uk: "Print Screen дає змогу вибрати область екрана. Натисніть сповіщення після знімка, щоб додати позначки.", it: "Stamp ti fa scegliere un'area. Fai clic sull'avviso che segue per annotare l'immagine.")),
        (Icon::Layers, Color::PURPLE, t!("Наведите курсор на приложение на доке, чтобы увидеть его окна, и нажмите на нужное.", "Point at an app on the dock to see its windows, then click the one you want.", ar: "أشِر إلى تطبيق على شريط الإرساء لرؤية نوافذه، ثم انقر على النافذة التي تريدها.", zh: "将鼠标悬停在应用图标上，点击预览即可切换窗口。", es: "Apunte a una aplicación del dock para ver sus ventanas y luego haga clic en la que quiera.", tw: "將滑鼠游標移至 Dock 上的應用程式，即可檢視其視窗；再按一下要切換的視窗。", uk: "Наведіть курсор на програму на доці, щоб побачити її вікна, і натисніть потрібне.", it: "Passa il puntatore su un'app del dock per vederne le finestre, poi fai clic su quella che vuoi.")),
        (Icon::Window, Color::TEAL, t!("Нажмите в правый нижний угол экрана, чтобы показать рабочий стол.", "Click the bottom right corner of the screen to show the desktop.", ar: "انقر على الزاوية السفلية اليمنى من الشاشة لإظهار سطح المكتب.", zh: "点击屏幕右下角可显示桌面。", es: "Haga clic en la esquina inferior derecha de la pantalla para mostrar el escritorio.", tw: "按一下螢幕右下角即可顯示桌面。", uk: "Натисніть у правий нижній кут екрана, щоб показати робочий стіл.", it: "Fai clic sull'angolo in basso a destra dello schermo per mostrare il desktop.")),
        (Icon::Info, Color::ORANGE, t!("Не подошло? Переключите стиль через контекстное меню панели или удалите WinRust через WinRust.exe или Параметры Windows -> Установленные приложения.", "Not for you? Switch style from the bar's right-click menu, or uninstall via WinRust.exe or Windows Settings -> Installed apps.", ar: "لا يناسبك؟ بدّل النمط من قائمة النقر بزر الماوس الأيمن على الشريط، أو ألغِ التثبيت عبر WinRust.exe أو إعدادات Windows -> التطبيقات المثبّتة.", zh: "右击停靠栏可切换样式。如需卸载定制版，请使用随附的卸载脚本。", es: "¿No es para usted? Cambie de estilo desde el menú de clic derecho de la barra o desinstale con WinRust.exe o Configuración de Windows -> Aplicaciones instaladas.", tw: "不習慣嗎？可從工作列的右鍵功能表切換樣式，或透過 WinRust.exe 或「Windows 設定 → 已安裝的應用程式」解除安裝。", uk: "Не підійшло? Перемкніть стиль через контекстне меню панелі або видаліть WinRust через WinRust.exe чи Параметри Windows -> Інстальовані програми.", it: "Non fa per te? Cambia stile dal menu del tasto destro della barra, oppure disinstalla tramite WinRust.exe o Impostazioni di Windows -> App installate.")),
    ]
}

/// Which of the three sizes a dock `dock` logical px high is nearest to.
pub(crate) fn size_of(dock: u8) -> usize {
    st::nearest_size(&SIZES.map(|i| st::DOCK_HEIGHTS[i]), dock as f32)
}

/// What a maximized window does, in the user's words.
fn maximized(fill: usize, float: usize) -> &'static str {
    match (fill, float) {
        (0, _) => t!("Развёрнутые окна останавливаются над доком, поэтому он всегда на виду.", "Windows you maximize stop above the dock, so it is always in view.", ar: "النوافذ التي تكبّرها تتوقف فوق شريط الإرساء، فيبقى دائمًا في مرأى العين.", zh: "最大化窗口会停在停靠栏上方，停靠栏始终可见。", es: "Las ventanas que maximiza se detienen encima del dock, así que siempre está a la vista.", tw: "最大化視窗會停留在 Dock 上方，讓 Dock 始終保持可見。", uk: "Розгорнуті вікна зупиняються над доком, тому він завжди на видноті.", it: "Le finestre che ingrandisci si fermano sopra il dock, che resta sempre visibile."),
        (_, 0) => t!("Развёрнутые окна занимают весь экран. Док сворачивается в небольшой выступ у нижнего края: наведите на него, и док поднимется.", "Windows you maximize take the whole screen. The dock folds into a small notch on the bottom edge: point at it and the dock stands up.", ar: "النوافذ التي تكبّرها تشغل الشاشة كلها. وينطوي شريط الإرساء إلى نتوء صغير عند الحافة السفلية: أشِر إليه فيظهر شريط الإرساء.", zh: "最大化窗口会铺满屏幕。停靠栏收至屏幕底边，鼠标悬停时展开。", es: "Las ventanas que maximiza ocupan toda la pantalla. El dock se pliega en una pequeña muesca en el borde inferior: apúntela y el dock se levanta.", tw: "最大化視窗會佔滿整個螢幕。Dock 會收合為螢幕底部的精簡底座：將滑鼠游標移至 Dock 上即可展開。", uk: "Розгорнуті вікна займають увесь екран. Док згортається у невеликий виступ біля нижнього краю: наведіть на нього — і док підніметься.", it: "Le finestre che ingrandisci occupano tutto lo schermo. Il dock si ripiega in una piccola tacca sul bordo inferiore: passaci sopra con il puntatore e il dock si rialza."),
        (_, 1) => t!("Развёрнутые окна занимают весь экран. Док скрывается, пока курсор не коснётся нижнего края экрана.", "Windows you maximize take the whole screen. The dock hides until the pointer reaches the bottom edge.", ar: "النوافذ التي تكبّرها تشغل الشاشة كلها. ويختفي شريط الإرساء حتى يصل المؤشر إلى الحافة السفلية.", zh: "最大化窗口会铺满屏幕。停靠栏自动隐藏，鼠标移至屏幕底边时显示。", es: "Las ventanas que maximiza ocupan toda la pantalla. El dock se oculta hasta que el puntero llega al borde inferior.", tw: "最大化視窗會佔滿整個螢幕。Dock 會完全隱藏，直到滑鼠游標移至螢幕底部邊緣才會顯示。", uk: "Розгорнуті вікна займають увесь екран. Док ховається, доки курсор не торкнеться нижнього краю екрана.", it: "Le finestre che ingrandisci occupano tutto lo schermo. Il dock si nasconde finché il puntatore non raggiunge il bordo inferiore."),
        _ => t!("Развёрнутые окна занимают весь экран, а док остаётся поверх них.", "Windows you maximize take the whole screen, and the dock stays on top of them.", ar: "النوافذ التي تكبّرها تشغل الشاشة كلها، ويبقى شريط الإرساء فوقها.", zh: "最大化窗口会铺满屏幕，停靠栏始终显示在窗口上方。", es: "Las ventanas que maximiza ocupan toda la pantalla y el dock permanece encima de ellas.", tw: "最大化視窗會佔滿整個螢幕，而 Dock 會持續顯示於上方。", uk: "Розгорнуті вікна займають увесь екран, а док залишається поверх них.", it: "Le finestre che ingrandisci occupano tutto lo schermo e il dock resta sopra di esse."),
    }
}

impl Glass {
    pub(crate) fn welcome(&mut self, ctx: &mut Context) {
        let screen = ctx.screen;
        let preview_h = 112.0;
        let body = Rect { min: vec2(16.0, 16.0), max: vec2(screen.max.x - 16.0, screen.max.y - 16.0 - preview_h) };
        let split = (body.min.x + (body.width() - 16.0) * 0.62).round();
        let left = Rect { min: body.min, max: vec2(split, body.max.y) };
        let right = Rect { min: vec2(split + 16.0, body.min.y), max: body.max };

        let logo = self.logo_id;
        let (mut appearance, mut accent, mut search, mut fill) = (self.appearance, self.accent, self.search, self.fill);
        let float = self.float;
        let was = size_of(self.cfg.dock);
        let mut size = was;
        Panel::new("welcome", left).padding(18.0).show(ctx, |ui| {
            ScrollArea::new().show(ui, |ui| {
                ui.horizontal(|ui| {
                    if let Some(id) = logo {
                        ui.image(id, vec2(46.0, 46.0), 0.0);
                        ui.space(4.0);
                    }
                    let w = ui.available_width();
                    ui.vertical(w, |ui| {
                        ui.spacing = 2.0;
                        ui.heading(t!("Добро пожаловать в Oxid", "Welcome to Oxid", ar: "مرحبًا بك في Oxid", zh: "欢迎使用 Oxid", es: "Bienvenido a Oxid", tw: "歡迎使用 Oxid", uk: "Ласкаво просимо до Oxid", it: "Ti diamo il benvenuto in Oxid"));
                        ui.secondary(t!("Пять настроек задают вид дока. Изменения применяются сразу.", "Five choices set up your dock. It changes as you pick.", ar: "خمسة خيارات تُعدّ شريط الإرساء. ويتغيّر أثناء اختيارك.", zh: "调整下面五项设置，立即预览停靠栏效果。", es: "Cinco opciones configuran su dock. Cambia a medida que elige.", tw: "五個選項即可設定您的 Dock，變更會即時套用。", uk: "П'ять налаштувань визначають вигляд дока. Зміни застосовуються одразу.", it: "Cinque scelte per configurare il tuo dock. Cambia mentre scegli."));
                    });
                });
                ui.space(4.0);
                section(ui, t!("Внешний вид", "Look", ar: "المظهر", zh: "外观", es: "Aspecto", tw: "外觀", uk: "Зовнішній вигляд", it: "Aspetto"), |ui| {
                    ui.spacing = 4.0;
                    SettingsRow::new(t!("Тема", "Appearance", ar: "المظهر", zh: "主题", es: "Apariencia", tw: "外觀", uk: "Вигляд", it: "Aspetto")).icon(Icon::Moon, Color::PURPLE).show(ui, |ui| {
                        ui.add(Segmented::new(&mut appearance, &[t!("Светлая", "Light", ar: "فاتح", zh: "浅色", es: "Claro", tw: "淺色", uk: "Світла", it: "Chiaro"), t!("Тёмная", "Dark", ar: "داكن", zh: "深色", es: "Oscuro", tw: "深色", uk: "Темна", it: "Scuro"), t!("Авто", "Auto", ar: "تلقائي", zh: "跟随系统", es: "Automático", tw: "自動", uk: "Авто", it: "Auto")]).width(280.0));
                    });
                    ui.caption(t!("Режим «Авто» следует светлой или тёмной теме Windows.", "Auto follows the light or dark mode of Windows.", ar: "يتبع الوضع التلقائي وضع Windows الفاتح أو الداكن.", zh: "选择「跟随系统」时，主题随 Windows 的深浅色模式切换。", es: "Automático sigue el modo claro u oscuro de Windows.", tw: "「自動」會跟隨 Windows 的淺色或深色模式。", uk: "Режим «Авто» дотримується світлої або темної теми Windows.", it: "Auto segue la modalità chiara o scura di Windows."));
                    ui.separator();
                    SettingsRow::new(t!("Акцент", "Accent", ar: "لون التمييز", zh: "强调色", es: "Énfasis", tw: "強調色", uk: "Акцент", it: "Accento")).icon(Icon::Palette, Color::PINK).show(ui, |ui| swatches(ui, &mut accent));
                });
                section(ui, t!("Док", "Dock", ar: "شريط الإرساء", zh: "停靠栏", es: "Dock", tw: "Dock", uk: "Док", it: "Dock"), |ui| {
                    ui.spacing = 4.0;
                    SettingsRow::new(t!("Размер", "Size", ar: "الحجم", zh: "大小", es: "Tamaño", tw: "大小", uk: "Розмір", it: "Dimensione")).icon(Icon::Grid, Color::BLUE).show(ui, |ui| {
                        ui.add(Segmented::new(&mut size, &[t!("Маленький", "Small", ar: "صغير", zh: "小", es: "Pequeña", tw: "小", uk: "Малий", it: "Piccola"), t!("Средний", "Medium", ar: "متوسط", zh: "中", es: "Media", tw: "中", uk: "Середній", it: "Media"), t!("Большой", "Large", ar: "كبير", zh: "大", es: "Grande", tw: "大", uk: "Великий", it: "Grande")]).width(280.0));
                    });
                    ui.separator();
                    SettingsRow::new(t!("Поиск", "Search", ar: "البحث", zh: "搜索", es: "Buscar", tw: "搜尋", uk: "Пошук", it: "Ricerca")).icon(Icon::Search, Color::ORANGE).show(ui, |ui| {
                        ui.add(Segmented::new(&mut search, &[t!("Выкл", "Off", ar: "إيقاف", zh: "关闭", es: "Desactivado", tw: "關閉", uk: "Вимк", it: "No"), t!("Значок", "Icon", ar: "الأيقونة", zh: "图标", es: "Icono", tw: "圖示", uk: "Значок", it: "Icona"), t!("Поле", "Pill", ar: "كبسولة", zh: "搜索框", es: "Píldora", tw: "搜尋列", uk: "Поле", it: "Pillola")]).width(280.0));
                    });
                    ui.separator();
                    SettingsRow::new(t!("Развёрнутые окна", "Maximized windows", ar: "النوافذ المكبّرة", zh: "窗口最大化", es: "Ventanas maximizadas", tw: "最大化視窗", uk: "Розгорнуті вікна", it: "Finestre ingrandite")).icon(Icon::Window, Color::TEAL).show(ui, |ui| {
                        ui.add(Segmented::new(&mut fill, &[t!("Над доком", "Above the dock", ar: "فوق شريط الإرساء", zh: "保留停靠栏", es: "Encima del dock", tw: "停留在 Dock 上方", uk: "Над доком", it: "Sopra il dock"), t!("Весь экран", "Whole screen", ar: "الشاشة كلها", zh: "铺满屏幕", es: "Toda la pantalla", tw: "全螢幕", uk: "Весь екран", it: "Tutto lo schermo")]).width(280.0));
                    });
                    ui.caption(maximized(fill, float));
                });
            });
        });

        let mut go = None; // Some(true): done, the window closes; Some(false): on to the settings
        Panel::new("welcome-tips", right).padding(18.0).show(ctx, |ui| {
            ui.subheading(t!("Полезно знать", "Good to know", ar: "من المفيد معرفته", zh: "使用技巧", es: "Conviene saber", tw: "實用小提示", uk: "Корисно знати", it: "Buono a sapersi"));
            ui.space(6.0);
            let w = ui.available_width();
            for (icon, color, text) in tips() {
                ui.horizontal(|ui| {
                    let r = ui.allocate(vec2(28.0, 28.0));
                    {
                        let mut p = ui.painter();
                        p.gradient(r, 8.0, color.lerp(Color::WHITE, 0.14), color, vec2(0.0, 1.0));
                        p.icon(r.center(), 17.0, icon, Color::WHITE);
                    }
                    ui.space(4.0);
                    ui.vertical(w - 44.0, |ui| {
                        ui.label(text);
                    });
                });
                ui.space(8.0);
            }
            let row = Rect { min: vec2(right.min.x + 18.0, right.max.y - 18.0 - 34.0), max: vec2(right.max.x - 18.0, right.max.y - 18.0) };
            let half = ((row.width() - 8.0) / 2.0).floor();
            ui.row_in_rect("go", row, |ui| {
                if ui.add(Button::new(t!("Все настройки", "More settings", ar: "المزيد من الإعدادات", zh: "更多设置", es: "Más ajustes", tw: "更多設定", uk: "Усі параметри", it: "Altre impostazioni")).width(half)).clicked() {
                    go = Some(false);
                }
                if ui.add(Button::new(t!("Готово", "Done", ar: "تم", zh: "完成", es: "Listo", tw: "完成", uk: "Готово", it: "Fine")).prominent().width(half)).clicked() {
                    go = Some(true);
                }
            });
        });

        (self.appearance, self.accent, self.search, self.fill) = (appearance, accent, search, fill);
        if size != was {
            self.icon = SIZES[size];
            self.cfg.dock = st::DOCK_HEIGHTS[SIZES[size]];
        }
        self.preview(ctx, Rect { min: vec2(screen.min.x, screen.max.y - preview_h), max: screen.max });

        match go {
            Some(true) => ctx.host_commands.push(HostCommand::Close),
            Some(false) => {
                self.welcome = false;
                ctx.request_relayout();
            }
            None => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_three_sizes_are_sizes_the_settings_offer() {
        // each one a dock the settings also have, with an icon that fits it (7 px of the height stay free)
        for i in SIZES {
            let (icon, dock) = st::dock_sizes(st::DOCK_ICONS[i], st::DOCK_HEIGHTS[i], 0.0);
            assert_eq!((icon, dock), (st::DOCK_ICONS[i] as f32, st::DOCK_HEIGHTS[i] as f32));
        }
        // every size offered is found again
        assert_eq!(size_of(47), 2);
        assert_eq!(SIZES.map(|i| size_of(st::DOCK_HEIGHTS[i])), [0, 1, 2]);
        assert_eq!((size_of(34), size_of(44)), (0, 1)); // XS and L of the settings: the nearest of the three
    }

    #[test]
    fn a_first_install_is_greeted_once() {
        assert!(st::welcome_due_of(false, false)); // nothing shown, nothing chosen
        assert!(!st::welcome_due_of(true, false)); // shown
        assert!(!st::welcome_due_of(false, true)); // settings from before the page existed: an update, not a first install
    }

    #[test]
    fn maximized_windows_are_said_as_they_behave() {
        assert!(maximized(0, 0).contains("над доком"));
        assert!(maximized(1, 0).contains("выступ") && maximized(1, 1).contains("скрывается") && maximized(1, 2).contains("поверх них"));
    }
}
