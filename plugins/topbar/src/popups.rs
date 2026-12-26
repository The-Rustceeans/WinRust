//! topbar: the small flyout popup and the hover tooltips.
//! (split out of main.rs; shares its items through `super::*`).

use super::*;

static VOL_OSD_PENDING: AtomicBool = AtomicBool::new(false);

thread_local! {
    pub(super) static TIPWND: Cell<HWND> = const { Cell::new(null_mut()) };
    static TIP: RefCell<String> = const { RefCell::new(String::new()) };
    static TIP_OSD: Cell<Option<OsdKind>> = const { Cell::new(None) };
    static TIP_BTNS: RefCell<Vec<(RECT, shot::NoticeBtn)>> = const { RefCell::new(Vec::new()) }; // the notice's buttons and their rects
    static TIP_THUMB: RefCell<Option<(String, HBITMAP)>> = const { RefCell::new(None) }; // the notice's picture, loaded once per file
    static TRAY_MENU_OWNER: Cell<u32> = const { Cell::new(0) };
    static TRAY_MENU_UNTIL: Cell<u64> = const { Cell::new(0) }; // after a right click: whoever comes to the front until then shows the menu
    static TF_ANIM: Cell<(u64, i32, i32)> = const { Cell::new((0, 0, 0)) }; // tray flyout: when it opened, its final x, y
    static FLY_OVER: Cell<(HWND, i32)> = const { Cell::new((null_mut(), 0)) }; // another monitor's bar the tray flyout was opened from, and its chevron's x
    static FLY_PRESS: Cell<Option<FlyPress>> = const { Cell::new(None) };
    static FLY_SCALE: Cell<f32> = const { Cell::new(1.0) };
    static FHOT: Cell<i32> = const { Cell::new(-1) };
}

mod bright_osd;
mod desk_osd;
mod fly_wnd;
mod notice;
mod notice_draw;
mod overflow;
mod tip_wnd;
mod vol_osd;

use notice::thumb_drop;
use notice_draw::notice_geo;
use overflow::FlyPress;
pub(crate) use bright_osd::{brightness_osd_read, poll_brightness_osd};
pub(crate) use desk_osd::{show_desktop_osd, start_desktop_watch, stop_desktop_watch};
pub(crate) use fly_wnd::{fly_proc, tray_flyout_on_bar, tray_flyout_on_primary, tray_foreground_changed};
pub(crate) use notice::{pointer_on_tip, repaint_tip};
pub(crate) use overflow::{fly_over, fly_px, fly_refresh, fly_toggle};
#[cfg(test)] pub(crate) use overflow::{dedup_tray_entries, fly_dimensions};
pub(crate) use tip_wnd::tip_proc;
pub(crate) use vol_osd::{TIP_EX_STYLE, request_vol_osd, show_vol_osd};
use vol_osd::{OsdKind, set_tip_transparent, show_brightness_osd, show_osd_pill, show_osd_pill_sized, tip_font};
#[cfg(test)] use vol_osd::{OSD_SWP_FLAGS, tip_ex_style_for_osd, vol_osd_fill_width, vol_osd_glyph, vol_osd_pos};

/// Tooltip text of a bar element ("" = none).
pub(super) unsafe fn tip_text(h: i32) -> String {
    match h {
        TOOLS => t!("Инструменты", "Tools", ar: "الأدوات", tw: "工具", uk: "Інструменти", es: "Herramientas", fr: "Outils", de: "Tools", tr: "Araçlar", it: "Strumenti").into(),
        SEARCH => t!("Поиск", "Search", ar: "البحث", ja: "検索", pt: "Pesquisar", de: "Suchen", fr: "Rechercher", tr: "Ara", ko: "검색", tw: "搜尋", zh: "搜索", es: "Buscar", uk: "Пошук", it: "Cerca").into(),
        TRASH => t!("Корзина", "Recycle Bin", ar: "سلة المحذوفات", ja: "ごみ箱", pt: "Lixeira", zh: "回收站", es: "Papelera", de: "Papierkorb", fr: "Corbeille", tr: "Geri Dönüşüm Kutusu", tw: "資源回收筒", ko: "휴지통", uk: "Кошик", it: "Cestino").into(),
        TASKVIEW => t!("Представление задач", "Task View", ar: "عرض المهام", ja: "タスク ビュー", pt: "Visão de Tarefas", es: "Vista de tareas", de: "Aufgabenansicht", fr: "Affichage des tâches", tr: "Görev Görünümü", tw: "工作檢視", ko: "작업 보기", zh: "任务视图", uk: "Подання завдань", it: "Visualizzazione attività").into(),
        BELL => t!("Уведомления", "Notifications", ar: "الإشعارات", ja: "通知", pt: "Notificações", zh: "通知", es: "Notificaciones", tw: "通知", uk: "Сповіщення", fr: "Notifications", de: "Benachrichtigungen", tr: "Bildirimler", it: "Notifiche").into(),
        POW_R | POW_S | POW_H => crate::power_name(h).into(),
        KEYB => t!("Сенсорная клавиатура", "Touch keyboard", ar: "لوحة مفاتيح اللمس", ja: "タッチ キーボード", pt: "Teclado virtual", zh: "触摸键盘", es: "Teclado táctil", de: "Touchtastatur", fr: "Clavier tactile", tr: "Dokunmatik klavye", tw: "觸控式鍵盤", ko: "터치 키보드", uk: "Сенсорна клавіатура", it: "Tastiera virtuale").into(),
        0 => t!("Пуск", "Start", ar: "ابدأ", ja: "スタート", pt: "Iniciar", de: "Start", fr: "Démarrer", tr: "Başlat", ko: "시작", tw: "開始", zh: "开始", es: "Iniciar", uk: "Пуск", it: "Start").into(),
        TAPP => t!("Скрытые значки", "Hidden icons", ar: "الأيقونات المخفية", ja: "隠れているアイコン", pt: "Ícones ocultos", de: "Ausgeblendete Symbole", fr: "Icônes cachées", tr: "Gizli simgeler", ko: "숨겨진 아이콘", tw: "隱藏的圖示", zh: "隐藏的图标", es: "Iconos ocultos", uk: "Приховані значки", it: "Icone nascoste").into(),
        GEAR if crate::winrust_settings().is_some() => t!("Настройки WinRust", "WinRust Settings", ar: "إعدادات WinRust", ja: "WinRust の設定", pt: "Configurações do WinRust", zh: "WinRust 设置", es: "Configuración de WinRust", de: "WinRust-Einstellungen", fr: "Paramètres de WinRust", tr: "WinRust ayarları", tw: "WinRust 設定", ko: "WinRust 설정", uk: "Налаштування WinRust", it: "Impostazioni di WinRust").into(),
        GEAR => t!("Настройки панели", "Bar settings", ar: "إعدادات الشريط", ja: "バーの設定", pt: "Configurações da barra", zh: "任务栏设置", es: "Configuración de la barra", de: "Leisteneinstellungen", fr: "Paramètres de la barre", tr: "Çubuk ayarları", tw: "工作列設定", ko: "작업 표시줄 설정", uk: "Налаштування панелі", it: "Impostazioni della barra").into(),
        SHOWDESK => t!("Показать рабочий стол", "Show desktop", ar: "إظهار سطح المكتب", ja: "デスクトップを表示", pt: "Mostrar a área de trabalho", zh: "显示桌面", es: "Mostrar escritorio", de: "Desktop anzeigen", fr: "Afficher le bureau", tr: "Masaüstünü göster", tw: "顯示桌面", uk: "Показати робочий стіл", it: "Mostra desktop").into(),
        CLOCK => {
            let mut t: SYSTEMTIME = zeroed();
            GetLocalTime(&mut t);
            let mut b = [0u16; 80];
            let n = GetDateFormatW(0x0400, 2, &t, null(), b.as_mut_ptr(), 80).max(1) as usize - 1; // DATE_LONGDATE
            String::from_utf16_lossy(&b[..n])
        }
        LANG => tf!("Язык ввода: {}", "Input language: {}", ar: "لغة الإدخال: {}", ja: "入力言語: {}", pt: "Idioma de entrada: {}", zh: "输入语言：{}", es: "Idioma de entrada: {}", de: "Eingabesprache: {}", fr: "Langue de saisie\u{00A0}: {}", tr: "Giriş dili: {}", tw: "輸入語言：{}", uk: "Мова вводу: {}", it: "Lingua di input: {}", current_name()),
        WIFI_I => match net() {
            Link::Wifi(q) => tf!("Wi‑Fi · сигнал {q}%", "Wi‑Fi · signal {q}%", ar: "Wi‑Fi · قوة الإشارة {q}%", ja: "Wi‑Fi · 信号 {q}%", pt: "Wi‑Fi · sinal {q}%", zh: "Wi‑Fi · 信号 {q}%", es: "Wi‑Fi · señal {q}%", de: "Wi‑Fi · Signal {q} %", fr: "Wi‑Fi · signal {q}\u{00A0}%", tr: "Wi-Fi · sinyal %{q}", tw: "Wi‑Fi · 訊號 {q}%", uk: "Wi‑Fi · сигнал {q}%", it: "Wi‑Fi · segnale {q}%"),
            Link::NoInternet(_) => t!("Wi‑Fi подключён, но интернета нет", "Wi‑Fi connected, no internet", ar: "Wi‑Fi متصل، لا يوجد إنترنت", ja: "Wi‑Fi 接続済み、インターネットなし", pt: "Wi‑Fi conectado, sem internet", zh: "Wi‑Fi 已连接，无 Internet", es: "Wi‑Fi conectado, sin internet", de: "Wi‑Fi verbunden, kein Internet", fr: "Wi‑Fi connecté, sans accès à Internet", tr: "Wi-Fi bağlı, internet yok", tw: "Wi‑Fi 已連線，沒有網際網路", uk: "Wi‑Fi підключено, але інтернету немає", it: "Wi‑Fi connesso, nessun accesso a Internet").into(),
            Link::Cable => t!("Интернет по кабелю", "Internet over a cable", ar: "الإنترنت عبر كبل", ja: "有線のインターネット", pt: "Internet por cabo", zh: "有线网络", es: "Internet por cable", de: "Internet über Kabel", fr: "Internet par câble", tr: "Kablolu internet", tw: "有線網路", uk: "Інтернет через кабель", it: "Internet via cavo").into(),
            Link::Offline => t!("Нет подключения к сети", "Not connected", ar: "غير متصل", ja: "未接続", pt: "Não conectado", zh: "未连接", es: "No conectado", de: "Nicht verbunden", fr: "Non connecté", tr: "Bağlı değil", tw: "未連線", uk: "Немає підключення до мережі", it: "Non connesso").into(),
        },
        CPU_METER => widgets::cpu_tip(),
        VOL_I => vol_tip(),
        DEV_I => crate::devbat::list().iter().map(|d| format!("{} {}%", d.name, d.pct)).collect::<Vec<_>>().join("  ·  "),
        BAT_I => match BAT.get() {
            (p, ac) if p >= 0 => tf!("Батарея {p}%{}", "Battery {p}%{}", ar: "البطارية {p}%{}", ja: "バッテリー {p}%{}", pt: "Bateria {p}%{}", zh: "电量 {p}%{}", de: "Akku {p} %{}", fr: "Batterie {p}\u{00A0}%{}", tr: "Pil %{p}{}", ko: "배터리 {p}%{}", tw: "電量 {p}%{}", uk: "Батарея {p}%{}", es: "Batería {p}%{}", it: "Batteria {p}%{}", if ac { t!(" · от сети", " · plugged in", ar: " · موصول بالشاحن", ja: " · 電源接続", pt: " · na tomada", zh: " · 已接通电源", de: " · Netzbetrieb", fr: " · sur secteur", tr: " · fişe takılı", ko: " · 전원 연결됨", tw: " · 已接上電源", uk: " · від мережі", es: " · con corriente", it: " · collegato alla corrente") } else { "" }),
            _ => String::new(),
        },
        t if t > TAPP && t < TAPP + 100 => bar_idx().get((t - TAPP - 1) as usize).and_then(|&i| TAPPS.with_borrow(|t| t.get(i).map(|i| i.tip.clone()))).unwrap_or_default(),
        i if i >= 1 => {
            let (wins, pin) = BTNS.with_borrow(|b| b.get(i as usize).map(|b| (b.wins.clone(), b.pin))).unwrap_or_default();
            match wins.first() {
                Some(&w) if wins.len() > 1 => format!("{}  (+{})", win_title(w), wins.len() - 1),
                Some(&w) => win_title(w),
                None => PINS.with_borrow(|pins| pin.and_then(|i| pins.get(i)).map(|p| {
                    if p.file_manager { file_manager::NAME.into() } else {
                        std::path::Path::new(&wstr_of(&p.lnk)).file_stem().unwrap_or_default().to_string_lossy().into()
                    }
                }).unwrap_or_default()),
            }
        }
        _ => String::new(),
    }
}

pub(super) fn vol_tip() -> String {
    match VOL.get() {
        (v, false) if v >= 0 => tf!("Громкость {v}%", "Volume {v}%", ar: "مستوى الصوت {v}%", ja: "音量 {v}%", pt: "Volume {v}%", de: "Lautstärke {v} %", fr: "Volume {v}\u{00A0}%", tr: "Ses %{v}", ko: "볼륨 {v}%", tw: "音量 {v}%", zh: "音量 {v}%", es: "Volumen {v}%", uk: "Гучність {v}%", it: "Volume {v}%"),
        (_, true) => t!("Без звука", "Muted", ar: "مكتوم", ja: "ミュート", pt: "Sem som", de: "Stumm", fr: "Muet", tr: "Sessiz", ko: "음소거", tw: "已靜音", zh: "已静音", es: "Silenciado", uk: "Без звуку", it: "Audio disattivato").into(),
        _ => t!("Громкость", "Volume", ar: "مستوى الصوت", ja: "音量", pt: "Volume", de: "Lautstärke", fr: "Volume", tr: "Ses", ko: "볼륨", tw: "音量", zh: "音量", es: "Volumen", uk: "Гучність", it: "Volume").into(),
    }
}

/// Where a readout's top goes while the dock is down: right above the notch, or above the screen's bottom edge when
/// there is no notch either. None while the dock is up: the readout stands over its own symbol.
pub(crate) fn tip_resting_y(dock_up: bool, notch_top: Option<i32>, screen_h: i32, h: i32, gap: i32) -> Option<i32> {
    (!dock_up).then(|| notch_top.unwrap_or(screen_h) - h - gap)
}

/// Whether a popup on `TIPWND` is suppressed by fullscreen state: hover tips and notices stay away over any
/// fullscreen window, while explicit volume/brightness OSDs stay away only over exclusive D3D fullscreen or
/// presentation mode (#723, #3008).
pub(super) fn should_suppress_tip(is_osd: bool, any_fullscreen: bool, exclusive_fullscreen: bool) -> bool {
    if is_osd { exclusive_fullscreen } else { any_fullscreen || exclusive_fullscreen }
}

/// Whether a volume/brightness OSD pill is blocked (exclusive fullscreen/presentation or Dynamic Island HUD active).
pub(super) fn osd_blocked(exclusive_fullscreen: bool, island_alerting: bool) -> bool {
    should_suppress_tip(true, false, exclusive_fullscreen) || island_alerting
}

/// Whether entering fullscreen should dismiss the currently shown `TIPWND` popup.
pub(super) fn should_hide_tip_on_fullscreen(is_osd: bool, exclusive_fullscreen: bool) -> bool {
    !is_osd || exclusive_fullscreen
}

/// Fullscreen / presentation states where raising a desktop-band TOPMOST tooltip would disturb a fullscreen app (#723).
pub(super) unsafe fn tip_suppressed() -> bool {
    let any_fs = FULLSCREEN.load(Relaxed) || {
        let bar = BAR.load(Relaxed) as HWND;
        (!bar.is_null() && fullscreen_now(bar)) || quns_fullscreen()
    };
    should_suppress_tip(false, any_fs, false)
}

/// Exclusive Direct3D fullscreen or presentation mode where even an explicit volume/brightness OSD must stay away (#723, #3008).
pub(crate) unsafe fn osd_suppressed() -> bool {
    should_suppress_tip(true, false, exclusive_fullscreen() || quns_exclusive_fullscreen())
}

pub(crate) fn tip_is_osd() -> bool {
    TIP_OSD.get().is_some()
}

/// Dismisses hover tips when a fullscreen app activates while keeping an active OSD pill over borderless fullscreen (#3008).
pub(crate) unsafe fn hide_tip_for_fullscreen(bar: HWND) {
    let is_osd = tip_is_osd();
    if should_hide_tip_on_fullscreen(is_osd, is_osd && osd_suppressed()) {
        hide_tip(bar);
    }
}

/// Shows `s` in a small rounded popup above the bar, centered on screen x `cx`. `buttons`: the screenshot
/// notice's bar instead — the picture, its time and size, and Copy / Edit / folder / ×. Returns false when
/// suppressed or empty.
pub(super) unsafe fn show_tip(s: String, cx: i32, buttons: bool) -> bool {
    show_tip_at(s, cx, buttons, None)
}

pub(super) unsafe fn show_tip_at(s: String, cx: i32, buttons: bool, anchor: Option<tray::hover::Anchor>) -> bool {
    let osd = anchor.is_none() && VOL_OSD_PENDING.load(Relaxed) && s == vol_tip() && !buttons;
    if osd {
        VOL_OSD_PENDING.store(false, Relaxed);
    }
    let tw = TIPWND.get();
    let suppressed = if anchor.is_some() { shot::notice_on() } else if osd { osd_suppressed() } else { tip_suppressed() };
    if tw.is_null() || suppressed {
        return false;
    }
    if buttons {
        return show_notice_bar(tw, cx);
    }
    if s.is_empty() {
        return false;
    }
    if osd {
        if crate::island::alerting() {
            return false; // Dynamic Island HUD already shows volume changes
        }
        show_osd_pill(tw, OsdKind::Volume);
        return true;
    }
    liquid::forget(tw);
    TIP_OSD.set(None);
    set_tip_transparent(tw, false);
    shot::forget_notice(); // whatever is said now takes a screenshot's notice's place
    thumb_drop();
    let (dc, f) = (GetDC(tw), tip_font());
    let of = SelectObject(dc, f);
    let (tw_px, th_px) = winrust_common::dwrite::measure_text(dc, &s, sc(280), DT_NOPREFIX | DT_WORDBREAK);
    SelectObject(dc, of);
    DeleteObject(f);
    ReleaseDC(tw, dc);
    let (w, h) = (tw_px + sc(16), th_px + sc(10));
    TIP.set(s);
    TIP_BTNS.set(Vec::new());
    if let Some(anchor) = anchor {
        let pt = anchor.center();
        let mut mi: MONITORINFO = zeroed();
        mi.cbSize = size_of::<MONITORINFO>() as _;
        GetMonitorInfoW(MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST), &mut mi);
        let (x, y) = anchor.position(mi.rcMonitor, w, h);
        SetWindowRgn(tw, CreateRoundRectRgn(0, 0, w + 1, h + 1, rr(8), rr(8)), 1);
        SetWindowPos(tw, HWND_TOPMOST, x, y, w, h, SWP_NOACTIVATE | SWP_SHOWWINDOW);
    } else { place_tip(tw, w, h, cx, 8); }
    InvalidateRect(tw, null(), 1);
    true
}

/// The notice's bar laid out and set in place over the bar, one horizontal line for what it shows now.
unsafe fn show_notice_bar(tw: HWND, cx: i32) -> bool {
    if !shot::notice_on() {
        return false;
    }
    if TIP_OSD.replace(None).is_some() {
        liquid::forget(tw); // an OSD pill was up: the notice would be drawn as one, and clicks would go through it
    }
    set_tip_transparent(tw, false);
    let (dc, f) = (GetDC(tw), tip_font());
    let of = SelectObject(dc, f);
    let geo = notice_geo(dc);
    SelectObject(dc, of);
    DeleteObject(f);
    ReleaseDC(tw, dc);
    TIP.set(String::new());
    TIP_BTNS.set(geo.btns);
    place_tip(tw, geo.w, geo.h, cx, 14);
    InvalidateRect(tw, null(), 1);
    true
}

/// A rounded popup `w`×`h` in place above the bar, centered on screen x `cx` (`rad`: the corner's diameter).
unsafe fn place_tip(tw: HWND, w: i32, h: i32, cx: i32, rad: i32) {
    if mac() {
        SetWindowRgn(tw, null_mut(), 1);
    } else {
        SetWindowRgn(tw, CreateRoundRectRgn(0, 0, w + 1, h + 1, rr(rad), rr(rad)), 1);
    }
    mac_glass(tw);
    let (ml, mw, mt, mh) = (crate::barmon::left(), crate::barmon::width(), crate::barmon::top(), crate::barmon::height());
    if vert() {
        let y = (cx - h / 2).min(mt + mh - h - sc(4)).max(mt + sc(4));
        SetWindowPos(tw, HWND_TOPMOST, side_x(w), y, w, h, SWP_NOACTIVATE | SWP_SHOWWINDOW);
        return;
    }
    // The dock is down (over an app that fills the screen, or a film): a readout over where its symbol would be hangs
    // in mid-air. It keeps to what is on screen then: the notch, or the screen's edge.
    let bar = BAR.load(Relaxed) as HWND;
    let up = !mac_dock() || (IsWindowVisible(bar) != 0 && BAR_P.get() > 0.0);
    if let Some(y) = tip_resting_y(up, shelf::top(), mt + mh, h, sc(6)) {
        SetWindowPos(tw, HWND_TOPMOST, ml + (mw - w) / 2, y, w, h, SWP_NOACTIVATE | SWP_SHOWWINDOW);
        return;
    }
    let x = (cx - w / 2).min(ml + mw - w - sc(4)).max(ml + sc(4));
    SetWindowPos(tw, HWND_TOPMOST, x, if at_top() { mt + bar_h() - bar_off() + sc(6) } else { bar_top() + bar_off() - h - sc(6) }, w, h, SWP_NOACTIVATE | SWP_SHOWWINDOW);
}

/// The pointer is still about where the switcher found it: a hand resting on the mouse while typing Alt+Tab nudges it a
/// few px, and that must not take the pick away from the keyboard (#389). Only a real move hands it to the pointer.
pub(super) fn nudged(at: (i32, i32), now: (i32, i32), slack: i32) -> bool {
    (at.0 - now.0).abs() <= slack && (at.1 - now.1).abs() <= slack
}

pub(super) unsafe fn cursor() -> (i32, i32) {
    let mut p: POINT = zeroed();
    GetCursorPos(&mut p);
    (p.x, p.y)
}

/// A clip smaller than the whole virtual desktop: a game (or another app) has confined the pointer.
pub(super) unsafe fn clipped(c: &RECT) -> bool {
    c.left > GetSystemMetrics(SM_XVIRTUALSCREEN)
        || c.top > GetSystemMetrics(SM_YVIRTUALSCREEN)
        || c.right < GetSystemMetrics(SM_XVIRTUALSCREEN) + GetSystemMetrics(SM_CXVIRTUALSCREEN)
        || c.bottom < GetSystemMetrics(SM_YVIRTUALSCREEN) + GetSystemMetrics(SM_CYVIRTUALSCREEN)
}

pub(super) unsafe fn hide_tip(bar: HWND) {
    KillTimer(bar, 2);
    if shot::notice_on() {
        return; // a screenshot's notice stays its time: the pointer may cross the dock on its way to it
    }
    KillTimer(bar, 6);
    TIP_OSD.set(None);
    TIP_BTNS.set(Vec::new());
    thumb_drop();
    let tw = TIPWND.get();
    if !tw.is_null() {
        set_tip_transparent(tw, false);
        if IsWindowVisible(tw) != 0 {
            liquid::forget(tw);
            ShowWindow(tw, SW_HIDE);
        }
    }
}

#[cfg(test)]
mod vol_osd_tests {
    use super::{
        OSD_SWP_FLAGS, SWP_NOACTIVATE, SWP_NOOWNERZORDER, SWP_NOZORDER, SWP_SHOWWINDOW, TIP_EX_STYLE,
        WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, osd_blocked,
        quns_is_exclusive_fullscreen, quns_is_fullscreen, should_hide_tip_on_fullscreen, should_suppress_tip,
        tip_ex_style_for_osd, vol_osd_fill_width, vol_osd_glyph, vol_osd_pos,
    };

    #[test]
    fn speaker_glyph_matches_level_and_mute() {
        assert_eq!(vol_osd_glyph(50, true), "\u{E74F}");
        assert_eq!(vol_osd_glyph(0, false), "\u{E74F}");
        assert_eq!(vol_osd_glyph(1, false), "\u{E993}");
        assert_eq!(vol_osd_glyph(33, false), "\u{E993}");
        assert_eq!(vol_osd_glyph(34, false), "\u{E994}");
        assert_eq!(vol_osd_glyph(66, false), "\u{E994}");
        assert_eq!(vol_osd_glyph(67, false), "\u{E995}");
        assert_eq!(vol_osd_glyph(100, false), "\u{E995}");
    }

    #[test]
    fn fill_width_clamps_and_handles_mute() {
        assert_eq!(vol_osd_fill_width(130, 4, 50, true), 0);
        assert_eq!(vol_osd_fill_width(130, 4, 0, false), 0);
        assert_eq!(vol_osd_fill_width(130, 4, 1, false), 4);
        assert_eq!(vol_osd_fill_width(130, 4, 50, false), 65);
        assert_eq!(vol_osd_fill_width(130, 4, 100, false), 130);
        assert_eq!(vol_osd_fill_width(130, 4, 140, false), 130);
        assert_eq!(vol_osd_fill_width(130, 4, -5, false), 0);
        assert_eq!(vol_osd_fill_width(0, 4, 50, false), 0);
    }

    #[test]
    fn osd_pos_centers_above_bottom_bar_or_screen_edge() {
        assert_eq!(vol_osd_pos(1920, 1080, 204, 52, true, true, 1032, 12, 48), (858, 968));
        assert_eq!(vol_osd_pos(1920, 1080, 204, 52, false, true, 0, 12, 48), (858, 980));
        assert_eq!(vol_osd_pos(1920, 1080, 204, 52, true, false, 1080, 12, 48), (858, 980));
        assert_eq!(vol_osd_pos(160, 100, 204, 52, false, false, 0, 12, 48), (0, 0));
    }

    #[test]
    fn osd_shows_over_borderless_fullscreen_but_stays_away_from_exclusive_and_presentation() {
        // Desktop (QUNS_ACCEPTS_NOTIFICATIONS = 5): both hover tips and OSD allowed
        assert!(!should_suppress_tip(false, quns_is_fullscreen(5), quns_is_exclusive_fullscreen(5)));
        assert!(!should_suppress_tip(true, quns_is_fullscreen(5), quns_is_exclusive_fullscreen(5)));

        // Borderless windowed game (FULLSCREEN/QUNS_BUSY = 2): hover tips suppressed, OSD allowed (#3008)
        assert!(should_suppress_tip(false, true, false));
        assert!(!should_suppress_tip(true, true, false));
        assert!(should_suppress_tip(false, quns_is_fullscreen(2), quns_is_exclusive_fullscreen(2)));
        assert!(!should_suppress_tip(true, quns_is_fullscreen(2), quns_is_exclusive_fullscreen(2)));

        // Exclusive Direct3D fullscreen (3) and presentation mode (4): both suppressed (#723)
        for quns in [3, 4] {
            assert!(should_suppress_tip(false, quns_is_fullscreen(quns), quns_is_exclusive_fullscreen(quns)));
            assert!(should_suppress_tip(true, quns_is_fullscreen(quns), quns_is_exclusive_fullscreen(quns)));
        }
        assert!(should_suppress_tip(false, false, true));
        assert!(should_suppress_tip(true, false, true));
    }

    #[test]
    fn osd_blocked_by_exclusive_fullscreen_or_island_alert() {
        assert!(!osd_blocked(false, false));
        assert!(osd_blocked(true, false));
        assert!(osd_blocked(false, true));
        assert!(osd_blocked(true, true));
    }

    #[test]
    fn fullscreen_transition_hides_hover_tips_and_exclusive_osds_only() {
        assert!(should_hide_tip_on_fullscreen(false, false));
        assert!(should_hide_tip_on_fullscreen(false, true));
        assert!(!should_hide_tip_on_fullscreen(true, false)); // borderless game keeps active OSD pill
        assert!(should_hide_tip_on_fullscreen(true, true));   // exclusive D3D game hides active OSD pill
    }

    #[test]
    fn tip_window_style_and_swp_flags_raise_osd_without_activating() {
        assert_eq!(TIP_EX_STYLE & WS_EX_TOPMOST, WS_EX_TOPMOST);
        assert_eq!(TIP_EX_STYLE & WS_EX_NOACTIVATE, WS_EX_NOACTIVATE);
        assert_eq!(TIP_EX_STYLE & WS_EX_TOOLWINDOW, WS_EX_TOOLWINDOW);
        assert_eq!(TIP_EX_STYLE & WS_EX_TRANSPARENT, 0);

        let osd_ex = tip_ex_style_for_osd(TIP_EX_STYLE, true);
        assert_eq!(osd_ex, TIP_EX_STYLE | WS_EX_TRANSPARENT);
        assert_eq!(tip_ex_style_for_osd(osd_ex, false), TIP_EX_STYLE);

        assert_eq!(OSD_SWP_FLAGS & SWP_NOACTIVATE, SWP_NOACTIVATE);
        assert_eq!(OSD_SWP_FLAGS & SWP_SHOWWINDOW, SWP_SHOWWINDOW);
        assert_eq!(OSD_SWP_FLAGS & SWP_NOOWNERZORDER, SWP_NOOWNERZORDER);
        assert_eq!(OSD_SWP_FLAGS & SWP_NOZORDER, 0); // must actually raise to HWND_TOPMOST
    }
}
