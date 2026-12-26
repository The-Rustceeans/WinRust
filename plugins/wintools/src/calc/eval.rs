use super::{num::Num, units::Units};
use winrust_common::t;

pub(super) const FUNCS: [&str; 10] = ["sqrt", "asin", "acos", "atan", "sin", "cos", "tan", "abs", "log", "ln"];
pub(super) const WORDS: [&str; 6] = ["exp", "pi", "xor", "and", "or", "e"];

/// Operators by rising precedence: or, xor, and, shifts, then + -, * /, ^, functions. Trigonometry is in degrees or radians (`num::RADIANS`).
/// None = bad expression or no finite result.
#[cfg(test)]
pub fn eval(s: &str) -> Option<f64> { calc(s).map(|n| n.v) }

pub fn calc(s: &str) -> Option<Num> { calc_with(s, winrust_common::numbers::decimal_comma()) }

pub(super) fn calc_with(s: &str, decimal_comma: bool) -> Option<Num> {
    let s = winrust_common::numbers::points(s, decimal_comma).replace('×', "*").replace('÷', "/").replace('−', "-");
    let s: Vec<char> = s.chars().filter(|c| !c.is_whitespace()).collect();
    if s.len() > 1000 {
        return None; // also bounds the recursion below
    }
    let mut p = Parser { s, i: 0, depth: 0 };
    let v = p.or()?;
    (p.i == p.s.len() && v.v.is_finite()).then_some(v)
}

fn factor_follows(rest: &[char]) -> bool { // 2(3+4), 2π, 3sqrt(16): no sign is needed before a bracket, a constant or a function
    matches!(rest.first(), Some('(' | '√' | 'π' | 'e')) || FUNCS.iter().chain(&["pi"]).any(|w| w.chars().eq(rest.iter().take(w.len()).copied()))
}

struct Parser {
    s: Vec<char>,
    i: usize,
    depth: u32,
}

impl Parser {
    fn eat(&mut self, word: &str) -> bool {
        let n = word.chars().count();
        let hit = self.s.len() >= self.i + n && self.s[self.i..self.i + n].iter().copied().eq(word.chars());
        if hit {
            self.i += n;
        }
        hit
    }
    fn or(&mut self) -> Option<Num> {
        let mut v = self.xor()?;
        while self.eat("or") || self.eat("|") {
            v = (v.bits()? | self.xor()?.bits()?).into();
        }
        Some(v)
    }
    fn xor(&mut self) -> Option<Num> {
        let mut v = self.and()?;
        while self.eat("xor") {
            v = (v.bits()? ^ self.and()?.bits()?).into();
        }
        Some(v)
    }
    fn and(&mut self) -> Option<Num> {
        let mut v = self.shift()?;
        while self.eat("and") || self.eat("&") {
            v = (v.bits()? & self.shift()?.bits()?).into();
        }
        Some(v)
    }
    fn shift(&mut self) -> Option<Num> {
        let mut v = self.sum()?;
        loop {
            let left = self.eat("<<");
            if !left && !self.eat(">>") {
                return Some(v);
            }
            let (a, n) = (v.bits()?, self.sum()?.bits().filter(|n| (0..64).contains(n))?);
            v = Num::from(if left { a << n } else { a >> n });
            v.bits()?; // more than 64 bits
        }
    }
    fn sum(&mut self) -> Option<Num> {
        let mut v = self.product()?;
        loop {
            let plus = self.eat("+");
            if !plus && !self.eat("-") {
                return Some(v);
            }
            let r = match winrust_common::numbers::percent_term(&self.s[self.i..]) {
                Some((p, n)) => {
                    self.i += n;
                    v.mul(p.into()).div(100.0.into())
                }
                None => self.product()?,
            };
            v = if plus { v.add(r) } else { v.sub(r) };
        }
    }
    fn product(&mut self) -> Option<Num> {
        let mut v = self.unary()?;
        loop {
            if self.eat("*") {
                v = v.mul(self.unary()?);
            } else if self.eat("/") {
                v = v.div(self.unary()?);
            } else if self.eat("mod") {
                v = v.rem(self.unary()?);
            } else if factor_follows(&self.s[self.i..]) {
                v = v.mul(self.power()?);
            } else {
                return Some(v);
            }
        }
    }
    fn unary(&mut self) -> Option<Num> {
        self.depth += 1;
        if self.depth > 100 {
            return None; // a pasted wall of brackets must not overflow the stack
        }
        let v = if self.eat("-") {
            let x = self.unary()?;
            Num::from(0).sub(x)
        } else if self.eat("+") {
            self.unary()?
        } else if self.eat("~") {
            let x = self.unary()?.bits()?;
            // from 2^63 up the number fills all 64 bits: so does its opposite
            u64::try_from(x).ok().filter(|_| x > i64::MAX as i128).map_or(!x, |u| (!u).into()).into()
        } else {
            self.power()?
        };
        self.depth -= 1;
        Some(v)
    }
    fn power(&mut self) -> Option<Num> {
        let mut v = self.atom()?;
        loop {
            if self.eat("%") {
                v = v.div(100.0.into());
            } else if self.eat("!") {
                let n = v.bits().filter(|n| (0..=170).contains(n))?;
                v = (1..=n).fold(1.into(), |v, i| v.mul(i.into()));
            } else {
                break;
            }
        }
        if self.eat("^") {
            v = v.pow(self.unary()?);
        }
        Some(v)
    }
    /// Brackets end a function's argument: in "sin(30)^2" the power belongs to the sine, not to the angle.
    fn argument(&mut self) -> Option<Num> {
        if self.s.get(self.i) == Some(&'(') { self.atom() } else { self.unary() }
    }
    fn atom(&mut self) -> Option<Num> {
        for f in FUNCS {
            if self.eat(f) {
                let arg = self.argument()?;
                if f == "abs" {
                    return Some(arg.abs());
                }
                let x = arg.v;
                return Some(match f {
                    "sqrt" => x.sqrt(),
                    // whole multiples of 180, or of π, come out as exactly zero
                    "sin" => round(super::num::angle(x).sin()),
                    "cos" => round(super::num::angle(x).cos()),
                    "tan" if round(super::num::angle(x).cos()) == 0.0 => return None,
                    "tan" => round(super::num::angle(x).tan()),
                    "asin" => super::num::shown(x.asin()),
                    "acos" => super::num::shown(x.acos()),
                    "atan" => super::num::shown(x.atan()),
                    "log" => x.log10(),
                    _ => x.ln(),
                }.into());
            }
        }
        if self.eat("√") {
            return Some(self.argument()?.v.sqrt().into());
        }
        if self.eat("exp") {
            return Some(self.argument()?.v.exp().into());
        }
        if self.eat("pi") || self.eat("π") {
            return Some(std::f64::consts::PI.into());
        }
        if self.eat("e") {
            return Some(std::f64::consts::E.into());
        }
        if self.eat("(") {
            let v = self.or()?;
            return (self.eat(")") || self.i == self.s.len()).then_some(v); // the last brackets may be left open: sqrt(9
        }
        for (prefix, radix) in [("0x", 16), ("0b", 2), ("0o", 8)] {
            if self.eat(prefix) {
                let start = self.i;
                // "0xffand1": the a of "and" is not a hex digit
                while self.s.get(self.i).is_some_and(|c| c.is_digit(radix)) && !self.s[self.i..].starts_with(&['a', 'n', 'd']) {
                    self.i += 1;
                }
                return u64::from_str_radix(&self.s[start..self.i].iter().collect::<String>(), radix).ok().map(|v| i128::from(v).into());
            }
        }
        let start = self.i;
        while self.s.get(self.i).is_some_and(|c| c.is_ascii_digit() || *c == '.') {
            self.i += 1;
        }
        let s: String = self.s[start..self.i].iter().collect();
        s.parse::<i128>().map(Num::from).ok().or_else(|| s.parse::<f64>().map(Num::from).ok())
    }
}

pub(super) fn round(v: f64) -> f64 {
    (v * 1e14).round() / 1e14
}

/// What may stand in the field: digits, operators, the words the buttons write and, for programmers, hex literals.
pub fn clean(s: &str, programmer: bool) -> String {
    let mut out = String::new();
    let mut run = String::new();
    let flush = |run: &mut String, out: &mut String| {
        let mut rest = run.as_str();
        while !rest.is_empty() {
            let word = FUNCS.iter().chain(&WORDS).chain(&["mod"]).find(|w| rest.starts_with(**w));
            let first = rest.chars().next().unwrap();
            if let Some(w) = word {
                out.push_str(w);
                rest = &rest[w.len()..];
                continue;
            }
            if programmer && "abcdefxoABCDEF".contains(first) {
                out.push(first.to_ascii_lowercase());
            }
            rest = &rest[first.len_utf8()..];
        }
        run.clear();
    };
    for c in s.chars() {
        if c.is_ascii_alphabetic() {
            run.push(c);
            continue;
        }
        flush(&mut run, &mut out);
        if c.is_ascii_digit() || " .,+-*/^%()!&|~<>√×÷−π".contains(c) {
            out.push(c);
        }
    }
    flush(&mut run, &mut out);
    out
}

/// The categories with their units. Temperature is handled apart.
pub(super) fn categories() -> Vec<(&'static str, Units)> {
    let first: [(&'static str, Units); 6] = [
        (t!("Длина", "Length", ar: "الطول", ja: "長さ", pt: "Comprimento", zh: "长度", cs: "Délka", ko: "길이", tw: "長度", uk: "Довжина", es: "Longitud", fr: "Longueur", de: "Länge", tr: "Uzunluk", pl: "Długość"), &[("mm", 0.001), ("cm", 0.01), ("m", 1.0), ("km", 1000.0), ("in", 0.0254), ("ft", 0.3048), ("yd", 0.9144), ("mi", 1609.344)]),
        (t!("Масса", "Mass", ar: "الكتلة", ja: "質量", pt: "Massa", zh: "质量", cs: "Hmotnost", ko: "질량", tw: "質量", uk: "Маса", es: "Masa", fr: "Masse", de: "Masse", tr: "Kütle", pl: "Masa"), &[("g", 0.001), ("kg", 1.0), ("t", 1000.0), ("oz", 0.028349523125), ("lb", 0.45359237)]),
        (t!("Данные", "Data", ar: "البيانات", ja: "データ", pt: "Dados", zh: "数据", cs: "Data", ar: "البيانات", ko: "데이터", tw: "資料", uk: "Дані", es: "Datos", fr: "Données", de: "Daten", tr: "Veri", pl: "Dane"), &[("bit", 0.125), ("B", 1.0), ("KB", 1024.0), ("MB", 1048576.0), ("GB", 1073741824.0), ("TB", 1099511627776.0)]),
        (t!("Скорость", "Speed", ar: "السرعة", ja: "速度", pt: "Velocidade", zh: "速度", cs: "Rychlost", ko: "속도", tw: "速度", uk: "Швидкість", es: "Velocidad", fr: "Vitesse", de: "Geschwindigkeit", tr: "Hız", pl: "Szybkość"), &[("m/s", 1.0), ("km/h", 1.0 / 3.6), ("mph", 0.44704), ("knot", 1852.0 / 3600.0)]),
        (t!("Площадь", "Area", ar: "المساحة", ja: "面積", pt: "Área", zh: "面积", cs: "Plocha", ko: "넓이", tw: "面積", uk: "Площа", es: "Área", fr: "Surface", de: "Fläche", tr: "Alan", pl: "Powierzchnia"), &[("cm²", 0.0001), ("m²", 1.0), ("ha", 10000.0), ("km²", 1e6), ("ft²", 0.09290304), ("acre", 4046.8564224)]),
        (t!("Температура", "Temperature", ar: "درجة الحرارة", ja: "温度", pt: "Temperatura", zh: "温度", cs: "Teplota", ko: "온도", tw: "溫度", uk: "Температура", es: "Temperatura", fr: "Température", de: "Temperatur", tr: "Sıcaklık", pl: "Temperatura"), &[("°C", 0.0), ("°F", 1.0), ("K", 2.0)]),
    ];
    first.into_iter().chain(super::units::more()).collect()
}

pub fn convert(category: usize, v: f64, from: usize, to: usize) -> f64 {
    let units = categories()[category].1;
    if category == 5 {
        let c = match from {
            0 => v,
            1 => (v - 32.0) / 1.8,
            _ => v - 273.15,
        };
        return match to {
            0 => c,
            1 => c * 1.8 + 32.0,
            _ => c + 273.15,
        };
    }
    v * units[from].1 / units[to].1
}

