//! Clipboard history search (#3397): typing with the panel open leaves the texts that contain what was typed.
//!
//! The panel never has the focus, so the letters come from the keyboard hook like its arrow keys do (the emoji
//! picker's way), and the app that will get the paste keeps the caret. Nothing is stored: the search is over what
//! is in memory and is gone with the panel.
use super::*;

/// Longer than anyone types to find a copy; the header has room for about this much.
pub(super) const MAX_QUERY: usize = 48;

/// Does the card stay while `needle` (lowercase already) is searched for? An image has no text to find; files have their paths.
fn matches(e: &Entry, needle: &str) -> bool {
    match &e.content {
        Content::Text(s) => s.to_lowercase().contains(needle),
        Content::Image { .. } => false,
        Content::Files(f) => files::has(f, needle),
    }
}

/// The places in the history of the cards the panel shows: all of them, or those the search leaves.
pub(super) fn visible(v: &[Entry], query: &str) -> Vec<usize> {
    let needle = query.trim().to_lowercase();
    (0..v.len()).filter(|&i| needle.is_empty() || matches(&v[i], &needle)).collect()
}

/// One typed character: 8 is Backspace. Returns whether the search changed.
pub(super) fn typed(query: &mut String, c: char) -> bool {
    match c {
        '\u{8}' => query.pop().is_some(),
        c if c.is_control() => false,
        ' ' if query.is_empty() => false, // nothing starts with a space, and a lone one would hide the images for nothing
        c if query.chars().count() < MAX_QUERY => {
            query.push(c);
            true
        }
        _ => false,
    }
}

/// A key press seen by the keyboard hook while the panel is open: true when the panel took it. AltGr is Ctrl+Alt and
/// types a character; Ctrl or Alt alone is a shortcut of the app behind the panel, and stays that.
pub unsafe fn hook_key(vk: u16, scan: u16) -> bool {
    let down = |k: u16| GetAsyncKeyState(k as i32) < 0;
    let (ctrl, lalt, ralt) = (down(VK_CONTROL), down(VK_LMENU), down(VK_RMENU));
    let altgr = ctrl && ralt && !lalt;
    wants_key(vk) && (altgr || !(ctrl || lalt || ralt)) && forward_key(vk, scan, down(VK_SHIFT), altgr)
}

/// The keys the open panel takes from the app behind it: its navigation keys, and what types into the search.
fn wants_key(vk: u16) -> bool {
    matches!(
        vk,
        VK_UP | VK_DOWN | VK_HOME | VK_END | VK_PRIOR | VK_NEXT | VK_RETURN | VK_DELETE | VK_ESCAPE | VK_BACK | VK_SPACE
            | 0x30..=0x39 | 0x41..=0x5A | 0x60..=0x6F | 0xBA..=0xC0 | 0xDB..=0xDF | 0xE2
    )
}

/// A key as the hook posts it in `KEY`'s lParam: the scan code, then Shift and AltGr.
pub(super) fn pack(scan: u16, shift: bool, altgr: bool) -> isize {
    scan as isize | (shift as isize) << 16 | (altgr as isize) << 17
}

pub(super) fn unpack(lp: isize) -> (u16, bool, bool) {
    (lp as u16, lp >> 16 & 1 != 0, lp >> 17 & 1 != 0)
}

/// What the key types in the layout of the window the paste goes to. The keyboard state is not touched (0x4), so
/// a dead key pressed for that window is still its own.
pub(super) unsafe fn chars(target: HWND, vk: u16, lp: isize) -> Vec<char> {
    let (scan, shift, altgr) = unpack(lp);
    let mut ks = [0u8; 256];
    if shift {
        ks[VK_SHIFT as usize] = 0x80;
    }
    if altgr {
        (ks[VK_CONTROL as usize], ks[VK_MENU as usize], ks[VK_RMENU as usize]) = (0x80, 0x80, 0x80);
    }
    if GetKeyState(VK_CAPITAL as i32) & 1 != 0 {
        ks[VK_CAPITAL as usize] = 1;
    }
    let thread = if !target.is_null() && IsWindow(target) != 0 { GetWindowThreadProcessId(target, null_mut()) } else { 0 };
    let mut buf = [0u16; 8];
    let n = ToUnicodeEx(vk as u32, scan as u32, ks.as_ptr(), buf.as_mut_ptr(), buf.len() as i32, 0x4, GetKeyboardLayout(thread));
    if n > 0 { char::decode_utf16(buf[..n as usize].iter().copied()).filter_map(Result::ok).collect() } else { Vec::new() }
}

/// The cards on show, in their order, and nothing else of the history.
pub(super) fn with_view<R>(f: impl FnOnce(&[&Entry]) -> R) -> R {
    let shown = PANEL.with_borrow(|p| p.as_ref().map(|s| s.shown.clone()));
    HIST.with_borrow(|v| {
        let view: Vec<&Entry> = match &shown {
            Some(ix) => ix.iter().filter_map(|&i| v.get(i)).collect(),
            None => v.iter().collect(),
        };
        f(&view)
    })
}

/// The place in the history of the card at this place in the panel.
pub(super) fn real(pos: usize) -> Option<usize> {
    PANEL.with_borrow(|p| p.as_ref()?.shown.get(pos).copied())
}

/// Looks again which cards the search leaves: after a key, and after the history changed.
pub(super) fn refilter() {
    HIST.with_borrow(|v| {
        PANEL.with_borrow_mut(|p| {
            if let Some(st) = p.as_mut() {
                st.shown = visible(v, &st.query);
            }
        })
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn history() -> Vec<Entry> {
        let text = |s: &str, order| Entry { content: Content::Text(s.into()), pinned: false, protected: false, order };
        let image = Entry { content: Content::Image { dib: Packed::new(vec![1; 64]), thumb: Vec::new(), w: 4, h: 4 }, pinned: false, protected: false, order: 2 };
        vec![text("https://example.com/Report", 4), text("second LINE\nwith a tab\tin it", 3), image, text("Ünïcode Straße", 1)]
    }

    #[test]
    fn nothing_typed_shows_every_card() {
        let v = history();
        assert_eq!(visible(&v, ""), [0, 1, 2, 3]);
        assert_eq!(visible(&v, "   "), [0, 1, 2, 3], "spaces alone search for nothing");
        assert!(visible(&[], "x").is_empty());
    }

    #[test]
    fn a_search_leaves_the_texts_that_have_it_in_their_order() {
        let v = history();
        assert_eq!(visible(&v, "report"), [0], "the case does not matter");
        assert_eq!(visible(&v, "LINE"), [1]);
        assert_eq!(visible(&v, "e"), [0, 1, 3], "the order of the history stays, and an image has no text to find");
        assert_eq!(visible(&v, "a tab"), [1], "a space inside the search is part of it");
        assert_eq!(visible(&v, "STRASSE"), Vec::<usize>::new(), "no folding of ß into ss: what is typed is what is looked for");
        assert_eq!(visible(&v, "ünï"), [3]);
        assert!(visible(&v, "nowhere").is_empty());
    }

    #[test]
    fn typing_builds_the_search_and_backspace_takes_it_back() {
        let mut q = String::new();
        assert!(!typed(&mut q, ' '), "a leading space is no search");
        assert!(!typed(&mut q, '\u{8}'), "nothing to take back");
        assert!(typed(&mut q, 'a') && typed(&mut q, ' ') && typed(&mut q, 'é'));
        assert_eq!(q, "a é");
        assert!(!typed(&mut q, '\r') && !typed(&mut q, '\u{1b}'), "Enter and Esc are keys of the panel, not text");
        assert!(typed(&mut q, '\u{8}'));
        assert_eq!(q, "a ");
        let mut long = "x".repeat(MAX_QUERY);
        assert!(!typed(&mut long, 'y'));
        assert_eq!(long.chars().count(), MAX_QUERY);
    }

    #[test]
    fn the_panel_takes_letters_and_its_own_keys_only() {
        for vk in [VK_UP, VK_DOWN, VK_RETURN, VK_ESCAPE, VK_DELETE, VK_BACK, VK_SPACE, b'A' as u16, b'Z' as u16, b'0' as u16, 0x60, 0xBA] {
            assert!(wants_key(vk), "{vk:#x}");
        }
        // Tab, the function keys, the modifiers and Print Screen belong to the app behind the panel or to the bar
        for vk in [VK_TAB, VK_F4, VK_SHIFT, VK_CONTROL, VK_MENU, VK_LWIN, VK_SNAPSHOT, VK_LEFT, VK_RIGHT] {
            assert!(!wants_key(vk), "{vk:#x}");
        }
    }

    #[test]
    fn a_key_keeps_its_scan_code_and_modifiers_on_the_way_to_the_panel() {
        for (scan, shift, altgr) in [(0x1E, false, false), (0x10, true, false), (0x03, false, true), (0xFFFF, true, true)] {
            assert_eq!(unpack(pack(scan, shift, altgr)), (scan, shift, altgr));
        }
    }
}
