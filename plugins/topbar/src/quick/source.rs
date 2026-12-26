//! The window the music comes from: a click on the track's name in the Dynamic Island opens it.

use super::{MEDIA, media_matches_app};
use crate::*;
use std::collections::HashSet;

/// Firefox names its media sessions by a hash of its folder ("308046B0AF4A39CB"), kept in the registry next to that folder.
fn firefox_dir(app_id: &str) -> Option<String> {
    ["HKCU", "HKLM"].iter().find_map(|root| {
        let ids = winrust_common::reg::values(&format!(r"{root}\SOFTWARE\Mozilla\Firefox\TaskBarIDs"));
        dir_of_id(app_id, ids.into_iter().filter_map(|(dir, ty, data)| Some((dir, winrust_common::reg::text(ty, &data)?))))
    })
}

fn dir_of_id(app_id: &str, mut ids: impl Iterator<Item = (String, String)>) -> Option<String> {
    ids.find(|(dir, id)| !dir.is_empty() && !app_id.is_empty() && id.trim().eq_ignore_ascii_case(app_id.trim())).map(|(dir, _)| dir)
}

/// `exe` lies right in the folder `dir`.
fn in_dir(exe: &str, dir: &str) -> bool {
    let norm = |s: &str| s.trim_end_matches(['\\', '/']).replace('/', "\\").to_lowercase();
    norm(exe).rsplit_once('\\').is_some_and(|(d, _)| d == norm(dir))
}

/// Of the player's windows, front to back: the one whose title has the track (a browser's active tab), else the front one.
fn pick(titles: &[String], track: &str) -> Option<usize> {
    let track = track.trim().to_lowercase();
    let named = || titles.iter().position(|t| t.to_lowercase().contains(&track));
    (track.chars().count() >= 4).then(named).flatten().or((!titles.is_empty()).then_some(0))
}

/// The id only resembles the program's name: "com.squirrel.Discord.Discord", "OperaStable", "Chrome.Profile 1",
/// "com.github.th-ch.youtube-music" (YouTube Music.exe). Asked only when nothing matches exactly.
fn resembles(app_id: &str, exe: &str) -> bool {
    let plain = |s: &str| s.chars().filter(|c| c.is_alphanumeric()).collect::<String>().to_lowercase();
    let file = exe.rsplit(['\\', '/']).next().unwrap_or("").to_lowercase();
    let stem = plain(file.strip_suffix(".exe").unwrap_or(&file));
    stem.len() >= 4 && (plain(app_id).starts_with(&stem) || app_id.split(['.', '!', '_']).any(|part| plain(part) == stem))
}

/// The processes that make sound now and those that started them: a player's sound often comes from a helper process.
/// The chain ends at the shell, which started everything.
fn sounding(playing: impl IntoIterator<Item = u32>, parents: &HashMap<u32, u32>, shell: impl Fn(u32) -> bool) -> Vec<u32> {
    let mut all = Vec::new();
    for mut pid in playing {
        for _ in 0..5 {
            if pid <= 4 || all.contains(&pid) || shell(pid) {
                break;
            }
            all.push(pid);
            let Some(&up) = parents.get(&pid) else { break };
            pid = up;
        }
    }
    all
}

/// Asked on a thread of its own, which COM wants here; a stuck audio service must not hold the bar.
fn playing() -> HashSet<u32> {
    let (tx, rx) = std::sync::mpsc::channel();
    crate::shared::spawn(move || _ = tx.send(winrust_common::audio::playing().unwrap_or_default()));
    rx.recv_timeout(std::time::Duration::from_millis(400)).unwrap_or_default()
}

/// The programs that sound now: their process ids, and the exe of each.
fn sounding_apps() -> (Vec<u32>, Vec<String>) {
    let path = |pid| winrust_common::proc::exe_path(pid).unwrap_or_default().to_lowercase();
    let shell = |pid| matches!(path(pid).rsplit('\\').next(), Some("explorer.exe" | "svchost.exe" | "services.exe" | "sihost.exe" | "rust-explorer.exe" | "topbar.exe"));
    let pids = sounding(playing(), &winrust_common::proc::parent_ids(), shell);
    let exes = pids.iter().map(|&p| path(p)).filter(|e| !e.is_empty() && !e.ends_with(r"\msedgewebview2.exe")).collect();
    (pids, exes)
}

/// The player's windows, front to back. Its media session names it, but every program chooses that name itself: an exact
/// match first, then a similar name, then whatever makes sound now.
unsafe fn player_windows(id: &str, dir: Option<&str>) -> Vec<HWND> {
    let mut wins: Vec<HWND> = Vec::new();
    EnumWindows(Some(collect), &mut wins as *mut _ as LPARAM);
    let only = |test: &dyn Fn(HWND) -> bool| wins.iter().copied().filter(|&w| test(w)).collect::<Vec<HWND>>();
    let exact = only(&|w| {
        let exe = exe_of(w);
        media_matches_app(id, &exe, "") || dir.is_some_and(|d| in_dir(&exe, d)) || media_matches_app(id, "", &win_aumid(w))
    });
    if !exact.is_empty() || packaged(id) {
        return exact; // a Store app without a window is started by its id
    }
    let similar = only(&|w| resembles(id, &exe_of(w)));
    if !similar.is_empty() {
        return similar;
    }
    let (pids, exes) = sounding_apps();
    only(&|w| {
        let mut pid = 0u32;
        GetWindowThreadProcessId(w, &mut pid);
        pids.contains(&pid) || exes.contains(&exe_of(w))
    })
}

/// Brings the player's window to the front. One without a window (closed to the tray) is asked to show itself.
pub(crate) unsafe fn open_source() {
    let Some((id, track)) = MEDIA.lock().ok().and_then(|m| m.as_ref().map(|m| (m.app_id.clone(), m.title.clone()))) else { return };
    let dir = firefox_dir(&id);
    let wins = player_windows(&id, dir.as_deref());
    let titles: Vec<String> = wins.iter().map(|&w| win_title(w)).collect();
    if let Some(i) = pick(&titles, &track) {
        AllowSetForegroundWindow(u32::MAX);
        bring(wins[i]);
        return;
    }
    if packaged(&id) {
        activate_app(&id);
        return;
    }
    let (sounding, _) = sounding_apps();
    let hidden = winrust_common::proc::list().into_iter().filter(|(pid, name)| {
        media_matches_app(&id, name, "") || resembles(&id, name) || sounding.contains(pid)
    }).find_map(|(pid, _)| winrust_common::proc::exe_path(pid).filter(|exe| app_has_tray_icon(exe, pid)));
    if let Some(exe) = hidden {
        open(&wide(&exe)); // its running copy answers by showing its window
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_firefox_session_is_found_by_its_folder() {
        let ids = || [(r"C:\Program Files\Firefox Developer Edition", "CA9422711AE1A81C"), (r"C:\Program Files\Mozilla Firefox", "308046B0AF4A39CB")]
            .into_iter().map(|(d, i)| (d.to_string(), i.to_string()));
        assert_eq!(dir_of_id("308046b0af4a39cb", ids()).as_deref(), Some(r"C:\Program Files\Mozilla Firefox"));
        assert_eq!(dir_of_id("Spotify.exe", ids()), None);
        assert_eq!(dir_of_id("", [("C:\\x".to_string(), String::new())].into_iter()), None);
        assert!(in_dir(r"c:\program files\mozilla firefox\firefox.exe", r"C:\Program Files\Mozilla Firefox\"));
        assert!(!in_dir(r"c:\program files\firefox developer edition\firefox.exe", r"C:\Program Files\Mozilla Firefox"));
    }

    #[test]
    fn the_window_with_the_track_wins_over_the_front_one() {
        let titles = ["Mail - Firefox".to_string(), "Some Song - YouTube - Firefox".to_string()];
        assert_eq!(pick(&titles, "some song"), Some(1));
        assert_eq!(pick(&titles, "In another tab"), Some(0));
        assert_eq!(pick(&titles, ""), Some(0));
        assert_eq!(pick(&[], "some song"), None);
    }

    #[test]
    fn a_similar_name_is_enough_when_it_is_distinct() {
        for (id, exe) in [("com.squirrel.Discord.Discord", r"c:\x\discord.exe"), ("OperaStable", "opera.exe"), ("Chrome.Profile 1", "chrome.exe"),
            ("com.github.th-ch.youtube-music", r"c:\x\youtube music.exe"), ("Vivaldi.ABC123", "vivaldi.exe")] {
            assert!(resembles(id, exe), "{id}");
        }
        assert!(!resembles("com.squirrel.Discord.Discord", "slack.exe"));
        assert!(!resembles("vlc-like", "vlc.exe"), "too short to tell");
        assert!(!resembles("308046B0AF4A39CB", "") && !resembles("", "opera.exe"));
    }

    #[test]
    fn the_sound_leads_to_the_program_that_started_its_helper() {
        let parents = HashMap::from([(30, 20), (20, 10), (10, 1), (50, 40)]);
        assert_eq!(sounding([30], &parents, |p| p == 10), [30, 20], "the shell is not the player");
        assert_eq!(sounding([30, 20, 50], &parents, |p| p == 10), [30, 20, 50, 40]);
        assert!(sounding([0, 4], &parents, |_| false).is_empty());
        assert_eq!(sounding([7], &HashMap::from([(7, 7)]), |_| false), [7], "no endless walk");
    }
}
