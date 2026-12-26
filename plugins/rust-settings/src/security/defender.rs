//! Defender state/threat polling, toggle actions, exclusions, and restore commands.

use super::ops::{
    dispatch_op, hvci_needs_restart, is_defender_uri, is_hvci_running_services, quote_win_arg,
    valid_exclusion,
};
use super::status::{
    cfa_on, edge_pua_on, edge_smartscreen_on, fw_domain, fw_private, fw_public, hvci_on,
    hvci_running, pua_on, smartscreen_on,
};
use super::wmi::{wmi_bool, wmi_connect_ns, wmi_first, wmi_i32_list, wmi_str, wmi_str_list, wmi_u8};
use super::*;
use std::sync::atomic::Ordering::SeqCst;

pub(super) fn read_defender() {
    if DEF_READING.swap(true, SeqCst) {
        return;
    }
    std::thread::spawn(|| {
        let mut st = DefState::default();
        if let Some(svc) = wmi_connect_ns(DEFENDER_NS) {
            if let Some(cs) = wmi_first(&svc, "SELECT IsTamperProtected, RealTimeProtectionEnabled, BehaviorMonitorEnabled, IoavProtectionEnabled, AntivirusSignatureVersion FROM MSFT_MpComputerStatus") {
                st.available = true;
                st.tamper = wmi_bool(&cs, "IsTamperProtected").unwrap_or(false);
                st.realtime = wmi_bool(&cs, "RealTimeProtectionEnabled");
                st.behavior = wmi_bool(&cs, "BehaviorMonitorEnabled");
                st.ioav = wmi_bool(&cs, "IoavProtectionEnabled");
                st.version = wmi_str(&cs, "AntivirusSignatureVersion");
            }
            if let Some(pr) = wmi_first(&svc, "SELECT DisableRealtimeMonitoring, DisableBehaviorMonitoring, DisableIOAVProtection, DisableScriptScanning, MAPSReporting, SubmitSamplesConsent, PUAProtection, EnableControlledFolderAccess, ExclusionPath FROM MSFT_MpPreference") {
                st.available = true;
                if st.realtime.is_none() { st.realtime = wmi_bool(&pr, "DisableRealtimeMonitoring").map(|off| !off); }
                if st.behavior.is_none() { st.behavior = wmi_bool(&pr, "DisableBehaviorMonitoring").map(|off| !off); }
                if st.ioav.is_none() { st.ioav = wmi_bool(&pr, "DisableIOAVProtection").map(|off| !off); }
                st.script = wmi_bool(&pr, "DisableScriptScanning").map(|off| !off);
                st.maps = wmi_u8(&pr, "MAPSReporting");
                st.samples = wmi_u8(&pr, "SubmitSamplesConsent");
                st.pua = wmi_u8(&pr, "PUAProtection");
                st.cfa = wmi_u8(&pr, "EnableControlledFolderAccess");
                st.exclusions = wmi_str_list(&pr, "ExclusionPath");
            }
        }
        // Read live running HVCI state once (does not change until reboot).
        let _ = HVCI_RUNNING.get_or_init(|| {
            let dg = wmi_connect_ns(DEVICE_GUARD_NS)?;
            let obj = wmi_first(&dg, "SELECT SecurityServicesRunning FROM Win32_DeviceGuard")?;
            wmi_i32_list(&obj, "SecurityServicesRunning").map(|list| is_hvci_running_services(&list))
        });
        *DEF.lock().unwrap() = Some(st);
        DEF_READING.store(false, SeqCst);
        ping();
    });
}

pub(super) fn def_snapshot() -> Option<DefState> {
    DEF.lock().unwrap().clone()
}

/// The newest detections out of `wevtutil ... /f:xml` (newest event first; one detection logs several events).
pub(super) fn parse(xml: &str) -> Vec<Threat> {
    let (mut seen, mut out) = (vec![], vec![]);
    for event in xml.split("<Event ").skip(1) {
        let data = |name: &str| {
            let start = format!("<Data Name='{name}'>");
            let v = event.split_once(&start).and_then(|x| x.1.split_once("</Data>")).map_or("", |x| x.0);
            v.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&apos;", "'").replace("&amp;", "&")
        };
        let id = data("Detection ID");
        if id.is_empty() || seen.contains(&id) || out.len() == 8 {
            continue;
        }
        seen.push(id);
        let date: String = data("Detection Time").chars().take(10).collect();
        let path = data("Path");
        // one detection may list several things ("file:_a; process:_..."): the first is the file
        let first = path.split("; ").next().unwrap_or("");
        out.push(Threat { name: data("Threat Name"), date, action: data("Action Name"), quarantined: data("Action ID") == "2", path: first.split_once(":_").map_or(first, |x| x.1).to_string() });
    }
    out
}

pub(super) fn read_threats() {
    if READING.swap(true, SeqCst) {
        return;
    }
    std::thread::spawn(|| {
        use std::os::windows::process::CommandExt;
        let exe = std::path::PathBuf::from(std::env::var_os("SystemRoot").unwrap_or_default()).join(r"System32\wevtutil.exe");
        let args = ["qe", "Microsoft-Windows-Windows Defender/Operational", "/q:*[System[(EventID=1116 or EventID=1117)]]", "/c:100", "/rd:true", "/f:xml", "/uni:true"];
        let xml = std::process::Command::new(exe).args(args).creation_flags(NO_WINDOW).output().map_or_else(|_| vec![], |o| o.stdout);
        let wide: Vec<u16> = xml.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).collect();
        *THREATS.lock().unwrap() = Some(parse(&String::from_utf16_lossy(&wide)));
        READING.store(false, SeqCst);
        ping();
    });
}


pub(crate) fn open_uri(hwnd: HWND, uri: &str) {
    if !is_defender_uri(uri) {
        return;
    }
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    unsafe { ShellExecuteW(hwnd, wide("open").as_ptr(), wide(uri).as_ptr(), null(), null(), SW_SHOWNORMAL) };
}

pub(super) fn blocked_text() -> String {
    t!("Заблокировано политикой или защитой от подделки", "Blocked by policy or Tamper Protection", ar: "محظور بواسطة النهج أو الحماية من العبث", ja: "ポリシーまたは改ざん防止でブロックされました", pt: "Bloqueado por política ou proteção contra violação", zh: "被策略或篡改防护阻止", es: "Bloqueado por directiva o protección contra alteraciones", de: "Durch Richtlinie oder Manipulationsschutz blockiert", fr: "Bloqué par une stratégie ou la protection contre les falsifications", tr: "İlke veya kurcalama koruması tarafından engellendi", tw: "已遭原則或竄改防護封鎖", ko: "정책 또는 변조 방지로 차단됨", uk: "Заблоковано політикою або захистом від підробки", pl: "Zablokowane przez zasady lub ochronę przed naruszeniami").into()
}

pub(crate) fn toggle(op: Op) {
    let applied = t!("Применено", "Applied", ar: "تم التطبيق", ja: "適用しました", pt: "Aplicado", zh: "已应用", es: "Aplicado", de: "Übernommen", fr: "Appliqué", tr: "Uygulandı", tw: "已套用", ko: "적용됨", uk: "Застосовано", pl: "Zastosowano").to_string();
    match op {
        Op::FwDomain => if let Some(on) = fw_domain() { dispatch_op(SecOp::Firewall { profile: 1, on: !on }, applied, blocked_text()); },
        Op::FwPrivate => if let Some(on) = fw_private() { dispatch_op(SecOp::Firewall { profile: 2, on: !on }, applied, blocked_text()); },
        Op::FwPublic => if let Some(on) = fw_public() { dispatch_op(SecOp::Firewall { profile: 4, on: !on }, applied, blocked_text()); },
        Op::SmartScreen => {
            if sys::dword(HKEY_LOCAL_MACHINE, SYSTEM_POL, "EnableSmartScreen") == Some(0) {
                note(blocked_text());
            } else if let Some(on) = smartscreen_on() {
                dispatch_op(SecOp::SmartScreen(!on), applied, blocked_text());
            }
        }
        Op::Pua => if let Some(on) = pua_on() { dispatch_op(SecOp::MpU8 { prop: "PUAProtection", value: u8::from(!on) }, applied, blocked_text()); },
        Op::Cfa => if let Some(on) = cfa_on() { dispatch_op(SecOp::MpU8 { prop: "EnableControlledFolderAccess", value: u8::from(!on) }, applied, blocked_text()); },
        Op::MemoryIntegrity => {
            if let Some(on) = hvci_on() {
                let target = !on;
                let msg = if hvci_needs_restart(Some(target), hvci_running()) {
                    t!("Применено — требуется перезагрузка", "Applied — restart required", ar: "تم التطبيق — يلزم إعادة التشغيل", ja: "適用しました — 再起動が必要です", pt: "Aplicado — reinicialização necessária", zh: "已应用 — 需要重启", es: "Aplicado — es necesario reiniciar", de: "Übernommen — Neustart erforderlich", fr: "Appliqué — redémarrage requis", tr: "Uygulandı — yeniden başlatma gerekiyor", tw: "已套用 — 需要重新啟動", ko: "적용됨 — 다시 시작 필요", uk: "Застосовано — потрібне перезавантаження", pl: "Zastosowano — wymagane ponowne uruchomienie").into()
                } else {
                    t!("Применено — перезагрузка не требуется", "Applied — no restart needed", ar: "تم التطبيق — لا حاجة إلى إعادة التشغيل", ja: "適用しました — 再起動は不要です", pt: "Aplicado — não precisa reiniciar", zh: "已应用 — 无需重启", es: "Aplicado — no es necesario reiniciar", de: "Übernommen — kein Neustart nötig", fr: "Appliqué — aucun redémarrage requis", tr: "Uygulandı — yeniden başlatma gerekmiyor", tw: "已套用 — 無需重新啟動", ko: "적용됨 — 다시 시작 불필요", uk: "Застосовано — перезавантаження не потрібне", pl: "Zastosowano — bez ponownego uruchamiania").into()
                };
                dispatch_op(SecOp::MemoryIntegrity(target), msg, blocked_text());
            }
        }
        Op::EdgeSmartScreen => {
            if sys::dword(HKEY_LOCAL_MACHINE, EDGE_POL, "SmartScreenEnabled").is_some() {
                note(blocked_text());
            } else if let Some(on) = edge_smartscreen_on() {
                let ok = sys::set_hkcu_dword(EDGE_SMARTSCREEN_KEY, "", u32::from(!on));
                note(if ok { applied } else { blocked_text() });
            }
        }
        Op::EdgePua => {
            if sys::dword(HKEY_LOCAL_MACHINE, EDGE_POL, "SmartScreenPuaEnabled").is_some() {
                note(blocked_text());
            } else if let Some(on) = edge_pua_on() {
                let ok = sys::set_hkcu_dword(EDGE_PUA_KEY, "", u32::from(!on));
                note(if ok { applied } else { blocked_text() });
            }
        }
        _ => {}
    }
}

pub(crate) fn toggle_defender(hwnd: HWND, kind: &str) {
    let Some(def) = def_snapshot().filter(|d| d.available) else {
        return open_uri(hwnd, "windowsdefender://threatsettings/");
    };
    if def.tamper {
        note(t!("Защита от подделки включена: откройте Безопасность Windows", "Tamper Protection is on: change it in Windows Security", ar: "الحماية من العبث قيد التشغيل: غيّرها في أمان Windows", ja: "改ざん防止がオンです: Windows セキュリティで変更してください", pt: "Proteção contra violação ativa: altere no Segurança do Windows", zh: "篡改防护已开启：请在 Windows 安全中心中更改", es: "Protección contra alteraciones activada: cámbialo en Seguridad de Windows", de: "Manipulationsschutz ist aktiv: in Windows-Sicherheit ändern", fr: "Protection contre les falsifications active : modifiez-la dans Sécurité Windows", tr: "Kurcalama koruması açık: Windows Güvenliği'nde değiştir", tw: "竄改防護已開啟：請在 Windows 安全性中變更", ko: "변조 방지가 켜져 있음: Windows 보안에서 변경하세요", uk: "Захист від підробки увімкнено: відкрийте Безпеку Windows", pl: "Ochrona przed naruszeniami jest włączona: zmień to w Zabezpieczeniach Windows").into());
        return open_uri(hwnd, "windowsdefender://threatsettings/");
    }
    let applied = t!("Применено", "Applied", ar: "تم التطبيق", ja: "適用しました", pt: "Aplicado", zh: "已应用", es: "Aplicado", de: "Übernommen", fr: "Appliqué", tr: "Uygulandı", tw: "已套用", ko: "적용됨", uk: "Застосовано", pl: "Zastosowano").to_string();
    let op = match kind {
        "realtime" => def.realtime.map(|on| SecOp::MpBool { prop: "DisableRealtimeMonitoring", value: on }),
        "behavior" => def.behavior.map(|on| SecOp::MpBool { prop: "DisableBehaviorMonitoring", value: on }),
        "ioav" => def.ioav.map(|on| SecOp::MpBool { prop: "DisableIOAVProtection", value: on }),
        "script" => def.script.map(|on| SecOp::MpBool { prop: "DisableScriptScanning", value: on }),
        "maps" => def.maps.map(|v| SecOp::MpU8 { prop: "MAPSReporting", value: match v { 0 => 2, _ => 0 } }),
        "samples" => def.samples.map(|v| SecOp::MpU8 { prop: "SubmitSamplesConsent", value: match v { 1 | 3 => 2, _ => 1 } }),
        _ => None,
    };
    if let Some(op) = op {
        dispatch_op(op, applied, blocked_text());
    } else {
        open_uri(hwnd, "windowsdefender://threatsettings/");
    }
}

pub(crate) fn add_exclusion(path: String) {
    if !valid_exclusion(&path) {
        return;
    }
    dispatch_op(
        SecOp::AddExclusion(path),
        t!("Исключение добавлено", "Exclusion added", ar: "أُضيف الاستثناء", ja: "除外を追加しました", pt: "Exclusão adicionada", zh: "已添加排除项", es: "Exclusión añadida", de: "Ausschluss hinzugefügt", fr: "Exclusion ajoutée", tr: "Dışlama eklendi", tw: "已新增排除項目", ko: "제외 항목이 추가됨", uk: "Виключення додано", pl: "Dodano wykluczenie").into(),
        blocked_text(),
    );
}

pub(crate) fn remove_exclusion(path: String) {
    if !valid_exclusion(&path) {
        return;
    }
    dispatch_op(
        SecOp::RemoveExclusion(path),
        t!("Исключение удалено", "Exclusion removed", ar: "أُزيل الاستثناء", ja: "除外を削除しました", pt: "Exclusão removida", zh: "已移除排除项", es: "Exclusión eliminada", de: "Ausschluss entfernt", fr: "Exclusion supprimée", tr: "Dışlama kaldırıldı", tw: "已移除排除項目", ko: "제외 항목이 제거됨", uk: "Виключення видалено", pl: "Usunięto wykluczenie").into(),
        blocked_text(),
    );
}


/// Puts a quarantined file back. Defender allows that to an administrator only, so this asks through UAC.
pub(crate) fn restore(path: String) {
    std::thread::spawn(move || {
        use windows_sys::Win32::{
            Foundation::CloseHandle,
            System::Threading::{INFINITE, WaitForSingleObject},
            UI::Shell::{SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW, ShellExecuteExW},
        };
        let exe = std::path::PathBuf::from(std::env::var_os("ProgramFiles").unwrap_or_default()).join(r"Windows Defender\MpCmdRun.exe");
        let (verb, exe, args) = (wide("runas"), wide(&exe.to_string_lossy()), wide(&format!("-Restore -FilePath {}", quote_win_arg(&path))));
        let mut info: SHELLEXECUTEINFOW = unsafe { std::mem::zeroed() };
        info.cbSize = size_of::<SHELLEXECUTEINFOW>() as u32;
        info.fMask = SEE_MASK_NOCLOSEPROCESS;
        (info.lpVerb, info.lpFile, info.lpParameters) = (verb.as_ptr(), exe.as_ptr(), args.as_ptr());
        unsafe {
            if ShellExecuteExW(&mut info) != 0 && !info.hProcess.is_null() {
                WaitForSingleObject(info.hProcess, INFINITE);
                CloseHandle(info.hProcess);
            }
        }
        forget();
        note(if std::path::Path::new(&path).is_file() { t!("Файл восстановлен", "File restored", ar: "استُعيد الملف", ja: "ファイルを復元しました", pt: "Arquivo restaurado", zh: "文件已还原", es: "Archivo restaurado", de: "Datei wiederhergestellt", fr: "Fichier restauré", tr: "Dosya geri yüklendi", tw: "檔案已還原", ko: "파일을 복원했습니다", uk: "Файл відновлено", pl: "Przywrócono plik") } else { t!("Не восстановлено: отменено или файла уже нет в карантине", "Not restored: cancelled, or the file is no longer in quarantine", ar: "لم يُستعد: أُلغي، أو لم يعد الملف في العزل", ja: "復元できませんでした: キャンセルされたか、検疫にありません", pt: "Não restaurado: cancelado ou o arquivo não está mais na quarentena", zh: "未还原：已取消，或文件已不在隔离区", es: "No restaurado: cancelado o el archivo ya no está en cuarentena", de: "Nicht wiederhergestellt: abgebrochen oder nicht mehr in Quarantäne", fr: "Non restauré : annulé ou fichier absent de la quarantaine", tr: "Geri yüklenmedi: iptal edildi veya dosya artık karantinada değil", tw: "未還原：已取消，或檔案已不在隔離區", ko: "복원하지 못했습니다: 취소했거나 격리 저장소에 없습니다", uk: "Не відновлено: скасовано або файлу вже немає в карантині", pl: "Nie przywrócono: anulowano lub pliku nie ma już w kwarantannie") }.into());
    });
}

/// Runs MpCmdRun in the background, one at a time, and says in the bottom bar how it ended.
pub(crate) fn defender(args: Vec<String>) {
    if BUSY.swap(true, SeqCst) {
        return;
    }
    std::thread::spawn(move || {
        use std::os::windows::process::CommandExt;
        let exe = std::path::PathBuf::from(std::env::var_os("ProgramFiles").unwrap_or_default()).join(r"Windows Defender\MpCmdRun.exe");
        let ok = std::process::Command::new(exe).args(&args).creation_flags(NO_WINDOW).status().is_ok_and(|s| s.success());
        BUSY.store(false, SeqCst);
        forget();
        note(match (ok, args[0].as_str()) {
            (true, "-Scan") => t!("Готово: угроз не найдено", "Done: no threats found", ar: "تم: لم يُعثر على مخاطر", ja: "完了: 脅威は見つかりませんでした", pt: "Concluído: nenhuma ameaça encontrada", zh: "完成：未发现威胁", es: "Listo: no se encontraron amenazas", de: "Fertig: keine Bedrohungen gefunden", fr: "Terminé : aucune menace détectée", tr: "Tamamlandı: tehdit bulunamadı", tw: "完成：未發現威脅", ko: "완료: 위협이 없습니다", uk: "Готово: загроз не виявлено", pl: "Gotowe: nie znaleziono zagrożeń"),
            (true, _) => t!("Вирусные базы обновлены", "Virus definitions updated", ar: "حُدّثت تعريفات الفيروسات", ja: "ウイルス定義を更新しました", pt: "Definições de vírus atualizadas", zh: "病毒定义已更新", es: "Definiciones de virus actualizadas", de: "Virendefinitionen aktualisiert", fr: "Définitions de virus à jour", tr: "Virüs tanımları güncellendi", tw: "病毒定義已更新", ko: "바이러스 정의를 업데이트했습니다", uk: "Вірусні бази оновлено", pl: "Zaktualizowano definicje wirusów"),
            (false, _) => t!("Не получилось или найдены угрозы: откройте окно защиты", "Failed or threats found: open the protection window", ar: "فشل أو عُثر على مخاطر: افتح نافذة الحماية", ja: "失敗したか脅威が見つかりました: 保護の画面を開いてください", pt: "Falhou ou há ameaças: abra a janela de proteção", zh: "失败或发现威胁：请打开保护窗口", es: "Error o amenazas: abre la ventana de protección", de: "Fehlgeschlagen oder Bedrohungen gefunden: Schutzfenster öffnen", fr: "Échec ou menaces détectées : ouvrez la fenêtre de protection", tr: "Başarısız ya da tehdit bulundu: koruma penceresini açın", tw: "失敗或發現威脅：請開啟保護視窗", ko: "실패했거나 위협이 있습니다: 보호 창을 여세요", uk: "Не вдалося або знайдено загрози: відкрийте вікно захисту", pl: "Niepowodzenie lub znaleziono zagrożenia: otwórz okno ochrony"),
        }
        .into());
    });
    ping();
}

