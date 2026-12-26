//! rust-explorer: search, folder sizes and network drives.
//! (split out of main.rs; shares its items through `super::*`).

mod gone;
mod indexed;
mod local;
mod net;
mod recent;
mod scope;
mod sizes;

use super::*;
use gone::{drop_waiting, show_title};
pub(crate) use gone::{after_job, drop_hits, relist_hits};
use local::{local_search_note, walk_local_search};
#[cfg(test)]
use local::{Listed, scan_dir, wide_path};
#[cfg(test)]
pub(super) use local::{flip_layout, local_search};
pub(super) use net::{clear_shares, map_drive_dialog, net_connect, net_list_shares, shares_of_cached, unc_root_server, unc_server, unc_share};
pub(crate) use recent::{Recent, opened_label, recent_allowed, recent_answered, recent_label, remote, show_recent};
pub(crate) use scope::{SearchScope, drive_of, effective_scope, is_drive_root, next_scope, scope_chip_label, search_hint};
pub(super) use sizes::{AUTO_SIZE_MAX_DIRS, can_calc_folder_sizes, cancel_dir_sizes, dir_size_era, fill_known_sizes, folder_sizes, forget_sizes, remember_size, should_auto_calc_folder_sizes};
#[cfg(test)]
use sizes::{Flight, can_spill, claim_inflight, clear_inflight, dir_count_within_limit, MAX_QUEUED_CHUNKS, SPILL};
#[cfg(test)]
use std::sync::atomic::AtomicUsize;

#[cfg(test)]
use net::connected_folder;
use scope::in_recycle_bin;
#[cfg(test)]
use local::wildcard_match;

static SEARCH_LIVE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub(crate) fn search_live() -> bool {
    SEARCH_LIVE.load(Relaxed)
}

pub(crate) fn clear_search_live() {
    SEARCH_LIVE.store(false, Relaxed);
}

pub(super) struct SearchStep {
    pub era: u32,
    pub q: String,
    pub where_: String,
    pub rows: Vec<Row>,
    pub done: bool,
    pub cut: bool,
    pub flipped: bool,
}

/// Builds a null-terminated UTF-16 `\*` search pattern for `FindFirstFileExW`, adding `\\?\` or `\\?\UNC\`
/// so deep folders and SMB network shares work without MAX_PATH limits while displayed paths remain plain.
pub(crate) fn find_pattern_wide(dir: &Path) -> Vec<u16> {
    let raw = dir.to_string_lossy().replace('/', "\\");
    let trimmed = raw.trim_end_matches('\\');
    let base = if trimmed.starts_with(r"\\?\") || trimmed.starts_with(r"\\.\") {
        trimmed.to_string()
    } else if let Some(rest) = trimmed.strip_prefix(r"\\") {
        format!(r"\\?\UNC\{rest}")
    } else if drive_of(dir).is_some() {
        format!(r"\\?\{trimmed}")
    } else {
        trimmed.to_string()
    };
    w(&format!(r"{base}\*"))
}

fn search_title(q: &str, n: usize, where_: &str, more: &str, live: bool) -> String {
    if q == ui::RECENT { return recent_label().into(); } // shown like hits, but nobody searched
    if live {
        if n == 0 {
            tf!("поиск: {} - выполняется…{}", "search: {} - searching…{}", ar: "بحث: {} - جارٍ البحث…{}", ja: "検索: {} - 検索中…{}", pt: "pesquisa: {} - procurando…{}", zh: "搜索：{} - 正在搜索…{}", es: "búsqueda: {} - buscando…{}", de: "Suche: {} - wird gesucht…{}", fr: "recherche : {} — recherche en cours…{}", tr: "arama: {} - aranıyor…{}", tw: "搜尋：{} - 搜尋中…{}", ko: "검색: {} - 검색 중…{}", uk: "пошук: {} - триває…{}", it: "ricerca: {} - ricerca in corso…{}", q, where_)
        } else {
            tf!("поиск: {} - выполняется… ({}){}", "search: {} - searching… ({} hits){}", ar: "بحث: {} - جارٍ البحث… ({} نتيجة){}", ja: "検索: {} - 検索中… ({} 件){}", pt: "pesquisa: {} - procurando… ({} resultados){}", zh: "搜索：{} - 正在搜索… ({} 个结果){}", es: "búsqueda: {} - buscando… ({} resultados){}", de: "Suche: {} - wird gesucht… ({} Treffer){}", fr: "recherche : {} — recherche en cours… ({} résultats){}", tr: "arama: {} - aranıyor… ({} sonuç){}", tw: "搜尋：{} - 搜尋中… ({} 個結果){}", ko: "검색: {} - 검색 중… ({}개){}", uk: "пошук: {} - триває… ({} збігів){}", it: "ricerca: {} - ricerca in corso… ({} risultati){}", q, n, where_)
        }
    } else if n == 0 {
        tf!("поиск: {} - ничего не найдено{}{}", "search: {} - nothing{}{}", ar: "بحث: {} - لا شيء{}{}", ja: "検索: {} - 見つかりません{}{}", pt: "pesquisa: {} - nada encontrado{}{}", zh: "搜索：{} - 无结果{}{}", es: "búsqueda: {} - nada{}{}", de: "Suche: {} - nichts gefunden{}{}", fr: "recherche : {} — aucun résultat{}{}", tr: "arama: {} - sonuç yok{}{}", tw: "搜尋：{} - 找不到結果{}{}", uk: "пошук: {} - нічого не знайдено{}{}", it: "ricerca: {} - nessun risultato{}{}", q, where_, more)
    } else {
        tf!("поиск: {} - совпадений: {}{}{}", "search: {} - {} hits{}{}", ar: "بحث: {} - {} نتيجة{}{}", ja: "検索: {} - {} 件{}{}", pt: "pesquisa: {} - {} resultados{}{}", zh: "搜索：{} - {} 个结果{}{}", es: "búsqueda: {} - {} resultados{}{}", de: "Suche: {} - {} Treffer{}{}", fr: "recherche : {} — {} résultats{}{}", tr: "arama: {} - {} sonuç{}{}", tw: "搜尋：{} - {} 個結果{}{}", uk: "пошук: {} - збігів: {}{}{}", it: "ricerca: {} - {} risultati{}{}", q, n, where_, more)
    }
}

fn prepare_search_list(h: HWND, q: &str, rows: Vec<Row>, where_: &str, more: &str, live: bool) {
    SEARCH_LIVE.store(live, Relaxed);
    ui::set_search(Some(q.to_string()));
    drop_waiting(None);
    show_title(h, q, rows.len(), where_, more, live);
    unsafe { InvalidateRect(ST.with_borrow(|st| st.tab), ptr::null(), 0) };
    // search hits are a flat list on the virtual list, also when the folder behind them is grouped in the icon view
    if ST.with_borrow(|st| st.grouped_icons) {
        sync_group_state();
        let (main_list, glist) = ST.with_borrow(|st| (st.main_list, st.glist));
        unsafe {
            ShowWindow(glist, SW_HIDE);
            ShowWindow(main_list, SW_SHOW);
            if GetFocus() == glist { SetFocus(main_list); }
        }
    }
    reset_thumbs(); // before the rows change, as in load()
    cancel_dir_sizes();
    let n = rows.len();
    let list = ST.with_borrow_mut(|st| {
        if st.grouped_icons { st.list = st.main_list; st.grouped_icons = false; st.hidden = Vec::new(); }
        st.rows = rows;
        st.list
    });
    list_view(list, false);
    unsafe { ui::measure_columns(list, false) };

    put(list, LVM_DELETEALLITEMS, 0, 0);
    put(list, LVM_SETITEMCOUNT, n, 0);
    unsafe { InvalidateRect(list, ptr::null(), 1) };
    details::refresh();
}

fn start_local_search(h: HWND, root: PathBuf, q: String, where_: String) {
    prepare_search_list(h, &q, Vec::new(), &where_, "", true);
    let era = wm::LISTING.current();
    let hw = h as isize;
    std::thread::spawn(move || {
        let send = |step: SearchStep| { let _ = wm::SEARCH.post(hw, step); };
        const MOST: usize = 2000;
        let gone = || !wm::LISTING.is_live(era);
        let found = |rows| send(SearchStep { era, q: q.clone(), where_: where_.clone(), rows, done: false, cut: false, flipped: false });
        let (given, end) = indexed::search_folder(&root, &q, MOST, gone, found);
        let new = |mut rows: Vec<Row>| {
            rows.retain(|r| !given.contains(&r.name.to_lowercase()));
            if !rows.is_empty() { found(rows); }
        };
        let (fallback, cut, flipped) = end.unwrap_or_else(|| walk_local_search(&root, &q, MOST, None, gone, new));
        if wm::LISTING.is_live(era) {
            send(SearchStep { era, q, where_, rows: fallback, done: true, cut, flipped });
        }
    });
}

pub(super) fn on_search_step(h: HWND, step: SearchStep) {
    if !wm::LISTING.is_live(step.era) {
        return;
    }
    let (list, n, first) = ST.with_borrow_mut(|st| {
        let first = st.rows.is_empty() && !step.rows.is_empty();
        if !step.rows.is_empty() {
            st.rows.extend(step.rows);
        }
        (st.list, st.rows.len(), first)
    });
    const LVSICF_NOSCROLL: isize = 0x0002;
    put(list, LVM_SETITEMCOUNT, n, LVSICF_NOSCROLL);
    // the columns were measured while the list was still empty
    if first || step.done { unsafe { ui::measure_columns(list, true) }; }
    if step.done {
        SEARCH_LIVE.store(false, Relaxed);
        let more = local_search_note(&step.q, step.cut, step.flipped);
        show_title(h, &step.q, n, &step.where_, &more, false);
        unsafe { InvalidateRect(list, ptr::null(), 1) };
        drop_waiting(Some(h));
    } else {
        show_title(h, &step.q, n, &step.where_, "", true);
    }
}

/// Fills the list with search hits scoped to the current folder, current drive, or every drive.
/// Everything is found on workers: whole drives by the `rust-search` service, a folder by the service too and,
/// unless it has all names there, by a walk that streams in the rest.
/// Never call with ST borrowed.
pub(super) fn search(h: HWND, q: &str) {
    let request = wm::NETWORK_NAV.bump();
    let dir = cur_dir();
    let scope = effective_scope(ui::search_scope(), &dir);
    let folder_where = || t!(" в этой папке", " in this folder", ja: "（このフォルダー内）", pt: " nesta pasta", zh: "（仅此文件夹）", es: " en esta carpeta", de: " in diesem Ordner", fr: " dans ce dossier", tr: "  bu klasörde", tw: "（僅此資料夾）", ko: " (이 폴더)", uk: " у цій теці", ar: " في هذا المجلد", it: " in questa cartella").to_string();
    // the drives whose index is asked, and the folder walked when they have none
    let (drives, root, where_, walked) = match (scope, drive_of(&dir)) {
        (SearchScope::All, _) => {
            let walked = if this_pc(&dir) { String::new() } else { folder_where() }; // This PC: every drive, as with an index
            (('A'..='Z').collect(), dir, String::new(), walked)
        }
        (SearchScope::Drive, Some(d)) => {
            let where_ = tf!(" на диске {}:", " on {}:", ja: "（{}: 内）", pt: " em {}:", zh: "（{}: 中）", es: " en {}:", de: " auf {}:", fr: " sur {} :", tr: " ({}:)", tw: "（{}: 中）", ko: " ({}:)", uk: " на диску {}:", ar: " على {}:", it: " su {}:", d);
            (vec![d], PathBuf::from(format!("{d}:\\")), where_.clone(), where_)
        }
        _ => return start_local_search(h, dir, q.to_string(), folder_where()),
    };
    let work = { let q = q.to_string(); move || Found { request, hits: indexed::query_pipes(&drives, &q), q, root, where_, walked } };
    match listing::on_worker(h, work, listing::Answer::Found) {
        Ok(Some(found)) => drives_searched(h, found),
        Ok(None) => prepare_search_list(h, q, Vec::new(), "", "", true), // it takes a while: the title says so
        Err(()) => {}
    }
}

/// What the services know about query `q`; `hits` None = nothing, `root` is walked instead.
pub(crate) struct Found { request: u32, q: String, hits: Option<indexed::Hits>, root: PathBuf, where_: String, walked: String }

pub(crate) fn drives_searched(h: HWND, f: Found) {
    if !wm::NETWORK_NAV.is_live(f.request) { return; } // another search, or another folder
    match f.hits {
        Some(hits) => prepare_search_list(h, &f.q, hits.rows, &f.where_, &hits.more, false),
        None => start_local_search(h, f.root, f.q, f.walked),
    }
}

/// Drops all thumbnails and invalidates in-flight ones (and icons being read); call whenever the rows are replaced.
pub(super) fn reset_thumbs() {
    listing::pictures::renumber();
    crate::desk_thumbs::reset(); // desktop pictures belong to the old listing too
    let (himl, ghiml) = ST.with_borrow(|st| (st.himl, st.ghiml));
    unsafe {
        ImageList_Remove(himl as _, -1);
        if ghiml != 0 { ImageList_Remove(ghiml as _, -1); }
    }
    listing::pictures::forget();
}

#[test]
fn folder_sizes_walk_yields_between_directories_and_drops_cancelled_walks() {
    let root = env::temp_dir().join(format!("rx-totals-{}", std::process::id()));
    fs::create_dir(&root).unwrap();
    let nested = root.join("音楽".repeat(100));
    fs::create_dir(&nested).unwrap();
    fs::write(root.join("a"), b"abc").unwrap();
    fs::write(nested.join("b"), b"de").unwrap();
    let mut budget = 1;
    let Listed::Ok(bytes, subs) = scan_dir(&wide_path(&root), &mut budget, &|| false) else { panic!("root not listed") };
    assert_eq!((bytes, subs.len(), budget), (3, 1, 0)); // the budget ran out on the first directory
    let Listed::Ok(bytes, subs) = scan_dir(&subs[0], &mut budget, &|| false) else { panic!("subfolder not listed") };
    assert_eq!((bytes, subs.len(), budget), (2, 0, 31)); // the walk yielded to the other threads, 31 directories left to go
    let calls = std::cell::Cell::new(0);
    let cancelled = scan_dir(&wide_path(&root), &mut budget, &|| calls.replace(calls.get() + 1) > 2);
    assert!(matches!(cancelled, Listed::Cancelled));
    assert!(matches!(scan_dir(&wide_path(&root.join("gone")), &mut budget, &|| false), Listed::Unreadable));
    fs::remove_file(nested.join("b")).unwrap();
    fs::remove_file(root.join("a")).unwrap();
    fs::remove_dir(nested).unwrap();
    fs::remove_dir(root).unwrap();
}

#[cfg(test)]
mod folder_size_guard_tests {
    use super::*;

    #[test]
    fn auto_calc_folder_sizes_requires_all_guards() {
        assert!(should_auto_calc_folder_sizes(true, false, false, false, true, false));
        assert!(!should_auto_calc_folder_sizes(false, false, false, false, true, false));
        assert!(!should_auto_calc_folder_sizes(true, true, false, false, true, false));
        assert!(!should_auto_calc_folder_sizes(true, false, true, false, true, false));
        assert!(!should_auto_calc_folder_sizes(true, false, false, true, true, false));
        assert!(!should_auto_calc_folder_sizes(true, false, false, false, false, false));
        assert!(!should_auto_calc_folder_sizes(true, false, false, false, true, true));
    }

    #[test]
    fn dir_count_within_limit_caps_auto_walks_only() {
        let unlimited = AtomicUsize::new(1);
        assert!(dir_count_within_limit(&unlimited, AUTO_SIZE_MAX_DIRS * 2, None));
        let capped = AtomicUsize::new(1);
        assert!(dir_count_within_limit(&capped, 3, Some(4)));
        assert!(!dir_count_within_limit(&capped, 1, Some(4)));
    }

    #[test]
    fn can_spill_waits_for_idle_worker_and_queue_cap() {
        assert!(can_spill(SPILL, 1, 0));
        assert!(!can_spill(SPILL - 1, 1, 0));
        assert!(!can_spill(SPILL, 0, 0));
        assert!(!can_spill(SPILL, 1, MAX_QUEUED_CHUNKS));
    }

    #[test]
    fn inflight_deduplicates_matching_version_and_upgrades_capped_walk() {
        let era = 700_001;
        assert!(claim_inflight(era, "alpha", 10, true));
        assert!(!claim_inflight(era, "alpha", 10, true));
        assert!(claim_inflight(era, "alpha", 10, false));
        assert!(!claim_inflight(era, "alpha", 10, true));
        clear_inflight(era, "alpha", 10, true);
        assert!(!claim_inflight(era, "alpha", 10, false));
        assert!(claim_inflight(era, "alpha", 11, false));
        clear_inflight(era, "alpha", 10, false);
        assert!(!claim_inflight(era, "alpha", 11, false));
        clear_inflight(era, "alpha", 11, false);
        assert!(claim_inflight(era, "alpha", 11, true));
        assert!(claim_inflight(era + 1, "alpha", 11, true));
        drop(Flight { era: era + 1, name: "alpha".into(), time: 11, capped: true });
        assert!(!claim_inflight(era + 1, "alpha", 11, true));
        assert!(claim_inflight(era + 1, "alpha", 11, false));
        drop(Flight { era: era + 1, name: "alpha".into(), time: 11, capped: false });
        assert!(claim_inflight(era + 1, "alpha", 11, false));
        clear_inflight(era + 1, "alpha", 11, false);
    }
}

#[cfg(test)]
mod unc_tests {
    use super::{connected_folder, unc_root_server, unc_server, unc_share, ERROR_ACCESS_DENIED, ERROR_CANCELLED, ERROR_DIRECTORY, ERROR_SESSION_CREDENTIAL_CONFLICT};
    use std::path::{Path, PathBuf};

    #[test]
    fn network_folder_preserves_the_connection_or_filesystem_error() {
        let file = std::env::current_exe().unwrap();
        let check = |path: &Path, status| connected_folder(path, status).err().and_then(|e| e.raw_os_error()).map(|c| c as u32);
        assert_eq!(check(file.parent().unwrap(), ERROR_SESSION_CREDENTIAL_CONFLICT), None);
        assert_eq!(check(file.parent().unwrap(), ERROR_CANCELLED), Some(ERROR_CANCELLED));
        assert_eq!(check(&file, ERROR_ACCESS_DENIED), Some(ERROR_ACCESS_DENIED));
        assert_eq!(check(&file, 0), Some(ERROR_DIRECTORY));
    }

    #[test]
    fn the_share_to_connect_to_is_the_server_and_share_of_a_unc_path() {
        let share = |s: &str| unc_share(Path::new(s));
        assert_eq!(share(r"\\nas\media"), Some(PathBuf::from(r"\\nas\media")));
        assert_eq!(share(r"\\nas\media\films\2020"), Some(PathBuf::from(r"\\nas\media")), "a folder inside: the share is what is connected");
        assert_eq!(share(r"\\NAS\Media\"), Some(PathBuf::from(r"\\NAS\Media")));
        for other in [r"C:\Users", r"D:", r"\\?\C:\Users", r"\\.\COM1", r"\\nas", "", "media", r"/nas/media"] {
            assert_eq!(share(other), None, "{other}");
        }
    }

    #[test]
    fn a_bare_server_lists_its_shares_and_a_share_root_goes_up_to_the_server() {
        assert_eq!(unc_server(Path::new(r"\\nas")), Some("nas".into()));
        assert_eq!(unc_server(Path::new("//nas/")), Some("nas".into()));
        assert_eq!(unc_server(Path::new(r"\/nas")), Some("nas".into()));
        assert_eq!(unc_server(Path::new(r"\\192.168.31.248")), Some("192.168.31.248".into()));
        assert_eq!(unc_server(Path::new(r"\\nas\")), Some("nas".into()));
        for other in [r"\\nas\media", "//nas/media", r"\\nas\media\films", r"C:\Users", r"\\?\UNC\nas\media", r"\\.\pipe\x", r"\\", "", r"/nas"] {
            assert_eq!(unc_server(Path::new(other)), None, "{other}");
        }
        assert_eq!(unc_root_server(Path::new(r"\\nas\media")), Some("nas".into()));
        assert_eq!(unc_root_server(Path::new(r"\\nas\media\")), Some("nas".into()));
        for other in [r"\\nas", r"\\nas\media\films", r"C:\Users", r"\\?\UNC\nas\media", ""] {
            assert_eq!(unc_root_server(Path::new(other)), None, "{other}");
        }
    }
}

#[cfg(test)]
mod scope_tests {
    use super::{SearchScope, drive_of, effective_scope, is_drive_root, next_scope, scope_chip_label, search_hint};
    use crate::THIS_PC;
    use std::path::Path;

    #[test]
    fn resolves_and_cycles_search_scope_by_location() {
        let folder = Path::new(r"d:\Work\10月份");
        let root = Path::new(r"C:\");
        let share = Path::new(r"\\nas\media\films");
        let pc = Path::new(THIS_PC);

        assert_eq!(drive_of(folder), Some('D'));
        assert_eq!(drive_of(root), Some('C'));
        assert_eq!(drive_of(share), None);
        assert!(!is_drive_root(folder));
        assert!(is_drive_root(root));

        assert_eq!(effective_scope(SearchScope::Folder, folder), SearchScope::Folder);
        assert_eq!(effective_scope(SearchScope::Drive, folder), SearchScope::Drive);
        assert_eq!(effective_scope(SearchScope::Folder, root), SearchScope::Drive);
        assert_eq!(effective_scope(SearchScope::Drive, share), SearchScope::Folder);
        assert_eq!(effective_scope(SearchScope::Folder, pc), SearchScope::All);

        assert_eq!(next_scope(SearchScope::Folder, folder), SearchScope::Drive);
        assert_eq!(next_scope(SearchScope::Drive, folder), SearchScope::All);
        assert_eq!(next_scope(SearchScope::All, folder), SearchScope::Folder);

        assert_eq!(next_scope(SearchScope::Drive, root), SearchScope::All);
        assert_eq!(next_scope(SearchScope::All, root), SearchScope::Drive);

        assert_eq!(next_scope(SearchScope::Folder, share), SearchScope::All);
        assert_eq!(next_scope(SearchScope::All, share), SearchScope::Folder);

        assert_eq!(next_scope(SearchScope::All, pc), SearchScope::All);
    }

    #[test]
    fn formats_scope_hints_and_labels() {
        let folder = Path::new(r"D:\Work\10月份");
        assert_eq!(scope_chip_label(SearchScope::Folder, folder), "Эта папка");
        assert_eq!(scope_chip_label(SearchScope::Drive, folder), "Диск D:");
        assert_eq!(scope_chip_label(SearchScope::All, folder), "Все диски");
        assert_eq!(search_hint(SearchScope::Folder, folder), "Поиск в «10月份»");
        assert_eq!(search_hint(SearchScope::Drive, folder), "Поиск на диске D:");
        assert_eq!(search_hint(SearchScope::All, folder), "Поиск файлов на всех дисках");
    }

    #[test]
    fn builds_extended_find_patterns_for_local_and_unc_paths() {
        let pat = |s: &str| {
            let v = super::find_pattern_wide(Path::new(s));
            String::from_utf16_lossy(&v[..v.len() - 1])
        };
        assert_eq!(pat(r"C:\Users\me"), r"\\?\C:\Users\me\*");
        assert_eq!(pat(r"C:\"), r"\\?\C:\*");
        assert_eq!(pat(r"\\10.10.47.254\03. 仓库\【10】外协对账"), r"\\?\UNC\10.10.47.254\03. 仓库\【10】外协对账\*");
        assert_eq!(pat(r"\\?\C:\deep"), r"\\?\C:\deep\*");
        assert_eq!(pat(r"\\?\UNC\srv\sh\dir"), r"\\?\UNC\srv\sh\dir\*");
    }

    #[test]
    fn walks_nested_subfolders_and_matches_folder_names() {
        let root = std::env::temp_dir().join(format!("rx-scope-walk-{}", std::process::id()));
        let nested = root.join("2019年").join("10月份").join("CRBC");
        std::fs::create_dir_all(&nested).unwrap();
        let mut got = Vec::new();
        let (_, cut, flipped) = super::walk_local_search(&root, "crbc", 100, None, || false, |b| got.extend(b));
        let _ = std::fs::remove_dir_all(&root);
        assert!(!cut && !flipped);
        assert_eq!(got.len(), 1);
        assert!(got[0].dir);
        assert!(got[0].name.ends_with(r"2019年\10月份\CRBC"), "{}", got[0].name);
    }

    #[test]
    fn wildcard_matches_star_and_question_in_names_case_insensitively() {
        let m = super::wildcard_match;
        assert!(m("Photo.PNG", "*.png"));
        assert!(m("photo.png", "*.png"));
        assert!(!m("photo.png.bak", "*.png"));
        assert!(m("report_2026.pdf", "report_????.pdf"));
        assert!(!m("report_26.pdf", "report_????.pdf"));
        assert!(m("a.b.c.txt", "*.*.txt"));
        assert!(m("readme", "*"));
        assert!(m("readme", "readme*"));
        assert!(!m("readme", "read?"));
        assert!(m("Фото 1.PNG", "фото*.png"));
        assert!(m("name (1).jpg", "name (*).jpg"));
        assert!(!m("name 1.jpg", "name (*).jpg"));
    }

    #[test]
    fn recycle_bin_paths_are_recognized_in_any_case() {
        assert!(super::in_recycle_bin(r"C:\$Recycle.Bin\S-1-5-21-1\$RAB12CD.zip"));
        assert!(super::in_recycle_bin(r"d:\$RECYCLE.BIN\S-1-5-21-1\$IAB12CD.zip"));
        assert!(!super::in_recycle_bin(r"C:\Users\Alice\archive.zip"));
        assert!(!super::in_recycle_bin(r"C:\$Recycle.BinBackup\a.zip"));
    }

    #[test]
    fn walks_with_wildcard_queries() {
        let root = std::env::temp_dir().join(format!("rx-wildcard-walk-{}", std::process::id()));
        let nested = root.join("sub");
        let bin = root.join("$Recycle.Bin").join("S-1-5-21-1");
        std::fs::create_dir_all(&nested).unwrap();
        std::fs::create_dir_all(&bin).unwrap();
        for f in ["a.png", "b.PNG", "c.jpg", "sub/d.png", "sub/e.txt"] {
            std::fs::write(root.join(f), b"x").unwrap();
        }
        std::fs::write(bin.join("$R123456.zip"), b"x").unwrap();
        std::fs::write(bin.join("$R654321.png"), b"x").unwrap();
        let mut got = Vec::new();
        let (_, cut, flipped) = super::walk_local_search(&root, "*.png", 100, None, || false, |b| got.extend(b));
        let mut zips = Vec::new();
        let (_, _, _) = super::walk_local_search(&root, "*.zip", 100, None, || false, |b| zips.extend(b));
        let _ = std::fs::remove_dir_all(&root);
        assert!(!cut && !flipped);
        let mut names: Vec<String> = got.into_iter().map(|r| r.name.to_lowercase()).collect();
        names.sort();
        assert_eq!(names.len(), 3, "{names:?}");
        assert!(names.iter().all(|n| n.ends_with(".png") && !n.contains("$recycle.bin")), "{names:?}");
        assert!(names.iter().any(|n| n.ends_with(r"sub\d.png")), "{names:?}");
        assert!(zips.is_empty(), "{:?}", zips.iter().map(|r| &r.name).collect::<Vec<_>>());
    }
}
