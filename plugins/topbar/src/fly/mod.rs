// Own flyouts instead of the stock Windows ones: Start (search + all apps + power), Wi-Fi, volume, battery
// (+ brightness), calendar. One popup window; what it shows depends on `Kind`.
mod appicons;
mod start;
mod start_pins_ui;
mod radio;
mod bt;
mod cal_keys;
mod cal_wheel;
mod calendar;
mod cal_clock;
mod quick_time;
mod tiles;
pub(crate) mod menus; // the bar's right-click menu; its labels are shown in the settings' Bar menu page too
mod admin;
mod uninstall;
pub(super) use admin::{Launcher, start_admin_key};
pub(crate) use admin::diff_user_label;
mod draw;
pub(crate) use draw::win7;
mod hover;
mod ime;
mod reads;
mod rem_rows;
mod actions;
mod actions_panel;
mod layout;
mod menu_keys;
mod open;
mod panel;
mod panel_keys;
mod pos;
mod start_bar;
mod state;
mod sync;
mod wheel;
mod wnd;
mod wnd_key;
mod wnd_mouse;
#[cfg(test)]
mod tests;
use actions::*;
use actions::launch; // ours, not the bar's of the same name
use hover::*;
use layout::*;
use open::*;
pub(crate) use open::preview_start_settings;
use panel::*;
use pos::*;
use pos::ORDER; // ours, not the bar's of the same name
use state::*;
use sync::*;
use wheel::*;
use wnd::{proc, unfocused_unwatch, unfocused_watch};
pub(crate) use wnd::on_external_foreground;
pub use panel::{close, close_now, init, preview_start, toggle, toggle_click};
pub(crate) use panel::{move_over_pill, preview_type, toggle_month, typed};
pub(crate) use pos::{move_menu, move_to_bar};
pub use state::{MItem, sleep_now};
pub(crate) use state::{active_hwnd, menu_row_h, menu_width};
pub(crate) use sync::{bt_changed, radios_changed, wifi_changed};
use reads::ReadSlot;
pub(crate) use appicons::*;
pub(crate) use start::*;
use radio::*;
use bt::*;
pub(crate) use radio::brightness_fast; // the island reads it for its readout
use start_pins_ui::*;
use calendar::*;
use cal_clock::*;
use tiles::*;
pub(crate) use menus::*;
use menus::app_menu; // ours, not the bar's of the same name
use draw::paint; // ours, not the bar's of the same name
use super::*;
use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::{
    Condvar, Mutex, OnceLock,
    atomic::{AtomicBool, AtomicIsize, AtomicU64, Ordering::{Acquire, Relaxed, Release}},
};
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Quick,
    Volume,
    Wifi,
    Bt,
    Cal,
    Start,
    Menu, // right-click menu of the bar
    Tools, // Win7: the dropdown strip of Search, Task View, Recycle Bin and the gear
}
#[derive(Clone, Copy, PartialEq)]
enum Act {
    VolSlide,
    Outputs,
    Mixer, // the button after the volume slider: Windows' volume mixer, one slider per app
    BrightSlide,
    Mute,
    WifiSwitch,
    WifiScan, // look for networks again
    Tile(u8),
    WifiMore,
    NightMenu, // the night light tile's arrow: a menu of the filter's strengths
    VpnApp,  // the VPN tile's corner button: Mullvad's window, else Windows' VPN page
    VpnQuit, // the VPN tile's cross: closes Mullvad and its service while the VPN is off
    BtMore,
    BtSwitch,
    BtScan,
    BtDev(usize),
    BtOff(usize),
    Net(usize),
    NetOff(usize), Portal, // Disconnect of network i, or captive-portal sign-in link
    Ctx(u8), // an item of the Wi-Fi panel's right-click menu
    Settings(&'static str),
    Menu(u8),
    MenuClose(u8), // the × of a closable menu row
    MenuHead, // the menu's header when the caller gave it an action (#713)
    CalPrev,
    CalNext,
    CalToday,
    CalDay(i32), // a day of the shown month: the reminders below are for it
    RemEvery, // the reminder being typed: once, every day, week or month
    RemAdd,
    RemTime(Option<usize>), // clock button, or one of its presets
    RemDel(usize), // the picked day's reminder, by row
    Note(u32), // dismiss this notification
    NoteOpen(u32), // read it in full (#339)
    NoteClear,
    App(usize), // index into the filtered list
    StartLetter(usize), // fixed first-letter navigation rail of the grouped All list
    StartScroll, // the strip of Start’s scrollbar
    LetterHeader(usize), // clickable Start All-apps letter header: opens the letter-jump grid
    JumpLetter(usize), // enabled cell in the Start letter-jump grid
    PinItem(usize), // top-level Pinned Start App or Pinned Group index
    PinGroupBackdrop, // dimmed area behind an open Pinned Group card
    PinGroupCard, // empty area inside an open Pinned Group card
    PinGroupTitle, // editable group title inside an open Pinned Group card
    PinGroupMember(usize), // member tile inside an open Pinned Group card
    Power(u8),  // 0 lock, 1 sleep, 2 restart, 3 shut down, 4 hibernate
    PowerMenu,   // Win7 Start: the shut-down button's arrow opens the power menu
    PowerMenuClose, // Win7 Start: a click beside the open power menu closes it
    PowerGo(u8), // the question that follows a power button: yes
    PowerNo,     // ...and no
    Media(u8),  // quick settings' player: 0 previous, 1 play / pause, 2 next
    Keyboard,   // the on-screen keyboard button in the Start search field
    Store,      // the mod store banner, always at the top of Start
    Fav(usize), // a favourite of Start's quick access row (macOS style): index into APPS
    Link(u8),   // a place or a tool at the right of Start (macOS style): index into START_LINKS
    Tool(i32),  // Win7 tools dropdown: the bar key of the tool (SEARCH, TASKVIEW, TRASH, GEAR)
}
struct Net {
    ssid: String, // the label shown: unique per SSID, see ssid_label
    raw: Vec<u8>, // the SSID bytes themselves: identity, and what a new profile's SSID block needs
    q: i32,
    secure: bool,
    profile: Option<String>,
    connected: bool,
    auth: i32,
    g: windows_sys::core::GUID, // the adapter that sees it
    adapter: String, // connected and several adapters: the name of the one in use (#1572)
    ways: Vec<Way>, // the adapters that see it and are not connected to it
    conn: Option<Conn>,
}
/// The adapter to disconnect for the Disconnect action on network `i`: only that network's adapter,
/// never every Wi-Fi adapter (a second adapter may carry another connection, #1335).
fn disconnect_target(nets: &[Net], i: usize) -> Option<windows_sys::core::GUID> {
    nets.get(i).map(|n| n.g)
}
struct Conn {
    ssid: String,
    raw: Vec<u8>,
    auth: i32,
    q: i32,
    rx: u32, // Mbps
    tx: u32,
    phy: &'static str,
}
pub static PREVIEW: AtomicBool = AtomicBool::new(false); // `--preview`: stays open without focus
const READS_READY: u32 = WM_APP + 1;
const WIFI_CHANGED: u32 = WM_APP + 2;
const BRIGHTNESS_CHANGED: u32 = WM_APP + 3;
const RADIOS_CHANGED: u32 = WM_APP + 4;
const BT_CHANGED: u32 = WM_APP + 5;
static BT_NOTE: Mutex<Option<String>> = Mutex::new(None);
static READ_TARGET: AtomicIsize = AtomicIsize::new(0);
const ROWS: usize = 10;
const WM_APP_ICON: u32 = WM_APP + 20;
const ICON_TIMER: usize = 7; // icons that finished loading are shown together, not with a repaint each
const RECLAIM_TIMER: usize = 8; // reclaims focus from stock Start when it briefly steals activation
const WM_APP_APPS: u32 = WM_APP + 21;
/// Start's height below its app list: the gap and the power buttons.
const START_FOOT: i32 = 112;
const GRID_COLS: usize = 6;
const GRID_H: i32 = 82;

const GROUP: &str = "group:";
static OPEN_GROUP: Mutex<String> = Mutex::new(String::new());

const EN_CHARS: [char; 33] = [
    'q', 'w', 'e', 'r', 't', 'y', 'u', 'i', 'o', 'p', '[', ']', 'a', 's', 'd', 'f', 'g', 'h', 'j', 'k', 'l', ';', '\'', 'z', 'x', 'c', 'v', 'b', 'n', 'm', ',', '.', '`',
];
const RU_CHARS: [char; 33] = [
    'й', 'ц', 'у', 'к', 'е', 'н', 'г', 'ш', 'щ', 'з', 'х', 'ъ', 'ф', 'ы', 'в', 'а', 'п', 'р', 'о', 'л', 'д', 'ж', 'э', 'я', 'ч', 'с', 'м', 'и', 'т', 'ь', 'б', 'ю', 'ё',
];

/// The same keys typed in the other layout: "сркщьу" -> "chrome", "ntktuhfv" -> "телеграм".
fn flip_layout(q: &str) -> String {
    q.chars()
        .map(|c| EN_CHARS.iter().position(|&x| x == c).map(|i| RU_CHARS[i]).or_else(|| RU_CHARS.iter().position(|&x| x == c).map(|i| EN_CHARS[i])).unwrap_or(c))
        .collect()
}

// ---------- apps pinned to the Start panel (empty at first; added from right-click menus) ----------

static PIN_LAYOUT: Mutex<crate::start_pins::PinLayout> = Mutex::new(crate::start_pins::PinLayout { items: Vec::new() });

fn wstr(w: &[u16]) -> String {
    String::from_utf16_lossy(&w[..w.iter().position(|&c| c == 0).unwrap_or(w.len())])
}

pub fn is_open(k: Kind) -> bool {
    FLY.get() == Some(k)
}

/// The panel or menu that is open.
pub(crate) fn open_kind() -> Option<Kind> {
    FLY.get()
}

/// The calendar is open as the month alone, the island's: the bar's clock does not light up for it.
pub fn month_only() -> bool {
    FLY.get() == Some(Kind::Cal) && CAL_MINI.get()
}

pub fn has_text_input() -> bool {
    matches!(FLY.get(), Some(Kind::Start)) || FLY.get() == Some(Kind::Wifi) && PASS.with_borrow(|pass| pass.is_some())
}

pub fn any_open() -> bool { FLY.get().is_some() }

/// A flyout is open on the monitor `m`: it keeps the bar there, and only that one.
pub(crate) unsafe fn open_on(m: windows_sys::Win32::Graphics::Gdi::HMONITOR) -> bool {
    current_hwnd().is_some_and(|h| MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST) == m)
}

pub(crate) fn current_hwnd() -> Option<HWND> { let h = FH.get(); (!h.is_null() && FLY.get().is_some()).then_some(h) }

#[cfg(test)]
pub(crate) fn start_hwnd() -> HWND { START_HW.load(Acquire) as HWND }

pub(super) unsafe fn invalidate() {
    let h = FH.get();
    if !h.is_null() { InvalidateRect(h, null(), 0); }
}

/// Shared Start prefs changed in rust-settings: reload, clamp the open panel's scroll range, repaint in place.
pub(super) unsafe fn start_preferences_changed() {
    crate::start_prefs::reload();
    if is_open(Kind::Start) && !crate::mac() { clear_tile_glide(); OVER.set(None); clamp_start_scroll(size(Kind::Start).0); invalidate(); }
}

pub(crate) fn clear_windows_recent() { start::clear_windows_recent(); }

/// Update Start without clearing its session history when switching between enabled layouts.
pub(crate) fn set_windows_recent_layout(layout: crate::StartRecentLayout) {
    crate::set_opt(crate::Opt::StartRecent, layout as u32);
    if is_open(Kind::Start) && !crate::start_mac() {
        close_start_letters();
        clamp_start_scroll(size(Kind::Start).0);
        unsafe { invalidate() };
    }
}

/// Keeps Start's selection and any open pin interaction in sync with the pinned-page setting.
pub(crate) unsafe fn pinned_page_option_changed() {
    if !is_open(Kind::Start) || crate::start_mac() {
        return;
    }
    close_start_letters();
    close_pin_group(FH.get(), false);
    cancel_pin_drag(true);
    clamp_start_scroll(size(Kind::Start).0);
    invalidate();
}

/// Whether flyout `k` uses the glass window surface (Win7 Start paints an opaque GDI panel even in macOS style).
pub(super) fn fly_glass(k: Kind) -> bool { fly_glass_of(style().glass(), k, crate::start_win7()) }
pub(super) fn fly_glass_of(glass: bool, k: Kind, start_win7: bool) -> bool { glass && !(k == Kind::Start && start_win7) }

/// Short status line shown at the bottom of the open panel (Start: "Added to Start: ...").
pub fn note(s: &str) {
    NOTE.set(s.to_string());
}

/// Shared by the projection tile and Win+P.
pub(super) unsafe fn project() {
    close();
    let _ = std::process::Command::new("DisplaySwitch.exe").spawn();
}
