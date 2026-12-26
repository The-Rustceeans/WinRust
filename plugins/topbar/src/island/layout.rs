//! topbar: Dynamic Island state queries, sizing, spring physics, and button layout.

use super::*;

impl State {
    /// Closes the open island: it stays closed until the pointer has left.
    pub(super) fn fold(&mut self) {
        (self.hover, self.pinned, self.block) = (false, false, true);
        self.hud = None;
    }
    pub(super) fn flash(&mut self, glyph: &'static str, text: String, level: i32, ms: u64) {
        self.hud = Some(Hud { glyph, text, level, until: now() + ms, paused: None, key: false });
        self.dirty = true;
    }
    /// The answer to a key the user just pressed (the volume, the brightness, a lock key). Unlike what happens by
    /// itself (a new track, the charger, a reminder) it is shown over a fullscreen app as well: see `stays_away`.
    pub(super) fn answer(&mut self, glyph: &'static str, text: String, level: i32, ms: u64) {
        self.flash(glyph, text, level, ms);
        if let Some(hud) = &mut self.hud {
            hud.key = true;
        }
    }
}

pub(super) fn on() -> bool {
    crate::opt(Opt::Island) != 0
}
pub(super) fn notch() -> bool {
    crate::opt(Opt::IslandNotch) != 0
}
/// What is left at rest: 0 the line, 1 nothing, 2 a pill with the clock.
pub(super) fn rest_mode() -> u32 {
    crate::opt(Opt::IslandRest).min(2)
}
/// It shows changes by itself.
pub(crate) fn alerts_enabled(setting: u32, island: bool) -> bool {
    setting == 2 || (setting == 0 && island)
}

pub(crate) fn hud_on() -> bool {
    alerts_enabled(crate::opt(Opt::IslandQuiet), on())
}
/// The same, unless "Do not disturb" holds them back now.
pub(crate) fn alerting() -> bool {
    hud_on() && !crate::quiet::on()
}

pub(crate) const SIZES: [(u32, u32); 5] = [(1, 80), (0, 100), (2, 125), (3, 150), (4, 180)];

pub(super) fn alert_percent(setting: u32) -> u32 {
    SIZES.iter().find(|v| v.0 == setting).map_or(100, |v| v.1)
}

pub(super) fn alert_scale() -> f32 {
    alert_percent(crate::opt(Opt::IslandAlertSize)) as f32 / 100.0
}

pub(crate) unsafe fn preview_size(value: u32) {
    let sample = format!("{}%", alert_percent(value));
    ST.with_borrow_mut(|s| s.flash(G_BELL, sample, -1, 1800));
    update();
}

pub(super) fn alert_dims(zoom: f32, notched: bool) -> (f32, f32) {
    (HUD.0 * zoom, (HUD.1 + if notched { NOTCH_EXTRA } else { 0.0 }) * zoom)
}
pub(super) fn media() -> Option<crate::quick::Media> {
    crate::quick::MEDIA.lock().ok().and_then(|m| m.clone())
}
pub(super) fn now() -> u64 {
    unsafe { GetTickCount64() }
}

/// A fullscreen game, video or presentation, as Windows itself reports it (QUNS_BUSY / D3D fullscreen / presentation).
/// Not the bar's own rule: a maximized app must never hide the island.
/// Asked at most twice a second (it is not free, and every animation frame wants it).
unsafe fn fullscreen_app() -> bool {
    // the bar's own look at the window in front comes first: Windows' answer below needs Explorer's taskbar, which is
    // not there under WinRust (it then says nothing at all, and the island stood over videos and games)
    if FULLSCREEN.load(Relaxed) {
        return true;
    }
    thread_local! { static FS: Cell<(u64, bool)> = const { Cell::new((0, false)) }; }
    let (at, v) = FS.get();
    if now().saturating_sub(at) < 500 {
        return v;
    }
    let v = crate::quns_fullscreen();
    FS.set((now(), v));
    v
}

/// Who has the screen now. `everywhere`: the island was asked to stay over games and videos too (IslandFullscreen).
/// `exclusive` only tells a fullscreen app that owns the screen from one that does not: by itself it hides nothing.
pub(super) fn screen_of(everywhere: bool, full: bool, exclusive: bool) -> Screen {
    if everywhere || !full {
        Screen::Free
    } else if exclusive {
        Screen::Exclusive
    } else {
        Screen::Full
    }
}
/// Asked at most twice a second, like `fullscreen_app`.
unsafe fn exclusive_app() -> bool {
    thread_local! { static EX: Cell<(u64, bool)> = const { Cell::new((0, false)) }; }
    let (at, v) = EX.get();
    if at != 0 && now().saturating_sub(at) < 500 {
        return v;
    }
    let v = crate::exclusive_fullscreen();
    EX.set((now(), v));
    v
}
pub(super) unsafe fn screen() -> Screen {
    if crate::opt(Opt::IslandFullscreen) != 0 {
        return Screen::Free; // asked to stay over games and videos too
    }
    let full = fullscreen_app();
    screen_of(false, full, full && exclusive_app())
}

/// Does the island stay away now? Over a fullscreen app it does, but for the answer to a key the user just pressed
/// (`key`: the volume, the brightness, a lock key), which said nothing at all over a video. Over a game that owns the
/// screen nothing is shown, whatever it is: a window raised there throws the game out of full screen and minimizes
/// it (#723).
pub(super) fn stays_away(screen: Screen, key: bool) -> bool {
    match screen {
        Screen::Free => false,
        Screen::Full => !key,
        Screen::Exclusive => true,
    }
}

/// Does the open island stay open? `over`: the pointer is on it; `quiet`: ms since the pointer last moved there, or
/// since it left; `pinned`: a click asked to keep it. Nothing keeps it open for good.
pub(super) fn stays_open(over: bool, quiet: u64, pinned: bool) -> bool {
    quiet < if pinned { PIN_MS } else if over { IDLE_MS } else { GRACE_MS }
}

/// Which size the island wants now. Pure, so the rules have tests. `open`: the pointer opened it or a click keeps it
/// open; `hud`: it has a change to show; `rest`: the setting (rest_mode); `covered`: a maximized window is under it.
pub(super) fn target(open: bool, hud: bool, rest: u32, timer: bool, covered: bool, stats: bool) -> Size {
    if open {
        Size::Expanded
    } else if hud {
        Size::Hud
    } else if timer {
        Size::Compact // its countdown: the user asked for it
    } else if stats && !covered {
        Size::Compact // the stats live in the clock pill, whatever is left at rest
    } else {
        match rest {
            1 => Size::Hidden,
            2 if !covered => Size::Compact,
            _ => Size::Nub, // also the clock pill over a maximized window: it would sit on the title bar or the tabs
        }
    }
}

pub(super) fn dims(s: Size, wide: bool, has_media: bool) -> (f32, f32) {
    let (w, h) = match s {
        Size::Hidden => (NUB.0, 2.0),
        Size::Nub => NUB,
        Size::Compact if wide => COMPACT_WIDE,
        Size::Compact if stats() => (COMPACT_STATS.0 + if matches!(crate::opt(Opt::NetWidget), 2 | 3) { 48.0 } else { 0.0 }, COMPACT_STATS.1),
        Size::Compact => COMPACT,
        Size::Hud => return alert_dims(alert_scale(), notch()),
        Size::Expanded if has_media => EXPANDED,
        Size::Expanded => EXPANDED_IDLE,
        Size::Agent => COMPACT_STATS,
        Size::Card => card::SIZE,
    };
    // the notch's extra height is for what it shows; the line at rest stays as thin as it is
    (w, h + if notch() && !matches!(s, Size::Hidden | Size::Nub) { NOTCH_EXTRA } else { 0.0 })
}

/// One step of a critically-damped-ish spring toward `to` (Apple's island overshoots a touch: so does this).
pub(super) fn spring(mut x: f32, mut v: f32, to: f32, dt: f32) -> (f32, f32) {
    const K: f32 = 700.0; // stiffness: open / close in about a quarter second
    const D: f32 = 48.0; // damping: a hint of overshoot
    // small fixed sub-steps: a late frame (50 ms) must not make the spring blow up
    let n = (dt / 0.004).ceil().max(1.0) as u32;
    let h = dt / n as f32;
    for _ in 0..n {
        v += (K * (to - x) - D * v) * h;
        x += v * h;
    }
    (x, v)
}

/// The window's top-left y in screen px: under a bar at the top, else at the screen edge (a notch touches it).
pub(super) unsafe fn top_y() -> i32 {
    edge_y() + if notch() { 0 } else { sc(TOP_GAP as i32) }
}

/// The y the island's zone starts at: the screen's top edge, or the lower edge of a bar that is there.
pub(super) unsafe fn edge_y() -> i32 {
    crate::barmon::top() + if at_top() { bar_h() } else { 0 }
}

/// The open island's buttons, in window px. With a player: the track's name, its position line and previous, play / pause, next at the
/// left of the bottom row. Always: mute, the next sound output, a screenshot and the timer (wider while it runs: it
/// shows the time left) at the right, in the bottom row with a player and beside the clock without one. Without a player
/// the date line under the clock (`date_w` px wide, 0 when it is not drawn) opens the month; it stops short of the battery.
pub(super) fn buttons(w: i32, h: i32, has_media: bool, timer: bool, date_w: i32) -> Vec<(RECT, Btn)> {
    let mut v = Vec::with_capacity(9);
    if !has_media && date_w > 0 {
        let cy = h - sc(19);
        v.push((RECT { left: sc(9), top: cy - sc(12), right: (sc(25) + date_w).min(w - sc(104)), bottom: cy + sc(12) }, Btn::Date));
    }
    let cy = h - sc(if has_media { 22 } else { 57 });
    let sq = |x: i32, d: i32| RECT { left: x, top: cy - d / 2, right: x + d, bottom: cy - d / 2 + d };
    if has_media {
        // the note and the track's name: open the player (a notch's extra height is above them)
        if crate::opt(Opt::IslandNoOpen) == 0 {
            let top = h - sc(EXPANDED.1 as i32) + sc(8);
            v.push((RECT { left: sc(10), top, right: w - sc(10), bottom: top + sc(43) }, Btn::Source));
        }
        v.push((RECT { left: sc(14), top: h - sc(53), right: w - sc(14), bottom: h - sc(39) }, Btn::Seek));
        v.push((sq(sc(14), sc(26)), Btn::Prev));
        v.push((sq(sc(46), sc(30)), Btn::Play));
        v.push((sq(sc(82), sc(26)), Btn::Next));
    }
    let tw = sc(if timer { 54 } else { 26 });
    let mut x = w - sc(14) - tw;
    v.push((RECT { left: x, top: cy - sc(13), right: x + tw, bottom: cy - sc(13) + sc(26) }, Btn::Timer));
    for b in [Btn::Shot, Btn::Output, Btn::Mute] {
        x -= sc(32);
        v.push((sq(x, sc(26)), b));
    }
    v
}

/// How far below the island's top the month from its date starts, logical px: clear of the clock pill at rest.
pub(super) fn month_gap() -> i32 {
    (COMPACT.1 + if notch() { NOTCH_EXTRA } else { 0.0 }) as i32 + 10
}

/// The open island is tall enough for its buttons (they appear once it has grown).
pub(super) fn has_controls(h: i32) -> bool {
    h > sc(68)
}

pub(super) fn hit(r: &RECT, x: i32, y: i32) -> bool {
    x >= r.left && x < r.right && y >= r.top && y < r.bottom
}

pub(super) fn mmss(ms: i64) -> String {
    let s = (ms / 1000).max(0);
    format!("{}:{:02}", s / 60, s % 60)
}

/// Where the track is now: a playing one has moved on since its position was read.
pub(super) fn pos_now(m: &crate::quick::Media) -> i64 {
    let on = if m.playing { crate::quick::wall_ms().saturating_sub(m.at) as i64 } else { 0 };
    (m.pos + on).clamp(0, m.len.max(0))
}
