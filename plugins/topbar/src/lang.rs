//! topbar: lang (split out of main.rs; shares its items through `super::*`).
use super::*;
mod profile;
pub(crate) use profile::{current_name, paint_language};


mod layouts;
mod menu;
mod worker;

pub(crate) use layouts::{layouts, layout_names, CAN_SWITCH, LANG_TRY, OWN_SWITCH, takes_win_space};
#[cfg(test)]
use layouts::{KlidHint, keyboard_tag, klid_hint, layout_short, one_service_each};
pub(crate) use menu::{lang_menu, own_foreground, next_lang, preview_picker};
#[cfg(test)]
use menu::row_to_mark;
pub(crate) use worker::{lang_target, LangRetry, lang_retry, set_lang, init, stop, refresh_lang, lang_ready, sync_poll_rate, LANG_LABEL, SIG, LANG_IDLE_MS};
#[cfg(test)]
use worker::LANG_FAST_MS;
#[cfg(test)]
use worker::{is_chinese, poll_ms};
#[cfg(test)]
use worker::{IMC_GETCONVERSIONMODE, IMC_GETOPENSTATUS, LANG_MISS_LIMIT, LANG_SOURCE, chinese_mode, update_language_label};

#[cfg(test)]
mod tests {
    use super::{KlidHint, keyboard_tag, klid_hint, layout_short};

    #[test]
    fn only_a_chinese_ime_or_a_polled_drag_needs_the_fast_tick() {
        let hkl = |id: usize| super::is_chinese(id as _);
        assert!(hkl(0x0804_0804) && hkl(0x0404_0404) && !hkl(0x0409_0409) && !hkl(0x0411_0411));
        assert_eq!(super::poll_ms(true, false), super::LANG_FAST_MS);
        assert_eq!(super::poll_ms(false, true), super::LANG_FAST_MS);
        assert_eq!(super::poll_ms(false, false), super::LANG_IDLE_MS);
        assert!(super::poll_ms(false, false) > super::LANG_FAST_MS);
    }

    #[test]
    fn klid_hint_uses_layout_half_not_only_language() {
        assert_eq!(klid_hint(0x0409_0409), KlidHint::Direct(0x0409));
        assert_eq!(klid_hint(0x0000_0410), KlidHint::Direct(0x0410));
        // US-International style: device id in the high word carries a Layout Id
        assert_eq!(klid_hint(0xf001_0409), KlidHint::LayoutId(0x0001));
        assert_eq!(klid_hint(0xf00a_0410), KlidHint::LayoutId(0x000a));
        // substituted layout id in HIWORD (e.g. another keyboard under Italian)
        assert_eq!(klid_hint(0x0418_0410), KlidHint::Direct(0x0418));
    }

    #[test]
    fn layout_short_uses_rop_for_romanian_programmers() {
        // primary layout keeps the language tag; variant layouts use the KBD* DLL stem (KBDROPR → ROP)
        assert_eq!(layout_short("00000418", "ROM"), "ROM");
        assert_eq!(layout_short("00020418", "ROM"), "ROP");
        assert_eq!(layout_short("00010418", "ROM"), "ROS");
        assert_eq!(layout_short("00000410", "ITA"), "ITA");
    }

    #[test]
    fn two_keyboards_of_one_language_have_tags_of_their_own() {
        assert_eq!(keyboard_tag("00000409").as_deref(), Some("US"));
        assert_eq!(keyboard_tag("00000809").as_deref(), Some("UK"));
        assert_eq!(keyboard_tag("no such layout"), None);
    }
}

#[test]
fn chinese_ime_mode_follows_conversion() {
    let label = |open, conversion| chinese_mode(|command| match command {
        IMC_GETOPENSTATUS => Some(open),
        IMC_GETCONVERSIONMODE => conversion,
        _ => unreachable!(),
    });
    assert_eq!(label(1, Some(0x401)), Some("中"));
    assert_eq!(label(1, Some(0x400)), Some("英"));
    assert_eq!(label(1, Some(0)), Some("英"));
    assert_eq!(label(0, None), Some("英"));
    assert_eq!(label(1, None), None);
}

#[test]
fn language_label_expires_after_repeated_misses() {
    assert!(update_language_label(&(7, 42, Some("中".into()))));
    for _ in 1..LANG_MISS_LIMIT {
        assert!(!update_language_label(&(7, 42, None)), "a few misses keep the old label");
        assert_eq!(LANG_LABEL.with_borrow(|shown| shown.clone()), "中");
    }
    assert!(update_language_label(&(7, 42, None)), "the last miss expires it");
    assert_eq!(LANG_LABEL.with_borrow(|shown| shown.clone()), "—");
    assert!(update_language_label(&(7, 42, Some("英".into()))), "the next good query restores a label");
    assert_eq!(LANG_LABEL.with_borrow(|shown| shown.clone()), "英");
}

#[test]
fn language_label_keeps_only_its_source_on_timeout() {
    assert!(update_language_label(&(1, 42, Some("中".into()))));
    assert_eq!(LANG_SOURCE.get(), Some((1, 42)));
    assert!(!update_language_label(&(1, 42, None)));
    assert_eq!(LANG_LABEL.with_borrow(|shown| shown.clone()), "中");
    assert!(update_language_label(&(2, 42, None)));
    assert_eq!(LANG_LABEL.with_borrow(|shown| shown.clone()), "—");
    assert_eq!(LANG_SOURCE.get(), None);
    assert!(!update_language_label(&(2, 42, None)));
    assert!(update_language_label(&(1, 43, Some("英".into()))));
    assert!(update_language_label(&(1, 42, None)));
    assert_eq!(LANG_LABEL.with_borrow(|shown| shown.clone()), "—");
}

#[test]
fn win_space_is_ours_only_without_services_sharing_a_layout() {
    let services = |lang| match lang { 0x411 => 1, 0x804 => 2, _ => 0 };
    assert!(one_service_each(&[0x409, 0x809, 0x411], services), "plain keyboards and one Japanese IME");
    assert!(!one_service_each(&[0x409, 0x804], services), "two Chinese IMEs share a layout: Explorer's switcher");
    assert!(one_service_each(&[], services));
}

#[test]
fn win_space_is_left_to_other_programs_with_one_input_method() {
    for (system, own_front, own_switch) in [(false, false, false), (false, true, true), (true, true, false), (true, false, true)] {
        assert!(!takes_win_space(false, system, own_front, own_switch), "nothing to switch to: PowerToys may use the key");
        assert!(takes_win_space(true, system, own_front, own_switch), "two input methods: the bar switches");
    }
    assert!(!takes_win_space(true, true, false, false), "Explorer's own switcher does it");
}

#[test]
fn a_layout_retry_is_cancelled_when_the_editor_changed() {
    use LangRetry::*;
    assert_eq!(lang_retry(10, 20, 5, 5), Done, "the layout changed: nothing to retry");
    assert_eq!(lang_retry(10, 10, 5, 9), Cancel, "another window is in front: do not retry into it");
    assert_eq!(lang_retry(10, 10, 5, 5), Retry, "same window, same layout: retry");
}

#[test]
fn the_open_picker_marks_the_input_method_switched_to() {
    let rows = ["pinyin", "us"];
    assert_eq!(row_to_mark(&rows, &"pinyin", &"us"), Some(1));
    assert_eq!(row_to_mark(&rows, &"us", &"pinyin"), Some(0));
    assert_eq!(row_to_mark(&rows, &"us", &"us"), None, "nothing was switched: the mark stays");
    assert_eq!(row_to_mark(&rows, &"us", &"french"), None, "added after the menu opened: it has no row");
}
