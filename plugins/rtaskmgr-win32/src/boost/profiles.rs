use crate::sys;
use std::{fs, path::{Path, PathBuf}, ptr::null_mut, sync::Mutex};
use super::{Id, program_data};

static PROFILE_LOCK: Mutex<()> = Mutex::new(());

// ---------- профили ----------

/// (имя процесса, аргументы для запуска обратно; None — не запускать: помощник или пакетное приложение, оно встанет само)
type ProcSpec = (&'static str, Option<&'static str>);

const GAME_SVCS: &[&str] = &["wuauserv", "BITS", "DoSvc", "UsoSvc", "Spooler", "WSearch", "DiagTrack", "MapsBroker", "WerSvc"];
pub(super) const GAME_PROCS: &[ProcSpec] = &[
    ("onedrive.exe", Some("/background")),
    ("teams.exe", None),
    ("ms-teams.exe", None),
    ("dropbox.exe", Some("/systemstartup")),
    ("googledrivefs.exe", Some("")),
    ("phoneexperiencehost.exe", None),
    ("widgets.exe", None),
    ("adobecollabsync.exe", None),
    ("creative cloud.exe", None),
];
const WORK_SVCS: &[&str] = &["Steam Client Service", "XblAuthManager", "XblGameSave", "XboxNetApiSvc", "EABackgroundService", "EpicOnlineServices"];
pub(super) const WORK_PROCS: &[ProcSpec] = &[
    ("steam.exe", Some("-silent")),
    ("steamwebhelper.exe", None),
    ("epicgameslauncher.exe", Some("-silent")),
    ("epicwebhelper.exe", None),
    ("battle.net.exe", Some("")),
    ("eadesktop.exe", Some("")),
    ("upc.exe", Some("")),
    ("galaxyclient.exe", Some("")),
    ("overwolf.exe", None),
    ("xboxpcapp.exe", None),
    ("gamebar.exe", None),
    ("gamebarftserver.exe", None),
];

fn profile_file() -> PathBuf {
    program_data().join(r"WinRust\profile.txt")
}

/// Файл профиля: первая строка game/work, дальше `svc|<имя>` (остановлено нами) и `run|<команда>` (закрыто нами).
pub fn parse_profile(text: &str) -> Option<(Id, Vec<String>, Vec<String>)> {
    let mut lines = text.lines();
    let id = match lines.next()?.trim() {
        "game" => Id::Game,
        "work" => Id::Work,
        _ => return None,
    };
    let (mut svcs, mut runs) = (vec![], vec![]);
    for l in lines {
        if let Some(s) = l.strip_prefix("svc|") {
            svcs.push(s.to_string());
        } else if let Some(r) = l.strip_prefix("run|") {
            runs.push(r.to_string());
        }
    }
    Some((id, svcs, runs))
}

pub(super) fn profile_text(id: Id, svcs: &[&str], runs: &[String]) -> String {
    let mut text = format!("{}\n", id.key());
    for s in svcs {
        text += &format!("svc|{s}\n");
    }
    for r in runs {
        text += &format!("run|{r}\n");
    }
    text
}

/// profile.txt лежит в ProgramData, где файл может создать любой, а мы по нему запускаем службы и программы от админа:
/// верим только файлу, которым владеет администратор или SYSTEM (так создаёт его повышенный диспетчер).
pub(super) fn admin_owned(path: &Path) -> bool {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::{
        Foundation::LocalFree,
        Security::{Authorization::{GetNamedSecurityInfoW, SE_FILE_OBJECT}, IsWellKnownSid, OWNER_SECURITY_INFORMATION, PSECURITY_DESCRIPTOR, PSID, WinBuiltinAdministratorsSid, WinLocalSystemSid},
    };
    let p: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
    let (mut owner, mut sd): (PSID, PSECURITY_DESCRIPTOR) = (null_mut(), null_mut());
    if unsafe { GetNamedSecurityInfoW(p.as_ptr(), SE_FILE_OBJECT, OWNER_SECURITY_INFORMATION, &mut owner, null_mut(), null_mut(), null_mut(), &mut sd) } != 0 {
        return false;
    }
    let ok = unsafe { IsWellKnownSid(owner, WinBuiltinAdministratorsSid) != 0 || IsWellKnownSid(owner, WinLocalSystemSid) != 0 };
    unsafe { LocalFree(sd) };
    ok
}

fn read_profile_at(path: &Path, trusted: &impl Fn(&Path) -> bool) -> Option<(Id, Vec<String>, Vec<String>)> {
    if !trusted(path) {
        return None;
    }
    fs::read_to_string(path).ok().and_then(|t| parse_profile(&t))
}

fn read_profile() -> Option<(Id, Vec<String>, Vec<String>)> {
    read_profile_at(&profile_file(), &admin_owned)
}

fn write_profile(text: &str) -> Result<(), String> {
    let f = profile_file();
    // чужой файл перезаписывать нельзя: владелец остался бы прежним
    if f.exists() && !admin_owned(&f) {
        fs::remove_file(&f).map_err(|e| e.to_string())?;
    }
    // the undo list: written again while services are already stopped, so the old one must survive a failed write
    crate::store::replace(&f, text).map_err(|e| e.to_string())
}

pub(super) fn active_profile() -> Option<Id> {
    read_profile().map(|p| p.0)
}

/// Все процессы: (PID, имя в нижнем регистре, путь к exe).
pub(super) fn processes() -> Vec<(u32, String, Option<String>)> {
    use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};
    let Ok(mut s) = System::new() else { return vec![] };
    s.refresh_processes_specifics(ProcessesToUpdate::All, true, ProcessRefreshKind::nothing().with_exe(UpdateKind::Always));
    s.processes().iter().map(|(pid, p)| (pid.as_u32(), p.name().to_string_lossy().to_lowercase(), p.exe().map(|e| e.display().to_string()))).collect()
}

pub(super) fn pick_donors<'a>(procs: impl IntoIterator<Item = (u32, &'a str)>) -> Vec<u32> {
    let mut sihost = vec![];
    let mut explorer = vec![];
    for (pid, name) in procs {
        if name.eq_ignore_ascii_case("sihost.exe") {
            sihost.push(pid);
        } else if name.eq_ignore_ascii_case("explorer.exe") {
            explorer.push(pid);
        }
    }
    sihost.extend(explorer);
    sihost
}

/// Доноры токена без повышения для возврата приложений: сначала sihost.exe, затем explorer.exe.
pub(super) fn donor_pids() -> Vec<u32> {
    let procs = processes();
    pick_donors(procs.iter().map(|(pid, name, _)| (*pid, name.as_str())))
}

pub(super) fn profile_on(id: Id, donors: &[u32]) -> Result<String, String> {
    let _guard = PROFILE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    if active_profile().is_some() {
        profile_off_inner(donors)?;
    }
    let (svcs, procs) = if id == Id::Game { (GAME_SVCS, GAME_PROCS) } else { (WORK_SVCS, WORK_PROCS) };
    let running: Vec<String> = sys::services().into_iter().filter(|s| s.running).map(|s| s.name).collect();
    let svcs: Vec<&str> = svcs.iter().copied().filter(|s| running.iter().any(|r| r.eq_ignore_ascii_case(s))).collect();
    // (pid, команда для запуска обратно)
    let targets: Vec<(u32, Option<String>)> = processes()
        .into_iter()
        .filter_map(|(pid, name, exe)| {
            let (_, again) = procs.iter().find(|p| p.0 == name)?;
            let cmd = again.zip(exe).map(|(args, exe)| if args.is_empty() { format!("\"{exe}\"") } else { format!("\"{exe}\" {args}") });
            Some((pid, cmd))
        })
        .collect();
    let add = |runs: &mut Vec<String>, cmd: &String| {
        if !runs.contains(cmd) {
            runs.push(cmd.clone());
        }
    };
    // файл отмены — до изменений: не записался (или нас прервали), значит, ничего не тронуто без следа
    let mut runs: Vec<String> = vec![];
    targets.iter().filter_map(|t| t.1.as_ref()).for_each(|c| add(&mut runs, c));
    write_profile(&profile_text(id, &svcs, &runs))?;
    let stopped: Vec<&str> = svcs.into_iter().filter(|s| sys::service_ctl(s, false).is_ok()).collect();
    let mut closed = 0;
    runs.clear();
    for (pid, cmd) in &targets {
        if sys::kill(*pid) {
            closed += 1;
            if let Some(c) = cmd {
                add(&mut runs, c);
            }
        }
    }
    write_profile(&profile_text(id, &stopped, &runs))?;
    let stopped = stopped.len();
    Ok(tf!("остановлено служб: {stopped}, закрыто процессов: {closed}", "{stopped} services stopped, {closed} processes closed", ar: "أُوقفت {stopped} من الخدمات، وأُغلقت {closed} من العمليات", ja: "{stopped} 個のサービスを停止、{closed} 個のプロセスを終了しました", pt: "{stopped} serviços parados, {closed} processos fechados", zh: "已停止 {stopped} 个服务，关闭 {closed} 个进程", es: "{stopped} servicios detenidos, {closed} procesos cerrados", de: "{stopped} Dienste beendet, {closed} Prozesse geschlossen", fr: "{stopped} services arrêtés, {closed} processus fermés", tr: "{stopped} hizmet durduruldu, {closed} işlem kapatıldı", tw: "已停止 {stopped} 項服務，關閉 {closed} 個處理程序", uk: "зупинено служб: {stopped}, закрито процесів: {closed}", pl: "zatrzymane usługi: {stopped}, zamknięte procesy: {closed}"))
}

fn launch_app(donors: &[u32], cmd: &str) -> bool {
    if sys::run_unelevated(donors, cmd) {
        return true;
    }
    // без донора: программа запускается с обычными правами, но без аргументов
    cmd.strip_prefix('"').and_then(|x| x.split('"').next()).is_some_and(winrust_common::launch::program)
}

pub(super) fn profile_off_with(
    path: &Path,
    trusted: impl Fn(&Path) -> bool,
    mut start_svc: impl FnMut(&str) -> Result<(), u32>,
    mut start_app: impl FnMut(&str) -> bool,
) -> Result<String, String> {
    use windows_sys::Win32::Foundation::ERROR_SERVICE_ALREADY_RUNNING;
    let Some((id, svcs, runs)) = read_profile_at(path, &trusted) else {
        return Ok(t!("профиль не был включён", "no profile was on", ar: "لم يكن أي ملف تعريف قيد التشغيل", ja: "オンのプロファイルはありませんでした", pt: "nenhum perfil estava ligado", zh: "当时没有启用任何配置", es: "no había ningún perfil activo", de: "kein Profil war aktiv", fr: "aucun profil n’était activé", tr: "açık profil yoktu", tw: "目前未啟用任何設定檔", uk: "жоден профіль не був увімкнений", pl: "żaden profil nie był włączony").into());
    };
    let mut started = 0usize;
    let mut failed_svcs: Vec<&str> = vec![];
    for s in &svcs {
        match start_svc(s) {
            Ok(()) => started += 1,
            Err(code) if code == ERROR_SERVICE_ALREADY_RUNNING => {}
            Err(_) => failed_svcs.push(s.as_str()),
        }
    }
    let mut launched = 0usize;
    let mut failed_runs: Vec<String> = vec![];
    for r in &runs {
        if start_app(r) {
            launched += 1;
        } else {
            failed_runs.push(r.clone());
        }
    }
    if !failed_svcs.is_empty() || !failed_runs.is_empty() {
        let remain = profile_text(id, &failed_svcs, &failed_runs);
        crate::store::replace(path, &remain).map_err(|e| e.to_string())?;
        let (fs, fa) = (failed_svcs.len(), failed_runs.len());
        return Err(tf!("не удалось запустить служб: {fs}, программ: {fa} (оставлены для повтора)", "failed to start {fs} services and {fa} programs (kept to retry)", ar: "تعذر تشغيل {fs} من الخدمات و{fa} من البرامج (تم الاحتفاظ بها لإعادة المحاولة)", ja: "{fs} 個のサービスと {fa} 個のプログラムを再起動できませんでした (再試行のため保持)", pt: "falha ao iniciar {fs} serviços e {fa} programas (mantidos para tentar de novo)", zh: "{fs} 个服务和 {fa} 个程序未能重新启动（已保留以便重试）", es: "no se pudieron iniciar {fs} servicios y {fa} programas (se conservan para reintentar)", de: "{fs} Dienste und {fa} Programme konnten nicht gestartet werden (für erneuten Versuch behalten)", fr: "impossible de démarrer {fs} services et {fa} programmes (conservés pour réessayer)", tr: "{fs} hizmet ve {fa} program başlatılamadı (yeniden denemek için saklandı)", tw: "{fs} 項服務與 {fa} 個程式無法重新啟動（已保留以便重試）", uk: "не вдалося запустити служб: {fs}, програм: {fa} (залишено для повтору)", pl: "nie udało się uruchomić usług: {fs} i programów: {fa} (zachowano do ponowienia)"));
    }
    fs::remove_file(path).map_err(|e| e.to_string())?;
    Ok(tf!("запущено служб: {started}, программ: {launched}", "{started} services and {launched} programs started again", ar: "أُعيد تشغيل {started} من الخدمات و{launched} من البرامج", ja: "{started} 個のサービスと {launched} 個のプログラムを再び起動しました", pt: "{started} serviços e {launched} programas iniciados de novo", zh: "已重新启动 {started} 个服务和 {launched} 个程序", es: "{started} servicios y {launched} programas iniciados de nuevo", de: "{started} Dienste und {launched} Programme wieder gestartet", fr: "{started} services et {launched} programmes redémarrés", tr: "{started} hizmet ve {launched} program yeniden başlatıldı", tw: "已重新啟動 {started} 項服務與 {launched} 個程式", uk: "запущено служб: {started}, програм: {launched}", pl: "ponownie uruchomiono usługi: {started} i programy: {launched}"))
}

fn profile_off_inner(donors: &[u32]) -> Result<String, String> {
    profile_off_with(&profile_file(), admin_owned, |s| sys::service_ctl(s, true), |r| launch_app(donors, r))
}

pub(super) fn profile_off(donors: &[u32]) -> Result<String, String> {
    let _guard = PROFILE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    profile_off_inner(donors)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("rtaskmgr-boost-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn profile_off_with_deletes_file_when_all_restore() {
        let dir = temp_dir("all-ok");
        let f = dir.join("profile.txt");
        let runs = vec![
            r#""C:\Users\a\OneDrive.exe" /background"#.to_string(),
            r#""C:\Users\a\Dropbox.exe" /systemstartup"#.to_string(),
        ];
        fs::write(&f, profile_text(Id::Game, &["wuauserv", "BITS"], &runs)).unwrap();
        let (mut svcs_seen, mut apps_seen) = (vec![], vec![]);
        let res = profile_off_with(
            &f,
            |_| true,
            |s| { svcs_seen.push(s.to_string()); Ok(()) },
            |r| { apps_seen.push(r.to_string()); true },
        );
        assert!(res.is_ok(), "unexpected err: {res:?}");
        assert_eq!(svcs_seen, ["wuauserv", "BITS"]);
        assert_eq!(apps_seen, runs);
        assert!(!f.exists(), "profile file must be deleted after clean restore");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn profile_off_with_keeps_only_failed_items_and_deletes_on_retry() {
        let dir = temp_dir("partial");
        let f = dir.join("profile.txt");
        let runs = vec![
            r#""C:\Steam\steam.exe" -silent"#.to_string(),
            r#""C:\Epic\EpicGamesLauncher.exe" -silent"#.to_string(),
        ];
        fs::write(&f, profile_text(Id::Work, &["Steam Client Service", "XblAuthManager"], &runs)).unwrap();

        let err = profile_off_with(
            &f,
            |_| true,
            |s| if s == "XblAuthManager" { Err(1061) } else { Ok(()) },
            |r| !r.contains("EpicGamesLauncher"),
        )
        .unwrap_err();
        assert!(err.contains("1"), "error should describe remaining items: {err}");
        assert!(f.exists(), "profile file must stay when restores fail");
        let saved = fs::read_to_string(&f).unwrap();
        assert_eq!(
            parse_profile(&saved),
            Some((Id::Work, vec!["XblAuthManager".into()], vec![runs[1].clone()])),
            "only failed service and app must remain under the original profile Id",
        );

        let (mut retry_svcs, mut retry_apps) = (vec![], vec![]);
        let ok = profile_off_with(
            &f,
            |_| true,
            |s| { retry_svcs.push(s.to_string()); Ok(()) },
            |r| { retry_apps.push(r.to_string()); true },
        );
        assert!(ok.is_ok(), "retry should succeed: {ok:?}");
        assert_eq!(retry_svcs, ["XblAuthManager"]);
        assert_eq!(retry_apps, [runs[1].clone()]);
        assert!(!f.exists(), "profile file must be removed once retry succeeds");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn profile_off_with_treats_already_running_service_as_restored() {
        use windows_sys::Win32::Foundation::ERROR_SERVICE_ALREADY_RUNNING;
        let dir = temp_dir("already-running");
        let f = dir.join("profile.txt");
        fs::write(&f, profile_text(Id::Game, &["wuauserv", "BITS"], &[])).unwrap();
        let res = profile_off_with(
            &f,
            |_| true,
            |s| if s == "wuauserv" { Err(ERROR_SERVICE_ALREADY_RUNNING) } else { Ok(()) },
            |_| true,
        );
        assert!(res.is_ok(), "already running service should not block profile removal: {res:?}");
        assert!(!f.exists());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn profile_off_with_ignores_untrusted_file() {
        let dir = temp_dir("untrusted");
        let f = dir.join("profile.txt");
        fs::write(&f, profile_text(Id::Game, &["wuauserv"], &[])).unwrap();
        let (mut svc_called, mut app_called) = (false, false);
        let res = profile_off_with(
            &f,
            |_| false,
            |_| { svc_called = true; Ok(()) },
            |_| { app_called = true; true },
        );
        assert!(res.is_ok());
        assert!(!svc_called && !app_called);
        assert!(f.exists());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn pick_donors_prefers_sihost_over_explorer() {
        let procs = [
            (10, "svchost.exe"),
            (20, "Explorer.EXE"),
            (30, "SIHOST.exe"),
            (40, "notepad.exe"),
            (50, "sihost.exe"),
            (60, "explorer.exe"),
        ];
        assert_eq!(pick_donors(procs), vec![30, 50, 20, 60]);
    }
}

