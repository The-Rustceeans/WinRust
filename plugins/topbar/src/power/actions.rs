use super::*;
fn power_off_marker() -> PathBuf {
    appdata_file("topbar-no-power.txt")
}

/// Whether the taskbar power pill includes Hibernate: Windows must support hibernation
/// and `Opt::NoBarHibernate` must be 0 (default = shown).
pub(crate) fn show_pill_hibernate(can_hibernate: bool, hide_opt: u32) -> bool {
    can_hibernate && hide_opt == 0
}

/// The buttons of the pill; none when switched off in the bar's settings (#208), and the pill takes no room then.
/// The Windows 7 style shows only the touch keyboard here: Restart and Shut down live in Start's shut-down button.
pub(crate) fn power_keys() -> Vec<i32> {
    if win7() {
        return if opt(Opt::Keyboard) != 0 { vec![KEYB] } else { Vec::new() };
    }
    static HIB: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    let show_hib = show_pill_hibernate(*HIB.get_or_init(winrust_common::power::can_hibernate), opt(Opt::NoBarHibernate));
    pill_keys(opt(Opt::Keyboard) != 0, power_shown(), show_hib, opt(Opt::PowerOrder))
}

/// The pill's keys: `keyboard` adds the touch keyboard, `shown` the power buttons, `hibernate` the Hibernate button,
/// `order` the chosen power button order (see `OPTS`: 0 Restart, Hibernate, Shut down; 1 Restart, Shut down,
/// Hibernate; 2 Hibernate, Restart, Shut down; 3 Hibernate, Shut down, Restart; 4 Shut down, Hibernate, Restart;
/// 5 Shut down, Restart, Hibernate; unknown falls back to 0).
pub(super) fn pill_keys(keyboard: bool, shown: bool, hibernate: bool, order: u32) -> Vec<i32> {
    let mut keys = Vec::new();
    if keyboard {
        keys.push(KEYB);
    }
    if shown {
        let preset: [i32; 3] = match order {
            1 => [POW_R, POW_S, POW_H],
            2 => [POW_H, POW_R, POW_S],
            3 => [POW_H, POW_S, POW_R],
            4 => [POW_S, POW_H, POW_R],
            5 => [POW_S, POW_R, POW_H],
            _ => [POW_R, POW_H, POW_S],
        };
        keys.extend(preset.into_iter().filter(|&k| hibernate || k != POW_H));
    }
    keys
}

/// The localized word on a power button, shared by the tooltip and the settings' "Power button order" choice.
pub(crate) fn power_name(key: i32) -> &'static str {
    match key {
        POW_R => t!("Перезагрузка", "Restart", ar: "إعادة التشغيل", ja: "再起動", pt: "Reiniciar", zh: "重启", es: "Reiniciar", de: "Neu starten", fr: "Redémarrer", tr: "Yeniden başlat", tw: "重新啟動", uk: "Перезавантаження", pl: "Uruchom ponownie"),
        POW_S => t!("Завершение работы", "Shut down", ar: "إيقاف التشغيل", ja: "シャットダウン", pt: "Desligar", zh: "关机", es: "Apagar", de: "Herunterfahren", fr: "Arrêter", tr: "Bilgisayarı kapat", tw: "關機", uk: "Завершити роботу", pl: "Zamknij system"),
        POW_H => t!("Гибернация", "Hibernate", ar: "الإسبات", ja: "休止状態", pt: "Hibernar", zh: "休眠", es: "Hibernar", de: "Ruhezustand", fr: "Veille prolongée", tr: "Hazırda beklet", tw: "休眠", uk: "Гібернація", pl: "Hibernuj"),
        _ => "",
    }
}

/// Hibernate's glyph, shared by the pill and Start's power row: the clock (Segoe Fluent's power ring is half drawn).
pub(crate) fn hibernate_glyph() -> &'static str {
    "\u{E823}"
}

pub(crate) fn power_shown() -> bool {
    !power_off_marker().exists()
}

pub(crate) fn set_power_shown(on: bool) {
    let _ = if on { std::fs::remove_file(power_off_marker()) } else { std::fs::write(power_off_marker(), "1") };
}

/// Start's power buttons, left to right: lock, switch user (with other accounts on the PC), sign out, sleep, hibernate (where
/// the PC can), restart, shut down.
pub(crate) fn start_power(hibernate: bool, other_accounts: bool) -> Vec<u8> {
    [0, 6, 5, 1, 4, 2, 3].into_iter().filter(|&p| (p != 4 || hibernate) && (p != 6 || other_accounts)).collect()
}

/// Whether Start power button `id` is visible under `hidden_mask` (bit `1 << id` hides it).
pub(crate) fn start_power_shown(hidden_mask: u32, id: u8) -> bool {
    id >= 32 || (hidden_mask & (1u32 << id)) == 0
}

/// Filters Start's supported power button list by the `Opt::HideStartPower` bitmask (bit `1 << id` = hidden).
pub(crate) fn visible_start_power(base: &[u8], hidden_mask: u32) -> Vec<u8> {
    base.iter().copied().filter(|&id| start_power_shown(hidden_mask, id)).collect()
}

/// Flips the visibility bit for Start power button `id` in `hidden_mask`.
pub(crate) fn toggle_power_bit(hidden_mask: u32, id: u8) -> u32 {
    if id < 32 { hidden_mask ^ (1u32 << id) } else { hidden_mask }
}

/// Somebody else has signed in on this PC before, and Windows' policy does not hide switching between accounts.
pub(crate) fn has_other_accounts() -> bool {
    use winrust_common::reg::{get_dword, subkeys};
    people(&subkeys(r"HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion\ProfileList")) > 1
        && get_dword(r"HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\System", "HideFastUserSwitching") != Some(1)
}

/// How many of the profiles belong to people (local, domain or Entra accounts), not to Windows' own services.
fn people(sids: &[String]) -> usize {
    sids.iter().filter(|s| (s.starts_with("S-1-5-21-") || s.starts_with("S-1-12-1-")) && !s.ends_with(".bak")).count()
}

/// Shows Windows' sign-in screen and leaves this session running, as Windows' own Switch user does (#2423).
pub(crate) fn switch_user() {
    use windows_sys::Win32::System::{RemoteDesktop::{WTS_CURRENT_SESSION, WTSDisconnectSession}, Shutdown::LockWorkStation};
    unsafe {
        if WTSDisconnectSession(null_mut(), WTS_CURRENT_SESSION, 0) == 0 {
            LockWorkStation(); // refused: the lock screen leads to the other accounts too
        }
    }
}

/// The question that comes before a power action; `p` is the Start flyout's power index: 0 lock, 1 sleep, 2 restart,
/// 3 shut down, 4 hibernate, 5 sign out, 6 switch user.
pub(crate) fn power_question(p: u8) -> &'static str {
    match p {
        0 => t!("Заблокировать компьютер?", "Lock the computer?", ar: "قفل الكمبيوتر؟", ja: "コンピューターをロックしますか?", pt: "Bloquear o computador?", zh: "要锁定计算机吗？", es: "¿Bloquear el equipo?", de: "Computer sperren?", fr: "Verrouiller l’ordinateur ?", tr: "Bilgisayar kilitlensin mi?", tw: "要鎖定電腦嗎？", cs: "Zamknout počítač?", ko: "컴퓨터를 잠그시겠습니까?", uk: "Заблокувати комп'ютер?", pl: "Zablokować komputer?"),
        1 => t!("Перевести компьютер в спящий режим?", "Put the computer to sleep?", ar: "وضع الكمبيوتر في السكون؟", ja: "コンピューターをスリープにしますか?", pt: "Suspender o computador?", zh: "要让计算机睡眠吗？", es: "¿Suspender el equipo?", de: "Computer in den Energiesparmodus versetzen?", fr: "Mettre l’ordinateur en veille ?", tr: "Bilgisayar uyku moduna alınsın mı?", tw: "要讓電腦進入睡眠嗎？", cs: "Přepnout počítač do režimu spánku?", ko: "컴퓨터를 절전 모드로 전환하시겠습니까?", uk: "Перевести комп'ютер у режим сну?", pl: "Uśpić komputer?"),
        2 => t!("Перезагрузить компьютер?", "Restart the computer?", ar: "إعادة تشغيل الكمبيوتر؟", ja: "コンピューターを再起動しますか?", pt: "Reiniciar o computador?", zh: "要重启计算机吗？", es: "¿Reiniciar el equipo?", de: "Computer neu starten?", fr: "Redémarrer l’ordinateur ?", tr: "Bilgisayar yeniden başlatılsın mı?", tw: "要重新啟動電腦嗎？", cs: "Restartovat počítač?", ko: "컴퓨터를 다시 시작하시겠습니까?", uk: "Перезавантажити комп'ютер?", pl: "Uruchomić komputer ponownie?"),
        3 => t!("Выключить компьютер?", "Shut down the computer?", ar: "إيقاف تشغيل الكمبيوتر؟", ja: "コンピューターをシャットダウンしますか?", pt: "Desligar o computador?", zh: "要关闭计算机吗？", es: "¿Apagar el equipo?", de: "Computer herunterfahren?", fr: "Arrêter l’ordinateur ?", tr: "Bilgisayar kapatılsın mı?", tw: "要關閉電腦嗎？", cs: "Vypnout počítač?", ko: "컴퓨터를 종료하시겠습니까?", uk: "Вимкнути комп'ютер?", pl: "Wyłączyć komputer?"),
        6 => t!("Сменить пользователя?", "Switch to another user?", ar: "التبديل إلى مستخدم آخر؟", ja: "別のユーザーに切り替えますか?", pt: "Trocar de usuário?", zh: "要切换到其他用户吗？", es: "¿Cambiar a otro usuario?", de: "Zu einem anderen Benutzer wechseln?", fr: "Changer d’utilisateur ?", tr: "Başka bir kullanıcıya geçilsin mi?", tw: "要切換到其他使用者嗎？", cs: "Přepnout na jiného uživatele?", ko: "다른 사용자로 전환하시겠습니까?", uk: "Змінити користувача?", pl: "Przełączyć na innego użytkownika?"),
        5 => t!("Выйти из системы?", "Sign out of Windows?", ar: "تسجيل الخروج من Windows؟", ja: "Windows からサインアウトしますか?", pt: "Sair do Windows?", zh: "要注销 Windows 吗？", es: "¿Cerrar sesión en Windows?", de: "Von Windows abmelden?", fr: "Se déconnecter de Windows ?", tr: "Windows oturumu kapatılsın mı?", tw: "要登出 Windows 嗎？", cs: "Odhlásit se z Windows?", ko: "Windows에서 로그아웃하시겠습니까?", uk: "Вийти з Windows?", pl: "Wylogować się z Windows?"),
        _ => t!("Перевести компьютер в режим гибернации?", "Hibernate the computer?", ar: "إسبات الكمبيوتر؟", ja: "コンピューターを休止状態にしますか?", pt: "Hibernar o computador?", zh: "要让计算机休眠吗？", es: "¿Hibernar el equipo?", de: "Computer in den Ruhezustand versetzen?", fr: "Mettre l’ordinateur en veille prolongée ?", tr: "Bilgisayar hazırda bekletilsin mi?", tw: "要讓電腦休眠嗎？", cs: "Přepnout počítač do režimu hibernace?", ko: "컴퓨터를 최대 절전 모드로 전환하시겠습니까?", uk: "Перевести комп'ютер у режим гібернації?", pl: "Hibernować komputer?"),
    }
}

/// Action labels shared with the Start menu confirmation.
pub(crate) fn power_verb(p: u8) -> &'static str {
    match p {
        0 => t!("Заблокировать", "Lock", ar: "قفل", ja: "ロック", pt: "Bloquear", zh: "锁屏", es: "Bloquear", de: "Sperren", fr: "Verrouiller", tr: "Kilitle", tw: "鎖定", cs: "Zamknout", ko: "잠금", uk: "Заблокувати", pl: "Zablokuj"),
        1 => t!("Сон", "Sleep", ar: "السكون", ja: "スリープ", pt: "Suspender", zh: "睡眠", es: "Suspender", de: "Energie sparen", fr: "Veille", tr: "Uyku", tw: "睡眠", cs: "Uspat", ko: "절전", uk: "Сон", pl: "Uśpij"),
        2 => t!("Перезагрузить", "Restart", ar: "إعادة التشغيل", ja: "再起動", pt: "Reiniciar", zh: "重启", es: "Reiniciar", de: "Neu starten", fr: "Redémarrer", tr: "Yeniden başlat", tw: "重新啟動", cs: "Restartovat", ko: "다시 시작", uk: "Перезавантажити", pl: "Uruchom ponownie"),
        3 => t!("Выключить", "Shut down", ar: "إيقاف التشغيل", ja: "シャットダウン", pt: "Desligar", zh: "关机", es: "Apagar", de: "Herunterfahren", fr: "Arrêter", tr: "Kapat", tw: "關機", cs: "Vypnout", ko: "종료", uk: "Завершити роботу", pl: "Zamknij system"),
        6 => t!("Сменить", "Switch", ar: "التبديل", ja: "切り替え", pt: "Trocar", zh: "切换", es: "Cambiar", de: "Wechseln", fr: "Changer", tr: "Değiştir", tw: "切換", cs: "Přepnout", ko: "전환", uk: "Змінити", pl: "Przełącz"),
        5 => t!("Выйти", "Sign out", ar: "تسجيل الخروج", ja: "サインアウト", pt: "Sair", zh: "注销", es: "Cerrar sesión", de: "Abmelden", fr: "Se déconnecter", tr: "Oturumu kapat", tw: "登出", cs: "Odhlásit se", ko: "로그아웃", uk: "Вийти", pl: "Wyloguj się"),
        _ => t!("Гибернация", "Hibernate", ar: "الإسبات", ja: "休止状態", pt: "Hibernar", zh: "休眠", es: "Hibernar", de: "Ruhezustand", fr: "Veille prolongée", tr: "Hazırda beklet", tw: "休眠", cs: "Hibernovat", ko: "최대 절전 모드", uk: "Гібернація", pl: "Hibernuj"),
    }
}

pub(crate) fn power_cancel() -> &'static str {
    t!("Отмена", "Cancel", ar: "إلغاء الأمر", ja: "キャンセル", pt: "Cancelar", zh: "取消", es: "Cancelar", de: "Abbrechen", fr: "Annuler", tr: "İptal", tw: "取消", cs: "Zrušit", ko: "취소", uk: "Скасувати", pl: "Anuluj")
}


pub(crate) fn should_ask_power(confirm_on: bool) -> bool {
    confirm_on
}

pub(crate) fn power_confirm() -> bool {
    opt(Opt::NoPowerConfirm) == 0
}

/// Topbar, Win+X and the secondary power menus share the same modal prompt.
pub(crate) unsafe fn ask_power(p: u8) -> bool {
    if !should_ask_power(power_confirm()) {
        return true;
    }
    dialog::confirm(fly::power_face(p).0, power_question(p).to_string(), power_verb(p), matches!(p, 2 | 3))
}

/// Restart, shut down or hibernate only when the selected key is still available.
pub(crate) unsafe fn power_click(key: i32) {
    if !power_keys().contains(&key) {
        return;
    }
    if key == POW_H {
        if winrust_common::power::can_hibernate() && ask_power(4) {
            let _ = Command::new("shutdown.exe").arg("/h").creation_flags(NO_WINDOW).spawn();
        }
        return;
    }
    let (p, action) = match key {
        POW_R => (2, winrust_common::power::Action::Restart),
        POW_S => (3, winrust_common::power::Action::ShutDown),
        _ => return,
    };
    if ask_power(p) {
        let _ = action.run();
    }
}

/// Right click on Restart (#270): Windows' own startup options hold Safe Mode (three kinds) and "disable driver signature
/// enforcement" for one boot, so nothing in the boot configuration has to be changed and put back.
pub(crate) unsafe fn restart_menu(x: i32) {
    let items = vec![
        fly::MItem::new(t!("Особые варианты загрузки", "Advanced startup", ar: "بدء التشغيل المتقدم", ja: "起動オプション", pt: "Inicialização avançada", zh: "高级启动", es: "Inicio avanzado", de: "Erweiterter Start", fr: "Démarrage avancé", tr: "Gelişmiş başlangıç", tw: "進階啟動", uk: "Особливі варіанти завантаження", pl: "Uruchamianie zaawansowane")),
        fly::MItem::new(t!("Настройки UEFI (BIOS)", "UEFI (BIOS) settings", ar: "إعدادات UEFI (BIOS)", ja: "UEFI (BIOS) 設定", pt: "Configurações UEFI (BIOS)", zh: "UEFI (BIOS) 设置", es: "Configuración de UEFI (BIOS)", de: "UEFI-/BIOS-Einstellungen", fr: "Paramètres UEFI (BIOS)", tr: "UEFI (BIOS) ayarları", tw: "UEFI (BIOS) 設定", uk: "Налаштування UEFI (BIOS)", pl: "Ustawienia UEFI (BIOS)")),
    ];
    let sub = t!("Безопасный режим, отключение проверки драйверов", "Safe Mode, driver signature off", ar: "الوضع الآمن، إيقاف توقيع برامج التشغيل", ja: "セーフ モード、ドライバー署名の無効化", pt: "Modo de segurança, assinatura de drivers", zh: "安全模式、禁用驱动签名", es: "Modo seguro, sin firma de controladores", de: "Abgesicherter Modus, Treibersignatur aus", fr: "Mode sans échec, signature des pilotes désactivée", tr: "Güvenli Mod, sürücü imzası kapalı", tw: "安全模式，停用驅動程式簽章", uk: "Безпечний режим, вимкнення перевірки підпису драйверів", pl: "Tryb awaryjny, wyłączony podpis sterowników");
    fly::menu(x, Some((null_mut(), "\u{E777}", t!("Перезагрузить в…", "Restart to…", ar: "إعادة التشغيل إلى…", ja: "再起動先…", pt: "Reiniciar em…", zh: "重启到…", es: "Reiniciar en…", de: "Neu starten in …", fr: "Redémarrer vers…", tr: "Şununla yeniden başlat…", tw: "重新啟動至…", uk: "Перезавантажити в…", pl: "Uruchom ponownie do…").to_string(), sub.to_string())), items, |i| {
        if !ask_power(2) {
            return; // both entries restart the PC
        }
        let args: &[&str] = if i == 0 { &["/r", "/o", "/t", "0"] } else { &["/r", "/fw", "/t", "0"] };
        let ok = Command::new("shutdown.exe").args(args).creation_flags(NO_WINDOW).status().is_ok_and(|s| s.success());
        if !ok {
            let t = t!("Windows отказала в такой перезагрузке (нужны UEFI и права администратора)", "Windows refused this restart (it needs UEFI and administrator rights)", ar: "رفض Windows إعادة التشغيل هذه (يتطلب UEFI وحقوق المسؤول)", ja: "この再起動は拒否されました (UEFI と管理者権限が必要です)", pt: "O Windows recusou (precisa de UEFI e direitos de administrador)", zh: "Windows 拒绝了此重启（需要 UEFI 和管理员权限）", es: "Windows rechazó este reinicio (necesita UEFI y permisos de administrador)", de: "Windows hat diesen Neustart verweigert (UEFI und Administratorrechte sind nötig)", fr: "Windows a refusé ce redémarrage (UEFI et des droits d’administrateur sont nécessaires)", tr: "Windows yeniden başlatmayı reddetti (UEFI ve yönetici izni gerekiyor)", tw: "Windows 拒絕此重新啟動（需要 UEFI 與系統管理員權限）", uk: "Windows відмовила у такому перезавантаженні (потрібні UEFI та права адміністратора)", pl: "Windows odmówił tego ponownego uruchomienia (wymaga UEFI i uprawnień administratora)");
            MessageBoxW(BAR.load(Relaxed) as HWND, wide(t).as_ptr(), wide("WinRust").as_ptr(), MB_ICONWARNING | MB_TOPMOST | MB_SETFOREGROUND);
        }
    });
}

/// Right-click on Start's Sleep button: Hibernate, when Windows has it switched on (#509; also in Win+X).
pub(crate) unsafe fn sleep_menu(x: i32) {
    if !winrust_common::power::can_hibernate() {
        return;
    }
    let items = vec![fly::MItem::new(t!("Гибернация", "Hibernate", ar: "الإسبات", ja: "休止状態", pt: "Hibernar", zh: "休眠", es: "Hibernar", de: "Ruhezustand", fr: "Mettre en veille prolongée", tr: "Hazırda beklet", tw: "休眠", uk: "Гібернація", pl: "Hibernuj"))];
    fly::menu(x, None, items, |_| {
        if ask_power(4) {
            let _ = Command::new("shutdown").arg("/h").creation_flags(NO_WINDOW).spawn();
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_accounts_of_people_count_as_other_users() {
        let sids = ["S-1-5-18", "S-1-5-19", "S-1-5-20", "S-1-5-21-1-2-3-1001", "S-1-5-21-1-2-3-1001.bak", "S-1-5-80-7"].map(String::from);
        assert_eq!(super::people(&sids), 1);
        let shared = ["S-1-5-21-1-2-3-1001", "S-1-5-21-1-2-3-1002", "S-1-12-1-4-5-6-7"].map(String::from);
        assert_eq!(super::people(&shared), 3);
    }

    #[test]
    fn visible_start_power_filters_by_bitmask() {
        let full = start_power(true, true);
        assert_eq!(full, [0, 6, 5, 1, 4, 2, 3]);
        assert_eq!(visible_start_power(&full, 0), full);
        // Hide each individual power/session button and verify only that one disappears.
        for &id in &full {
            let masked = visible_start_power(&full, 1u32 << id);
            assert!(!masked.contains(&id), "id {id} should be hidden");
            assert_eq!(masked.len(), full.len() - 1);
        }
        // Hide Lock (0), Sign out (5), and Sleep (1) on a standard machine (no hibernate/other accounts).
        let core = start_power(false, false);
        assert_eq!(core, [0, 5, 1, 2, 3]);
        let mask = (1u32 << 0) | (1u32 << 5) | (1u32 << 1);
        assert_eq!(visible_start_power(&core, mask), [2, 3]);
        // Hide every button cleanly -> empty vec.
        let all_hidden = full.iter().fold(0u32, |m, &id| m | (1u32 << id));
        assert!(visible_start_power(&full, all_hidden).is_empty());
        assert!(visible_start_power(&core, u32::MAX).is_empty());
    }

    #[test]
    fn toggle_power_bit_round_trips_independently() {
        let mut mask = 0u32;
        for id in [0u8, 1, 2, 3, 4, 5, 6] {
            assert!(start_power_shown(mask, id));
            mask = toggle_power_bit(mask, id);
            assert!(!start_power_shown(mask, id));
        }
        // Flipping Sleep (1) back on leaves all other bits hidden.
        mask = toggle_power_bit(mask, 1);
        assert!(start_power_shown(mask, 1));
        for id in [0u8, 2, 3, 4, 5, 6] {
            assert!(!start_power_shown(mask, id));
        }
        // Flipping every remaining hidden bit returns mask to 0.
        for id in [0u8, 2, 3, 4, 5, 6] {
            mask = toggle_power_bit(mask, id);
        }
        assert_eq!(mask, 0);
        // Out-of-range id is a safe no-op.
        assert_eq!(toggle_power_bit(0b101, 32), 0b101);
        assert!(start_power_shown(u32::MAX, 32));
    }

    #[test]
    fn should_ask_power_follows_confirmation_setting() {
        assert!(super::should_ask_power(true));
        assert!(!super::should_ask_power(false));
    }

    #[test]
    fn hide_bar_hibernate_omits_only_hibernate_across_all_power_orders() {
        assert!(show_pill_hibernate(true, 0));
        assert!(!show_pill_hibernate(true, 1));
        assert!(!show_pill_hibernate(true, 42));
        assert!(!show_pill_hibernate(false, 0));
        assert!(!show_pill_hibernate(false, 1));

        let with_hib = [
            [POW_R, POW_H, POW_S],
            [POW_R, POW_S, POW_H],
            [POW_H, POW_R, POW_S],
            [POW_H, POW_S, POW_R],
            [POW_S, POW_H, POW_R],
            [POW_S, POW_R, POW_H],
        ];
        for (i, want) in with_hib.iter().enumerate() {
            let order = i as u32;
            assert_eq!(pill_keys(false, true, show_pill_hibernate(true, 0), order), *want);
            let expected_no_hib = if i < 3 { [POW_R, POW_S] } else { [POW_S, POW_R] };
            assert_eq!(pill_keys(false, true, show_pill_hibernate(true, 1), order), expected_no_hib);
            assert_eq!(pill_keys(true, true, show_pill_hibernate(true, 1), order), [KEYB, expected_no_hib[0], expected_no_hib[1]]);
            assert_eq!(pill_keys(false, true, show_pill_hibernate(false, 0), order), expected_no_hib);
            assert_eq!(pill_keys(false, true, show_pill_hibernate(false, 1), order), expected_no_hib);
            // Independent of hiding the entire power pill.
            assert!(pill_keys(false, false, show_pill_hibernate(true, 1), order).is_empty());
            assert_eq!(pill_keys(true, false, show_pill_hibernate(true, 1), order), [KEYB]);
        }
        // Completely independent of Start menu's HideStartPower bitmask (bit 4 = Hibernate).
        let start_full = start_power(true, true);
        assert!(visible_start_power(&start_full, 0).contains(&4));
        assert!(!visible_start_power(&start_full, 1u32 << 4).contains(&4));
        assert!(pill_keys(false, true, show_pill_hibernate(true, 0), 0).contains(&POW_H));
    }
}
