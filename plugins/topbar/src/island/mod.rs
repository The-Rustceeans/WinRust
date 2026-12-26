//! topbar: the island, a small black pill in the middle of the top of the primary screen that stays out of the way.
//! At rest it is a tiny dim line (or nothing, or a pill with the clock: the setting), and clicks go through it.
//! It grows by itself only to say that something changed, for a second or two and still click-through:
//! the volume, the brightness, Caps Lock, Num Lock, Scroll Lock, the sound output, the charger, a new track, a reminder, a timer that ran out.
//! It opens when the pointer rests on the top edge of the screen over it: the track with its position and
//! previous / play-pause / next, or the time and date, and four buttons (mute, next sound output, screenshot, timer).
//! A click keeps it open (a second click lets it go), a right click closes it. It hides while a fullscreen app runs:
//! only the answer to a key (the volume, the brightness, a lock key) still shows there, and not even that over a game
//! that owns the screen.
//!
//! The window is layered with per-pixel alpha (UpdateLayeredWindow): GDI draws the content on an opaque canvas,
//! GDI+ draws the pill's anti-aliased outline as a mask, and the mask becomes the alpha, so the corners stay smooth at
//! any size (a window region would be jagged).
use super::*;
use crate::agent;
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering::Relaxed};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, GetKeyState};

mod card;
mod draw;
mod feed;
mod gfx;
mod layout;
mod screens;
mod tick;
mod wnd;

use draw::*;
pub(crate) use draw::{decode_island_opacity, encode_island_opacity};
pub(crate) use feed::{keys, note, remind, update};
use feed::{covered, poll_media, vol_glyph};
use gfx::*;
use layout::*;
pub(crate) use layout::{alerting, alerts_enabled, hud_on, preview_size, SIZES};
use layout::hit;
use tick::*;
pub(crate) use wnd::wake;
use wnd::proc;

const CLASS: &str = "topbar_island";
const TIMER: usize = 1;
const SNIP_TIMER: usize = 2; // the screenshot starts once the island is off the screen
const FRAME_MS: u32 = 16;
const WATCH_MS: u32 = 100; // at rest: the pointer, the volume and the timer are looked at this often; nothing is drawn
const POLL_MS: u64 = 1500; // an open island reads the media at least this often, whatever moves (the events below are faster)
const POLL_REST_MS: u64 = 6000; // a closed one only as a net under those events: each read costs some 10 ms of processor
/// How long the pointer rests on the edge before the island opens (IslandDelay): passing by does nothing.
fn dwell_ms() -> u64 {
    [240, 60, 600][crate::opt(Opt::IslandDelay).min(2) as usize]
}
/// The animation's pace (IslandSpeed): the spring runs on this many seconds per real second.
fn speed() -> f32 {
    [1.0, 1.8, 0.55][crate::opt(Opt::IslandSpeed).min(2) as usize]
}
fn stats() -> bool {
    crate::opt(Opt::IslandStats) != 0
}
const GRACE_MS: u64 = 220; // and may leave an open island this long without closing it
const IDLE_MS: u64 = 5000; // a pointer that lies still on the open island this long closes it: a player hides the pointer where it was left
const PIN_MS: u64 = 10_000; // a click keeps it open this long after the pointer last moved on it, or left
const WM_MEDIA: u32 = WM_APP + 41; // a media event came in: show it now
const WM_KEYS: u32 = WM_APP + 42; // from the keyboard hook: wp 0 = a volume key, otherwise the lock virtual key
const WM_LOCK_STATE: u32 = WM_APP + 43; // wp is the key, lp is the new toggle state
const WM_AGENT: u32 = WM_APP + 44; // Claude Code said something (agent::pipe)

// sizes in logical px (width, height)
const NUB: (f32, f32) = (36.0, 4.0); // at rest
const COMPACT: (f32, f32) = (92.0, 24.0); // the clock (when asked for), a running timer
const COMPACT_WIDE: (f32, f32) = (172.0, 24.0); // the clock pill while music plays: the equalizer and the title
const COMPACT_STATS: (f32, f32) = (300.0, 24.0); // the clock pill with the PC's stats (IslandStats)
const HUD: (f32, f32) = (196.0, 28.0); // a change, shown for a moment
const EXPANDED: (f32, f32) = (304.0, 106.0); // with a player: track, position, controls
const EXPANDED_IDLE: (f32, f32) = (288.0, 82.0); // nothing playing: the time, the buttons, the date
const TOP_GAP: f32 = 5.0; // above a floating island
const NOTCH_EXTRA: f32 = 4.0; // a notch is a little taller: its top half sits under the screen edge
const NUB_ALPHA: f32 = 0.5;

const G_NOTE: &str = "\u{EC4F}";
const G_BELL: &str = "\u{EA8F}";
const G_KEYS: &str = "\u{E765}";
const G_SUN: &str = "\u{E706}";
const G_MUTE: &str = "\u{E74F}";
const G_OUTPUT: &str = "\u{E7F5}";
const G_SHOT: &str = "\u{E722}";
const G_TIMER: &str = "\u{E916}";

#[derive(Clone, Copy, PartialEq, Debug)]
enum Size {
    Hidden,
    Nub,
    Compact,
    Hud,
    Expanded,
    Agent, // the clock pill's place while a Claude Code session is busy
    Card,  // a permission request of Claude Code
}

/// What the open island's buttons do.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Btn {
    Seek,
    Prev,
    Play,
    Next,
    Mute,
    Output,
    Shot,
    Timer,
    Date, // the date under the clock: opens the month
    Deny,
    Term,
    Allow,
}

/// A change the island shows for a moment: an icon with a level (0..100) or, when the level is -1, a line of text.
struct Hud {
    glyph: &'static str,
    text: String,
    level: i32,
    until: u64,
    paused: Option<u64>,
    key: bool, // the answer to a key the user just pressed: shown over a fullscreen app as well (stays_away)
}

/// Who has the screen, as far as the island cares.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Screen {
    Free,
    Full,      // a fullscreen window: a video, a presentation, a borderless game
    Exclusive, // a game that owns the screen: nothing may be raised over it
}

impl Hud {
    fn hold(&mut self, now: u64, over: bool) {
        if over {
            self.paused.get_or_insert(now);
        } else if let Some(start) = self.paused.take() {
            self.until += now.saturating_sub(start);
        }
    }

    fn expired(&self, now: u64) -> bool {
        self.paused.is_none() && now >= self.until
    }
}

struct State {
    hwnd: HWND,
    // the animated shape: current and velocity of width and height, logical px
    w: f32,
    h: f32,
    vw: f32,
    vh: f32,
    alpha: f32,       // the line at rest is dim, the rest opaque; 0 = off, hidden, or a fullscreen app
    hover: bool,      // the pointer opened it (after resting on the edge) and is still there
    pinned: bool,     // a click keeps it open, for PIN_MS
    block: bool,      // a right click or a still pointer closed it: it stays closed until the pointer has left
    enter: u64,       // when the pointer came into the island's zone (0: it is not there)
    left: u64,        // when it left
    pt: (i32, i32),   // where the pointer was last seen on the island
    moved: u64,       // and when it last moved there
    hot: Option<Btn>, // the button under the pointer
    hud: Option<Hud>,
    track: String, // the last title seen, to notice a new one
    phase: f32,    // the equalizer's animation clock
    shown: bool,
    through: bool,   // clicks go through the window (always, unless it is open)
    dirty: bool,     // something it shows changed: draw at the next step
    last_frame: Option<std::time::Instant>, // the tick of the last animation step: the spring runs on real time
    last_draw: u64,
    last_poll: u64,
    last_watch: u64,
    last_top: u64,
    burst: u64,     // a volume key was pressed: look often until this tick
    timer_end: u64, // the tick the timer runs out at, 0 = no timer
    // what watch() saw last, to notice a change
    vol: Option<(i32, bool)>,
    out: String,
    ac: Option<bool>,
    bright: Option<i32>,
    last_bright: u64,
    out_until: u64, // a screenshot is being taken: stay hidden until this tick
}

thread_local! {
    static ST: RefCell<State> = const { RefCell::new(State {
        hwnd: null_mut(), w: 0.0, h: 0.0, vw: 0.0, vh: 0.0, alpha: 0.0, hover: false, pinned: false, block: false, enter: 0, left: 0, pt: (0, 0), moved: 0,
        hot: None, hud: None, track: String::new(), phase: 0.0, shown: false, through: true, dirty: false, last_frame: None, last_draw: 0,
        last_poll: 0, last_watch: 0, last_top: 0, burst: 0, timer_end: 0, vol: None, out: String::new(), ac: None, bright: None,
        last_bright: 0, out_until: 0,
    }) };
}
thread_local! {
    static DATE_W: Cell<i32> = const { Cell::new(0) }; // how wide the open island last drew its date line, window px (0: not drawn)
}
static POLLING: AtomicBool = AtomicBool::new(false);
static HWND_ISL: AtomicIsize = AtomicIsize::new(0); // for the media events' threads and the keyboard hook

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hovering_preserves_the_remaining_alert_time() {
        let mut hud = Hud { glyph: "", text: String::new(), level: -1, until: 300, paused: None, key: false };
        hud.hold(250, true);
        hud.hold(720, true);
        assert!(!hud.expired(720));
        hud.hold(800, false);
        assert!(!hud.expired(849));
        assert!(hud.expired(850));
    }

    #[test]
    fn alerts_preserve_defaults_and_scale_independently() {
        assert!(!alerts_enabled(0, false));
        assert!(alerts_enabled(0, true));
        assert!(!alerts_enabled(1, true));
        assert!(alerts_enabled(2, false));
        assert_eq!(alert_percent(0), 100);
        assert_eq!(alert_percent(4), 180);
        assert_eq!(alert_dims(1.5, false), (294.0, 42.0));
        assert_eq!(alert_dims(1.5, true), (294.0, 48.0));
    }

    #[test]
    fn over_a_fullscreen_app_only_the_answer_to_a_key_shows() {
        // nothing has the screen: whatever it has to say shows
        assert!(!stays_away(Screen::Free, false) && !stays_away(Screen::Free, true));
        // a video or a borderless game: the volume, the brightness and the lock keys still answer, the rest waits
        assert!(stays_away(Screen::Full, false));
        assert!(!stays_away(Screen::Full, true));
        // a game that owns the screen: a window raised over it throws it out of full screen and minimizes it (#723)
        assert!(stays_away(Screen::Exclusive, false) && stays_away(Screen::Exclusive, true));
    }

    #[test]
    fn who_has_the_screen() {
        assert_eq!(screen_of(false, false, false), Screen::Free);
        assert_eq!(screen_of(false, true, false), Screen::Full);
        assert_eq!(screen_of(false, true, true), Screen::Exclusive);
        assert_eq!(screen_of(false, false, true), Screen::Free); // no fullscreen app in front: nothing to stay away from
        // "Show over full-screen apps too": the island is asked to stay whatever is in front
        assert_eq!(screen_of(true, true, false), Screen::Free);
        assert_eq!(screen_of(true, true, true), Screen::Free);
    }

    #[test]
    fn the_answer_to_a_key_is_told_from_the_other_changes() {
        ST.with_borrow_mut(|s| {
            s.flash(G_NOTE, "a track".into(), -1, 1000);
            assert!(s.hud.as_ref().is_some_and(|h| !h.key));
            s.answer(G_SUN, String::new(), 40, 1000);
            assert!(s.hud.as_ref().is_some_and(|h| h.key && h.level == 40));
            s.hud = None;
        });
    }

    #[test]
    fn opens_only_when_asked_and_shows_changes_small() {
        for rest in 0..3 {
            assert_eq!(target(true, false, rest, false, false, false), Size::Expanded);
            assert_eq!(target(true, true, rest, true, true, false), Size::Expanded);
            assert_eq!(target(false, true, rest, false, true, false), Size::Hud);
            assert_eq!(target(false, false, rest, true, true, false), Size::Compact); // a running timer shows its countdown
        }
    }

    #[test]
    fn at_rest_it_is_a_line_nothing_or_the_clock() {
        assert_eq!(target(false, false, 0, false, false, false), Size::Nub);
        assert_eq!(target(false, false, 1, false, false, false), Size::Hidden);
        assert_eq!(target(false, false, 2, false, false, false), Size::Compact);
        // the clock gets out of a maximized window's way
        assert_eq!(target(false, false, 2, false, true, false), Size::Nub);
        assert_eq!(target(false, false, 1, false, false, true), Size::Compact); // the stats show even with nothing at rest
        assert_eq!(target(false, false, 1, false, true, true), Size::Hidden); // not on a maximized window's title bar
        assert_eq!(target(false, false, 1, false, true, false), Size::Hidden);
    }

    #[test]
    fn nothing_keeps_it_open_for_good() {
        assert!(stays_open(true, 1000, false)); // the pointer is at work on it
        assert!(!stays_open(true, IDLE_MS, false)); // the pointer was left lying on it
        assert!(stays_open(false, 100, false) && !stays_open(false, GRACE_MS, false)); // the pointer left
        for over in [false, true] {
            assert!(stays_open(over, IDLE_MS, true)); // a click keeps it longer
            assert!(!stays_open(over, PIN_MS, true)); // but not for good
        }
    }

    #[test]
    fn the_line_at_rest_is_tiny() {
        assert!(NUB.0 <= 40.0 && NUB.1 <= 4.0 && NUB_ALPHA <= 0.5);
    }

    #[test]
    fn spring_settles_on_the_target() {
        let (mut x, mut v) = (0.0f32, 0.0f32);
        let mut peak = 0.0f32;
        for _ in 0..120 {
            (x, v) = spring(x, v, 100.0, 1.0 / 60.0);
            peak = peak.max(x);
        }
        assert!((x - 100.0).abs() < 0.5, "x = {x}");
        assert!(peak < 110.0, "overshoots too much: {peak}");
    }

    #[test]
    fn buttons_sit_inside_the_open_island_and_apart() {
        for (size, has_media) in [(EXPANDED, true), (EXPANDED_IDLE, false)] {
            for (timer, date_w) in [(false, 0), (true, 0), (false, sc(140)), (true, sc(400))] {
                let (w, h) = (sc(size.0 as i32), sc(size.1 as i32));
                let b = buttons(w, h, has_media, timer, date_w);
                // the date is a button only without a player, and only once it has been drawn
                assert_eq!(b.len(), if has_media { 8 } else if date_w > 0 { 5 } else { 4 });
                assert!(b.iter().all(|(r, _)| r.left >= 0 && r.right <= w && r.top >= 0 && r.bottom <= h && r.left < r.right));
                for (i, (a, _)) in b.iter().enumerate() {
                    for (c, _) in &b[i + 1..] {
                        assert!(a.right <= c.left || c.right <= a.left || a.bottom <= c.top || c.bottom <= a.top, "{timer} {has_media}");
                    }
                }
            }
        }
    }

    #[test]
    fn minutes_and_seconds() {
        assert_eq!((mmss(0), mmss(59_999), mmss(600_000), mmss(-5)), ("0:00".into(), "0:59".into(), "10:00".into(), "0:00".into()));
    }

    #[test]
    fn island_opacity_follows_taskbar_by_default_and_overrides_explicitly() {
        // Default (0 = Follow taskbar) preserves legacy behavior in every style.
        assert_eq!(decode_island_opacity(0), None);
        assert_eq!(encode_island_opacity(None), 0);
        assert_eq!(resolve_island_opacity(100, 0, false), 100);
        assert_eq!(resolve_island_opacity(70, 0, false), 70);
        assert_eq!(resolve_island_opacity(0, 0, false), 40);
        assert_eq!(resolve_island_opacity(0, 0, true), 100);

        // Explicit 0% works even if the taskbar is 100% solid, including in Oxid/macOS.
        assert_eq!(encode_island_opacity(Some(0)), 1);
        assert_eq!(decode_island_opacity(1), Some(0));
        assert_eq!(resolve_island_opacity(100, 1, false), 0);
        assert_eq!(resolve_island_opacity(100, 1, true), 0);

        // Explicit 100% works even if the taskbar is 0% transparent (#3290).
        assert_eq!(encode_island_opacity(Some(100)), 101);
        assert_eq!(decode_island_opacity(101), Some(100));
        assert_eq!(resolve_island_opacity(0, 101, false), 100);
        assert_eq!(resolve_island_opacity(0, 101, true), 100);

        // Intermediate values and out-of-range clamping.
        for pct in [30u8, 50, 55, 70, 80, 85] {
            let encoded = encode_island_opacity(Some(pct));
            assert_eq!(decode_island_opacity(encoded), Some(pct));
            assert_eq!(resolve_island_opacity(0, encoded, false), pct);
            assert_eq!(resolve_island_opacity(100, encoded, true), pct);
        }
        assert_eq!(encode_island_opacity(Some(255)), 101);
        assert_eq!(decode_island_opacity(500), Some(100));
        assert_eq!(resolve_island_opacity(250, 0, false), 100);
        assert_eq!(resolve_island_opacity(0, u32::MAX, false), 100);
    }

    #[test]
    fn island_opacity_alpha_conversion_and_compositing() {
        assert_eq!(opacity_to_alpha(0), 0);
        assert_eq!(opacity_to_alpha(40), 102);
        assert_eq!(opacity_to_alpha(50), 128);
        assert_eq!(opacity_to_alpha(100), 255);
        assert_eq!(opacity_to_alpha(200), 255);

        let bg = 0x0020_4060;
        let text = 0x00FF_FFFF;
        // 100% solid: background and text both keep full alpha inside mask.
        assert_eq!(composite_island_pixel(bg, bg, 255, 255, 255), 0xFF20_4060);
        assert_eq!(composite_island_pixel(bg, text, 255, 255, 255), 0xFFFF_FFFF);
        // 0% transparent background: background disappears, text stays fully opaque.
        assert_eq!(composite_island_pixel(bg, bg, 0, 255, 255), 0x0000_0000);
        assert_eq!(composite_island_pixel(bg, text, 0, 255, 255), 0xFFFF_FFFF);
        // Translucent background (50%): background fades, text stays opaque, animation fade scales both.
        assert_eq!(composite_island_pixel(bg, bg, 128, 255, 255), 0x8010_2030);
        assert_eq!(composite_island_pixel(bg, text, 128, 255, 255), 0xFFFF_FFFF);
        assert_eq!(composite_island_pixel(bg, text, 128, 255, 128), 0x8080_8080);
        // Outside mask: always zero.
        assert_eq!(composite_island_pixel(bg, text, 255, 0, 255), 0);
    }
}
