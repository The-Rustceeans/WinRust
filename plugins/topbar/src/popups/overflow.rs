//! Tray overflow flyout geometry, drag-reorder, and open/close transitions.

use super::*;
use super::vol_osd::hint_font;

pub(crate) fn show_fly_hint(count: usize, no_hint: bool) -> bool {
    count == 0 || !no_hint
}

pub(super) fn fly_hint(empty: bool) -> &'static str {
    if empty && tray::drag_is_dragging() {
        t!("Отпустите здесь, чтобы скрыть", "Drop here to hide", ar: "أفلت هنا للإخفاء", ja: "ここにドロップして隠す", pt: "Solte aqui para ocultar", zh: "拖放到此处隐藏", cs: "Přetáhněte sem pro skrytí", es: "Suelta aquí para ocultar", de: "Hier ablegen zum Ausblenden", fr: "Déposez ici pour masquer", tr: "Gizlemek için buraya bırakın", tw: "拖放到此處隱藏", ko: "여기에 놓아 숨기기", uk: "Відпустіть тут, щоб сховати")
    } else if empty {
        t!("Больше значков нет", "No more icons", ar: "لا توجد أيقونات أخرى", ja: "これ以上アイコンはありません", pt: "Não há mais ícones", zh: "没有更多图标", cs: "Žádné další ikony", es: "No hay más iconos", de: "Keine weiteren Symbole", fr: "Plus d’icônes", tr: "Başka simge yok", tw: "沒有更多圖示", ko: "더 이상 아이콘이 없습니다", uk: "Більше значків немає")
    } else {
        t!("Перетащите, средняя кнопка или Ctrl+клик: на панель", "Drag, middle click, or Ctrl+click: move to the bar", ar: "اسحب أو انقر بالوسط أو Ctrl+نقر: نقل إلى الشريط", ja: "ドラッグ、中クリック、または Ctrl+クリック: バーに移動", pt: "Arraste, clique do meio ou Ctrl+clique: mover para a barra", zh: "拖动、中键或 Ctrl+单击：移到任务栏", cs: "Přetáhněte, prostřední tlačítko nebo Ctrl+kliknutí: přesun na panel", es: "Arrastra, clic central o Ctrl+clic: mover a la barra", de: "Ziehen, Mittelklick oder Strg+Klick: in die Leiste verschieben", fr: "Glissez, clic du milieu ou Ctrl+clic\u{00A0}: déplacer vers la barre", tr: "Sürükle, orta tık veya Ctrl+tık: çubuğa taşı", tw: "拖曳、按中鍵或 Ctrl+按一下：移至工作列", ko: "드래그, 가운데 클릭 또는 Ctrl+클릭: 작업 표시줄로 이동", uk: "Перетягніть, середня кнопка або Ctrl+клік: на панель")
    }
}

pub(super) fn fly_cols(count: usize) -> usize {
    count.clamp(1, 6)
}

/// The flyout width for `cols` icon columns: the grid's own width, but at least three cells so a one-icon flyout is
/// not a sliver (#677). The footer hint wraps inside whatever width this gives instead of dictating it.
fn fly_width(cols: usize, cell: i32, pad: i32) -> i32 {
    cell * cols.max(3) as i32 + 2 * pad
}

/// (columns, window width, window height) for `count` hidden icons and a footer hint band `hint_h` tall (already
/// measured wrapped at the width `fly_width` gives, so the hint stays fully readable on more lines (#677)).
/// Omits the empty icon row when no icons are hidden (#615).
pub(crate) fn fly_dimensions(count: usize, hint_h: i32, cell: i32, pad: i32) -> (usize, i32, i32) {
    let cols = fly_cols(count);
    let w = fly_width(cols, cell, pad);
    if count == 0 {
        return (cols, w, hint_h + pad);
    }
    let rows = count.div_ceil(cols) as i32;
    (cols, w, cell * rows + 2 * pad + hint_h)
}

/// Applies `no_hint` (`Opt::NoTrayHint`) to `fly_dimensions`: omits the hint band when icons are present and
/// `no_hint` is enabled, shrinking the popup height to balanced top/bottom padding around the icon grid.
pub(crate) fn fly_dimensions_with_hint(count: usize, hint_h: i32, cell: i32, pad: i32, no_hint: bool) -> (usize, i32, i32) {
    let h = if show_fly_hint(count, no_hint) { hint_h } else { 0 };
    fly_dimensions(count, h, cell, pad)
}

/// Only the overflow scales down when the grid plus its wrapped hint would leave the screen.
pub(crate) fn fly_px(v: i32) -> i32 {
    ((v as f32 * FLY_SCALE.get()) as i32).max(1)
}

pub(super) fn fly_size() -> (usize, i32, i32) {
    let width = barmon::width() - sc(16) - if vert() { bar_h() } else { 0 };
    fit_fly(over_idx().len(), width, unsafe { pop_room() }, display_scale())
}

fn fit_fly(count: usize, width: i32, height: i32, mut scale: f32) -> (usize, i32, i32) {
    loop {
        FLY_SCALE.set(scale);
        let (cols, w, h) = measure_fly(count);
        if (w <= width && h <= height) || scale <= 1.0 / FCELL as f32 {
            return (cols, w, h);
        }
        // Re-measure after rounding: the hint can wrap to a different number of lines.
        scale *= (width as f32 / w as f32).min(height as f32 / h as f32).clamp(0.0, 0.98);
    }
}

#[test]
fn overflow_fits_both_axes_and_recovers_its_scale() {
    for (width, height) in [(450, 1600), (1600, 300), (1600, 1600)] {
        let (cols, w, h) = fit_fly(25, width, height, 3.0);
        assert!(w <= width && h <= height);
        let last = tray::overflow_icon_bounds(24, cols);
        assert!(last.right <= w && last.bottom <= h);
    }
    assert_eq!(fly_px(FCELL), FCELL * 3);
}

#[test]
fn overflow_hint_toggle_shrinks_height_by_exact_hint_band_and_keeps_icons_balanced_across_dpis() {
    let prior_scale = FLY_SCALE.get();
    for scale in [1.0f32, 1.25, 1.5, 1.75, 2.0] {
        FLY_SCALE.set(scale);
        let (cell, pad, hint_h) = (fly_px(FCELL), fly_px(8), fly_px(24));
        // Empty popup keeps its hint/drop band even with NoTrayHint enabled.
        assert!(show_fly_hint(0, false) && show_fly_hint(0, true));
        assert_eq!(fly_dimensions_with_hint(0, hint_h, cell, pad, true), fly_dimensions_with_hint(0, hint_h, cell, pad, false));

        for count in [1usize, 3, 6, 7, 12] {
            assert!(show_fly_hint(count, false) && !show_fly_hint(count, true));
            let (cols_on, w_on, h_on) = fly_dimensions_with_hint(count, hint_h, cell, pad, false);
            let (cols_off, w_off, h_off) = fly_dimensions_with_hint(count, hint_h, cell, pad, true);
            assert_eq!((cols_on, w_on), (cols_off, w_off));
            assert_eq!(h_on - h_off, hint_h, "hiding hint must shrink popup by exact hint height at scale {scale}");
            let rows = count.div_ceil(cols_off) as i32;
            assert_eq!(h_off, rows * cell + 2 * pad, "balanced top and bottom padding");

            let rects: Vec<RECT> = (0..count).map(|n| tray::overflow_icon_bounds(n, cols_off)).collect();
            for (i, r) in rects.iter().enumerate() {
                assert!(r.left >= pad && r.right <= w_off - pad, "icon {i} horizontal bounds at scale {scale}");
                assert!(r.top >= pad && r.bottom <= h_off - pad, "icon {i} vertical bounds at scale {scale}");
                for (j, o) in rects.iter().enumerate().skip(i + 1) {
                    let overlaps = r.left < o.right && r.right > o.left && r.top < o.bottom && r.bottom > o.top;
                    assert!(!overlaps, "icons {i} and {j} overlap at scale {scale}");
                }
            }
        }
    }
    FLY_SCALE.set(prior_scale);
}

fn measure_fly(count: usize) -> (usize, i32, i32) {
    let (cell, pad) = (fly_px(FCELL), fly_px(8));
    let w = fly_width(fly_cols(count), cell, pad);
    let no_hint = opt(Opt::NoTrayHint) != 0;
    let hint_h = if show_fly_hint(count, no_hint) {
        unsafe {
            let dc = CreateCompatibleDC(null_mut());
            let f = hint_font(fly_px(12));
            let of = SelectObject(dc, f);
            let (_, bh) = winrust_common::dwrite::measure_text(dc, fly_hint(count == 0), w - 2 * fly_px(10), DT_LEFT | DT_NOPREFIX | DT_WORDBREAK);
            SelectObject(dc, of);
            DeleteObject(f);
            DeleteDC(dc);
            bh + fly_px(4) // the wrapped hint plus the gap under the icon grid the painter leaves
        }
    } else {
        0
    };
    fly_dimensions_with_hint(count, hint_h, cell, pad, no_hint)
}

/// Screen position of the tray overflow for its current size.
unsafe fn fly_pos(fw: i32, fh: i32) -> (i32, i32) {
    if let Some(at) = second::fly_pos(FLY_OVER.get(), fw, fh) { return at; }
    let (ml, mw, mt, mh) = (crate::barmon::left(), crate::barmon::width(), crate::barmon::top(), crate::barmon::height());
    let (bx, bw) = bar_x_w();
    let cx = bx + layout(if vert() { axis_len() } else { bw }).apps.0 + sc(12); // above the chevron
    if vert() {
        (side_x(fw), (cx - fh / 2).min(mt + mh - fh - sc(8)).max(mt + sc(8)))
    } else {
        ((cx - fw / 2).min(ml + mw - fw - sc(8)).max(ml + sc(8)), pop_y(fh))
    }
}

unsafe fn fly_layout(w: HWND, start: u64) -> (i32, i32, i32, i32) {
    let (_, fw, fh) = fly_size();
    let (x, y) = fly_pos(fw, fh);
    TF_ANIM.set((start, x, y));
    let radius = rr(12).min(fly_px(12));
    SetWindowRgn(w, CreateRoundRectRgn(0, 0, fw + 1, fh + 1, radius, radius), 1);
    (x, y, fw, fh)
}

/// Redraw the bar and resize the open flyout after tray or display changes.
pub(crate) unsafe fn fly_refresh() {
    let bar = BAR.load(Relaxed) as HWND;
    InvalidateRect(bar, null(), 0);
    let w = TRAYFLY.get();
    if IsWindowVisible(w) == 0 {
        return;
    }
    if !tray::chevron_shown() && !tray::drag_is_active() {
        super::fly_wnd::hide_tray_flyout(w); // the last hidden icon moved to the bar: the flyout and its chevron are gone
        return;
    }
    let (x, y, fw, fh) = fly_layout(w, TF_ANIM.get().0);
    SetWindowPos(w, null_mut(), x, y, fw, fh, SWP_NOZORDER | SWP_NOACTIVATE);
    InvalidateRect(w, null(), 0);
}

/// Opens the overflow popup without stealing activation or mouse capture during a bar-to-overflow tray drag.
pub(crate) unsafe fn fly_open_for_drag() {
    let w = TRAYFLY.get();
    if w.is_null() || IsWindowVisible(w) != 0 {
        return;
    }
    TRAY_MENU_OWNER.set(0);
    FHOT.set(-1);
    FLY_OVER.set((null_mut(), 0));
    let (x, y, fw, fh) = fly_layout(w, now_ms());
    KillTimer(w, 1);
    SetLayeredWindowAttributes(w, 0, 255, LWA_ALPHA);
    SetWindowPos(w, HWND_TOPMOST, x, y, fw, fh, SWP_SHOWWINDOW | SWP_NOACTIVATE);
    crate::fullscreen::keep_bar_awake();
    InvalidateRect(BAR.load(Relaxed) as HWND, null(), 0);
    InvalidateRect(w, null(), 0);
}

pub(crate) unsafe fn fly_toggle() {
    let w = TRAYFLY.get();
    if IsWindowVisible(w) != 0 {
        super::fly_wnd::hide_tray_flyout(w);
        return;
    }
    TRAY_MENU_OWNER.set(0);
    FHOT.set(-1);
    FLY_OVER.set((null_mut(), 0));
    let (x, y, fw, fh) = fly_layout(w, now_ms());
    let animate = winrust_common::motion::enabled();
    SetLayeredWindowAttributes(w, 0, if animate { 0 } else { 255 }, LWA_ALPHA); // tf_step fades it in; opaque at once with animation effects off
    let slide = if animate { tf_slide(0.0) } else { 0 };
    SetWindowPos(w, HWND_TOPMOST, x, y + slide, fw, fh, SWP_SHOWWINDOW);
    crate::fullscreen::keep_bar_awake();
    InvalidateRect(BAR.load(Relaxed) as HWND, null(), 0); // the bar's chevron turns with it
    if animate {
        winrust_common::frames::next(w, 1);
    }
    force_fg(w); // Escape dismisses the panel while it has focus
}

/// The open tray flyout goes above `cx` (screen x) of another monitor's bar, where its chevron was clicked.
pub(crate) unsafe fn fly_over(bar: HWND, cx: i32) {
    let w = TRAYFLY.get();
    if IsWindowVisible(w) == 0 { return; }
    FLY_OVER.set((bar, cx)); // it stays there when `fly_refresh` lays it out again
    crate::second::keep_bar_awake(bar);
    let (_, fw, fh) = fly_size();
    let (start, _, was) = TF_ANIM.get();
    let mut now: RECT = zeroed();
    GetWindowRect(w, &mut now);
    let Some((x, y)) = second::fly_pos((bar, cx), fw, fh) else { return };
    TF_ANIM.set((start, x, y));
    SetWindowPos(w, null_mut(), x, y + now.top - was, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE); // still sliding in
}

/// Deduplicates tray menu entries by process key (`toggle_shown` acts on the exe key), keeping first-seen order and
/// preferring a non-empty tooltip if a later icon for the same process provides one (#615).
pub(crate) fn dedup_tray_entries<I>(entries: I) -> Vec<(String, String)>
where
    I: IntoIterator<Item = (String, String)>,
{
    let mut out: Vec<(String, String)> = Vec::new();
    for (key, tip) in entries {
        if let Some(existing) = out.iter_mut().find(|(k, _)| k.eq_ignore_ascii_case(&key)) {
            if existing.1.is_empty() && !tip.is_empty() {
                existing.1 = tip;
            }
        } else {
            out.push((key, tip));
        }
    }
    out
}

/// Right-click on the chevron: checked list of which tray icons stay on the bar (touchpad-friendly: two-finger tap).
pub(crate) unsafe fn choose_shown() {
    let shown = SHOWN.with_borrow(|s| s.clone()).unwrap_or_default();
    let all: Vec<(String, String)> = TAPPS.with_borrow(|t| {
        dedup_tray_entries(t.iter().filter(|x| !x.hidden).map(|x| (x.key.clone(), x.tip.lines().next().unwrap_or("").trim().to_string())))
    });
    let items = all.iter().map(|(key, tip)| fly::MItem::new(if tip.is_empty() { key.clone() } else { tip.clone() }).on(shown.contains(key))).collect();
    let head = (
        null_mut(),
        "\u{E7F4}",
        t!("Значки на панели", "Icons on the bar", ja: "バー上のアイコン", pt: "Ícones na barra", zh: "任务栏上的图标", es: "Iconos en la barra", fr: "Icônes de la barre", tw: "工作列上的圖示", uk: "Значки на панелі", ar: "الأيقونات على الشريط").to_string(),
        t!("Нажмите, чтобы показать или убрать", "Click to show or hide", ja: "クリックで表示 / 非表示", pt: "Clique para mostrar ou ocultar", zh: "点击显示或隐藏", es: "Haz clic para mostrar u ocultar", de: "Klicken zum Ein- oder Ausblenden", fr: "Cliquez pour afficher ou masquer", tr: "Göstermek veya gizlemek için tıklayın", tw: "按一下以顯示或隱藏", uk: "Натисніть, щоб показати або сховати", ar: "انقر للإظهار أو الإخفاء").to_string(),
    );
    let bar = BAR.load(Relaxed) as HWND;
    fly::menu(tip_cx(&bar_layout(bar), TAPP), Some(head), items, move |i| {
        if let Some((key, _)) = all.get(i) {
            toggle_shown(key);
            unsafe { fly_refresh() };
        }
    });
}

/// How far the tray flyout still is from its place at opening progress `e` (0..1): it rises toward the bar's far side.
pub(super) unsafe fn tf_slide(e: f32) -> i32 {
    let d = ((1.0 - e) * sc(14) as f32) as i32;
    if at_top() { -d } else { d }
}

/// Opening progress 0..1 of the tray flyout, eased, and of its icon `n` (each one starts 25 ms after the previous).
/// With Windows' animation effects off the flyout is there at once.
pub(super) unsafe fn tf_progress(n: i32) -> f32 {
    if !winrust_common::motion::enabled() {
        return 1.0;
    }
    let age = now_ms().saturating_sub(TF_ANIM.get().0) as f32;
    ease(((age - 25.0 * n as f32) / 200.0).clamp(0.0, 1.0))
}

pub(super) fn fly_cell_at(lp: LPARAM, n: usize) -> i32 {
    let (x, y) = ((lp & 0xffff) as i16 as i32 - fly_px(8), ((lp >> 16) & 0xffff) as i16 as i32 - fly_px(8));
    let cols = fly_cols(n);
    if x < 0 || y < 0 || x >= fly_px(FCELL) * cols as i32 {
        return -1;
    }
    let i = (y / fly_px(FCELL)) * cols as i32 + x / fly_px(FCELL);
    if i < n as i32 { i } else { -1 }
}

