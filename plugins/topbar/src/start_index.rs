//! Locale-primary first-letter index for Start's All list.
//!
//! On Latin-bridge systems (English, Chinese, Japanese, Korean and other Latin-script locales) everything reasonably
//! expressible as a Latin initial shares `# A–Z`: accented Latin folds to its base letter, Chinese reads pinyin,
//! Japanese kana and Korean syllables use romanised initials, and tested Cyrillic/Greek transliterations may join.
//! Anything without a reliable reading/transliteration is `#`, never a random letter. Native Cyrillic/Greek systems
//! keep their own alphabet. These functions are pure when given an explicit locale; only `compare_apps` asks Windows
//! for the current user locale.

use std::cmp::Ordering;
use std::sync::OnceLock;
use pinyin::ToPinyinMulti;

const LATIN: &[&str] = &["#", "A", "B", "C", "D", "E", "F", "G", "H", "I", "J", "K", "L", "M", "N", "O", "P", "Q", "R", "S", "T", "U", "V", "W", "X", "Y", "Z"];
const CYRILLIC_RU: &[&str] = &["#", "А", "Б", "В", "Г", "Д", "Е", "Ё", "Ж", "З", "И", "Й", "К", "Л", "М", "Н", "О", "П", "Р", "С", "Т", "У", "Ф", "Х", "Ц", "Ч", "Ш", "Щ", "Ъ", "Ы", "Ь", "Э", "Ю", "Я"];
const CYRILLIC_UK: &[&str] = &["#", "А", "Б", "В", "Г", "Ґ", "Д", "Е", "Є", "Ж", "З", "И", "І", "Ї", "Й", "К", "Л", "М", "Н", "О", "П", "Р", "С", "Т", "У", "Ф", "Х", "Ц", "Ч", "Ш", "Щ", "Ь", "Ю", "Я"];
const GREEK: &[&str] = &["#", "Α", "Β", "Γ", "Δ", "Ε", "Ζ", "Η", "Θ", "Ι", "Κ", "Λ", "Μ", "Ν", "Ξ", "Ο", "Π", "Ρ", "Σ", "Τ", "Υ", "Φ", "Χ", "Ψ", "Ω"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind { Latin, Cyrillic, Greek }

#[derive(Clone, Copy, Debug)]
struct Profile { kind: Kind, lang: &'static str }

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct IndexKey {
    pub(crate) bucket: String,
    pub(crate) rank: usize,
    pub(crate) sort_key: String,
}

fn lang_code(locale: &str) -> String { locale.split(['-', '_']).next().unwrap_or("en").to_ascii_lowercase() }

fn profile_for(locale: &str) -> Profile {
    let lang = lang_code(locale);
    let kind = match lang.as_str() {
        "ru" | "uk" | "bg" | "be" | "sr" | "mk" | "kk" | "ky" | "tg" | "mn" => Kind::Cyrillic,
        "el" => Kind::Greek,
        _ => Kind::Latin,
    };
    // Small static table: the profile is consulted repeatedly during one app-list sort.
    let lang = match lang.as_str() {
        "ru" => "ru", "uk" => "uk", "ja" => "ja", "ko" => "ko", "zh" => "zh", "el" => "el", _ => "other",
    };
    Profile { kind, lang }
}

fn system_locale() -> &'static str {
    static LOCALE: OnceLock<String> = OnceLock::new();
    LOCALE.get_or_init(|| unsafe {
        let mut buf = [0u16; 85];
        let n = windows_sys::Win32::Globalization::GetUserDefaultLocaleName(buf.as_mut_ptr(), buf.len() as i32);
        if n <= 1 { "en-US".to_string() } else { String::from_utf16_lossy(&buf[..n as usize - 1]) }
    })
}

/// The base A–Z bucket of an extended Latin letter, or None for non-Latin characters.
fn latin_base(c: char) -> Option<char> {
    let u = c.to_uppercase().next()?;
    if u.is_ascii_uppercase() { return Some(u); }
    Some(match u {
        'À' | 'Á' | 'Â' | 'Ã' | 'Ä' | 'Å' | 'Ā' | 'Ă' | 'Ą' | 'Ǎ' | 'Ǟ' | 'Ǡ' | 'Ǻ' | 'Ȁ' | 'Ȃ' | 'Ȧ' | 'Ạ' | 'Ả' | 'Ấ' | 'Ầ' | 'Ẩ' | 'Ẫ' | 'Ậ' | 'Ắ' | 'Ằ' | 'Ẳ' | 'Ẵ' | 'Ặ' | 'Æ' | 'Ǣ' | 'Ǽ' => 'A',
        'Ç' | 'Ć' | 'Ĉ' | 'Ċ' | 'Č' | 'Ƈ' | 'Ȼ' => 'C',
        'Ð' | 'Ď' | 'Đ' | 'Ɖ' | 'Ɗ' | 'Ƌ' | 'Ǆ' | 'ǅ' => 'D',
        'È' | 'É' | 'Ê' | 'Ë' | 'Ē' | 'Ĕ' | 'Ė' | 'Ę' | 'Ě' | 'Ȅ' | 'Ȇ' | 'Ȩ' | 'Ẹ' | 'Ẻ' | 'Ẽ' | 'Ế' | 'Ề' | 'Ể' | 'Ễ' | 'Ệ' | 'Ǝ' | 'Ə' => 'E',
        'Ƒ' => 'F',
        'Ĝ' | 'Ğ' | 'Ġ' | 'Ģ' | 'Ǧ' | 'Ǵ' | 'Ǥ' => 'G',
        'Ĥ' | 'Ħ' | 'Ȟ' | 'Ƕ' => 'H',
        'Ì' | 'Í' | 'Î' | 'Ï' | 'Ĩ' | 'Ī' | 'Ĭ' | 'Į' | 'İ' | 'Ǐ' | 'Ȉ' | 'Ȋ' | 'Ỉ' | 'Ị' | 'Ɩ' => 'I',
        'Ĳ' | 'Ĵ' => 'J',
        'Ķ' | 'Ǩ' | 'Ḱ' => 'K',
        'Ĺ' | 'Ļ' | 'Ľ' | 'Ŀ' | 'Ł' | 'Ǉ' | 'ǈ' => 'L',
        'Ñ' | 'Ń' | 'Ņ' | 'Ň' | 'Ŋ' | 'Ǹ' => 'N',
        'Ò' | 'Ó' | 'Ô' | 'Õ' | 'Ö' | 'Ø' | 'Ō' | 'Ŏ' | 'Ő' | 'Ơ' | 'Ǒ' | 'Ǫ' | 'Ǭ' | 'Ȍ' | 'Ȏ' | 'Ȫ' | 'Ȭ' | 'Ȯ' | 'Ȱ' | 'Ọ' | 'Ỏ' | 'Ố' | 'Ồ' | 'Ổ' | 'Ỗ' | 'Ộ' | 'Ớ' | 'Ờ' | 'Ở' | 'Ỡ' | 'Ợ' | 'Œ' | 'Ǿ' => 'O',
        'Ƥ' => 'P',
        'Ɋ' => 'Q',
        'Ŕ' | 'Ŗ' | 'Ř' | 'Ȑ' | 'Ȓ' | 'Ɍ' => 'R',
        'Ś' | 'Ŝ' | 'Ş' | 'Š' | 'Ș' | 'Ƨ' | 'ẞ' => 'S',
        'Ţ' | 'Ť' | 'Ŧ' | 'Ƭ' | 'Ʈ' | 'Ț' | 'Þ' => 'T',
        'Ù' | 'Ú' | 'Û' | 'Ü' | 'Ũ' | 'Ū' | 'Ŭ' | 'Ů' | 'Ű' | 'Ų' | 'Ư' | 'Ǔ' | 'Ǖ' | 'Ǘ' | 'Ǚ' | 'Ǜ' | 'Ȕ' | 'Ȗ' | 'Ụ' | 'Ủ' | 'Ứ' | 'Ừ' | 'Ử' | 'Ữ' | 'Ự' => 'U',
        'Ʋ' => 'V',
        'Ŵ' | 'Ẁ' | 'Ẃ' | 'Ẅ' => 'W',
        'Ý' | 'Ŷ' | 'Ÿ' | 'Ȳ' | 'Ɏ' | 'Ỳ' | 'Ỵ' | 'Ỷ' | 'Ỹ' => 'Y',
        'Ź' | 'Ż' | 'Ž' | 'Ƶ' | 'Ȥ' => 'Z',
        _ => return None,
    })
}

fn is_han(c: char) -> bool {
    matches!(c as u32, 0x3400..=0x4DBF | 0x4E00..=0x9FFF | 0xF900..=0xFAFF | 0x20000..=0x3FFFF)
}

fn is_kana(c: char) -> bool { matches!(c as u32, 0x3041..=0x3096 | 0x30A1..=0x30FA) }
fn is_hangul(c: char) -> bool { matches!(c as u32, 0xAC00..=0xD7A3) }
fn is_cyrillic(c: char) -> bool { matches!(c as u32, 0x0400..=0x052F) }
fn is_greek(c: char) -> bool { matches!(c as u32, 0x0370..=0x03FF) }

fn pinyin_initial(c: char) -> Option<char> {
    let plain = c.to_pinyin_multi()?.into_iter().next()?.plain();
    let first = plain.chars().next()?.to_ascii_uppercase();
    first.is_ascii_uppercase().then_some(first)
}

/// Full primary pinyin reading of the Chinese characters in a display name, keeping Latin letters/digits; enough for
/// comparing names inside the same Latin bucket (e.g. English `WeChat` against `微信` → `weixin`).
fn zh_sort_key(name: &str) -> String {
    let mut out = String::new();
    for c in name.chars() {
        if is_han(c) {
            if let Some(p) = c.to_pinyin_multi().and_then(|readings| readings.into_iter().next()) { out.push_str(p.plain()); }
        } else if c.is_ascii_alphanumeric() {
            out.push(c.to_ascii_lowercase());
        } else if c.is_alphabetic() && !is_kana(c) && !is_hangul(c) && !is_han(c) {
            out.extend(c.to_lowercase());
        }
    }
    if out.is_empty() { name.to_lowercase() } else { out }
}

fn kana_initial(c: char) -> Option<char> {
    let h = if (c as u32) >= 0x30A1 { char::from_u32(c as u32 - 0x60)? } else { c };
    let rows: &[(&str, char)] = &[
        ("あぁ", 'A'), ("いぃゐ", 'I'), ("うぅゔ", 'U'), ("えぇゑ", 'E'), ("おぉ", 'O'),
        ("かきくけこ", 'K'), ("がぎぐげご", 'G'), ("さしすせそ", 'S'), ("ざじずぜぞ", 'Z'),
        ("たちつてとっ", 'T'), ("だでど", 'D'), ("ぢ", 'J'), ("づ", 'Z'),
        ("なにぬねの", 'N'), ("はひへほ", 'H'), ("ふ", 'F'), ("ばびぶべぼ", 'B'), ("ぱぴぷぺぽ", 'P'), ("まみむめも", 'M'),
        ("やゃゆゅよょ", 'Y'), ("らりるれろ", 'R'), ("わゎ", 'W'), ("を", 'O'), ("ん", 'N'),
    ];
    rows.iter().find(|(chars, _)| chars.contains(h)).map(|&(_, b)| b)
}

fn hangul_initial(c: char) -> Option<char> {
    const INITIALS: [char; 19] = ['G', 'G', 'N', 'D', 'D', 'R', 'M', 'B', 'B', 'S', 'S', 'A', 'J', 'J', 'C', 'K', 'T', 'P', 'H'];
    let idx = ((c as u32 - 0xAC00) / (21 * 28)) as usize;
    INITIALS.get(idx).copied()
}

/// Conventional first Latin letter of Cyrillic letters when they appear on a Latin-bridge locale.
fn cyrillic_to_latin(c: char) -> Option<char> {
    let u = c.to_uppercase().next()?;
    Some(match u {
        'А' => 'A', 'Б' => 'B', 'В' => 'V', 'Г' | 'Ґ' => 'G', 'Д' => 'D', 'Е' | 'Э' => 'E', 'Ё' | 'Є' | 'Ї' | 'Й' | 'Ы' | 'Ю' | 'Я' => 'Y',
        'Ж' | 'З' => 'Z', 'И' | 'І' => 'I', 'К' => 'K', 'Л' => 'L', 'М' => 'M', 'Н' => 'N', 'О' => 'O', 'П' => 'P', 'Р' => 'R',
        'С' => 'S', 'Т' => 'T', 'У' => 'U', 'Ў' => 'U', 'Ф' => 'F', 'Х' => 'K', 'Ц' => 'T', 'Ч' => 'C', 'Ш' | 'Щ' => 'S',
        'Ъ' | 'Ь' => '#', _ => return None,
    })
}

fn greek_to_latin(c: char) -> Option<char> {
    let u = c.to_uppercase().next()?;
    Some(match u {
        'Α' | 'Ά' => 'A', 'Β' => 'V', 'Γ' => 'G', 'Δ' => 'D', 'Ε' | 'Έ' => 'E', 'Ζ' => 'Z', 'Η' | 'Ή' | 'Ι' | 'Ί' | 'Ϊ' => 'I',
        'Θ' => 'T', 'Κ' => 'K', 'Λ' => 'L', 'Μ' => 'M', 'Ν' => 'N', 'Ξ' => 'X', 'Ο' | 'Ό' | 'Ω' | 'Ώ' => 'O', 'Π' => 'P',
        'Ρ' => 'R', 'Σ' | 'ς' => 'S', 'Τ' => 'T', 'Υ' | 'Ύ' | 'Ϋ' => 'Y', 'Φ' => 'F', 'Χ' => 'C', 'Ψ' => 'P', _ => return None,
    })
}

fn latin_bridge(first: char, lang: &str) -> Option<char> {
    if let Some(b) = latin_base(first) { return Some(b); }
    if is_han(first) { return if lang == "ja" { None } else { pinyin_initial(first) }; }
    if is_kana(first) { return kana_initial(first); }
    if is_hangul(first) { return hangul_initial(first); }
    if is_cyrillic(first) { return cyrillic_to_latin(first).filter(|c| c.is_ascii_uppercase()); }
    if is_greek(first) { return greek_to_latin(first); }
    None
}

/// Builds the index key from the displayed name under an explicit locale. On the Latin bridge this is one shared
/// alphabet; Russian/Ukrainian and Greek system locales retain their native alphabets.
pub(crate) fn index_key_for(name: &str, locale: &str) -> IndexKey {
    let profile = profile_for(locale);
    let first = name.trim_start().chars().next();
    let (bucket, rank) = match profile.kind {
        Kind::Latin => {
            let letter = first.and_then(|c| latin_bridge(c, profile.lang));
            let bucket = letter.map(String::from).unwrap_or_else(|| "#".to_string());
            let rank = LATIN.iter().position(|&b| b == bucket).unwrap_or(0);
            (bucket, rank)
        }
        Kind::Cyrillic => {
            let table = if profile.lang == "uk" { CYRILLIC_UK } else { CYRILLIC_RU };
            let upper = first.map(|c| c.to_uppercase().next().unwrap_or(c));
            let rank = upper.and_then(|c| table.iter().position(|x| x.starts_with(c))).unwrap_or(0);
            (table[rank].to_string(), rank)
        }
        Kind::Greek => {
            let upper = first.map(|c| if c == 'ς' { 'Σ' } else { c.to_uppercase().next().unwrap_or(c) });
            let rank = upper.and_then(|c| GREEK.iter().position(|x| x.starts_with(c))).unwrap_or(0);
            (GREEK[rank].to_string(), rank)
        }
    };
    let sort_key = if profile.kind == Kind::Latin && first.is_some_and(is_han) && profile.lang != "ja" {
        zh_sort_key(name)
    } else { name.to_lowercase() };
    IndexKey { bucket, rank, sort_key }
}

#[cfg(test)]
pub(crate) fn bucket_for(name: &str, locale: &str) -> String { index_key_for(name, locale).bucket }

fn compare_for(a: &str, b: &str, locale: &str) -> Ordering {
    let (ka, kb) = (index_key_for(a, locale), index_key_for(b, locale));
    ka.rank.cmp(&kb.rank).then_with(|| ka.sort_key.cmp(&kb.sort_key)).then_with(|| a.to_lowercase().cmp(&b.to_lowercase())).then_with(|| a.cmp(b))
}

/// Orders two Start entries for the current Windows user locale. The bucket is primary, then a comparable romanised
/// reading/folded name, then the display spelling for a stable tie-break.
pub(crate) fn compare_names(a: &str, b: &str) -> Ordering { compare_for(a, b, system_locale()) }

#[cfg(test)]
mod tests {
    use super::*;

    fn b(name: &str, locale: &str) -> String { bucket_for(name, locale) }

    #[test]
    fn latin_bridge_folds_accents_and_specials() {
        for (name, want) in [("Edge", "E"), ("Éclair", "E"), ("Öl", "O"), ("Ångström", "A"), ("Ça va", "C"), ("Łódź", "L"), ("Øresund", "O"), ("Straße", "S"), ("ßeta", "S"), ("  Éclair", "E")] {
            assert_eq!(b(name, "en-US"), want, "{name}");
        }
        for name in ["7-Zip", "123云盘", "#Tag", "🚀 Launch", "", "   "] { assert_eq!(b(name, "en-US"), "#", "{name:?}"); }
    }

    #[test]
    fn chinese_and_latin_share_the_pinyin_alphabet() {
        for (name, want) in [("微信", "W"), ("企业微信", "Q"), ("钉钉", "D"), ("飞书", "F"), ("支付宝", "Z")] { assert_eq!(b(name, "zh-CN"), want, "{name}"); }
        assert_eq!(b("企業微信", "zh-TW"), "Q");
        assert!(compare_for("WeChat", "微信", "zh-CN").is_lt(), "romanised wechat sorts before weixin inside W");
        assert!(index_key_for("微信", "zh-CN").sort_key.starts_with("weixin"));
        assert_eq!(compare_for("微信", "alipay", "zh-CN"), Ordering::Greater);
    }

    #[test]
    fn kana_and_hangul_join_latin_without_losing_native_navigation_locales() {
        for (name, want) in [("フォト", "F"), ("カレンダー", "K"), ("メール", "M"), ("あんき", "A"), ("ぎんこう", "G"), ("パソコン", "P"), ("ふね", "F")] { assert_eq!(b(name, "zh-CN"), want, "{name}"); }
        for (name, want) in [("가나다", "G"), ("네이버", "N"), ("카카오톡", "K"), ("다음", "D"), ("까치", "G")] { assert_eq!(b(name, "zh-CN"), want, "{name}"); }
        assert_eq!(b("微信", "zh-CN"), "W");
        assert_eq!(b("Сбербанк", "en-US"), "S"); // tested Latin transliteration on a Latin-bridge system
        assert_eq!(b("Яндекс", "en-US"), "Y");
        assert_eq!(b("Сбербанк", "ru-RU"), "С");
        assert_eq!(b("Музыка", "ru-RU"), "М");
        assert_eq!(b("Visual Studio", "ru-RU"), "#");
        assert_eq!(b("Ελλάδα", "el-GR"), "Ε");
    }

    #[test]
    fn japanese_system_never_pretends_to_know_unanotated_kanji() {
        assert_eq!(b("フォト", "ja-JP"), "F");
        assert_eq!(b("設定", "ja-JP"), "#"); // reading dictionary not bundled yet: explicit fallback, not pinyin guess
        assert_eq!(b("設定", "zh-CN"), "S"); // system-primary reading on Chinese Windows
    }

    #[test]
    fn unknown_scripts_fall_back_to_hash_on_the_latin_bridge() {
        for name in ["مرحبا", "שלום", "สวัสดี", "नमस्ते", "日本語のアプリ"] {
            let locale = if name.contains("日本語") { "ja-JP" } else { "en-US" };
            assert_eq!(b(name, locale), "#", "{name}");
        }
    }

    #[test]
    fn native_order_tables_and_latin_bridge_are_stable() {
        let ru = index_key_for("Ёлка", "ru-RU"); let ya = index_key_for("Яблоко", "ru-RU");
        assert!(ru.rank < ya.rank);
        assert_eq!(index_key_for("Щука", "ru-RU").bucket, "Щ");
        assert_eq!(index_key_for("їжак", "uk-UA").bucket, "Ї");
        let a = index_key_for("Éclair", "fr-FR"); let b = index_key_for("élan", "fr-FR");
        assert_eq!(a.rank, b.rank);
        assert!(a.sort_key < b.sort_key);
    }
}
