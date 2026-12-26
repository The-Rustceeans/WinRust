//! Start panel GPU scene: the per-frame command list laid out as rust-glass painter calls.

use super::icons::{disk_load, disk_store, glyph_rgba, icon_rgba};
use super::*;
use std::collections::HashMap;

pub(super) struct Panel {
    pub(super) cmds: Vec<Cmd>,
    pub(super) icons: HashMap<String, (isize, ImageId)>,
    /// cmds index range clipped to the list viewport: `(start, end, [x0, y0, x1, y1])` physical px.
    pub(super) clip: Option<(usize, usize, [i32; 4])>,
}

impl App for Panel {
    fn update(&mut self, ctx: &mut Context, _: &FrameInfo) {
        // the GDI side uses the style's UI face; rust-glass would otherwise pick "Segoe UI Variable" instead of the
        // style's "Segoe UI Variable Text" (or the user's chosen font)
        let face = winrust_common::style::ui_face();
        if ctx.text.sans != face {
            ctx.text.sans = face.to_string();
        }
        // icons first: changed handles become GPU images before the painter borrows ctx
        for c in &self.cmds {
            if let Cmd::Icon { key, ic, size, .. } = c {
                let ic = *ic;
                if let Some(&(seen, _)) = self.icons.get(key) {
                    if seen == ic {
                        continue; // unchanged handle: the image is already made
                    }
                }
                let id = if ic != 0 {
                    match unsafe { icon_rgba(ic, *size) } {
                        Some((w, h, px)) => {
                            disk_store(key, w as i32, h as i32, &px);
                            ctx.add_image(w, h, px.clone())
                        }
                        None => ImageId::default(),
                    }
                } else if let Some(px) = disk_load(key, *size) {
                    ctx.add_image(*size as u32, *size as u32, px)
                } else {
                    ImageId::default()
                };
                self.icons.insert(key.clone(), (ic, id));
            }
        }
        for c in &self.cmds {
            if let Cmd::Glyph { ch, size, color, .. } = c {
                let key = format!("glyph:{:x}:{size}:{color:08x}", *ch as u32);
                if let std::collections::hash_map::Entry::Vacant(e) = self.icons.entry(key) {
                    if let Some((w, h, px)) = unsafe { glyph_rgba(*ch, *size, *color) } {
                        let id = ctx.add_image(w, h, px);
                        e.insert((0, id));
                    }
                }
            }
        }
        // one line inside the tile: a name wider than its rect is truncated with an ellipsis
        let layouts: Vec<Option<std::rc::Rc<rust_glass::text::TextLayout>>> = self.cmds.iter().map(|c| match c {
            Cmd::Text { r, text, font, .. } => {
                let size = (crate::sc(font.px()) as f32).max(6.0);
                let style = font.style(size);
                let avail = ((r[2] - r[0]) as f32).max(1.0);
                let full = ctx.text.layout(text, &style);
                if full.size.x <= avail {
                    Some(full)
                } else {
                    let chars: Vec<char> = text.chars().collect();
                    let (mut lo, mut hi) = (0usize, chars.len());
                    while lo < hi {
                        let mid = (lo + hi + 1).div_ceil(2);
                        let s: String = chars[..mid].iter().collect::<String>() + "…";
                        if ctx.text.layout(&s, &style).size.x <= avail { lo = mid; } else { hi = mid.saturating_sub(1); }
                    }
                    let mut s: String = chars[..lo].iter().collect();
                    s.push('…');
                    Some(ctx.text.layout(&s, &style))
                }
            }
            _ => None,
        }).collect();
        // the panel draws on its own content layer: painter(0) is the background layer, and the default
        // theme surface paints over it every frame (the flat-gray frame the first try showed)
        let layer = ctx.layer(Id::new("gpu-list"), Order::Content);
        let n = self.cmds.len();
        let (cs, ce, clip) = match self.clip {
            Some((s, e, c)) => (s.min(n), e.min(n), Some(c)),
            None => (0, 0, None),
        };
        {
            let mut p = ctx.painter(layer, rect(0.0, 0.0, 1e6, 1e6));
            for i in 0..cs {
                paint_cmd(&mut p, &self.cmds[i], layouts[i].as_ref(), &self.icons);
            }
        }
        if let Some(c) = clip {
            // the scrolling list is clipped to its viewport: the scene now covers the search bar and footer too
            let mut p = ctx.painter(layer, rect(c[0] as f32, c[1] as f32, (c[2] - c[0]) as f32, (c[3] - c[1]) as f32));
            for i in cs..ce {
                paint_cmd(&mut p, &self.cmds[i], layouts[i].as_ref(), &self.icons);
            }
        }
        {
            let mut p = ctx.painter(layer, rect(0.0, 0.0, 1e6, 1e6));
            for i in ce..n {
                paint_cmd(&mut p, &self.cmds[i], layouts[i].as_ref(), &self.icons);
            }
        }
    }
}

/// Paints one command onto `p`: the clipped list pass and the full-canvas passes share it.
fn paint_cmd(p: &mut rust_glass::Painter<'_>, c: &Cmd, layout: Option<&std::rc::Rc<rust_glass::text::TextLayout>>, icons: &HashMap<String, (isize, ImageId)>) {
    match c {
        Cmd::Fill { r, color, rad } => {
            p.fill(rr(*r), *rad as f32, argb_color(*color));
        }
        Cmd::Icon { key, x, y, size, .. } => {
            if let Some((_, id)) = icons.get(key) {
                if *id != ImageId::default() {
                    p.image(rr([*x, *y, *x + *size, *y + *size]), 0.0, *id, rect(0.0, 0.0, 1.0, 1.0), Color::WHITE);
                }
            }
        }
        Cmd::Glyph { ch, x, y, size, color } => {
            let key = format!("glyph:{:x}:{size}:{color:08x}", *ch as u32);
            if let Some((_, id)) = icons.get(&key) {
                if *id != ImageId::default() {
                    p.image(rr([*x, *y, *x + *size, *y + *size]), 0.0, *id, rect(0.0, 0.0, 1.0, 1.0), Color::WHITE);
                }
            }
        }
        Cmd::Text { r, color, align, .. } => {
            let Some(layout) = layout else { return; };
            let ls = layout.size;
            let (rw, rh) = ((r[2] - r[0]) as f32, (r[3] - r[1]) as f32);
            let x = match align {
                1 => r[0] as f32 + ((rw - ls.x) * 0.5).max(0.0),
                2 => r[2] as f32 - ls.x.max(0.0),
                _ => r[0] as f32,
            };
            let y = r[1] as f32 + ((rh - ls.y) * 0.5).max(0.0);
            p.text(vec2(x, y), layout, argb_color(*color));
        }
    }
}
fn rr(r: [i32; 4]) -> Rect {
    rect(r[0] as f32, r[1] as f32, (r[2] - r[0]) as f32, (r[3] - r[1]) as f32)
}

fn argb_color(v: u32) -> Color {
    Color::rgba(
        ((v >> 16) & 255) as f32 / 255.0,
        ((v >> 8) & 255) as f32 / 255.0,
        (v & 255) as f32 / 255.0,
        ((v >> 24) & 255) as f32 / 255.0,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn argb_decodes_to_straight_rgba() {
        let c = argb_color(0xFF12_3456);
        assert!((c.r - 0x12 as f32 / 255.0).abs() < 0.001);
        assert!((c.g - 0x34 as f32 / 255.0).abs() < 0.001);
        assert!((c.b - 0x56 as f32 / 255.0).abs() < 0.001);
        assert_eq!(c.a, 1.0);
    }
}
