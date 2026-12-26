//! WinRust auto-update state, background checks, settings, and rows.

use super::*;

#[derive(Clone, Default)]
pub(super) struct WrCheck {
    pub(super) busy: bool,
    pub(super) is_error: bool,
    pub(super) prog_label: Option<String>,
    pub(super) prog_pct: u8,
    pub(super) latest: Option<String>,
    pub(super) note: String,
}

pub(super) static WR_CHECK: std::sync::Mutex<Option<WrCheck>> = std::sync::Mutex::new(None);

fn localize_saved_note(note: &str) -> String {
    if note.is_empty() {
        String::new()
    } else if winrust_common::install::is_up_to_date(note) {
        t!("Установлена последняя версия", "Up to date", ar: "محدّث", ja: "最新です", pt: "Atualizado", zh: "已是最新", es: "Al día", de: "Aktuell", fr: "À jour", tr: "Güncel", tw: "已是最新", ko: "최신 상태입니다", uk: "Встановлено останню версію", pl: "Aktualne").into()
    } else if let Some(v) = note.strip_prefix("Update available: ") {
        tf!("Доступно обновление: {v}", "Update available: {v}", ar: "يتوفر تحديث: {v}", ja: "利用可能な更新: {v}", pt: "Atualização disponível: {v}", zh: "有可用更新：{v}", es: "Actualización disponible: {v}", de: "Update verfügbar: {v}", fr: "Mise à jour disponible : {v}", tr: "Güncelleme mevcut: {v}", tw: "有可用更新：{v}", ko: "업데이트 가능: {v}", uk: "Доступне оновлення: {v}", pl: "Dostępna aktualizacja: {v}")
    } else {
        note.to_string()
    }
}

fn filter_latest_version(raw_latest: Option<String>, installed_ver: Option<&str>) -> Option<String> {
    let cur = installed_ver.and_then(winrust_common::install::parse_ver);
    raw_latest.filter(|l| match (winrust_common::install::parse_ver(l), &cur) {
        (Some(lv), Some(cv)) => lv > *cv,
        (Some(_), None) => true,
        (None, _) => false,
    })
}

pub(super) fn current_wr_state() -> WrCheck {
    if let Some(c) = WR_CHECK.lock().unwrap().clone() {
        return c;
    }
    let (_ts, raw_latest, raw_note) = winrust_common::install::read_update_state();
    let latest = filter_latest_version(raw_latest, winrust_common::install::installed_version().as_deref());
    let note = if latest.is_none() && raw_note.starts_with("Update available:") {
        localize_saved_note("Up to date")
    } else {
        localize_saved_note(&raw_note)
    };
    WrCheck { latest, note, ..Default::default() }
}

/// Automatically checks once when entering the WinRust Updates page if no previous check has been recorded yet.
pub(crate) fn maybe_auto_check_winrust() {
    if WR_CHECK.lock().unwrap().is_some() {
        return;
    }
    let (checked, latest, note) = winrust_common::install::read_update_state();
    if checked.is_none() && latest.is_none() && note.is_empty() {
        check_winrust_unelevated();
    }
}

pub(crate) fn check_winrust_unelevated() {
    let known = current_wr_state().latest.filter(|v| winrust_common::install::parse_ver(v).is_some());
    {
        let mut g = WR_CHECK.lock().unwrap();
        if g.as_ref().is_some_and(|c| c.busy) {
            return;
        }
        *g = Some(WrCheck {
            busy: true,
            is_error: false,
            prog_label: None,
            prog_pct: 0,
            latest: known.clone(),
            note: t!("Проверка обновлений…", "Checking for updates…", ar: "جارٍ التحقق من وجود تحديثات…", ja: "更新を確認中…", pt: "Verificando atualizações…", zh: "正在检查更新…", es: "Buscando actualizaciones…", de: "Nach Updates wird gesucht…", fr: "Recherche de mises à jour…", tr: "Güncellemeler denetleniyor…", tw: "正在檢查更新…", ko: "업데이트 확인 중…", uk: "Перевірка оновлень…", pl: "Sprawdzanie aktualizacji…").into(),
        });
    }
    ping();
    let installed = winrust_version();
    std::thread::spawn(move || {
        let res = winrust_common::install::check_latest_unelevated(&installed);
        let next = match res {
            Ok(Some(v)) if winrust_common::install::parse_ver(&v).is_some() => WrCheck {
                busy: false,
                is_error: false,
                prog_label: None,
                prog_pct: 0,
                latest: Some(v.clone()),
                note: tf!("Доступно обновление: {v}", "Update available: {v}", ar: "يتوفر تحديث: {v}", ja: "利用可能な更新: {v}", pt: "Atualização disponível: {v}", zh: "有可用更新：{v}", es: "Actualización disponible: {v}", de: "Update verfügbar: {v}", fr: "Mise à jour disponible : {v}", tr: "Güncelleme mevcut: {v}", tw: "有可用更新：{v}", ko: "업데이트 가능: {v}", uk: "Доступне оновлення: {v}", pl: "Dostępna aktualizacja: {v}"),
            },
            Ok(_) => WrCheck {
                busy: false,
                is_error: false,
                prog_label: None,
                prog_pct: 0,
                latest: None,
                note: t!("Установлена последняя версия", "Up to date", ar: "محدّث", ja: "最新です", pt: "Atualizado", zh: "已是最新", es: "Al día", de: "Aktuell", fr: "À jour", tr: "Güncel", tw: "已是最新", ko: "최신 상태입니다", uk: "Встановлено останню версію", pl: "Aktualne").into(),
            },
            Err(e) => WrCheck {
                busy: false,
                is_error: true,
                prog_label: None,
                prog_pct: 0,
                latest: known, // offline for a moment: the update found before is still there
                note: e,
            },
        };
        *WR_CHECK.lock().unwrap() = Some(next);
        ping();
    });
}

pub(crate) fn winrust_update_rows() -> Vec<Row> {
    let head = |s: &str| Row::Header(s.into());
    let st = current_wr_state();
    let statuses = winrust_common::install::component_statuses(st.latest.as_deref());
    let stale_count = statuses.iter().filter(|(_, _, cs)| *cs == winrust_common::install::CompState::RestartNeeded).count();

    let status = if st.busy || st.is_error {
        st.note.clone()
    } else if let Some(v) = &st.latest {
        tf!("Доступно обновление: {v}", "Update available: {v}", ar: "يتوفر تحديث: {v}", ja: "利用可能な更新: {v}", pt: "Atualização disponível: {v}", zh: "有可用更新：{v}", es: "Actualización disponible: {v}", de: "Update verfügbar: {v}", fr: "Mise à jour disponible : {v}", tr: "Güncelleme mevcut: {v}", tw: "有可用更新：{v}", ko: "업데이트 가능: {v}", uk: "Доступне оновлення: {v}", pl: "Dostępna aktualizacja: {v}")
    } else if stale_count > 0 {
        if stale_count == 1 {
            t!("1 приложение нужно перезапустить, чтобы применить обновление", "1 running app needs to restart to apply the update", ar: "يحتاج تطبيق واحد قيد التشغيل إلى إعادة التشغيل لتطبيق التحديث", ja: "更新を適用するため、実行中のアプリ 1 件の再起動が必要です", pt: "1 app em execução precisa reiniciar para aplicar a atualização", zh: "有 1 个正在运行的应用需要重启以应用更新", es: "1 aplicación en ejecución debe reiniciarse para aplicar la actualización", de: "1 laufende App muss neu gestartet werden, um das Update anzuwenden", fr: "1 application en cours doit redémarrer pour appliquer la mise à jour", tr: "Güncellemeyi uygulamak için çalışan 1 uygulamanın yeniden başlatılması gerekiyor", tw: "有 1 個執行中的應用程式需要重新啟動以套用更新", ko: "업데이트를 적용하려면 실행 중인 앱 1개를 다시 시작해야 합니다", uk: "1 запущену програму потрібно перезапустити, щоб застосувати оновлення", pl: "1 działająca aplikacja wymaga ponownego uruchomienia, aby zastosować aktualizację").into()
        } else {
            tf!("Нужно перезапустить приложений: {stale_count}, чтобы применить обновление", "{stale_count} running apps need to restart to apply the update", ar: "تحتاج {stale_count} من التطبيقات قيد التشغيل إلى إعادة التشغيل لتطبيق التحديث", ja: "更新を適用するため、実行中のアプリ {stale_count} 件の再起動が必要です", pt: "{stale_count} apps em execução precisam reiniciar para aplicar a atualização", zh: "有 {stale_count} 个正在运行的应用需要重启以应用更新", es: "{stale_count} aplicaciones en ejecución deben reiniciarse para aplicar la actualización", de: "{stale_count} laufende Apps müssen neu gestartet werden, um das Update anzuwenden", fr: "{stale_count} applications en cours doivent redémarrer pour appliquer la mise à jour", tr: "Güncellemeyi uygulamak için çalışan {stale_count} uygulamanın yeniden başlatılması gerekiyor", tw: "有 {stale_count} 個執行中的應用程式需要重新啟動以套用更新", ko: "업데이트를 적용하려면 실행 중인 앱 {stale_count}개를 다시 시작해야 합니다", uk: "Потрібно перезапустити програм: {stale_count}, щоб застосувати оновлення", pl: "Uruchomione aplikacje ({stale_count}) wymagają ponownego uruchomienia, aby zastosować aktualizację")
        }
    } else if !st.note.is_empty() {
        st.note.clone()
    } else {
        t!("Не проверялось", "Not checked yet", ar: "لم يُتحقق بعد", ja: "まだ確認されていません", pt: "Ainda não verificado", zh: "尚未检查", es: "Aún no comprobado", de: "Noch nicht geprüft", fr: "Pas encore vérifié", tr: "Henüz denetlenmedi", tw: "尚未檢查", ko: "아직 확인하지 않음", uk: "Ще не перевірялося", pl: "Jeszcze nie sprawdzono").into()
    };

    let mut rows = vec![
        head("WinRust"),
        Row::Info(t!("Установленная версия", "Installed version", ar: "الإصدار المثبّت", ja: "インストール済みバージョン", pt: "Versão instalada", zh: "已安装版本", es: "Versión instalada", de: "Installierte Version", fr: "Version installée", tr: "Kurulu sürüm", tw: "已安裝版本", ko: "설치된 버전", uk: "Встановлена версія", pl: "Zainstalowana wersja").into(), winrust_version()),
        Row::Info(t!("Состояние", "Status", ar: "الحالة", ja: "状態", pt: "Status", zh: "状态", es: "Estado", de: "Status", fr: "État", tr: "Durum", tw: "狀態", ko: "상태", uk: "Стан", pl: "Stan").into(), status),
    ];
    if let Some(label) = &st.prog_label {
        rows.push(Row::Progress(label.clone(), st.prog_pct));
    }
    rows.push(Row::Switch(
        t!("Автообновление (при запуске и раз в час при сети)", "Auto-update (at boot and hourly when online)", ar: "التحديث التلقائي (عند بدء التشغيل وكل ساعة عند الاتصال)", ja: "自動更新 (起動時とオンライン時に1時間ごと)", pt: "Atualização automática (ao iniciar e a cada hora online)", zh: "自动更新（启动时及联网后每小时）", es: "Actualización automática (al iniciar y cada hora con conexión)", de: "Auto-Update (beim Start und stündlich bei Verbindung)", fr: "Mise à jour auto (au démarrage et toutes les heures en ligne)", tr: "Otomatik güncelleme (açılışta ve çevrimiçiyken saatlik)", tw: "自動更新（開機時及連線後每小時）", ko: "자동 업데이트 (부팅 시 및 온라인 상태일 때 매시간)", uk: "Автооновлення (під час запуску та щогодини за наявності мережі)", pl: "Automatyczna aktualizacja (przy starcie i co godzinę w trybie online)").into(),
        winrust_autoupdate_on,
        Op::WinRustAutoUpdate,
    ));
    rows.push(Row::Switch(
        t!("Только уведомлять (спрашивать перед установкой)", "Notify only (ask before installing)", ar: "الإعلام فقط (السؤال قبل التثبيت)", ja: "通知のみ (インストール前に確認)", pt: "Apenas notificar (perguntar antes de instalar)", zh: "仅通知（安装前询问）", es: "Solo notificar (preguntar antes de instalar)", de: "Nur benachrichtigen (vor Installation fragen)", fr: "Notifier seulement (demander avant d’installer)", tr: "Yalnızca bildir (yüklemeden önce sor)", tw: "僅通知（安裝前詢問）", ko: "알림만 표시 (설치 전 확인)", uk: "Лише сповіщати (питати перед встановленням)", pl: "Tylko powiadamiaj (pytaj przed instalacją)").into(),
        winrust_notify_only_on,
        Op::WinRustNotifyOnly,
    ));
    if !st.busy {
        rows.push(Row::Item(
            t!("Проверить обновления WinRust", "Check for WinRust updates", ar: "التحقق من تحديثات WinRust", ja: "WinRust の更新を確認", pt: "Procurar atualizações do WinRust", zh: "检查 WinRust 更新", es: "Buscar actualizaciones de WinRust", de: "Nach WinRust-Updates suchen", fr: "Rechercher des mises à jour de WinRust", tr: "WinRust güncellemelerini denetle", tw: "檢查 WinRust 更新", ko: "WinRust 업데이트 확인", uk: "Перевірити оновлення WinRust", pl: "Sprawdź aktualizacje WinRust").into(),
            String::new(),
            Cmd::WinRustUpdate,
        ));
        if let Some(v) = st.latest.as_deref().filter(|v| winrust_common::install::parse_ver(v).is_some()) {
            rows.push(Row::Item(
                tf!("Обновить сейчас ({v})", "Update now ({v})", ar: "التحديث الآن ({v})", ja: "今すぐ更新 ({v})", pt: "Atualizar agora ({v})", zh: "立即更新 ({v})", es: "Actualizar ahora ({v})", de: "Jetzt aktualisieren ({v})", fr: "Mettre à jour maintenant ({v})", tr: "Şimdi güncelle ({v})", tw: "立即更新 ({v})", ko: "지금 업데이트 ({v})", uk: "Оновити зараз ({v})", pl: "Zaktualizuj teraz ({v})"),
                String::new(),
                Cmd::WinRustApply(v.to_string()),
            ));
        }
        if stale_count > 0 {
            rows.push(Row::Item(
                t!("Перезапустить все обновлённые приложения", "Restart all updated apps", ar: "إعادة تشغيل جميع التطبيقات المحدّثة", ja: "更新されたアプリをすべて再起動", pt: "Reiniciar todos os apps atualizados", zh: "重启所有已更新的应用", es: "Reiniciar todas las aplicaciones actualizadas", de: "Alle aktualisierten Apps neu starten", fr: "Redémarrer toutes les applications mises à jour", tr: "Güncellenen tüm uygulamaları yeniden başlat", tw: "重新啟動所有已更新的應用程式", ko: "업데이트된 모든 앱 다시 시작", uk: "Перезапустити всі оновлені програми", pl: "Uruchom ponownie wszystkie zaktualizowane aplikacje").into(),
                tf!("{stale_count}", "{stale_count}", ar: "{stale_count}", tw: "{stale_count}", uk: "{stale_count}", es: "{stale_count}", fr: "{stale_count}", de: "{stale_count}", tr: "{stale_count}", pl: "{stale_count}"),
                Cmd::WinRustRestartAll,
            ));
        }
    }

    rows.push(head(if stale_count > 0 {
        t!("Установленные компоненты — нажмите, чтобы перезапустить", "Installed components — click an app to restart it", ar: "المكونات المثبّتة — انقر على تطبيق لإعادة تشغيله", ja: "インストール済みコンポーネント — クリックして再起動", pt: "Componentes instalados — clique para reiniciar", zh: "已安装组件 — 点击单个应用进行重启", es: "Componentes instalados — haz clic para reiniciar", de: "Installierte Komponenten — zum Neustarten klicken", fr: "Composants installés — cliquez pour redémarrer", tr: "Kurulu bileşenler — yeniden başlatmak için tıklayın", tw: "已安裝元件 — 按一下應用程式即可重新啟動", ko: "설치된 구성 요소 — 클릭하여 앱 다시 시작", uk: "Встановлені компоненти — натисніть, щоб перезапустити", pl: "Zainstalowane składniki — kliknij aplikację, aby ją uruchomić ponownie")
    } else {
        t!("Установленные компоненты", "Installed components", ar: "المكونات المثبّتة", ja: "インストール済みコンポーネント", pt: "Componentes instalados", zh: "已安装组件", es: "Componentes instalados", de: "Installierte Komponenten", fr: "Composants installés", tr: "Kurulu bileşenler", tw: "已安裝元件", ko: "설치된 구성 요소", uk: "Встановлені компоненти", pl: "Zainstalowane składniki")
    }));

    let checked_any = st.latest.is_some() || !st.note.is_empty();
    if statuses.is_empty() {
        rows.push(Row::Info(t!("Компоненты", "Components", ar: "المكونات", ja: "コンポーネント", pt: "Componentes", zh: "组件", es: "Componentes", de: "Komponenten", fr: "Composants", tr: "Bileşenler", tw: "元件", ko: "구성 요소", uk: "Компоненти", pl: "Składniki").into(), t!("Не найдено", "None found", ar: "لم يُعثر على شيء", ja: "見つかりません", pt: "Nenhum encontrado", zh: "未找到", es: "No se encontraron", de: "Keine gefunden", fr: "Aucun trouvé", tr: "Bulunamadı", tw: "找不到", ko: "없음", uk: "Не знайдено", pl: "Nie znaleziono").into()));
    } else {
        for (id, label, cs) in statuses {
            match cs {
                winrust_common::install::CompState::RestartNeeded if !st.busy => {
                    rows.push(Row::Item(
                        label.into(),
                        t!("Нужен перезапуск", "Restart needed", ar: "يلزم إعادة التشغيل", ja: "再起動が必要", pt: "Reinício necessário", zh: "需要重启", es: "Reinicio necesario", de: "Neustart erforderlich", fr: "Redémarrage requis", tr: "Yeniden başlatma gerekli", tw: "需要重新啟動", ko: "다시 시작 필요", uk: "Потрібен перезапуск", pl: "Wymagane ponowne uruchomienie").into(),
                        Cmd::WinRustRestart(id),
                    ));
                }
                winrust_common::install::CompState::RestartNeeded => {
                    rows.push(Row::Info(label.into(), t!("Перезапуск…", "Restarting…", ar: "جارٍ إعادة التشغيل…", ja: "再起動中…", pt: "Reiniciando…", zh: "正在重启…", es: "Reiniciando…", de: "Wird neu gestartet…", fr: "Redémarrage…", tr: "Yeniden başlatılıyor…", tw: "正在重新啟動…", ko: "다시 시작 중…", uk: "Перезапуск…", pl: "Ponowne uruchamianie…").into()));
                }
                winrust_common::install::CompState::UpdateAvailable => {
                    rows.push(Row::Info(label.into(), t!("Есть обновление", "Update available", ar: "يتوفر تحديث", ja: "更新あり", pt: "Atualização disponível", zh: "有可用更新", es: "Actualización disponible", de: "Update verfügbar", fr: "Mise à jour disponible", tr: "Güncelleme mevcut", tw: "有可用更新", ko: "업데이트 가능", uk: "Є оновлення", pl: "Dostępna aktualizacja").into()));
                }
                winrust_common::install::CompState::UpToDate if !checked_any => {
                    rows.push(Row::Info(label.into(), t!("Установлено", "Installed", ar: "المثبتة", ja: "インストール済み", pt: "Instalado", zh: "已安装", es: "Instalado", de: "Installiert", fr: "Installé", tr: "Yüklü", tw: "已安裝", ko: "설치됨", uk: "Встановлено", pl: "Zainstalowano").into()));
                }
                winrust_common::install::CompState::UpToDate => {
                    rows.push(Row::Info(label.into(), t!("Актуально", "Up to date", ar: "محدّث", ja: "最新です", pt: "Atualizado", zh: "已是最新", es: "Al día", de: "Aktuell", fr: "À jour", tr: "Güncel", tw: "已是最新", ko: "최신", uk: "Актуально", pl: "Aktualne").into()));
                }
            }
        }
    }
    rows
}

pub(crate) fn winrust_version() -> String {
    winrust_common::install::installed_version().unwrap_or_else(|| "-".into())
}

pub(crate) fn winrust_autoupdate_on() -> Option<bool> {
    winrust_common::install::autoupdate_state()
}

pub(crate) fn set_winrust_autoupdate(on: bool) {
    run_winrust(if on { "autoupdate on" } else { "autoupdate off" });
}

pub(crate) fn winrust_notify_only_on() -> Option<bool> {
    winrust_common::install::self_exe().is_file().then(winrust_common::install::notify_only_enabled)
}

pub(crate) fn set_winrust_notify_only(on: bool) {
    run_winrust(if on { "autoupdate notify on" } else { "autoupdate notify off" });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filter_latest_version_accepts_only_valid_newer_or_unknown_cur() {
        assert_eq!(filter_latest_version(Some("v0.9.0".into()), Some("v0.8.9")).as_deref(), Some("v0.9.0"));
        assert_eq!(filter_latest_version(Some("0.10.0".into()), Some("0.9.9")).as_deref(), Some("0.10.0"));
        assert_eq!(filter_latest_version(Some("v0.8.9".into()), Some("v0.8.9")), None);
        assert_eq!(filter_latest_version(Some("v0.8.8".into()), Some("v0.8.9")), None);
        assert_eq!(filter_latest_version(Some("v0.9.0".into()), None).as_deref(), Some("v0.9.0"));
        assert_eq!(filter_latest_version(Some("0.9.0".into()), Some("-")).as_deref(), Some("0.9.0"));
        assert_eq!(filter_latest_version(None, Some("v0.8.9")), None);
    }

    #[test]
    fn filter_latest_version_rejects_malformed_and_injected_values() {
        for bad in [
            "",
            "v9.9.9 --lang=en",
            "--lang=en",
            " v0.9.0",
            "v0.9.0 ",
            "\"v0.9.0\"",
            "v0.9.0\0",
            "v0.9.0\n",
            "v+0.9.0",
            "arbitrary text",
        ] {
            assert_eq!(filter_latest_version(Some(bad.into()), Some("v0.8.9")), None, "installed Some: {bad:?}");
            assert_eq!(filter_latest_version(Some(bad.into()), None), None, "installed None: {bad:?}");
        }
    }
}

