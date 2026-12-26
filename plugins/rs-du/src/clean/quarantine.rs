use super::{QUAR_DAYS, linked, now, size_of, subdirs};
use crate::*;

fn qroot(drive: char) -> PathBuf { PathBuf::from(format!(r"{}:\.rs-du-quarantine", drive.to_ascii_uppercase())) }

/// The list of quarantined items lives next to rs-du.exe (Program Files, admin-only), not in the quarantine folder: under a
/// drive root any user can create and edit files, and a forged row would make this elevated process delete or move any path.
fn mpath(drive: char) -> PathBuf {
    env::current_exe().expect("exe path").with_file_name(format!("quarantine-{}.tsv", drive.to_ascii_uppercase()))
}

/// The drives with a non-empty list of quarantined items.
pub fn quarantined() -> Vec<char> {
    ('A'..='Z').filter(|&d| non_empty_list(&mpath(d))).collect()
}

pub(crate) fn non_empty_list(p: &Path) -> bool {
    fs::metadata(p).is_ok_and(|m| m.len() > 0)
}

/// Closes the quarantine folder to everyone but administrators and SYSTEM (inherited from a drive root, users could edit it).
/// The owner goes too: whoever created the folder first could otherwise grant themselves access again.
fn lock(root: &Path) {
    static DONE: std::sync::Mutex<Vec<PathBuf>> = std::sync::Mutex::new(vec![]); // one folder on every drive
    let mut done = DONE.lock().unwrap();
    if !done.iter().any(|d| d == root) {
        done.push(root.into());
        let icacls = winrust_common::launch::system_program("icacls");
        let run = |args: &[&str]| { let _ = std::process::Command::new(&icacls).arg(root).args(args).output(); };
        run(&["/setowner", "*S-1-5-32-544", "/Q"]);
        run(&["/inheritance:r", "/grant:r", "*S-1-5-32-544:(OI)(CI)F", "*S-1-5-18:(OI)(CI)F", "/Q"]);
    }
}

pub(super) fn quarantine(p: &Path, stamp: u64, n: usize) -> bool {
    let drive = p.to_string_lossy().chars().next().unwrap_or('C');
    let root = qroot(drive);
    let dir = root.join(stamp.to_string());
    let to = dir.join(format!("{n}_{}", p.file_name().unwrap_or_default().to_string_lossy()));
    if linked(&root) { return false; } // before icacls, which would change the target's access list
    if fs::create_dir_all(&root).is_err() { return false; }
    lock(&root);
    let made = fs::create_dir_all(&dir).is_ok() && !linked(&dir);
    // the row goes down before the move: a moved file with no row could never be restored. A row whose move failed is
    // dropped by the next purge or restore, its quarantined path does not exist.
    made && fs::OpenOptions::new().append(true).create(true).open(mpath(drive)).and_then(|mut f| writeln!(f, "{stamp}\t{}\t{}", p.display(), to.display()).and_then(|_| f.sync_all())).is_ok()
        && fs::rename(p, &to).is_ok()
}

type Row = (u64, PathBuf, PathBuf); // (when, original path, quarantined path)

/// Rows whose quarantined path is not inside this drive's quarantine folder are dropped: purge deletes that path.
pub(super) fn parse(text: &str, drive: char) -> Vec<Row> {
    let root = qroot(drive);
    text.lines().filter_map(|l| {
        let mut s = l.splitn(3, '\t');
        Some((s.next()?.parse().ok()?, s.next()?.into(), s.next()?.into()))
    }).filter(|r: &Row| r.2.starts_with(&root) && !r.2.components().any(|c| c == std::path::Component::ParentDir)).collect()
}

/// None when a list exists but cannot be read: treating that as empty would let `save` erase it.
fn manifest(drive: char) -> Option<(PathBuf, Vec<Row>)> {
    let m = mpath(drive);
    match read_list(&m) {
        Ok(text) => {
            let rows = parse(&text, drive);
            // an unplugged or locked volume looks like "nothing left": saving then would forget what it holds (#2652)
            if !rows.is_empty() {
                if let Err(e) = fs::metadata(qroot(drive)) { eprintln!("{}: {e}", qroot(drive).display()); return None; }
            }
            Some((m, rows))
        }
        Err(e) => { eprintln!("{}: {e}", m.display()); None }
    }
}

pub(super) fn read_list(m: &Path) -> std::io::Result<String> {
    match fs::read_to_string(m) { Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(String::new()), r => r }
}

pub(super) fn save(m: &Path, rows: &[Row]) {
    let tmp = m.with_extension("tmp"); // a cut-off write must not lose the list
    let _ = fs::write(&tmp, rows.iter().map(|(t, a, b)| format!("{t}\t{}\t{}\n", a.display(), b.display())).collect::<String>()).and_then(|_| fs::rename(&tmp, m));
}

pub(super) fn remove(p: &Path) { let _ = if p.is_dir() { fs::remove_dir_all(p) } else { fs::remove_file(p) }; }

/// Deletes quarantined items older than 30 days (all of them with `all`). This is when the space really comes back.
pub fn purge(drive: char, all: bool) {
    let Some((m, rows)) = manifest(drive) else { return };
    let (mut keep, mut freed) = (vec![], 0);
    for r in rows {
        if all || now().saturating_sub(r.0) > QUAR_DAYS * 86400 {
            if r.2.parent().is_some_and(linked) { keep.push(r); continue; }
            let before = size_of(&r.2);
            remove(&r.2);
            freed += before.saturating_sub(size_of(&r.2));
            if !r.2.exists() { continue; }
        }
        keep.push(r);
    }
    save(&m, &keep);
    for d in subdirs(&qroot(drive), |_| true) { let _ = fs::remove_dir(d); } // only empty ones go
    if freed > 0 { println!("{}", tf!("карантин очищен: освобождено {}", "quarantine emptied: {} freed", ar: "أُفرغ الحجر: حُرّرت {}", ja: "隔離を空にしました: {} を解放", pt: "quarentena esvaziada: {} liberados", zh: "隔离区已清空：释放了 {}", es: "cuarentena vaciada: {} liberados", de: "Quarantäne geleert: {} freigegeben", fr: "quarantaine vidée : {} libérés", tr: "karantina boşaltıldı: {} alan açıldı", tw: "隔離區已清空：已釋放 {}", uk: "карантин очищено: звільнено {}", it: "quarantena svuotata: {} liberati", human(freed))); }
}

/// Puts quarantined items back where they were.
pub fn restore(drive: char) {
    let Some((m, rows)) = manifest(drive) else { return };
    let mut keep = vec![];
    for r in rows {
        if !r.2.exists() { continue; }
        if r.1.exists() { println!("{}", tf!("не восстановлено (место занято): {}", "not restored (the place is taken): {}", ar: "لم يُستعَد (الموضع مشغول): {}", ja: "復元できません (場所が使われています): {}", pt: "não restaurado (o local está ocupado): {}", zh: "未恢复（原位置已被占用）：{}", es: "no restaurado (el lugar está ocupado): {}", de: "nicht wiederhergestellt (der Ort ist belegt): {}", fr: "non restauré (l’emplacement est occupé) : {}", tr: "geri yüklenmedi (konum dolu): {}", tw: "未還原（原位置已有檔案）：{}", uk: "не відновлено (місце зайняте): {}", it: "non ripristinato (la posizione è occupata): {}", r.1.display())); keep.push(r); continue; }
        let moved = !r.2.parent().is_some_and(linked) && r.1.parent().is_some_and(|d| !linked(d) && fs::create_dir_all(d).is_ok()) && fs::rename(&r.2, &r.1).is_ok();
        println!("{} {}", if moved { t!("восстановлено", "restored", ar: "تمت الاستعادة", ja: "復元しました", pt: "restaurado", zh: "已恢复", es: "restaurado", de: "wiederhergestellt", fr: "restauré", tr: "geri yüklendi", tw: "已還原", uk: "відновлено", it: "ripristinato") } else { t!("ОШИБКА", "FAILED", ar: "فشل", ja: "失敗", pt: "FALHOU", zh: "失败", es: "FALLÓ", de: "FEHLER", fr: "ÉCHEC", tr: "BAŞARISIZ", tw: "失敗", uk: "ПОМИЛКА", it: "ERRORE") }, r.1.display());
        if !moved { keep.push(r); }
    }
    save(&m, &keep);
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_unavailable_drive_keeps_its_list() {
        let Some(drive) = ('A'..='Z').find(|d| fs::metadata(format!(r"{d}:\")).is_err()) else { return };
        let row = format!("1\tC:\\gone.txt\t{}\n", qroot(drive).join(r"1\0_gone.txt").display());
        fs::write(mpath(drive), &row).unwrap();
        restore(drive);
        purge(drive, true);
        assert_eq!(fs::read_to_string(mpath(drive)).unwrap(), row);
        fs::remove_file(mpath(drive)).unwrap();
    }
}
