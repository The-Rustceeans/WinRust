//! rust-explorer: optional file-type badge overlays in the bottom-right corner of icons/thumbnails (#2867).
#![allow(unsafe_op_in_unsafe_fn)]
use super::*;
use std::sync::OnceLock;
use winrust_common::style::rgb;

static STATE: OnceLock<AtomicBool> = OnceLock::new();

fn flag() -> &'static AtomicBool {
    STATE.get_or_init(|| AtomicBool::new(load_in(&marker())))
}

/// Present: icon/thumbnail views show file-type badges in the bottom-right corner (#2867).
fn marker() -> PathBuf { crate::place_file().with_file_name("type-badges") }

pub(crate) fn load_in(path: &Path) -> bool { path.exists() }

pub(crate) fn set_in(path: &Path, on: bool) {
    if on {
        if let Some(d) = path.parent() { let _ = fs::create_dir_all(d); }
        let _ = fs::write(path, "1");
    } else {
        let _ = fs::remove_file(path);
    }
}

pub(crate) fn on() -> bool { flag().load(Relaxed) }

#[cfg(test)]
#[allow(dead_code)]
pub(crate) fn set(on: bool) { flag().store(on, Relaxed); }

/// Persists the choice for new windows and repaints this window's icon lists live.
pub(crate) fn toggle(h: HWND) {
    let next = !on();
    set_in(&marker(), next);
    flag().store(next, Relaxed);
    let _ = h;
    let (main, grouped) = ST.with_borrow(|st| (st.main_list, st.glist));
    for l in [main, grouped] {
        if !l.is_null() { unsafe { InvalidateRect(l, ptr::null(), 0) }; }
    }
}

pub(crate) fn label() -> &'static str {
    t!("Пиктограммы типа файла", "File type badges", ja: "ファイルの種類バッジ", pt: "Emblemas de tipo de arquivo", zh: "文件类型角标", cs: "Odznaky typu souboru", es: "Insignias de tipo de archivo", de: "Dateityp-Symbole", fr: "Badges de type de fichier", tr: "Dosya türü rozetleri", tw: "檔案類型圖示標記", ko: "파일 형식 배지", uk: "Піктограми типу файлу", it: "Badge del tipo di file")
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum BadgeKind { Image, Video, Audio, Document, Archive }

fn ext_in(ext: &str, list: &[&str]) -> bool {
    list.iter().any(|&e| ext.eq_ignore_ascii_case(e))
}

/// File-type badge category for `name`; directories and shortcuts return `None` so badges never collide with link arrows.
pub(crate) fn badge_for(name: &str, is_dir: bool, is_link: bool) -> Option<BadgeKind> {
    if is_dir || is_link || crate::desk_arrow::is_shortcut_name(name) { return None; }
    let ext = Path::new(name).extension()?.to_str()?;
    if ext_in(ext, &["png", "jpg", "jpeg", "webp", "gif", "bmp", "ico", "tif", "tiff", "avif", "heic", "heif", "svg", "raw", "dng", "cr2", "nef", "arw", "psd"]) {
        Some(BadgeKind::Image)
    } else if ext_in(ext, &["mp4", "mkv", "mov", "avi", "webm", "wmv", "m4v", "flv", "ts", "mts", "m2ts", "mpg", "mpeg", "3gp"]) {
        Some(BadgeKind::Video)
    } else if ext_in(ext, &["mp3", "wav", "flac", "ogg", "opus", "aac", "m4a", "wma", "aiff", "mid", "midi"]) {
        Some(BadgeKind::Audio)
    } else if ext_in(ext, &["pdf", "doc", "docx", "xls", "xlsx", "ppt", "pptx", "txt", "md", "rtf", "odt", "ods", "odp", "csv", "epub"]) {
        Some(BadgeKind::Document)
    } else if ext_in(ext, &["zip", "7z", "rar", "tar", "gz", "tgz", "bz2", "xz", "zst", "cab", "iso"]) {
        Some(BadgeKind::Archive)
    } else {
        None
    }
}

/// Segoe MDL2 Assets / Segoe Fluent Icons glyph for each badge category.
pub(crate) fn glyph(kind: BadgeKind) -> &'static str {
    match kind {
        BadgeKind::Image => "\u{EB9F}",
        BadgeKind::Video => "\u{E714}",
        BadgeKind::Audio => "\u{E8D6}",
        BadgeKind::Document => "\u{E8A5}",
        BadgeKind::Archive => "\u{F012}",
    }
}

fn glyph_color(kind: BadgeKind, light: bool) -> u32 {
    let tint = match kind {
        BadgeKind::Image => if light { rgb(24, 118, 210) } else { rgb(96, 198, 255) },
        BadgeKind::Video => if light { rgb(124, 58, 202) } else { rgb(194, 146, 255) },
        BadgeKind::Audio => if light { rgb(194, 48, 108) } else { rgb(255, 142, 184) },
        BadgeKind::Document => if light { rgb(36, 108, 178) } else { rgb(134, 204, 255) },
        BadgeKind::Archive => if light { rgb(168, 104, 16) } else { rgb(255, 202, 102) },
    };
    mix(pal().text, tint, 0.55)
}

/// Bottom-right badge rectangle inside `icon_rect` for an icon/thumbnail of edge `px` (physical pixels).
/// Kept within the bottom-right quadrant so it never overlaps the top-left check box or bottom-left shortcut arrow.
pub(crate) fn badge_rect(icon_rect: RECT, px: i32) -> RECT {
    let w = (icon_rect.right - icon_rect.left).max(0);
    let h = (icon_rect.bottom - icon_rect.top).max(0);
    let edge = px.min(w).min(h);
    if edge <= 0 { return rc(icon_rect.right, icon_rect.bottom, icon_rect.right, icon_rect.bottom); }
    let side = (edge / 3).clamp(sc(14), sc(22)).min((edge / 2).max(1));
    let max_inset = ((edge / 2) - side).max(0);
    let inset = (edge / 24).min(sc(4)).min(max_inset);
    let (right, bottom) = (icon_rect.right - inset, icon_rect.bottom - inset);
    rc(right - side, bottom - side, right, bottom)
}

unsafe fn draw_badge(dc: HDC, r: RECT, kind: BadgeKind) {
    let side = (r.right - r.left).min(r.bottom - r.top);
    if side <= 2 { return; }
    let light = winrust_common::style::style().light();
    let bg = if light { winrust_common::style::card() } else { mix(pal().bg, 0, 0.35) };
    let border = mix(pal().line, pal().text, if light { 0.24 } else { 0.30 });
    let rad = sc(5).min(side / 2);
    fill(dc, r, border, rad);
    let inner = rc(r.left + 1, r.top + 1, r.right - 1, r.bottom - 1);
    if inner.right > inner.left && inner.bottom > inner.top {
        fill(dc, inner, bg, (rad - 1).max(0));
    }
    let logical_glyph = (((side as f32 / scale().max(0.5)) * 0.62).round() as i32).clamp(8, 14);
    let f = kept_font(logical_glyph, 400, winrust_common::style::icon_face()) as HFONT;
    let old = SelectObject(dc, f);
    text(dc, glyph(kind), inner, glyph_color(kind, light), DT_CENTER);
    SelectObject(dc, old);
}

/// Draws file-type badges over visible icon/thumbnail items in folder windows (skipped on desktop, Small icons and List view).
pub(crate) unsafe fn draw_all(list: HWND, dc: HDC, cr: RECT) {
    if desk() || !on() || viewmode::compact_icon() { return; }
    SetBkMode(dc, TRANSPARENT as i32);
    for i in overlays::in_view(list) {
        let kind = ST.with(|c| c.try_borrow().ok().and_then(|st| {
            if this_pc(&st.dir) && !searching() { return None; }
            let r = st.rows.get(i as usize)?;
            if r.hdr { return None; }
            let is_link = crate::desk_arrow::is_shortcut_name(&r.name);
            badge_for(&r.name, r.dir, is_link)
        }));
        let Some(kind) = kind else { continue; };
        let Some(icon_r) = overlays::picture(list, i as usize, cr) else { continue; };
        let px = (icon_r.right - icon_r.left).min(icon_r.bottom - icon_r.top);
        if px <= 0 { continue; }
        draw_badge(dc, badge_rect(icon_r, px), kind);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rects_overlap(a: RECT, b: RECT) -> bool {
        a.left < b.right && a.right > b.left && a.top < b.bottom && a.bottom > b.top
    }

    #[test]
    fn classifies_all_five_categories_case_insensitively() {
        for name in ["photo.png", "SHOT.JPG", "a.JPEG", "pic.webp", "anim.GIF", "icon.ico", "raw.DNG", "scan.tiff", "art.psd", "vec.svg", "cam.heic"] {
            assert_eq!(badge_for(name, false, false), Some(BadgeKind::Image), "{name}");
        }
        for name in ["clip.mp4", "movie.MKV", "vid.Mov", "old.AVI", "web.webm", "stream.m2ts", "phone.3GP"] {
            assert_eq!(badge_for(name, false, false), Some(BadgeKind::Video), "{name}");
        }
        for name in ["song.mp3", "TRACK.FLAC", "voice.ogg", "note.OPUS", "mix.m4a", "tune.MID", "wave.wav"] {
            assert_eq!(badge_for(name, false, false), Some(BadgeKind::Audio), "{name}");
        }
        for name in ["spec.pdf", "notes.TXT", "readme.md", "report.DOCX", "sheet.xlsx", "deck.PPTX", "book.epub", "data.csv"] {
            assert_eq!(badge_for(name, false, false), Some(BadgeKind::Document), "{name}");
        }
        for name in ["bundle.zip", "pack.7Z", "split.rar", "src.tar", "log.GZ", "backup.tgz", "pkg.zst", "disc.ISO"] {
            assert_eq!(badge_for(name, false, false), Some(BadgeKind::Archive), "{name}");
        }
        assert_eq!(badge_for(r"C:\Users\me\Pictures\VACATION.PNG", false, false), Some(BadgeKind::Image));
    }

    #[test]
    fn skips_directories_shortcuts_and_unknown_extensions() {
        assert_eq!(badge_for("Photos.png", true, false), None);
        assert_eq!(badge_for("video.mp4", false, true), None);
        assert_eq!(badge_for("movie.lnk", false, false), None);
        assert_eq!(badge_for("site.URL", false, false), None);
        assert_eq!(badge_for("Makefile", false, false), None);
        assert_eq!(badge_for(".gitignore", false, false), None);
        assert_eq!(badge_for("app.exe", false, false), None);
        assert_eq!(badge_for("file.", false, false), None);
    }

    #[test]
    fn persistence_round_trips_in_temp_dir() {
        let dir = env::temp_dir().join(format!("rx-type-badges-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let path = dir.join("type-badges");
        assert!(!load_in(&path));
        set_in(&path, true);
        assert!(load_in(&path));
        set_in(&path, false);
        assert!(!load_in(&path));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn badge_rect_fits_bottom_right_without_overlapping_checks_or_link_arrow() {
        set_dpi(96);
        // Small (16), Medium (48), Large (96), Extra-Large (256)
        for px in [viewmode::SMALL, 48, 96, 256] {
            let icon = rc(10, 20, 10 + px, 20 + px);
            let b = badge_rect(icon, px);
            assert!(b.right > b.left && b.bottom > b.top, "non-empty for {px}");
            assert!(b.left >= icon.left && b.top >= icon.top && b.right <= icon.right && b.bottom <= icon.bottom, "inside icon_rect for {px}");
            // strictly in bottom-right quadrant
            assert!(b.left >= icon.left + px / 2 && b.top >= icon.top + px / 2, "bottom-right quadrant for {px}");
            // bottom-left shortcut arrow occupies [icon.left .. icon.left + px/2, icon.top + px/2 .. icon.bottom]
            let arrow = rc(icon.left, icon.top + px / 2, icon.left + px / 2, icon.bottom);
            assert!(!rects_overlap(b, arrow), "no overlap with shortcut arrow for {px}");
            // top-left check box on thumbnail sizes (Medium / Large / Extra-Large)
            if px >= 48 {
                let check = rc(icon.left + sc(GRID_CARD_X), icon.top + sc(GRID_CARD_TOP), icon.left + sc(GRID_CARD_X) + sc(16), icon.top + sc(GRID_CARD_TOP) + sc(16));
                assert!(!rects_overlap(b, check), "no overlap with check box for {px}");
            }
        }
    }
}
