//! Start menu search filtering, Windows recent history, and keyboard/Enter target selection.

use super::*;
use winrust_common::apps::{Query, score_query};
use super::catalog::grouped;
use super::favorites::pin_alive;
use super::layout::pick_recent;
use super::favorites::pin_name;
use super::layout::BORN;

const WINDOWS_RECENT_MAX: usize = 6;

thread_local! {
    // Explicit Start launches only. In-memory so switching off or restarting the bar clears this history.
    static WINDOWS_RECENT: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

pub(in crate::fly) fn clear_windows_recent() {
    WINDOWS_RECENT.with_borrow_mut(Vec::clear);
}

fn note_windows_recent(path: &str) {
    if crate::start_mac() || crate::start_recent_layout() == crate::StartRecentLayout::Off {
        return;
    }
    WINDOWS_RECENT.with_borrow_mut(|recent| push_windows_recent(recent, path));
}

pub(super) fn push_windows_recent(recent: &mut Vec<String>, path: &str) {
    let path = path.to_lowercase();
    recent.retain(|p| *p != path);
    recent.insert(0, path);
    recent.truncate(32); // keep alternatives if some are already pinned or no longer in the app list
}

/// Do not remember document/folder shortcuts when the optional unfiltered Start list is enabled.
pub(in crate::fly) unsafe fn note_windows_recent_launch(app: &AppEntry) {
    if crate::start_mac() || crate::start_recent_layout() == crate::StartRecentLayout::Off || app.loose || !windows_recent_candidate(app) {
        return;
    }
    if !app.is_store && app.path_str.to_ascii_lowercase().ends_with(".lnk") {
        let target = crate::lnk_target(&app.path);
        if !target.ends_with(".exe") {
            return;
        }
    }
    note_windows_recent(&app.path_str);
}

fn windows_recent_candidate(app: &AppEntry) -> bool {
    let p = app.path_str.to_ascii_lowercase();
    !app.is_group && (app.is_store || p.ends_with(".exe") || p.ends_with(".lnk") || p.ends_with(".appref-ms"))
}

pub(super) fn select_windows_recent(history: &[String], eligible: impl Fn(&str) -> Option<usize>) -> Vec<usize> {
    history.iter().filter_map(|path| eligible(path)).take(WINDOWS_RECENT_MAX).collect()
}

/// Prepend Recent to the visible list while keeping All complete, so all row actions share the same indices.
fn windows_recent(all: Vec<usize>) -> (Vec<usize>, Seg) {
    if crate::start_recent_layout() == crate::StartRecentLayout::Off || !QUERY.with_borrow(|q| q.is_empty()) {
        return (all, Seg { at: 0, n: 0, new: 0 });
    }
    if WINDOWS_RECENT.with_borrow(Vec::is_empty) {
        return (all, Seg { at: 0, n: 0, new: 0 });
    }
    let pinned_key = |p: &str| {
        if let Some(name) = crate::fly::resolve_uwp_pin_name(p) {
            name.to_lowercase()
        } else {
            std::path::Path::new(p).file_stem().unwrap_or_default().to_string_lossy().to_lowercase()
        }
    };
    let pins = if crate::opt(crate::Opt::NoStartPins) == 0 {
        lock_pins().all_paths().into_iter().map(|p| (p.to_lowercase(), pinned_key(p))).collect::<Vec<_>>()
    } else {
        Vec::new()
    };
    let apps = lock_apps();
    let mut head = WINDOWS_RECENT.with_borrow(|history| select_windows_recent(history, |path| {
        apps.iter().position(|app| {
            !app.loose && app.path_is(path)
                && windows_recent_candidate(app)
                && !pins.iter().any(|(p, n)| p == path || n == &app.lower)
        })
    }));
    let seg = Seg { at: 0, n: head.len(), new: 0 };
    head.extend(all);
    (head, seg)
}

pub(in crate::fly) fn filtered() -> Vec<usize> {
    let (mut all, mut seg) = filtered_all();
    if !crate::start_mac() {
        (all, seg) = windows_recent(all);
    }
    if !(crate::start_mac() && i18n::style::glass_cfg().favorites) || !QUERY.with_borrow(|q| q.is_empty()) {
        SEG.set(seg);
        return all;
    }
    // the macOS style shows the favourites as tiles over the list: the list does not repeat them
    let fav = favorites();
    let a = APPS.lock().unwrap();
    let names: Vec<&str> = fav.iter().filter_map(|&i| a.get(i).map(|x| x.lower.as_str())).collect();
    let keep: Vec<bool> = all.iter().map(|&i| a.get(i).is_none_or(|x| !names.contains(&x.lower.as_str()))).collect();
    // the recent apps move up by the rows that went from before them, and lose the ones that went from among them
    let kept = |from: usize, to: usize| keep[from.min(keep.len())..to.min(keep.len())].iter().filter(|k| **k).count();
    SEG.set(Seg { at: kept(0, seg.at), n: kept(seg.at, seg.at + seg.n), new: kept(seg.at, seg.at + seg.new) });
    all.into_iter().zip(keep).filter(|k| k.1).map(|k| k.0).collect()
}

/// The list as WinRust shows it: what matches the typed text, or the pinned apps and then the rest.
fn filtered_all() -> (Vec<usize>, Seg) {
    let cfg = i18n::style::glass_cfg();
    let start_mac = crate::start_mac();
    let recent = if start_mac { cfg.recent as usize } else { 0 };
    let key = (QUERY_GEN.get(), APPS_GEN.load(Acquire), PINNED_GEN.get(), OPEN_GROUP_GEN.get(), crate::RECENT_GEN.load(Relaxed) << 9 | (recent as u64) << 2 | (start_mac as u64) << 1 | cfg.favorites as u64, crate::start_prefs::generation());
    if let Some(cached) = FILTER_CACHE.with_borrow(|c| c.as_ref().filter(|(k, ..)| *k == key).map(|(_, v, seg)| (v.clone(), *seg))) {
        return cached;
    }
    let q = QUERY.with_borrow(|q| q.trim().to_lowercase());
    // the tiles over the list are not recent apps a second time (asked for before APPS is held: it takes it too)
    let tiles = if recent > 0 && q.is_empty() && cfg.favorites { favorites() } else { vec![] };
    let mut seg = Seg { at: 0, n: 0, new: 0 };
    let mut apps = lock_apps();
    let res: Vec<usize> = if q.is_empty() {
        // Windows Start renders pinned apps in its dedicated Pinned grid above All; macOS/Oxid Start keeps them at the top of the list.
        let v: Vec<usize> = if start_mac {
            lock_pins()
                .all_paths()
                .into_iter()
                .filter(|p| pin_alive(p))
                .map(|p| {
                    let w = wide(p);
                    apps.iter().position(|a| a.path == w).unwrap_or_else(|| {
                        apps.push(AppEntry::new(pin_name(p), w, false));
                        apps.len() - 1
                    })
                })
                .collect()
        } else {
            Vec::new()
        };
        let keys: Vec<(Option<&str>, Option<&str>)> = apps.iter().map(|a| (a.group.as_deref(), a.path_str.strip_prefix(GROUP))).collect();
        let mut v = v;
        if recent > 0 {
            // the macOS style: the recent apps lead the list, after what is pinned
            let taken: Vec<&str> = v.iter().chain(&tiles).filter_map(|&i| apps.get(i).map(|a| a.lower.as_str())).collect();
            let born = BORN.lock().unwrap();
            let known: Vec<(usize, u64, u64, u32)> = apps
                .iter()
                .enumerate()
                .filter(|(_, a)| !a.is_group && !taken.contains(&a.lower.as_str()))
                .map(|(i, a)| {
                    let name = if a.is_store { a.lower.clone() } else { std::path::Path::new(&a.path_str).file_stem().unwrap_or_default().to_string_lossy().to_lowercase() };
                    (i, born.as_ref().and_then(|b| b.get(&a.path_str)).copied().unwrap_or(0), crate::last_used(&name), crate::uses(&name))
                })
                .collect();
            let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
            let (first, new) = pick_recent(&known, now, recent);
            seg = Seg { at: v.len(), n: first.len(), new };
            v.extend(first);
        }
        let first = v.len();
        // the programs only a search found are no part of the list, unless pinned
        grouped(&keys, v, &lock_open_group()).into_iter().enumerate().filter(|&(n, i)| n < first || !apps[i].loose).map(|(_, i)| i).collect()
    } else {
        // typed in the wrong layout: those matches come after the direct ones
        let fq = flip_layout(&q);
        let same_layout = fq == q;
        let (q, fq) = (Query::new(&q), Query::new(&fq));
        let mut v: Vec<(u8, u32, u8, usize)> = winrust_common::usage::with(|usage_map| apps
            .iter()
            .enumerate()
            .filter(|(_, a)| !a.is_group)
            .filter_map(|(i, a)| {
                // a Chinese name's pinyin (full and initials) matches after its own letters
                let s = score_query(&a.lower, &a.initials, &q)
                    .or_else(|| a.pinyin.iter().filter_map(|(full, ini)| score_query(full, ini, &q)).min().map(|s| s + 4))
                    .or_else(|| if same_layout { None } else { score_query(&a.lower, &a.initials, &fq).map(|s| s + 4) })?;
                let u = usage_map.get(&a.lower).copied().unwrap_or(0);
                Some((winrust_common::apps::rank_level(s), u32::MAX - u, s, i))
            })
            .collect());
        v.sort_unstable(); // kind of match (rank_level), then most launched, then best match, then alphabetical (the list is sorted by name)
        v.into_iter().map(|x| x.3).collect()
    };
    FILTER_CACHE.set(Some((key, res.clone(), seg)));
    (res, seg)
}

/// The row the arrows pick. With no explicit selection, Down starts at the first row and Up at the last;
/// otherwise they move by a list row or grid row and clamp to the available entries.
pub(in crate::fly) fn arrow_row(chosen: Option<usize>, down: bool, step: usize, n: usize) -> usize {
    debug_assert!(step > 0);
    debug_assert!(n > 0);
    match chosen {
        None if down => 0,
        None => (n - 1) / step * step,
        Some(i) if down => i.saturating_add(step).min(n - 1),
        Some(i) => i.saturating_sub(step),
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(in crate::fly) enum EnterHover {
    App(usize),
    Favorite(usize),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(in crate::fly) enum EnterTarget {
    Row(usize),
    Favorite(usize),
}

/// Enter follows a live hover when the pointer is inside Start, then the selected row; favorites are the untouched default.
#[cfg_attr(not(test), allow(dead_code))]
pub(in crate::fly) fn enter_choice(pointer_inside: bool, hover: Option<EnterHover>, chosen: bool, selected: usize, first_favorite: Option<usize>) -> EnterTarget {
    if pointer_inside {
        match hover {
            Some(EnterHover::App(i)) => return EnterTarget::Row(i),
            Some(EnterHover::Favorite(i)) => return EnterTarget::Favorite(i),
            None => {}
        }
    }
    if !chosen {
        if let Some(i) = first_favorite {
            return EnterTarget::Favorite(i);
        }
    }
    EnterTarget::Row(selected)
}
