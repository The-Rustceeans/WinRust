//! The picture under the list, as in Windows' Disk Management: a bar per disk, a box per partition and free stretch.
//! It draws and selects, nothing else: a click selects the row in the list, and the commands work on that row.
use super::{ROWS, Volume, device_offline, list_h, open, size_text};
use crate::{draw, gui::*, theme};
use std::cell::{Cell, RefCell};
use std::ptr::null;
use windows_sys::Win32::{
    Graphics::Gdi::*,
    System::{Ioctl::*, LibraryLoader::GetModuleHandleW},
};
use winrust_common::{style::pal, t, tf};

const HEAD: i32 = 130; // width of the box with the disk's own data
const BAR: i32 = 76; // height of a disk
const GAP: i32 = 6;
const NARROW: i32 = 84; // a small partition stays wide enough to read and click
/// Shorter stretches are the partition table and alignment, not room for a volume.
const SHORT: u64 = 2 << 20;

pub(super) struct Part {
    row: usize, // of the list
    start: u64,
    size: u64,
    name: String,
    fs: String,
    status: String,
}

pub(super) struct Disk {
    row: usize,
    lines: [String; 3],
    parts: Vec<Part>,
    pieces: Vec<(Option<usize>, u64)>, // a partition (None = free) and its size
}

thread_local! {
    static MAP: Cell<isize> = const { Cell::new(0) };
    static DISKS: RefCell<Vec<Disk>> = const { RefCell::new(Vec::new()) };
    static TOP: Cell<i32> = const { Cell::new(0) }; // scrolled by
}

pub(super) fn map_h() -> HWND {
    MAP.get() as HWND
}

/// What a GPT partition is for, by the first field of its type.
fn gpt_kind(kind: u32) -> &'static str {
    match kind {
        0xC12A_7328 => t!("Системный раздел EFI", "EFI system partition", ar: "قسم نظام EFI", ja: "EFI システム パーティション", pt: "Partição de sistema EFI", zh: "EFI 系统分区", es: "Partición del sistema EFI", de: "EFI-Systempartition", fr: "Partition système EFI", tr: "EFI sistem bölümü", tw: "EFI 系統磁碟分割", ko: "EFI 시스템 파티션", uk: "Системний розділ EFI", it: "Partizione di sistema EFI"),
        0xE3C9_E316 => t!("Зарезервировано Windows", "Reserved by Windows", ar: "محجوز بواسطة Windows", ja: "Windows の予約領域", pt: "Reservado pelo Windows", zh: "Windows 保留", es: "Reservado por Windows", de: "Von Windows reserviert", fr: "Réservé par Windows", tr: "Windows tarafından ayrılmış", tw: "Windows 保留", ko: "Windows 예약", uk: "Зарезервовано Windows", it: "Riservata da Windows"),
        0xDE94_BBA4 => recovery(),
        0xEBD0_A0A2 => t!("Основной раздел данных", "Basic data partition", ar: "قسم البيانات الأساسي", ja: "ベーシック データ パーティション", pt: "Partição de dados básica", zh: "基本数据分区", es: "Partición de datos básica", de: "Basisdatenpartition", fr: "Partition de données de base", tr: "Temel veri bölümü", tw: "基本資料磁碟分割", ko: "기본 데이터 파티션", uk: "Основний розділ даних", it: "Partizione dati di base"),
        _ => t!("Другой раздел", "Other partition", ar: "قسم آخر", ja: "その他のパーティション", pt: "Outra partição", zh: "其他分区", es: "Otra partición", de: "Andere Partition", fr: "Autre partition", tr: "Diğer bölüm", tw: "其他磁碟分割", ko: "기타 파티션", uk: "Інший розділ", it: "Altra partizione"),
    }
}

fn mbr_kind(kind: u8, active: bool) -> &'static str {
    match (kind as u32, active) {
        (PARTITION_MSFT_RECOVERY, _) => recovery(),
        (_, true) => t!("Активный раздел", "Active partition", ar: "القسم النشط", ja: "アクティブ パーティション", pt: "Partição ativa", zh: "活动分区", es: "Partición activa", de: "Aktive Partition", fr: "Partition active", tr: "Etkin bölüm", tw: "使用中的磁碟分割", ko: "활성 파티션", uk: "Активний розділ", it: "Partizione attiva"),
        _ => t!("Раздел", "Partition", ar: "القسم", ja: "パーティション", pt: "Partição", zh: "分区", es: "Partición", de: "Partition", fr: "Partition", tr: "Bölüm", tw: "磁碟分割", ko: "파티션", uk: "Розділ", it: "Partizione"),
    }
}

fn recovery() -> &'static str {
    t!("Раздел восстановления", "Recovery partition", ar: "قسم الاسترداد", ja: "回復パーティション", pt: "Partição de recuperação", zh: "恢复分区", es: "Partición de recuperación", de: "Wiederherstellungspartition", fr: "Partition de récupération", tr: "Kurtarma bölümü", tw: "修復磁碟分割", ko: "복구 파티션", uk: "Розділ відновлення", it: "Partizione di ripristino")
}

/// "Data (D:)", "(C:)", "Data", or "Partition 3" for one with neither.
fn title(label: &str, mount: &str, number: u32) -> String {
    match (label, mount.trim_end_matches('\\')) {
        ("", "") => format!("{} {number}", mbr_kind(0, false)),
        (label, "") => label.into(),
        ("", m) => format!("({m})"),
        (label, m) => format!("{label} ({m})"),
    }
}

pub(super) fn part(p: &PARTITION_INFORMATION_EX, v: Option<&Volume>, row: usize) -> Part {
    let kind = unsafe {
        if p.PartitionStyle == PARTITION_STYLE_GPT { gpt_kind(p.Anonymous.Gpt.PartitionType.data1) } else { mbr_kind(p.Anonymous.Mbr.PartitionType, p.Anonymous.Mbr.BootIndicator) }
    };
    let (label, mount, fs) = v.map_or(("", "", ""), |v| (&v.label, &v.mount, &v.fs));
    let windows = std::env::var("SystemDrive").is_ok_and(|s| mount.trim_end_matches('\\').eq_ignore_ascii_case(&s));
    let status = if windows { format!("{}, {kind}", t!("Загрузка", "Boot", ar: "التمهيد", ja: "ブート", pt: "Inicialização", zh: "启动", es: "Arranque", de: "Start", fr: "Démarrage", tr: "Önyükleme", tw: "開機", ko: "부팅", uk: "Завантаження", it: "Avvio")) } else { kind.into() };
    Part { row, start: p.StartingOffset as u64, size: p.PartitionLength as u64, name: title(label, mount, p.PartitionNumber), fs: fs.into(), status }
}

/// `style`: PARTITION_STYLE_* of the whole disk, None = its layout is not known and nothing is drawn as free; `h`: the open disk.
pub(super) fn disk(h: HANDLE, n: u32, size: u64, style: Option<i32>, row: usize, parts: Vec<Part>) -> Disk {
    let table = match style {
        Some(PARTITION_STYLE_GPT) => "GPT",
        Some(PARTITION_STYLE_MBR) => "MBR",
        _ => "",
    };
    let state = if size == 0 {
        t!("Нет носителя", "No media", ar: "لا توجد وسائط", ja: "メディアなし", pt: "Sem mídia", zh: "无媒体", es: "Sin medios", de: "Kein Medium", fr: "Aucun média", tr: "Ortam yok", tw: "沒有媒體", ko: "미디어 없음", uk: "Немає носія", it: "Nessun supporto")
    } else if device_offline(h) {
        t!("Вне сети", "Offline", ar: "دون اتصال", ja: "オフライン", pt: "Offline", zh: "脱机", es: "Sin conexión", de: "Offline", fr: "Hors connexion", tr: "Çevrimdışı", tw: "離線", ko: "오프라인", uk: "Поза мережею", it: "Offline")
    } else {
        t!("В сети", "Online", ar: "متصل", ja: "オンライン", pt: "Online", zh: "联机", es: "En línea", de: "Online", fr: "En ligne", tr: "Çevrimiçi", tw: "線上", ko: "온라인", uk: "У мережі", it: "Online")
    };
    let name = tf!("Диск {n}", "Disk {n}", ar: "القرص {n}", ja: "ディスク {n}", pt: "Disco {n}", zh: "磁盘 {n}", es: "Disco {n}", de: "Datenträger {n}", fr: "Disque {n}", tr: "Disk {n}", tw: "磁碟 {n}", ko: "디스크 {n}", uk: "Диск {n}", it: "Disco {n}");
    let pieces = pieces(&parts.iter().map(|p| (p.start, p.size)).collect::<Vec<_>>(), if style.is_some() { size } else { 0 });
    Disk { row, lines: [name, format!("{} {table}", size_text(size)), state.into()], parts, pieces }
}

/// The partitions (start, size) in disk order with the free stretches between and after them.
fn pieces(parts: &[(u64, u64)], disk: u64) -> Vec<(Option<usize>, u64)> {
    let mut order: Vec<usize> = (0..parts.len()).collect();
    order.sort_by_key(|&i| parts[i].0);
    let (mut out, mut at) = (vec![], 0);
    for i in order {
        let (start, size) = parts[i];
        if start.saturating_sub(at) >= SHORT {
            out.push((None, start - at));
        }
        out.push((Some(i), size));
        at = at.max(start + size);
    }
    if disk.saturating_sub(at) >= SHORT {
        out.push((None, disk - at));
    }
    out
}

/// Shares `total` pixels by size; each gets at least `min`, or an equal share when that is too much.
fn widths(sizes: &[u64], total: i32, min: i32) -> Vec<i32> {
    let n = sizes.len().max(1) as i32;
    let min = min.min(total / n).max(0);
    let (spare, sum) = ((total - n * min).max(0) as f64, sizes.iter().sum::<u64>().max(1) as f64);
    let (mut done, mut left) = (0, 0);
    let mut share = |(i, size): (usize, &u64)| {
        done += size;
        let right = (i as i32 + 1) * min + (spare * (done as f64 / sum)).round() as i32;
        let width = right - left;
        left = right;
        width
    };
    sizes.iter().enumerate().map(&mut share).collect()
}

/// Every box of a map `cx` wide: where, the disk, and the piece (None = the box with the disk's own data).
fn boxes(disks: &[Disk], cx: i32) -> Vec<(RECT, usize, Option<usize>)> {
    let mut all = vec![];
    for (d, disk) in disks.iter().enumerate() {
        let top = px(GAP) + d as i32 * px(BAR + GAP) - TOP.get();
        let bottom = top + px(BAR);
        let mut x = px(GAP) + px(HEAD);
        all.push((RECT { left: px(GAP), top, right: x, bottom }, d, None));
        let sizes: Vec<u64> = disk.pieces.iter().map(|p| p.1).collect();
        for (i, w) in widths(&sizes, cx - x - px(GAP), px(NARROW)).into_iter().enumerate() {
            all.push((RECT { left: x + px(2), top, right: x + w, bottom }, d, Some(i)));
            x += w;
        }
    }
    all
}

/// The list row a box stands for; free space is the disk's row, where "New volume on disk" works.
fn row_of(d: &Disk, piece: Option<usize>) -> usize {
    piece.and_then(|i| d.pieces[i].0).map_or(d.row, |i| d.parts[i].row)
}

fn paint(h: HWND) {
    let chosen = selected(list_h());
    let p = pal();
    let (bold, plain) = (draw::Font::new(theme::ui_face(), 9, 600), draw::Font::new(theme::ui_face(), 9, 400));
    draw::paint(h, |dc, all| {
        draw::fill(dc, &all, p.bg);
        DISKS.with_borrow(|disks| {
            for (r, d, piece) in boxes(disks, all.right) {
                if r.bottom <= 0 || r.top >= all.bottom {
                    continue;
                }
                let disk = &disks[d];
                let on = chosen == Some(row_of(disk, piece));
                let edge = if on { px(2) } else { 1 };
                draw::fill(dc, &r, if on { p.accent } else { p.line });
                let mut r = RECT { left: r.left + edge, top: r.top + edge, right: r.right - edge, bottom: r.bottom - edge };
                draw::fill(dc, &r, if on { p.hover } else { draw::card() });
                let free;
                let lines = match piece.map(|i| disk.pieces[i]) {
                    None => &disk.lines,
                    Some((part, size)) => {
                        draw::fill(dc, &RECT { bottom: r.top + px(6), ..r }, if part.is_some() { p.accent } else { p.dim });
                        r.top += px(6);
                        free = match part {
                            Some(i) => { let v = &disk.parts[i]; [v.name.clone(), format!("{} {}", size_text(size), v.fs), v.status.clone()] }
                            None => [t!("Не распределено", "Unallocated", ar: "غير مخصص", ja: "未割り当て", pt: "Não alocado", zh: "未分配", es: "Sin asignar", de: "Nicht zugeordnet", fr: "Non alloué", tr: "Ayrılmamış", tw: "未配置", ko: "할당되지 않음", uk: "Не розподілено", it: "Non allocato").into(), size_text(size), String::new()],
                        };
                        &free
                    }
                };
                for (i, line) in lines.iter().enumerate() {
                    let top = r.top + px(3) + i as i32 * px(19);
                    let at = RECT { left: r.left + px(6), top, right: r.right - px(4), bottom: top + px(19) };
                    draw::text(dc, line, at, if i == 2 { p.dim } else { p.text }, if i == 0 { &bold } else { &plain }, DT_LEFT | DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS);
                }
            }
        });
    });
}

/// Scrolls to `top`, or as near as the content allows, and sizes the scroll bar.
fn scroll(h: HWND, top: i32) {
    let (_, cy) = client(h);
    let full = px(GAP) + DISKS.with_borrow(Vec::len) as i32 * px(BAR + GAP);
    TOP.set(top.clamp(0, (full - cy).max(0)));
    let mut s: SCROLLINFO = unsafe { std::mem::zeroed() };
    s.cbSize = size_of::<SCROLLINFO>() as u32;
    s.fMask = SIF_RANGE | SIF_PAGE | SIF_POS;
    (s.nMax, s.nPage, s.nPos) = (full - 1, cy.max(0) as u32, TOP.get());
    unsafe {
        SetScrollInfo(h, SB_VERT, &s, 1);
        InvalidateRect(h, null(), 0);
    }
}

pub(super) fn set(disks: Vec<Disk>) {
    DISKS.set(disks);
    scroll(map_h(), TOP.get());
}

/// The list's selection changed: mark the same box, and bring its disk in when none of it is on screen.
pub(super) fn follow() {
    let h = map_h();
    if h.is_null() {
        return;
    }
    let row = selected(list_h());
    let line = DISKS.with_borrow(|v| v.iter().position(|d| Some(d.row) == row || d.parts.iter().any(|p| Some(p.row) == row)));
    let (_, cy) = client(h);
    let top = line.map_or(TOP.get(), |i| i as i32 * px(BAR + GAP));
    let hidden = top + px(BAR + GAP) <= TOP.get() || top + px(GAP) >= TOP.get() + cy;
    scroll(h, if hidden { top } else { TOP.get() });
}

/// Selects the row of the box under the pointer; a double click opens its volume, as in the list. false = no box there.
fn click(h: HWND, at: (i32, i32), twice: bool) -> bool {
    let (cx, _) = client(h);
    let Some(row) = DISKS.with_borrow(|v| boxes(v, cx).into_iter().find(|b| draw::inside(&b.0, at)).map(|b| row_of(&v[b.1], b.2))) else { return false };
    let mut it: LVITEMW = unsafe { std::mem::zeroed() };
    (it.state, it.stateMask) = (LVIS_SELECTED | LVIS_FOCUSED, LVIS_SELECTED | LVIS_FOCUSED);
    send(list_h(), LVM_SETITEMSTATE, row, &it as *const _ as isize);
    send(list_h(), LVM_ENSUREVISIBLE, row, 0);
    unsafe { SetFocus(list_h()) }; // the arrow keys go on from there
    if twice && ROWS.with_borrow(|r| r.get(row).is_some_and(Option::is_some)) {
        open(unsafe { GetParent(h) });
    }
    true
}

unsafe extern "system" fn proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let line = px(BAR + GAP);
    match msg {
        WM_PAINT => paint(h),
        WM_ERASEBKGND => return 1,
        WM_SIZE => scroll(h, TOP.get()),
        WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => _ = click(h, draw::point(lp), msg == WM_LBUTTONDBLCLK),
        WM_CONTEXTMENU => {
            let (x, y) = draw::point(lp);
            let mut pt = POINT { x, y };
            unsafe { ScreenToClient(h, &mut pt) };
            if click(h, (pt.x, pt.y), false) {
                return unsafe { DefWindowProcW(h, msg, wp, lp) }; // on to the window, which has the menu
            }
        }
        WM_MOUSEWHEEL => scroll(h, TOP.get() - (wp >> 16) as i16 as i32 * line / WHEEL_DELTA as i32),
        WM_VSCROLL => {
            let mut s: SCROLLINFO = unsafe { std::mem::zeroed() };
            (s.cbSize, s.fMask) = (size_of::<SCROLLINFO>() as u32, SIF_TRACKPOS);
            unsafe { GetScrollInfo(h, SB_VERT, &mut s) };
            match (wp & 0xffff) as i32 {
                SB_LINEUP => scroll(h, TOP.get() - line / 4),
                SB_LINEDOWN => scroll(h, TOP.get() + line / 4),
                SB_PAGEUP => scroll(h, TOP.get() - client(h).1),
                SB_PAGEDOWN => scroll(h, TOP.get() + client(h).1),
                SB_THUMBTRACK => scroll(h, s.nTrackPos),
                _ => {}
            }
        }
        _ => return unsafe { DefWindowProcW(h, msg, wp, lp) },
    }
    0
}

pub(super) fn create(parent: HWND) {
    let class = w("wintools-diskmap");
    unsafe {
        let wc = WNDCLASSW { style: CS_DBLCLKS | CS_HREDRAW, lpfnWndProc: Some(proc), hInstance: GetModuleHandleW(null()), lpszClassName: class.as_ptr(), hCursor: LoadCursorW(std::ptr::null_mut(), IDC_ARROW), ..std::mem::zeroed() };
        RegisterClassW(&wc);
    }
    MAP.set(ctl(parent, "wintools-diskmap", "", WS_VSCROLL, 0, 2) as isize);
}

#[cfg(test)]
mod tests {
    use super::{gpt_kind, mbr_kind, pieces, title, widths};

    const M: u64 = 1 << 20;

    #[test]
    fn free_stretches_stand_between_the_partitions() {
        // out of order, 1 MB of alignment in front, a hole of 50 MB, and room at the end
        assert_eq!(pieces(&[(151 * M, 100 * M), (M, 100 * M)], 500 * M), [(Some(1), 100 * M), (None, 50 * M), (Some(0), 100 * M), (None, 249 * M)]);
        assert_eq!(pieces(&[(M, 498 * M)], 500 * M), [(Some(0), 498 * M)]);
        assert_eq!(pieces(&[], 500 * M), [(None, 500 * M)]);
        assert_eq!(pieces(&[], 0), []);
        // a partition past the reported end of the disk
        assert_eq!(pieces(&[(M, 600 * M)], 500 * M), [(Some(0), 600 * M)]);
    }

    #[test]
    fn boxes_fill_the_bar_and_stay_readable() {
        assert_eq!(widths(&[100, 300], 1000, 100), [300, 700]);
        let w = widths(&[16 * M, 930 << 30, M], 900, 84);
        assert_eq!(w.iter().sum::<i32>(), 900);
        assert!(w.iter().all(|&w| w >= 84), "{w:?}");
        // too many to give each the least width
        assert_eq!(widths(&[1, 1, 1, 1], 200, 84), [50, 50, 50, 50]);
        assert_eq!(widths(&[], 200, 84), []);
        assert!(widths(&[5, 5], -10, 84).iter().all(|&w| w >= 0));
    }

    #[test]
    fn names_and_kinds() {
        assert_eq!(title("Data", "D:\\", 2), "Data (D:)");
        assert_eq!(title("", "C:\\", 2), "(C:)");
        assert_eq!(title("EFI", "", 1), "EFI");
        assert_eq!(title("", "", 3), "Раздел 3");
        assert_eq!(gpt_kind(0xC12A_7328), "Системный раздел EFI");
        assert_eq!(gpt_kind(0x0FC6_3DAF), "Другой раздел"); // Linux
        assert_eq!(mbr_kind(0x27, true), mbr_kind(0x27, false));
        assert_eq!(mbr_kind(7, true), "Активный раздел");
    }
}
