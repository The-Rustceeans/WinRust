//! The live wallpapers as a grid: picture, title, a frame around the one playing and, on the user's own videos, a trash
//! button that asks for a second click.

use super::cache::picture;
use super::*;

/// One of the two rows of a line of wallpaper thumbnails: the line is drawn whole in both, clipped to each.
#[allow(clippy::too_many_arguments)]
pub(super) unsafe fn walls_row(mem: HDC, a: &App, t: &Theme, ink: &mut Ink, r: RECT, line: &[live::Video], half: u8, playing: &mut Option<winrust_common::live_wallpaper::Live>) {
    unsafe {
        let p = |v: i32| v * a.dpi / 96;
        let rd = |v: i32| p(v);
        // a line of pictures drawn whole in each of its two rows, clipped to it
        let top = r.top - p(ROW_H * half as i32);
        let sv = SaveDC(mem);
        IntersectClipRect(mem, r.left, r.top, r.right, r.bottom);
        let whole = ink.clip;
        ink.clip = RECT { left: r.left, top: r.top.max(whole.top), right: r.right, bottom: r.bottom.min(whole.bottom) };
        let playing = playing.get_or_insert_with(winrust_common::live_wallpaper::Live::load);
        for (c, v) in line.iter().enumerate() {
            let view = live::tile(r.left, r.right, top, c, a.dpi);
            let chosen = live::chosen(playing, &v.path);
            if chosen {
                shape(mem, RECT { left: view.left - p(3), top: view.top - p(3), right: view.right + p(3), bottom: view.bottom + p(3) }, t.accent, rd(11));
            }
            picture(mem, view, rd(8), (v.preview.as_deref(), None));
            let own = live::in_own(&v.path);
            let armed = own && a.armed.as_deref() == Some(v.path.as_str());
            if own {
                // on a plate of its own: the picture below can have any colour
                let bin = live::trash(view, a.dpi);
                shape(mem, bin, if armed { winrust_common::style::BAD } else { rgb(32, 32, 32) }, rd(8));
                ink.icon(13.0, "\u{E74D}", bin, rgb(255, 255, 255), DT_CENTER);
            }
            let under = RECT { left: view.left, top: view.bottom + p(3), right: view.right, bottom: top + p(ROW_H * 2) };
            let again = t!("Нажмите ещё раз", "Click again", ja: "もう一度クリック", pt: "Clique de novo", zh: "再次点击", cs: "Klikněte znovu", es: "Haz clic de nuevo", de: "Erneut klicken", fr: "Cliquez à nouveau", tr: "Tekrar tıkla", tw: "再按一下", ko: "다시 클릭", uk: "Натисніть ще раз", it: "Fai di nuovo clic");
            let (title, color) = if armed { (again, winrust_common::style::BAD) } else { (v.title.as_str(), if chosen { t.fg } else { t.dim }) };
            ink.body(12.0, title, under, color, DT_CENTER);
        }
        ink.clip = whole;
        RestoreDC(mem, sv);
    }
}
