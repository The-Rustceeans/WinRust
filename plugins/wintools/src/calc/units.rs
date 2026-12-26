//! The categories of the converter that need nothing but a size per unit, after those in `eval::categories`.
use winrust_common::t;

/// (name, size in the base unit)
pub(super) type Units = &'static [(&'static str, f64)];

pub(super) fn more() -> [(&'static str, Units); 6] {
    [
        (t!("Объём", "Volume", ja: "体積", pt: "Volume", zh: "体积", tw: "體積", ar: "الحجم", uk: "Об'єм", es: "Volumen", fr: "Volume", de: "Volumen", tr: "Hacim", it: "Volume"), &[("ml", 0.001), ("l", 1.0), ("m³", 1000.0), ("tsp (US)", 0.00492892159375), ("fl oz (US)", 0.0295735295625), ("cup (US)", 0.2365882365), ("pt (US)", 0.473176473), ("gal (US)", 3.785411784), ("gal (UK)", 4.54609)]),
        (t!("Время", "Time", ja: "時間", pt: "Tempo", zh: "时间", tw: "時間", ar: "الوقت", uk: "Час", es: "Tiempo", fr: "Temps", de: "Zeit", tr: "Zaman", it: "Ora"), &[("s", 1.0), ("min", 60.0), ("h", 3600.0), ("d", 86400.0), ("wk", 604800.0), ("ms", 0.001)]),
        (t!("Энергия", "Energy", ja: "エネルギー", pt: "Energia", zh: "能量", tw: "能量", ar: "الطاقة", uk: "Енергія", es: "Energía", fr: "Énergie", de: "Energie", tr: "Enerji", it: "Energia"), &[("kJ", 1000.0), ("kcal", 4184.0), ("J", 1.0), ("cal", 4.184), ("Wh", 3600.0), ("kWh", 3.6e6), ("BTU", 1055.05585262)]),
        (t!("Мощность", "Power", ja: "仕事率", pt: "Potência", zh: "功率", tw: "功率", ar: "القدرة", uk: "Потужність", es: "Potencia", fr: "Puissance", de: "Leistung", tr: "Güç", it: "Alimentazione"), &[("kW", 1000.0), ("PS", 735.49875), ("hp", 745.6998715822702), ("W", 1.0)]),
        (t!("Давление", "Pressure", ja: "圧力", pt: "Pressão", zh: "压强", tw: "壓力", ar: "الضغط", uk: "Тиск", es: "Presión", fr: "Pression", de: "Druck", tr: "Basınç", it: "Pressione"), &[("bar", 1e5), ("psi", 6894.757293168361), ("hPa", 100.0), ("kPa", 1000.0), ("Pa", 1.0), ("atm", 101325.0), ("mmHg", 133.322387415)]),
        (t!("Угол", "Angle", ja: "角度", pt: "Ângulo", zh: "角度", tw: "角度", ar: "الزاوية", uk: "Кут", es: "Ángulo", fr: "Angle", de: "Winkel", tr: "Açı", it: "Angolo"), &[("°", 1.0), ("rad", 180.0 / std::f64::consts::PI), ("gon", 0.9)]),
    ]
}
