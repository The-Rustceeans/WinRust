//! Tabs of RichEdit controls in plain-text mode: many-step undo and redo, find and replace, zoom, font and printing.
mod actions;
mod closed;
mod codec;
mod context;
mod conflict;
mod face;
mod moves;
mod place;
mod print;
mod session;
mod session_store;
mod state;
mod tabs;
mod wrap;

pub use codec::{decode, write_atomic};

use actions::proc;
use session::{enabled as session_enabled, restore_session};
use state::{DOCS, OWNS_SESSION, RESTORING, titles};
use tabs::{hand_over, new_tab, open, switch, tab_of};
use crate::gui::*;
use windows_sys::Win32::System::LibraryLoader::LoadLibraryW;
use std::path::PathBuf;

pub fn run(path: Option<PathBuf>) {
    // "notepad notes.txt": the kept session is reopened from another folder, where the bare name is another file
    let path = path.map(|p| std::path::absolute(&p).unwrap_or(p));
    // the file is already open in a running notepad: that window comes forward on its tab, no second copy of it (#685)
    if path.as_deref().is_some_and(hand_over) {
        return;
    }
    unsafe { LoadLibraryW(w("Msftedit.dll").as_ptr()) };
    let _session_lock = session::claim_session_owner();
    let owns = _session_lock.is_some();
    OWNS_SESSION.set(owns);
    state::FACE.set(face::load());
    wrap::load();
    let h = window("wintools-notepad", "", 860, 600, proc, MAIN, 0);
    let restored = owns && session_enabled() && restore_session();
    if !restored {
        // Keep a failed restore's session.tsv untouched until the user edits, opens or saves.
        RESTORING.set(true);
        new_tab();
        RESTORING.set(false);
    }
    if let Some(p) = path {
        // a new file named on the command line is created on first save
        if p.exists() {
            open(p);
        } else if let Some(i) = restored.then(|| tab_of(&p)).flatten() {
            switch(i);
        } else {
            if restored {
                new_tab();
            }
            DOCS.with_borrow_mut(|d| {
                let i = state::CUR.get();
                d[i].path = Some(p);
            });
            titles();
        }
    }
    let ctrl = |k: u16, id| (true, k, id);
    crate::gui::run(h, &[
        ctrl(b'N' as u16, 1), ctrl(b'O' as u16, 2), ctrl(b'S' as u16, 3), ctrl(b'F' as u16, 6), (false, VK_F3, 7), ctrl(b'G' as u16, 26), (false, VK_F5, 27), ctrl(b'A' as u16, 8), ctrl(b'P' as u16, 9),
        ctrl(b'W' as u16, 10), ctrl(b'H' as u16, 13), ctrl(b'Y' as u16, 12), ctrl(VK_OEM_PLUS, 15), ctrl(VK_OEM_MINUS, 16), ctrl(b'0' as u16, 17), ctrl(VK_TAB, 18),
        ctrl(SHIFT | b'S' as u16, 4), ctrl(SHIFT | b'T' as u16, 29), ctrl(SHIFT | VK_TAB, 20),
    ]);
}


#[cfg(test)]
mod tests {
    use super::codec::{Enc, decode, encode, mostly_lf, nul_preview, place_after, replace_all};
    use super::conflict::{Change, diff};
    use super::place::walk;
    use super::state::Doc;
    use std::path::PathBuf;
    use super::tabs::{norm_key, same_key};

    #[test]
    fn the_status_line_counts_line_ends() {
        let u = |s: &str| s.encode_utf16().collect::<Vec<_>>();
        assert_eq!(walk((0, 0), &u("one long line")), (0, 13)); // however it is wrapped
        assert_eq!(walk((0, 0), &u("a\rbc\r")), (2, 0));
        assert_eq!(walk(walk((0, 0), &u("a\rbc")), &u("de\rf")), (2, 1)); // read in parts
        assert_eq!(walk(walk((0, 0), &u("a\rbc")), &u("de")), (1, 4));
    }

    #[test]
    fn every_encoding_survives_a_round_trip() {
        for e in [Enc::Utf8, Enc::Utf8Bom, Enc::Utf16Le, Enc::Utf16Be] {
            let b = encode("a\r\nб", e).unwrap();
            assert_eq!(decode(&b), Some(("a\r\nб".to_string(), e)));
        }
        assert_eq!(decode(&[0x4d, 0x5a, 0, 0]), None);
    }

    #[test]
    fn a_file_keeps_the_line_end_most_of_its_lines_have() {
        for (s, lf) in [("a\nb\r\nc\nd\n", true), ("a\r\nb\nc\r\n", false), ("a\nb", true), ("a\r\nb", false), ("a\nb\r\n", false), ("a", false)] {
            assert_eq!(mostly_lf(s), lf, "{s:?}");
        }
    }

    #[test]
    fn nul_preview_accepts_text_but_not_binary() {
        for text in [b"Header.\n\0\0tail!\n".as_slice(), b"\xEF\xBB\xBFHeader.\n\0\0tail!\n"] {
            assert_eq!(nul_preview(text).as_deref(), Some("Header.\n\u{2400}\u{2400}tail!\n"));
        }
        for rejected in [b"normal text\n".as_slice(), b"MZ\0\0", b"header\nbad \0\xFF payload", b"header\nbad \0\x01 payload", b"header\nbefore trailing \0", b"Header.\n\0\0tail\n"] {
            assert_eq!(nul_preview(rejected), None);
        }
    }

    #[test]
    fn paths_compare_without_case_slash_prefix_and_trailing_slash() {
        assert_eq!(norm_key(r"C:\Users\Bob\Notes.TXT"), norm_key("c:/users/bob/notes.txt"));
        assert_eq!(norm_key(r"\\?\C:\a\b.txt"), norm_key(r"c:\A\B.txt"));
        assert_eq!(norm_key(r"\\?\UNC\srv\share\f.txt"), norm_key(r"\\SRV\Share\F.txt"));
        assert_ne!(norm_key(r"C:\a\b.txt"), norm_key(r"C:\a\bb.txt"));
    }

    #[test]
    fn one_file_has_one_key_however_it_is_spelled() {
        let p = std::env::temp_dir().join(format!("wr-notepad-key-{}.txt", std::process::id()));
        std::fs::write(&p, "x").unwrap();
        let upper = PathBuf::from(p.to_string_lossy().to_uppercase());
        assert_eq!(same_key(&p), same_key(&upper));
        assert_eq!(same_key(&p), same_key(&p.parent().unwrap().join(".").join(p.file_name().unwrap())));
        let _ = std::fs::remove_file(&p);
        assert_ne!(same_key(&p), same_key(&p.with_extension("md")));
    }

    #[test]
    fn cloning_a_tab_shares_its_disk_bytes_instead_of_copying_them() {
        let bytes = vec![b'x'; 1 << 20];
        let d = Doc { edit: 0, tab: 0, path: None, enc: Enc::Utf8, lf: false, disk: Some(bytes.clone().into()), text_id: 0, base_id: 0 };
        let copy = d.clone();
        assert!(std::rc::Rc::ptr_eq(d.disk.as_ref().unwrap(), copy.disk.as_ref().unwrap()));
        assert_eq!(copy.disk.as_deref(), Some(bytes.as_slice()));
    }

    #[test]
    fn save_does_not_replace_a_file_when_the_disk_snapshot_cannot_be_read() {
        use std::{fs, io, os::windows::fs::OpenOptionsExt};
        use super::codec::{read_before_save, write_atomic};
        let dir = std::env::temp_dir().join(format!("wr-notepad-save-snapshot-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        // The same disk-read guard and atomic writer as save(false), with a Cancel
        // response to the conflict dialog instead of opening an interactive window.
        let save = |path: &std::path::Path| -> io::Result<bool> {
            if read_before_save(path)?.is_some_and(|disk| disk != b"base") {
                return Ok(false);
            }
            write_atomic(path, b"my edit")?;
            Ok(true)
        };
        let unchanged = dir.join("unchanged.txt");
        fs::write(&unchanged, b"base").unwrap();
        let unchanged_result = (save(&unchanged), fs::read(&unchanged).unwrap());
        let changed = dir.join("changed.txt");
        fs::write(&changed, b"external revision").unwrap();
        let changed_result = (save(&changed), fs::read(&changed).unwrap());
        let missing = dir.join("missing.txt");
        let missing_result = (save(&missing), fs::read(&missing).unwrap());
        let mut locked_results = Vec::new();
        for share in [6, 0] {
            let path = dir.join(format!("locked-{share}.txt"));
            fs::write(&path, b"external revision").unwrap();
            let handle = fs::OpenOptions::new().write(true).share_mode(share).open(&path).unwrap();
            let read_error = fs::read(&path).unwrap_err().raw_os_error();
            let result = save(&path);
            drop(handle);
            let after = fs::read(&path).unwrap();
            let retry = save(&path);
            locked_results.push((share, read_error, result, after, retry));
        }
        fs::remove_dir_all(&dir).unwrap();
        assert!(unchanged_result.0.unwrap());
        assert_eq!(unchanged_result.1, b"my edit");
        assert!(!changed_result.0.unwrap());
        assert_eq!(changed_result.1, b"external revision");
        assert!(missing_result.0.unwrap());
        assert_eq!(missing_result.1, b"my edit");
        for (share, read_error, result, after, retry) in locked_results {
            assert_eq!(read_error, Some(32));
            assert_eq!(result.err().and_then(|e| e.raw_os_error()), Some(32), "share mode {share}");
            assert_eq!(after, b"external revision", "share mode {share}");
            assert!(!retry.unwrap()); // once readable, the same external change reaches the conflict check
        }
    }

    #[test]
    fn diff_marks_lines_from_each_side() {
        let show = |a: &str, b: &str| -> Vec<String> {
            diff(a, b)
                .unwrap()
                .iter()
                .map(|(k, l)| {
                    let sign = match k {
                        Change::Same => ' ',
                        Change::Disk => '-',
                        Change::Editor => '+',
                    };
                    format!("{sign} {l}")
                })
                .collect()
        };
        assert_eq!(show("a\nb\nc", "a\nB\nc\nd"), ["  a", "- b", "+ B", "  c", "+ d"]);
        assert_eq!(show("same", "same"), ["  same"]);
        assert_eq!(show("a\nb", "a"), ["  a", "- b"]);
        assert_eq!(diff(&"x\n".repeat(3000), &"y\n".repeat(3000)), None);
    }

    #[test]
    fn replace_reuses_partial_matches_and_keeps_original_byte_boundaries() {
        assert_eq!(replace_all("aaabaaaab", "aab", "X"), ("aXaaX".to_string(), 2));
        assert_eq!(replace_all("🙂Kİki!", "ki", "x"), ("🙂xx!".to_string(), 2));
        assert_eq!(replace_all("aBaBa", "aba", ""), ("Ba".to_string(), 1));
    }

    #[test]
    fn the_caret_keeps_its_place_after_a_replacement() {
        let text = "one two\none two\none";
        assert_eq!(place_after(text, 9, "one", "three"), 11); // after the "o" of the second line's "one"
        assert_eq!(place_after(text, 0, "one", ""), 0);
        assert_eq!(place_after(text, 19, "one", ""), 10);
        assert_eq!(place_after("🙂 a b", 4, "a", "xyz"), 6); // the picture is two units
    }

    #[test]
    fn replaces_every_match_in_any_case() {
        assert_eq!(replace_all("Да да дА!", "да", "нет"), ("нет нет нет!".to_string(), 3));
        assert_eq!(replace_all("aaa", "aa", "b"), ("ba".to_string(), 1));
        assert_eq!(replace_all("abc", "", "x"), ("abc".to_string(), 0));
    }
}
