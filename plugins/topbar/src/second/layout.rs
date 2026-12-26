//! Secondary bar layout, tray icon selection, and hit testing.

use super::*;
use super::monitors::invalidate;

/// (left of the first button, button width) for `n` buttons on a bar `w` wide whose right `side` pixels hold the tray
/// and the clock. Centred on the whole bar like the main one, pushed left only when the row would reach the right group;
/// keeping `side` free at both ends halved the room on a narrow (portrait) monitor and shrank every button.
pub(super) fn row(w: i32, n: i32, gap: i32, min: i32, max: i32, side: i32, left: bool) -> (i32, i32) {
    let n = n.max(1);
    let room = (w - side - 2 * gap).max(1);
    let bw = ((room + gap) / n - gap).clamp(min, max);
    let used = n * (bw + gap) - gap;
    (if left { gap } else { ((w - used) / 2).min(w - side - gap - used).max(gap) }, bw)
}

/// The right group of a bar: the widgets (`widgets_w` px), the tray (the chevron, then `icons` cells `cell` px wide) and the
/// clock (`clock_w` px), each hidden by its setting (topbar-second-no-widgets.txt, -no-tray.txt, -no-clock.txt). Plain numbers in this bar's
/// pixels, so the slots, the hit test, the paint and the tray's icon rectangles all place it the same way.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Side {
    pub(super) tray: bool,
    pub(super) clock: bool,
    pub(super) icons: usize, // the tray icons shown: 0 with the tray hidden
    pub(super) clock_w: i32, // 0 with the clock hidden: the tray then meets the bar's right edge
    pub(super) cell: i32,
    pub(super) widgets_w: i32, // 0 without widgets
}

impl Side {
    pub(super) fn new(tray: bool, clock: bool, icons: usize, clock_w: i32, cell: i32) -> Side {
        Side { tray, clock, icons: if tray { icons } else { 0 }, clock_w: if clock { clock_w.max(0) } else { 0 }, cell: cell.max(1), widgets_w: 0 }
    }

    pub(super) fn with_widgets(self, widgets_w: i32) -> Side {
        Side { widgets_w: widgets_w.max(0), ..self }
    }

    /// The room the row of buttons leaves free on the right: the clock, the chevron, the icons shown and the widgets, 0 with all hidden.
    pub(super) fn width(&self) -> i32 {
        self.widgets_w + self.clock_w + if self.tray { (self.icons as i32 + 1) * self.cell } else { 0 }
    }

    /// Left edge of tray cell `k` (the chevron is the leftmost, k = 0) on a bar `width` wide.
    pub(super) fn tray_x(&self, width: i32, k: usize) -> i32 {
        width - self.clock_w - (self.icons as i32 + 1 - k as i32) * self.cell
    }

    /// Left edge of the widgets, the leftmost of the group.
    pub(super) fn widgets_x(&self, width: i32) -> i32 {
        width - self.width()
    }

    /// CLOCK, CHEV or TAPP + the icon's place at `x` on a bar `width` wide, NONE on the widgets and right of the last cell when no clock follows,
    /// None left of the group (all of the bar when nothing is shown there): the buttons' side.
    pub(super) fn hit(&self, width: i32, x: i32) -> Option<i32> {
        if self.clock && x >= width - self.clock_w {
            return Some(CLOCK);
        }
        if !self.tray || x < self.tray_x(width, 0) {
            return (self.widgets_w > 0 && x >= self.widgets_x(width)).then_some(NONE); // a widget is no button
        }
        Some(match ((x - self.tray_x(width, 0)) / self.cell) as usize {
            0 => CHEV,
            k if k <= self.icons => TAPP + k as i32 - 1,
            _ => NONE,
        })
    }
}

/// A button is about 1.5x the icon wide with a hair of air between buttons: tighter than Windows' 8 px padding so the row
/// stays compact while the icons themselves are large (24 px through the app icon size, see `icon_px`).
pub(super) const BTN_W: i32 = 36; // button width, logical px
const BTN_GAP: i32 = 2; // gap between buttons, logical px

pub(super) fn clock_w() -> i32 {
    // Measure under at_monitor's scale (kept until a font, the scale or a text changes). The paint rectangle also leaves
    // a 6 px outer inset.
    super::clock_width::clock_cell() + sc(6)
}

pub(super) const CHEV: i32 = -20; // chooses the tray icons of this monitor
const TRAY_W: i32 = 28; // one tray cell, logical px

/// topbar-tray-monitors.txt: one "left,top<TAB>icon key" line per icon kept on a monitor.
pub(super) fn kept(file: &str, monitor: [i32; 4]) -> Vec<String> {
    let id = format!("{},{}\t", monitor[0], monitor[1]);
    file.lines().filter_map(|l| l.strip_prefix(&id)).map(str::to_string).collect()
}

pub(super) fn flipped(file: &str, monitor: [i32; 4], key: &str) -> String {
    let line = format!("{},{}\t{key}", monitor[0], monitor[1]);
    let mut v: Vec<&str> = file.lines().filter(|l| *l != line).collect();
    if v.len() == file.lines().count() {
        v.push(&line);
    }
    v.join("\n")
}

fn tray_file() -> PathBuf {
    appdata_file("topbar-tray-monitors.txt")
}

thread_local! {
    pub(super) static KEPT: RefCell<Option<String>> = const { RefCell::new(None) }; // the file, read once: paint asks all the time
}

fn kept_file() -> String {
    KEPT.with_borrow_mut(|k| k.get_or_insert_with(|| std::fs::read_to_string(tray_file()).unwrap_or_default()).clone())
}

pub(super) fn monitor_of(hwnd: HWND) -> [i32; 4] {
    bars().into_iter().find(|b| b.0 == hwnd).map_or([0; 4], |b| b.1)
}

/// Indices into TAPPS of the running icons this bar shows.
pub(super) fn icons(hwnd: HWND) -> Vec<usize> {
    let keys = kept(&kept_file(), monitor_of(hwnd));
    TAPPS.with_borrow(|t| (0..t.len()).filter(|&i| !t[i].hidden && keys.contains(&t[i].key)).collect())
}

/// This bar's end group at the scale in effect, and the TAPPS indices of the tray icons it shows (none with the tray hidden).
pub(super) fn right(hwnd: HWND) -> (Side, Vec<usize>) {
    let tray = crate::opt(crate::Opt::SecondNoTray) == 0;
    let shown = if tray { icons(hwnd) } else { Vec::new() };
    let clock = crate::opt(crate::Opt::SecondNoClock) == 0;
    let clock_len = if !clock { 0 } else if vert() { vertical::clock_h() } else { clock_w() };
    let widgets = if crate::opt(crate::Opt::SecondNoWidgets) == 0 { crate::widgets::width() } else { 0 };
    (Side::new(tray, clock, shown.len(), clock_len, sc(TRAY_W)).with_widgets(widgets), shown)
}

/// Tray icon `slot` of `side`, `size` px square, on a bar whose client area is `client`.
pub(super) fn tray_icon_bounds(client: RECT, side: &Side, slot: usize, size: i32) -> RECT {
    let left = side.tray_x(client.right, slot + 1) + (side.cell - size) / 2;
    let top = client.bottom / 2 - size / 2;
    RECT { left, top, right: left + size, bottom: top + size }
}

pub(crate) unsafe fn tray_icon_rects(index: usize) -> Vec<(HWND, RECT)> {
    bars().into_iter().filter_map(|(window, _)| {
        if IsWindowVisible(window) == 0 { return None; }
        if crate::mac_dock() { return dock::tray_rect(window, index).map(|r| (window, r)); }
        at_monitor(window, || {
            let (side, shown) = right(window); // a hidden tray shows no icon: no rectangle to light up or click
            let slot = shown.iter().position(|&i| i == index)?;
            let mut client = RECT::default();
            let size = sc(crate::tray::tray_px());
            (GetClientRect(window, &mut client) != 0)
                .then_some((window, if vert() { vertical::tray_icon_bounds(client, &side, slot, size) } else { tray_icon_bounds(client, &side, slot, size) }))
        })
    }).collect()
}

pub(super) unsafe fn choose(hwnd: HWND) {
    let monitor = monitor_of(hwnd);
    let keys = kept(&kept_file(), monitor);
    let all: Vec<(String, String)> = TAPPS.with_borrow(|t| t.iter().filter(|x| !x.hidden).map(|x| (x.key.clone(), x.tip.lines().next().unwrap_or("").trim().to_string())).collect());
    let items = all.iter().map(|(key, tip)| fly::MItem::new(if tip.is_empty() { key.clone() } else { tip.clone() }).on(keys.contains(key))).collect();
    let head = (null_mut(), "\u{E7F4}", t!("Значки на этом мониторе", "Icons on this monitor", ja: "このモニターのアイコン", pt: "Ícones neste monitor", zh: "此显示器上的图标", es: "Iconos en este monitor", de: "Symbole auf diesem Monitor", fr: "Icônes sur cet écran", tr: "Bu ekrandaki simgeler", tw: "此顯示器上的圖示", uk: "Значки на цьому моніторі", ar: "الأيقونات على هذه الشاشة").to_string(), t!("Нажмите, чтобы показать или убрать", "Click to show or hide", ja: "クリックで表示 / 非表示", pt: "Clique para mostrar ou ocultar", zh: "点击显示或隐藏", es: "Haz clic para mostrar u ocultar", de: "Klicken zum Ein- oder Ausblenden", fr: "Cliquez pour afficher ou masquer", tr: "Göstermek veya gizlemek için tıklayın", tw: "按一下以顯示或隱藏", uk: "Натисніть, щоб показати або сховати", ar: "انقر للإظهار أو الإخفاء").to_string());
    let mut b: RECT = zeroed();
    GetWindowRect(hwnd, &mut b);
    fly::menu(if vert() { (b.top + b.bottom) / 2 } else { (b.left + b.right) / 2 }, Some(head), items, move |i| {
        if let Some((key, _)) = all.get(i) {
            let new = flipped(&kept_file(), monitor, key);
            let _ = std::fs::write(tray_file(), &new);
            KEPT.set(Some(new));
            invalidate();
        }
    });
    fly::move_to_bar(fly::Kind::Menu, hwnd, at_top());
}

/// What choosing a bar's buttons needs of a BTNS entry: its monitor (`mon_id`, 0 = the primary bar's), its pin, its windows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Entry {
    pub(super) mon: isize,
    pub(super) pin: Option<usize>,
    pub(super) running: bool,
}

/// The BTNS indices a bar shows, Start (index 0) first. `own` is this bar's monitor with OwnMonitor on, None with it off.
/// `no_start` leaves Start out, `no_pins` the pins with no window here; running buttons, pinned or not, always stay.
pub(super) fn pick(btns: &[Entry], own: Option<isize>, no_start: bool, no_pins: bool) -> Vec<usize> {
    // Start stays unless hidden; another button unless pins are hidden and it is a pin with no window here
    let keep = |i: usize| if i == 0 { !no_start } else { !(no_pins && btns[i].pin.is_some() && !btns[i].running) };
    let Some(m) = own else {
        // the primary bar's buttons, mirrored
        return (0..btns.len()).filter(|&i| keep(i)).collect();
    };
    if m == 0 {
        // mon_id failed: keep the old pick exactly (the primary entries counted as this bar's own too)
        let idle = |&i: &usize| i > 0 && !no_pins && btns[i].mon == 0 && btns[i].pin.is_some() && !btns.iter().any(|o| o.mon == m && o.pin == btns[i].pin);
        return (!no_start).then_some(0).into_iter().chain((0..btns.len()).filter(idle)).chain((0..btns.len()).filter(|&i| btns[i].mon == m && keep(i))).collect();
    }
    // Start (listed even before BTNS fills, as it always was), then the pinned slots in their primary order: a pin running
    // on this monitor takes its own slot instead of the idle pin, followed by this monitor's unpinned buttons.
    let mut out: Vec<usize> = (!no_start).then_some(0).into_iter().collect();
    let mut used = vec![false; btns.len()];
    for i in 1..btns.len() {
        if btns[i].mon != 0 || btns[i].pin.is_none() { continue; }
        let local = (0..btns.len()).find(|&j| btns[j].mon == m && btns[j].pin == btns[i].pin && keep(j));
        if let Some(j) = local {
            out.push(j);
            used[j] = true;
        } else if !no_pins {
            out.push(i);
        }
    }
    for i in 1..btns.len() { if btns[i].mon == m && !used[i] && keep(i) { out.push(i); } }
    out
}

pub(super) fn entries() -> Vec<Entry> {
    BTNS.with_borrow(|b| b.iter().map(|b| Entry { mon: b.mon, pin: b.pin, running: !b.wins.is_empty() }).collect())
}

/// The BTNS indices this bar shows, Start first (unless hidden), and Search's slots (`SEARCH_SLOT`) next to Start.
pub(super) unsafe fn shown(w: HWND) -> Vec<usize> {
    let own = if crate::opt(crate::Opt::OwnMonitor) != 0 { Some(crate::mon_id(MonitorFromWindow(w, MONITOR_DEFAULTTONEAREST))) } else { None };
    search::placed(pick(&entries(), own, crate::opt(crate::Opt::SecondNoStart) != 0, crate::opt(crate::Opt::SecondNoPins) != 0))
}

/// `row`'s `n` buttons as (x, width) each: none for an empty row.
pub(super) fn row_slots(w: i32, n: usize, gap: i32, min: i32, max: i32, side: i32, left: bool) -> Vec<(i32, i32)> {
    let (x0, bw) = row(w, n as i32, gap, min, max, side, left);
    (0..n).map(|slot| (x0 + slot as i32 * (bw + gap), bw)).collect()
}

/// Each button's (x, width) on a bar `width` wide whose right `side` pixels hold the tray and the clock (`Side::width`).
/// Reserving room for up to 8 tray icons of the whole tray here, as before, squeezed the buttons on bars that show only a
/// few of them.
pub(super) unsafe fn slots(width: i32, list: &[usize], side: i32) -> Vec<(i32, i32)> {
    if list.is_empty() {
        return Vec::new();
    }
    let gap = sc(BTN_GAP);
    if vert() || (!crate::uncombine() && !crate::win7()) {
        return row_slots(width, list.len(), gap, sc(16), sc(BTN_W + crate::spacing_delta()), side, i18n::style::align_left());
    }
    let own = crate::opt(crate::Opt::OwnMonitor) != 0;
    let labeled: Vec<bool> = BTNS.with_borrow(|btns| {
        list.iter()
            .map(|&i| i > 0 && btns.get(i).is_some_and(|b| !(own && b.mon == 0) && !b.wins.is_empty()))
            .collect()
    });
    let labeled_n = labeled.iter().filter(|&&on| on).count() as i32;
    let compact_n = labeled.len() as i32 - labeled_n;
    let avail = (width - side - 2 * gap).max(1);
    let (icon_min, icon_max, label_max) = bar_button_limits(); // the main bar's, so both follow the style and bar size
    let (bw, lw) = crate::compute_widths(avail, gap, compact_n, labeled_n, icon_min, icon_max, label_max, false);
    let row_w = compact_n * bw + labeled_n * lw + (labeled.len() as i32 - 1).max(0) * gap;
    let right_limit = width - side - gap - row_w;
    let mut cur = if i18n::style::align_left() { gap } else { ((width - row_w) / 2).min(right_limit).max(gap) };
    labeled
        .into_iter()
        .map(|on| {
            let w_i = if on { lw } else { bw };
            let out = (cur, w_i);
            cur += w_i + gap;
            out
        })
        .collect()
}

/// The right group's element at `x`, else the button `list[slot]` whose slot holds `x`, else NONE: the hit test of a bar
/// `width` wide, pure.
pub(super) fn classify(side: &Side, width: i32, x: i32, slots: &[(i32, i32)], list: &[usize]) -> i32 {
    side.hit(width, x).unwrap_or_else(|| {
        if search::span(list, slots).is_some_and(|(at, len)| x >= at && x < at + len) { return SEARCH; }
        slots.iter().zip(list).find(|&(&(sx, sw), _)| x >= sx && x < sx + sw).map_or(NONE, |(_, &i)| i as i32)
    })
}

/// CLOCK, CHEV, TAPP + the icon's place on this bar, SEARCH, a button index (0 = Start) or NONE.
/// `pos` is client x on horizontal bars and client y on vertical bars.
pub(super) unsafe fn hit(w: HWND, pos: i32) -> i32 {
    if crate::mac_dock() {
        return dock::hit(w, pos);
    }
    let mut r: RECT = zeroed();
    GetClientRect(w, &mut r);
    let axis = if vert() { r.bottom } else { r.right };
    let (side, _) = right(w);
    if let Some(h) = side.hit(axis, pos) {
        return h;
    }
    let list = shown(w);
    classify(&side, axis, pos, &slots(axis, &list, side.width()), &list)
}

/// `hit` for where the pointer is right now: a drag over the bar sends it no mouse messages (drop_target.rs).
pub(crate) unsafe fn button_at_cursor(hwnd: HWND) -> i32 {
    at_monitor(hwnd, || {
        let mut p = POINT { x: 0, y: 0 };
        GetCursorPos(&mut p);
        ScreenToClient(hwnd, &mut p);
        hit(hwnd, if vert() { p.y } else { p.x })
    })
}

