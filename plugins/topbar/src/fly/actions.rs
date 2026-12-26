//! topbar flyouts: slider, launch, quick settings, and action dispatch.

use super::*;

pub(super) unsafe fn slide(a: Act, x: i32, rect: RECT) -> bool {
    let (left, len) = (rect.left + sc(8), rect.right - rect.left - sc(16 + SL_PCT_W));
    if a == Act::VolSlide {
        let (_, write) = crate::slider::volume_at(VOL.get().0, x, left, len);
        if let Some(v) = write {
            set_volume(v);
            return true;
        }
        false
    } else {
        // the screen follows the drag, not only the release: write each level the pointer passes (#558)
        let (v, write) = crate::slider::brightness_at(BRIGHT.get(), x, left, len);
        BRIGHT.set(v);
        if let Some(v) = write {
            set_brightness(v);
            return true;
        }
        false
    }
}

// Keep plain and elevated Enter on the same result, including the initial favourites view.
pub(super) fn enter_target(hw: HWND) -> Act {
    // Plain and elevated Enter share the same live hover / keyboard / default target.
    let (pointer_inside, act) = unsafe { pointer_target(hw) };
    let first_favorite = if QUERY.with_borrow(|q| q.is_empty()) && fav_on() {
        favorites().first().copied()
    } else {
        None
    };
    let hover = act.and_then(|act| match act {
        Act::App(i) => Some(EnterHover::App(i)),
        Act::Fav(i) => Some(EnterHover::Favorite(i)),
        _ => None,
    });
    match enter_choice(pointer_inside, hover, CHOSEN.get(), SEL.get(), first_favorite) {
        EnterTarget::Row(i) => Act::App(i),
        EnterTarget::Favorite(i) => Act::Fav(i),
    }
}

/// Resolve the live pointer against Start, not the last WM_MOUSEMOVE (the window may not have received one).
pub(super) unsafe fn pointer_target(hw: HWND) -> (bool, Option<Act>) {
    let mut pt: POINT = zeroed();
    if GetCursorPos(&mut pt) == 0 || WindowFromPoint(pt) != hw {
        return (false, None);
    }
    if ScreenToClient(hw, &mut pt) == 0 {
        return (false, None);
    }
    (true, act_at(Kind::Start, pt.x, pt.y).map(|(_, act)| act))
}

/// Starts the i-th app of the filtered Start list and counts the launch (search ranks by it). false = no such row.
pub(super) unsafe fn launch(i: usize) -> bool {
    let Some(app) = filtered().get(i).and_then(|&ai| lock_apps().get(ai).cloned()) else { return false };
    if let Some(g) = app.path_str.strip_prefix(GROUP) {
        let mut open = lock_open_group();
        *open = if *open == g { String::new() } else { g.to_string() };
        drop(open);
        OPEN_GROUP_GEN.set(OPEN_GROUP_GEN.get().wrapping_add(1));
        if !crate::start_mac() {
            clamp_start_scroll(size(Kind::Start).0);
        }
        InvalidateRect(FH.get(), null(), 0);
        return false; // the panel stays
    }
    note_windows_recent_launch(&app);
    if app.is_store {
        bump_name(&app.name); // open() counts only .lnk files
    }
    open(&app.path);
    true
}

pub(super) unsafe fn run_act(a: Act, rect: RECT, x: i32) {

    match a {
        Act::VolSlide | Act::BrightSlide => {
            if a == Act::BrightSlide {
                BRIGHT_READ.with_borrow_mut(ReadSlot::invalidate);
            } else {
                read_volume();
            }
            DRAG.set(if a == Act::VolSlide { 1 } else { 2 });
            SetCapture(FH.get());
            slide(a, x, rect);
        }
        Act::WifiMore => toggle_on(Kind::Wifi, second_bar()),
        Act::BtMore => toggle_on(Kind::Bt, second_bar()),
        Act::BtSwitch => match BT_ON.get().or_else(crate::quick::bluetooth) {
            Some(on) => {
                let next = !on;
                BT_ON.set(Some(next));
                NOTE.set(String::new());
                if next {
                    BT_READY.set(false);
                } else {
                    BT_DEVS.set(Vec::new());
                    BT_BUSY.set(None);
                }
                crate::quick::set(false, next);
                resize_state_panel(FH.get(), Kind::Bt);
                InvalidateRect(FH.get(), null(), 0);
            }
            None => {
                crate::quick::refresh();
                open(&wide("ms-settings:bluetooth"));
                close();
            }
        },
        Act::BtScan => {
            BT_SCAN_SPIN.set(now_ms());
            bt_devices_changed();
            InvalidateRect(FH.get(), null(), 0);
        }
        Act::BtDev(i) => {
            let dev = BT_DEVS.with_borrow(|d| d.get(i).cloned());
            if let Some(d) = dev.filter(|d| !d.connected) && BT_BUSY.with_borrow(|b| b.as_ref().is_none_or(|(id, _, _)| *id != d.id)) {
                bt_toggle_conn(d, true);
                InvalidateRect(FH.get(), null(), 0);
            }
        }
        Act::BtOff(i) => {
            let dev = BT_DEVS.with_borrow(|d| d.get(i).cloned());
            if let Some(d) = dev.filter(|d| d.connected) && BT_BUSY.with_borrow(|b| b.as_ref().is_none_or(|(id, _, _)| *id != d.id)) {
                bt_toggle_conn(d, false);
                InvalidateRect(FH.get(), null(), 0);
            }
        }
        Act::WifiScan => {
            SCAN_SPIN.set(now_ms());
            SCAN_NETWORKS.set(true);
            NET_READ.with_borrow_mut(ReadSlot::request);
            deliver_reads(FH.get(), Kind::Wifi); // the 1 s timer then shows what the scan finds
            InvalidateRect(FH.get(), null(), 0);
        }
        Act::WifiSwitch => wifi_radio(!wifi_on()),
        Act::Tile(i) => match i {
            0 => wifi_radio(!wifi_on()),
            5 => {
                close();
                keys(&[VK_LWIN, VK_CONTROL, b'L' as u16]); // live captions
            }
            1 => match crate::quick::bluetooth() {
                Some(on) => crate::quick::set(false, !on),
                None => {
                    // no answer from the radio list (still reading, or Windows hides it from us): do not sit silent, show Windows' page
                    crate::quick::refresh();
                    NOTE.set(t!("Нет данных о Bluetooth, открываю параметры", "No Bluetooth state, opening Settings", ar: "لا توجد حالة Bluetooth، جارٍ فتح الإعدادات", ja: "Bluetooth の状態を取得できません。設定を開きます", pt: "Sem estado do Bluetooth, abrindo as Configurações", zh: "无法获取蓝牙状态，正在打开设置", es: "Sin estado de Bluetooth; abriendo Configuración", de: "Kein Bluetooth-Status, Einstellungen werden geöffnet", fr: "État Bluetooth indisponible, ouverture des Paramètres", tr: "Bluetooth durumu alınamadı, Ayarlar açılıyor", tw: "無法取得藍牙狀態，正在開啟設定", uk: "Немає даних про Bluetooth, відкриваю параметри", it: "Stato del Bluetooth non disponibile, apro Impostazioni").into());
                    open(&wide("ms-settings:bluetooth"));
                    close();
                }
            },
            2 => {
                NET_READ.with_borrow_mut(ReadSlot::invalidate);
                crate::quick::set(true, !crate::quick::airplane().unwrap_or(false));
            }
            3 => {
                let (nar, mag) = (crate::quick::running("Narrator.exe"), crate::quick::running("Magnify.exe"));
                let (sticky, filter) = (crate::quick::sticky_keys(), crate::quick::filter_keys());
                let items = vec![
                    MItem::new(t!("Экранный диктор", "Narrator", ar: "الراوي", ja: "ナレーター", pt: "Narrador", zh: "讲述人", es: "Narrador", de: "Sprachausgabe", fr: "Narrateur", tr: "Ekran Okuyucusu", tw: "朗讀程式", uk: "Екранний диктор", it: "Assistente vocale")).hint("Win+Ctrl+Enter").on(nar),
                    MItem::new(t!("Экранная лупа", "Magnifier", ar: "المكبّر", ja: "拡大鏡", pt: "Lupa", zh: "放大镜", es: "Lupa", de: "Bildschirmlupe", fr: "Loupe", tr: "Büyüteç", tw: "放大鏡", uk: "Екранна лупа", it: "Lente di ingrandimento")).hint("Win +/Esc").on(mag),
                    MItem::new(t!("Залипание клавиш", "Sticky keys", ar: "المفاتيح الثابتة", ja: "固定キー機能", pt: "Teclas de Aderência", zh: "粘滞键", es: "Teclas especiales", de: "Einrastfunktion", fr: "Touches rémanentes", tr: "Yapışkan Tuşlar", tw: "相黏鍵", uk: "Залипання клавіш", it: "Tasti permanenti")).on(sticky).sep(),
                    MItem::new(t!("Фильтрация ввода", "Filter keys", ar: "مفاتيح التصفية", ja: "フィルター キー機能", pt: "Teclas de Filtro", zh: "筛选键", es: "Teclas filtro", de: "Anschlagverzögerung", fr: "Touches filtres", tr: "Filtre Tuşları", tw: "篩選鍵", uk: "Фільтрація вводу", it: "Filtro tasti")).on(filter),
                ];
                tile_menu(None, items, move |i| match i {
                    0 => keys(&[VK_LWIN, VK_CONTROL, VK_RETURN]),
                    1 => keys(if mag { &[VK_LWIN, VK_ESCAPE] } else { &[VK_LWIN, VK_OEM_PLUS] }),
                    2 => crate::quick::set_keys(false, !sticky),
                    _ => crate::quick::set_keys(true, !filter),
                });
            }
            4 => {
                crate::quick::set_energy_saver(!crate::quick::energy_saver());
                quick_changed();
            }
            6 => match crate::quick::hotspot() {
                Some(on) => crate::quick::set_hotspot(!on),
                None => {
                    NOTE.set(t!("Нет подключения к интернету для раздачи, открываю параметры", "No internet connection to share, opening Settings", ar: "لا يوجد اتصال بالإنترنت للمشاركة، جارٍ فتح الإعدادات", ja: "共有できるインターネット接続がありません。設定を開きます", pt: "Sem conexão com a internet para compartilhar, abrindo as Configurações", zh: "没有可共享的互联网连接，正在打开设置", es: "No hay conexión a internet para compartir, abriendo Configuración", de: "Keine Internetverbindung zum Teilen, Einstellungen werden geöffnet", fr: "Aucune connexion Internet à partager, ouverture des Paramètres", tr: "Paylaşılacak internet bağlantısı yok, Ayarlar açılıyor", tw: "沒有可分享的網際網路連線，正在開啟設定", uk: "Немає підключення до інтернету для роздачі, відкриваю параметри", it: "Nessuna connessione a Internet da condividere, apro Impostazioni").into());
                    open(&wide("ms-settings:network-mobilehotspot"));
                    close();
                }
            },
            7 => {
                let on = !crate::quick::night_light().unwrap_or(false);
                if crate::quick::night_strengths() {
                    // WinRust Settings takes a moment to switch its own filter: not on the panel's thread
                    crate::shared::spawn(move || {
                        crate::quick::set_night_light(on);
                        radios_changed();
                    });
                } else if !crate::quick::set_night_light(on) {
                    open(&wide("ms-settings:nightlight")); // no state of its own yet (never set up) or an unknown layout
                    close();
                } else {
                    quick_changed();
                }
            }
                8 => project(),
            9 => {
                if !crate::quick::toggle_vpn() {
                    NOTE.set(t!("VPN не настроен, открываю параметры", "No VPN set up, opening Settings", ar: "لم تُعدّ VPN، جارٍ فتح الإعدادات", ja: "VPN が設定されていません。設定を開きます", pt: "Nenhuma VPN configurada, abrindo Configurações", zh: "未设置 VPN，正在打开设置", es: "No hay ninguna VPN configurada, abriendo Configuración", de: "Kein VPN eingerichtet, Einstellungen werden geöffnet", fr: "Aucun VPN configuré, ouverture des Paramètres", tr: "VPN ayarlanmamış, Ayarlar açılıyor", tw: "未設定 VPN，正在開啟設定", uk: "VPN не налаштовано, відкриваю параметри", it: "Nessuna VPN configurata, apro Impostazioni").into());
                    open(&wide("ms-settings:network-vpn"));
                    close();
                }
            }
                10 => {
                    if crate::quick::toggle_windows_theme() {
                        quick_changed();
                    } else {
                        open(&wide("ms-settings:colors"));
                        close();
                    }
                }
            11 => crate::quiet::toggle(),
            _ => {}
        },
        Act::NightMenu => {
            let now = if crate::quick::night_light() == Some(true) { crate::quick::night_kelvin() } else { 0 };
            let mut items = vec![MItem::new(t!("Выкл.", "Off", ar: "إيقاف", ja: "オフ", pt: "Desligado", zh: "关", es: "Desactivado", de: "Aus", fr: "Désactivé", tr: "Kapalı", tw: "關閉", uk: "Вимк.", it: "Disattivato")).on(now == 0)];
            items.extend(crate::quick::NIGHT_STEPS.iter().map(|&k| MItem::new(night_step_label(k)).on(now == k)));
            items[1].sep = true;
            // WinRust Settings takes a moment to switch it: not on the panel's thread
            tile_menu(None, items, |i| {
                let k = i.checked_sub(1).and_then(|i| crate::quick::NIGHT_STEPS.get(i).copied()).unwrap_or(0);
                crate::shared::spawn(move || _ = crate::quick::set_night_kelvin(k));
            });
        }
        Act::VpnQuit => crate::quick::quit_vpn(),
        Act::VpnApp => {
            match crate::quick::vpn_app() {
                Some(p) => {
                    open(&wide(&p.to_string_lossy()));
                    focus_when_shown("Mullvad VPN");
                }
                None => open(&wide("ms-settings:network-vpn")),
            }
            close();
        }
        Act::Media(j) => {
            if crate::quick::MEDIA.lock().unwrap().is_some() {
                crate::quick::media(j);
            }
        }
        Act::Mute => toggle_mute(),
        Act::Mixer => {
            close();
            open_mixer();
        }
        Act::Outputs => output_menu(true),
        Act::Menu(i) => pick_menu(i as usize),
        Act::MenuClose(i) => {
            close();
            MHEAD_ACT.take();
            if let Some(shut) = MCLOSE.take() {
                shut(i as usize);
            }
        }
        Act::MenuHead => {
            close_now(); // drop the menu at once so its fade does not sit over what the header opens (#713)
            MCLOSE.take();
            if let Some(act) = MHEAD_ACT.take() {
                act();
            }
        }
        Act::Tool(key) => {
            close_now();
            crate::click(key, true, false);
        }
        Act::Settings(u) => {
            open(&wide(u));
            close();
        }
        Act::Keyboard => touch_keyboard(), // the panel stays open: the keys go to its search field
        Act::Link(i) => {
            link_go(i as usize);
            close();
        }
        Act::Store => {
            if open_store() {
                close();
            } else {
                note(t!("Магазин модов работает вместе с поиском rust-search: установите его в WinRust", "The mod store comes with rust-search: install it from WinRust", ar: "يأتي متجر الإضافات مع rust-search: ثبّته من WinRust", ja: "MOD ストアは rust-search と一緒に動作します: WinRust でインストールしてください", pt: "A loja de mods vem com o rust-search: instale-o pela WinRust", zh: "模组商店需要 rust-search：请在 WinRust 中安装", es: "La tienda de mods viene con rust-search: instálalo desde WinRust", de: "Der Mod-Store gehört zu rust-search: Installieren Sie es über WinRust", fr: "La boutique de mods est fournie avec rust-search : installez-le depuis WinRust", tr: "Mod mağazası rust-search ile gelir; WinRust üzerinden yükle", tw: "模組商店隨附於 rust-search：請從 WinRust 安裝", uk: "Магазин модів працює разом із пошуком rust-search: встановіть його у WinRust", it: "Lo store delle mod fa parte di rust-search: installalo da WinRust"));
            }
        }
        other => actions_panel::run_panel_act(other, rect, x),
    }
}
