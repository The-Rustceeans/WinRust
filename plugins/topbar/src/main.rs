// topbar: replaces the Windows taskbar with a panel on the chosen screen edge,
// drawn in the Windows 11 taskbar palette: Start, pinned apps and open windows in the center; tray apps, language, wifi,
// volume, battery and date/time on the right. `--restore` brings the normal taskbar back (used by uninstall).
#![windows_subsystem = "windows"]
#![allow(unsafe_op_in_unsafe_fn)]
// Heap profiling with dhat, gated behind the `dhat` feature so normal builds keep the system allocator.
// Enables `bench_background_allocs` (see main_tests.rs); run it with `--features dhat`.
#[cfg(feature = "dhat")]
#[global_allocator]
static ALLOC: dhat::Alloc = dhat::Alloc;
use std::{
    cell::{Cell, RefCell},
    mem::{size_of, zeroed},
    os::windows::process::CommandExt,
    path::PathBuf,
    process::Command,
    ptr::{null, null_mut},
    thread,
    sync::Mutex,
    collections::HashMap,
    sync::atomic::{AtomicBool, AtomicIsize, Ordering::Relaxed},
};
#[macro_use]
extern crate winrust_common;
use winrust_common as i18n;
use winrust_common::style::{Style, card, on_accent, pal, rgb, style, ui_face};
mod app_icon; // the app-icon size rule, pure so it can be tested on any host
mod clip;
mod rec; // screen recording into an MP4 file
mod icon_contrast;
mod system_theme;
mod widgets; // the mods' widgets on the bar
mod emoji;
mod hist;
mod fly;
mod alt_order; // Alt+Tab order: normal windows before always-on-top overlays
mod slider; // the sliders' arithmetic, kept pure so it can be tested without Windows
mod file_manager;
mod mac; // the macOS style's dock
mod liquid; // its Liquid Glass, drawn by rust-glass
mod gpu_probe; // GPU content-path experiments: --gpu-preview renders a panel scene to an image, the timing test is --ignored
mod gpu_panel; // the Start list on the GPU (the switch is in rust-settings' Start menu card)
mod fade; // the glass going over from one look to the next, pure
mod quick;
mod surface;
mod tray;
mod tray_icon; // the NIF_ICON rule, testable without Windows
mod link; // the network icon's state: which connection is in use (pure, tested on the host)
mod status;
mod devbat; // the battery of connected mice, headsets and controllers
mod run;
mod snip; // which capture hotkey the bar owns (pure: host-tested)
mod shotcfg; // screenshot settings, names, upload arguments (pure: host-tested)
mod shot;
mod lang;
mod settings;
mod shared; // the look files other programs may write
mod second; // a bar on every other monitor
mod drop_target; // files dropped on the bar as an OLE drop target: a file opens with the app under the button
mod workarea; // the strip a monitor's bar reserves: pure geometry, testable on the host
mod barmon; // which monitor hosts the main bar (topbar-bar-monitor.txt)
mod pinmatch; // which pin a window belongs to: pure, testable on the host
mod start_pins; // Start menu Pinned Start Apps and Pinned Groups: pure, testable on the host
mod start_prefs; // live Start layout/grouping preferences shared with rust-settings
mod start_index; // locale-aware first-letter index and navigation arithmetic (pure, tested)
mod loose; // which loose .exe files rust-search finds become Start rows: pure, testable on the host
mod dropopen; // what a drop on an app's button does: pure, testable on the host
mod notif; // notifications under the calendar
mod lowbat; // the low battery notice without Explorer: once a level, the rule is pure
mod quiet; // "Do not disturb"
mod rem; // reminders of the calendar
mod days; // days off, moved working days and day names of the calendar, from the user's file
mod lunar; // Chinese lunar dates of the calendar, pure so they can be tested on the host
mod week; // the week number of a date: pure, testable on the host
mod shelf; // the notch a dock that got out of the way leaves at the bottom edge
mod soda_music; // the floating taskbar player beside Search
mod argus; // Argus's taskbar readings, hosted on the bar when its own taskbar is hidden
mod barmenu; // the bar's right-click menu: which items it has, in what order
mod arrange; // the Windows 10 arrangements of the menu: cascade, stacked, side by side, and their undo
mod agent; // Claude Code's hooks, shown in the island
mod island; // the Dynamic Island: a collapsible pill / notch at the top of the screen
mod thumbs;
mod fit;
mod preview_material;
mod wmi;
mod grouping; // which windows share one taskbar button
mod discord; // Discord's unread count from its window title
mod geometry;
mod options;
mod popups;
mod outside_click;
mod switcher;
mod switcher_hover; // when an Alt+Tab hover may take the selection
mod taskbar;
mod placement;
mod desk_icons;
mod apps;
mod pins;
mod buttons;
mod power;
mod anim;
mod edge;
mod dim;
mod fullscreen;
mod activate;
mod attention;
mod paint;
mod progress; // an app's progress on its button
mod events;
mod clock;
mod appmenu;
mod launch;
mod snap;
mod tiler; // automatic tiling while it is switched on
mod snap_group;
mod unsnap; // a snapped window gets its size back when pulled away
mod snapview; // the drag-to-edge snap's rule and its preview while dragging
mod winkeys; // Win+arrow keys without Explorer: the snap table and its geometry, pure (host-tested)
mod jump; // the apps' own jump lists in the right-click menu
mod gesture; // three-finger touchpad swipes: the rule, pure (host-tested)
mod ptp; // a precision touchpad's reports put together into frames in mm, pure (host-tested)
mod swipes; // Windows' own swipe setting and the part the bar takes over, pure (host-tested)
mod touchpad; // the touchpad swipes taken over from Explorer: its setting, Raw Input, acting on a swipe
mod bar_state;
mod layout_state;
mod bar_click;
mod bar_proc;
mod bar_timer;
mod bar_input;
mod startup;
mod start_program; // the program Start opens instead of ours
#[cfg(test)]
mod main_tests;
use geometry::*;
pub(crate) use options::*;
use popups::*;
use switcher::*;
use taskbar::*;
use placement::*;
use apps::*;
use pins::*;
pub(crate) use buttons::*;
pub(crate) use power::*;
use anim::*;
use edge::*;
pub(crate) use fullscreen::*;
pub(crate) use activate::*;
pub(crate) use paint::*;
use events::*;
pub(crate) use clock::*;
use appmenu::*;
pub(crate) use launch::*;
pub(crate) use snap::*;
pub(crate) use bar_state::*;
use layout_state::*;
use bar_click::*;
use bar_proc::*;
pub(crate) use startup::{apply_main_scale, main_bar_scale};
use {tray::*, link::*, status::*, run::*, shot::*, lang::*, settings::*};
use grouping::{group_key, is_host};
use windows::{
    Win32::{
        Media::Audio::{Endpoints::IAudioEndpointVolume, IMMDeviceEnumerator, MMDeviceEnumerator, eConsole, eRender},
        System::Com::{CLSCTX_ALL, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx, IPersistFile, STGM},
        UI::Shell::{IShellLinkW, ShellLink},
    },
    core::{Interface, PCWSTR},
};
use windows_sys::Win32::{
    Foundation::*,
    Globalization::{GetDateFormatW, GetLocaleInfoEx, GetLocaleInfoW, GetTimeFormatW, LocaleNameToLCID},
    Graphics::{
        Dwm::{DwmGetWindowAttribute, DwmSetWindowAttribute},
        Gdi::*,
        GdiPlus::{
            FillModeAlternate, GdipAddPathArc, GdipClosePathFigure, GdipCreateFromHDC, GdipCreatePath, GdipCreateSolidFill, GdipDeleteBrush, GdipDeleteGraphics, GdipDeletePath, GdipFillPath, GdipSetPixelOffsetMode,
            GdipSetSmoothingMode, GdiplusStartup, GdiplusStartupInput, GpBrush, GpGraphics, GpPath, GpSolidFill, PixelOffsetModeHalf, SmoothingModeAntiAlias,
            GdipCreatePen1, GdipDeletePen, GdipDrawArc, GdipDrawLine, GdipFillEllipse, GdipSetPenEndCap, GdipSetPenStartCap, GpPen, LineCapRound, UnitPixel,
        },
    },
    NetworkManagement::WiFi::*,
    System::{
        LibraryLoader::{GetModuleHandleW, GetProcAddress, LoadLibraryW},
        Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS},
        SystemInformation::{GetLocalTime, GetSystemTime, GetTickCount64},
        Threading::{OpenProcess, QueryFullProcessImageNameW, TerminateProcess},
        Time::{FileTimeToSystemTime, SystemTimeToFileTime},
    },
    UI::{Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*},
};


/// Right click on Start: the Win+X menu (Explorer's own is gone with the bar).
/// Win+X: (label in ru/en/ja/pt/zh, target); "!" targets are actions of ours, the rest goes through `open`.
const WINX_TOOLS: [(&str, &str, &str, &str, &str, &str); 16] = [
    ("Центр мобильности", "Mobility Center", "モビリティ センター", "Central de Mobilidade", "移动中心", "mblctr.exe"),
    ("Приложения и возможности", "Apps and Features", "アプリと機能", "Aplicativos e Recursos", "应用和功能", "ms-settings:appsfeatures"),
    ("Электропитание", "Power Options", "電源オプション", "Opções de Energia", "电源选项", "powercfg.cpl"),
    ("Просмотр событий", "Event Viewer", "イベント ビューアー", "Visualizador de Eventos", "事件查看器", "eventvwr.msc"),
    ("Система", "System", "システム", "Sistema", "系统", "ms-settings:about"),
    ("Диспетчер устройств", "Device Manager", "デバイス マネージャー", "Gerenciador de Dispositivos", "设备管理器", "devmgmt.msc"),
    ("Сетевые подключения", "Network Connections", "ネットワーク接続", "Conexões de Rede", "网络连接", "ms-settings:network"),
    ("Управление дисками", "Disk Management", "ディスクの管理", "Gerenciamento de Disco", "磁盘管理", "diskmgmt.msc"),
    ("Управление компьютером", "Computer Management", "コンピューターの管理", "Gerenciamento do Computador", "计算机管理", "compmgmt.msc"),
    ("Терминал", "Terminal", "ターミナル", "Terminal", "终端", "!term"),
    ("Диспетчер задач", "Task Manager", "タスク マネージャー", "Gerenciador de Tarefas", "任务管理器", "taskmgr.exe"),
    ("Параметры", "Settings", "設定", "Configurações", "设置", "ms-settings:"),
    ("Проводник", "File Explorer", "エクスプローラー", "Explorador de Arquivos", "文件资源管理器", "shell:MyComputerFolder"),
    ("Выполнить", "Run", "ファイル名を指定して実行", "Executar", "运行", "!run"),
    ("Рабочий стол", "Desktop", "デスクトップ", "Área de Trabalho", "桌面", "!desktop"),
    ("Представление задач", "Task View", "タスク ビュー", "Visão de Tarefas", "任务视图", "!taskview"),
];
const WINX_POWER: [(&str, &str, &str, &str, &str, &str); 5] = [
    ("Блокировка", "Lock", "ロック", "Bloquear", "锁定", "!lock"),
    ("Сон", "Sleep", "スリープ", "Suspender", "睡眠", "!sleep"),
    ("Гибернация", "Hibernate", "休止状態", "Hibernar", "休眠", "!hibernate"),
    ("Перезагрузка", "Restart", "再起動", "Reiniciar", "重启", "!restart"),
    ("Завершение работы", "Shut down", "シャットダウン", "Desligar", "关机", "!shutdown"),
];
/// The letters of each Win+X item in order, Windows' own (#321): Win+X, U, U shuts down; U, R restarts. The test below
/// keeps them on their items: one item added on top once shifted them all, and U, U hibernated.
const WINX_KEYS: [&str; 21] = ["b", "f", "o", "v", "y", "m", "w", "k", "g", "i", "t", "n", "e", "r", "d", "", "", "us", "uh", "ur", "uu"];

fn main() {
    winrust_common::launch::trust_env();
    winrust_common::crash::log_panics("topbar");
    if std::env::args().len() == 1 && winrust_common::launch::leave_job() {
        return; // the bar of an account without admin rights, from its logon task
    }
    startup::run();
}
