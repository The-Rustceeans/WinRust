// debloat                      show what would change (nothing is modified)
// debloat --apply              apply (admin); the old value of every change is written to the undo file BEFORE the change
// debloat --undo               put every value and service back exactly as it was
// debloat <cmd> <group>...     the same for optional groups, each with its own undo file (rtaskmgr's Speed page uses them):
//   updaters   third-party updater services and tasks off, one weekly `winget upgrade --all` task instead (browsers keep theirs)
//   defender   Defender exclusions for build caches and game libraries (opt-in: those folders are no longer scanned)
//   ntfs       NTFS stops updating last-access times and creating 8.3 short names (after a reboot)
//   dns        ad and tracker domains blocked in the hosts file
//   background Store apps kept out of the background, no peer-to-peer update sharing, startup apps without Explorer's delay,
//              Defender's scheduled scans at low CPU priority
//   vbs        virtualization-based security and memory integrity off (opt-in: faster games, weaker protection; after a reboot)
// debloat --status <group>...  prints on/off; exit code 0 = all applied (their undo files exist)
//
// Only reversible things. Not touched on purpose: Windows Update, Print Spooler, Xbox/Game services, SysMain, installed apps,
// browser updaters (a browser must patch itself quickly), Microsoft domains in hosts (Defender flags that as hijacking).
// Side effect worth knowing: Edge shows "managed by your organization" while its two policies below are set.
mod apply;
mod catalog;
mod probe;
mod undo;

use apply::{apply, plan};
use catalog::Group;
use probe::undo_path;
use undo::undo;
use winrust_common::{t, tf};

fn main() {
    winrust_common::launch::trust_env();
    winrust_common::utf8_console();
    let args: Vec<String> = winrust_common::launch::args().skip(1).collect();
    let names: Vec<&String> = args.iter().filter(|a| !a.starts_with("--")).collect();
    let mut groups = vec![];
    for g in &names {
        let Some(group) = Group::parse(g) else {
            eprintln!("{}", tf!("неизвестная группа '{g}' (updaters, defender, ntfs, dns, background, vbs)", "unknown group '{g}' (updaters, defender, ntfs, dns, background, vbs)", ar: "مجموعة غير معروفة '{g}' (updaters, defender, ntfs, dns, background, vbs)", ja: "不明なグループ '{g}' (updaters、defender、ntfs、dns、background、vbs)", pt: "grupo desconhecido '{g}' (updaters, defender, ntfs, dns, background, vbs)", zh: "未知的组 '{g}'（updaters、defender、ntfs、dns、background、vbs）", es: "grupo desconocido '{g}' (updaters, defender, ntfs, dns, background, vbs)", de: "unbekannte Gruppe '{g}' (updaters, defender, ntfs, dns, background, vbs)", fr: "groupe inconnu '{g}' (updaters, defender, ntfs, dns, background, vbs)", tr: "'{g}' grubu bilinmiyor (updaters, defender, ntfs, dns, background, vbs)", tw: "未知的群組 '{g}'（updaters、defender、ntfs、dns、background、vbs）", uk: "невідома група '{g}' (updaters, defender, ntfs, dns, background, vbs)", it: "gruppo sconosciuto '{g}' (updaters, defender, ntfs, dns, background, vbs)"));
            std::process::exit(2); // before anything is changed
        };
        groups.push(group);
    }
    if groups.is_empty() {
        groups.push(Group::Base);
    }
    let has = |f: &str| args.iter().any(|a| a == f);
    let mut failed = false;
    for (i, &group) in groups.iter().enumerate() {
        let r = if has("--status") {
            let on = undo_path(group).is_file();
            let state = if on { t!("включено", "on", ar: "تشغيل", ja: "オン", pt: "ligado", zh: "开", es: "activado", de: "an", fr: "activé", tr: "açık", tw: "開啟", uk: "увімкнено", it: "attivo") } else { t!("выключено", "off", ar: "إيقاف", ja: "オフ", pt: "desligado", zh: "关", es: "desactivado", de: "aus", fr: "désactivé", tr: "kapalı", tw: "關閉", uk: "вимкнено", it: "disattivato") };
            println!("{}{state}", if groups.len() > 1 { format!("{}: ", names[i]) } else { String::new() });
            failed |= !on;
            Ok(())
        } else if has("--apply") {
            apply(group)
        } else if has("--undo") {
            undo(group)
        } else {
            plan(group);
            Ok(())
        };
        if let Err(e) = r {
            eprintln!("{e}");
            failed = true;
        }
    }
    std::process::exit(failed as i32);
}

#[cfg(test)]
mod tests {
    use crate::{apply::*, catalog::*, probe::*, undo::*};
    use std::{env, fs, io, path::Path};
    use winrust_common::tweaks::{bg_regs, ntfs_regs, vbs_regs};

    #[test]
    fn undo_treats_only_a_missing_journal_as_success() {
        let path = Path::new("undo.txt");
        let absent = Err(io::ErrorKind::NotFound.into());
        assert!(undo_journal(path, absent, |_| panic!("unexpected restore")).is_ok());
        for kind in [io::ErrorKind::PermissionDenied, io::ErrorKind::InvalidData] {
            let error = Err(kind.into());
            assert!(undo_journal(path, error, |_| panic!("unexpected restore")).is_err());
        }
    }

    #[test]
    fn undo_leaves_journal_intact_until_a_retry_succeeds() {
        let dir = env::temp_dir().join(format!(
            "winrust-debloat-undo-{}-{}",
            std::process::id(),
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos(),
        ));
        fs::create_dir(&dir).unwrap();
        let path = dir.join("undo.txt");
        for invalid in [
            "svc|DiagTrack|auto\nunknown|record\nhosts|block\n",
            "svc|DiagTrack|auto\nreg|HKLM\\Example|Value|invalid\n",
            "svc|DiagTrack|auto\nreg|HKLM\\Example|Value|1",
        ] {
            fs::write(&path, invalid).unwrap();
            assert!(undo_journal(&path, fs::read_to_string(&path), |_| panic!("unexpected restore")).is_err());
            assert_eq!(fs::read_to_string(&path).unwrap(), invalid);
        }

        let journal = "svc|DiagTrack|auto\r\nsvc|DiagTrack|demand\r\n";
        fs::write(&path, journal).unwrap();
        assert!(undo_journal(&path, fs::read_to_string(&path), |_| false).is_err());
        assert_eq!(fs::read_to_string(&path).unwrap(), journal);

        let mut modes = Vec::new();
        undo_journal(&path, fs::read_to_string(&path), |entry| {
            let UndoEntry::Service { mode, .. } = entry else { panic!("unexpected entry") };
            modes.push(mode.to_owned());
            true
        }).unwrap();
        assert_eq!(modes, ["demand", "auto"]);
        assert!(!path.exists());
        fs::remove_dir(dir).unwrap();
    }

    #[test]
    fn defender_undo_can_retry_after_only_one_exclusion_was_removed() {
        let mut present = [true, true];
        let mut restore = |index: usize, interrupted: bool| {
            let (kind, value) = [("Path", r"C:\Build"), ("Process", "build.exe")][index];
            restore_defender_exclusion(kind, value, |script| {
                if script.starts_with("Remove-MpPreference") {
                    let removed = present[index] && !interrupted;
                    if removed {
                        present[index] = false;
                    }
                    (removed, String::new())
                } else {
                    assert!(script.starts_with("$p=Get-MpPreference -ErrorAction Stop;"));
                    assert!(script.contains("HideExclusionsFromLocalAdmins") && script.contains("$visibility.Value -eq 0"));
                    assert!(script.contains(&format!(".Exclusion{kind} -notcontains {}", psq(value))));
                    (true, if present[index] { "" } else { "absent\r\n" }.into())
                }
            })
        };

        assert!(restore(0, false));
        assert!(!restore(1, true));
        assert!(restore(0, false));
        assert!(restore(1, false));
        assert_eq!(present, [false, false]);
    }

    #[test]
    fn powershell_stops_at_a_missing_cmdlet() {
        assert!(!ps("$p=Get-NoSuchCmdletWinrust -ErrorAction Stop; $p.ExclusionPath").0);
        assert!(ps("$p=1; $p").0);
    }

    #[test]
    fn defender_undo_does_not_accept_absence_from_a_failed_query() {
        assert!(!restore_defender_exclusion("Path", r"C:\Build", |script| {
            let output = if script.starts_with("Remove-MpPreference") { "" } else { "absent\r\n" };
            (false, output.into())
        }));
    }

    #[test]
    fn undo_task_only_accepts_explicitly_confirmed_absence() {
        let task = r"\Vendor\Update";
        assert!(task_is_missing(task, |script| {
            assert!(script.contains(r"GetFolder('\Vendor').GetTask('Update')"));
            (true, "absent\r\n".into())
        }));
        assert!(!task_is_missing(task, |_| (true, String::new())));
        assert!(!task_is_missing(task, |_| (false, "absent".into())));
    }

    #[test]
    fn reads_values_and_start_modes_natively() {
        let nt = r"HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion";
        assert!(matches!(reg_val(nt, "CurrentMajorVersionNumber"), Val::Dword(d) if d >= 10));
        assert_eq!(reg_val(nt, "ProductName"), Val::Other, "REG_SZ is not ours to overwrite");
        assert_eq!(reg_val(nt, "no-such-value-winrust"), Val::Missing);
        // the native start mode agrees with what sc.exe (the old way) reports, for every service debloat touches.
        // sc.exe translates the field name (START_TYPE is TIPO_INICIO on a Spanish Windows) but not the value
        // ("2   AUTO_START"), so the line is found by its value: a number, then the mode.
        for (svc, _) in services().into_iter().chain(upd_services()) {
            let (ok, out) = run("sc.exe", &["qc", svc]);
            let line = out
                .lines()
                .find(|l| {
                    ok && l.split_once(':').is_some_and(|(_, v)| {
                        v.trim_start().starts_with(|c: char| c.is_ascii_digit()) && (v.contains("_START") || v.contains("DISABLED"))
                    })
                })
                .unwrap_or("");
            let sc = if line.contains("DISABLED") { Some("disabled") } else if line.contains("DEMAND_START") { Some("demand") } else if line.contains("AUTO_START") { Some(if line.contains("DELAYED") { "delayed-auto" } else { "auto" }) } else { None };
            assert_eq!(start_mode(svc), sc, "{svc}");
        }
    }

    #[test]
    fn every_registry_item_is_hkcu_or_hklm_and_unique() {
        let mut seen = std::collections::HashSet::new();
        for (k, v, _, _) in regs().into_iter().chain(ntfs_regs()).chain(bg_regs()).chain(vbs_regs()) {
            assert!(k.starts_with("HKLM\\") || k.starts_with("HKCU\\"), "{k}");
            assert!(seen.insert((k, v)), "duplicate {k} {v}");
        }
    }

    #[test]
    fn task_names_from_schtasks_csv() {
        let csv = "\r\n\"\\Adobe Acrobat Update Task\",\"21.11.2026 10:00:00\",\"Готово\"\r\n\"\\Mozilla\\Firefox Background Update 308046B0AF4A39CB\",\"N/A\",\"Ready\"\r\n\"\\Mozilla\\Firefox Background Update 308046B0AF4A39CB\",\"N/A\",\"Ready\"\r\nINFO: x\r\n";
        assert_eq!(parse_task_names(csv), vec![r"\Adobe Acrobat Update Task", r"\Mozilla\Firefox Background Update 308046B0AF4A39CB"]);
    }

    #[test]
    fn steam_library_paths() {
        let vdf = "\"libraryfolders\"\n{\n\t\"0\"\n\t{\n\t\t\"path\"\t\t\"C:\\\\Program Files (x86)\\\\Steam\"\n\t}\n\t\"1\"\n\t{\n\t\t\"path\"\t\t\"D:\\\\SteamLibrary\"\n\t}\n}";
        assert_eq!(parse_vdf_paths(vdf), vec![r"C:\Program Files (x86)\Steam", r"D:\SteamLibrary"]);
    }

    #[test]
    fn undo_refuses_what_debloat_never_changes() {
        for ours in ["svc|DiagTrack|auto", r"reg|HKCU\Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager|SubscribedContent-338388Value|-", r"task|\Microsoft\Windows\Application Experience\Microsoft Compatibility Appraiser Exp", r"reg|HKLM\SOFTWARE\Policies\Microsoft\Windows\DataCollection|AllowTelemetry|-", r"task|\Adobe Acrobat Update Task", r"newtask|\WinRust\Update apps"] {
            assert!(known(&parse_undo_line(ours).unwrap()), "{ours}");
        }
        for planted in ["svc|WinDefend|disabled", r"reg|HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\System|EnableLUA|0", r"reg|HKCU\Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager|SubscribedContent-1Value|-", r"task|\Microsoft\x", r"newtask|\Microsoft\x"] {
            assert!(!known(&parse_undo_line(planted).unwrap()), "{planted}");
        }
    }

    #[test]
    fn undo_accepts_a_service_that_is_gone() {
        let gone = upd_services().into_iter().map(|s| s.0).find(|s| !winrust_common::svc::exists(s));
        if let Some(name) = gone {
            assert!(restore_entry(UndoEntry::Service { name, mode: "demand" }), "{name}");
        }
    }

    #[test]
    fn suggestions_use_the_name_windows_reads() {
        for (_, value, _, _) in regs().iter().filter(|r| r.0.ends_with("ContentDeliveryManager")) {
            assert!(value.ends_with("Enabled"), "{value}");
        }
    }

    #[test]
    fn hosts_keeps_bytes_that_are_not_utf8() {
        let path = env::temp_dir().join(format!("winrust-hosts-{}", std::process::id()));
        fs::write(&path, b"# \xcf\xf0\r\n").unwrap();
        write_hosts(&path, &read_hosts(&path).unwrap()).unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"# \xcf\xf0\r\n");
        fs::remove_file(path).unwrap();
    }

    #[test]
    fn hosts_block_round_trips() {
        let orig = "# Copyright\r\n127.0.0.1 localhost\r\n";
        let with = format!("{}\r\n\r\n{}", orig.trim_end(), hosts_block());
        assert_eq!(strip_block(&with), "# Copyright\r\n127.0.0.1 localhost\r\n");
        let with_tail = format!("{with}10.0.0.1 nas\r\n");
        assert_eq!(strip_block(&with_tail), "# Copyright\r\n127.0.0.1 localhost\r\n10.0.0.1 nas\r\n");
        assert_eq!(strip_block(&hosts_block()), "");
        assert_eq!(strip_block(orig), orig);
    }

    #[test]
    fn block_list_is_clean() {
        let mut seen = std::collections::HashSet::new();
        for d in BLOCK {
            assert!(seen.insert(*d), "duplicate {d}");
            assert!(!d.contains(' ') && d.contains('.'), "{d}");
            for ms in ["microsoft", "windows", "msn.com", "live.com", "bing.com", "office", "skype", "xbox"] {
                assert!(!d.contains(ms), "Microsoft domain {d}: Defender flags it");
            }
        }
    }

    #[test]
    fn groups_parse_and_have_own_files() {
        let gs = ["updaters", "defender", "ntfs", "dns", "background", "vbs"].map(|g| Group::parse(g).unwrap());
        let files: std::collections::HashSet<_> = gs.iter().map(|g| g.file()).chain([Group::Base.file()]).collect();
        assert_eq!(files.len(), 7);
        assert_eq!((Group::parse("x"), Group::parse("DEFENDER")), (None, Some(Group::Defender)));
    }

    #[test]
    fn updaters_require_winget_before_disabling_anything() {
        assert!(can_replace_updaters(false).is_err());
        assert!(can_replace_updaters(true).is_ok());
    }
}
