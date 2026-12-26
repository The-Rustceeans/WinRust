//! topbar: the bar's settings window (the gear, "Bar settings" in the bar's right-click menu): sections on the left, the
//! rows of the chosen one on the right, drawn like rust-settings in the WinRust style. Every change applies at once.
//! Keys: Up/Down move, Left/Right pick in a row of choices, Enter/Space switch, Tab goes between the two sides, Esc closes.
use super::*;
use std::rc::Rc;

const CLASS: &str = "WinRustBarSettings"; // fg_covers() never takes it for a fullscreen app
const SIDE_W: i32 = 220; // the section list, logical px
const NAV_TOP: i32 = 12;
const NAV_H: i32 = 40;
const TOP: i32 = 76; // the first row under the section title
const ROW: i32 = 44;

#[derive(Clone, Copy, PartialEq)]
enum Hit {
    Side(usize),
    Row(usize),
    MenuRow(usize), // a row of the Bar menu editor's picture of the menu
    Chip(usize, usize),
    Search,
    Scroll, // the strip of the scrollbar at the right edge
    Reset, // the section's reset, at the top right corner of the content
}

enum Kind {
    Head,
    Note, // a paragraph under the rows: wraps, and its row grows to fit it
    MenuList, // the Bar menu editor's picture of the menu: it grows to fit the menu it draws
    PosPicker, // four clickable monitor previews for taskbar edge (Bottom, Top, Left, Right)
    Radio(bool),
    Toggle(bool),
    Choice(Vec<String>, Option<usize>), // chips at the right end, the current one lit
    Action,
    Danger,
    Field, // an inline text box (rename a look, paste a look code); its text and hint come from FIELD
}

struct Row {
    label: String,
    hint: String,
    kind: Kind,
    swatch: Option<u32>,
    confirm: bool, // a second click does it ("click again")
    preference: Option<&'static str>,
    act: Rc<dyn Fn(usize)>, // the chip's index for a Choice, 0 otherwise
}

impl Row {
    fn new(label: impl Into<String>, kind: Kind, act: impl Fn(usize) + 'static) -> Row {
        Row { label: label.into(), hint: String::new(), kind, swatch: None, confirm: false, preference: None, act: Rc::new(act) }
    }
    fn preference(mut self, key: &'static str) -> Row {
        self.preference = Some(key);
        self
    }
    fn hint(mut self, h: impl Into<String>) -> Row {
        self.hint = h.into();
        self
    }
    fn swatch(mut self, c: u32) -> Row {
        self.swatch = Some(c);
        self
    }
    fn live(&self) -> bool {
        !matches!(self.kind, Kind::Head | Kind::Note)
    }
}

fn head(label: &str) -> Row {
    Row::new(label, Kind::Head, |_| {})
}
fn radio(label: impl Into<String>, on: bool, f: impl Fn() + 'static) -> Row {
    Row::new(label, Kind::Radio(on), move |_| f())
}
fn toggle(label: impl Into<String>, on: bool, f: impl Fn() + 'static) -> Row {
    Row::new(label, Kind::Toggle(on), move |_| f())
}
fn choice<T: Copy + PartialEq + 'static>(label: &str, opts: &[(T, String)], cur: T, f: impl Fn(T) + 'static) -> Row {
    let vals: Vec<T> = opts.iter().map(|o| o.0).collect();
    Row::new(label, Kind::Choice(opts.iter().map(|o| o.1.clone()).collect(), vals.iter().position(|&v| v == cur)), move |i| {
        if let Some(&v) = vals.get(i) {
            f(v)
        }
    })
}
fn flip(o: Opt) {
    crate::set_opt(o, (crate::opt(o) == 0) as u32);
}

/// The timers of the settings window: the middle button's autoscroll, the section names' slide and the wheel's glide.
const MID_TIMER: usize = 1;
const SLIDE_TIMER: usize = 2;
const GLIDE_TIMER: usize = 3;

pub(crate) mod clock_format;
mod about;
mod dialogs;
mod draw;
mod draw_rows;
mod field;
mod line;
mod nav;
mod preferences;
mod reset;
mod rows;
mod rows_bar;
mod rows_extra;
mod rows_look;
mod screenshots;
mod scroll;
mod snapshot;
mod wnd;
#[cfg(test)]
mod tests;

use dialogs::*;
use draw::paint; // ours, not the bar's of the same name
use field::*;
use line::Line;
use nav::*;
use nav::{activate, frame, hit}; // ours, not the bar's of the same name
use reset::*;
use rows::*;
use screenshots::*;

pub(crate) use dialogs::{ask_color, pick_file};
pub(crate) use screenshots::record_key;
pub(crate) use wnd::{bar_settings, is_open};

/// True when the "Prevent changes to Taskbar and Start Menu Settings" GPO is on: the bar's settings are read-only.
fn bar_settings_locked() -> bool {
    i18n::policy::read_shell_policy().no_set_taskbar
}

/// A setting answers the search when the typed text is part of its label or its hint (case does not matter).
fn row_matches(label: &str, hint: &str, q: &str) -> bool {
    let q = q.trim().to_lowercase();
    !q.is_empty() && (label.to_lowercase().contains(&q) || hint.to_lowercase().contains(&q))
}

mod cache;
use cache::*;

/// The rows the content shows: the chosen section's, or, while there is text in the search, every setting of every
/// section whose label or hint carries it — each one an action that opens the row in its own section, in view and
/// with the focus ring on.
unsafe fn current_rows() -> Vec<Row> {
    let q = Q.with_borrow(|q| q.text.clone());
    if q.trim().is_empty() {
        return rows(SEC.get());
    }
    let secs = sections();
    let mut v: Vec<Row> = Vec::new();
    for s in 0..secs.len() {
        for (i, r) in rows(s).into_iter().enumerate() {
            if r.live() && row_matches(&r.label, &r.hint, &q) {
                let name = secs[s].1;
                v.push(Row::new(r.label, Kind::Action, move |_| {
                    let h = WIN.get();
                    Q.take(); // the list is the row's own section's rows again
                    SEARCH_F.set(false);
                    goto(h, s); // a change of section clears the focus and the scroll
                    IN_SIDE.set(false);
                    KEYS.set(true);
                    FOCUS.set(Some(i)); // the found row, in view at once
                    SEEK.set(Some(i)); // its real tops are the next paint's: a note may be taller than a row
                    InvalidateRect(h, null(), 0);
                })
                .hint(name));
            }
        }
    }
    if v.is_empty() {
        v.push(head(t!("Ничего не найдено", "Nothing found", ar: "لم يتم العثور على شيء", ja: "見つかりません", pt: "Nada encontrado", zh: "未找到任何设置", es: "No se encontró nada", de: "Nichts gefunden", fr: "Aucun résultat", tr: "Bir şey bulunamadı", tw: "找不到任何設定", ko: "결과가 없습니다", uk: "Нічого не знайдено", it: "Nessun risultato")));
    }
    v
}

thread_local! {
    static WIN: Cell<HWND> = const { Cell::new(null_mut()) };
    static SEC: Cell<usize> = const { Cell::new(0) };
    static FOCUS: Cell<Option<usize>> = const { Cell::new(None) }; // the keyboard's row in the content
    static IN_SIDE: Cell<bool> = const { Cell::new(true) }; // the keyboard is in the section list
    static KEYS: Cell<bool> = const { Cell::new(false) }; // the last input was a key: the focus ring shows
    static HOVER: Cell<Option<Hit>> = const { Cell::new(None) }; // last hit, to skip repaints on mouse moves within it
    static POINTER: Cell<Option<(i32, i32)>> = const { Cell::new(None) };
    static SCROLL: Cell<i32> = const { Cell::new(0) }; // logical px
    static ARMED: Cell<bool> = const { Cell::new(false) }; // a confirm row was clicked once
    static RESET_ARMED: Cell<bool> = const { Cell::new(false) }; // the section reset was clicked once (it asks twice)
    static Q: RefCell<Line> = RefCell::default(); // what is typed to find a setting
    static SEARCH_F: Cell<bool> = const { Cell::new(false) }; // the search field holds the keyboard (its caret shows)
    static SLIDE: Cell<u32> = const { Cell::new(0) }; // the section names' slide: ms since it began
    static ANIM: Cell<bool> = const { Cell::new(false) }; // the last paint drew a sliding name
    static SLIDE_AT: Cell<u64> = const { Cell::new(0) }; // when the slide moved last
    static MID_AT: Cell<(u64, f32)> = const { Cell::new((0, 0.0)) }; // when autoscroll moved last, and the part of a px left over
    static SLIDE_T: Cell<bool> = const { Cell::new(false) }; // the slide timer is armed
    static MID_ON: Cell<bool> = const { Cell::new(false) }; // the middle button's autoscroll is on
    static MIDS: Cell<(i32, i32)> = const { Cell::new((0, 0)) }; // its anchor (device px)
    static MID_V: Cell<i32> = const { Cell::new(0) }; // its speed (logical px in 25 ms)
    static SEEK: Cell<Option<usize>> = const { Cell::new(None) }; // a search result to bring into view on the next paint (its real tops)
    static HITS: RefCell<Vec<(RECT, Hit)>> = const { RefCell::new(Vec::new()) }; // what the last paint drew where
    static TOPS: RefCell<Vec<i32>> = const { RefCell::new(Vec::new()) }; // the last paint's row tops (logical px from the first row), and the end
}

pub unsafe fn invalidate() {
    let h = WIN.get();
    if !h.is_null() && IsWindow(h) != 0 {
        refresh_page();
        InvalidateRect(h, null(), 0);
    }
}

fn title() -> &'static str {
    t!("Настройки панели", "Bar settings", ar: "إعدادات الشريط", ja: "バーの設定", pt: "Configurações da barra", zh: "任务栏设置", es: "Configuración de la barra", de: "Leisteneinstellungen", fr: "Paramètres de la barre", tr: "Çubuk ayarları", tw: "工作列設定", ko: "작업 표시줄 설정", uk: "Налаштування панелі", it: "Impostazioni della barra")
}

/// (glyph, name, what it holds) of each section, in order.
fn sections() -> [(&'static str, &'static str, &'static str); 12] {
    rows_look::named([
        ("\u{E790}", t!("Тема и цвета", "Theme and colors", ar: "السمة والألوان", ja: "テーマと色", pt: "Tema e cores", zh: "主题与颜色", es: "Tema y colores", de: "Design und Farben", fr: "Thème et couleurs", tr: "Tema ve renkler", tw: "佈景主題與色彩", ko: "테마 및 색상", uk: "Тема й кольори", it: "Tema e colori"), t!("Готовый вид панели и окон и ваши цвета поверх него", "A ready-made look for the bar and windows, and your colors on top", ar: "مظهر جاهز للشريط والنوافذ، وألوانك فوقه", ja: "バーとウィンドウのできあいの外観と、その上に適用する色", pt: "Uma aparência pronta para a barra e as janelas, e suas cores por cima", zh: "任务栏和窗口的现成外观，以及在其上的自定义颜色", es: "Un aspecto listo para la barra y las ventanas, y tus colores encima", de: "Ein fertiges Aussehen für Leiste und Fenster, darüber Ihre Farben", fr: "Une apparence prête à l’emploi pour la barre et les fenêtres, personnalisée avec vos couleurs", tr: "Çubuk ve pencereler için hazır görünüm; üstüne kendi renklerini ekle", tw: "工作列與視窗的現成外觀，以及套用在其上的自訂色彩", ko: "작업 표시줄과 창의 기본 모양 및 사용자 지정 색상", uk: "Готовий вигляд панелі й вікон та ваші кольори поверх нього", it: "Un aspetto già pronto per la barra e le finestre, con sopra i tuoi colori")),
        ("\u{E8F1}", t!("Сохранённые виды", "Saved looks", ar: "المظاهر المحفوظة", ja: "保存した外観", pt: "Aparências salvas", zh: "已保存的外观", es: "Aspectos guardados", de: "Gespeicherte Designs", fr: "Apparences enregistrées", tr: "Kayıtlı görünümler", tw: "已儲存的外觀", ko: "저장된 모양", uk: "Збережені вигляди", it: "Aspetti salvati"), t!("Свои наборы на любое настроение", "Your own looks for any mood", ar: "مظاهرك الخاصة لأي مزاج", ja: "気分に合わせたオリジナルの外観", pt: "Suas próprias aparências para qualquer humor", zh: "随心保存自己的外观", es: "Tus propias apariencias para cada momento", de: "Eigene Designs für jede Stimmung", fr: "Vos apparences, selon vos envies", tr: "Her ruh hâline bir görünüm", tw: "依心情儲存自己的外觀", ko: "원하는 모양을 저장하고 다시 사용", uk: "Власні набори під будь-який настрій", it: "I tuoi aspetti per ogni umore")),
        ("\u{E740}", t!("Положение и размер", "Position and size", ar: "الموضع والحجم", ja: "位置とサイズ", pt: "Posição e tamanho", zh: "位置与大小", es: "Posición y tamaño", de: "Position und Größe", fr: "Position et taille", tr: "Konum ve boyut", tw: "位置與大小", ko: "위치 및 크기", uk: "Положення та розмір", it: "Posizione e dimensione"), t!("У какого края экрана и насколько крупно", "Which edge of the screen, and how big", ar: "أي حافة من الشاشة، وما حجمها", ja: "画面のどの端に置くか、どのくらいの大きさか", pt: "Em qual borda da tela e de que tamanho", zh: "位于屏幕哪一边，以及大小", es: "En qué borde de la pantalla y de qué tamaño", de: "An welchem Bildschirmrand und wie groß", fr: "Bord de l’écran et dimensions", tr: "Ekranın hangi kenarında, ne kadar büyük?", tw: "螢幕的哪一側，以及大小", ko: "작업 표시줄을 둘 화면 가장자리와 크기", uk: "Біля якого краю екрана та якого розміру", it: "Su quale bordo dello schermo, e quanto grande")),
        ("\u{E8A9}", t!("Кнопки на панели", "Buttons on the bar", ar: "الأزرار على الشريط", ja: "バーのボタン", pt: "Botões na barra", zh: "任务栏按钮", es: "Botones de la barra", de: "Schaltflächen in der Leiste", fr: "Boutons de la barre", tr: "Çubuktaki düğmeler", tw: "工作列按鈕", ko: "작업 표시줄 버튼", uk: "Кнопки на панелі", it: "Pulsanti sulla barra"), t!("Где они стоят и какие видны", "Where they sit and which are shown", ar: "مكانها وأيها يُعرض", ja: "ボタンの位置と表示するもの", pt: "Onde ficam e quais aparecem", zh: "按钮的位置以及显示哪些", es: "Dónde van y cuáles se muestran", de: "Wo sie stehen und welche angezeigt werden", fr: "Leur position et ceux qui sont affichés", tr: "Nerede duracaklar ve hangileri görünecek?", tw: "按鈕的位置與顯示項目", ko: "버튼 위치와 표시할 항목", uk: "Де розташовані та які показано", it: "Dove stanno e quali vengono mostrati")),
        ("\u{E7F4}", t!("Окна и уведомления", "Windows and notifications", ar: "النوافذ والإشعارات", ja: "ウィンドウと通知", pt: "Janelas e notificações", zh: "窗口与通知", es: "Ventanas y notificaciones", de: "Fenster und Benachrichtigungen", fr: "Fenêtres et notifications", tr: "Pencereler ve bildirimler", tw: "視窗與通知", ko: "창 및 알림", uk: "Вікна та сповіщення", it: "Finestre e notifiche"), t!("Как ведут себя окна, мониторы и уведомления", "How windows, monitors and notifications behave", ar: "كيفية تصرف النوافذ والشاشات والإشعارات", ja: "ウィンドウ、モニター、通知の動作", pt: "Como janelas, monitores e notificações se comportam", zh: "窗口、显示器和通知的行为", es: "Cómo se comportan las ventanas, los monitores y las notificaciones", de: "Wie sich Fenster, Monitore und Benachrichtigungen verhalten", fr: "Comportement des fenêtres, des écrans et des notifications", tr: "Pencereler, ekranlar ve bildirimler nasıl davransın?", tw: "視窗、顯示器與通知的運作方式", ko: "창, 모니터 및 알림 동작 설정", uk: "Як поводяться вікна, монітори та сповіщення", it: "Come si comportano finestre, monitor e notifiche")),
        ("\u{E7F8}", t!("Динамический остров", "Dynamic Island", ar: "Dynamic Island", ja: "ダイナミック アイランド", pt: "Ilha dinâmica", zh: "灵动岛", es: "Isla dinámica", tw: "動態島", uk: "Динамічний острів", it: "Dynamic Island"), t!("Капсула вверху экрана: часы, музыка, батарея", "A pill at the top of the screen: clock, music, battery", ar: "كبسولة في أعلى الشاشة: الساعة، الموسيقى، البطارية", ja: "画面上部のピル: 時計、音楽、バッテリー", pt: "Uma cápsula no topo da tela: relógio, música, bateria", zh: "屏幕顶部的胶囊：时钟、音乐、电池", es: "Una cápsula en la parte superior de la pantalla: reloj, música, batería", tw: "螢幕頂端的膠囊列：時鐘、音樂、電池", uk: "Капсула вгорі екрана: годинник, музика, батарея", fr: "Une pastille en haut de l’écran : horloge, musique, batterie", de: "Eine Pille oben auf dem Bildschirm: Uhr, Musik, Akku", tr: "Ekranın üstünde bir hap: saat, müzik, pil", it: "Una pillola nella parte superiore dello schermo: orologio, musica, batteria")),
        ("\u{E722}", t!("Снимки экрана", "Screenshots", ar: "لقطات الشاشة", tw: "螢幕擷取畫面", zh: "截图", es: "Capturas de pantalla", uk: "Знімки екрана", fr: "Captures d’écran", de: "Bildschirmfotos", tr: "Ekran görüntüleri", it: "Screenshot"), t!("Клавиша, куда сохранять, формат и загрузка", "Hotkey, where to save, format and upload", ar: "مفتاح الاختصار ومكان الحفظ والتنسيق والرفع", tw: "快速鍵、儲存位置、格式與上傳", zh: "快捷键、保存位置、格式和上传", es: "Atajo, dónde guardar, formato y subida", uk: "Клавіша, куди зберігати, формат і завантаження", fr: "Raccourci, destination, format et envoi", de: "Tastenkürzel, Speicherort, Format und Hochladen", tr: "Kısayol, kayıt yeri, biçim ve karşıya yükleme", it: "Tasto di scelta rapida, dove salvare, formato e caricamento")),
        ("\u{E774}", t!("Язык", "Language", ar: "اللغة", ja: "言語", pt: "Idioma", zh: "语言", es: "Idioma", de: "Sprache", fr: "Langue", tr: "Dil", tw: "語言", ko: "언어", uk: "Мова", it: "Lingua"), t!("Язык всех программ WinRust", "The language of every WinRust program", ar: "لغة كل برامج WinRust", ja: "すべての WinRust プログラムの言語", pt: "O idioma de todos os programas da WinRust", zh: "所有 WinRust 程序的语言", es: "El idioma de todos los programas de WinRust", de: "Die Sprache aller WinRust-Programme", fr: "Langue de tous les programmes WinRust", tr: "Tüm WinRust programlarının dili", tw: "所有 WinRust 程式的語言", ko: "모든 WinRust 프로그램의 언어", uk: "Мова всіх програм WinRust", it: "La lingua di tutti i programmi WinRust")),
        ("\u{E777}", t!("Сброс", "Reset", ar: "إعادة تعيين", ja: "リセット", pt: "Restaurar", zh: "重置", es: "Restablecer", de: "Zurücksetzen", fr: "Réinitialiser", tr: "Sıfırla", tw: "重設", ko: "초기화", uk: "Скидання", it: "Reimposta"), t!("Тема, цвета, панель. Сохранённые виды останутся", "Theme, colors, bar. Saved looks stay", ar: "السمة والألوان والشريط. تبقى المظاهر المحفوظة", ja: "テーマ、色、バー。保存した外観は残ります", pt: "Tema, cores, barra. As aparências salvas permanecem", zh: "主题、颜色、任务栏。已保存的外观保留", es: "Tema, colores, barra. Los aspectos guardados se conservan", de: "Design, Farben, Leiste. Gespeicherte Designs bleiben erhalten", fr: "Thème, couleurs et barre. Les apparences enregistrées sont conservées", tr: "Tema, renkler ve çubuk sıfırlanır. Kayıtlı görünümler kalır", tw: "佈景主題、色彩、工作列。已儲存的外觀會保留", ko: "테마, 색상, 작업 표시줄을 초기화합니다. 저장한 모양은 유지됩니다.", uk: "Тема, кольори, панель. Збережені вигляди залишаться", it: "Tema, colori, barra. Gli aspetti salvati restano")),
        ("\u{E700}", t!("Меню панели", "Bar menu", ar: "قائمة الشريط", ja: "バーのメニュー", pt: "Menu da barra", zh: "任务栏菜单", es: "Menú de la barra", de: "Leistenmenü", fr: "Menu de la barre", tr: "Çubuk menüsü", tw: "工作列選單", ko: "작업 표시줄 메뉴", uk: "Меню панелі", it: "Menu della barra"), t!("Что открывает правый клик по панели, и в каком порядке", "What a right click on the bar opens, and in what order", ar: "ما يفتحه النقر الأيمن على الشريط، وبأي ترتيب", ja: "バーを右クリックしたときの項目とその順序", pt: "O que um clique direito na barra abre, e em que ordem", zh: "右键点击任务栏打开的内容及其顺序", es: "Lo que abre un clic derecho en la barra, y en qué orden", de: "Was ein Rechtsklick auf die Leiste öffnet, und in welcher Reihenfolge", fr: "Ce qu'ouvre un clic droit sur la barre, et dans quel ordre", tr: "Çubuğa sağ tıklamanın açtığı şey ve sırası", tw: "在工作列上按一下滑鼠右鍵時會開啟的項目及其順序", ko: "작업 표시줄을 오른쪽 클릭했을 때 열리는 항목과 순서", uk: "Що відкриває правий клік по панелі та в якому порядку", it: "Cosa apre un clic destro sulla barra, e in che ordine")),
        ("\u{E823}", clock_format::label(), t!("Дата и время", "Date and time", ar: "التاريخ والوقت", tw: "日期與時間格式", zh: "日期和时间格式", ja: "日付と時刻", ko: "날짜 및 시간", de: "Datum und Uhrzeit", fr: "Date et heure", es: "Fecha y hora", pt: "Data e hora", cs: "Datum a čas", tr: "Tarih ve saat", uk: "Дата й час", it: "Data e ora")),
        ("\u{E946}", t!("О программе", "About", ar: "حول", ja: "バージョン情報", pt: "Sobre", zh: "关于", es: "Acerca de", de: "Info", fr: "À propos", tr: "Hakkında", tw: "關於", ko: "정보", uk: "Про програму", it: "Informazioni"), t!("Версия и обновления WinRust", "The version of WinRust and its updates", ar: "إصدار WinRust وتحديثاته", ja: "WinRust のバージョンと更新", pt: "A versão do WinRust e suas atualizações", zh: "WinRust 的版本与更新", es: "La versión de WinRust y sus actualizaciones", de: "Die Version von WinRust und Updates", fr: "La version de WinRust et ses mises à jour", tr: "WinRust sürümü ve güncellemeleri", tw: "WinRust 的版本與更新", ko: "WinRust 버전 및 업데이트", uk: "Версія WinRust та оновлення", it: "La versione di WinRust e i suoi aggiornamenti")),
    ])
}

pub(crate) fn style_name(s: i18n::style::Style) -> &'static str {
    s.title()
}

pub(crate) fn side_name(s: i18n::style::Side) -> &'static str {
    use i18n::style::Side::*;
    match s {
        Bottom => t!("Снизу", "Bottom", ar: "الأسفل", ja: "下", pt: "Embaixo", zh: "底部", es: "Abajo", de: "Unten", fr: "Bas", tr: "Alt", tw: "底部", ko: "아래", uk: "Знизу", it: "In basso"),
        Top => t!("Сверху", "Top", ar: "الأعلى", ja: "上", pt: "Em cima", zh: "顶部", es: "Arriba", de: "Oben", fr: "Haut", tr: "Üst", tw: "頂端", ko: "위", uk: "Зверху", it: "In alto"),
        Left => t!("Слева", "Left", ar: "اليسار", ja: "左", pt: "Esquerda", zh: "左侧", es: "Izquierda", de: "Links", fr: "Gauche", tr: "Sol", tw: "左側", ko: "왼쪽", uk: "Ліворуч", it: "A sinistra"),
        Right => t!("Справа", "Right", ar: "اليمين", ja: "右", pt: "Direita", zh: "右侧", es: "Derecha", de: "Rechts", fr: "Droite", tr: "Sağ", tw: "右側", ko: "오른쪽", uk: "Праворуч", it: "A destra"),
    }
}

pub(crate) fn size_name(n: u8) -> &'static str {
    match n {
        3 => t!("Очень маленькая", "Very small", ar: "صغير جدًا", ja: "極小", pt: "Muito pequena", zh: "极小", es: "Muy pequeña", de: "Sehr klein", fr: "Très petit", tr: "Çok küçük", tw: "極小", ko: "아주 작게", uk: "Дуже мала", it: "Molto piccola"),
        0 => t!("Маленькая", "Small", ar: "صغير", ja: "小", pt: "Pequena", zh: "小", es: "Pequeña", de: "Klein", fr: "Petit", tr: "Küçük", tw: "小", ko: "작게", uk: "Мала", it: "Piccola"),
        2 => t!("Большая", "Large", ar: "كبير", ja: "大", pt: "Grande", zh: "大", es: "Grande", de: "Groß", fr: "Grand", tr: "Büyük", tw: "大", ko: "크게", uk: "Велика", it: "Grande"),
        _ => t!("Обычная", "Normal", ar: "عادي", ja: "通常", pt: "Normal", zh: "正常", es: "Normal", tw: "標準", ko: "보통", uk: "Звичайна", it: "Normale"),
    }
}

/// Repaints the bar in the new look; `moved` = its place or size may have changed too.
pub(crate) unsafe fn relook(moved: bool) {
    let bar = BAR.load(Relaxed) as HWND;
    if bar.is_null() { return; } // `--preview settings`: no bar to move, and no work area of anyone else's to reserve
    crate::bar_timer::cleanup_inactive_style();
    place(bar);
    if moved {
        bar_anim(bar);
    }
    crate::system_theme::sync(); apply_opacity(bar);
    InvalidateRect(bar, null(), 0);
}

/// Bar transparency. Below 100 % only the background fades: the bar is then drawn with per-pixel alpha (see `present`).
pub(crate) unsafe fn apply_opacity(hwnd: HWND) {
    // a window of Liquid Glass shows its frames with UpdateLayeredWindow itself (liquid.rs)
    if !GetPropW(hwnd, crate::wide("liquid").as_ptr()).is_null() {
        return;
    }
    layer(hwnd, i18n::style::bar_opacity() < 100);
}

fn pct(v: impl std::fmt::Display) -> String {
    format!("{v} %")
}

/// Height of the Bar menu editor's picture of the menu, in logical px: the menu's own paddings, its rows, and
/// the room a divider takes above the row it breaks.
fn menu_preview_h() -> i32 {
    let preview = MENU_ROWS.with_borrow(|entries| crate::barmenu::shown(entries, |_| true));
    12 + preview.iter().map(|(_, sep)| if *sep { 9 } else { 0 } + crate::fly::menu_row_h()).sum::<i32>()
}

