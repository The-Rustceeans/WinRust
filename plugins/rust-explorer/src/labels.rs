//! rust-explorer: colour labels of folders (#2191). A labelled folder is a favorite: it shows its colour on its tab and in the left
//! pane, which lists all of them under "Favorites". `%APPDATA%\WinRust\folder-labels.txt`, one `colour<TAB>folder` per line.

use super::*;
use windows_sys::Win32::Graphics::Gdi::{CreateBitmap, DeleteObject, HBITMAP};

/// The colours, in the menu's order: name in the file, 0x00BBGGRR. Strong enough for light and dark windows.
const COLORS: [(&str, u32); 7] = [
    ("red", 0x4D48E5), ("orange", 0x156BF7), ("yellow", 0x03B2E2), ("green", 0x6CA430),
    ("blue", 0xF6823B), ("purple", 0xC64E8E), ("gray", 0x988D8B),
];

type Label = (usize, PathBuf); // place in COLORS, folder

thread_local! { static LABELS: RefCell<Vec<Label>> = const { RefCell::new(Vec::new()) }; } // as last read, for painting

fn color_name(i: usize) -> &'static str {
    match i {
        0 => t!("Красная", "Red", ar: "أحمر", ja: "赤", pt: "Vermelha", zh: "红色", es: "Roja", de: "Rot", fr: "Rouge", tr: "Kırmızı", tw: "紅色", ko: "빨강", uk: "Червона"),
        1 => t!("Оранжевая", "Orange", ar: "برتقالي", ja: "オレンジ", pt: "Laranja", zh: "橙色", es: "Naranja", de: "Orange", fr: "Orange", tr: "Turuncu", tw: "橙色", ko: "주황", uk: "Помаранчева"),
        2 => t!("Жёлтая", "Yellow", ar: "أصفر", ja: "黄", pt: "Amarela", zh: "黄色", es: "Amarilla", de: "Gelb", fr: "Jaune", tr: "Sarı", tw: "黃色", ko: "노랑", uk: "Жовта"),
        3 => t!("Зелёная", "Green", ar: "أخضر", ja: "緑", pt: "Verde", zh: "绿色", es: "Verde", de: "Grün", fr: "Verte", tr: "Yeşil", tw: "綠色", ko: "초록", uk: "Зелена"),
        4 => t!("Синяя", "Blue", ar: "أزرق", ja: "青", pt: "Azul", zh: "蓝色", es: "Azul", de: "Blau", fr: "Bleue", tr: "Mavi", tw: "藍色", ko: "파랑", uk: "Синя"),
        5 => t!("Фиолетовая", "Purple", ar: "بنفسجي", ja: "紫", pt: "Roxa", zh: "紫色", es: "Morada", de: "Violett", fr: "Violette", tr: "Mor", tw: "紫色", ko: "보라", uk: "Фіолетова"),
        _ => t!("Серая", "Gray", ar: "رمادي", ja: "グレー", pt: "Cinza", zh: "灰色", es: "Gris", de: "Grau", fr: "Grise", tr: "Gri", tw: "灰色", ko: "회색", uk: "Сіра"),
    }
}

pub(crate) fn menu_label() -> &'static str {
    t!("Цветная метка", "Color label", ar: "تسمية لونية", ja: "色ラベル", pt: "Etiqueta de cor", zh: "颜色标签", es: "Etiqueta de color", de: "Farbmarkierung", fr: "Étiquette de couleur", tr: "Renk etiketi", tw: "顏色標籤", ko: "색 라벨", uk: "Кольорова мітка")
}

pub(crate) fn favorites_label() -> &'static str {
    t!("Избранное", "Favorites", ar: "المفضلة", ja: "お気に入り", pt: "Favoritos", zh: "收藏", es: "Favoritos", de: "Favoriten", fr: "Favoris", tr: "Sık kullanılanlar", tw: "我的最愛", ko: "즐겨찾기", uk: "Вибране")
}

fn file() -> PathBuf { PathBuf::from(env::var_os("APPDATA").unwrap_or_default()).join(r"WinRust\folder-labels.txt") }

fn parse(text: &str) -> Vec<Label> {
    let mut v: Vec<Label> = Vec::new();
    for l in text.trim_start_matches('\u{feff}').lines() {
        let Some((name, path)) = l.split_once('\t') else { continue };
        let Some(color) = COLORS.iter().position(|c| c.0 == name) else { continue };
        let Some(path) = pins::normalize(Path::new(path)) else { continue };
        if !v.iter().any(|(_, p)| pins::same_path(p, &path)) { v.push((color, path)); }
    }
    v
}

fn format(v: &[Label]) -> String { v.iter().map(|(c, p)| format!("{}\t{}\r\n", COLORS[*c].0, p.display())).collect() }

/// `folder` (normalized) gets the colour, or loses its label. It keeps its place in the list.
fn put_label(v: &mut Vec<Label>, folder: PathBuf, color: Option<usize>) {
    match (v.iter().position(|(_, p)| pins::same_path(p, &folder)), color) {
        (Some(i), Some(c)) => v[i].0 = c,
        (Some(i), None) => { v.remove(i); }
        (None, Some(c)) => v.push((c, folder)),
        (None, None) => {}
    }
}

/// `v` with the entry at `from` moved to place `to` of the list without it; false when nothing moved.
fn reorder(v: &mut Vec<Label>, from: usize, to: usize) -> bool {
    if from >= v.len() { return false; }
    let item = v.remove(from);
    let to = to.min(v.len());
    v.insert(to, item);
    to != from
}

/// An error: the file is there but cannot be read now, so it must not be replaced.
fn read() -> std::io::Result<Vec<Label>> {
    match fs::read_to_string(file()) {
        Ok(text) => Ok(parse(&text)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(e) => Err(e),
    }
}

/// Reads the labels again; true when they changed.
pub(crate) fn reload() -> bool {
    let Ok(new) = read() else { return false };
    LABELS.with_borrow_mut(|v| *v != new && { *v = new; true })
}

/// The label of exactly this folder, not of the folders in it.
fn of(folder: &Path) -> Option<usize> {
    LABELS.with_borrow(|v| {
        if v.is_empty() { return None; }
        let folder = pins::normalize(folder)?;
        v.iter().find(|(_, p)| pins::same_path(p, &folder)).map(|l| l.0)
    })
}

/// The colour to paint for a folder.
pub(crate) fn color(folder: &Path) -> Option<u32> { of(folder).map(|i| COLORS[i].1) }

pub(crate) fn folders() -> Vec<PathBuf> { LABELS.with_borrow(|v| v.iter().map(|l| l.1.clone()).collect()) }

fn update(change: impl FnOnce(&mut Vec<Label>) -> bool) -> std::io::Result<()> {
    // two windows must not read the same old list and each overwrite the other's edit
    let _guard = pins::EditLock::acquire()?;
    let mut v = read()?;
    if !change(&mut v) { return Ok(()); }
    let (file, temp) = (file(), file().with_extension("tmp"));
    if let Some(d) = file.parent() { fs::create_dir_all(d)?; }
    fs::write(&temp, format(&v))?;
    fs::rename(&temp, &file) // readers see either the complete old list or the complete new one
}

fn set(folder: &Path, color: Option<usize>) -> std::io::Result<()> {
    let folder = pins::normalize(folder).ok_or(std::io::ErrorKind::InvalidInput)?;
    update(|v| { put_label(v, folder, color); true })
}

/// Moves the labelled folder `folder` to place `to` of the Favorites list without it (dragged in the left pane, #2715).
fn move_to(folder: &Path, to: usize) -> std::io::Result<()> {
    let folder = pins::normalize(folder).ok_or(std::io::ErrorKind::InvalidInput)?;
    update(|v| match v.iter().position(|(_, p)| pins::same_path(p, &folder)) {
        Some(from) => reorder(v, from, to),
        None => false, // another window removed its label meanwhile
    })
}

/// "Favorites" in the left pane is folded: a marker file, kept across restarts.
fn folded_marker() -> PathBuf { file().with_file_name("folder-labels-folded.txt") }
pub(crate) fn folded() -> bool { folded_marker().exists() }
pub(crate) fn flip_folded() {
    flip_marker(&folded_marker());
    ui::nav_refresh();
}

/// A round 16 px spot in a 32-bit bitmap (premultiplied), for the menu. The edge is smoothed.
fn spot(color: u32) -> Vec<u32> {
    let [r, g, b, _] = color.to_le_bytes().map(|c| c as f32);
    (0..256).map(|i| {
        let (x, y) = ((i % 16) as f32 - 7.5, (i / 16) as f32 - 7.5);
        let a = (6.5 - (x * x + y * y).sqrt()).clamp(0.0, 1.0);
        u32::from_le_bytes([b * a, g * a, r * a, 255.0 * a].map(|c| c.round() as u8))
    }).collect()
}

/// The pictures of a menu's rows; they must outlive the menu.
pub(crate) struct Spots(Vec<HBITMAP>);
impl Drop for Spots {
    fn drop(&mut self) { for &b in &self.0 { unsafe { DeleteObject(b); } } }
}

/// Fills menu `m` with the colours, the one `folder` has ticked, and "Remove label" when it has one.
unsafe fn fill_menu(m: HMENU, folder: &Path) -> Spots {
    if desk() { reload(); } // the desktop has no pane that keeps them up to date
    let now = of(folder);
    let mut spots = Spots(Vec::new());
    for (i, c) in COLORS.iter().enumerate() {
        let id = MENU_COLOR + i as u32;
        let bmp = unsafe { CreateBitmap(16, 16, 1, 32, spot(c.1).as_ptr().cast()) };
        unsafe { menu::item_icon(m, id as usize, color_name(i), bmp) };
        spots.0.push(bmp);
        if now == Some(i) { unsafe { CheckMenuItem(m, id, MF_BYCOMMAND | MF_CHECKED) }; }
    }
    if now.is_some() {
        unsafe {
            menu::sep(m);
            menu::item(m, (MENU_COLOR + COLORS.len() as u32) as usize, "\u{E711}", t!("Убрать метку", "Remove label", ar: "إزالة التسمية", ja: "ラベルを外す", pt: "Remover etiqueta", zh: "移除标签", es: "Quitar etiqueta", de: "Markierung entfernen", fr: "Retirer l’étiquette", tr: "Etiketi kaldır", tw: "移除標籤", ko: "라벨 제거", uk: "Прибрати мітку"), false);
        }
    }
    spots
}

/// The submenu of WinRust's own short menus. Keep the result until the menu is closed.
pub(crate) unsafe fn append(m: HMENU, folder: &Path) -> Spots {
    unsafe {
        let sub = CreatePopupMenu();
        let spots = fill_menu(sub, folder);
        menu::submenu(m, "\u{E8EC}", menu_label(), sub);
        spots
    }
}

/// The colours in a menu of their own: Windows' long menu has one entry for them.
pub(crate) fn ask(h: HWND, folder: &Path, at: Option<POINT>) {
    let id = unsafe {
        let m = CreatePopupMenu();
        let _spots = fill_menu(m, folder);
        menu::track_at(h, m, at) as u32
    };
    if is_color(id) { pick(h, folder, id); }
}

pub(crate) fn is_color(id: u32) -> bool { (MENU_COLOR..=MENU_COLOR + COLORS.len() as u32).contains(&id) }

fn saved(h: HWND, result: std::io::Result<()>) {
    if let Err(e) = result {
        return warn(h, &tf!("Не удалось сохранить метку: {}", "Couldn't save the label: {}", ar: "تعذر حفظ التسمية: {}", ja: "ラベルを保存できませんでした: {}", pt: "Não foi possível salvar a etiqueta: {}", zh: "无法保存标签：{}", es: "No se pudo guardar la etiqueta: {}", de: "Markierung konnte nicht gespeichert werden: {}", fr: "Impossible d’enregistrer l’étiquette : {}", tr: "Etiket kaydedilemedi: {}", tw: "無法儲存標籤：{}", ko: "라벨을 저장할 수 없습니다: {}", uk: "Не вдалося зберегти мітку: {}", e));
    }
    ui::nav_refresh_pins();
    let message = pins::changed_msg();
    if message != 0 { unsafe { PostMessageW(HWND_BROADCAST, message, h as usize, 0); } }
}

/// A colour, or "Remove label", was picked for `folder`: every window shows it.
pub(crate) fn pick(h: HWND, folder: &Path, id: u32) {
    let color = Some((id - MENU_COLOR) as usize).filter(|&i| i < COLORS.len());
    saved(h, set(folder, color));
}

/// A favorite folder dragged to place `to` of the Favorites list without it.
pub(crate) fn move_item(h: HWND, folder: &Path, to: usize) {
    saved(h, move_to(folder, to));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels_survive_the_file() {
        let v = parse("red\tC:\\Work\r\npink\tC:\\Nope\r\nno tab\r\nblue\t\\\\nas\\leo\\Pictures\r\ngreen\tc:/work/\r\n");
        assert_eq!(v, [(0, PathBuf::from(r"C:\Work")), (4, PathBuf::from(r"\\nas\leo\Pictures"))]); // the first label of a folder counts
        assert_eq!(parse(&format(&v)), v);
    }

    #[test]
    fn a_folder_has_one_label_and_keeps_its_place() {
        let mut v = parse("red\tC:\\a\nblue\tC:\\b\n");
        put_label(&mut v, r"c:\A".into(), Some(3));
        put_label(&mut v, r"C:\c".into(), Some(6));
        assert_eq!(v, [(3, PathBuf::from(r"C:\a")), (4, r"C:\b".into()), (6, r"C:\c".into())]);
        put_label(&mut v, r"C:\b".into(), None);
        put_label(&mut v, r"C:\gone".into(), None);
        assert_eq!(v.iter().map(|l| l.0).collect::<Vec<_>>(), [3, 6]);
    }

    #[test]
    fn a_spot_is_solid_inside_and_clear_outside() {
        let s = spot(0x0000_00FF); // red
        assert_eq!((s[0], s[7 * 16 + 7]), (0, 0xFFFF_0000));
    }

    #[test]
    fn favorites_reorder_preserves_colors_and_drops_into_the_chosen_gap() {
        let base = || parse("red\tC:\\a\norange\tC:\\b\ngreen\tC:\\c\nblue\tC:\\d\n");
        let dropped = |from: usize, gap: usize| {
            let mut v = base();
            let moved = reorder(&mut v, from, pins::drop_place(from, gap));
            let order: Vec<(usize, String)> = v.into_iter().map(|(c, p)| (c, p.file_name().unwrap().to_string_lossy().into_owned())).collect();
            (order, moved)
        };
        assert_eq!(dropped(0, 4), (vec![(1, "b".into()), (3, "c".into()), (4, "d".into()), (0, "a".into())], true));
        assert_eq!(dropped(3, 0), (vec![(4, "d".into()), (0, "a".into()), (1, "b".into()), (3, "c".into())], true));
        assert_eq!(dropped(1, 3), (vec![(0, "a".into()), (3, "c".into()), (1, "b".into()), (4, "d".into())], true));
        assert_eq!(dropped(2, 1), (vec![(0, "a".into()), (3, "c".into()), (1, "b".into()), (4, "d".into())], true));
        assert!(!dropped(1, 1).1);
        assert!(!dropped(1, 2).1);
        let mut v = base();
        assert!(!reorder(&mut v, 9, 0));
        assert!(reorder(&mut v, 0, 99) && v.last() == Some(&(0, PathBuf::from(r"C:\a"))));
    }
}
