//! Elevated WinRust update apply, restart, and runner helpers.

use super::*;
use super::winrust_updates::{WR_CHECK, WrCheck, current_wr_state};

#[derive(Clone, Copy, PartialEq, Eq)]
enum ElevatedErr {
    Missing,
    Canceled,
    Blocked,
    Failed,
}

/// Runs `exe` with `args_str` silently elevated (`runas` + `SW_HIDE`), distinguishing user cancel vs antivirus/missing exe.
fn run_elevated_hidden(exe: &std::path::Path, args_str: &str) -> Result<u32, ElevatedErr> {
    use windows_sys::Win32::{
        Foundation::GetLastError,
        System::Threading::{GetExitCodeProcess, INFINITE, WaitForSingleObject},
        UI::Shell::{SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW, ShellExecuteExW},
    };
    if !exe.is_file() {
        return Err(ElevatedErr::Missing);
    }
    let verb = wide("runas");
    let file = wide(&exe.to_string_lossy());
    let args = wide(args_str);
    let mut sei: SHELLEXECUTEINFOW = unsafe { std::mem::zeroed() };
    sei.cbSize = size_of::<SHELLEXECUTEINFOW>() as u32;
    sei.fMask = SEE_MASK_NOCLOSEPROCESS;
    sei.lpVerb = verb.as_ptr();
    sei.lpFile = file.as_ptr();
    sei.lpParameters = args.as_ptr();
    sei.nShow = SW_HIDE;
    if unsafe { ShellExecuteExW(&mut sei) } == 0 || sei.hProcess.is_null() {
        let err = unsafe { GetLastError() };
        return Err(match err {
            1223 => ElevatedErr::Canceled, // ERROR_CANCELLED
            225 | 226 => ElevatedErr::Blocked, // ERROR_VIRUS_INFECTED | ERROR_VIRUS_DELETED
            2 | 3 => ElevatedErr::Missing, // ERROR_FILE_NOT_FOUND | ERROR_PATH_NOT_FOUND
            _ => ElevatedErr::Failed,
        });
    }
    let mut code = 1u32;
    unsafe {
        WaitForSingleObject(sei.hProcess, INFINITE);
        let read = GetExitCodeProcess(sei.hProcess, &mut code);
        CloseHandle(sei.hProcess);
        if read != 0 { Ok(code) } else { Err(ElevatedErr::Failed) }
    }
}

fn approved_apply_args(version: &str) -> Option<String> {
    winrust_common::install::parse_ver(version).map(|_| format!("autoupdate approved {version}"))
}

/// Applies a detected update silently in-place inside Settings (never opens `WinRust Updater.exe` GUI).
pub(crate) fn run_winrust_apply(version: String) {
    let Some(args) = approved_apply_args(&version) else {
        return;
    };
    {
        let mut g = WR_CHECK.lock().unwrap();
        if g.as_ref().is_some_and(|c| c.busy) {
            return;
        }
        *g = Some(WrCheck {
            busy: true,
            is_error: false,
            prog_label: Some(tf!("Обновление WinRust до {version}…", "Updating WinRust to {version}…", ar: "جارٍ تحديث WinRust إلى {version}…", ja: "WinRust を {version} に更新中…", pt: "Atualizando o WinRust para {version}…", zh: "正在将 WinRust 更新到 {version}…", es: "Actualizando WinRust a {version}…", de: "WinRust wird auf {version} aktualisiert…", fr: "Mise à jour de WinRust vers {version}…", tr: "WinRust {version} sürümüne güncelleniyor…", tw: "正在將 WinRust 更新至 {version}…", ko: "WinRust를 {version}(으)로 업데이트 중…", uk: "Оновлення WinRust до {version}…", pl: "Aktualizowanie WinRust do wersji {version}…")),
            prog_pct: 5,
            latest: Some(version.clone()),
            note: tf!("Обновление до {version}…", "Updating to {version}…", ar: "جارٍ التحديث إلى {version}…", ja: "{version} に更新中…", pt: "Atualizando para {version}…", zh: "正在更新到 {version}…", es: "Actualizando a {version}…", de: "Wird auf {version} aktualisiert…", fr: "Mise à jour vers {version}…", tr: "{version} sürümüne güncelleniyor…", tw: "正在更新至 {version}…", ko: "{version}(으)로 업데이트 중…", uk: "Оновлення до {version}…", pl: "Aktualizowanie do wersji {version}…"),
        });
    }
    ping();

    let done = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let done_anim = done.clone();
    let v_anim = version.clone();
    std::thread::spawn(move || {
        let mut pct = 5u8;
        while !done_anim.load(std::sync::atomic::Ordering::Relaxed) && pct < 92 {
            std::thread::sleep(std::time::Duration::from_millis(360));
            pct = (pct + 4).min(92);
            let mut g = WR_CHECK.lock().unwrap();
            // Re-check after locking so a completed update cannot be overwritten with busy progress.
            if done_anim.load(std::sync::atomic::Ordering::Relaxed) {
                break;
            }
            if let Some(c) = g.as_mut() {
                c.prog_pct = pct;
                c.prog_label = Some(tf!("Обновление WinRust до {v_anim}…", "Updating WinRust to {v_anim}…", ar: "جارٍ تحديث WinRust إلى {v_anim}…", ja: "WinRust を {v_anim} に更新中…", pt: "Atualizando o WinRust para {v_anim}…", zh: "正在将 WinRust 更新到 {v_anim}…", es: "Actualizando WinRust a {v_anim}…", de: "WinRust wird auf {v_anim} aktualisiert…", fr: "Mise à jour de WinRust vers {v_anim}…", tr: "WinRust {v_anim} sürümüne güncelleniyor…", tw: "正在將 WinRust 更新至 {v_anim}…", ko: "WinRust를 {v_anim}(으)로 업데이트 중…", uk: "Оновлення WinRust до {v_anim}…", pl: "Aktualizowanie WinRust do wersji {v_anim}…"));
            }
            drop(g);
            ping();
        }
    });

    std::thread::spawn(move || {
        let started_at = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
        let self_exe = winrust_common::install::self_exe();
        let upd_exe = winrust_common::install::updater_exe();
        let primary = if self_exe.is_file() { self_exe.clone() } else { upd_exe.clone() };
        let mut code = run_elevated_hidden(&primary, &args);
        let mut used_legacy = false;
        // Legacy v0.8.6/v0.8.7/v0.8.8 WinRust.exe exits with code 2 on `autoupdate approved`: fall back silently.
        if code == Ok(2) {
            if upd_exe.is_file() && upd_exe != primary {
                code = run_elevated_hidden(&upd_exe, &args);
            } else if self_exe.is_file() {
                used_legacy = true;
                code = run_elevated_hidden(&self_exe, "autoupdate");
                if code == Ok(0) {
                    code = run_elevated_hidden(&self_exe, "autoupdate");
                }
            }
        }
        done.store(true, std::sync::atomic::Ordering::Relaxed);

        let now_ver = winrust_common::install::installed_version().unwrap_or_default();
        let reached_target = winrust_common::install::parse_ver(&now_ver)
            .zip(winrust_common::install::parse_ver(&version))
            .is_some_and(|(cur, tgt)| cur >= tgt);
        let (disk_ts, _, disk_note) = winrust_common::install::read_update_state();
        let fresh_disk_err = disk_ts.is_some_and(|ts| ts >= started_at)
            && !disk_note.is_empty()
            && !winrust_common::install::is_up_to_date(&disk_note)
            && !disk_note.starts_with("Update available:");
        let log_note = winrust_common::install::read_last_install_log_autoupdate().unwrap_or_default();
        let err_detail = if fresh_disk_err {
            winrust_common::install::friendly_update_error(&disk_note)
        } else if !log_note.is_empty() && !winrust_common::install::is_up_to_date(&log_note) {
            winrust_common::install::friendly_update_error(&log_note)
        } else if used_legacy && !winrust_common::install::autoupdate_enabled() {
            t!("Включите автообновление, чтобы обновиться с этой старой версии WinRust.", "Enable Auto-update to apply this update from the older installed WinRust release.", ar: "فعّل التحديث التلقائي لتطبيق هذا التحديث من إصدار WinRust المثبّت الأقدم.",
                ja: "旧バージョンの WinRust から更新するには自動更新を有効にしてください。",
                pt: "Ative a atualização automática para atualizar a partir desta versão antiga.",
                zh: "请启用自动更新以从此旧版 WinRust 完成更新。",
                es: "Activa la actualización automática para actualizar desde esta versión anterior de WinRust.",
                de: "Aktivieren Sie Auto-Update, um von dieser älteren WinRust-Version zu aktualisieren.",
                fr: "Activez la mise à jour automatique pour mettre à jour depuis cette ancienne version de WinRust.",
                tr: "Bu eski WinRust sürümünden güncellemek için Otomatik güncellemeyi etkinleştirin.",
                tw: "請啟用自動更新以從此舊版 WinRust 完成更新。",
                ko: "이전 WinRust 버전에서 업데이트하려면 자동 업데이트를 켜세요.", uk: "Увімкніть автооновлення, щоб оновитися з цієї старішої версії WinRust.", pl: "Włącz automatyczną aktualizację, aby zastosować tę aktualizację ze starszej zainstalowanej wersji WinRust.").into()
        } else {
            t!("Ошибка обновления. Попробуйте снова позже.", "Update failed. Please try again later.", ar: "فشل التحديث. حاول مرة أخرى لاحقًا.", ja: "更新に失敗しました。しばらくしてから再試行してください。", pt: "Falha na atualização. Tente novamente mais tarde.", zh: "更新失败，请稍后重试。", es: "Error al actualizar. Inténtalo más tarde.", de: "Update fehlgeschlagen. Bitte später erneut versuchen.", fr: "Échec de la mise à jour. Réessayez plus tard.", tr: "Güncelleme başarısız. Lütfen daha sonra tekrar deneyin.", tw: "更新失敗，請稍後再試。", ko: "업데이트에 실패했습니다. 잠시 후 다시 시도하세요.", uk: "Помилка оновлення. Спробуйте пізніше.", pl: "Aktualizacja nie powiodła się. Spróbuj ponownie później.").into()
        };

        let next = match code {
            Err(ElevatedErr::Canceled) => WrCheck {
                busy: false,
                is_error: true,
                prog_label: None,
                prog_pct: 0,
                latest: Some(version),
                note: t!("Обновление отменено.", "Update canceled.", ar: "أُلغي التحديث.", ja: "更新がキャンセルされました。", pt: "Atualização cancelada.", zh: "已取消更新。", es: "Actualización cancelada.", de: "Update abgebrochen.", fr: "Mise à jour annulée.", tr: "Güncelleme iptal edildi.", tw: "已取消更新。", ko: "업데이트가 취소되었습니다.", uk: "Оновлення скасовано.", pl: "Aktualizacja anulowana.").into(),
            },
            Err(ElevatedErr::Missing) => WrCheck {
                busy: false,
                is_error: true,
                prog_label: None,
                prog_pct: 0,
                latest: Some(version),
                note: t!("WinRust.exe не найден (возможно, удалён антивирусом).", "WinRust.exe not found (it may have been quarantined by antivirus).", ar: "لم يُعثر على WinRust.exe (ربما عزله برنامج مكافحة الفيروسات).", ja: "WinRust.exe が見つかりません (ウイルス対策に隔離された可能性があります)。", pt: "WinRust.exe não encontrado (pode ter sido removido pelo antivírus).", zh: "未找到 WinRust.exe（可能已被杀毒软件隔离）。", es: "No se encontró WinRust.exe (puede haber sido bloqueado por el antivirus).", de: "WinRust.exe nicht gefunden (möglicherweise vom Antivirus entfernt).", fr: "WinRust.exe introuvable (peut-être mis en quarantaine par l’antivirus).", tr: "WinRust.exe bulunamadı (antivirüs tarafından karantinaya alınmış olabilir).", tw: "找不到 WinRust.exe（可能已被防毒軟體隔離）。", ko: "WinRust.exe를 찾을 수 없습니다 (백신에 의해 격리되었을 수 있습니다).", uk: "WinRust.exe не знайдено (можливо, видалений антивірусом).", pl: "Nie znaleziono WinRust.exe (mógł zostać poddany kwarantannie przez program antywirusowy).").into(),
            },
            Err(ElevatedErr::Blocked) => WrCheck {
                busy: false,
                is_error: true,
                prog_label: None,
                prog_pct: 0,
                latest: Some(version),
                note: t!("Обновление заблокировано антивирусом.", "Update blocked by antivirus.", ar: "حظر برنامج مكافحة الفيروسات التحديث.", ja: "更新がウイルス対策ソフトによってブロックされました。", pt: "Atualização bloqueada pelo antivírus.", zh: "更新被杀毒软件阻止。", es: "Actualización bloqueada por el antivirus.", de: "Update vom Antivirus blockiert.", fr: "Mise à jour bloquée par l’antivirus.", tr: "Güncelleme antivirüs tarafından engellendi.", tw: "更新遭防毒軟體封鎖。", ko: "백신 프로그램에 의해 업데이트가 차단되었습니다.", uk: "Оновлення заблоковано антивірусом.", pl: "Aktualizacja zablokowana przez program antywirusowy.").into(),
            },
            Ok(0) if reached_target => WrCheck {
                busy: false,
                is_error: false,
                prog_label: None,
                prog_pct: 100,
                latest: None,
                note: t!("Обновление завершено", "Update complete", ar: "اكتمل التحديث", ja: "更新が完了しました", pt: "Atualização concluída", zh: "更新完成", es: "Actualización completada", de: "Update abgeschlossen", fr: "Mise à jour terminée", tr: "Güncelleme tamamlandı", tw: "更新完成", ko: "업데이트 완료", uk: "Оновлення завершено", pl: "Aktualizacja zakończona").into(),
            },
            Ok(_) | Err(ElevatedErr::Failed) => WrCheck {
                busy: false,
                is_error: true,
                prog_label: None,
                prog_pct: 0,
                latest: Some(version),
                note: err_detail,
            },
        };
        *WR_CHECK.lock().unwrap() = Some(next);
        ping();
    });
}

/// Restarts one stale component (or all stale components when `id` is `None`) silently in-place from Settings.
pub(crate) fn run_winrust_restart(id: Option<&'static str>) {
    let latest = current_wr_state().latest; // an update found before stays on offer
    {
        let mut g = WR_CHECK.lock().unwrap();
        if g.as_ref().is_some_and(|c| c.busy) {
            return;
        }
        let msg: String = t!("Перезапуск приложений…", "Restarting apps…", ar: "جارٍ إعادة تشغيل التطبيقات…", ja: "アプリを再起動中…", pt: "Reiniciando apps…", zh: "正在重启应用…", es: "Reiniciando aplicaciones…", de: "Apps werden neu gestartet…", fr: "Redémarrage des applications…", tr: "Uygulamalar yeniden başlatılıyor…", tw: "正在重新啟動應用程式…", ko: "앱 다시 시작 중…", uk: "Перезапуск програм…", pl: "Ponowne uruchamianie aplikacji…").into();
        *g = Some(WrCheck {
            busy: true,
            is_error: false,
            prog_label: Some(msg.clone()),
            prog_pct: 40,
            latest: latest.clone(),
            note: msg,
        });
    }
    ping();

    std::thread::spawn(move || {
        let target = id.unwrap_or("all");
        let arg = format!("autoupdate restart {target}");
        let self_exe = winrust_common::install::self_exe();
        let upd_exe = winrust_common::install::updater_exe();
        let primary = if self_exe.is_file() { self_exe.clone() } else { upd_exe.clone() };
        let mut code = run_elevated_hidden(&primary, &arg);
        // Legacy v0.8.6/v0.8.7/v0.8.8 WinRust.exe does not have `autoupdate restart` (or may be missing): use our own elevated helper.
        if matches!(code, Ok(2) | Err(ElevatedErr::Missing)) {
            if let Ok(me) = std::env::current_exe() {
                code = run_elevated_hidden(&me, &format!("--restart-component {target}"));
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(300));
        let comps = winrust_common::install::installed_components();
        let still_stale = winrust_common::install::stale_components(&comps);
        let target_still_stale = match id {
            Some(cid) => still_stale.contains(cid),
            None => !still_stale.is_empty(),
        };
        let next = match code {
            Err(ElevatedErr::Canceled) => WrCheck {
                busy: false,
                is_error: true,
                prog_label: None,
                prog_pct: 0,
                latest,
                note: t!("Перезапуск отменён.", "Restart canceled.", ar: "أُلغيت إعادة التشغيل.", ja: "再起動がキャンセルされました。", pt: "Reinício cancelado.", zh: "已取消重启。", es: "Reinicio cancelado.", de: "Neustart abgebrochen.", fr: "Redémarrage annulé.", tr: "Yeniden başlatma iptal edildi.", tw: "已取消重新啟動。", ko: "다시 시작이 취소되었습니다.", uk: "Перезапуск скасовано.", pl: "Ponowne uruchamianie anulowane.").into(),
            },
            Ok(0) if !target_still_stale => WrCheck {
                busy: false,
                is_error: false,
                prog_label: None,
                prog_pct: 100,
                latest,
                note: t!("Готово — обновлённые приложения перезапущены.", "Done — updated apps restarted.", ar: "تم — أُعيد تشغيل التطبيقات المحدّثة.", ja: "完了 — 更新されたアプリを再起動しました。", pt: "Concluído — apps atualizados reiniciados.", zh: "完成 — 已重启更新后的应用。", es: "Listo — aplicaciones actualizadas reiniciadas.", de: "Fertig — aktualisierte Apps wurden neu gestartet.", fr: "Terminé — applications mises à jour redémarrées.", tr: "Tamamlandı — güncellenen uygulamalar yeniden başlatıldı.", tw: "完成 — 已重新啟動更新後的應用程式。", ko: "완료 — 업데이트된 앱을 다시 시작했습니다.", uk: "Готово — оновлені програми перезапущено.", pl: "Gotowe — zaktualizowane aplikacje zostały uruchomione ponownie.").into(),
            },
            _ => WrCheck {
                busy: false,
                is_error: true,
                prog_label: None,
                prog_pct: 0,
                latest,
                note: t!("Не удалось перезапустить все приложения.", "Could not restart all apps.", ar: "تعذّرت إعادة تشغيل جميع التطبيقات.", ja: "一部のアプリを再起動できませんでした。", pt: "Não foi possível reiniciar todos os apps.", zh: "无法重启所有应用。", es: "No se pudieron reiniciar todas las aplicaciones.", de: "Nicht alle Apps konnten neu gestartet werden.", fr: "Impossible de redémarrer toutes les applications.", tr: "Tüm uygulamalar yeniden başlatılamadı.", tw: "無法重新啟動所有應用程式。", ko: "일부 앱을 다시 시작하지 못했습니다.", uk: "Не вдалося перезапустити всі програми.", pl: "Nie udało się ponownie uruchomić wszystkich aplikacji.").into(),
            },
        };
        *WR_CHECK.lock().unwrap() = Some(next);
        ping();
    });
}

/// Runs `WinRust.exe` with `args` silently elevated (used by the Auto-update switch).
pub(crate) fn run_winrust(args: &'static str) {
    let exe = winrust_common::install::self_exe();
    if !exe.is_file() {
        return;
    }
    let toggle = matches!(args, "autoupdate on" | "autoupdate off" | "autoupdate notify on" | "autoupdate notify off");
    std::thread::spawn(move || {
        let code = run_elevated_hidden(&exe, args);
        let notice = match code {
            Err(_) => Some(t!("Команда не запущена или отменена.", "The command was canceled or could not start.", ar: "أُلغي الأمر أو تعذّر بدؤه.", tw: "已取消操作或無法啟動 WinRust。", uk: "Команду не запущено або скасовано.", es: "El comando se canceló o no pudo iniciarse.", fr: "La commande a été annulée ou n’a pas pu démarrer.", de: "Der Befehl wurde abgebrochen oder konnte nicht gestartet werden.", tr: "Komut iptal edildi veya başlatılamadı.", pl: "Polecenie zostało anulowane lub nie mogło zostać uruchomione.")),
            Ok(0) => None,
            Ok(_) if toggle => Some(t!("Не удалось изменить все параметры обновления. Проверьте задачу WinRust-update.", "The update preference or scheduled task could not be changed. Check WinRust-update.", ar: "تعذّر تغيير تفضيل التحديث أو المهمة المجدولة. تحقق من WinRust-update.", tw: "更新設定或排程工作未能變更，請檢查 WinRust-update 排程。", uk: "Не вдалося змінити всі параметри оновлення. Перевірте завдання WinRust-update.", es: "No se pudo cambiar la preferencia de actualización ni la tarea programada. Comprueba WinRust-update.", fr: "Le réglage des mises à jour ou la tâche planifiée n’a pas pu être modifié. Vérifiez WinRust-update.", de: "Die Update-Einstellung oder die geplante Aufgabe konnte nicht geändert werden. Prüfen Sie WinRust-update.", tr: "Güncelleme tercihi veya zamanlanmış görev değiştirilemedi. WinRust-update görevini denetle.", pl: "Nie udało się zmienić preferencji aktualizacji ani zaplanowanego zadania. Sprawdź WinRust-update.")),
            Ok(_) => None,
        };
        if let Some(msg) = notice {
            unsafe { MessageBoxW(std::ptr::null_mut(), wide(msg).as_ptr(), wide("WinRust").as_ptr(), MB_ICONWARNING) };
        }
        ping();
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn approved_apply_args_accepts_only_strict_versions() {
        assert_eq!(approved_apply_args("v0.8.9").as_deref(), Some("autoupdate approved v0.8.9"));
        assert_eq!(approved_apply_args("0.9.0").as_deref(), Some("autoupdate approved 0.9.0"));
        assert_eq!(approved_apply_args("V1.2.3").as_deref(), Some("autoupdate approved V1.2.3"));

        for bad in [
            "",
            "v9.9.9 --lang=en",
            "--lang=en",
            " v0.8.9",
            "v0.8.9 ",
            "\"v0.8.9\"",
            "v0.8.9\n",
            "v0.8.9\r",
            "v0.8.9\0",
            "v0.8.9\t--yes",
            "+0.8.9",
            "v+0.8.9",
            "arbitrary text",
        ] {
            assert_eq!(approved_apply_args(bad), None, "expected None for {bad:?}");
        }
    }

    #[test]
    fn run_winrust_apply_bails_early_on_invalid_version() {
        for bad in ["", "v9.9.9 --lang=en", " v0.9.0 ", "\"v0.9.0\"", "v0.9.0\0"] {
            run_winrust_apply(bad.into());
        }
        assert!(WR_CHECK.lock().unwrap().is_none());
    }
}

