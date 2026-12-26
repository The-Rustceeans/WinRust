//! The "Power mode" row of the Power page: Windows' power mode, or why there is none to choose now.
use crate::power;
use winrust_common::power_mode::{self as mode, Mode};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum State {
    /// This Windows or PC has no power modes.
    Missing,
    /// Energy saver is on and decides instead.
    Saver,
    /// The active power plan is not Balanced or made from it: Windows ignores the mode then.
    Plan,
    /// The mode in force (None: one this list does not have).
    Mode(Option<Mode>),
}

/// `personality`: the kind of the active plan, 0 power saver, 1 high performance, 2 balanced (None: could not be read).
fn decide(in_force: Option<Option<Mode>>, supported: bool, saver: bool, personality: Option<u32>) -> State {
    match in_force {
        Some(m) if supported => match personality {
            _ if saver => State::Saver,
            None | Some(2) => State::Mode(m),
            _ => State::Plan,
        },
        _ => State::Missing,
    }
}

fn state() -> State {
    // Windows 10 has the calls on a PC without a battery too, but no settings behind the modes there
    let supported = winrust_common::win11() || power::has_battery();
    decide(mode::in_force(), supported, mode::battery_saver(), power::plan_personality())
}

fn name(m: Mode) -> &'static str {
    match m {
        Mode::Efficiency => t!("Лучшая энергоэффективность", "Best power efficiency", ar: "أفضل كفاءة للطاقة", ja: "トップ クラスの電力効率", pt: "Melhor eficiência de energia", zh: "最佳能效", cs: "Nejlepší energetická účinnost", es: "Máxima eficiencia energética", de: "Beste Energieeffizienz", fr: "Meilleure efficacité énergétique", tr: "En iyi güç verimliliği", tw: "最佳電源效率", ko: "최고의 전원 효율성", uk: "Найкраща енергоефективність", pl: "Najlepsza wydajność energetyczna"),
        Mode::Balanced => t!("Сбалансированный", "Balanced", ar: "متوازن", ja: "バランス", pt: "Equilibrado", zh: "平衡", cs: "Vyvážený", es: "Equilibrado", de: "Ausbalanciert", fr: "Équilibré", tr: "Dengeli", tw: "平衡", ko: "균형 조정", uk: "Збалансований", pl: "Zrównoważony"),
        Mode::Performance => t!("Максимальная производительность", "Best performance", ar: "أفضل أداء", ja: "最適なパフォーマンス", pt: "Melhor desempenho", zh: "最佳性能", cs: "Nejlepší výkon", es: "Máximo rendimiento", de: "Beste Leistung", fr: "Meilleures performances", tr: "En iyi performans", tw: "最佳效能", ko: "최고 성능", uk: "Найкраща продуктивність", pl: "Najlepsza wydajność"),
    }
}

/// A mode can be chosen now (otherwise the row only says why not).
pub fn choosable() -> bool {
    matches!(state(), State::Mode(_))
}

pub fn text() -> String {
    match state() {
        State::Missing => t!("Недоступен на этом ПК", "Not available on this PC", ar: "غير متوفر على هذا الكمبيوتر", ja: "この PC では利用できません", pt: "Não disponível neste PC", zh: "此电脑不支持", cs: "Na tomto počítači není k dispozici", es: "No disponible en este PC", de: "Auf diesem PC nicht verfügbar", fr: "Non disponible sur ce PC", tr: "Bu bilgisayarda kullanılamıyor", tw: "此電腦不支援", ko: "이 PC에서 사용할 수 없음", uk: "Недоступний на цьому ПК", pl: "Niedostępne na tym komputerze").into(),
        State::Saver => t!("Включена экономия энергии", "Energy saver is on", ar: "موفّر الطاقة قيد التشغيل", ja: "省エネがオンです", pt: "Economia de energia ativada", zh: "节能模式已开启", cs: "Spořič energie je zapnutý", es: "Modo ahorro activado", de: "Energiesparmodus ist aktiv", fr: "Économiseur d’énergie activé", tr: "Enerji tasarrufu açık", tw: "省電模式已開啟", ko: "에너지 절약 모드 켜짐", uk: "Увімкнено енергозбереження", pl: "Oszczędzanie energii jest włączone").into(),
        State::Plan => t!("Только со сбалансированной схемой", "Only with a Balanced plan", ar: "فقط مع خطة «متوازن»", ja: "バランス プランでのみ使用可能", pt: "Só com um plano Equilibrado", zh: "仅适用于平衡计划", cs: "Jen s vyváženým plánem", es: "Solo con un plan Equilibrado", de: "Nur mit dem Plan „Ausbalanciert“", fr: "Uniquement avec le plan Équilibré", tr: "Yalnızca Dengeli planla", tw: "僅適用於平衡計畫", ko: "균형 조정 전원 관리 옵션에서만", uk: "Лише зі збалансованою схемою", pl: "Tylko w planie Zrównoważonym").into(),
        State::Mode(m) => m.map_or("?", name).into(),
    }
}

/// The modes and the index of the one in force; no modes when none can be chosen.
pub fn choices() -> (Vec<String>, Option<usize>) {
    let State::Mode(m) = state() else { return (vec![], None) };
    (Mode::ALL.map(|m| name(m).to_string()).into(), Mode::ALL.iter().position(|&x| Some(x) == m))
}

/// Applies entry `i` of `choices()`.
pub fn choose(i: usize) -> bool {
    Mode::ALL.get(i).is_some_and(|&m| choosable() && mode::set(m))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_mode_is_offered_only_where_windows_uses_it() {
        let on = Some(Some(Mode::Performance));
        assert_eq!(decide(on, true, false, Some(2)), State::Mode(Some(Mode::Performance)));
        assert_eq!(decide(on, true, false, None), State::Mode(Some(Mode::Performance)));
        assert_eq!(decide(Some(None), true, false, Some(2)), State::Mode(None));
        assert_eq!(decide(on, true, false, Some(1)), State::Plan);
        assert_eq!(decide(on, true, false, Some(0)), State::Plan);
        assert_eq!(decide(on, true, true, Some(1)), State::Saver);
        assert_eq!(decide(on, false, false, Some(2)), State::Missing);
        assert_eq!(decide(None, true, true, Some(2)), State::Missing);
    }
}
