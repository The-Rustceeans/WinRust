//! Shared UI row, command, action, prompt, theme, and geometry types for rust-settings.

use crate::{audio, bright, ext, live, menu, net, overview, power, sidebar, wifi};
use windows_sys::Win32::Foundation::RECT;

pub(crate) enum Row {
    /// On when the DWORD equals `on_when`; a missing value counts as `default`.
    Toggle { label: String, key: &'static str, name: &'static str, on_when: u32, default: u32 },
    Info(String, String),
    /// A single horizontal progress bar row (label on left, accent percentage on right, bar below).
    Progress(String, u8),
    /// A click does `Op`; the value shown is read live.
    Cycle(String, fn() -> String, Op),
    /// Volume (speakers, microphone, one app) or brightness; an app slider also has its icon (file, index).
    Slider(String, Dial, Option<(String, i32)>),
    /// A row that does `Cmd` on a click; the value is shown dim on the right.
    Item(String, String, Cmd),
    /// One of the four slots of the display-arrangement picture; every slot draws its own quarter of it.
    Arrange(u8),
    /// A network adapter; a click shows or hides its details (the Info rows after it) when `bool` is set.
    Adapter(net::Adapter, bool),
    /// A section title above a group of rows (not clickable).
    Header(String),
    /// A switch whose state is read live (None: no such device, drawn disabled); a click does `Op`.
    Switch(String, fn() -> Option<bool>, Op),
    /// A visible Wi-Fi network and its status text: a click connects (asking for a password when it has no profile),
    /// a right click disconnects or forgets a saved one.
    Wifi(wifi::Net, String),
    /// A non-clickable status row of the Default apps page: label, status text, colour (green check: done).
    State(String, String, Tone),
    /// A right-click menu extension: its switch blocks or unblocks the CLSID; a click elsewhere expands its details.
    Menu(menu::Entry),
    /// A compact, indented detail line under an expanded right-click menu entry.
    Detail(menu::Detail),
    /// An optional Windows update (id, title, picked): its switch picks it for "Install selected".
    Optional(String, String, bool),
    /// One row of the style gallery; like `Arrange`, every row draws its part of a two-row line of cards.
    Styles(u8), Walls(Vec<live::Video>, u8), // Walls: a line of wallpaper thumbnails, in two rows like Styles
    /// The colour circles, over two rows.
    Swatches(u8),
    /// One of the four slots of the wallpaper's picture, drawn like `Arrange`.
    Preview(u8),
    /// Wraps a row with a muted second-line description inside `ROW_H`.
    Hint(Box<Row>, String),
    /// Topbar live preview (`kind`: 0 clock, 1 island, 2 bar, 3 buttons) or 4-card position picker.
    BarPreview(u8, u8), BarPosition(u8), PowerOrder, BarMenuItem(u8, bool, bool),
}
/// What a slider sets.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Dial {
    Sound(audio::Src),
    Bright,
}

impl Dial {
    pub(crate) fn level(self) -> Option<f32> {
        match self {
            Dial::Sound(src) => audio::volume(src),
            Dial::Bright => bright::level(),
        }
    }
    pub(crate) fn set(self, v: f32) {
        match self {
            Dial::Sound(src) => audio::set_volume(src, v),
            Dial::Bright => bright::set(v),
        }
        if self == Dial::Sound(audio::Src::Out) {
            overview::set_volume(v);
        }
    }
}
/// A slider being dragged and the ends of its bar (device px).
pub(crate) struct Drag {
    pub(crate) dial: Dial,
    pub(crate) l: i32,
    pub(crate) r: i32,
}

/// How a `Row::State` shows its value: good (green with a check), needs setup (accent), or not installed / inactive (dim).
#[derive(Clone, Copy)]
pub(crate) enum Tone {
    Good,
    Todo,
    Off,
}

#[derive(Clone, Copy)]
pub(crate) enum Op {
    Res,
    Hz,
    Mute,
    MicMute,
    Orient,
    Scale,
    Hdr,
    Monitor,  // which display the rows below act on
    Topology, // extend / duplicate / one screen only
    Primary,  // make the selected display the main one
    BarHere,  // the topbar's taskbar on the selected display (not the main one)
    Screen,
    Sleep,
    Lid { battery: bool, actions: power::LidActions },
    SaverAt, // the battery level at which Windows turns energy saver on
    Plan,
    PowerMode,
    Radio,  // Wi-Fi on/off
    Hidden, // asks for the name of a hidden network
    Nop, // a live value that does nothing when clicked
    OutDev, // playback device
    InDev,  // recording device
    AppOut(u32), // the playback device of one app (its process)
    Night,  // night-light strength
    NightSchedule, // the times Night Light turns on and off
    Proxy,  // asks for the proxy address
    Pac,    // asks for the proxy script address
    DnsAdapter, DnsPreset, DnsCustom, // adapter DNS configuration on the Network page
    Bt,     // Bluetooth radio
    Air,    // airplane mode
    Hot,    // mobile hotspot on/off
    HotName, // asks for the hotspot's network name
    HotPass, // asks for the hotspot's password
    UiLang, // the language of every WinRust program
    Look(u8), Aurora, Terminal, // WinRust look settings (look.rs), the Aurora backdrop toggle (glass/back.rs), the WinRust look in Windows Terminal
    BarOpt(u8), // a %APPDATA% choice of topbar, see topbar_opts
    BarFlag(u8), // a %APPDATA% toggle of topbar, see topbar_opts
    WinRustAutoUpdate, // turns WinRust's scheduled auto-update on/off
    WinRustNotifyOnly, // switch between silent auto-install and notify-before-install
    PictureScreen, LiveScreen, // which display "Choose a picture…" and the video rows act on
    LiveVolume,
    LiveSpeed,
    LiveFit,
    LivePause,
    DeskColor, // a solid color as the desktop background
    WallpaperLink, // the picture behind the link on the clipboard
    FwDomain, FwPrivate, FwPublic, SmartScreen, Pua,
    EdgeSmartScreen, EdgePua, Cfa, MemoryIntegrity,
}

/// The languages the drop-down offers, in the order it shows them.
pub(crate) const LANGS: [winrust_common::Lang; 15] = [winrust_common::Lang::En, winrust_common::Lang::Ru, winrust_common::Lang::Ja, winrust_common::Lang::Pt, winrust_common::Lang::Zh, winrust_common::Lang::Cs, winrust_common::Lang::Es, winrust_common::Lang::De, winrust_common::Lang::Fr, winrust_common::Lang::Tr, winrust_common::Lang::ZhTw, winrust_common::Lang::Ko, winrust_common::Lang::Uk, winrust_common::Lang::Ar, winrust_common::Lang::Pl];

#[derive(Clone)]
pub(crate) enum Cmd {
    Vpn(ext::Vpn),
    CleanTemp,
    EmptyBin,
    /// Check for a newer WinRust without admin rights (read-only).
    WinRustUpdate,
    /// Apply a detected WinRust update in-place inside Settings (asks UAC when clicked).
    WinRustApply(String),
    /// Restart one stale updated component in-place from Settings.
    WinRustRestart(&'static str),
    /// Restart all stale updated components in-place from Settings.
    WinRustRestartAll,
    /// The uninstall command and the program's icon (file, index).
    Uninstall(String, Option<(String, i32)>),
    BtPair(String),
    BtDevice(String), // a paired device: click connects, right click offers to remove it
    BtScan, Portal,
    AppsSort,
    BtFiles(&'static str), // fsquirt.exe -send / -receive
    Check,
    Install,
    InstallPicked,
    PickUpdate(String),
    Wallpaper, LockWallpaper, LockFromDesktop,
    /// Opens a site with free wallpapers in the browser.
    WallpaperSite(&'static str),
    OpenShortcuts(Option<&'static str>),
    /// A live wallpaper (a video of the user's own, or one of Wallpaper Engine's): a click plays it.
    Video(live::Video),
    LiveOff,
    /// Wallpaper Engine's own window.
    Engine, MoreWalls, // MoreWalls: every wallpaper, or only the first ones again
    /// Asks for a video of the user's own and plays it.
    AddVideo,
    /// Removes one of the user's own videos after a second click on its trash button.
    RemoveVideo(String),
    ResetColors,
    OpenPage(usize),
    BarAction(u8),
    UiFont,
    ResetUiFont,
    /// Opens Windows Settings > Default apps on the page of this registered app; `true`: it is already the default.
    DefaultApps(String, bool),
    /// Defender's command line tool with these arguments.
    Defender(&'static [&'static str]),
    /// Opens a Windows Security (`windowsdefender://`) page directly.
    DefenderUri(&'static str),
    /// Asks for a folder and scans it.
    ScanFolder,
    /// Takes this file out of quarantine.
    Restore(String),
    /// Toggles a Defender setting (or opens Windows Security when Tamper Protection locks it).
    SecToggle(&'static str),
    /// Asks for a folder and adds it as a Defender exclusion.
    AddExclusion,
    /// Removes a Defender path exclusion after a second click.
    RemoveExclusion(String),
    Reveal(String),
}
pub(crate) struct Page {
    pub(crate) title: String,
    pub(crate) rows: Vec<Row>,
}

/// A display being dragged in the arrangement picture (desktop pixels).
pub(crate) struct ArrDrag {
    pub(crate) idx: usize,
    pub(crate) grab: (i32, i32), // pointer minus the display's corner
    pub(crate) cur: (i32, i32),  // where the corner is now
    pub(crate) moved: bool,
}

/// A drop-down list under a row: the values to choose from, the current one, and its animation.
pub(crate) struct Pick {
    pub(crate) op: Op,
    pub(crate) row: usize, // the row (or part of the overview) it belongs to
    pub(crate) at: RECT, // where that is (device px)
    pub(crate) items: Vec<String>,
    pub(crate) cur: Option<usize>,
    pub(crate) hover: Option<usize>,
    pub(crate) top: usize, // first visible item when the list is longer than PICK_MAX
    pub(crate) t0: std::time::Instant,
}

pub(crate) enum Prompt {
    Ssid,
    /// The proxy address (false) or the proxy script address (true).
    Proxy(bool),
    /// An 802.1X network: first the user name, then the password.
    EapUser(wifi::Net),
    EapPass(wifi::Net, String),
    /// The network and whether it is a hidden one (then an empty password means an open network).
    Key(wifi::Net, bool),
    /// The mobile hotspot's network name / password.
    HotName,
    HotPass,
    /// The Night Light schedule: "HH:MM-HH:MM", empty turns it off.
    NightSchedule,
    /// Custom DNS servers for the selected adapter (prefill text).
    Dns(String),
}
/// The colours of the shared WinRust style, derived once per paint.
#[derive(Clone, Copy)]
pub(crate) struct Theme {
    pub(crate) bg: u32,
    pub(crate) card: u32,
    pub(crate) sep: u32,
    pub(crate) hover: u32,
    pub(crate) accent: u32,
    pub(crate) fg: u32,
    pub(crate) dim: u32,
    pub(crate) off: u32,
    pub(crate) square: bool,
    pub(crate) glass: bool, // translucent cards over the aurora, see glass.rs
    pub(crate) light: bool,
}

/// Desktop pixels <-> device pixels of the arrangement picture.
pub(crate) struct Map {
    pub(crate) s: f32,
    pub(crate) cx: f32,
    pub(crate) cy: f32,
    pub(crate) ox: f32,
    pub(crate) oy: f32,
}

impl Map {
    pub(crate) fn dev(&self, x: i32, y: i32) -> (i32, i32) {
        ((self.ox + (x as f32 - self.cx) * self.s) as i32, (self.oy + (y as f32 - self.cy) * self.s) as i32)
    }
    pub(crate) fn desk(&self, x: i32, y: i32) -> (i32, i32) {
        (((x as f32 - self.ox) / self.s + self.cx) as i32, ((y as f32 - self.oy) / self.s + self.cy) as i32)
    }
}

pub(crate) enum Act {
    /// Toggles the switch of a right-click menu handler (blocks or unblocks its CLSID).
    Menu(String, bool),
    /// Opens or closes the details of a right-click menu handler.
    MenuToggle(String),
    Home,
    Nav(sidebar::Nav),
    Part(usize, overview::Part, RECT),
    Track(i32),
    Flip(&'static str, &'static str, u32),
    Do(Op),
    Pick(Op, usize, RECT), // open the list of values of the row at this index and place
    Slide(Dial, i32),
    Cmd(Cmd),
    Arr(i32, i32),
    Gallery(i32, u8), // x and the gallery row
    Swatch(i32),
    Wifi(wifi::Net),
    Adapter(String),
    SecCard(usize),
    TopbarCard(usize),
    BarPos(i32), PowerPill(i32), BarMenuChip(u8, bool, i32),
}
