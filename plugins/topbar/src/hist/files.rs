//! Clipboard history: copied files (#3398). A copy made in a file manager carries a list of paths (CF_HDROP); it
//! becomes a card like a text or an image, and pasting it puts the same list back as a copy of those files.
//!
//! Only the paths are kept, in memory, like the rest of the history: no file is read, copied or stored. A cut is
//! kept as a copy: a move replayed from the history later would take the files away from where they are now.
use super::*;
use windows_sys::Win32::UI::Shell::DragQueryFileW;

pub(super) const CF_HDROP: u32 = 15;
/// A longer list is left out of the history, not cut: half a selection pasted later is worse than none.
pub(super) const MAX_FILES: usize = 512;

/// The files on the clipboard, which the caller has open.
pub(super) unsafe fn read() -> Option<Content> {
    let h = GetClipboardData(CF_HDROP);
    if h.is_null() {
        return None;
    }
    let n = DragQueryFileW(h as _, u32::MAX, null_mut(), 0) as usize;
    if n == 0 || n > MAX_FILES {
        return None;
    }
    let files: Vec<String> = (0..n as u32)
        .filter_map(|i| {
            let mut buf = vec![0u16; DragQueryFileW(h as _, i, null_mut(), 0) as usize + 1];
            let got = DragQueryFileW(h as _, i, buf.as_mut_ptr(), buf.len() as u32) as usize;
            (got > 0).then(|| String::from_utf16_lossy(&buf[..got]))
        })
        .collect();
    (!files.is_empty()).then_some(Content::Files(files))
}

/// The list as CF_HDROP wants it: a DROPFILES header (the paths start at byte 20 and are wide) and the paths, each
/// ended by a zero, the list by one more.
pub(super) fn drop_block(files: &[String]) -> Vec<u8> {
    let mut b = Vec::with_capacity(22 + files.iter().map(|f| f.len() * 2 + 2).sum::<usize>());
    b.extend(20u32.to_le_bytes()); // pFiles
    b.extend([0u8; 12]); // pt, fNC: no drop point
    b.extend(1u32.to_le_bytes()); // fWide
    for unit in files.iter().flat_map(|f| f.encode_utf16().chain([0])).chain([0]) {
        b.extend(unit.to_le_bytes());
    }
    b
}

/// Puts the files that are still there on the clipboard, as a copy. False when none is left: nothing to paste.
pub(super) unsafe fn set(bar: HWND, files: &[String]) -> bool {
    let there: Vec<String> = files.iter().filter(|f| std::path::Path::new(f).exists()).cloned().collect();
    // "Preferred DropEffect" 1 is DROPEFFECT_COPY: a file manager that finds no effect may take the list for a move
    let (block, copy) = (drop_block(&there), 1u32.to_le_bytes());
    !there.is_empty() && clipboard::set_formats(bar, &[(CF_HDROP, &block[..]), (store::format("Preferred DropEffect"), &copy[..])])
}

fn name(path: &str) -> &str {
    let p = path.trim_end_matches(['\\', '/']);
    p.rsplit(['\\', '/']).next().filter(|n| !n.is_empty() && !n.ends_with(':')).unwrap_or(path)
}

/// The card's first line: the file's name, and how many more there are.
pub(super) fn title(files: &[String]) -> String {
    let first = files.first().map_or("", |f| name(f));
    match files.len().saturating_sub(1) {
        0 => first.to_string(),
        more => winrust_common::tf!("{} и ещё {}", "{} and {} more", ar: "{} و{} أخرى", ja: "{} ほか {} 件", pt: "{} e mais {}", zh: "{} 等另外 {} 项", es: "{} y {} más", de: "{} und {} weitere", fr: "{} et {} de plus", tr: "{} ve {} öğe daha", tw: "{} 和另外 {} 個", uk: "{} і ще {}", first, more),
    }
}

/// The card's second line: the folder the first file is in.
pub(super) fn folder(files: &[String]) -> &str {
    let Some(first) = files.first() else { return "" };
    let p = first.trim_end_matches(['\\', '/']);
    p.strip_suffix(name(first)).map_or("", |dir| if dir.len() > 3 { dir.trim_end_matches(['\\', '/']) } else { dir })
}

/// Is none of the files there any more? A card with one left still pastes that one, so it is not dim. Asked while
/// painting: only of the first few, and only of a drive letter's path (a share that is away answers late).
pub(super) fn gone(files: &[String]) -> bool {
    let local = |f: &&String| f.as_bytes().get(1) == Some(&b':');
    !files.is_empty() && files.iter().take(8).all(|f| local(&f) && !std::path::Path::new(f).exists())
}

/// A search finds a file card by any part of any of its paths.
pub(super) fn has(files: &[String], needle: &str) -> bool {
    files.iter().any(|f| f.to_lowercase().contains(needle))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn the_drop_block_is_a_header_and_a_double_zero_ended_wide_list() {
        let b = drop_block(&list(&[r"C:\a.txt", r"D:\я.png"]));
        assert_eq!(&b[..4], 20u32.to_le_bytes(), "the paths start right after the header");
        assert_eq!(&b[4..16], [0u8; 12]);
        assert_eq!(&b[16..20], 1u32.to_le_bytes(), "wide characters");
        let units: Vec<u16> = b[20..].chunks(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
        let want: Vec<u16> = r"C:\a.txt".encode_utf16().chain([0]).chain(r"D:\я.png".encode_utf16()).chain([0, 0]).collect();
        assert_eq!(units, want);
        assert_eq!(drop_block(&[]).len(), 22, "an empty list is still ended");
    }

    #[test]
    fn a_card_names_the_first_file_and_counts_the_rest() {
        assert_eq!(title(&list(&[r"C:\Users\me\Report 2026.pdf"])), "Report 2026.pdf");
        assert_eq!(title(&list(&[r"C:\Users\me\Photos\"])), "Photos", "a folder, as some programs write it");
        assert_eq!(title(&list(&[r"C:\"])), r"C:\", "a drive has no other name");
        let many = title(&list(&[r"C:\x\a.txt", r"C:\x\b.txt", r"C:\x\c.txt"]));
        assert!(many.contains("a.txt") && many.contains('2'), "{many}");
        assert_eq!(title(&[]), "");
    }

    #[test]
    fn the_second_line_is_the_folder_of_the_first_file() {
        assert_eq!(folder(&list(&[r"C:\Users\me\Report.pdf", r"D:\other\b.txt"])), r"C:\Users\me");
        assert_eq!(folder(&list(&[r"C:\Report.pdf"])), r"C:\", "the root keeps its slash");
        assert_eq!(folder(&list(&[r"\\server\share\dir\a.txt"])), r"\\server\share\dir");
        assert_eq!(folder(&list(&[r"C:\"])), "");
        assert_eq!(folder(&[]), "");
    }

    #[test]
    fn a_search_looks_in_every_path() {
        let f = list(&[r"C:\Work\Invoices\March.pdf", r"C:\Work\Invoices\April.pdf"]);
        assert!(has(&f, "april") && has(&f, "invoices") && !has(&f, "may"));
    }

    #[test]
    fn only_a_local_file_that_is_missing_is_called_gone() {
        assert!(gone(&list(&[r"C:\WinRust-no-such-folder-3398\x.txt"])));
        assert!(!gone(&list(&[r"\\no-such-server-3398\share\x.txt"])), "a share is not asked while painting");
        assert!(!gone(&[]));
        let here = std::env::current_exe().unwrap().to_string_lossy().into_owned();
        assert!(!gone(std::slice::from_ref(&here)));
        assert!(!gone(&[r"C:\WinRust-no-such-folder-3398\x.txt".to_string(), here]), "one file is left: the card still pastes it");
    }
}
