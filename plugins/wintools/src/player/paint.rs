use super::gdip as g;
use super::icons::{folder_icon, paint_bar, play_pause_icon, prev_next_icon, speaker_icon};
use super::playlist::clock;
use super::state::*;
use crate::{draw, gui::*, theme};
use windows_sys::Win32::Graphics::Gdi::*;
use winrust_common::{
    style::{self, card, mix, pal},
    t,
};

pub(super) fn label(dc: HDC, s: &str, rect: RECT, colour: u32, pt: i32, weight: i32, format: u32) {
    let f = draw::Font::new(theme::ui_face(), pt, weight);
    draw::text(dc, s, rect, colour, &f, format);
}

pub(super) fn inset(rect: RECT, dx: i32, dy: i32) -> RECT {
    r(rect.left + dx, rect.top + dy, rect.right - dx, rect.bottom - dy)
}

/// The video surface's own paint: the audio placeholder, the empty hint, or black behind the video.
pub(super) fn paint_screen(dc: HDC, rc: RECT) {
    let c = pal();
    let kind = SCREEN.with_borrow(Clone::clone);
    if kind == ScreenKind::Video {
        draw::fill(dc, &rc, 0);
        return;
    }
    let sq = style::style().square();
    if sq || !g::gradient(dc, rc, mix(c.bg, c.accent, 0.07), c.bg) {
        draw::fill(dc, &rc, c.bg);
    }
    let (cx, cy) = (rc.right / 2, rc.bottom / 2);
    if rc.bottom - rc.top < px(60) || rc.right - rc.left < px(90) {
        return;
    }
    let tile = px(108).min(rc.bottom - px(104)).max(px(48));
    let tc = cy - px(24);
    let tr = r(cx - tile / 2, tc - tile / 2, cx + tile / 2, tc + tile / 2);
    let rad = if sq { 0 } else { px(28) };
    g::panel(dc, tr, mix(c.bg, c.accent, 0.16), Some(mix(c.bg, c.accent, 0.42)), rad);
    let (title, sub) = match &kind {
        ScreenKind::Empty => {
            let s = px(30) as f32;
            let tx = (tr.left + tr.right) as f32 / 2.0 + s * 0.05;
            let ty = (tr.top + tr.bottom) as f32 / 2.0;
            g::poly(dc, &[(tx - s * 0.32, ty - s * 0.46), (tx - s * 0.32, ty + s * 0.46), (tx + s * 0.50, ty)], c.accent, px(2) as f32);
            (
                t!("Откройте медиафайл", "Open a media file", ar: "افتح ملف وسائط", ja: "メディアファイルを開く", pt: "Abra um arquivo de mídia", zh: "打开媒体文件", es: "Abre un archivo multimedia", de: "Mediendatei öffnen", fr: "Ouvrir un fichier multimédia", tr: "Bir medya dosyası aç", tw: "開啟媒體檔案", uk: "Відкрийте медіафайл", pl: "Otwórz plik multimedialny").to_string(),
                t!("…или перетащите его сюда", "or drop it here", ar: "أو أفلته هنا", ja: "またはここへドロップ", pt: "ou solte-o aqui", zh: "或将其拖放到这里", es: "o suéltalo aquí", de: "oder hierher ziehen", fr: "ou déposez-le ici", tr: "veya buraya bırakın", tw: "或將它拖放到這裡", uk: "…або перетягніть його сюди", pl: "lub upuść go tutaj").to_string(),
            )
        }
        ScreenKind::Audio(name, line) => {
            label(dc, "♫", tr, c.accent, 32, 400, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
            (name.clone(), line.clone())
        }
        ScreenKind::Video => return,
    };
    let y = tr.bottom + px(16);
    if y + px(24) < rc.bottom {
        label(dc, &title, r(rc.left + px(20), y, rc.right - px(20), y + px(24)), c.text, 11, 600, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS);
    }
    if !sub.is_empty() && y + px(48) < rc.bottom {
        label(dc, &sub, r(rc.left + px(20), y + px(26), rc.right - px(20), y + px(46)), c.dim, 9, 400, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS);
    }
}

pub(super) fn paint_caption(dc: HDC, rect: RECT, s: &str, full: bool) {
    let c = pal();
    let f = draw::Font::new(theme::ui_face(), if full { 16 } else { 11 }, 400);
    let mut box_r = inset(rect, px(24), px(4));
    let width = (box_r.right - box_r.left).max(1);
    let height = draw::height(dc, s, width, &f, DT_CENTER | DT_WORDBREAK | DT_EDITCONTROL);
    if height < box_r.bottom - box_r.top {
        let off = ((box_r.bottom - box_r.top) - height) / 2;
        box_r.top += off;
        box_r.bottom = box_r.top + height + px(2);
    }
    draw::text(dc, s, box_r, c.text, &f, DT_CENTER | DT_WORDBREAK | DT_EDITCONTROL);
}

pub(super) fn paint_playlist(dc: HDC, g: &Geom) {
    let c = pal();
    let sq = style::style().square();
    let rad = if sq { 0 } else { px(12) };
    let surface = if sq { mix(c.bg, c.text, 0.04) } else { card() };
    g::panel(dc, g.playlist, surface, Some(c.line), rad);
    let hdr = r(g.playlist.left + px(14), g.playlist.top + px(9), g.playlist.right - px(14), g.playlist.top + px(39));
    let count = LIST.with_borrow(Vec::len);
    label(dc, t!("Список", "Playlist", ar: "قائمة التشغيل", ja: "プレイリスト", pt: "Lista", zh: "播放列表", es: "Lista", de: "Wiedergabeliste", fr: "Liste de lecture", tr: "Oynatma listesi", tw: "播放清單", uk: "Список відтворення", pl: "Lista odtwarzania"), hdr, c.text, 9, 600, DT_LEFT | DT_VCENTER | DT_SINGLELINE);
    label(dc, &count.to_string(), hdr, c.dim, 9, 400, DT_RIGHT | DT_VCENTER | DT_SINGLELINE);
    draw::fill(dc, &r(g.playlist.left + px(12), g.playlist.top + px(39), g.playlist.right - px(12), g.playlist.top + px(40)), c.line);
    let top = g.playlist.top + px(45);
    if count == 0 {
        label(dc, t!("Нет файлов", "No tracks", ar: "لا توجد مسارات", ja: "曲がありません", pt: "Nenhuma faixa", zh: "没有曲目", es: "Sin pistas", de: "Keine Titel", fr: "Aucune piste", tr: "Parça yok", tw: "沒有曲目", uk: "Немає файлів", pl: "Brak ścieżek"), r(g.playlist.left, top, g.playlist.right, top + px(48)), c.dim, 9, 400, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
        return;
    }
    let cur = CURRENT.get();
    let hot = UI.with_borrow(|u| u.hot);
    let scroll = UI.with_borrow(|u| u.scroll);
    let rh = px(32);
    for row_i in 0..g.visible {
        let i = scroll + row_i;
        if i >= count {
            break;
        }
        let row = r(g.playlist.left + px(8), top + row_i as i32 * rh, g.playlist.right - px(8), top + (row_i as i32 + 1) * rh - px(3));
        let is_cur = Some(i) == cur;
        let is_hot = hot == Part::Row(i);
        let rr = if sq { 0 } else { px(8) };
        if is_cur {
            g::round_fill(dc, row, mix(surface, c.accent, 0.16), rr);
            g::round_fill(dc, r(row.left + px(4), row.top + px(7), row.left + px(7), row.bottom - px(7)), c.accent, if sq { 0 } else { px(3) });
        } else if is_hot {
            g::round_fill(dc, row, c.hover, rr);
        }
        label(dc, &(i + 1).to_string(), r(row.left + px(12), row.top, row.left + px(38), row.bottom), if is_cur { c.accent } else { c.dim }, 9, 400, DT_RIGHT | DT_VCENTER | DT_SINGLELINE);
        let name = LIST.with_borrow(|l| l.get(i).map(|f| f.file_name().unwrap_or_default().to_string_lossy().into_owned()).unwrap_or_default());
        label(dc, &name, r(row.left + px(46), row.top, row.right - px(8), row.bottom), c.text, 9, 400, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS);
    }
    if count > g.visible && g.visible > 0 {
        let track = r(g.playlist.right - px(7), top, g.playlist.right - px(4), top + g.visible as i32 * rh - px(3));
        let track_h = (track.bottom - track.top).max(1);
        let thumb_h = ((track_h * g.visible as i32 / count as i32).max(px(24))).min(track_h);
        let max_scroll = (count - g.visible).max(1) as i32;
        let ty = track.top + (track_h - thumb_h) * scroll as i32 / max_scroll;
        let srad = if sq { 0 } else { px(3) };
        g::round_fill(dc, track, c.line, srad);
        g::round_fill(dc, r(track.left, ty, track.right, ty + thumb_h), c.dim, srad);
    }
}

pub(super) fn paint_main(dc: HDC, rc: RECT) {
    let c = pal();
    let sq = style::style().square();
    draw::fill(dc, &rc, c.bg);
    let g = geom();
    if !g.full {
        paint_bar(dc, &g);
    }
    let caption = SUB_LINE.with_borrow(Clone::clone);
    if g.subs.bottom > g.subs.top && !caption.is_empty() {
        paint_caption(dc, g.subs, &caption, g.full);
    }
    if g.full {
        return;
    }
    if g.list_shown {
        paint_playlist(dc, &g);
    }
    let (hot, pressed, drag) = UI.with_borrow(|u| (u.hot, u.pressed, u.drag));
    let line_h = px(4);
    let track_col = mix(c.line, c.text, 0.18);
    let kn = |d: i32| if sq { 0 } else { d };

    // ---- seek bar ----
    let mid = (g.seek.top + g.seek.bottom) / 2;
    let track = r(g.seek.left, mid - line_h / 2, g.seek.right, mid + line_h / 2);
    g::round_fill(dc, track, track_col, line_h);
    let p = PROG.get().clamp(0.0, 1.0);
    let kx = g.seek.left as f32 + (g.seek.right - g.seek.left) as f32 * p;
    if kx > g.seek.left as f32 + 2.0 {
        g::round_fill(dc, r(track.left, track.top, kx.round() as i32, track.bottom), c.accent, line_h);
    }
    let hot_seek = hot == Part::Seek || drag == Some(Part::Seek) || pressed == Some(Part::Seek);
    let kd = if hot_seek { px(15) } else { px(12) } as f32;
    let ky = mid as f32;
    if sq {
        let (xi, h) = (kx.round() as i32, (kd / 2.0).round() as i32);
        draw::fill(dc, &r(xi - h - 1, mid - h - 1, xi + h + 1, mid + h + 1), c.text);
        draw::fill(dc, &r(xi - h, mid - h, xi + h, mid + h), c.accent);
    } else {
        g::circle(dc, kx, ky, kd + 4.0, c.bg); // a clean gap between the knob and the line
        g::circle(dc, kx, ky, kd, if hot_seek { mix(c.accent, c.text, 0.15) } else { c.accent });
    }

    // ---- time: current time in text colour, the length dimmed ----
    let len = DUR.get();
    let ft = draw::Font::new(theme::ui_face(), 9, 400);
    let total = format!("/ {}", clock(len));
    let tw = draw::width(dc, &total, &ft);
    let t_right = g.time.right - px(2);
    let tr = r(t_right - tw - px(4), g.time.top, t_right, g.time.bottom);
    draw::text(dc, &total, tr, c.dim, &ft, DT_RIGHT | DT_VCENTER | DT_SINGLELINE);
    let cr = r(g.time.left, g.time.top, tr.left - px(4), g.time.bottom);
    draw::text(dc, &clock(POS.get()), cr, c.text, &ft, DT_RIGHT | DT_VCENTER | DT_SINGLELINE);

    // ---- Open pill ----
    let hot_open = hot == Part::Open;
    let press_open = pressed == Some(Part::Open);
    let back = if press_open { c.active } else if hot_open { c.hover } else { mix(c.bg, c.text, 0.03) };
    let border = if hot_open || press_open { mix(c.line, c.accent, 0.55) } else { c.line };
    g::panel(dc, g.open_btn, back, Some(border), kn(px(11)));
    folder_icon(dc, r(g.open_btn.left + px(10), g.open_btn.top, g.open_btn.left + px(32), g.open_btn.bottom), c.text);
    label(dc, t!("Открыть…", "Open…", ar: "فتح…", ja: "開く…", pt: "Abrir…", zh: "打开…", es: "Abrir…", de: "Öffnen…", fr: "Ouvrir…", tr: "Aç…", tw: "開啟…", uk: "Відкрити…", pl: "Otwórz…"), r(g.open_btn.left + px(34), g.open_btn.top, g.open_btn.right - px(8), g.open_btn.bottom), c.text, 9, 400, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS);

    // ---- previous / next ----
    let round_back = |part: Part, rect: &RECT| {
        if hot == part || pressed == Some(part) {
            let col = if pressed == Some(part) { c.active } else { c.hover };
            if sq {
                draw::fill(dc, rect, col);
            } else {
                g::circle(dc, (rect.left + rect.right) as f32 / 2.0, (rect.top + rect.bottom) as f32 / 2.0, (rect.right - rect.left) as f32, col);
            }
        }
    };
    for (part, rect, dir) in [(Part::Prev, g.prev_btn, -1.0f32), (Part::Next, g.next_btn, 1.0f32)] {
        let (bx, by) = ((rect.left + rect.right) as f32 / 2.0, (rect.top + rect.bottom) as f32 / 2.0);
        round_back(part, &rect);
        prev_next_icon(dc, bx, by, dir, if hot == part { c.text } else { mix(c.text, c.dim, 0.25) });
    }

    // ---- play / pause ----
    let ink = draw::on(c.accent);
    let (pcx, pcy) = ((g.play_btn.left + g.play_btn.right) as f32 / 2.0, (g.play_btn.top + g.play_btn.bottom) as f32 / 2.0);
    let play_back = mix(c.accent, ink, if pressed == Some(Part::Play) { 0.24 } else if hot == Part::Play { 0.13 } else { 0.0 });
    if sq {
        draw::fill(dc, &g.play_btn, play_back);
        draw::fill(dc, &inset(g.play_btn, 1, 1), play_back);
    } else {
        g::circle(dc, pcx, pcy, (g.play_btn.right - g.play_btn.left) as f32, play_back);
    }
    play_pause_icon(dc, pcx, pcy, PLAYING.get(), ink);

    // ---- volume ----
    let vol = volume();
    let hot_vol = hot == Part::Volume || drag == Some(Part::Volume);
    round_back(Part::Speaker, &g.vol_icon);
    speaker_icon(dc, g.vol_icon, if hot_vol || hot == Part::Speaker { c.text } else { c.dim }, vol);
    let vmid = (g.vol.top + g.vol.bottom) / 2;
    let vtrack = r(g.vol.left, vmid - line_h / 2, g.vol.right, vmid + line_h / 2);
    g::round_fill(dc, vtrack, track_col, line_h);
    let vx = g.vol.left as f32 + (g.vol.right - g.vol.left) as f32 * vol;
    if vx > g.vol.left as f32 + 2.0 {
        g::round_fill(dc, r(vtrack.left, vtrack.top, vx.round() as i32, vtrack.bottom), c.accent, line_h);
    }
    let vkd = if hot_vol { px(13) } else { px(10) } as f32;
    let vy = vmid as f32;
    if sq {
        let (xi, h) = (vx.round() as i32, (vkd / 2.0).round() as i32);
        draw::fill(dc, &r(xi - h - 1, vmid - h - 1, xi + h + 1, vmid + h + 1), c.text);
        draw::fill(dc, &r(xi - h, vmid - h, xi + h, vmid + h), c.accent);
    } else {
        g::circle(dc, vx, vy, vkd + 4.0, c.bg);
        g::circle(dc, vx, vy, vkd, if hot_vol { mix(c.accent, c.text, 0.15) } else { c.accent });
    }
}

