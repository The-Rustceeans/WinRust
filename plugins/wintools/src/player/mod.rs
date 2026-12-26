//! Audio and video through Media Foundation (MFPlay), so whatever codecs Windows has. The playlist is the file's folder,
//! or what was dropped / loaded from .m3u. Subtitles come from .srt files and show in a strip under the picture.
//! The window is hand-painted in the WinRust palette (draw.rs, theme.rs): it takes the style picked in the bar live.
mod gdip;
mod icons;
mod layout;
mod media;
mod paint;
mod playlist;
mod state;
mod wndproc;


use gdip as g;
use media::{mfplay_create, no_mfplay, open_all};
use wndproc::proc;
use crate::gui::*;
use std::path::PathBuf;
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};
use winrust_common::t;

pub fn run(path: Option<PathBuf>) {
    if mfplay_create().is_none() {
        msg_box(std::ptr::null_mut(), no_mfplay(), windows_sys::Win32::UI::WindowsAndMessaging::MB_ICONERROR);
        return;
    }
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
    }
    g::start();
    state::load_vol();
    let h = window("wintools-player", t!("Плеер", "Player", tw: "媒體播放器", uk: "Плеєр", ar: "المشغّل", es: "Reproductor", fr: "Lecteur", de: "Player", tr: "Oynatıcı", pl: "Odtwarzacz"), 900, 580, proc, MAIN, 0);
    if let Some(p) = path {
        open_all(h, vec![p]);
    }
    crate::gui::run(h, &[(false, VK_LEFT, 40), (false, VK_RIGHT, 41), (false, VK_UP, 42), (false, VK_DOWN, 43), (false, VK_SPACE, 5), (true, b'O' as u16, 3), (false, VK_PRIOR, 4), (false, VK_NEXT, 6), (false, VK_F11, 21), (false, b'F' as u16, 21), (false, VK_ESCAPE, 25), (false, b'L' as u16, 22), (false, b'M' as u16, 26)]);
}


#[cfg(test)]
mod tests {
    use super::playlist::{Shown, clock, folder_of, m3u, neighbour, srt, tick_repaints};
    use super::state::{TICKS, kept_volume};
    use std::path::PathBuf;

    #[test]
    fn the_end_of_a_file_follows_the_repeat_menu() {
        use super::playlist::{Repeat::*, after_end};
        assert_eq!([Off, File, List].map(|r| after_end(r, Some(0), 3)), [Some(1), Some(0), Some(1)]);
        assert_eq!([Off, File, List].map(|r| after_end(r, Some(2), 3)), [None, Some(0), Some(1)]);
        assert_eq!(after_end(Off, None, 0), None);
    }

    #[test]
    fn only_an_audible_volume_is_kept() {
        assert_eq!(kept_volume("35\r\n"), Some(0.35));
        assert_eq!(kept_volume("100"), Some(1.0));
        assert!(["", "0", "101", "-5", "loud"].iter().all(|s| kept_volume(s).is_none()));
    }

    #[test]
    fn a_folder_plays_in_the_order_explorer_shows() {
        use super::state::{CURRENT, Track, set_current, set_list};

        let d = std::env::temp_dir().join(format!("wr-player-order-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        for n in ["Episode 10.mkv", "Episode 2.mkv", "episode 1.mkv", "cover.jpg"] { std::fs::write(d.join(n), "").unwrap(); }
        let file = d.join("Episode 2.mkv");
        let files = folder_of(&file);
        let names: Vec<_> = files.iter().map(|f| f.file_name().unwrap().to_string_lossy().into_owned()).collect();
        let _ = std::fs::remove_dir_all(&d);
        assert_eq!(names, ["episode 1.mkv", "Episode 2.mkv", "Episode 10.mkv"]);
        set_current(&Track::file(file).unwrap());
        assert_eq!(CURRENT.get(), None);
        set_list(files);
        assert_eq!(CURRENT.get(), Some(1));
    }

    #[test]
    fn reads_subrip() {
        let cues = srt("1\r\n00:00:01,500 --> 00:00:02,000\r\n<i>Привет</i>\r\n{\\an8}мир\r\n\r\nbroken\r\n\r\n2\r\n01:00:00.000 --> 01:00:01.000 X1:10\r\nb");
        assert_eq!(cues, [(15 * TICKS / 10, 2 * TICKS, "Привет\r\nмир".to_string()), (3600 * TICKS, 3601 * TICKS, "b".to_string())]);
        assert!(srt("9999999999999999999:00:00,000 --> 1,0").is_empty());
        assert_eq!(srt("00:00:01,000 --> 00:00:02,000\nI <3 you\na <b>b</b>")[0].2, "I <3 you\r\na b");
    }

    #[test]
    fn current_row_tracks_file_and_list_changes() {
        use super::state::{CURRENT, Track, set_current, set_list};

        let list = |names: &[&str]| names.iter().map(|name| std::path::absolute(name).unwrap()).collect();
        set_list(list(&["a", "b", "b"]));
        set_current(&Track::file("b".into()).unwrap());
        assert_eq!(CURRENT.get(), Some(1));
        let pending = Track::row(2).unwrap();
        set_list(list(&["a"]));
        assert_eq!(CURRENT.get(), None);
        set_list(list(&["b", "a", "c"]));
        assert_eq!(CURRENT.get(), Some(0));
        set_current(&pending);
        assert_eq!(CURRENT.get(), Some(0));
        set_current(&Track::file("a".into()).unwrap());
        assert_eq!(CURRENT.get(), Some(1));
    }

    #[test]
    fn repeated_tracks_keep_their_rows_when_navigated_or_clicked() {
        use super::{layout::hit, state::{CURRENT, EMPTY_GEOM, LIST, Geom, Part, Track, r, set_current, set_list}};
        use crate::gui::px;

        let dir = PathBuf::from("relative-playlist-folder");
        set_list(m3u("a.wav\nb.wav\na.wav\nc.wav\n", &dir));
        let select = |row, name| {
            let track = Track::row(row).unwrap();
            assert_eq!(track.path, std::path::absolute(dir.join(name)).unwrap());
            set_current(&track);
            assert_eq!(CURRENT.get(), Some(row));
        };
        let step = |by, row, name| {
            let next = neighbour(LIST.with_borrow(Vec::len), CURRENT.get().unwrap(), by).unwrap();
            assert_eq!(next, row);
            select(next, name);
        };
        select(0, "a.wav");
        step(1, 1, "b.wav");
        step(1, 2, "a.wav");
        step(1, 3, "c.wav");
        step(1, 0, "a.wav");
        step(-1, 3, "c.wav");
        step(-1, 2, "a.wav");
        step(-1, 1, "b.wav");

        let g = Geom { playlist: r(0, 0, px(100), px(190)), list_shown: true, visible: 4, ..EMPTY_GEOM };
        let Part::Row(clicked) = hit(&g, 1, px(45) + 2 * px(32) + 1) else { panic!("expected a playlist row") };
        assert_eq!(clicked, 2);
        select(clicked, "a.wav");
        step(1, 3, "c.wav");
        set_current(&Track::file(dir.join("a.wav")).unwrap());
        assert_eq!(CURRENT.get(), Some(0));
    }

    #[test]
    fn the_speaker_is_a_button_of_its_own() {
        use super::{layout::hit, state::{EMPTY_GEOM, Geom, Part, r}};

        let g = Geom { vol_icon: r(100, 40, 130, 70), vol: r(136, 40, 220, 70), ..EMPTY_GEOM };
        assert!(hit(&g, 115, 55) == Part::Speaker);
        assert!(hit(&g, 180, 55) == Part::Volume);
        assert!(hit(&g, 90, 55) == Part::None);
        assert!(hit(&Geom { full: true, ..g }, 115, 55) == Part::None);
    }

    #[test]
    fn mute_comes_back_to_the_volume_from_before() {
        use super::state::{mute, set_vol, volume};

        set_vol(0.35);
        mute();
        assert_eq!(volume(), 0.0);
        mute();
        assert_eq!(volume(), 0.35);
        set_vol(-0.05); // turned down to nothing by hand
        mute();
        assert_eq!(volume(), 0.35);
        set_vol(1.05);
        assert_eq!(volume(), 1.0);
    }

    #[test]
    fn seeking_stops_at_the_ends() {
        use super::media::moved;

        let len = 100 * TICKS;
        assert_eq!(moved(50 * TICKS, len, 5), Some(0.55));
        assert_eq!(moved(2 * TICKS, len, -5), Some(0.0));
        assert_eq!(moved(98 * TICKS, len, 5), Some(1.0));
        assert_eq!(moved(0, 0, 5), None);
    }

    #[test]
    fn a_pointer_rests_until_it_moves() {
        use super::media::rested;

        let once = rested(((5, 5), 0), (5, 5));
        assert_eq!(once, ((5, 5), 1));
        assert_eq!(rested(once, (5, 5)), ((5, 5), 2));
        assert_eq!(rested(once, (6, 5)), ((6, 5), 0));
    }

    #[test]
    fn playlist_neighbours_and_parsing() {
        assert_eq!(neighbour(1, 0, 1), Some(0));
        assert_eq!(neighbour(3, 3, -1), None);
        assert_eq!(neighbour(0, 0, 1), None);
        assert_eq!(m3u("#EXTM3U\r\na.mp3\r\nhttp://x/y\r\n", std::path::Path::new("")), [std::path::absolute("a.mp3").unwrap()]);
        assert_eq!(clock(3723 * TICKS), "1:02:03");
    }

    #[test]
    fn timer_repaints_only_what_changed_on_screen() {
        let len = 600 * TICKS;
        let at = |pos: i64, playing| Shown::new(pos, len, (pos as f64 / len as f64) as f32, playing);
        let paused = at(90 * TICKS, false);
        assert!(!tick_repaints(Some(paused), paused, len, false, false));
        assert!(tick_repaints(None, paused, len, false, false));
        assert!(tick_repaints(Some(paused), at(90 * TICKS, true), len, false, false));
        assert!(tick_repaints(Some(paused), at(90 * TICKS + TICKS / 4, false), len, false, false)); // one timer step: the knob moved
        assert_eq!(Shown::new(TICKS, len, 0.5, false), Shown::new(2 * TICKS - 1, len, 0.5, false)); // the clock did not
        assert_ne!(Shown::new(TICKS, len, 0.5, false), Shown::new(TICKS, len + TICKS, 0.5, false));
        assert!(tick_repaints(Some(paused), paused, len, true, false));
        assert!(tick_repaints(Some(paused), paused, len, false, true));
        // never more than before: with no length, only subtitles and the open wait repaint
        assert!(!tick_repaints(None, paused, 0, false, false));
        assert!(tick_repaints(None, paused, 0, false, true));
    }
}
