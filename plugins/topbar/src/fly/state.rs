//! topbar flyouts: shared thread-local state, menu item type, and quick-state helpers.

use super::*;
use windows_sys::core::GUID;

thread_local! {
    pub(super) static READING: Cell<Option<u32>> = const { Cell::new(None) };
    pub(super) static NOTE_SCROLL: Cell<i32> = const { Cell::new(0) };
    // real px a panel next to a bar of another monitor can take (`move_to_bar`); 0 = next to the main bar (`pop_room`)
    pub(super) static BAR_ROOM: Cell<i32> = const { Cell::new(0) };
    pub(super) static FLY: Cell<Option<Kind>> = const { Cell::new(None) };
    pub(super) static FH: Cell<HWND> = const { Cell::new(null_mut()) };
    pub(super) static DEACT: Cell<(Option<Kind>, u64)> = const { Cell::new((None, 0)) }; // panel closed by losing focus, and when
    pub(super) static RECLAIM_TRIES: Cell<u8> = const { Cell::new(0) };
    pub(super) static CAL: Cell<(i32, i32)> = const { Cell::new((2026, 1)) };
    pub(super) static SELDAY: Cell<(i32, i32, i32)> = const { Cell::new((0, 0, 0)) }; // the day clicked in the month; 0 = today
    pub(super) static REM_TEXT: RefCell<String> = const { RefCell::new(String::new()) }; // the reminder being typed
    pub(super) static REM_EVERY: Cell<crate::rem::Every> = const { Cell::new(crate::rem::Every::Once) }; // how the reminder being typed repeats
    pub(super) static REM_PAST: Cell<bool> = const { Cell::new(false) }; // the last Add was refused: that time has passed, or there is none such
    pub(super) static NETS: RefCell<Vec<Net>> = const { RefCell::new(Vec::new()) };
    pub(super) static NO_ACCESS: Cell<bool> = const { Cell::new(false) };
    pub(super) static NET_READY: Cell<bool> = const { Cell::new(false) };
    pub(super) static BRIGHT: Cell<i32> = const { Cell::new(-1) }; // -1 = no controllable display
    pub(super) static PASS: RefCell<Option<(usize, String, GUID)>> = const { RefCell::new(None) }; // the password being typed: network, text, adapter to join with
    pub(super) static NOTE: RefCell<String> = const { RefCell::new(String::new()) };
    pub(super) static CONNECTING: RefCell<Option<(String, u64, GUID)>> = const { RefCell::new(None) }; // the network being joined, since when and by which adapter: its row animates
    pub(super) static CTX: RefCell<Option<(String, GUID, i32, i32, u64)>> = const { RefCell::new(None) }; // Wi-Fi right-click menu: network (by name and adapter: the list reorders), x, y (px), opened at
    pub(super) static QUERY: RefCell<String> = const { RefCell::new(String::new()) };
    pub(super) static QUERY_GEN: Cell<u64> = const { Cell::new(0) };
    pub(super) static PINNED_GEN: Cell<u64> = const { Cell::new(0) };
    pub(super) static OPEN_GROUP_GEN: Cell<u64> = const { Cell::new(0) };
    pub(super) static FILTER_CACHE: RefCell<Option<((u64, u64, u64, u64, u64), Vec<usize>, Seg)>> = const { RefCell::new(None) };
    pub(super) static SEG: Cell<Seg> = const { Cell::new(Seg { at: 0, n: 0, new: 0 }) }; // the recent apps in the list as it is shown
    pub(super) static SCROLL: Cell<usize> = const { Cell::new(0) };
    pub(super) static SELALL: Cell<bool> = const { Cell::new(false) }; // Ctrl+A in the search: the next key replaces the query
    pub(super) static ICONS: RefCell<HashMap<Vec<u16>, HICON>> = RefCell::new(HashMap::new()); // by path: the app list is reloaded and reordered
    pub(super) static ICON_RETRY: RefCell<HashSet<Vec<u16>>> = RefCell::new(HashSet::new()); // paths whose icon failed once: retried once
    pub(super) static SEL: Cell<usize> = const { Cell::new(0) }; // Start: the row Enter opens (arrow keys move it)
    pub(super) static CHOSEN: Cell<bool> = const { Cell::new(false) }; // Start: an arrow explicitly chose SEL; otherwise favourites lead
    pub(super) static OVER: Cell<Option<Act>> = const { Cell::new(None) };
    pub(super) static DRAG: Cell<u8> = const { Cell::new(0) }; // 0 none, 1 volume slider, 2 brightness slider
    pub(super) static MENU_X: Cell<i32> = const { Cell::new(0) };
    pub(super) static CAL_MINI: Cell<bool> = const { Cell::new(false) }; // the calendar shows the month alone (opened from the island's date)
    pub(super) static CONFIRM: Cell<i32> = const { Cell::new(-1) }; // 0..5 (the power index) while Start asks "really?", else -1
    pub(super) static POWER_MENU: Cell<bool> = const { Cell::new(false) }; // Win7 Start: the shut-down button's arrow opened the power menu
    pub(super) static FIN: Cell<(i32, i32)> = const { Cell::new((0, 0)) }; // where the open flyout rests
    pub(super) static FIN_TOP: Cell<bool> = const { Cell::new(false) }; // fixed top rather than fixed bottom on resize
    pub(super) static ICON_WAIT: Cell<bool> = const { Cell::new(false) }; // ICON_TIMER runs on the open panel
    pub(super) static T0: Cell<u64> = const { Cell::new(0) }; // when it started opening
    pub(super) static JUST: RefCell<(String, u64)> = const { RefCell::new((String::new(), 0)) }; // the app pinned last and when: its row pulses
    pub(super) static GHOST: Cell<(HWND, u64, (i32, i32))> = const { Cell::new((null_mut(), 0, (0, 0))) }; // the closing flyout: window, start, position
    pub(super) static REPLACING: Cell<HWND> = const { Cell::new(null_mut()) }; // previous flyout kept alive during seamless handoff
    pub(super) static READ_GENERATION: Cell<u64> = const { Cell::new(0) };
    pub(super) static SCAN_NETWORKS: Cell<bool> = const { Cell::new(false) };
    pub(super) static SCAN_SPIN: Cell<u64> = const { Cell::new(0) }; // when the refresh button was pressed
    pub(super) static NET_READ: RefCell<ReadSlot<NetworkSnapshot>> = const { RefCell::new(ReadSlot::new()) };
    pub(super) static QUICK_READ: RefCell<ReadSlot<QuickState>> = const { RefCell::new(ReadSlot::new()) };
    pub(super) static BRIGHT_READ: RefCell<ReadSlot<i32>> = const { RefCell::new(ReadSlot::new()) };
    pub(super) static QUICK_CACHE: Cell<QuickState> = const { Cell::new(QuickState { access: false, saver: false, night_light: None, night_k: 0, light: [true; 2] }) };
    pub(super) static BT_DEVS: RefCell<Vec<BtDev>> = const { RefCell::new(Vec::new()) };
    pub(super) static BT_ON: Cell<Option<bool>> = const { Cell::new(None) };
    pub(super) static BT_READY: Cell<bool> = const { Cell::new(false) };
    pub(super) static BT_BUSY: RefCell<Option<(String, bool, u64)>> = const { RefCell::new(None) };
    pub(super) static BT_SCAN_SPIN: Cell<u64> = const { Cell::new(0) };
    pub(super) static BT_READ: RefCell<ReadSlot<BtSnapshot>> = const { RefCell::new(ReadSlot::new()) };
}


pub(super) static FLY_HW: AtomicIsize = AtomicIsize::new(0); // current open flyout HWND for keyboard-hook Esc dismissal
pub(super) static EXE_GEN: AtomicU64 = AtomicU64::new(0);

/// Current open flyout HWND (any kind), readable from the keyboard hook thread.
pub(crate) fn active_hwnd() -> HWND {
    FLY_HW.load(Acquire) as HWND
}
pub(super) static LOOSE_WORK: OnceLock<(Mutex<Option<(u64, String, isize)>>, Condvar)> = OnceLock::new();

pub(super) struct NetworkSnapshot {
    pub(super) nets: Vec<Net>,
    pub(super) denied: bool,
    pub(super) radio: Option<bool>,
}

// ---------- geometry ----------


/// One row of a menu flyout: a label (with a window's icon when it stands for a window), a dim keyboard hint on the right,
/// a dot when it is the current choice, red when it destroys something, a separator line above it when `sep`. With `sub` it
/// is a taller row of two lines, its icon or tag in a column at the left, lit like a tile of the quick panel when current.
pub struct MItem {
    pub icon: HICON,
    pub label: String,
    pub sub: String,
    pub tag: (String, String), // the short name a two-line row shows without an icon, and what tells it from its namesakes
    pub hint: std::borrow::Cow<'static, str>,
    pub on: bool,
    pub danger: bool,
    pub sep: bool,
    pub close: bool, // a window's row: a × on hover (and a middle click) closes that window only (#401)
    pub head: bool,  // a section caption (a jump list's "Tasks"): small dim text, not clickable
}

impl MItem {
    pub fn new(label: impl Into<String>) -> Self {
        MItem { icon: null_mut(), label: label.into(), sub: String::new(), tag: Default::default(), hint: "".into(), on: false, danger: false, sep: false, close: false, head: false }
    }
    pub fn head(label: impl Into<String>) -> Self {
        MItem { head: true, ..MItem::new(label) }
    }
    pub fn closable(mut self) -> Self {
        self.close = true;
        self
    }
    pub fn hint(mut self, h: impl Into<std::borrow::Cow<'static, str>>) -> Self {
        self.hint = h.into();
        self
    }
    pub fn two_lines(mut self, sub: String, icon: HICON, tag: (String, String)) -> Self {
        (self.sub, self.icon, self.tag) = (sub, icon, tag);
        self
    }
    pub fn on(mut self, on: bool) -> Self {
        self.on = on;
        self
    }
    pub fn danger(mut self) -> Self {
        self.danger = true;
        self
    }
    pub fn sep(mut self) -> Self {
        self.sep = true;
        self
    }
}

pub(super) type Pick = Box<dyn FnOnce(usize)>;
pub(super) type Action = Box<dyn FnOnce()>;
thread_local! {
    pub(super) static MITEMS: RefCell<Vec<MItem>> = const { RefCell::new(Vec::new()) };
    pub(super) static MHEAD: RefCell<Option<(HICON, &'static str, String, String)>> = const { RefCell::new(None) }; // icon (or a glyph when null), title, subtitle
    pub(super) static MHEAD_ACT: RefCell<Option<Action>> = const { RefCell::new(None) }; // runs when the menu's header is clicked (#713)
    pub(super) static MPICK: RefCell<Option<Pick>> = const { RefCell::new(None) };
    pub(super) static MCLOSE: RefCell<Option<Pick>> = const { RefCell::new(None) }; // gets the index of a closable row whose × was clicked
    pub(super) static MKEYS: RefCell<(String, Vec<&'static str>)> = const { RefCell::new((String::new(), Vec::new())) };
}
const MW: i32 = 272; // menu width
const MROW: i32 = 38;
pub(super) const MSUB: i32 = 14; // how much taller a row of two lines is
pub(super) const MHEAD_H: i32 = 58;

thread_local! {
    // a menu of long names (the sound outputs) asks for more width: taken by the next menu() and kept while it is open
    pub(super) static MENU_ADD: Cell<(i32, i32)> = const { Cell::new((0, 0)) }; // (for the next menu, of the open one)
}
/// The menu's width and row height without the open menu's own adjustments: the settings' Bar menu editor draws
/// its picture of the menu at the same size (the Mac's menus are narrower and denser).
pub(crate) fn menu_width() -> i32 { if crate::mac() { 252 } else { MW } }
pub(crate) fn menu_row_h() -> i32 { if crate::mac() { 30 } else { MROW } }

/// The menu's width, row height and header height: the Mac's menus are narrower and denser.
pub(super) fn mw() -> i32 {
    menu_width() + MENU_ADD.get().1
}
pub(super) fn mrow() -> i32 { menu_row_h() }
pub(super) fn mhead_h() -> i32 { if crate::mac() { 50 } else { MHEAD_H } }

pub use winrust_common::power::sleep_now;

/// Start's restart and shut down buttons finish a waiting Windows update on the way (the macOS style).
pub(super) fn update_at_power() -> bool {
    crate::start_mac() && crate::mac::update_waits()
}

#[derive(Clone, Copy)]
pub(super) struct QuickState {
    pub(super) access: bool,
    pub(super) saver: bool,
    pub(super) night_light: Option<bool>,
    pub(super) night_k: u32, // the own filter's strength, 0 when off
    pub(super) light: [bool; 2],
}

impl QuickState {
    pub(super) fn read() -> Self {
        use crate::quick;
        Self {
            access: quick::accessibility_on(),
            saver: quick::energy_saver(),
            night_light: quick::night_light(),
            night_k: quick::night_kelvin(),
            light: quick::windows_light(),
        }
    }
}

// ---------- window proc ----------

pub(super) unsafe fn query_changed(hw: HWND) {
    close_start_letters();
    close_pin_group(hw, false);
    POWER_MENU.set(false);
    cancel_pin_drag(true);
    QUERY_GEN.set(QUERY_GEN.get().wrapping_add(1));
    SCROLL.set(0);
    SCROLL_Y.set(0);
    reset_start_wheel();
    SEL.set(0);
    find_loose_exes(hw);
}

/// A row of the night light tile's menu, named as on WinRust Settings' Display page.
pub(super) fn night_step_label(k: u32) -> String {
    match k {
        5500 => tf!("Слабый · {} K", "Low · {} K", ar: "منخفض · {} K", ja: "弱 · {} K", pt: "Fraco · {} K", zh: "弱 · {} K", es: "Baja · {} K", de: "Schwach · {} K", fr: "Faible · {} K", tr: "Düşük · {} K", tw: "低 · {} K", uk: "Слабкий · {} K", pl: "Niskie · {} K", k),
        4800 => tf!("Средний · {} K", "Medium · {} K", ar: "متوسط · {} K", ja: "中 · {} K", pt: "Médio · {} K", zh: "中 · {} K", es: "Media · {} K", de: "Mittel · {} K", fr: "Moyen · {} K", tr: "Orta · {} K", tw: "中 · {} K", uk: "Середній · {} K", pl: "Średnie · {} K", k),
        4200 => tf!("Сильный · {} K", "Strong · {} K", ar: "قوي · {} K", ja: "強 · {} K", pt: "Forte · {} K", zh: "强 · {} K", es: "Fuerte · {} K", de: "Stark · {} K", fr: "Fort · {} K", tr: "Güçlü · {} K", tw: "強 · {} K", uk: "Сильний · {} K", pl: "Silne · {} K", k),
        3600 => tf!("Очень сильный · {} K", "Very strong · {} K", ar: "قوي جدًا · {} K", ja: "とても強 · {} K", pt: "Muito forte · {} K", zh: "很强 · {} K", es: "Muy fuerte · {} K", de: "Sehr stark · {} K", fr: "Très fort · {} K", tr: "Çok güçlü · {} K", tw: "很強 · {} K", uk: "Дуже сильний · {} K", pl: "Bardzo silne · {} K", k),
        _ => tf!("Максимальный · {} K", "Maximum · {} K", ar: "الحد الأقصى · {} K", ja: "最大 · {} K", pt: "Máximo · {} K", zh: "最高 · {} K", es: "Máxima · {} K", de: "Maximal · {} K", fr: "Maximal · {} K", tr: "En yüksek · {} K", tw: "最高 · {} K", uk: "Максимальний · {} K", pl: "Maksymalne · {} K", k),
    }
}

/// Mullvad's window hides itself when it loses the focus, and it has no taskbar button. Started from the tile it came up
/// without the focus, so it never lost it and stayed on screen with no way to close it: once its window shows, the bar
/// brings it to the front, and a click anywhere else then hides it as from its own tray icon.
pub(super) fn focus_when_shown(title: &'static str) {
    crate::shared::spawn(move || unsafe {
        for _ in 0..40 {
            std::thread::sleep(std::time::Duration::from_millis(100));
            let w = FindWindowW(wide("Chrome_WidgetWin_1").as_ptr(), wide(title).as_ptr());
            if !w.is_null() && IsWindowVisible(w) != 0 {
                PostMessageW(crate::BAR.load(Relaxed) as HWND, crate::FOCUS_WIN, w as WPARAM, 0);
                return;
            }
        }
    });
}

