// Desktop icon snapshot validation, atomic persistence, and versioned store.
use crate::{desk, zipx};
use std::{
    collections::{HashMap, HashSet},
    env, fs,
    io::{self, Write},
    path::{Path, PathBuf},
    sync::atomic::{AtomicUsize, Ordering::Relaxed},
    time::{SystemTime, UNIX_EPOCH},
};
use windows_sys::Win32::{Foundation::SYSTEMTIME, System::SystemInformation::GetLocalTime};
use winrust_common::t;

pub(super) const LIMIT: usize = 20;
const MAX: u64 = 8 * 1024 * 1024;
type Points = HashMap<String, (i32, i32)>;

pub(super) fn bad() -> io::Error { io::Error::new(io::ErrorKind::InvalidData, t!("Неверное расположение значков", "Invalid icon layout", ar: "تخطيط رموز غير صالح", ja: "アイコンの配置データが無効です", pt: "Dados de disposição dos ícones inválidos", zh: "图标布局数据无效", cs: "Neplatná data rozložení ikon", es: "Datos de distribución de iconos no válidos", de: "Ungültige Daten für die Symbolanordnung", fr: "Données de disposition des icônes invalides", tr: "Simge düzeni verileri geçersiz", tw: "圖示版面配置資料無效", ko: "아이콘 배치 데이터가 잘못되었습니다", uk: "Некоректне розташування значків", it: "Disposizione delle icone non valida")) }

// Unlike the legacy reader, reject partial lines and ambiguous or stacked positions.
pub(super) fn validate(text: &str) -> io::Result<((i32, i32), Points)> {
    if text.len() as u64 > MAX || !text.ends_with('\n') || text.contains('\0') { return Err(bad()); }
    let mut lines = text.lines();
    let number = |s: &str| s.parse::<i32>().map_err(|_| bad());
    // Native desktop-icons.txt has no header. Accept an optional spacing header from
    // other builds without interpreting it as an icon or changing the native writer.
    let mut grid = (0, 0);
    if text.starts_with("#cell\t") {
        let mut head = lines.next().ok_or_else(bad)?.split('\t').skip(1);
        grid = (number(head.next().ok_or_else(bad)?)?, number(head.next().ok_or_else(bad)?)?);
        if head.next().is_some() || ![grid.0, grid.1].iter().all(|n| (16..=8192).contains(n)) { return Err(bad()); }
    }
    let mut points = Points::new();
    let mut taken = HashSet::new();
    for row in lines {
        let mut fields = row.splitn(3, '\t');
        let p = (number(fields.next().ok_or_else(bad)?)?, number(fields.next().ok_or_else(bad)?)?);
        let name = fields.next().ok_or_else(bad)?;
        if name.is_empty() || name.contains('\r') ||
            p.0.unsigned_abs() > 1_000_000 || p.1.unsigned_abs() > 1_000_000 ||
            !taken.insert(p) || points.insert(name.to_owned(), p).is_some() { return Err(bad()); }
    }
    if points.is_empty() { return Err(bad()); }
    Ok((grid, points))
}

/// The layout key follows a completed rename; every other saved cell (including disconnected screens) stays intact.
fn renamed_position_text(text: &str, old: &str, new: &str) -> io::Result<Option<String>> {
    let (_, points) = validate(text)?;
    if !points.contains_key(old) || old == new { return Ok(None); }
    Ok(Some(text.lines().filter_map(|line| {
        let mut fields = line.splitn(3, '\t');
        match (fields.next(), fields.next(), fields.next()) {
            (Some(x), Some(y), Some(name)) if x != "#cell" && name == old => Some(format!("{x}\t{y}\t{new}\n")),
            // the rename went through, so this cell belongs to a file that is gone
            (Some(x), Some(_), Some(name)) if x != "#cell" && name == new => None,
            _ => Some(format!("{line}\n")),
        }
    }).collect()))
}

/// The same for several at once, so that two icons can swap names. The cell of an icon that is gone gives up its name.
fn renamed_positions_text(text: &str, names: &[(String, String)]) -> io::Result<String> {
    validate(text)?;
    let new_names: HashMap<&str, &str> = names.iter().map(|(old, new)| (old.as_str(), new.as_str())).collect();
    let taken: HashSet<&str> = new_names.values().copied().collect();
    Ok(text.lines().filter_map(|line| {
        let mut fields = line.splitn(3, '\t');
        match (fields.next(), fields.next(), fields.next()) {
            (Some(x), Some(y), Some(name)) if x != "#cell" => match new_names.get(name) {
                Some(new) => Some(format!("{x}\t{y}\t{new}\n")),
                None => (!taken.contains(name)).then(|| format!("{line}\n")),
            },
            _ => Some(format!("{line}\n")),
        }
    }).collect())
}

/// Append newly created icon positions while leaving every existing saved cell intact (including off-screen ones).
/// `stale`: a new item's name whose saved cell belongs to a deleted file.
fn add_positions_text(text: &str, entries: &[(String, (i32, i32))], stale: Option<&str>) -> io::Result<Option<String>> {
    let (_, mut points) = validate(text)?;
    let mut out = text.to_owned();
    if let Some(name) = stale.filter(|name| points.remove(*name).is_some()) {
        out = text.lines().filter(|l| l.starts_with("#cell\t") || l.splitn(3, '\t').nth(2) != Some(name)).map(|l| format!("{l}\n")).collect();
    }
    let mut taken: HashSet<(i32, i32)> = points.values().copied().collect();
    let mut added = false;
    for (name, p) in entries {
        if name.is_empty() || name.contains(['\r', '\n', '\0']) || p.0.unsigned_abs() > 1_000_000 || p.1.unsigned_abs() > 1_000_000 { continue; }
        if !points.contains_key(name) && taken.insert(*p) {
            out.push_str(&format!("{}\t{}\t{name}\n", p.0, p.1));
            points.insert(name.clone(), *p);
            added = true;
        }
    }
    Ok(added.then_some(out))
}

pub(super) fn unique() -> String {
    static SERIAL: AtomicUsize = AtomicUsize::new(0);
    format!("{}-{}-{}", SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_nanos(),
        std::process::id(), SERIAL.fetch_add(1, Relaxed))
}

pub(super) fn atomic(path: &Path, data: &[u8]) -> io::Result<()> {
    let dir = path.parent().ok_or_else(bad)?;
    fs::create_dir_all(dir)?;
    let tmp = dir.join(format!(".icons-{}.tmp", unique()));
    let mut f = fs::OpenOptions::new().write(true).create_new(true).open(&tmp)?;
    let written = f.write_all(data).and_then(|_| f.sync_all());
    drop(f);
    let result = written.and_then(|_| fs::rename(&tmp, path));
    if result.is_err() { let _ = fs::remove_file(tmp); }
    result
}

pub(super) fn read(path: &Path) -> io::Result<Option<Vec<u8>>> {
    match fs::metadata(path) {
        Ok(m) if m.is_file() && m.len() <= MAX + 128 => fs::read(path).map(Some),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
        _ => Err(bad()),
    }
}

fn stamp() -> String {
    let mut t = SYSTEMTIME::default();
    unsafe { GetLocalTime(&mut t) };
    format!("{:04}-{:02}-{:02} {:02}:{:02}:{:02}", t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond)
}

#[derive(Clone)]
pub(super) struct CopyPoint { pub(super) seq: u64, pub(super) date: String, pub(super) data: String, pub(super) count: usize }

impl CopyPoint {
    pub(super) fn new(seq: u64, data: &str) -> io::Result<Self> {
        let count = validate(data)?.1.len();
        Ok(Self { seq, date: stamp(), data: data.to_owned(), count })
    }

    pub(super) fn write(&self, path: &Path) -> io::Result<()> {
        let body = format!("{}\t{}\n{}", self.seq, self.date, self.data);
        atomic(path, format!("{:08x}\n{body}", zipx::crc32(0, body.as_bytes())).as_bytes())
    }

    pub(super) fn decode(bytes: &[u8]) -> io::Result<Self> {
        let (crc, body) = std::str::from_utf8(bytes).map_err(|_| bad())?.split_once('\n').ok_or_else(bad)?;
        if crc != format!("{:08x}", zipx::crc32(0, body.as_bytes())) { return Err(bad()); }
        let (header, data) = body.split_once('\n').ok_or_else(bad)?;
        let (seq, date) = header.split_once('\t').ok_or_else(bad)?;
        if date.len() != 19 || !date.bytes().all(|b| b.is_ascii_digit() || b"- :".contains(&b)) { return Err(bad()); }
        Ok(Self { seq: seq.parse().map_err(|_| bad())?, date: date.to_owned(), data: data.to_owned(), count: validate(data)?.1.len() })
    }
}

pub struct Store { pub(super) live: PathBuf, pub(super) root: PathBuf }
impl Store {
    pub fn local() -> io::Result<Self> {
        let local = env::var_os("LOCALAPPDATA").map(PathBuf::from).filter(|p| p.is_absolute()).ok_or_else(bad)?;
        let live = desk::pos_file();
        if !live.is_absolute() { return Err(bad()); }
        Ok(Self { live, root: local.join(r"WinRust\IconLayouts") })
    }

    pub(super) fn current(&self) -> io::Result<Option<String>> {
        let Some(bytes) = read(&self.live)? else { return Ok(None) };
        if let Some(s) = std::str::from_utf8(&bytes).ok().filter(|s| validate(s).is_ok()) { return Ok(Some(s.to_owned())); }
        // Never promote damaged bytes to history. Preserve them before replacing a bad file.
        let path = self.root.join(format!("unreadable-{}.bin", unique()));
        atomic(&path, &bytes)?;
        Ok(None)
    }

    pub(super) fn slot(&self, i: usize) -> PathBuf { self.root.join(format!("auto-{i:02}.layout")) }
    pub(super) fn undo(&self) -> PathBuf { self.root.join("undo.layout") }
    /// Last good desktop layout next to the live file: an update or a crash must not lose the user's arrangement.
    pub(super) fn backup(&self) -> PathBuf { self.live.with_file_name("desktop-icons.backup.txt") }
    /// Puts it back when the live file is missing or damaged; "arrange" removes both, so it stays undone.
    pub(super) fn restore_backup(&self) -> io::Result<bool> {
        if self.current()?.is_some() { return Ok(false); }
        let Some(raw) = read(&self.backup())? else { return Ok(false); };
        let Some(text) = std::str::from_utf8(&raw).ok().filter(|t| validate(t).is_ok()) else { return Ok(false); };
        atomic(&self.live, text.as_bytes())?;
        Ok(true)
    }

    pub(super) fn history(&self) -> io::Result<Vec<CopyPoint>> {
        let mut v = Vec::new();
        for i in 0..LIMIT {
            let path = self.slot(i);
            match read(&path) {
                Ok(Some(raw)) => if let Ok(p) = CopyPoint::decode(&raw) { v.push(p); },
                Ok(None) => {}
                Err(e) if e.kind() == io::ErrorKind::InvalidData => continue,
                Err(e) => return Err(e),
            }
        }
        v.sort_by_key(|p| std::cmp::Reverse(p.seq));
        Ok(v)
    }

    pub(super) fn remember(&self, text: &str) -> io::Result<()> {
        let snapshot = validate(text)?;
        let history = self.history()?;
        let mut seq = 0;
        if let Some(last) = history.first() {
            if validate(&last.data)? == snapshot { return Ok(()); }
            seq = last.seq.checked_add(1).ok_or_else(bad)?;
        }
        CopyPoint::new(seq, text)?.write(&self.slot((seq % LIMIT as u64) as usize))
    }

    pub(super) fn manual(&self, text: &str) -> io::Result<()> {
        CopyPoint::new(0, text)?.write(&self.root.join(format!("save-{}.layout", unique())))
    }

    pub(super) fn saved(&self) -> io::Result<Vec<CopyPoint>> {
        let mut v = Vec::new();
        if !self.root.try_exists()? { return Ok(v); }
        for item in fs::read_dir(&self.root)? {
            let item = item?;
            let name = item.file_name();
            let name = name.to_string_lossy();
            if name.starts_with("save-") && name.ends_with(".layout") {
                if let Ok(Some(raw)) = read(&item.path()) {
                    if let Ok(p) = CopyPoint::decode(&raw) { v.push(p); }
                }
            }
        }
        v.sort_by(|a, b| b.date.cmp(&a.date));
        Ok(v)
    }

    pub(super) fn persist(&self, text: &str) -> io::Result<()> {
        validate(text)?;
        let old = self.current()?;
        if let Some(old) = &old {
            if old == text { return self.remember(text); }
            self.remember(old)?;
        }
        atomic(&self.live, text.as_bytes())?;
        atomic(&self.backup(), text.as_bytes())?;
        self.remember(text)
    }

    pub(super) fn rename_position(&self, old: &str, new: &str) -> io::Result<()> {
        let Some(text) = self.current()? else { return Ok(()) };
        if let Some(renamed) = renamed_position_text(&text, old, new)? { self.persist(&renamed)?; }
        Ok(())
    }

    pub(super) fn rename_positions(&self, names: &[(String, String)]) -> io::Result<()> {
        let Some(text) = self.current()? else { return Ok(()) };
        self.persist(&renamed_positions_text(&text, names)?)
    }

    pub(super) fn add_positions(&self, entries: &[(String, (i32, i32))], stale: Option<&str>) -> io::Result<()> {
        let Some(text) = self.current()? else { return Ok(()) };
        if let Some(updated) = add_positions_text(&text, entries, stale)? { self.persist(&updated)?; }
        Ok(())
    }

    pub(super) fn arrange(&self) -> io::Result<()> {
        if let Some(data) = self.current()? { self.remember(&data)?; }
        match fs::remove_file(&self.live) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            r => r?,
        }
        match fs::remove_file(self.backup()) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
            r => r,
        }
    }

    pub(super) fn restore(&self, chosen: &CopyPoint, visible: &str, names: &[String]) -> io::Result<()> {
        let (_, points) = validate(&chosen.data)?;
        if !names.iter().any(|name| points.contains_key(name)) {
            return Err(io::Error::other(t!("Нет совпадающих значков.", "No matching icons on this desktop.", ar: "لا توجد رموز مطابقة على سطح المكتب هذا.", tw: "此桌面上沒有相符的圖示。", zh: "当前桌面没有匹配的图标。", es: "No hay iconos coincidentes en este escritorio.", uk: "Немає відповідних значків.", fr: "Aucune icône correspondante sur ce Bureau.", de: "Keine passenden Symbole auf diesem Desktop.", tr: "Bu masaüstünde eşleşen simge yok.", it: "Nessuna icona corrispondente su questo desktop.")));
        }
        let previous = self.current()?.unwrap_or_else(|| visible.to_owned());
        let rollback = CopyPoint::new(0, &previous)?;
        self.remember(&previous)?;

        // A locked live file must not consume the previous Undo restore point.
        let undo = self.undo();
        let old_undo = read(&undo)?;
        rollback.write(&undo)?;
        let data = if chosen.data.starts_with("#cell\t") {
            chosen.data.split_once('\n').ok_or_else(bad)?.1
        } else { &chosen.data };
        if let Err(e) = atomic(&self.live, data.as_bytes()) {
            if let Some(raw) = old_undo { atomic(&undo, &raw)?; } else { fs::remove_file(undo)?; }
            return Err(e);
        }
        atomic(&self.backup(), data.as_bytes())?;
        Ok(())
    }
}

