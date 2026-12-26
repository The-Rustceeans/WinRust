// rs-du [X:] [--top N] [--depth D] [--logical] [--json]
// rs-du [X:] --clean --ask       numbered list by risk, asks what to clean, waits for Enter at the end (used by the topbar menu)
// rs-du [X:] --clean [--apply [--all|--safe]]   list (or delete: default = green+yellow, --all = everything, --safe = green only)
// rs-du [X:] --restore | --purge   bring quarantined files back | empty the quarantine now
// rs-du [X:] --purge-old   delete what has been quarantined for 30 days (run by WinRust's hourly task)
#[macro_use]
extern crate winrust_common;
mod clean;
use winrust_common::mft::*;
// Reads the NTFS MFT (see mft.rs), or walks folders on ReFS and other file systems, sums sizes up the parent chain, prints the biggest folders and files. Needs admin for the MFT (raw volume handle).
// shortcuts: on NTFS attribute lists are not followed; extension records found in the MFT are merged, but data outside the read MFT
// range can be missed (very fragmented files may be undercounted); folder index sizes are not counted.
// On the directory-walk path hard links are counted per directory entry, ReFS block clones can make allocated totals exceed physical
// usage, inaccessible folders are skipped with a warning on stderr, and reparse points are listed with zero size and not followed.
use std::{collections::{HashMap, HashSet}, env, fs, io::Write, path::{Path, PathBuf}};

/// Bytes under `p`, not following symlinks/junctions.
fn dir_size(p: &Path) -> u64 {
    let Ok(rd) = fs::read_dir(p) else { return 0 };
    rd.flatten()
        .map(|e| match e.file_type() {
            Ok(t) if t.is_symlink() => 0,
            Ok(t) if t.is_dir() => dir_size(&e.path()),
            Ok(_) => fs::symlink_metadata(e.path()).map_or(0, |m| m.len()),
            Err(_) => 0,
        })
        .sum()
}

fn json_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

/// Empties a folder. Entries touched within `min_age` stay: running programs and installers still need them.
fn wipe(p: &Path, min_age: std::time::Duration) {
    if let Ok(rd) = fs::read_dir(p) {
        for e in rd.flatten() {
            let q = e.path();
            if !min_age.is_zero() && !older(&q, min_age) {
                if e.file_type().is_ok_and(|t| t.is_dir()) { wipe(&q, min_age); } // it, or something in it, is new: it stays, even if empty now
                continue;
            }
            let _ = match e.file_type() {
                Ok(t) if t.is_dir() => fs::remove_dir_all(&q),
                Ok(t) if std::os::windows::fs::FileTypeExt::is_symlink_dir(&t) => fs::remove_dir(&q), // the link, not its target
                _ => fs::remove_file(&q),
            }; // locked/in-use: skipped
        }
    }
}

/// Neither written nor created within `age` (a folder: nothing inside it either).
fn older(p: &Path, age: std::time::Duration) -> bool { older_depth(p, age, 64) }

fn older_depth(p: &Path, age: std::time::Duration, depth: usize) -> bool {
    let Ok(m) = p.symlink_metadata() else { return false };
    let own = [m.modified(), m.created()].into_iter().all(|t| t.is_ok_and(|t| t.elapsed().is_ok_and(|e| e >= age)));
    if !own || m.file_type().is_symlink() || !m.is_dir() { return own; }
    if depth == 0 { return false; }
    let Ok(rd) = fs::read_dir(p) else { return false };
    for e in rd {
        let Ok(e) = e else { return false };
        if !older_depth(&e.path(), age, depth - 1) { return false; }
    }
    true
}

/// `path_of(recs, id, _).1`, capped at `cap`, without building the path: stops walking once `cap` parts are counted.
fn depth_of(recs: &HashMap<u32, Rec>, mut id: u32, cap: usize) -> usize {
    let mut d = 0;
    while d < cap.min(MAX_CHAIN) && id != ROOT {
        d += 1;
        let Some(r) = recs.get(&id) else { break };
        id = r.parent;
    }
    // path_of adds a "?" for a chain it had to cut off
    if d == MAX_CHAIN && id != ROOT && d < cap { d += 1; }
    d
}

fn scan_args<'a>(args: impl IntoIterator<Item = &'a str>) -> Option<(Option<char>, usize, usize)> {
    let mut args = args.into_iter();
    let (mut drive, mut top, mut depth) = (None, None, None);
    while let Some(arg) = args.next() {
        match arg {
            "--top" | "--depth" => {
                let value = args.next()?.parse().ok()?;
                (if arg == "--top" { &mut top } else { &mut depth }).get_or_insert(value);
            }
            "--logical" | "--json" | "--clean" | "--apply" | "--ask" | "--all" | "--safe" | "--restore" | "--purge" | "--purge-old" => {}
            _ => match arg.as_bytes() {
                [c, b':'] | [c, b':', b'\\' | b'/'] if c.is_ascii_alphabetic() && drive.is_none() => drive = Some(c.to_ascii_uppercase() as char),
                _ => return None,
            },
        }
    }
    Some((drive, top.unwrap_or(20), depth.unwrap_or(2)))
}

fn main() {
    winrust_common::utf8_console();
    let a: Vec<String> = winrust_common::launch::args().skip(1).collect();
    let flag = |f: &str| a.iter().any(|x| x == f);
    let Some((drive, top, depth)) = scan_args(a.iter().map(String::as_str)) else {
        eprintln!("rs-du [X:] [--top N] [--depth N] [--logical] [--json] [--clean [--apply | --ask] [--all | --safe] | --restore | --purge | --purge-old]");
        std::process::exit(2);
    };
    let (logical, json) = (flag("--logical"), flag("--json"));
    if flag("--restore") || flag("--purge") || flag("--purge-old") {
        // each drive has its own quarantine, and hints name no drive: without one, cover every drive with queued items
        let drives = drive.map_or_else(clean::quarantined, |d| vec![d]);
        for d in drives {
            if flag("--restore") { clean::restore(d); } else { clean::purge(d, flag("--purge")); }
        }
        return;
    }
    let drive = drive.unwrap_or('C');
    let t = std::time::Instant::now();
    let out = scan_detailed(drive).unwrap_or_else(|e| { eprintln!("{e}"); std::process::exit(1) });
    for issue in &out.issues { eprintln!("{}", issue.message()); }
    let recs = out.recs; // warnings go to stderr, keeping --json stdout valid
    let tot = totals(&recs, logical);
    if flag("--clean") { clean::clean(&recs, &tot, drive, flag("--apply"), flag("--ask"), flag("--all"), flag("--safe")); return; }
    let mut dirs: Vec<(u32, u64)> = vec![];
    let mut files: Vec<(u32, u64)> = vec![];
    for (&id, &s) in &tot {
        match recs.get(&id) { Some(r) if r.dir && id != ROOT => dirs.push((id, s)), Some(_) if id != ROOT => files.push((id, s)), _ => {} }
    }
    dirs.retain(|&(id, _)| depth_of(&recs, id, depth.saturating_add(1)) <= depth);
    dirs.sort_by_key(|&(_, s)| std::cmp::Reverse(s));
    files.sort_by_key(|&(_, s)| std::cmp::Reverse(s));
    let rows = |v: &[(u32, u64)]| -> Vec<(String, u64)> { v.iter().take(top).map(|&(id, s)| (path_of(&recs, id, drive).0, s)).collect() };
    let (d, f) = (rows(&dirs), rows(&files));
    if json {
        let j = |v: &[(String, u64)]| v.iter().map(|(p, s)| format!("{{\"path\":\"{}\",\"bytes\":{s}}}", json_escape(p))).collect::<Vec<_>>().join(",");
        println!("{{\"drive\":\"{drive}\",\"folders\":[{}],\"files\":[{}]}}", j(&d), j(&f));
    } else {
        println!("{}", tf!("{drive}: записей {0}, всего {1} ({2}), {3:.2} с", "{drive}: {0} records, {1} total ({2}), {3:.2}s", ar: "{drive}: {0} سجل، {1} إجمالًا ({2})، {3:.2}s", ja: "{drive}: {0} レコード、合計 {1} ({2})、{3:.2} 秒", pt: "{drive}: {0} registros, {1} no total ({2}), {3:.2}s", zh: "{drive}: {0} 条记录，共 {1}（{2}），{3:.2} 秒", es: "{drive}: {0} registros, {1} en total ({2}), {3:.2}s", de: "{drive}: {0} Einträge, {1} gesamt ({2}), {3:.2} s", fr: "{drive} : {0} enregistrements, {1} au total ({2}), {3 :.2}s", tr: "{drive}: {0} kayıt, toplam {1} ({2}), {3:.2} sn", tw: "{drive}: {0} 筆記錄，總計 {1}（{2}），{3:.2} 秒", uk: "{drive}: записів {0}, усього {1} ({2}), {3:.2} с", pl: "{drive}: rekordów: {0}, łącznie: {1} ({2}), {3:.2} s", recs.len(), human(tot.get(&ROOT).copied().unwrap_or(0)), if logical { t!("логический", "logical", ar: "منطقي", ja: "論理", pt: "lógico", zh: "逻辑大小", es: "lógico", de: "logisch", fr: "logique", tr: "mantıksal", tw: "邏輯大小", uk: "логічний", pl: "logiczny") } else { t!("на диске", "on disk", ar: "على القرص", ja: "ディスク上", pt: "no disco", zh: "占用空间", es: "en disco", de: "auf dem Datenträger", fr: "sur le disque", tr: "diskte", tw: "磁碟佔用", uk: "на диску", pl: "na dysku") }, t.elapsed().as_secs_f32()));
        println!("{}", tf!("\nПапки (глубина <= {depth}):", "\nFolders (depth <= {depth}):", ar: "\nالمجلدات (العمق <= {depth}):", ja: "\nフォルダー (深さ <= {depth}):", pt: "\nPastas (profundidade <= {depth}):", zh: "\n文件夹（深度 <= {depth}）：", es: "\nCarpetas (profundidad <= {depth}):", de: "\nOrdner (Tiefe <= {depth}):", fr: "\nDossiers (profondeur <= {depth}) :", tr: "\nKlasörler (derinlik <= {depth}):", tw: "\n資料夾（深度 <= {depth}）：", uk: "\nТеки (глибина <= {depth}):", pl: "\nFoldery (głębokość <= {depth}):"));
        for (p, s) in &d { println!("{:>10}  {p}", human(*s)); }
        println!("{}", t!("\nФайлы:", "\nFiles:", ar: "\nالملفات:", ja: "\nファイル:", pt: "\nArquivos:", zh: "\n文件：", es: "\nArchivos:", de: "\nDateien:", fr: "\nFichiers :", tr: "\nDosyalar:", tw: "\n檔案：", uk: "\nФайли:", pl: "\nPliki:"));
        for (p, s) in &f { println!("{:>10}  {p}", human(*s)); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn explicit_volume_never_falls_back_to_c() {
        assert_eq!(scan_args(["--json"]), Some((None, 20, 2)));
        for target in ["d:", r"D:\", "d:/"] {
            assert_eq!(scan_args(["--top", "7", target, "--depth", "0", "--json"]), Some((Some('D'), 7, 0)));
        }
        assert_eq!(scan_args(["--top", "10", "--restore"]), Some((None, 10, 2)));
        assert_eq!(scan_args(["--purge-old"]), Some((None, 20, 2)));
        assert_eq!(scan_args(["d:", "--purge-old"]), Some((Some('D'), 20, 2)));
        for target in [r"D:\folder", "1:", "D", r"\\server\share", ""] {
            assert_eq!(scan_args([target]), None);
        }
        assert_eq!(scan_args(["C:", "D:"]), None);
        assert_eq!(scan_args(["--depth", r"D:\"]), None);
    }

    #[test]
    fn empty_quarantine_list_is_ignored() {
        let d = env::temp_dir().join(format!("rs-du-test-qlist-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        let missing = d.join("missing.tsv");
        let empty = d.join("empty.tsv");
        let filled = d.join("filled.tsv");
        fs::write(&empty, "").unwrap();
        fs::write(&filled, "1\tC:\\a\tC:\\.rs-du-quarantine\\1\\a\n").unwrap();
        assert!(!clean::non_empty_list(&missing));
        assert!(!clean::non_empty_list(&empty));
        assert!(clean::non_empty_list(&filled));
        fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn depth_filter_matches_path_depth() {
        let rec = |parent, name: &str| Rec { parent, name: name.into(), dir: true, alloc: 0, logical: 0 };
        // 10 -> 11 -> 12 under root, 20 has a missing parent, 30 <-> 31 is a cycle, 40 is a 200-deep chain
        let mut recs: HashMap<u32, Rec> = [(ROOT, rec(ROOT, ".")), (10, rec(ROOT, "a")), (11, rec(10, "b")), (12, rec(11, "c")),
            (20, rec(99, "x")), (30, rec(31, "p")), (31, rec(30, "q"))].into_iter().collect();
        recs.extend((0..200).map(|i| (40 + i, rec(if i == 199 { ROOT } else { 41 + i }, "n"))));
        for id in [ROOT, 10, 11, 12, 20, 30, 31, 40, 140, 239] {
            let full = path_of(&recs, id, 'C').1;
            for limit in [0, 1, 2, 3, 127, 128, 500, usize::MAX] {
                assert_eq!(depth_of(&recs, id, limit.saturating_add(1)) <= limit, full <= limit, "id {id} limit {limit}");
            }
            assert_eq!(depth_of(&recs, id, usize::MAX), full, "id {id}");
        }
    }

    fn record() -> Vec<u8> {
        let mut b = vec![0u8; 1024];
        b[..4].copy_from_slice(b"FILE");
        b[4] = 0x30; b[6] = 3; // usa at 0x30, 3 entries
        b[0x30] = 1; // seq
        b[510] = 1; b[1022] = 1;
        b[0x14] = 0x38; b[0x16] = 1; // first attr, in use
        let mut o = 0x38;
        // $FILE_NAME resident: parent=5, name "ab", Win32
        b[o..o + 4].copy_from_slice(&0x30u32.to_le_bytes());
        b[o + 4] = 0x70; b[o + 0x10..o + 0x14].copy_from_slice(&(0x42u32 + 2 * 2).to_le_bytes()); b[o + 0x14] = 0x18;
        let c = o + 0x18;
        b[c] = 5; b[c + 0x40] = 2; b[c + 0x41] = 1;
        b[c + 0x42..c + 0x46].copy_from_slice(&[b'a', 0, b'b', 0]);
        o += 0x70;
        // $DATA non-resident: alloc 8192, real 5000
        b[o..o + 4].copy_from_slice(&0x80u32.to_le_bytes());
        b[o + 4] = 0x48; b[o + 8] = 1;
        b[o + 0x28..o + 0x30].copy_from_slice(&8192u64.to_le_bytes());
        b[o + 0x30..o + 0x38].copy_from_slice(&5000u64.to_le_bytes());
        o += 0x48;
        b[o..o + 4].copy_from_slice(&0xFFFF_FFFFu32.to_le_bytes());
        b[0x18] = (o + 8) as u8; b[0x19] = ((o + 8) >> 8) as u8;
        b
    }

    #[test]
    fn json_escape_keeps_output_valid() {
        assert_eq!(json_escape("a\\b\"c"), "a\\\\b\\\"c");
        assert_eq!(json_escape("a\nb\tc\u{1}"), "a\\nb\\tc\\u0001");
    }

    #[test]
    fn parses_name_parent_sizes() {
        let (_, r) = parse(&mut record()).unwrap();
        assert_eq!((r.name.as_str(), r.parent, r.dir, r.alloc, r.logical), ("ab", 5, false, 8192, 5000));
    }

    #[test]
    fn torn_or_unused_records_are_rejected() {
        let mut b = record();
        b[510] = 9;
        assert!(parse(&mut b).is_none());
        let mut b = record();
        b[0x16] = 0;
        assert!(parse(&mut b).is_none());
    }

    #[test]
    fn wipe_empties_dir_but_keeps_it() {
        let d = env::temp_dir().join("rs-du-test-wipe");
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(d.join("a/b")).unwrap();
        fs::write(d.join("a/b/f"), [0u8; 100]).unwrap();
        fs::write(d.join("g"), [0u8; 50]).unwrap();
        assert_eq!(dir_size(&d), 150);
        wipe(&d, std::time::Duration::from_secs(3600));
        assert_eq!(dir_size(&d), 150, "new files stay");
        wipe(&d, std::time::Duration::ZERO);
        assert!(d.is_dir() && dir_size(&d) == 0 && fs::read_dir(&d).unwrap().count() == 0);
        fs::remove_dir(&d).unwrap();
    }

    #[test]
    fn wipe_by_age_keeps_new_folders_and_takes_old_ones() {
        use std::os::windows::fs::{FileTimesExt, OpenOptionsExt};
        let d = env::temp_dir().join(format!("rs-du-test-age-{}", std::process::id()));
        for p in ["new/old", "old/deeper"] { fs::create_dir_all(d.join(p)).unwrap(); }
        let t = std::time::SystemTime::now() - std::time::Duration::from_secs(7200);
        for p in ["new/old", "old/deeper", "old"] {
            // FILE_FLAG_BACKUP_SEMANTICS opens a folder
            let f = fs::OpenOptions::new().write(true).custom_flags(0x0200_0000).open(d.join(p)).unwrap();
            f.set_times(fs::FileTimes::new().set_created(t).set_modified(t)).unwrap();
        }
        wipe(&d, std::time::Duration::from_secs(3600));
        let there = ["new", "new/old", "old"].map(|p| d.join(p).exists());
        fs::remove_dir_all(&d).unwrap();
        assert_eq!(there, [true, false, false], "a folder made just now stays, old ones go");
    }

    #[test]
    fn older_fails_closed_on_missing_and_unreadable_dirs() {
        use std::os::windows::fs::{FileTimesExt, OpenOptionsExt};
        struct Guard(PathBuf, PathBuf);
        impl Drop for Guard {
            fn drop(&mut self) {
                let _ = std::process::Command::new(winrust_common::launch::system_program("icacls"))
                    .arg(&self.1).args(["/remove:d", "*S-1-1-0", "/Q"]).output();
                let _ = fs::remove_dir_all(&self.0);
            }
        }
        let d = env::temp_dir().join(format!("rs-du-test-older-unreadable-{}", std::process::id()));
        let locked = d.join("locked");
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(locked.join("inner")).unwrap();
        let _guard = Guard(d.clone(), locked.clone());
        let old = std::time::SystemTime::now() - std::time::Duration::from_secs(7200);
        for p in [locked.join("inner"), locked.clone()] {
            let f = fs::OpenOptions::new().write(true).custom_flags(0x0200_0000).open(p).unwrap();
            f.set_times(fs::FileTimes::new().set_created(old).set_modified(old)).unwrap();
        }
        assert!(!older(&d.join("missing"), std::time::Duration::ZERO));
        assert!(older(&locked, std::time::Duration::from_secs(3600)));
        assert!(std::process::Command::new(winrust_common::launch::system_program("icacls"))
            .arg(&locked).args(["/deny", "*S-1-1-0:(RD)", "/Q"]).output().unwrap().status.success());
        assert!(locked.symlink_metadata().is_ok() && fs::read_dir(&locked).is_err());
        assert!(!older(&locked, std::time::Duration::from_secs(3600)));
        wipe(&d, std::time::Duration::from_secs(3600));
        assert!(locked.exists(), "unreadable folder must not be wiped");
    }

    #[test]
    fn decodes_data_runs_with_negative_offsets() {
        let mut b = vec![0u8; 256];
        b[0x14] = 0x38;
        b[0x38..0x3C].copy_from_slice(&0x80u32.to_le_bytes());
        b[0x3C] = 0x48; b[0x40] = 1; b[0x58] = 0x40; // $DATA, non-resident, runlist at +0x40
        b[0x78..0x7F].copy_from_slice(&[0x21, 0x18, 0x34, 0x12, 0x11, 0x08, 0xFE]);
        assert_eq!(data_runs(&b).unwrap(), vec![(0x1234, 24), (0x1232, 8)]);
    }
}
