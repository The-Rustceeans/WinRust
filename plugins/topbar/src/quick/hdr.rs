//! The HDR shortcut (#2480): switches on a thread of its own, then the bar says above the taskbar how it went.

use super::*;
use crate::BAR;
use windows_sys::Win32::Foundation::HWND;
use winrust_common::hdr::{Toggled, toggle};

/// From the keyboard hook. Displays go dark for a moment while they switch: presses in between are dropped.
pub(crate) fn hdr_key() {
    static BUSY: AtomicBool = AtomicBool::new(false);
    crate::shared::spawn_one(&BUSY, || {
        let done = match toggle() {
            Toggled::Off => 0,
            Toggled::On => 1,
            Toggled::NoDisplay => 2,
            Toggled::Refused => 3,
        };
        unsafe { PostMessageW(BAR.load(Relaxed) as HWND, crate::HDR_DONE, done, 0) };
    });
}

fn hdr_text(done: usize) -> &'static str {
    match done {
        0 => t!("HDR выключен", "HDR is off", ar: "تم إيقاف HDR", ja: "HDR オフ", pt: "HDR desativado", zh: "HDR 已关闭", es: "HDR desactivado", de: "HDR ist aus", fr: "HDR désactivé", tr: "HDR kapalı", tw: "HDR 已關閉", cs: "HDR je vypnuté", ko: "HDR 꺼짐", uk: "HDR вимкнено", pl: "HDR jest wyłączony"),
        1 => t!("HDR включён", "HDR is on", ar: "تم تشغيل HDR", ja: "HDR オン", pt: "HDR ativado", zh: "HDR 已打开", es: "HDR activado", de: "HDR ist an", fr: "HDR activé", tr: "HDR açık", tw: "HDR 已開啟", cs: "HDR je zapnuté", ko: "HDR 켜짐", uk: "HDR увімкнено", pl: "HDR jest włączony"),
        2 => t!("Нет экрана с поддержкой HDR", "No display supports HDR", ar: "لا توجد شاشة تدعم HDR", ja: "HDR 対応のディスプレイがありません", pt: "Nenhuma tela é compatível com HDR", zh: "没有支持 HDR 的显示器", es: "Ninguna pantalla admite HDR", de: "Kein Bildschirm unterstützt HDR", fr: "Aucun écran ne prend en charge le HDR", tr: "HDR destekleyen ekran yok", tw: "沒有支援 HDR 的顯示器", cs: "Žádný displej nepodporuje HDR", ko: "HDR을 지원하는 디스플레이가 없습니다", uk: "Немає екрана з підтримкою HDR", pl: "Żaden ekran nie obsługuje HDR"),
        _ => t!("Windows не переключила HDR", "Windows did not switch HDR", ar: "لم يبدّل Windows وضع HDR", ja: "Windows が HDR を切り替えられませんでした", pt: "O Windows não alternou o HDR", zh: "Windows 未能切换 HDR", es: "Windows no cambió el HDR", de: "Windows hat HDR nicht umgeschaltet", fr: "Windows n’a pas basculé le HDR", tr: "Windows HDR'yi değiştirmedi", tw: "Windows 未能切換 HDR", cs: "Windows HDR nepřepnul", ko: "Windows가 HDR을 전환하지 못했습니다", uk: "Windows не перемкнула HDR", pl: "System Windows nie przełączył HDR"),
    }
}

pub(crate) unsafe fn hdr_notice(bar: HWND, done: usize) {
    crate::shot::forget_notice(); // the tip is no picture notice: a click on it opens nothing
    crate::shot::say(bar, hdr_text(done).to_string());
}

#[cfg(test)]
mod tests {
    use super::hdr_text;

    #[test]
    fn every_outcome_says_something_else() {
        let texts: std::collections::HashSet<&str> = (0..4).map(hdr_text).collect();
        assert_eq!(texts.len(), 4);
    }
}
