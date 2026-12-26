//! Non-interactive decoration outside the content. A pin has its own UI thread.
//! Four thin strips keep shadow memory proportional to perimeter, even at high zoom.
use super::*;

const PAD: i32 = 12;
const LEAVE: u32 = 0x02a3;
const NC_LEAVE: u32 = 0x02a2;

#[derive(Default)]
struct Frame {
    sides: [HWND; 4],
    hidden: bool,
    hover: bool,
    active: bool,
    last: Option<(i32, i32, u32, i32)>,
}

thread_local! { static FRAME: RefCell<Frame>=RefCell::default(); }

pub(super) unsafe fn option(menu: HMENU, id: usize) {
    let flags = if FRAME.with_borrow(|s| s.hidden) { MF_CHECKED } else { 0 };
    AppendMenuW(menu,MF_STRING|flags,id,crate::wide(t!("Скрыть рамку", "Hide border", ar: "إخفاء الحد", zh: "隐藏边框", tw: "隱藏邊框", ja: "枠を非表示", pt: "Ocultar borda", cs: "Skrýt rámeček", es: "Ocultar borde", de: "Rahmen ausblenden", fr: "Masquer la bordure", tr: "Kenarlığı gizle", ko: "테두리 숨기기", uk: "Приховати рамку", pl: "Ukryj obramowanie")).as_ptr());
}

pub(super) unsafe fn toggle(hw: HWND) {
    FRAME.with_borrow_mut(|s| {
        s.hidden = !s.hidden;
        s.sync(hw);
    });
}

pub(super) unsafe fn event(hw: HWND, msg: u32, wp: WPARAM) {
    match msg {
        WM_WINDOWPOSCHANGED | WM_ACTIVATE | WM_MOUSEMOVE | WM_NCMOUSEMOVE | LEAVE | NC_LEAVE => {}
        WM_NCDESTROY => {
            for h in FRAME.take().sides {
                if !h.is_null() {
                    DestroyWindow(h);
                }
            }
            return;
        }
        _ => return,
    }
    if GetWindowLongPtrW(hw, GWLP_USERDATA) == 0 {
        return;
    }
    FRAME.with_borrow_mut(|s| {
        match msg {
            WM_ACTIVATE => s.active = wp & 0xffff != 0,
            WM_MOUSEMOVE | WM_NCMOUSEMOVE => {
                if s.hover {
                    return;
                }
                let flags = TME_LEAVE | if msg == WM_NCMOUSEMOVE { TME_NONCLIENT } else { 0 };
                TrackMouseEvent(&mut TRACKMOUSEEVENT {
                    cbSize: size_of::<TRACKMOUSEEVENT>() as _,
                    dwFlags: flags,
                    hwndTrack: hw,
                    dwHoverTime: 0,
                });
                s.hover = true;
            }
            LEAVE | NC_LEAVE => s.hover = false,
            _ => {}
        }
        s.sync(hw);
    });
}

impl Frame {
    unsafe fn sync(&mut self, hw: HWND) {
        if self.hidden || IsWindowVisible(hw) == 0 {
            for h in self.sides {
                if !h.is_null() {
                    ShowWindow(h, SW_HIDE);
                }
            }
            self.hover = false;
            return;
        }
        let mut r = RECT::default();
        GetWindowRect(hw, &mut r);
        let (w, h) = (r.right - r.left, r.bottom - r.top);
        if w < 1 || h < 1 {
            return;
        }
        let (color, line) = if self.hover || self.active {
            (pal().accent, 2)
        } else {
            (rgb(163, 193, 202), 1)
        };
        let state = (w, h, color, line);
        let redraw = self.last.replace(state) != Some(state);
        let edges = [
            (-PAD, -PAD, w + 2 * PAD, PAD),
            (-PAD, h, w + 2 * PAD, PAD),
            (-PAD, 0, PAD, h),
            (w, 0, PAD, h),
        ];
        for (layer, (x, y, cx, cy)) in self.sides.iter_mut().zip(edges) {
            if layer.is_null() {
                *layer = CreateWindowExW(
                    WS_EX_TOOLWINDOW | WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE | WS_EX_TOPMOST,
                    crate::wide("STATIC").as_ptr(),
                    null(),
                    WS_POPUP,
                    0,
                    0,
                    0,
                    0,
                    null_mut(),
                    null_mut(),
                    GetModuleHandleW(null()),
                    null(),
                );
            }
            if layer.is_null() {
                continue;
            }
            if redraw {
                let dc = CreateCompatibleDC(null_mut());
                let (bmp, bits) = crate::mac::dib(dc, cx, cy);
                if !bmp.is_null() {
                    let old = SelectObject(dc, bmp);
                    for j in 0..cy {
                        for i in 0..cx {
                            *bits.add((j * cx + i) as usize) = pixel(x + i, y + j, w, h, color, line);
                        }
                    }
                    let blend = BLENDFUNCTION {
                        BlendOp: AC_SRC_OVER as u8,
                        BlendFlags: 0,
                        SourceConstantAlpha: 255,
                        AlphaFormat: AC_SRC_ALPHA as u8,
                    };
                    UpdateLayeredWindow(
                        *layer,
                        null_mut(),
                        &POINT {
                            x: r.left + x,
                            y: r.top + y,
                        },
                        &SIZE { cx, cy },
                        dc,
                        &POINT::default(),
                        0,
                        &blend,
                        ULW_ALPHA,
                    );
                    SelectObject(dc, old);
                    DeleteObject(bmp);
                }
                DeleteDC(dc);
            }
            SetWindowPos(
                *layer,
                hw,
                r.left + x,
                r.top + y,
                0,
                0,
                SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW,
            );
        }
    }
}

fn pixel(x: i32, y: i32, w: i32, h: i32, color: u32, line: i32) -> u32 {
    let dx = (-x).max(x - w + 1).max(0);
    let dy = (-y).max(y - h + 1).max(0);
    if dx.max(dy) <= line {
        return argb(color, 255);
    }
    let drop = (2 - y).max(y - h - 1).max(0);
    let fade = (PAD as f32 - ((dx * dx + drop * drop) as f32).sqrt()).max(0.) / PAD as f32;
    ((82. * fade * fade) as u32) << 24
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pin_outline_lights_only_the_outer_pixels() {
        assert_eq!(pixel(-1, 10, 20, 20, 0xff, 1), 0xffff0000);
        assert_eq!(pixel(-2, 10, 20, 20, 0xff, 2), 0xffff0000);
        assert!(pixel(-2, 10, 20, 20, 0xff, 1) < 0xff000000);
        assert!(pixel(10, 22, 20, 20, 0xff, 1) > pixel(10, 26, 20, 20, 0xff, 1));
        assert_eq!(pixel(-PAD, 10, 20, 20, 0xff, 1), 0);
    }
}
