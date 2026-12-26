//! rust-explorer: "Recent files" of the left pane (#1747): the files Windows itself noted as opened last, shown the way
//! search hits are. The shortcuts of the user's Recent folder say which; reading them and their targets is a worker's job.

use super::*;
use winrust_common::reg;

const MOST: usize = 100;

/// Files for the list on screen, unless the user went on; `done` = no more to come.
pub(crate) struct Recent { request: u32, rows: Vec<Row>, done: bool }

pub(crate) fn recent_label() -> &'static str { t!("Недавние файлы", "Recent files", ar: "الملفات الأخيرة", ja: "最近使ったファイル", pt: "Arquivos recentes", zh: "最近使用的文件", es: "Archivos recientes", de: "Zuletzt verwendete Dateien", fr: "Fichiers récents", tr: "Son kullanılan dosyalar", tw: "最近使用的檔案", ko: "최근 파일", uk: "Нещодавні файли", pl: "Ostatnie pliki") }
/// What the date column means here.
pub(crate) fn opened_label() -> &'static str { t!("Дата открытия", "Last opened", ar: "آخر فتح", ja: "最後に開いた日時", pt: "Última abertura", zh: "上次打开时间", es: "Última apertura", de: "Zuletzt geöffnet", fr: "Dernière ouverture", tr: "Son açılma", tw: "上次開啟時間", ko: "마지막으로 연 날짜", uk: "Дата відкриття", pl: "Ostatnio otwarte") }

/// Windows may show recent items: its privacy switch ("Show recently opened items in Start, Jump Lists and File Explorer"),
/// File Explorer's own "Show recently used files" and the policy against keeping them.
pub(crate) fn recent_allowed() -> bool {
    const EXPLORER: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer";
    let policy = |root: &str| reg::get_dword(&format!(r"{root}\Software\Microsoft\Windows\CurrentVersion\Policies\Explorer"), "NoRecentDocsHistory");
    allowed_by(reg::get_dword(&format!(r"{EXPLORER}\Advanced"), "Start_TrackDocs"), reg::get_dword(EXPLORER, "ShowRecent"), [policy("HKCU"), policy("HKLM")])
}

fn allowed_by(track: Option<u32>, show: Option<u32>, no_history: [Option<u32>; 2]) -> bool {
    track != Some(0) && show != Some(0) && no_history.iter().all(|p| p.unwrap_or(0) == 0)
}

/// Shows the recent files in this tab; the folder it was in stays behind them, as with a search.
pub(crate) fn show_recent(h: HWND) {
    if !recent_allowed() { return ui::nav_refresh(); } // switched off since the pane was filled: the row goes
    if in_zip() || sh::is_portable(&cur_dir()) { load(h, THIS_PC.into()); } // there every row is taken for a part of the archive or phone
    let (request, hw) = (wm::NETWORK_NAV.bump(), h as isize);
    SORT_COL.store(1, Relaxed); // newest first; a folder brings its own order back
    SORT_ASC.store(false, Relaxed);
    show_rows(h, Vec::new(), true);
    std::thread::spawn(move || {
        sh::init();
        let post = |rows, done| _ = wm::ROWS.post(hw, Answer::Recent(Recent { request, rows, done }));
        // a network that does not answer holds up its own files only
        let (far, near): (Vec<_>, Vec<_>) = targets().into_iter().partition(|(p, _)| remote(p));
        let mut found = existing(near);
        if !far.is_empty() {
            post(rows_from(found.clone()), false);
            if !wm::NETWORK_NAV.is_live(request) { return; }
            found.extend(existing(far));
        }
        post(rows_from(found), true);
    });
}

pub(crate) fn recent_answered(h: HWND, r: Recent) {
    if !wm::NETWORK_NAV.is_live(r.request) || !ui::recent() { return; }
    let (mut rows, picked) = (r.rows, selected().2);
    sort_rows(&mut rows, SORT_COL.load(Relaxed), SORT_ASC.load(Relaxed), None);
    show_rows(h, rows, !r.done);
    unsafe { select_paths(&picked) };
}

fn show_rows(h: HWND, rows: Vec<Row>, live: bool) {
    prepare_search_list(h, ui::RECENT, rows, recent_label(), "", live);
    ui::place_edit(ST.with_borrow(|st| st.tab));
    ui::nav_dirty(); // the pane highlights where we are
}

/// Where the shortcuts of the Recent folder point and when each was written: Windows does that whenever the file is opened.
fn targets() -> Vec<(PathBuf, u64)> {
    let Some(entries) = sh::known_dir(&windows::Win32::UI::Shell::FOLDERID_Recent).and_then(|d| fs::read_dir(d).ok()) else { return vec![] };
    let found = entries.flatten().filter_map(|e| Some((link_path(&e.path())?, e.metadata().ok()?.last_write_time()))).collect();
    newest_of_each(found)
}

/// Each file once, by its latest opening; the newest first.
fn newest_of_each(mut found: Vec<(PathBuf, u64)>) -> Vec<(PathBuf, u64)> {
    let mut seen = std::collections::HashSet::new();
    found.sort_by_key(|f| std::cmp::Reverse(f.1));
    found.retain(|(p, _)| seen.insert(p.to_string_lossy().to_lowercase()));
    found
}

/// `p` is on another computer: asking Windows about it can wait for minutes when that one is offline.
pub(crate) fn remote(p: &Path) -> bool {
    let root: PathBuf = p.components().take(2).collect();
    p.to_string_lossy().starts_with(r"\\") || unsafe { windows_sys::Win32::Storage::FileSystem::GetDriveTypeW(w(&root.to_string_lossy()).as_ptr()) } == 4 // DRIVE_REMOTE
}

/// The files that are still there, with their size. Folders are left out.
fn existing(found: Vec<(PathBuf, u64)>) -> Vec<(PathBuf, u64, u64)> {
    found.into_iter().filter_map(|(p, opened)| fs::metadata(&p).ok().filter(|m| m.is_file()).map(|m| (p, opened, m.len()))).take(MOST).collect()
}

fn rows_from(mut found: Vec<(PathBuf, u64, u64)>) -> Vec<Row> {
    found.sort_by_key(|f| std::cmp::Reverse(f.1));
    found.truncate(MOST);
    found.into_iter().map(|(p, time, size)| Row { display_date: None, name: p.to_string_lossy().into_owned(), dir: false, size, time, icon: -1, thumb: -2, hdr: false, grp: -1 }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_windows_switch_can_turn_recent_files_off() {
        assert!(allowed_by(None, None, [None, None])); // a fresh Windows has none of them
        assert!(allowed_by(Some(1), Some(1), [Some(0), None]));
        assert!(!allowed_by(Some(0), None, [None, None]));
        assert!(!allowed_by(None, Some(0), [None, None]));
        assert!(!allowed_by(None, None, [Some(1), None]));
        assert!(!allowed_by(None, None, [None, Some(1)]));
    }

    #[test]
    fn the_window_is_called_recent_files_and_not_a_search() {
        for live in [true, false] { assert_eq!(search_title(ui::RECENT, 2, recent_label(), "", live), recent_label()); }
        assert!(search_title("a", 2, "", "", false).contains('2'));
    }

    #[test]
    fn a_file_comes_once_by_its_latest_opening() {
        let f = |p: &str, t: u64| (PathBuf::from(p), t);
        let got = newest_of_each(vec![f(r"C:\a.txt", 5), f(r"C:\b.txt", 7), f(r"c:\A.TXT", 9)]);
        assert_eq!(got, vec![f(r"c:\A.TXT", 9), f(r"C:\b.txt", 7)]);
    }

    #[test]
    fn only_files_that_are_there_become_rows_newest_first() {
        let d = env::temp_dir().join(format!("rx-recent-{}", std::process::id()));
        fs::create_dir_all(d.join("folder")).unwrap();
        fs::write(d.join("old.txt"), "abc").unwrap();
        fs::write(d.join("new.txt"), "").unwrap();
        let rows = rows_from(existing(vec![(d.join("old.txt"), 1), (d.join("gone.txt"), 9), (d.join("folder"), 8), (d.join("new.txt"), 2)]));
        fs::remove_dir_all(&d).unwrap();
        let got: Vec<_> = rows.iter().map(|r| (Path::new(&r.name).file_name().unwrap().to_str().unwrap(), r.time, r.size)).collect();
        assert_eq!(got, vec![("new.txt", 2, 0), ("old.txt", 1, 3)]);
    }
}
