//! Hover preview state, hold hysteresis, media detection, and snap-group layout.

use super::*;
use super::icons::{CardIcon, Thumbnail, fit_thumbnail};
use super::thumbbar::TbButton;

// ---------- previews above an app button ----------

#[derive(Clone)]
pub(super) enum PreviewCard {
    Window(HWND),
    Group {
        members: Vec<(HWND, RECT)>,
        work: RECT,
        focus: HWND,
    },
}

impl PreviewCard {
    pub(super) fn is_group(&self) -> bool {
        matches!(self, PreviewCard::Group { .. })
    }

    pub(super) fn window_hwnd(&self) -> Option<HWND> {
        match *self {
            PreviewCard::Window(w) => Some(w),
            PreviewCard::Group { .. } => None,
        }
    }
}

#[derive(Default)]
pub(super) struct PvState {
    pub(super) cards: Vec<PreviewCard>,
    pub(super) rects: Vec<RECT>,
    pub(super) thumbs: Vec<Vec<Option<Thumbnail>>>,
    pub(super) icons: Vec<Vec<CardIcon>>,
    pub(super) sep_y: Option<i32>,
    pub(super) sel: Option<usize>,
    pub(super) media: Vec<bool>,
    pub(super) media_hot: Option<(usize, u8)>,
    pub(super) tb: Vec<Vec<TbButton>>,
    pub(super) cx: i32, // the button's screen x or y, before the popup is clamped to its monitor
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum PreviewHold {
    Hover, // hides 300 ms after the pointer leaves both the preview and its button
    WaitingRelease, // opened from a menu header: ignore releasing the click that opened it
    Pinned(isize), // stays up until hovered, Escape, another flyout, focus change, or an outside click
}

#[derive(Clone, Copy)]
pub(super) struct HoldInput {
    pub(super) inside: bool,
    pub(super) on_btn: bool,
    pub(super) down: bool,
    pub(super) esc: bool,
    pub(super) fly_open: bool,
    pub(super) fg: isize,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum HoldStep {
    Keep(PreviewHold, u64),
    Hide,
}

pub(super) fn step_hold(hold: PreviewHold, away: u64, now: u64, i: HoldInput) -> HoldStep {
    if i.fly_open {
        return HoldStep::Hide; // never leave a preview sitting behind an open menu or flyout
    }
    match hold {
        PreviewHold::Hover => {
            if i.inside || i.on_btn {
                HoldStep::Keep(PreviewHold::Hover, 0)
            } else if away == 0 {
                HoldStep::Keep(PreviewHold::Hover, now)
            } else if now.saturating_sub(away) > 300 {
                HoldStep::Hide // a short grace period: the pointer crosses the gap between the button and the previews
            } else {
                HoldStep::Keep(PreviewHold::Hover, away)
            }
        }
        PreviewHold::WaitingRelease => {
            if i.esc {
                HoldStep::Hide
            } else if i.down {
                HoldStep::Keep(PreviewHold::WaitingRelease, 0)
            } else if i.inside || i.on_btn {
                HoldStep::Keep(PreviewHold::Hover, 0)
            } else {
                HoldStep::Keep(PreviewHold::Pinned(i.fg), 0)
            }
        }
        PreviewHold::Pinned(saved_fg) => {
            if i.esc || (!i.inside && (i.down || i.fg != saved_fg)) {
                HoldStep::Hide
            } else if i.inside || i.on_btn {
                HoldStep::Keep(PreviewHold::Hover, 0)
            } else {
                HoldStep::Keep(PreviewHold::Pinned(saved_fg), 0)
            }
        }
    }
}

pub(crate) unsafe fn mouse_down() -> bool {
    (GetAsyncKeyState(VK_LBUTTON as i32) | GetAsyncKeyState(VK_RBUTTON as i32) | GetAsyncKeyState(VK_MBUTTON as i32)) < 0
}

thread_local! {
    pub(crate) static PVWND: Cell<HWND> = const { Cell::new(null_mut()) };
    pub(super) static PV: RefCell<PvState> = RefCell::new(PvState::default());
    pub(super) static PV_GEN: Cell<u64> = const { Cell::new(0) }; // bumped on every layout/hide so WM_PAINT never overwrites newer state
    pub(super) static PV_BAR: Cell<HWND> = const { Cell::new(null_mut()) }; // the other monitor's bar the previews are over, null: the main one
    pub(super) static PV_BTN: Cell<i32> = const { Cell::new(NONE) };
    pub(super) static PV_AWAY: Cell<u64> = const { Cell::new(0) };
    pub(super) static PV_HOLD: Cell<PreviewHold> = const { Cell::new(PreviewHold::Hover) };
}

/// Executable and AppUserModelID are alternative matches. Only open the shell property store on a miss.
pub(super) fn matches_media_window(app_id: &str, exe: &str, aumid: impl FnOnce() -> String) -> bool {
    crate::quick::media_matches_app(app_id, exe, "") || crate::quick::media_matches_app(app_id, "", &aumid())
}

/// Which of `wins` belong to the active SMTC media session: only these cards carry the transport strip, so the
/// controls never sit on a window the media does not belong to. The session names its app (an AppUserModelID or exe);
/// when several windows of that app could be the player and the track title is distinctive, only the windows whose own
/// title carries the track count.
unsafe fn media_for(wins: &[HWND]) -> Vec<bool> {
    let Some((app_id, title)) = crate::quick::MEDIA.lock().ok().and_then(|g| {
        g.as_ref().filter(|m| !m.app_id.trim().is_empty()).map(|m| (m.app_id.clone(), m.title.clone()))
    }) else {
        return vec![false; wins.len()];
    };
    let matched: Vec<bool> = wins.iter().map(|&w| matches_media_window(&app_id, &exe_of(w), || win_aumid(w))).collect();
    if matched.iter().filter(|&&on| on).count() > 1 && title.trim().len() >= 4 {
        let titles: Vec<String> = wins.iter().map(|&w| win_title(w)).collect();
        narrow_by_title(&matched, &titles, &title)
    } else {
        matched
    }
}

/// Narrows `matched` to the windows whose title carries the track, when that leaves some but not all of them out
/// (none: the player names the track differently than the window does; all: it is no distinction). `matched` and
/// `titles` run parallel.
pub(super) fn narrow_by_title(matched: &[bool], titles: &[String], track: &str) -> Vec<bool> {
    let needle = track.trim().to_lowercase();
    let narrowed: Vec<bool> = matched.iter().zip(titles).map(|(&on, t)| on && t.to_lowercase().contains(&needle)).collect();
    let of = matched.iter().filter(|&&on| on).count();
    let with = narrowed.iter().filter(|&&on| on).count();
    if with > 0 && with < of { narrowed } else { matched.to_vec() }
}

/// The session's flags lifted to card order: a group card never carries the transport strip, a window card
/// carries it when its window belongs to the session. Runs parallel to `cards`, so the painter, the hit tests
/// and the refresh all index by card.
pub(super) fn media_flags(cards: &[PreviewCard]) -> Vec<bool> {
    let flags = unsafe { media_for(&pv_window_hwnds(cards)) };
    let mut k = 0;
    cards.iter().map(|c| if c.window_hwnd().is_some() { k += 1; flags[k - 1] } else { false }).collect()
}

/// The bottom-strip flag per card: a card carries the strip when it belongs to the media session or its window
/// registered thumbnail-toolbar buttons (#1813). Runs parallel to `cards`.
pub(super) fn strip_flags(cards: &[PreviewCard], tb: &[Vec<TbButton>]) -> Vec<bool> {
    media_flags(cards).iter().zip(tb).map(|(&m, t)| m || !t.is_empty()).collect()
}

fn pv_window_hwnds(cards: &[PreviewCard]) -> Vec<HWND> {
    cards.iter().filter_map(PreviewCard::window_hwnd).collect()
}

/// Pure layout for preview popup cards: group cards (if any) on top, optional horizontal divider, window cards below.
/// Returns `(card_rects, sep_y, total_w, total_h)` with `pad` included on all four sides.
pub(super) fn layout_pv_rects(group_n: usize, win_n: usize, aw: i32, ah: i32, cw: i32, group_ch: i32, win_ch: i32, gap: i32, pad: i32) -> (Vec<RECT>, Option<i32>, i32, i32) {
    if group_n == 0 {
        let (mut rects, tw, th) = grid(win_n, aw, ah, cw, win_ch, gap);
        for r in &mut rects {
            *r = RECT { left: r.left + pad, top: r.top + pad, right: r.right + pad, bottom: r.bottom + pad };
        }
        return (rects, None, tw + 2 * pad, th + 2 * pad);
    }
    if win_n == 0 {
        let (mut rects, tw, th) = grid(group_n, aw, ah, cw, group_ch, gap);
        for r in &mut rects {
            *r = RECT { left: r.left + pad, top: r.top + pad, right: r.right + pad, bottom: r.bottom + pad };
        }
        return (rects, None, tw + 2 * pad, th + 2 * pad);
    }
    let half_h = ((ah - gap) / 2).max(1);
    let (mut g_rects, gw, gh) = grid(group_n, aw, half_h, cw, group_ch, gap);
    let (mut w_rects, ww, wh) = grid(win_n, aw, half_h, cw, win_ch, gap);
    let tw = gw.max(ww);
    let gx0 = pad + (tw - gw) / 2;
    let wx0 = pad + (tw - ww) / 2;
    let wy0 = pad + gh + gap;
    for r in &mut g_rects {
        *r = RECT { left: r.left + gx0, top: r.top + pad, right: r.right + gx0, bottom: r.bottom + pad };
    }
    for r in &mut w_rects {
        *r = RECT { left: r.left + wx0, top: r.top + wy0, right: r.right + wx0, bottom: r.bottom + wy0 };
    }
    let sep_y = pad + gh + gap / 2;
    g_rects.extend(w_rects);
    (g_rects, Some(sep_y), tw + 2 * pad, gh + gap + wh + 2 * pad)
}

pub(super) fn group_canvas(card: &RECT, work: RECT) -> Option<RECT> {
    let area = preview_area_with(card, false);
    fit_thumbnail(area, SIZE { cx: work.right - work.left, cy: work.bottom - work.top })
}

pub(super) fn group_pane_rect(canvas: RECT, work: RECT, pane: RECT, gap: i32) -> Option<RECT> {
    let c = [canvas.left, canvas.top, canvas.right, canvas.bottom];
    let w = [work.left, work.top, work.right, work.bottom];
    let p = [pane.left, pane.top, pane.right, pane.bottom];
    snap_group::project_pane(c, w, p, gap).map(|r| RECT { left: r[0], top: r[1], right: r[2], bottom: r[3] })
}

pub(super) fn app_label(exe: &str, title: &str) -> String {
    if exe.is_empty() || is_host(exe) {
        return title.trim().to_string();
    }
    let stem = std::path::Path::new(exe).file_stem().and_then(|s| s.to_str()).unwrap_or("");
    if stem.is_empty() {
        return title.trim().to_string();
    }
    let mut chars = stem.chars();
    chars.next().map_or_else(String::new, |c| c.to_uppercase().collect::<String>() + chars.as_str())
}

pub(super) unsafe fn group_title(members: &[(HWND, RECT)]) -> String {
    let mut names: Vec<String> = Vec::new();
    for &(w, _) in members {
        let exe = exe_of(w);
        let name = app_label(&exe, &win_title(w));
        if !name.is_empty() && !names.iter().any(|n| n.eq_ignore_ascii_case(&name)) {
            names.push(name);
        }
    }
    let base = t!("Группа", "Group", ar: "مجموعة", ja: "グループ", pt: "Grupo", zh: "组", es: "Grupo", tw: "群組", uk: "Група", fr: "Groupe", de: "Gruppe", tr: "Grup", it: "Gruppo");
    if names.is_empty() {
        format!("{base} ({})", members.len())
    } else if names.len() == 1 {
        format!("{base} · {} ({})", names[0], members.len())
    } else {
        format!("{base} · {}", names.join(", "))
    }
}


thread_local! {
    pub(super) static DRAG_CARD: Cell<Option<(HWND, i32, i32)>> = const { Cell::new(None) };
}

pub(super) fn move_card(cards: &mut Vec<PreviewCard>, source: HWND, to: usize) -> bool {
    let Some(from) = cards.iter().position(|c| c.window_hwnd() == Some(source)) else { return false };
    if from == to || cards.get(to).and_then(PreviewCard::window_hwnd).is_none() { return false; }
    let card = cards.remove(from);
    cards.insert(to, card);
    true
}

#[test]
fn port_move_cards() {
    let mut cards = vec![PreviewCard::Group { members: vec![], work: RECT::default(), focus: null_mut() }];
    cards.extend((1..=3).map(|w| PreviewCard::Window(w as HWND)));
    assert!(!move_card(&mut cards, 1 as HWND, 0));
    assert!(!move_card(&mut cards, 1 as HWND, 1));
    assert!(!move_card(&mut cards, 1 as HWND, 99));
    assert!(!move_card(&mut cards, 99 as HWND, 1));
    assert!(move_card(&mut cards, 1 as HWND, 3));
    assert_eq!(cards.iter().filter_map(PreviewCard::window_hwnd).collect::<Vec<_>>(), [2 as HWND, 3 as HWND, 1 as HWND]);
    assert!(move_card(&mut cards, 1 as HWND, 1));
    assert_eq!(cards[1].window_hwnd(), Some(1 as HWND));
    assert!(cards[0].is_group());
}

pub(super) unsafe fn begin_drag(hwnd: HWND, x: i32, y: i32) {
    if i18n::reg::get_dword(r"HKCU\Software\WinRust\Enhancements", "DragPreviews") != Some(1) { return; }
    let source = PV.with_borrow(|p| {
        let k = card_at(&p.rects, x, y)?;
        let rect = p.rects.get(k)?;
        let n = p.tb.get(k).map_or(0, Vec::len);
        let hit = if n > 0 { tb_hit(rect, n, x, y) } else { media_hit(rect, x, y) };
        if close_hot(hwnd, rect) || (p.media.get(k).copied().unwrap_or(false) && hit.is_some()) { return None; }
        p.cards.get(k)?.window_hwnd()
    });
    if let Some(w) = source {
        SetCapture(hwnd);
        if GetCapture() == hwnd { DRAG_CARD.set(Some((w, x, y))); }
    }
}
