use winapi::um::{winnt::REG_SZ, winreg::*};
use winrust_common::shell_block::{
    IFEO_SUBKEY, SHELL_EXES, debugger, is_noop_debugger, kill_matching, noop_debugger,
};

// ---------- процессы оболочки ----------

pub(super) use winrust_common::shell_block::{
    all_blocked as shell_blocked,
    any_blocked as shell_any_blocked,
};
#[cfg(test)]
pub(super) use winrust_common::shell_block::is_noop_debugger as ours;

fn w(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

fn set_ifeo_debugger(exe: &str, value: &str) -> u32 {
    let key = w(&format!(r"{IFEO_SUBKEY}\{exe}"));
    let v = w(value);
    unsafe { RegSetKeyValueW(HKEY_LOCAL_MACHINE, key.as_ptr(), w("Debugger").as_ptr(), REG_SZ, v.as_ptr() as *const _, (v.len() * 2) as u32) as u32 }
}

fn delete_ifeo_debugger(exe: &str) -> u32 {
    let key = w(&format!(r"{IFEO_SUBKEY}\{exe}"));
    unsafe { RegDeleteKeyValueW(HKEY_LOCAL_MACHINE, key.as_ptr(), w("Debugger").as_ptr()) as u32 }
}

fn shell_set_with(
    on: bool,
    noop: &str,
    mut get_dbg: impl FnMut(&str) -> Option<String>,
    mut set_dbg: impl FnMut(&str, &str) -> u32,
    mut del_dbg: impl FnMut(&str) -> u32,
    mut kill_mask: impl FnMut(u8),
) -> Result<String, String> {
    let mut n = 0;
    let mut to_kill = 0u8;
    for (i, exe) in SHELL_EXES.iter().enumerate() {
        let cur = get_dbg(exe);
        let rc = if on {
            if cur.as_deref().is_some_and(|d| !is_noop_debugger(d)) {
                continue; // чужой Debugger (отладчик, другая программа): не наш
            }
            let rc = set_dbg(exe, noop);
            if rc == 0 {
                to_kill |= 1 << i;
            }
            rc
        } else if cur.as_deref().is_some_and(is_noop_debugger) {
            del_dbg(exe)
        } else {
            continue;
        };
        if rc != 0 {
            return Err(tf!("{exe}: ошибка реестра {rc}", "{exe}: registry error {rc}", ar: "{exe}: خطأ في السجل {rc}", ja: "{exe}: レジストリ エラー {rc}", pt: "{exe}: erro de registro {rc}", zh: "{exe}：注册表错误 {rc}", es: "{exe}: error del registro {rc}", de: "{exe}: Registrierungsfehler {rc}", fr: "{exe} : erreur de registre {rc}", tr: "{exe}: kayıt defteri hatası {rc}", tw: "{exe}：登錄檔錯誤 {rc}", uk: "{exe}: помилка реєстру {rc}", pl: "{exe}: błąd rejestru {rc}"));
        }
        n += 1;
    }
    if on && to_kill != 0 {
        kill_mask(to_kill);
    }
    Ok(if on { tf!("заблокировано процессов: {n}", "{n} processes blocked", ar: "حُظرت {n} من العمليات", ja: "{n} 個のプロセスをブロックしました", pt: "{n} processos bloqueados", zh: "已阻止 {n} 个进程", es: "{n} procesos bloqueados", de: "{n} Prozesse blockiert", fr: "{n} processus bloqués", tr: "{n} işlem engellendi", tw: "已封鎖 {n} 個處理程序", uk: "заблоковано процесів: {n}", pl: "Zablokowano procesów: {n}") } else { tf!("разблокировано процессов: {n}", "{n} processes unblocked", ar: "أُلغي حظر {n} من العمليات", ja: "{n} 個のプロセスのブロックを解除しました", pt: "{n} processos desbloqueados", zh: "已解除阻止 {n} 个进程", es: "{n} procesos desbloqueados", de: "{n} Prozesse freigegeben", fr: "{n} processus débloqués", tr: "{n} işlemin engeli kaldırıldı", tw: "已解除封鎖 {n} 個處理程序", uk: "розблоковано процесів: {n}", pl: "Odblokowano procesów: {n}") })
}

pub(super) fn shell_set(on: bool) -> Result<String, String> {
    let noop = noop_debugger();
    shell_set_with(on, &noop, debugger, set_ifeo_debugger, delete_ifeo_debugger, |mask| {
        kill_matching(mask);
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{cell::RefCell, collections::HashMap};
    use winrust_common::shell_block::{ALL_MASK, mask_from};

    #[test]
    fn shell_set_round_trip_preserves_foreign_debuggers() {
        let reg = RefCell::new(HashMap::from([("Widgets.exe".to_string(), r"C:\Debuggers\windbg.exe".to_string())]));
        let noop = r"C:\Windows\System32\systray.exe";
        let mut killed = vec![];

        let on_msg = shell_set_with(
            true,
            noop,
            |e| reg.borrow().get(e).cloned(),
            |e, v| { reg.borrow_mut().insert(e.into(), v.into()); 0 },
            |e| { reg.borrow_mut().remove(e); 0 },
            |m| killed.push(m),
        )
        .unwrap();
        assert!(on_msg.contains('3'), "expected 3 blocked: {on_msg}");
        assert_eq!(killed, vec![0b1101], "foreign debugger's exe must not be killed");
        assert_eq!(reg.borrow().get("Widgets.exe").map(String::as_str), Some(r"C:\Debuggers\windbg.exe"));
        assert_eq!(mask_from(|e| reg.borrow().get(e).cloned()), 0b1101);

        let off_msg = shell_set_with(
            false,
            noop,
            |e| reg.borrow().get(e).cloned(),
            |e, v| { reg.borrow_mut().insert(e.into(), v.into()); 0 },
            |e| { reg.borrow_mut().remove(e); 0 },
            |m| killed.push(m),
        )
        .unwrap();
        assert!(off_msg.contains('3'), "expected 3 unblocked: {off_msg}");
        assert_eq!(killed.len(), 1, "turning off must never kill processes");
        assert_eq!(reg.borrow().get("Widgets.exe").map(String::as_str), Some(r"C:\Debuggers\windbg.exe"));
        assert_eq!(mask_from(|e| reg.borrow().get(e).cloned()), 0);
    }

    #[test]
    fn shell_set_blocks_all_four_and_stops_on_registry_error() {
        let reg = RefCell::new(HashMap::<String, String>::new());
        let noop = r"C:\Windows\System32\systray.exe";
        let mut killed = vec![];

        let ok = shell_set_with(
            true,
            noop,
            |e| reg.borrow().get(e).cloned(),
            |e, v| { reg.borrow_mut().insert(e.into(), v.into()); 0 },
            |e| { reg.borrow_mut().remove(e); 0 },
            |m| killed.push(m),
        );
        assert!(ok.is_ok());
        assert_eq!(mask_from(|e| reg.borrow().get(e).cloned()), ALL_MASK);
        assert_eq!(killed, vec![ALL_MASK]);

        let mut killed_on_err = false;
        let err = shell_set_with(
            true,
            noop,
            |_| None,
            |e, _| if e == "Widgets.exe" { 5 } else { 0 },
            |_| 0,
            |_| killed_on_err = true,
        )
        .unwrap_err();
        assert!(err.contains("Widgets.exe") && err.contains('5'), "{err}");
        assert!(!killed_on_err, "failed registry write must not kill processes");
    }
}
