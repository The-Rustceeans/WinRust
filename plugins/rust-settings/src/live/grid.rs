//! rust-settings: the wallpapers as a grid of pictures.
use super::Video;
use crate::*;

/// Thumbnails in a line, and how many are shown before "show all".
pub(crate) const PER_LINE: usize = 4;
const FIRST: usize = PER_LINE * 2;
static ALL_WALLS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub(crate) fn toggle_all() {
    ALL_WALLS.fetch_xor(true, std::sync::atomic::Ordering::Relaxed);
}

/// The picture of column `c` in a line whose first row starts at `top`, in a page from `left` to `right`.
pub(crate) fn tile(left: i32, right: i32, top: i32, c: usize, dpi: i32) -> RECT {
    let p = |v: i32| v * dpi / 96;
    let w = (right - left) / PER_LINE as i32;
    let x = left + w * c as i32;
    RECT { left: x + p(8), top: top + p(6), right: x + w - p(8), bottom: top + p(78) }
}

/// The trash button on one of the user's own videos: the top right corner of its picture.
pub(crate) fn trash(view: RECT, dpi: i32) -> RECT {
    let p = |v: i32| v * dpi / 96;
    RECT { left: view.right - p(32), top: view.top + p(4), right: view.right - p(4), bottom: view.top + p(32) }
}

/// Wallpapers as a grid of pictures: two lines of them, the rest behind one row.
pub(super) fn grid(rows: &mut Vec<Row>, list: Vec<Video>) {
    let (total, all) = (list.len(), ALL_WALLS.load(std::sync::atomic::Ordering::Relaxed));
    for line in list.chunks(PER_LINE).take(if all { usize::MAX } else { FIRST / PER_LINE }) {
        rows.extend([Row::Walls(line.to_vec(), 0), Row::Walls(line.to_vec(), 1)]);
    }
    if total > FIRST {
        let text = if all {
            t!("Свернуть", "Show less", ar: "عرض أقل", ja: "折りたたむ", pt: "Mostrar menos", zh: "收起", es: "Mostrar menos", de: "Weniger anzeigen", fr: "Réduire", tr: "Daha az göster", tw: "收合", ko: "간략히 보기", uk: "Згорнути", pl: "Pokaż mniej").to_string()
        } else {
            tf!("Показать все ({})", "Show all ({})", ar: "عرض الكل ({})", ja: "すべて表示 ({})", pt: "Mostrar todos ({})", zh: "全部显示（{}）", es: "Mostrar todos ({})", de: "Alle anzeigen ({})", fr: "Tout afficher ({})", tr: "Tümünü göster ({})", tw: "顯示全部（{}）", ko: "모두 보기 ({})", uk: "Показати всі ({})", pl: "Pokaż wszystkie ({})", total)
        };
        rows.push(Row::Item(text, String::new(), Cmd::MoreWalls));
    }
}
