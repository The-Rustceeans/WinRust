//! Idle taskbar dimming (inspired by ChaoticSi1ence/TaskbarDimmer): darkens the primary and
//! secondary bars in place after a configurable idle delay, reveals on hover/keys/flyouts/menus,
//! and pauses under fullscreen or auto-hide with zero idle timer when disabled.
use super::*;

mod state;

pub(crate) use state::{
    DEFAULT_STRENGTH, DELAY_CHOICES, STRENGTH_CHOICES, darken_pixels,
};

use state::{BarDim, Config, NEAR_PX, delay_ms_of, next_tick_ms, rect_contains, rect_intersects, strength_pct};

thread_local! {
    static BARS: RefCell<HashMap<isize, BarDim>> = RefCell::new(HashMap::new());
    static TICK_MS: Cell<u32> = const { Cell::new(0) };
}

pub(crate) fn enabled() -> bool {
    opt(Opt::DimIdle) != 0
}

pub(crate) fn strength() -> u32 {
    strength_pct(opt(Opt::DimStrength))
}

pub(crate) fn delay_opt() -> u32 {
    opt(Opt::DimDelay)
}

/// Current dim intensity (`0..=255`) for `hwnd`; `0` when disabled or for non-bar windows.
pub(crate) fn amount(hwnd: HWND) -> u8 {
    if !enabled() {
        return 0;
    }
    BARS.with_borrow(|m| m.get(&(hwnd as isize)).map_or(0, |d| d.applied()))
}

fn config() -> Config {
    Config {
        enabled: enabled(),
        dim_pct: strength(),
        delay_ms: delay_ms_of(delay_opt()),
        animate: winrust_common::motion::enabled(),
    }
}

unsafe fn is_visible(hwnd: HWND) -> bool {
    !hwnd.is_null() && IsWindowVisible(hwnd) != 0
}

unsafe fn own_ui_foreground() -> bool {
    let fg = GetForegroundWindow();
    if fg.is_null() {
        return false;
    }
    let mut pid = 0u32;
    GetWindowThreadProcessId(fg, &mut pid);
    if pid != std::process::id() {
        return false;
    }
    // Bar Settings: the dimming stays visible while it is adjusted. A pinned snip can keep the focus for hours.
    let mut cls = [0u16; 64];
    let n = GetClassNameW(fg, cls.as_mut_ptr(), cls.len() as i32).max(0) as usize;
    !matches!(String::from_utf16_lossy(&cls[..n]).as_str(), "WinRustBarSettings" | "WinRustSnipPin")
}

unsafe fn global_reveal() -> bool {
    GetAsyncKeyState(VK_LWIN as i32) < 0
        || GetAsyncKeyState(VK_RWIN as i32) < 0
        || fly::any_open()
        || hist::is_open()
        || SWITCHING.load(Relaxed)
        || is_visible(SWWND.get())
        || is_visible(TRAYFLY.get())
        || thumbs::preview_of() != NONE
        || is_visible(thumbs::PVWND.get())
        || is_visible(TIPWND.get())
        || BUTTON_DRAG.with_borrow(|d| d.is_some())
        || tray::drag_is_active()
        || own_ui_foreground()
}

/// Every open classic menu: a submenu lies above the menu that touches the bar.
unsafe fn classic_menu_rects() -> Vec<[i32; 4]> {
    let class = wide("#32768");
    let mut rects = Vec::new();
    let mut menu = null_mut();
    loop {
        menu = FindWindowExW(null_mut(), menu, class.as_ptr(), null());
        if menu.is_null() {
            return rects;
        }
        let mut mr: RECT = zeroed();
        if is_visible(menu) && GetWindowRect(menu, &mut mr) != 0 {
            rects.push([mr.left, mr.top, mr.right, mr.bottom]);
        }
    }
}

unsafe fn set_timer(main: HWND, want: Option<u32>) {
    let next = want.unwrap_or(0);
    if TICK_MS.get() == next {
        return;
    }
    if next == 0 {
        KillTimer(main, DIM_TIMER);
        TICK_MS.set(0);
    } else if SetTimer(main, DIM_TIMER, next, None) != 0 {
        TICK_MS.set(next);
    }
}

pub(crate) unsafe fn sync(main: HWND) {
    tick(main);
}

pub(crate) unsafe fn wake(main: HWND) {
    if !main.is_null() && enabled() {
        tick(main);
    }
}

pub(crate) unsafe fn shutdown(main: HWND) {
    set_timer(main, None);
    BARS.with_borrow_mut(|m| m.clear());
}

pub(crate) unsafe fn tick(main: HWND) {
    if main.is_null() {
        return;
    }
    let cfg = config();
    if !cfg.enabled {
        set_timer(main, None);
        let to_redraw: Vec<HWND> = BARS.with_borrow_mut(|m| {
            let dirty = m.iter().filter(|(_, d)| d.applied() > 0).map(|(&h, _)| h as HWND).collect();
            m.clear();
            dirty
        });
        for w in to_redraw {
            if IsWindow(w) != 0 {
                InvalidateRect(w, null(), 0);
            }
        }
        return;
    }

    let now = now_ms();
    let main_hidden = BAR_P.get() <= 0.0 || !is_visible(main);
    // On its way out or in the bar keeps the dimming it has: brightening first would flash.
    let main_sliding = !main_hidden && BAR_P.get() < 1.0;
    let mut targets: Vec<(HWND, bool)> = vec![(main, main_hidden)];
    for (w, _) in second::bars() {
        targets.push((w, !is_visible(w)));
    }

    let reveal_all = global_reveal();
    let menu_rects = classic_menu_rects();
    let mut pt = POINT { x: 0, y: 0 };
    GetCursorPos(&mut pt);

    let mut any_visible = false;
    let mut any_animating = false;
    let mut any_near = false;
    let mut dirty: Vec<HWND> = Vec::new();

    BARS.with_borrow_mut(|map| {
        map.retain(|&k, _| targets.iter().any(|&(w, _)| w as isize == k));
        for &(w, base_hidden) in &targets {
            if w == main && main_sliding {
                any_visible = true;
                continue;
            }
            let mut wr: RECT = zeroed();
            let got = GetWindowRect(w, &mut wr) != 0;
            let br = [wr.left, wr.top, wr.right, wr.bottom];
            let empty = !got || br[2] <= br[0] || br[3] <= br[1];
            let hidden = base_hidden || empty;
            let hover = !hidden && (rect_contains(br, pt.x, pt.y, 0) || (w == main && mac_dock() && shelf::under(pt)));
            let menu_near = !hidden && menu_rects.iter().any(|&mr| rect_intersects(mr, br, 8));
            let near = !hidden && rect_contains(br, pt.x, pt.y, NEAR_PX);
            let out = map.entry(w as isize).or_default().step(now, hidden, reveal_all || hover || menu_near, cfg);
            if !hidden {
                any_visible = true;
                any_animating |= out.animating;
                any_near |= near;
            }
            if out.changed {
                dirty.push(w);
            }
        }
    });

    for w in dirty {
        InvalidateRect(w, null(), 0);
    }
    set_timer(main, next_tick_ms(true, any_visible, any_animating, any_near));
}
