use super::*;
use super::layouts::{Choice, choices, keyboard_tag, klid_of, lang_short_of, language_name};
use super::worker::{focused_window};

const MENU_PICK_TIMER: usize = 11;
const MENU_PICK_TIMEOUT_MS: u64 = 750;

#[derive(Clone, Copy)]
struct MenuTarget {
    app: HWND,
    thread: u32,
    process: u32,
}

impl MenuTarget {
    unsafe fn capture() -> Self {
        let app = app_window();
        let mut process = 0;
        let thread = GetWindowThreadProcessId(app, &mut process);
        Self { app, thread, process }
    }

    unsafe fn is_live(self) -> bool {
        let mut process = 0;
        self.thread != 0 && GetWindowThreadProcessId(self.app, &mut process) == self.thread && process == self.process
    }
}

#[derive(Clone, Copy)]
struct MenuPick {
    target: MenuTarget,
    layout: Choice,
    popup: HWND,
    start: u64,
}

thread_local! {
    static MENU_PICK: Cell<Option<MenuPick>> = const { Cell::new(None) };
}

unsafe fn stop_menu_pick(bar: HWND) {
    KillTimer(bar, MENU_PICK_TIMER);
    MENU_PICK.set(None);
}

/// The fading picker owns foreground until it is destroyed. An input-language request sent before the
/// original app regains its keyboard focus can briefly change its layout, then be undone on activation.
unsafe fn queue_menu_pick(bar: HWND, target: MenuTarget, layout: Choice) {
    stop_menu_pick(bar);
    let foreground = GetForegroundWindow();
    if !target.is_live() || (foreground != target.app && !own_foreground()) {
        return;
    }
    KillTimer(bar, 7); // an exact selection replaces any older right-click cycle fallback
    MENU_PICK.set(Some(MenuPick { target, layout, popup: foreground, start: now_ms() }));
    if SetTimer(bar, MENU_PICK_TIMER, 15, Some(menu_pick_tick)) == 0 {
        MENU_PICK.set(None);
    }
}

unsafe extern "system" fn menu_pick_tick(bar: HWND, _: u32, _: usize, _: u32) {
    let Some(pick) = MENU_PICK.get() else {
        stop_menu_pick(bar);
        return;
    };
    let fg = GetForegroundWindow();
    if now_ms().saturating_sub(pick.start) >= MENU_PICK_TIMEOUT_MS || !pick.target.is_live()
        || (!fg.is_null() && fg != pick.target.app && fg != pick.popup)
    {
        stop_menu_pick(bar);
        return;
    }
    if fg != pick.target.app {
        return;
    }
    let focus = focused_window(pick.target.thread, null_mut());
    if focus.is_null() || GetAncestor(focus, GA_ROOT) != pick.target.app {
        return; // Windows has not restored the editor's actual focus yet
    }
    stop_menu_pick(bar);
    // Unlike right click, an arbitrary Win+Space fallback would select the wrong row.
    if let Some(tip) = pick.layout.1 {
        tip.activate();
    } else {
        PostMessageW(focus, WM_INPUTLANGCHANGEREQUEST, 0, pick.layout.0 as isize);
    }
    refresh_lang();
}

/// The picker's row of an input method, told the way Windows' own switcher does: the language, under it the keyboard or the
/// IME; at the left the IME's icon or the language's tag, with the keyboard's when the language has several.
unsafe fn picker_row((layout, tip): Choice, several: bool) -> fly::MItem {
    let bits = layout as usize as u32;
    let lang = bits as u16;
    // an IME's layout is its language's own; one of another language's (a US keyboard for Chinese) is a plain keyboard
    let tip = tip.or_else(|| match profile::enabled(lang)[..] { [one] if bits >> 16 == lang as u32 => Some(one), _ => None });
    let row = fly::MItem::new(language_name(lang));
    let short = lang_short_of(lang.into());
    if let Some(tip) = tip {
        return row.two_lines(tip.name(), tip.shared_icon(), (short, String::new()));
    }
    let keyboard = layout_names(layout).0;
    let sub = tf!("Раскладка: {keyboard}", "{keyboard} keyboard", ar: "لوحة مفاتيح {keyboard}", ja: "{keyboard} キーボード", pt: "Teclado {keyboard}", zh: "{keyboard} 键盘", es: "Teclado {keyboard}", de: "Tastatur: {keyboard}", fr: "Clavier {keyboard}", tr: "{keyboard} klavyesi", tw: "{keyboard} 鍵盤", uk: "Розкладка: {keyboard}", it: "Tastiera {keyboard}");
    let which = if several { klid_of(bits).and_then(|k| keyboard_tag(&k)).unwrap_or_default() } else { String::new() };
    row.two_lines(sub, null_mut(), (short, which))
}

/// The open picker: its window, the input methods of its rows, and the bar's own one its mark last followed.
struct Picker {
    window: HWND,
    rows: Vec<Choice>,
    seen: Choice,
}

thread_local! {
    static PICKER: RefCell<Option<Picker>> = const { RefCell::new(None) };
}

/// The row to mark once the input method went from `seen` to `now`; none while it did not change or has no row.
pub(super) fn row_to_mark<T: PartialEq>(rows: &[T], seen: &T, now: &T) -> Option<usize> {
    if seen == now { None } else { rows.iter().position(|row| row == now) }
}

/// The open picker has the keyboard, so Win+Space and Alt+Shift switch the bar's own thread: its mark follows that one.
pub(super) unsafe fn follow_in_picker() {
    PICKER.with_borrow_mut(|open| {
        let Some(picker) = open else { return };
        if !fly::is_open(fly::Kind::Menu) || fly::current_hwnd() != Some(picker.window) {
            *open = None;
            return;
        }
        let layout = GetKeyboardLayout(0);
        let tip = profile::active(layout);
        // a row without a text service stands for the layout alone
        let now = if picker.rows.contains(&(layout, tip)) { (layout, tip) } else { (layout, None) };
        if let Some(row) = row_to_mark(&picker.rows, &picker.seen, &now) {
            picker.seen = now;
            fly::mark_menu(row);
        }
    });
}

/// The input language picker above the language button.
pub(crate) unsafe fn lang_menu(bar: HWND) {
    picker(tip_cx(&bar_layout(bar), LANG), bar);
}

/// The picker on its own, for `topbar --preview lang`.
pub(crate) unsafe fn preview_picker() {
    let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); // the IMEs' names and icons
    picker(barmon::width() / 2, null_mut());
}

/// The picker centered on screen x `cx`.
unsafe fn picker(cx: i32, bar: HWND) {
    let target = MenuTarget::capture();
    let (list, cur) = choices(false);
    let several = |k: HKL| list.iter().filter(|o| o.0 as u16 == k as u16).count() > 1;
    let mut items: Vec<fly::MItem> = list.iter().map(|&k| picker_row(k, several(k.0)).on(k == cur)).collect();
    items.push(fly::MItem::new(t!("Параметры клавиатуры", "Keyboard settings", ar: "إعدادات لوحة المفاتيح", ja: "キーボード設定", pt: "Configurações do teclado", zh: "键盘设置", es: "Configuración del teclado", fr: "Paramètres du clavier", tw: "鍵盤設定", uk: "Параметри клавіатури", it: "Impostazioni della tastiera")).sep());
    let head = (null_mut(), "\u{E775}", t!("Язык ввода", "Input language", ar: "لغة الإدخال", ja: "入力言語", pt: "Idioma de entrada", zh: "输入语言", es: "Idioma de entrada", de: "Eingabesprache", fr: "Langue de saisie", tr: "Giriş dili", tw: "輸入語言", uk: "Мова вводу", it: "Lingua di input").to_string(), t!("Win+Пробел — следующий", "Win+Space — next one", ar: "Win+Space — التالية", ja: "Win+Space — 次の言語", pt: "Win+Espaço — o próximo", zh: "Win+Space — 下一个", es: "Win+Espacio — el siguiente", de: "Win+Leertaste — nächste", fr: "Win+Espace — suivante", tr: "Win+Space - sonraki dil", tw: "Win+Space — 下一個", uk: "Win+Пробіл — наступна", it: "Win+Space — successiva").to_string());
    let (rows, seen) = (list.clone(), choices(true).1);
    fly::menu(cx, Some(head), items, move |i| match list.get(i) {
        Some(&k) => queue_menu_pick(bar, target, k),
        None if winrust_common::settings::explorer_shell() => open(&wide("ms-settings:regionlanguage")),
        // without Explorer the page needs the shell borrowed and could open a file window instead (#328): the classic
        // input languages dialog needs no shell
        None => { let _ = Command::new("rundll32.exe").args(["shell32.dll,Control_RunDLL", "input.dll,,{C07337D3-DB2C-4D0B-9A93-B722A6C106E2}"]).spawn(); }
    });
    PICKER.set(fly::current_hwnd().map(|window| Picker { window, rows, seen }));
}

/// The window in front is one of the bar's own (Start, a flyout).
pub(crate) unsafe fn own_foreground() -> bool {
    let mut pid = 0u32;
    GetWindowThreadProcessId(GetForegroundWindow(), &mut pid);
    pid == std::process::id()
}

/// The next layout (or the previous one with `back`, Win+Shift+Space) for the app in front.
pub(crate) unsafe fn next_lang(bar: HWND, back: bool) {
    let own = own_foreground(); // our Start in front: switch this thread (app_window() is the app behind it)
    let (l, cur) = choices(own);
    if l.len() < 2 {
        return; // one layout: nothing to switch to
    }
    let i = l.iter().position(|&k| k == cur);
    let n = l.len();
    let (next, tip) = l[match (i, back) { (Some(i), false) => (i + 1) % n, (Some(i), true) => (i + n - 1) % n, (None, _) => 0 }];
    if let Some(tip) = tip {
        KillTimer(bar, 7);
        if !own && next != cur.0 {
            set_lang(bar, next); // activating the service alone leaves the layout of another program as it was
        }
        tip.activate();
        refresh_lang();
    } else if own {
        ActivateKeyboardLayout(next, 0);
        refresh_lang();
    } else {
        set_lang(bar, next);
    }
}
