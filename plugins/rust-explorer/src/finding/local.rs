use super::*;

pub(super) fn local_search_note(q: &str, cut: bool, flipped: bool) -> String {
    let mut more = if flipped {
        tf!(" для «{}»", " for \u{201C}{}\u{201D}", ar: " لـ“{}”", ja: "「{}」として", pt: " para \u{201C}{}\u{201D}", zh: "（按「{}」）", es: " para «{}»", de: " für „{}“", fr: " pour « {} »", tr: "  “{}” için", tw: "（依「{}」）", uk: " для «{}»", it: " per “{}”", flip_layout(q))
    } else {
        String::new()
    };
    if cut {
        more += t!(", остановлено: уточните запрос", ", stopped early: narrow the search", ar: "، توقف مبكرًا: ضيّق البحث", ja: "、中断: 検索範囲を狭めてください", pt: ", interrompido: refine a pesquisa", zh: "，已提前停止：请缩小搜索范围", es: ", se detuvo antes: afina la búsqueda", de: ", vorzeitig beendet: Suche eingrenzen", fr: ", arrêtée prématurément : affinez la recherche", tr: " , erken durduruldu: aramayı daralt", tw: "，已提前停止：請縮小搜尋範圍", uk: ", зупинено: уточніть запит", it: ", interrotta in anticipo: restringi la ricerca");
    }
    more
}

/// The same keys typed in the other layout (QWERTY <-> ЙЦУКЕН): "сфкпщ" -> "cargo", "ljrevtyns" -> "документы".
pub(crate) fn flip_layout(q: &str) -> String {
    let en: Vec<char> = "qwertyuiop[]asdfghjkl;'zxcvbnm,.`QWERTYUIOP{}ASDFGHJKL:\"ZXCVBNM<>~".chars().collect();
    let ru: Vec<char> = "йцукенгшщзхъфывапролджэячсмитьбюёЙЦУКЕНГШЩЗХЪФЫВАПРОЛДЖЭЯЧСМИТЬБЮЁ".chars().collect();
    q.chars().map(|c| en.iter().position(|&x| x == c).map(|i| ru[i]).or_else(|| ru.iter().position(|&x| x == c).map(|i| en[i])).unwrap_or(c)).collect()
}

/// True when the search text asks for wildcard matching: `*` (any run of characters) or `?` (one character).
pub(super) fn has_wildcards(q: &str) -> bool {
    q.contains(['*', '?'])
}

/// Case-insensitive wildcard match for file names: `*` is any run of characters (also none), `?` is exactly one
/// character; every other character is literal. Used when the search text has `*` or `?`, like Windows search.
struct Wildcard {
    pattern: Vec<char>,
    name: Vec<char>,
}

impl Wildcard {
    fn new(pattern: &str) -> Self {
        Self { pattern: pattern.chars().flat_map(char::to_lowercase).collect(), name: Vec::new() }
    }

    fn matches(&mut self, name: &str) -> bool {
        self.name.clear();
        self.name.extend(name.chars().flat_map(char::to_lowercase));
        matches_chars(&self.name, &self.pattern)
    }
}

/// Whether a file name matches the lowercase search text, as `walk_local_search` decides it.
pub(super) fn matcher(q: &str) -> impl FnMut(&str) -> bool {
    let mut wildcard = has_wildcards(q).then(|| Wildcard::new(q));
    move |name| match &mut wildcard { Some(w) => w.matches(name), None => name.to_lowercase().contains(q) }
}

#[cfg(test)]
pub(super) fn wildcard_match(name: &str, pattern: &str) -> bool {
    Wildcard::new(pattern).matches(name)
}

#[test]
fn wildcard_reuses_buffer_across_different_length_names() {
    let mut wildcard = Wildcard::new("*??.TXT");
    assert!(wildcard.matches("long-name.txt"));
    assert!(!wildcard.matches("\u{97f3}.txt"));
    assert!(wildcard.matches("\u{130}.txt")); // lowercase expands to i and a combining dot
    assert!(!wildcard.matches("a.txt"));
}

fn matches_chars(n: &[char], p: &[char]) -> bool {
    let (mut ni, mut pi) = (0usize, 0usize);
    let mut star: Option<usize> = None; // the last `*` seen, to retry the rest from the next character
    let mut mark = 0usize;
    while ni < n.len() {
        if pi < p.len() && (p[pi] == '?' || p[pi] == n[ni]) {
            ni += 1;
            pi += 1;
        } else if pi < p.len() && p[pi] == '*' {
            star = Some(pi);
            mark = ni;
            pi += 1;
        } else if let Some(s) = star {
            pi = s + 1;
            mark += 1;
            ni = mark;
        } else {
            return false;
        }
    }
    while pi < p.len() && p[pi] == '*' { pi += 1; }
    pi == p.len()
}

/// The name of the entry a walk is on, in buffers kept across entries: a file that matches nothing costs no allocation
/// when its name is ASCII, and one (the lowered copy) otherwise.
#[derive(Default)]
struct EntryName {
    name: String,
    lower: String,
}

impl EntryName {
    /// Decodes `raw` (UTF-16, no terminator) like `String::from_utf16_lossy`.
    fn set(&mut self, raw: &[u16]) {
        self.name.clear();
        self.name.extend(char::decode_utf16(raw.iter().copied()).map(|c| c.unwrap_or(char::REPLACEMENT_CHARACTER)));
    }

    /// The name as `str::to_lowercase` gives it. Only ASCII is lowered in place: other scripts keep the full rules
    /// (a final Greek sigma, a dotted capital I).
    fn lowered(&mut self) -> std::borrow::Cow<'_, str> {
        if !self.name.is_ascii() { return self.name.to_lowercase().into(); }
        self.lower.clear();
        self.lower.push_str(&self.name);
        self.lower.make_ascii_lowercase();
        self.lower.as_str().into()
    }
}

/// Breadth-first search using `FindFirstFileExW` (`FindExInfoBasic`, `FIND_FIRST_EX_LARGE_FETCH` with fallback to `0`)
/// so deep trees and SMB network shares need zero extra `fs::metadata` round-trips per hit.
/// Streams primary hits through `on_batch` and returns `(layout_flipped_fallback_if_primary_empty, cut, used_flipped)`.
pub(super) fn walk_local_search(
    dir: &Path,
    q: &str,
    max_hits: usize,
    max_ms: Option<u128>,
    cancelled: impl Fn() -> bool,
    mut on_batch: impl FnMut(Vec<Row>),
) -> (Vec<Row>, bool, bool) {
    use windows_sys::Win32::{Foundation::{HANDLE, INVALID_HANDLE_VALUE}, Storage::FileSystem::*};
    struct Search(HANDLE);
    impl Drop for Search {
        fn drop(&mut self) { unsafe { FindClose(self.0) }; }
    }
    const FIND_FIRST_EX_LARGE_FETCH: u32 = 2;
    let q_low = q.to_lowercase();
    let mut wildcard = has_wildcards(&q_low).then(|| Wildcard::new(&q_low));
    let alt = flip_layout(&q_low);
    let t0 = std::time::Instant::now();
    let mut last_flush = t0;
    let mut batch = Vec::new();
    let mut other = Vec::new();
    let mut hits = 0usize;
    let mut cut = false;
    let mut queue = std::collections::VecDeque::from(if this_pc(dir) { crate::recycle::drives().into_iter().map(PathBuf::from).collect() } else { vec![dir.to_path_buf()] }); // This PC is no folder on a disk
    let mut data: WIN32_FIND_DATAW = unsafe { std::mem::zeroed() };
    let mut entry = EntryName::default();
    'walk: while let Some(d) = queue.pop_front() {
        if cancelled() { break; }
        if in_recycle_bin(&d.to_string_lossy()) { continue; }
        if max_ms.is_some_and(|ms| t0.elapsed().as_millis() > ms) { cut = true; break; }
        let pat = find_pattern_wide(&d);
        let mut h = unsafe { FindFirstFileExW(pat.as_ptr(), FindExInfoBasic, &mut data as *mut _ as _, FindExSearchNameMatch, ptr::null(), FIND_FIRST_EX_LARGE_FETCH) };
        if h == INVALID_HANDLE_VALUE {
            h = unsafe { FindFirstFileExW(pat.as_ptr(), FindExInfoBasic, &mut data as *mut _ as _, FindExSearchNameMatch, ptr::null(), 0) };
        }
        if h == INVALID_HANDLE_VALUE { continue; }
        let search = Search(h);
        loop {
            if cancelled() { break 'walk; }
            if hits >= max_hits || max_ms.is_some_and(|ms| t0.elapsed().as_millis() > ms) {
                cut = true;
                break 'walk;
            }
            let raw_name = data.cFileName.split(|&c| c == 0).next().unwrap_or(&[]);
            if raw_name != [b'.' as u16] && raw_name != [b'.' as u16, b'.' as u16] && !raw_name.is_empty() {
                entry.set(raw_name);
                let is_dir = (data.dwFileAttributes & FILE_ATTRIBUTE_DIRECTORY) != 0;
                let recycle = is_dir && entry.name.eq_ignore_ascii_case("$Recycle.Bin");
                if is_dir && !recycle && (data.dwFileAttributes & FILE_ATTRIBUTE_REPARSE_POINT) == 0 {
                    queue.push_back(d.join(<std::ffi::OsString as std::os::windows::ffi::OsStringExt>::from_wide(raw_name)));
                }
                if recycle {
                    if unsafe { FindNextFileW(search.0, &mut data) } == 0 { break; }
                    continue;
                }
                let (matched, fallback) = if let Some(pattern) = &mut wildcard {
                    (pattern.matches(&entry.name), false)
                } else {
                    let lower = entry.lowered();
                    let primary = lower.contains(&q_low);
                    let flipped = !primary && hits == 0 && alt != q_low && other.len() < max_hits && lower.contains(&alt);
                    (primary, flipped)
                };
                // the full path is built for hits only: most entries of a walk match nothing
                let make_row = || {
                    let size = if is_dir { SIZE_UNKNOWN } else { (u64::from(data.nFileSizeHigh) << 32) | u64::from(data.nFileSizeLow) };
                    let time = (u64::from(data.ftLastWriteTime.dwHighDateTime) << 32) | u64::from(data.ftLastWriteTime.dwLowDateTime);
                    Row { display_date: None, name: crate::exact::show_name(d.join(<std::ffi::OsString as std::os::windows::ffi::OsStringExt>::from_wide(raw_name)).as_os_str()), dir: is_dir, size, time, icon: -1, thumb: -2, hdr: false, grp: -1 }
                };
                if matched {
                    batch.push(make_row());
                    hits += 1;
                    if batch.len() >= 16 || last_flush.elapsed().as_millis() >= 150 {
                        on_batch(std::mem::take(&mut batch));
                        last_flush = std::time::Instant::now();
                    }
                } else if fallback {
                    other.push(make_row());
                }
            }
            if unsafe { FindNextFileW(search.0, &mut data) } == 0 { break; }
        }
    }
    if !batch.is_empty() {
        on_batch(batch);
    }
    if hits == 0 && !other.is_empty() {
        (other, cut, true)
    } else {
        (Vec::new(), cut, false)
    }
}

/// Files and folders under `dir` whose name contains `q` (any case), as rows with absolute names.
/// Synchronous wrapper kept for unit tests; interactive searches stream in the background via `start_local_search`.
#[cfg(test)]
pub(crate) fn local_search(dir: &Path, q: &str) -> (Vec<Row>, bool, bool) {
    let mut out = Vec::new();
    let (fallback, cut, flipped) = walk_local_search(dir, q, 500, Some(1500), || false, |batch| out.extend(batch));
    if flipped { (fallback, cut, true) } else { (out, cut, false) }
}

/// Wide `\\?\\` path for the file APIs (local drives): deep subfolders pass the MAX_PATH limit. Forward slashes
/// become backslashes.
pub(super) fn wide_path(p: &Path) -> Vec<u16> {
    use std::os::windows::ffi::OsStrExt;
    let mut out = Vec::new();
    if matches!(p.components().next(), Some(std::path::Component::Prefix(k)) if matches!(k.kind(), std::path::Prefix::Disk(_))) {
        out.extend(r"\\?\".encode_utf16());
    }
    out.extend(p.as_os_str().encode_wide().map(|c| if c == b'/' as u16 { b'\\' as u16 } else { c }));
    out
}

/// A folder a walk can enter: it exists and is not a reparse point (a junction, a cloud placeholder, a symlink).
pub(super) fn walkable(p: &Path) -> bool {
    use std::os::windows::fs::MetadataExt;
    fs::symlink_metadata(p).is_ok_and(|m| m.file_attributes() & windows_sys::Win32::Storage::FileSystem::FILE_ATTRIBUTE_REPARSE_POINT == 0)
}

/// What reading one directory gave: the bytes of its own files and the wide paths of its subfolders.
pub(super) enum Listed { Ok(u64, Vec<Vec<u16>>), Unreadable, Cancelled }

/// Reads one directory (`dir`: wide path, no trailing separator). `budget` lets a walker yield to the other threads
/// every 32 directories. `FIND_FIRST_EX_LARGE_FETCH` asks for a big read buffer: far fewer system calls on folders
/// with many entries. None of the subfolders is a reparse point: those are skipped.
pub(super) fn scan_dir(dir: &[u16], budget: &mut usize, stale: &impl Fn() -> bool) -> Listed {
    use windows_sys::Win32::{Foundation::{HANDLE, INVALID_HANDLE_VALUE}, Storage::FileSystem::*};
    struct Search(HANDLE);
    impl Drop for Search {
        fn drop(&mut self) { unsafe { FindClose(self.0) }; }
    }
    const SEP: u16 = b'\\' as u16;
    const DOT: u16 = b'.' as u16;
    if *budget == 0 {
        std::thread::yield_now();
        *budget = 32;
    }
    *budget -= 1;
    if stale() { return Listed::Cancelled; }
    let mut pattern = Vec::with_capacity(dir.len() + 3);
    pattern.extend_from_slice(dir);
    pattern.extend([SEP, b'*' as u16, 0]);
    let mut data: WIN32_FIND_DATAW = unsafe { std::mem::zeroed() };
    let h = unsafe { FindFirstFileExW(pattern.as_ptr(), FindExInfoBasic, &mut data as *mut _ as _, FindExSearchNameMatch, std::ptr::null(), FIND_FIRST_EX_LARGE_FETCH) };
    if h == INVALID_HANDLE_VALUE { return if stale() { Listed::Cancelled } else { Listed::Unreadable }; }
    let search = Search(h); // drop the search handle even on cancellation
    let (mut bytes, mut subs) = (0u64, Vec::new());
    loop {
        if stale() { return Listed::Cancelled; }
        let a = data.dwFileAttributes;
        if a & FILE_ATTRIBUTE_REPARSE_POINT == 0 {
            if a & FILE_ATTRIBUTE_DIRECTORY == 0 {
                bytes = bytes.saturating_add((u64::from(data.nFileSizeHigh) << 32) | u64::from(data.nFileSizeLow));
            } else if let Some(name) = data.cFileName.split(|&c| c == 0).next() {
                if name != [DOT] && name != [DOT, DOT] {
                    let mut child = Vec::with_capacity(dir.len() + 1 + name.len());
                    child.extend_from_slice(dir);
                    child.push(SEP);
                    child.extend_from_slice(name);
                    subs.push(child);
                }
            }
        }
        if unsafe { FindNextFileW(search.0, &mut data) } == 0 { break; }
    }
    Listed::Ok(bytes, subs)
}

// Separate from GEN so same-folder refreshes do not abort and restart active walks.

#[cfg(test)]
mod entry_name_tests {
    use super::*;

    #[test]
    fn entry_name_decodes_and_lowers_like_the_owned_conversions() {
        let mut entry = EntryName::default();
        let names: [&[u16]; 6] = [
            &[0x52, 0x65, 0x70, 0x6f, 0x72, 0x74, 0x2e, 0x50, 0x44, 0x46], // Report.PDF
            &[0x41],                                                       // a short name after a long one reuses the buffer
            &[0x39f, 0x394, 0x39f, 0x3a3, 0x2e, 0x54, 0x58, 0x54],         // ΟΔΟΣ.TXT: the sigma lowers to its final form
            &[0x130, 0x53, 0x54],                                          // İST: the dotted I lowers to two characters
            &[0x424, 0x43e, 0x442, 0x43e, 0x20, 0x31],                     // Фото 1
            &[0xd800, 0x41, 0xdc00],                                       // unpaired surrogates become U+FFFD
        ];
        for raw in names {
            let owned = String::from_utf16_lossy(raw);
            entry.set(raw);
            assert_eq!(entry.name, owned);
            assert_eq!(entry.lowered(), owned.to_lowercase());
        }
    }
}
