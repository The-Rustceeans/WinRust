//! The low battery notice (#1583). Windows' own comes from Explorer's battery meter, so the bar shows one, as its usual
//! pop-up by the clock, only while Explorer is not there. The rule is pure, so it can be tested.
use super::*;
use std::sync::atomic::AtomicI32;

const LEVELS: [i32; 2] = [15, 10]; // the first is where the battery on the bar turns red
const NONE_YET: i32 = 101;
static SAID: AtomicI32 = AtomicI32::new(NONE_YET); // the lowest level announced in this discharge
static BUSY: AtomicBool = AtomicBool::new(false);

/// A new discharge: on the charger, or clearly above the first level (it was charged while the PC slept).
fn rearms(pct: i32, ac: bool) -> bool {
    pct >= 0 && (ac || pct > LEVELS[0] + 5)
}

/// The level to announce on battery at `pct`, when `said` is the lowest one already announced: each level once, and one
/// notice when several were passed at once.
fn due(said: i32, pct: i32) -> Option<i32> {
    LEVELS.into_iter().filter(|&l| (0..=l).contains(&pct)).min().filter(|&l| l < said)
}

/// Once a second, after the battery was read. A notice that may not show now (a full-screen program, quiet hours, an open
/// panel) stays due and comes afterwards.
pub(crate) fn check(explorer: bool) {
    let (pct, ac) = BAT.get();
    if rearms(pct, ac) {
        SAID.store(NONE_YET, Relaxed);
    }
    if ac {
        return;
    }
    let Some(level) = due(SAID.load(Relaxed), pct) else { return };
    if explorer {
        SAID.store(level, Relaxed); // Windows' own notice is Explorer's to show: not a second one when Explorer goes
        return;
    }
    if opt(Opt::NoToasts) != 0 || opt(Opt::NoLowBattery) != 0 || FULLSCREEN.load(Relaxed) || fly::any_open() {
        return;
    }
    shared::spawn_one(&BUSY, move || {
        if !notif::welcome() {
            return;
        }
        SAID.store(level, Relaxed);
        notif::FRESH.lock().unwrap().push(notif::Note {
            id: 0,
            aumid: String::new(),
            app: t!("Низкий заряд батареи", "Low battery", ar: "بطارية منخفضة", ja: "バッテリー残量低下", pt: "Bateria fraca", zh: "电池电量不足", cs: "Slabá baterie", es: "Batería baja", de: "Akkustand niedrig", fr: "Batterie faible", tr: "Pil düşük", tw: "電池電量不足", ko: "배터리 부족", uk: "Низький заряд батареї", it: "Batteria scarica").into(),
            text: tf!("Осталось {}%, подключите зарядное устройство", "{}% left, plug in the charger", ar: "تبقّى {}%، وصّل الشاحن", ja: "残り {}% です。充電器を接続してください", pt: "Restam {}%, conecte o carregador", zh: "剩余 {}%，请连接充电器", cs: "Zbývá {} %, připojte nabíječku", es: "Queda un {} %, conecta el cargador", de: "Noch {} %, bitte Ladegerät anschließen", fr: "{} % restants, branchez le chargeur", tr: "%{} kaldı, şarj cihazını takın", tw: "剩餘 {}%，請接上充電器", ko: "{}% 남음, 충전기를 연결하세요", uk: "Залишилося {}%, під’єднайте зарядний пристрій", it: "{}% rimanente, collega il caricabatterie", pct),
        });
        unsafe { PostMessageW(BAR.load(Relaxed) as HWND, TOAST, 0, 0) };
        // the "Low Battery Alarm" of the user's sound scheme; silent when the scheme has none
        use windows::Win32::Media::Audio::{PlaySoundW, SND_ALIAS, SND_NODEFAULT, SND_SYSTEM};
        let _ = unsafe { PlaySoundW(windows::core::w!("LowBatteryAlarm"), None, SND_ALIAS | SND_NODEFAULT | SND_SYSTEM) };
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The notices of a day of (percent, on the charger) readings.
    fn notices(day: &[(i32, bool)]) -> Vec<(i32, i32)> {
        let mut said = NONE_YET;
        let mut out = vec![];
        for &(pct, ac) in day {
            if rearms(pct, ac) {
                said = NONE_YET;
            }
            if let Some(l) = due(said, pct).filter(|_| !ac) {
                said = l;
                out.push((pct, l));
            }
        }
        out
    }

    #[test]
    fn each_level_is_announced_once_in_a_discharge() {
        let down: Vec<_> = (1..=40).rev().map(|p| (p, false)).collect();
        assert_eq!(notices(&down), [(15, 15), (10, 10)]);
        assert_eq!(notices(&[(15, false), (16, false), (15, false), (14, false)]), [(15, 15)]); // the reading wavers
    }

    #[test]
    fn several_levels_at_once_make_one_notice() {
        assert_eq!(notices(&[(8, false), (7, false)]), [(8, 10)]); // the bar started, or the PC woke, this low
    }

    #[test]
    fn charging_arms_it_again() {
        assert_eq!(notices(&[(12, false), (12, true), (13, true), (13, false)]), [(12, 15), (13, 15)]);
        assert_eq!(notices(&[(9, false), (90, false), (15, false)]), [(9, 10), (15, 15)]); // charged while asleep
    }

    #[test]
    fn nothing_on_the_charger_or_without_a_battery() {
        assert!(notices(&[(5, true), (-1, false), (-1, true)]).is_empty());
        assert_eq!(notices(&[(12, false), (-1, false), (12, false)]), [(12, 15)]); // one failed reading arms nothing
    }
}
