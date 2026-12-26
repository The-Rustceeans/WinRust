use super::*;

/// Paints the fence: body and tabs at the bar's opacity, text and icons opaque with a shadow, through the compositor.
pub(crate) unsafe fn paint(h: HWND, i: usize) {
    unsafe {
    let c = colors();
    let drag = SHEET_DRAG.lock().ok().and_then(|d| *d).filter(|d| d.dragging);
    let marquee = MARQUEE.lock().ok().and_then(|m| *m).filter(|m| m.fence == i);
    let Ok(mut f) = FENCES.lock() else { return };
    let Some(f) = f.get_mut(i) else { return };
    let mut rc = RECT { left: 0, top: 0, right: 0, bottom: 0 };
    GetClientRect(h, &mut rc);
    let (wd, ht) = ((rc.right - rc.left).max(1), (rc.bottom - rc.top).max(1));
    let alpha = style::bar_opacity();
    let body_a = ((alpha as u32 * 255) / 100) as u8;
    // a body at zero opacity still must take the mouse: a floor keeps the window hit-testable
    let hit_a = if body_a == 0 { 1 } else { body_a };
    let mut surf = Surface::new(wd, ht);
    let title_h = title_h();
    surf.fill_round(RECT { left: 0, top: 0, right: wd, bottom: ht }, desk_icons::argb(hit_a, c.body), sc(8));
    let a_of = |colorref: u32| desk_icons::argb(body_a, colorref);
    // the title bar: a sheet tab per sheet on a lifted tint, the active one lighter still, "+" for a new sheet
    let mut tab = RECT { left: sc(TITLE_INSET), top: sc(4), right: 0, bottom: title_h - sc(4) };
    for k in 0..f.sheets.len() {
        tab.right = tab.left + tab_width(k);
        // the tab being dragged stays as a faint placeholder at its origin until it is dropped
        let picked = drag.is_some_and(|d| d.fence == i && d.from == k);
        let tint = if k == f.active { c.tab_active } else { c.tab };
        let fill = if picked { desk_icons::argb((body_a / 4).max(1), tint) } else { a_of(tint) };
        surf.fill_round(tab, fill, sc(4));
        tab.left = tab.right + sc(TAB_GAP);
    }
    // while a sheet is dragged over a fence, an accent caret marks the gap where it will be inserted
    if let Some(SheetDrop::Fence { fence, slot }) = drag.and_then(|d| d.target) {
        if fence == i {
            let mw = sc(2).max(2);
            let x = tab_marker_x(slot);
            let marker = RECT { left: x - mw / 2, top: sc(4), right: x - mw / 2 + mw, bottom: title_h - sc(4) };
            surf.fill_round(marker, desk_icons::argb(255, c.accent), mw);
        }
    }
    let line = RECT { left: 0, top: title_h - sc(1), right: wd, bottom: title_h };
    surf.fill_round(line, a_of(c.line), 0);

    // Text is drawn exactly like the topbar's clock/date: native DirectWrite glyphs straight onto the surface, with no
    // outline, blurred underlay or drop-shadow pass. Shadows belonged to the old GDI+ mask and only soften these edges.
    let text_at = |surf: &mut Surface, s: &str, r: RECT, colorref: u32, left: bool| {
        let (tw, th) = ((r.right - r.left).max(1), (r.bottom - r.top).max(1));
        if let Some(sc_) = Scratch::new(tw + sc(2), th + sc(2)) {
            let tr = RECT { left: sc(1), top: sc(1), right: tw + sc(1), bottom: th + sc(1) };
            // DirectWrite + Direct2D, the same text engine as the topbar clock/date. Transparent scratch requires its
            // premultiplied grayscale-alpha target; ClearType subpixel AA cannot be lifted from a DIB as a clean mask.
            let native = draw_text_native(sc_.dc, s, tr, colorref, left);
            if !native {
                std::ptr::write_bytes(sc_.bits, 0, (sc_.w * sc_.h) as usize);
                draw_text_gp(sc_.dc, s, tr, colorref, left);
            }
            let px = sc_.pixels();
            drop(sc_);
            let (sx, sy) = (r.left - sc(1), r.top - sc(1));
            if native { surf.over_premultiplied(&px, tw + sc(2), th + sc(2), sx, sy); }
            else { surf.over(&px, tw + sc(2), th + sc(2), sx, sy); }
        }
    };
    // Icon captions follow the desktop's own label rules: the desktop tile's usable width and wrap_label's word/CJK
    // breaks, with a hard two-line limit and an ellipsis on the last line when more text remains. A short one-line
    // caption stays vertically centred exactly as before; a two-line caption uses the two reserved lines.
    let wrapped_text_at = |surf: &mut Surface, s: &str, r: RECT, colorref: u32, max_lines: usize| {
        let (tw, th) = ((r.right - r.left).max(1), (r.bottom - r.top).max(1));
        if let Some(mut sc_) = Scratch::new(tw + sc(2), th + sc(2)) {
            let lines = wrapped_icon_label(sc_.dc, s, tw, max_lines);
            let line_h = fence_line_height(sc_.dc).max(1);
            let block_h = line_h * lines.len() as i32;
            let top = if block_h <= th { sc(1) + (th - block_h) / 2 } else { sc(1) };
            // A selected caption may be taller than its cell. Give its scratch the whole wrapped block so the lower
            // lines really contain glyphs; compositing then clips only at the fence window, not at the icon cell.
            let needed_h = (top + block_h + sc(1)).max(th + sc(2));
            if needed_h > sc_.h {
                drop(sc_);
                let Some(larger) = Scratch::new(tw + sc(2), needed_h) else { return };
                sc_ = larger;
            }
            let mut native = true;
            for (i, line) in lines.iter().enumerate() {
                let lr = RECT { left: sc(1), top: top + i as i32 * line_h, right: tw + sc(1), bottom: top + (i as i32 + 1) * line_h };
                if !draw_text_native(sc_.dc, line, lr, colorref, false) { native = false; break; }
            }
            if !native {
                // Compatibility fallback for systems without Direct2D/DirectWrite keeps the old single-line GDI+ label.
                std::ptr::write_bytes(sc_.bits, 0, (sc_.w * sc_.h) as usize);
                draw_text_gp(sc_.dc, s, RECT { left: sc(1), top: sc(1), right: tw + sc(1), bottom: sc(1) + th }, colorref, false);
            }
            let (sw, sh) = (sc_.w, sc_.h);
            let px = sc_.pixels();
            drop(sc_);
            let (sx, mut sy) = (r.left - sc(1), r.top - sc(1));
            // An expanded caption in the bottom rows would run past the layered surface. Lift the complete block just
            // enough to keep every line inside the fence (it may then also cover its own icon / rows above).
            if sy + sh > surf.h { sy = (surf.h - sh).max(0); }
            if native { surf.over_premultiplied(&px, sw, sh, sx, sy); }
            else { surf.over(&px, sw, sh, sx, sy); }
        }
    };
    let mut tab = RECT { left: sc(TITLE_INSET), top: sc(4), right: 0, bottom: title_h - sc(4) };
    for (k, sh) in f.sheets.iter().enumerate() {
        tab.right = tab.left + tab_width(k);
        let picked = drag.is_some_and(|d| d.fence == i && d.from == k);
        text_at(&mut surf, &sh.title, tab, if picked { c.dim } else { c.text }, false);
        tab.left = tab.right + sc(TAB_GAP);
    }
    tab.right = tab.left + sc(PLUS_W);
    text_at(&mut surf, "+", tab, c.text, false);

    let selected = f.sel.borrow().items.clone();
    let item_drag = ITEM_DRAG.lock().ok().and_then(|d| *d).filter(|d| d.dragging && d.fence == i);
    let releasing = item_drag.is_some();
    let drop_target = item_drag.and_then(|d| d.target);
    let Some(sh) = f.sheets.get_mut(f.active) else { return };
    let big = sh.view == View::Icons;
    let n = sh.items.len();
    let sel_fill = if c.dark { style::mix(c.body, 0xFFFFFF, 0.14) } else { style::mix(c.body, 0x000000, 0.10) };
    for k in 0..n {
        let (x, y, cw, ch) = match sh.view {
            View::Icons => icon_slot(k, rc.right, sh.scale),
            View::List => (PAD, list_slot(k).0, rc.right - PAD * 2, list_slot(k).1),
        };
        if drop_target == Some(k) {
            // destination cell for a manual drag within this sheet: accent wash behind the existing icon
            surf.fill_round(RECT { left: x, top: y, right: x + cw, bottom: y + ch }, desk_icons::argb((body_a / 3).max(36), c.accent), sc(4));
        }
        if selected.contains(&k) {
            // while dragging, dim the selection as feedback that it is picked up (for reorder or desktop release)
            let fill = if releasing { desk_icons::argb((body_a / 4).max(1), sel_fill) } else { a_of(sel_fill) };
            surf.fill_round(RECT { left: x, top: y, right: x + cw, bottom: y + ch }, fill, sc(4));
        }
        let Some(name) = sh.items.get(k) else { continue };
        let path = item_path(sh, name);
        let key = path.to_string_lossy().into_owned();
        let mut idx = ICONS.lock().unwrap_or_else(|e| e.into_inner()).iter().find(|(k, _)| *k == key).map(|(_, v)| *v).unwrap_or(-1);
        if idx < 0 {
            let mut fi: SHFILEINFOW = std::mem::zeroed();
            if SHGetFileInfoW(w(&key).as_ptr(), 0, &mut fi, size_of::<SHFILEINFOW>() as u32, SHGFI_SYSICONINDEX | SHGFI_SMALLICON) != 0 && fi.iIcon >= 0 {
                let mut m = ICONS.lock().unwrap_or_else(|e| e.into_inner());
                if m.len() > 1024 { m.clear(); }
                m.push((key.clone(), fi.iIcon));
                idx = fi.iIcon;
            }
        }
        let (ix, iy, ipx) = if big { let px = sc(sh.px()); (x + (cw - px) / 2, y + sc(4), px) } else { (x + sc(3), y + (sc(ROW) - sc(16)) / 2, sc(16)) };
        if idx >= 0 {
            // Draw the cached high-DPI GpBitmap directly. The old HICON round-trip (GpBitmap -> GDI HICON -> GpBitmap
            // through GdipCreateBitmapFromHICON) dropped most of a shell-provided RGBA icon's pixels; Notepad--'s
            // blue document icon became only its thin outline. This is the same cached bitmap the desktop paints.
            let gp = desk_icons::ensure_cached(idx, ipx);
            if !gp.is_null() {
                if let Some(sc_) = Scratch::new(ipx, ipx) {
                    draw_cached_icon_gp(sc_.dc, gp, ipx);
                    let px = sc_.pixels();
                    drop(sc_);
                    let shadow = icon_shadow_pixels(&px, c.dark);
                    let step = sc(1).max(1);
                    if c.dark {
                        for (dx, dy) in [(1, 1), (-1, 1), (1, -1), (-1, -1)] { surf.over(&shadow, ipx, ipx, ix + dx, iy + dy); }
                    } else {
                        surf.over(&shadow, ipx, ipx, ix + step, iy + step);
                    }
                    surf.over(&px, ipx, ipx, ix, iy);
                }
            }
        }
        let label = crate::shown_name(name, true);
        if big {
            // Selected icon captions are deferred to a topmost pass after every icon is drawn.
            if !selected.contains(&k) {
                let label_w = desk_alpha::label_max_width(ipx, cw);
                let left = x + (cw - label_w) / 2;
                let tr = RECT { left, top: y + sc(4) + ipx, right: left + label_w, bottom: y + ch };
                wrapped_text_at(&mut surf, &label, tr, c.text, MAX_ICON_LABEL_LINES);
            }
        } else {
            let tr = RECT { left: x + sc(24), top: y, right: x + cw - sc(2), bottom: y + ch };
            text_at(&mut surf, &label, tr, c.text, true);
        }
    }
    // Selected icon captions are drawn last, with no line limit or ellipsis, so the full name may extend past its
    // cell and cover icons below. Draw lower rows first and upper rows last: an upper expanded label stays on top.
    if big && n > 0 {
        let mut expanded: Vec<usize> = selected.iter().copied().filter(|&k| k < n).collect();
        expanded.sort_unstable();
        expanded.dedup();
        let icon_px = sc(sh.px());
        for k in expanded.into_iter().rev() {
            let Some(name) = sh.items.get(k) else { continue };
            let (x, y, cw, ch) = icon_slot(k, rc.right, sh.scale);
            let label_w = desk_alpha::label_max_width(icon_px, cw);
            let left = x + (cw - label_w) / 2;
            let tr = RECT { left, top: y + sc(4) + icon_px, right: left + label_w, bottom: y + ch };
            wrapped_text_at(&mut surf, &crate::shown_name(name, true), tr, c.text, usize::MAX);
        }
    }
    if n == 0 {
        let hint = if sh.dir().is_some() {
            t!("Папка пуста или недоступна", "Folder is empty or unavailable", ja: "フォルダーが空か利用できません", pt: "A pasta está vazia ou indisponível", zh: "文件夹为空或无法访问", es: "La carpeta está vacía o no está disponible", de: "Ordner ist leer oder nicht verfügbar", fr: "Dossier vide ou indisponible", tr: "Klasör boş veya kullanılamıyor", tw: "資料夾是空的或無法存取", ko: "폴더가 비어 있거나 사용할 수 없음", it: "La cartella è vuota o non disponibile")
        } else {
            t!("把桌面图标拖进来", "Drop desktop icons here", ja: "デスクトップのアイコンをここへ", pt: "Solte ícones aqui", zh: "把桌面图标拖进来", es: "Arrastra iconos aquí", de: "Symbole hier ablegen", fr: "Déposez des icônes ici", tr: "Simgeleri buraya bırak", tw: "把桌面圖示拖進來", ko: "아이콘을 여기에 끌어놓기", it: "Rilascia qui le icone del desktop")
        };
        let tr = RECT { left: PAD, top: title_h + PAD, right: rc.right - PAD, bottom: rc.bottom - PAD };
        text_at(&mut surf, hint, tr, c.dim, false);
    }
    // Rubber-band outline and translucent accent fill are drawn last, above icons and labels.
    if let Some(m) = marquee {
        let r = RECT { left: m.start.x.min(m.current.x), top: m.start.y.min(m.current.y), right: m.start.x.max(m.current.x), bottom: m.start.y.max(m.current.y) };
        if r.right > r.left && r.bottom > r.top {
            let edge = sc(1).max(1);
            surf.fill_round(r, desk_icons::argb((body_a / 5).max(28), c.accent), 0);
            let stroke = desk_icons::argb(255, c.accent);
            surf.fill_round(RECT { right: r.right, bottom: r.top + edge, ..r }, stroke, 0);
            surf.fill_round(RECT { top: r.bottom - edge, ..r }, stroke, 0);
            surf.fill_round(RECT { right: r.left + edge, ..r }, stroke, 0);
            surf.fill_round(RECT { left: r.right - edge, ..r }, stroke, 0);
        }
    }
    surf.premultiply();
    // the surface goes up through a DIB section the window shows as a whole
    let mut bmi: BITMAPINFO = std::mem::zeroed();
    bmi.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
    bmi.bmiHeader.biWidth = wd;
    bmi.bmiHeader.biHeight = -ht;
    bmi.bmiHeader.biPlanes = 1;
    bmi.bmiHeader.biBitCount = 32;
    let mut bits: *mut std::ffi::c_void = ptr::null_mut();
    let bmp = CreateDIBSection(ptr::null_mut(), &bmi, DIB_RGB_COLORS, &mut bits, ptr::null_mut(), 0);
    if bmp.is_null() || bits.is_null() { return; }
    std::ptr::copy_nonoverlapping(surf.px.as_ptr(), bits as *mut u32, surf.px.len());
    let screen = GetDC(ptr::null_mut());
    let mdc = CreateCompatibleDC(screen);
    ReleaseDC(ptr::null_mut(), screen);
    let old_bmp = SelectObject(mdc, bmp);
    let size = SIZE { cx: wd, cy: ht };
    let pt_src = POINT { x: 0, y: 0 };
    GetWindowRect(h, &mut rc);
    let mut pt_dst = POINT { x: rc.left, y: rc.top };
    let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8 };
    #[allow(clippy::unnecessary_mut_passed)] // windows-sys declares *mut POINT / *mut SIZE here
    UpdateLayeredWindow(h, ptr::null_mut(), &mut pt_dst, &size, mdc, &pt_src, 0, &blend, ULW_ALPHA);
    SelectObject(mdc, old_bmp);
    DeleteDC(mdc);
    DeleteObject(bmp);
    }
}