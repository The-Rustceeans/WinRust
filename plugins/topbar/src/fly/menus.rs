//! topbar flyouts: context menus and the output device list.
//! (split out of fly.rs; shares its items through `super::*`).

use super::*;

/// The right-click menu's items for a network: (label, what it does: 0 connect, 1 disconnect, 2 forget, 3 known networks,
/// `CTX_WAY` + k connect with adapter k of its `ways`, when there is a choice).
pub(super) fn ctx_items(ssid: &str, g: &windows_sys::core::GUID) -> Vec<(String, u8)> {
    NETS.with_borrow(|n| {
        let Some(n) = row_of(n, ssid, g).map(|i| &n[i]) else { return vec![] };
        let off = t!("Отключиться", "Disconnect", ar: "قطع الاتصال", ja: "切断", pt: "Desconectar", zh: "断开连接", es: "Desconectar", de: "Trennen", fr: "Déconnecter", tr: "Bağlantıyı kes", tw: "中斷連線", uk: "Відключитися", it: "Disconnetti");
        let on = t!("Подключиться", "Connect", ar: "اتصال", ja: "接続", pt: "Conectar", zh: "连接", es: "Conectar", de: "Verbinden", fr: "Connecter", tr: "Bağlan", tw: "連線", uk: "Підключитися", it: "Connetti");
        let mut v = if n.connected { vec![(off.to_string(), 1)] } else if n.ways.len() > 1 { vec![] } else { vec![(on.to_string(), 0)] };
        if n.connected || n.ways.len() > 1 {
            v.extend(n.ways.iter().enumerate().map(|(k, w)| (format!("{on}: {}", w.name), CTX_WAY + k as u8)));
        }
        if n.profile.is_some() {
            v.push((t!("Забыть сеть", "Forget network", ar: "نسيان الشبكة", ja: "ネットワークを削除", pt: "Esquecer rede", zh: "忘记网络", es: "Olvidar red", de: "Netzwerk entfernen", fr: "Oublier le réseau", tr: "Ağı unut", tw: "忘記網路", uk: "Забути мережу", it: "Dimentica rete").into(), 2));
        }
        v.push((t!("Известные сети…", "Known networks…", ar: "الشبكات المعروفة…", ja: "既知のネットワーク…", pt: "Redes conhecidas…", zh: "已知网络…", es: "Redes conocidas…", de: "Bekannte Netzwerke …", fr: "Réseaux connus…", tr: "Bilinen ağlar…", tw: "已知網路…", uk: "Відомі мережі…", it: "Reti note…").into(), 3));
        v
    })
}

pub(super) fn ctx_rects() -> Vec<(RECT, Act)> {
    CTX.with_borrow(|c| match c {
        Some((ssid, g, x, y, _)) => {
            let items = ctx_items(ssid, g);
            (0..items.len() as i32).map(|j| (RECT { left: x + sc(6), top: y + sc(6 + CTX_ROW * j), right: x + sc(ctx_w(&items) - 6), bottom: y + sc(6 + CTX_ROW * (j + 1)) }, Act::Ctx(j as u8))).collect()
        }
        None => vec![],
    })
}

pub(super) fn r(l: i32, t: i32, rr: i32, b: i32) -> RECT {
    RECT { left: sc(l), top: sc(t), right: sc(rr), bottom: sc(b) }
}

/// The tile's corner button: Wi-Fi's network list, the settings pages of Bluetooth and the hotspot, the night light's
/// strengths (WinRust Settings' own filter only: Windows' night light has one).
pub(super) fn more(tile: u8) -> Option<Act> {
    match tile {
        0 => Some(Act::WifiMore),
        1 => Some(Act::BtMore),
        6 => Some(Act::Settings("ms-settings:network-mobilehotspot")),
        7 if crate::quick::night_strengths() => Some(Act::NightMenu),
        9 => Some(Act::VpnApp),
        _ => None,
    }
}

/// Start's supported power buttons on this machine (system capabilities only), see `start_power`.
pub(crate) fn base_power_order() -> &'static [u8] {
    static ORDER: std::sync::OnceLock<Vec<u8>> = std::sync::OnceLock::new();
    ORDER.get_or_init(|| crate::start_power(winrust_common::power::can_hibernate(), crate::has_other_accounts()))
}

/// Start's visible power buttons, filtered live by `Opt::HideStartPower`.
pub(super) fn power_order() -> Vec<u8> {
    crate::visible_start_power(base_power_order(), crate::opt(Opt::HideStartPower))
}

/// A power button's icon and what it is called.
pub(crate) fn power_face(p: u8) -> (&'static str, &'static str) {
    match p {
        0 => ("\u{E72E}", t!("Заблокировать", "Lock", ar: "قفل", ja: "ロック", pt: "Bloquear", zh: "锁定", es: "Bloquear", tw: "鎖定", uk: "Заблокувати", fr: "Verrouiller", de: "Sperren", tr: "Kilitle", it: "Blocca")),
        1 => ("\u{E708}", t!("Сон", "Sleep", ar: "السكون", ja: "スリープ", pt: "Suspender", zh: "睡眠", es: "Suspender", tw: "睡眠", uk: "Сон", fr: "Mettre en veille", de: "Energie sparen", tr: "Uyku", it: "Sospendi")),
        2 => ("\u{E777}", t!("Перезагрузка", "Restart", ar: "إعادة التشغيل", ja: "再起動", pt: "Reiniciar", zh: "重启", es: "Reiniciar", tw: "重新啟動", uk: "Перезавантаження", fr: "Redémarrer", de: "Neu starten", tr: "Yeniden başlat", it: "Riavvia")),
        3 => ("\u{E7E8}", t!("Завершение работы", "Shut down", ar: "إيقاف التشغيل", ja: "シャットダウン", pt: "Desligar", zh: "关机", es: "Apagar", tw: "關機", uk: "Завершити роботу", fr: "Arrêter", de: "Herunterfahren", tr: "Kapat", it: "Arresta il sistema")),
        5 => ("\u{F3B1}", t!("Выход", "Sign out", ar: "تسجيل الخروج", ja: "サインアウト", pt: "Sair", zh: "注销", es: "Cerrar sesión", tw: "登出", uk: "Вихід", fr: "Se déconnecter", de: "Abmelden", tr: "Oturumu kapat", it: "Disconnetti")),
        6 => ("\u{E748}", t!("Сменить пользователя", "Switch user", ar: "تبديل المستخدم", ja: "ユーザーの切り替え", pt: "Trocar usuário", zh: "切换用户", es: "Cambiar de usuario", de: "Benutzer wechseln", fr: "Changer d’utilisateur", tr: "Kullanıcı değiştir", tw: "切換使用者", cs: "Přepnout uživatele", ko: "사용자 전환", uk: "Змінити користувача", it: "Cambia utente")),
        // the pill's clock glyph: Segoe Fluent's power ring is half drawn, so both places share the clock
        _ => (crate::hibernate_glyph(), t!("Гибернация", "Hibernate", ar: "الإسبات", ja: "休止状態", pt: "Hibernar", zh: "休眠", es: "Hibernar", tw: "休眠", uk: "Гібернація", fr: "Mettre en veille prolongée", de: "Ruhezustand", tr: "Hazırda beklet", it: "Iberna")),
    }
}

/// Menu flyout above the bar, centered on screen x `cx`. `pick` gets the index of the chosen item (not called on cancel).
/// A right click while a menu is open replaces it.
pub fn menu(cx: i32, head: Option<(HICON, &'static str, String, String)>, items: Vec<MItem>, pick: impl FnOnce(usize) + 'static) {
    MENU_ADD.set((0, MENU_ADD.get().0));
    let old = detach_for_replace();
    MITEMS.set(items);
    MHEAD.set(head);
    MHEAD_ACT.set(None);
    MPICK.set(Some(Box::new(pick)));
    MCLOSE.set(None);
    MKEYS.set((String::new(), Vec::new()));
    MENU_X.set(cx); // center x along a horizontal bar, center y along a side bar
    open_panel_replacing(Kind::Menu, old);
}

/// Moves the mark of the current choice in the open menu to row `on`.
pub fn mark_menu(on: usize) {
    MITEMS.with_borrow_mut(|items| items.iter_mut().enumerate().for_each(|(i, it)| it.on = i == on));
    unsafe { invalidate() };
}

pub(super) fn pick_menu(i: usize) {
    let pick = MPICK.take();
    close();
    MCLOSE.take();
    MHEAD_ACT.take();
    if let Some(pick) = pick { pick(i); }
}

/// What the × of a closable row of the menu just opened does: gets that row's index. The menu closes, nothing is picked.
pub fn menu_closer(close: impl FnOnce(usize) + 'static) {
    MCLOSE.set(Some(Box::new(close)));
}

/// What clicking the header of the menu just opened does (nothing unless set). The menu closes immediately, nothing is picked.
pub fn menu_header(act: impl FnOnce() + 'static) {
    MHEAD_ACT.set(Some(Box::new(act)));
}

pub(super) fn menu_head_rect(w: i32) -> RECT {
    r(6, 6, w - 6, MHEAD_H)
}

/// The × of a closable menu row, at its right end (logical px; the row runs from `t` to `b`).
pub(super) fn close_box(w: i32, t: i32, b: i32) -> RECT {
    let s = (b - t - 8).clamp(14, 28);
    r(w - 12 - s, (t + b - s) / 2, w - 12, (t + b + s) / 2)
}

/// Letters that pick an item of the menu just opened, by its index ("" = none, two letters = typed one after the other).
pub fn menu_keys(keys: Vec<&'static str>) {
    // shown after the name: the letters were there but nothing told which (#321)
    MITEMS.with_borrow_mut(|items| {
        for (it, k) in items.iter_mut().zip(&keys).filter(|(_, k)| !k.is_empty()) {
            it.label += &format!(" ({})", k.to_uppercase());
        }
    });
    MKEYS.set((String::new(), keys));
}

/// (top, bottom) of each menu item in logical px, and the panel height.
pub(super) fn menu_rows() -> (Vec<(i32, i32)>, i32) {
    let mut y = if MHEAD.with_borrow(|h| h.is_some()) { mhead_h() + 9 } else { 6 };
    // a long menu on a small or scaled screen gets lower rows instead of running off it
    let row = MITEMS.with_borrow(|m| {
        let count = |f: fn(&MItem) -> bool| m.iter().filter(|i| f(i)).count() as i32;
        let (heads, seps, subs) = (count(|i| i.head), count(|i| i.sep), count(|i| !i.sub.is_empty()));
        let room = (unsafe { GetSystemMetrics(SM_CYSCREEN) } - bar_h() - sc(24)) * 100 / sc(100).max(1);
        ((room - y - 6 - MCAPTION * heads - 9 * seps - MSUB * subs) / (m.len() as i32 - heads).max(1)).clamp(22, mrow())
    });
    let rows = MITEMS.with_borrow(|m| {
        m.iter()
            .map(|it| {
                if it.sep {
                    y += 9;
                }
                let h = if it.head { MCAPTION } else if it.sub.is_empty() { row } else { row + MSUB };
                y += h;
                (y - h, y)
            })
            .collect()
    });
    (rows, y + 6)
}

/// Height of a section caption row (logical px).
const MCAPTION: i32 = 28;

/// Makes the next menu `add` logical px wider than the usual width (long jump list tasks).
pub fn widen_next_menu(add: i32) {
    MENU_ADD.set((add, MENU_ADD.get().1));
}
/// What an item of the bar's menu is called (the same words the bar's settings page shows for it).
pub(crate) fn bar_menu_label(i: crate::barmenu::Item, op: u8) -> String {
    winrust_common::barmenu::label(i, op)
}

/// Whether an item of the bar's menu has something to stand for on this bar (the settings' editor asks the
/// same, so its picture and the menu cannot disagree).
pub(crate) fn available(i: crate::barmenu::Item) -> bool {
    use crate::barmenu::Item as B;
    match i {
        // Oxid's own settings (a program next to the bar), an item of the same menu on the macOS style
        B::Oxid => std::env::current_exe().ok().map(|p| p.with_file_name("oxid-settings.exe")).is_some_and(|p| p.exists()) && crate::mac(),
        B::Purge => crate::purge_installed(),
        B::Opacity => !crate::mac(),
        B::QuickSettings => crate::opt(Opt::NoNet) != 0 && crate::opt(Opt::NoSound) != 0,
        _ => true,
    }
}

/// The keyboard hint of an item of the bar's menu, shown at its right end ("" = none).
fn bar_menu_hint(i: crate::barmenu::Item) -> &'static str {
    use crate::barmenu::Item as B;
    match i {
        B::QuickSettings => "Win+A",
        B::WinSettings => "Win+I",
        B::ShowDesktop => "Win+D",
        B::TaskMgr => "Ctrl+Shift+Esc",
        _ => "",
    }
}

/// Right-click menu of an empty spot of the bar: the items the user chose, in the order they chose (barmenu.rs),
/// with the dividers they put between them. Every row the bar had is still in the catalog — what shows, and
/// where, is the user's now, and the Windows 10 arrangements (cascade, stacked, side by side, show the desktop,
/// lock) are new rows of the same menu. The last arrangement offers its undo first, like Windows 10's menu does.
pub fn context_menu(x: i32) {
    use crate::barmenu::Item as B;
    let op = i18n::style::bar_opacity();
    let mut items: Vec<MItem> = Vec::new();
    let mut ids: Vec<Option<B>> = Vec::new();
    if let Some(kind) = crate::arrange::undo_kind() {
        items.push(MItem::new(match kind {
            B::Cascade => tf!("Отменить «Окна каскадом»", "Undo Cascade windows", ar: "التراجع عن ترتيب النوافذ المتتالي", ja: "「重ねて表示」を元に戻す", pt: "Desfazer Janelas em cascata", zh: "撤销层叠窗口", es: "Deshacer Mostrar ventanas en cascada", de: "Fenster überlappen rückgängig machen", fr: "Annuler Fenêtres en cascade", tr: "Pencereleri basamakla geri al", tw: "復原層疊顯示視窗", uk: "Скасувати «Вікна каскадом»", it: "Annulla Sovrapponi le finestre"),
            B::Stacked => tf!("Отменить «Окна стопкой»", "Undo Show windows stacked", ar: "التراجع عن إظهار النوافذ مكدّسة", ja: "「上下に並べて表示」を元に戻す", pt: "Desfazer Mostrar janelas empilhadas", zh: "撤销堆叠显示窗口", es: "Deshacer Mostrar ventanas apiladas", de: "Fenster stapeln rückgängig machen", fr: "Annuler Afficher les fenêtres empilées", tr: "Pencereleri yığın yap geri al", tw: "復原堆疊顯示視窗", uk: "Скасувати «Вікна стосом»", it: "Annulla Mostra le finestre impilate"),
            _ => tf!("Отменить «Окна рядом»", "Undo Show windows side by side", ar: "التراجع عن إظهار النوافذ جنبًا إلى جنب", ja: "「横に並べて表示」を元に戻す", pt: "Desfazer Mostrar janelas lado a lado", zh: "撤销并排显示窗口", es: "Deshacer Mostrar ventanas en paralelo", de: "Fenster nebeneinander anzeigen rückgängig machen", fr: "Annuler Afficher les fenêtres côte à côte", tr: "Pencereleri yan yana göster geri al", tw: "復原並排顯示視窗", uk: "Скасувати «Вікна поруч»", it: "Annulla Mostra le finestre affiancate"),
        }));
        ids.push(None);
    }
    for (i, sep) in crate::barmenu::shown(&crate::barmenu::order(), available) {
        let mut it = MItem::new(bar_menu_label(i, op));
        if matches!(i, B::Lock) {
            it = it.on(crate::arrange::locked());
        }
        if sep {
            it = it.sep();
        }
        if crate::opt(Opt::NoMenuHints) == 0 {
            if matches!(i, B::WinSettings) {
                // the shortcut that opens Windows' settings is configurable (rust-shortcuts): show the user's binding,
                // "Win+I" only while it is untouched — the fixed menu on main did the same. Bar menu's own switch
                // (Keyboard shortcuts in the menu) can keep the whole lot off the menu
                let k = i18n::shortcuts::get(i18n::shortcuts::Action::ShellOpenSettings);
                it = if k.is_none() { it.hint(bar_menu_hint(i)) } else { it.hint(k.format()) };
            } else if !bar_menu_hint(i).is_empty() {
                it = it.hint(bar_menu_hint(i));
            }
        }
        if matches!(i, B::CloseBar) {
            it = it.danger();
        }
        items.push(it);
        ids.push(Some(i));
    }
    menu(x, None, items, move |i| unsafe {
        let choice = ids.get(i).copied().flatten();
        // The isolated preview can show the confirmation, but never perform a command.
        if PREVIEW.load(Relaxed) && choice != Some(B::CloseBar) { return; }
        match choice {
            None => crate::arrange::undo(), // the undo row at the top
            Some(B::Cascade) => crate::arrange::arrange(B::Cascade),
            Some(B::Stacked) => crate::arrange::arrange(B::Stacked),
            Some(B::SideBySide) => crate::arrange::arrange(B::SideBySide),
            Some(B::ShowDesktop) => winrust_common::desktop::toggle(),
            // with rtaskmgr-win32 installed this is our task manager; a full path because explorer.exe does not search PATH
            Some(B::TaskMgr) => open(&wide(&format!(r"{}\System32\taskmgr.exe", std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into())))),
            Some(B::Lock) => crate::arrange::set_locked(!crate::arrange::locked()),
            Some(B::BarSettings) => crate::open_bar_settings(),
            Some(B::QuickSettings) => crate::fly::toggle(crate::fly::Kind::Quick),
            Some(B::WinSettings) => open(&wide("ms-settings:")),
            Some(B::Personalization) => open(&wide("ms-settings:personalization")),
            Some(B::DiskCleaner) => open_cleaner(),
            // Explorer's tray icon is gone with its taskbar; this is the dialog behind it (#303)
            Some(B::Hardware) => _ = Command::new("rundll32.exe").args(["shell32.dll,Control_RunDLL", "hotplug.dll"]).spawn(),
            Some(B::Opacity) => {
                let steps = i18n::style::OPACITIES;
                let next = steps.iter().position(|&v| v == op).map_or(0, |k| (k + 1) % steps.len());
                i18n::style::set_bar_opacity(steps[next]);
                crate::settings::relook(false);
            }
            Some(B::Oxid) => {
                let glass = std::env::current_exe().ok().map(|p| p.with_file_name("oxid-settings.exe")).filter(|p| p.exists());
                if let Some(exe) = glass.as_ref() {
                    let _ = winrust_common::launch::executable_args(exe, &[]); // as the session user when the bar runs elevated
                }
            }
            Some(B::Purge) => crate::open_purge(),
            Some(B::CloseBar) => crate::close_bar(), // quits the bar, brings the Windows taskbar back
        }
    });
}

pub(crate) fn admin_label() -> &'static str {
    t!("Запуск от имени администратора", "Run as administrator", ar: "تشغيل كمسؤول", ja: "管理者として実行", pt: "Executar como administrador", zh: "以管理员身份运行", es: "Ejecutar como administrador", de: "Als Administrator ausführen", fr: "Exécuter en tant qu’administrateur", tr: "Yönetici olarak çalıştır", tw: "以系統管理員身分執行", ko: "관리자 권한으로 실행", uk: "Запуск від імені адміністратора", it: "Esegui come amministratore")
}


mod actions;
pub(in crate::fly) use actions::{app_menu, app_menu_of, app_menu_path, open_mixer, output_title, safe_admin_target};
pub(crate) use actions::{output_menu, speaker_menu};
#[cfg(test)]
pub(in crate::fly) use actions::{output_items};
