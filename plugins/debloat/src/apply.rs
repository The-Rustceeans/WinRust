use crate::catalog::{BLOCK, DEF_PROCS, Group, HOSTS_BEGIN, UPD_TASKS, WINGET_TASK, regs, services, upd_services};
use crate::probe::{
    Val, defender_exclusions, defender_paths, has_winget, hosts_block, hosts_path, ps, psq,
    read_hosts, reg_set, reg_val, run, start_mode, task_enabled, undo_path,
    tasks, write_hosts,
};
use std::{
    env,
    fs::{self, File, OpenOptions},
    io::{self, Write},
    path::PathBuf,
};
use winrust_common::{
    t, tf,
    tweaks::{TELEMETRY_TASKS, bg_regs, ntfs_regs, vbs_regs},
};

pub(crate) fn plan(g: Group) {
    println!("{}", t!("Пробный запуск: ничего не изменяется. Добавьте --apply (нужны права администратора), чтобы применить, или --undo, чтобы откатить.\n", "Dry run: nothing is changed. Add --apply (admin) to do it, --undo to revert.\n", ar: "تشغيل تجريبي: لا يتغير شيء. أضف --apply (مسؤول) للتنفيذ، و--undo للتراجع.\n", ja: "ドライ ラン: 何も変更されません。--apply (管理者) で適用、--undo で元に戻します。\n", pt: "Simulação: nada é alterado. Adicione --apply (admin) para aplicar ou --undo para reverter.\n", zh: "试运行：不会更改任何内容。加上 --apply（管理员）即可应用，--undo 则回滚。\n", es: "Simulación: no se cambia nada. Agrega --apply (administrador) para hacerlo, --undo para revertirlo.\n", de: "Testlauf: Es wird nichts geändert. Mit --apply (Administrator) ausführen, mit --undo zurücksetzen.\n", fr: "Simulation : aucune modification. Ajoutez --apply (administrateur) pour appliquer, --undo pour annuler.\n", tr: "Deneme: hiçbir şey değişmez. Uygulamak için --apply (yönetici), geri almak için --undo ekle.\n", tw: "模擬執行：不會變更任何項目。請加上 --apply（系統管理員）以套用，或加上 --undo 以還原。\n", uk: "Пробний запуск: нічого не змінюється. Додайте --apply (адміністратор), щоб застосувати, або --undo, щоб скасувати.\n", pl: "Próba na sucho: nic nie zostanie zmienione. Dodaj --apply (administrator), aby wykonać, lub --undo, aby cofnąć.\n"));
    let (svcs, regs): (Vec<(&str, &str)>, Vec<(&str, &str, u32, &str)>) = match g {
        Group::Base => (services(), regs()),
        Group::Updaters => (upd_services(), vec![]),
        Group::Ntfs => (vec![], ntfs_regs()),
        Group::Background => (vec![], bg_regs()),
        Group::Vbs => (vec![], vbs_regs()),
        _ => (vec![], vec![]),
    };
    for (svc, why) in svcs {
        match start_mode(svc) {
            None => println!("{}", tf!("  служба {0:<18} отсутствует", "  service {0:<18} not present", ar: "  خدمة {0:<18} غير موجودة", ja: "  サービス {0:<18} が見つかりません", pt: "  serviço {0:<18} não existe", zh: "  服务 {0:<18} 不存在", es: "  servicio {0:<18} no existe", de: "  Dienst     {0:<18} nicht vorhanden", fr: "  service {0 :<18} absent", tr: "  hizmet {0:<18} mevcut değil", tw: "  服務    {0:<18} 不存在", uk: "  служба {0:<18} відсутня", pl: "  usługa  {0:<18} nie istnieje", svc)),
            Some("disabled") => println!("{}", tf!("  служба {0:<18} уже отключена", "  service {0:<18} already disabled", ar: "  خدمة {0:<18} معطّلة بالفعل", ja: "  サービス {0:<18} はすでに無効です", pt: "  serviço {0:<18} já está desativado", zh: "  服务 {0:<18} 已禁用", es: "  servicio {0:<18} ya deshabilitado", de: "  Dienst     {0:<18} bereits deaktiviert", fr: "  service {0 :<18} déjà désactivé", tr: "  hizmet {0:<18} zaten kapalı", tw: "  服務    {0:<18} 已停用", uk: "  служба {0:<18} уже вимкнена", pl: "  usługa  {0:<18} już wyłączona", svc)),
            Some(m) => println!("{}", tf!("  служба {0:<18} {1} -> disabled   ({2})", "  service {0:<18} {1} -> disabled   ({2})", ar: "  خدمة {0:<18} {1} -> معطّلة   ({2})", ja: "  サービス {0:<18} {1} -> disabled   ({2})", pt: "  serviço {0:<18} {1} -> disabled   ({2})", zh: "  服务 {0:<18} {1} -> disabled   ({2})", es: "  servicio {0:<18} {1} -> deshabilitado   ({2})", de: "  Dienst     {0:<18} {1} -> disabled   ({2})", fr: "  service {0 :<18} {1} -> désactivé   ({2})", tr: "  hizmet {0:<18} {1} -> kapalı   ({2})", tw: "  服務    {0:<18} {1} -> disabled   ({2})", uk: "  служба {0:<18} {1} -> вимкнено   ({2})", pl: "  usługa  {0:<18} {1} -> wyłączona   ({2})", svc, m, why)),
        }
    }
    for (key, value, data, why) in regs {
        let state = match reg_val(key, value) {
            Val::Dword(d) if d == data => t!("уже установлено", "already set", ar: "مضبوطة بالفعل", ja: "設定済み", pt: "já definido", zh: "已设置", es: "ya establecido", de: "bereits gesetzt", fr: "déjà configuré", tr: "zaten ayarlı", tw: "已設定", uk: "уже встановлено", pl: "już ustawione").to_string(),
            Val::Dword(d) => tf!("{d} -> {data}", "{d} -> {data}", ar: "{d} -> {data}", ja: "{d} -> {data}", pt: "{d} -> {data}", zh: "{d} -> {data}", es: "{d} -> {data}", tw: "{d} -> {data}", uk: "{d} -> {data}", pl: "{d} -> {data}"),
            Val::Missing => tf!("(нет) -> {data}", "(none) -> {data}", ar: "(لا شيء) -> {data}", ja: "(なし) -> {data}", pt: "(nenhum) -> {data}", zh: "（无） -> {data}", es: "(nada) -> {data}", de: "(keine) -> {data}", fr: "(aucun) -> {data}", tr: "(yok) -> {data}", tw: "（無） -> {data}", uk: "(немає) -> {data}", pl: "(brak) -> {data}"),
            Val::Other => t!("не DWORD, не трогаем", "not a DWORD, left alone", ar: "ليست DWORD، تُركت كما هي", ja: "DWORD ではないため変更しません", pt: "não é DWORD, mantido", zh: "不是 DWORD，保持不变", es: "no es un DWORD, se deja como está", de: "kein DWORD, bleibt unverändert", fr: "n’est pas un DWORD, laissé inchangé", tr: "DWORD değil, dokunulmadı", tw: "非 DWORD 類型，保持不變", uk: "не DWORD, не чіпаємо", pl: "to nie DWORD, pozostawiono bez zmian").into(),
        };
        println!("{}", tf!("  политика  {0:<34} {1}   ({2})", "  policy  {0:<34} {1}   ({2})", ar: "  سياسة  {0:<34} {1}   ({2})", ja: "  ポリシー  {0:<34} {1}   ({2})", pt: "  política  {0:<34} {1}   ({2})", zh: "  策略    {0:<34} {1}   ({2})", es: "  directiva {0:<34} {1}   ({2})", de: "  Richtlinie {0:<34} {1}   ({2})", fr: "  stratégie  {0 :<34} {1}   ({2})", tr: "  ilke    {0:<34} {1}   ({2})", tw: "  原則    {0:<34} {1}   ({2})", uk: "  політика  {0:<34} {1}   ({2})", pl: "  zasada  {0:<34} {1}   ({2})", value, state, why));
    }
    let list = match g {
        Group::Base => tasks(TELEMETRY_TASKS),
        Group::Updaters => tasks(UPD_TASKS),
        _ => vec![],
    };
    for t in list {
        println!("{}", tf!("  задача  {0}   -> disabled", "  task    {0}   -> disabled", ar: "  مهمة    {0}   -> معطّلة", ja: "  タスク  {0}   -> disabled", pt: "  tarefa  {0}   -> disabled", zh: "  任务    {0}   -> disabled", es: "  tarea   {0}   -> deshabilitada", de: "  Aufgabe    {0}   -> disabled", fr: "  tâche    {0}   -> désactivée", tr: "  görev   {0}   -> kapalı", tw: "  工作    {0}   -> disabled", uk: "  завдання  {0}   -> вимкнено", pl: "  zadanie {0}   -> wyłączone", t));
    }
    match g {
        Group::Updaters => {
            let winget = if has_winget() {
                t!("еженедельно winget upgrade --all", "weekly winget upgrade --all", ar: "winget upgrade --all أسبوعيًا", ja: "毎週 winget upgrade --all", pt: "semanalmente winget upgrade --all", zh: "每周 winget upgrade --all", es: "winget upgrade --all semanal", de: "wöchentlich winget upgrade --all", fr: "mise à jour hebdomadaire avec winget upgrade --all", tr: "haftalık winget upgrade --all", tw: "每週執行 winget upgrade --all", uk: "щотижнево winget upgrade --all", pl: "cotygodniowe winget upgrade --all")
            } else {
                t!("пропущено: winget не установлен", "skipped: winget is not installed", ar: "تم التخطي: winget غير مثبت", ja: "スキップ: winget がインストールされていません", pt: "ignorado: o winget não está instalado", zh: "跳过：未安装 winget", es: "omitido: winget no está instalado", de: "übersprungen: winget ist nicht installiert", fr: "ignoré : winget n’est pas installé", tr: "atlandı: winget yüklü değil", tw: "已略過：未安裝 winget", uk: "пропущено: winget не встановлено", pl: "pominięto: winget nie jest zainstalowany")
            };
            println!("{}", tf!("  задача  {0}   {1}", "  task    {0}   {1}", ar: "  مهمة    {0}   {1}", ja: "  タスク  {0}   {1}", pt: "  tarefa  {0}   {1}", zh: "  任务    {0}   {1}", es: "  tarea   {0}   {1}", de: "  Aufgabe    {0}   {1}", fr: "  tâche    {0}   {1}", tr: "  görev   {0}   {1}", tw: "  工作    {0}   {1}", uk: "  завдання  {0}   {1}", pl: "  zadanie {0}   {1}", WINGET_TASK, winget));
        }
        Group::Defender => {
            for p in defender_paths() {
                println!("{}", tf!("  исключить {0}", "  exclude {0}", ar: "  استثناء {0}", ja: "  除外 {0}", pt: "  excluir {0}", zh: "  排除 {0}", es: "  excluir {0}", de: "  Ausschluss {0}", fr: "  exclusion {0}", tr: "  istisna {0}", tw: "  排除 {0}", uk: "  виключити {0}", pl: "  wyklucz {0}", p));
            }
            for p in DEF_PROCS {
                println!("{}", tf!("  исключить процесс {0}", "  exclude process {0}", ar: "  استثناء العملية {0}", ja: "  除外プロセス {0}", pt: "  excluir processo {0}", zh: "  排除进程 {0}", es: "  excluir proceso {0}", de: "  Ausschluss Prozess {0}", fr: "  exclusion du processus {0}", tr: "  işlem istisnası {0}", tw: "  排除處理程序 {0}", uk: "  виключити процес {0}", pl: "  wyklucz proces {0}", p));
            }
        }
        Group::Dns => println!("{}", tf!("  hosts   {0} рекламных и следящих доменов -> 0.0.0.0", "  hosts   {0} ad/tracker domains -> 0.0.0.0", ar: "  hosts   {0} نطاق إعلانات/تتبع -> 0.0.0.0", ja: "  hosts   {0} 個の広告・トラッカー ドメイン -> 0.0.0.0", pt: "  hosts   {0} domínios de anúncios e rastreadores -> 0.0.0.0", zh: "  hosts   {0} 个广告和跟踪域名 -> 0.0.0.0", es: "  hosts   {0} dominios de anuncios/rastreo -> 0.0.0.0", de: "  hosts      {0} Werbe-/Tracker-Domains -> 0.0.0.0", fr: "  hosts   {0} domaines publicitaires/de suivi -> 0.0.0.0", tr: "  hosts   {0} reklam/izleyici alan adı -> 0.0.0.0", tw: "  hosts   {0} 個廣告與追蹤網域 -> 0.0.0.0", uk: "  hosts   {0} рекламних і стежних доменів -> 0.0.0.0", pl: "  hosts   {0} domen reklam i śledzenia -> 0.0.0.0", BLOCK.len())),
        _ => {}
    }
}

struct Log(File, PathBuf);

impl Log {
    fn line(&mut self, s: &str) -> Result<(), String> {
        writeln!(self.0, "{s}").and_then(|_| self.0.flush()).map_err(|e| e.to_string())
    }

    fn len(&self) -> u64 {
        self.0.metadata().map_or(0, |m| m.len())
    }

    /// Takes back the lines after `len`: what they undo did not happen. An empty undo file is removed at the end, so the
    /// group does not show as applied.
    fn cut(&self, len: u64) {
        let _ = OpenOptions::new().write(true).open(&self.1).and_then(|f| f.set_len(len));
    }

    /// Logs an undo entry before `op` runs, and rolls it back if `op` returns `false`.
    fn record(&mut self, entry: &str, op: impl FnOnce() -> bool) -> Result<bool, String> {
        let before = self.len();
        self.line(entry)?;
        let ok = op();
        if !ok { self.cut(before); }
        Ok(ok)
    }
}

/// The left-margin marker of an apply line: six columns in every language, so the text after it starts in the same column.
fn done(ok: bool) -> &'static str {
    if ok {
        t!("готово", "done  ", ar: "تم  ", ja: "完了  ", pt: "pronto", zh: "完成  ", es: "listo", de: "fertig  ", fr: "terminé  ", tr: "tamamlandı  ", tw: "完成  ", uk: "готово  ", pl: "gotowe  ")
    } else {
        t!("ОШИБКА", "FAILED", ar: "فشل", ja: "失敗  ", pt: "FALHOU", zh: "失败  ", es: "FALLÓ", de: "FEHLER", fr: "ÉCHEC", tr: "BAŞARISIZ", tw: "失敗", uk: "ПОМИЛКА", pl: "BŁĄD")
    }
}

fn apply_services(list: &[(&str, &str)], log: &mut Log) -> Result<u32, String> {
    apply_services_with(list, log, start_mode, winrust_common::svc::set_start, winrust_common::svc::stop)
}

fn apply_services_with(list: &[(&str, &str)], log: &mut Log, mut query: impl FnMut(&str) -> Option<&'static str>, mut set_start: impl FnMut(&str, &str) -> bool, mut stop: impl FnMut(&str) -> bool) -> Result<u32, String> {
    let mut failed = 0;
    for (svc, _) in list {
        match query(svc) {
            None => println!("{}", tf!("пропуск {0}: не найдена", "skip   {0}: not present", ar: "تخطي   {0}: غير موجودة", ja: "スキップ {0}: 見つかりません", pt: "ignorar {0}: não existe", zh: "跳过   {0}：不存在", es: "omite  {0}: no existe", de: "überspr. {0}: nicht vorhanden", fr: "ignoré   {0} : absent", tr: "atla   {0}: mevcut değil", tw: "略過   {0}：不存在", uk: "пропуск {0}: не знайдено", pl: "pominięto {0}: nie istnieje", svc)),
            Some("disabled") => println!("{}", tf!("пропуск {0}: уже отключена", "skip   {0}: already disabled", ar: "تخطي   {0}: معطّلة بالفعل", ja: "スキップ {0}: すでに無効です", pt: "ignorar {0}: já está desativado", zh: "跳过   {0}：已禁用", es: "omite  {0}: ya deshabilitado", de: "überspr. {0}: bereits deaktiviert", fr: "ignoré   {0} : déjà désactivé", tr: "atla   {0}: zaten kapalı", tw: "略過   {0}：已停用", uk: "пропуск {0}: уже вимкнено", pl: "pominięto {0}: już wyłączone", svc)),
            Some(mode) => {
                let ok = log.record(&format!("svc|{svc}|{mode}"), || set_start(svc, "disabled"))?;
                if ok { stop(svc); }
                failed += !ok as u32;
                println!("{}", tf!("{0}  {1}: {2} -> disabled", "{0}  {1}: {2} -> disabled", ar: "{0}  {1}: {2} -> معطّلة", ja: "{0}  {1}: {2} -> disabled", pt: "{0}  {1}: {2} -> disabled", zh: "{0}  {1}: {2} -> disabled", es: "{0}  {1}: {2} -> deshabilitado", fr: "{0}  {1} : {2} -> désactivé", tr: "{0}  {1}: {2} -> kapalı", tw: "{0}  {1}：{2} -> disabled", uk: "{0}  {1}: {2} -> вимкнено", pl: "{0}  {1}: {2} -> wyłączone", done(ok), svc, mode));
            }
        }
    }
    Ok(failed)
}

fn apply_regs(list: &[(&str, &str, u32, &str)], log: &mut Log) -> Result<u32, String> {
    let mut failed = 0;
    for (key, value, data, _) in list {
        let old = match reg_val(key, value) {
            Val::Dword(d) if d == *data => {
                println!("{}", tf!("пропуск {value}: уже {data}", "skip   {value}: already {data}", ar: "تخطي   {value}: بالفعل {data}", ja: "スキップ {value}: すでに {data}", pt: "ignorar {value}: já é {data}", zh: "跳过   {value}：已经是 {data}", es: "omite  {value}: ya es {data}", de: "überspr. {value}: bereits {data}", fr: "ignoré   {value} : déjà {data}", tr: "atla   {value}: zaten {data}", tw: "略過   {value}：已經是 {data}", uk: "пропуск {value}: уже {data}", pl: "pominięto {value}: już ma wartość {data}"));
                continue;
            }
            Val::Other => {
                println!("{}", tf!("пропуск {value}: не DWORD, не трогаем", "skip   {value}: not a DWORD, left alone", ar: "تخطي   {value}: ليست DWORD، تُركت كما هي", ja: "スキップ {value}: DWORD ではないため変更しません", pt: "ignorar {value}: não é DWORD, mantido", zh: "跳过   {value}：不是 DWORD，保持不变", es: "omite  {value}: no es un DWORD, se deja como está", de: "überspr. {value}: kein DWORD, bleibt unverändert", fr: "ignoré   {value} : n’est pas un DWORD, laissé inchangé", tr: "atla   {value}: DWORD değil, dokunulmadı", tw: "略過   {value}：非 DWORD 類型，保持不變", uk: "пропуск {value}: не DWORD, не чіпаємо", pl: "pominięto {value}: to nie DWORD, pozostawiono bez zmian"));
                continue;
            }
            Val::Dword(d) => d.to_string(),
            Val::Missing => "-".into(),
        };
        let ok = log.record(&format!("reg|{key}|{value}|{old}"), || reg_set(key, value, *data))?;
        failed += !ok as u32;
        println!("{}", tf!("{0}  {value} = {data}", "{0}  {value} = {data}", ar: "{0}  {value} = {data}", ja: "{0}  {value} = {data}", pt: "{0}  {value} = {data}", zh: "{0}  {value} = {data}", es: "{0}  {value} = {data}", tw: "{0}  {value} = {data}", uk: "{0}  {value} = {data}", pl: "{0}  {value} = {data}", done(ok)));
    }
    Ok(failed)
}

fn apply_tasks(list: &[&str], log: &mut Log) -> Result<u32, String> {
    let mut failed = 0;
    for t in tasks(list) {
        if task_enabled(&t) != Some(true) {
            println!("{}", tf!("пропуск {t}: уже отключена", "skip   {t}: already disabled", ar: "تخطي   {t}: معطّلة بالفعل", ja: "スキップ {t}: すでに無効です", pt: "ignorar {t}: já está desativada", zh: "跳过   {t}：已禁用", es: "omite  {t}: ya deshabilitada", de: "überspr. {t}: bereits deaktiviert", fr: "ignoré   {t} : déjà désactivée", tr: "atla   {t}: zaten kapalı", tw: "略過   {t}：已停用", uk: "пропуск {t}: уже вимкнено", pl: "pominięto {t}: już wyłączone"));
            continue;
        }
        let ok = log.record(&format!("task|{t}"), || run("schtasks.exe", &["/change", "/tn", &t, "/disable"]).0)?;
        failed += !ok as u32;
        println!("{}", tf!("{0}  {t}: отключена", "{0}  {t}: disabled", ar: "{0}  {t}: معطّلة", ja: "{0}  {t}: 無効にしました", pt: "{0}  {t}: desativada", zh: "{0}  {t}：已禁用", es: "{0}  {t}: deshabilitada", de: "{0}  {t}: deaktiviert", fr: "{0}  {t} : désactivée", tr: "{0}  {t}: kapatıldı", tw: "{0}  {t}：已停用", uk: "{0}  {t}: вимкнено", pl: "{0}  {t}: wyłączone", done(ok)));
    }
    Ok(failed)
}

pub(crate) fn can_replace_updaters(winget_present: bool) -> Result<(), String> {
    if winget_present {
        Ok(())
    } else {
        Err(tf!("пропуск {WINGET_TASK}: winget не установлен (App Installer из Store); службы обновления не изменены", "skip   {WINGET_TASK}: winget is not installed (App Installer from the Store); updaters left enabled", ar: "تخطي   {WINGET_TASK}: winget غير مثبت (App Installer من المتجر)؛ تُركت أدوات التحديث مفعّلة", ja: "スキップ {WINGET_TASK}: winget がインストールされていません (Store のアプリ インストーラー)。更新サービスは変更されませんでした", pt: "ignorar {WINGET_TASK}: o winget não está instalado (Instalador de Aplicativos da Store); atualizadores mantidos ativos", zh: "跳过   {WINGET_TASK}：未安装 winget（商店里的应用安装程序）；更新服务保持启用", es: "omite  {WINGET_TASK}: winget no está instalado (Instalador de aplicación de la Store); actualizadores sin cambios", de: "überspr. {WINGET_TASK}: winget ist nicht installiert (App-Installer aus dem Store); Updater unverändert", fr: "ignoré   {WINGET_TASK} : winget n’est pas installé (Installeur d’applications du Store) ; services de mise à jour conservés", tr: "atla   {WINGET_TASK}: winget yüklü değil (Store'daki App Installer gerekir); güncelleyiciler değiştirilmedi", tw: "略過   {WINGET_TASK}：未安裝 winget（Microsoft Store 的應用程式安裝程式）；更新服務維持啟用", uk: "пропуск {WINGET_TASK}: winget не встановлено (App Installer із Store); служби оновлення залишено увімкненими", pl: "pominięto {WINGET_TASK}: winget nie jest zainstalowany (Instalator aplikacji ze Sklepu); aktualizatory pozostają włączone"))
    }
}

fn apply_updaters(log: &mut Log) -> Result<u32, String> {
    can_replace_updaters(has_winget())?;
    // our task first: without it the apps' own updaters have to stay on
    if task_enabled(WINGET_TASK).is_some() {
        println!("{}", tf!("пропуск {WINGET_TASK}: уже есть", "skip   {WINGET_TASK}: already there", ar: "تخطي   {WINGET_TASK}: موجودة بالفعل", ja: "スキップ {WINGET_TASK}: すでにあります", pt: "ignorar {WINGET_TASK}: já existe", zh: "跳过   {WINGET_TASK}：已存在", es: "omite  {WINGET_TASK}: ya existe", de: "überspr. {WINGET_TASK}: bereits vorhanden", fr: "ignoré   {WINGET_TASK} : déjà présent", tr: "atla   {WINGET_TASK}: zaten var", tw: "略過   {WINGET_TASK}：已存在", uk: "пропуск {WINGET_TASK}: уже є", pl: "pominięto {WINGET_TASK}: już istnieje"));
    } else {
        // as the signed-in user (winget is a per-user app), elevated so installers do not ask; no window (conhost --headless).
        // Nothing is looked up in folders the user can write (PATH, the WindowsApps alias, their PowerShell modules): a planted
        // winget.cmd there would run as administrator. winget.exe is taken from the installed package itself.
        let user = env::var(winrust_common::reg::SID_ENV).ok().filter(|s| winrust_common::reg::valid_sid(s)).map_or("([Security.Principal.WindowsIdentity]::GetCurrent().Name)".to_string(), |s| psq(&s));
        let system32 = format!(r"{}\System32", env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into()));
        let upgrade = r"$env:PSModulePath=$PSHOME+'\Modules'; $p=Get-AppxPackage Microsoft.DesktopAppInstaller | Where-Object {$_.PackageFamilyName -eq 'Microsoft.DesktopAppInstaller_8wekyb3d8bbwe'} | Select-Object -First 1; & ($p.InstallLocation+'\winget.exe') upgrade --all --silent --accept-source-agreements --accept-package-agreements --disable-interactivity";
        let conhost = psq(&format!(r"{system32}\conhost.exe"));
        let argument = psq(&format!(r#"--headless {system32}\WindowsPowerShell\v1.0\powershell.exe -NoProfile -NonInteractive -Command "{upgrade}""#));
        let dir = psq(&system32);
        let script = format!(
            "$a=New-ScheduledTaskAction -Execute {conhost} -WorkingDirectory {dir} -Argument {argument}; \
             $t=New-ScheduledTaskTrigger -Weekly -DaysOfWeek Sunday -At 12:00; \
             $s=New-ScheduledTaskSettingsSet -StartWhenAvailable -RunOnlyIfNetworkAvailable -AllowStartIfOnBatteries -ExecutionTimeLimit (New-TimeSpan -Hours 2); \
             $p=New-ScheduledTaskPrincipal -UserId {user} -LogonType Interactive -RunLevel Highest; \
             Register-ScheduledTask -TaskPath '\\WinRust\\' -TaskName 'Update apps' -Action $a -Trigger $t -Settings $s -Principal $p -Force -ErrorAction Stop | Out-Null"
        );
        let ok = log.record(&format!("newtask|{WINGET_TASK}"), || ps(&script).0)?;
        println!("{}", tf!("{0}  {WINGET_TASK}: еженедельно winget upgrade --all (в воскресенье в 12:00 или при следующем запуске)", "{0}  {WINGET_TASK}: weekly winget upgrade --all (Sunday 12:00, or at the next start)", ar: "{0}  {WINGET_TASK}: winget upgrade --all أسبوعيًا (الأحد 12:00، أو عند بدء التشغيل التالي)", ja: "{0}  {WINGET_TASK}: 毎週 winget upgrade --all (日曜 12:00、または次回起動時)", pt: "{0}  {WINGET_TASK}: winget upgrade --all semanalmente (domingo às 12:00 ou na próxima inicialização)", zh: "{0}  {WINGET_TASK}：每周 winget upgrade --all（周日 12:00，或下次启动时）", es: "{0}  {WINGET_TASK}: winget upgrade --all semanal (domingo 12:00, o en el próximo inicio)", de: "{0}  {WINGET_TASK}: wöchentlich winget upgrade --all (sonntags 12:00 Uhr oder beim nächsten Start)", fr: "{0}  {WINGET_TASK} : mise à jour hebdomadaire avec winget upgrade --all (dimanche à 12 :00, ou au prochain démarrage)", tr: "{0}  {WINGET_TASK}: haftalık winget upgrade --all (Pazar 12.00 veya sonraki açılışta)", tw: "{0}  {WINGET_TASK}：每週執行 winget upgrade --all（週日 12:00，或於下次啟動時）", uk: "{0}  {WINGET_TASK}: щотижнево winget upgrade --all (щонеділі о 12:00 або під час наступного запуску)", pl: "{0}  {WINGET_TASK}: cotygodniowe winget upgrade --all (niedziela 12:00 lub przy następnym uruchomieniu)", done(ok)));
        if !ok { return Ok(1); }
    }
    Ok(apply_services(&upd_services(), log)? + apply_tasks(UPD_TASKS, log)?)
}

fn apply_defender(log: &mut Log) -> Result<u32, String> {
    let have = defender_exclusions()?;
    let paths: Vec<String> = defender_paths().into_iter().filter(|p| !have.contains(&p.to_lowercase())).collect();
    let procs: Vec<&str> = DEF_PROCS.iter().copied().filter(|p| !have.contains(&p.to_lowercase())).collect();
    if paths.is_empty() && procs.is_empty() {
        println!("{}", t!("пропуск новых исключений нет", "skip   nothing new to exclude", ar: "تخطي   لا شيء جديد لاستثنائه", ja: "スキップ 新しく除外するものはありません", pt: "ignorar nada novo para excluir", zh: "跳过   没有新的排除项", es: "omite  nada nuevo que excluir", de: "überspr. keine neuen Ausschlüsse", fr: "ignoré   rien de nouveau à exclure", tr: "atla   yeni istisna yok", tw: "略過   沒有新的排除項目", uk: "пропуск: нових винятків немає", pl: "pominięto: brak nowych elementów do wykluczenia"));
        return Ok(0);
    }
    let before = log.len();
    for p in &paths {
        log.line(&format!("mpx|path|{p}"))?;
    }
    for p in &procs {
        log.line(&format!("mpx|proc|{p}"))?;
    }
    let list = |v: &[&str]| v.iter().map(|s| psq(s)).collect::<Vec<_>>().join(",");
    let mut cmd = "Add-MpPreference -ErrorAction Stop".to_string();
    if !paths.is_empty() {
        cmd += &format!(" -ExclusionPath {}", list(&paths.iter().map(String::as_str).collect::<Vec<_>>()));
    }
    if !procs.is_empty() {
        cmd += &format!(" -ExclusionProcess {}", list(&procs));
    }
    let ok = ps(&cmd).0;
    if !ok {
        let _ = ps(&cmd.replacen("Add-", "Remove-", 1)); // in case a part of them got in
        log.cut(before);
    }
    for p in paths.iter().map(String::as_str).chain(procs.iter().copied()) {
        println!("{}", tf!("{0}  исключить {1}", "{0}  exclude {1}", ar: "{0}  استثناء {1}", ja: "{0}  除外 {1}", pt: "{0}  excluir {1}", zh: "{0}  排除 {1}", es: "{0}  excluir {1}", de: "{0}  Ausschluss {1}", fr: "{0}  exclusion {1}", tr: "{0}  istisna {1}", tw: "{0}  排除 {1}", uk: "{0}  виключити {1}", pl: "{0}  wyklucz {1}", done(ok), p));
    }
    Ok(!ok as u32)
}

fn apply_dns(log: &mut Log) -> Result<u32, String> {
    let path = hosts_path();
    let text = match read_hosts(&path) {
        Ok(text) => text,
        Err(e) if e.kind() == io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(format!("{}: {e}", path.display())), // unreadable is not empty: writing would wipe it
    };
    if text.contains(HOSTS_BEGIN) {
        println!("{}", t!("пропуск hosts: блок уже на месте", "skip   hosts: the block is already there", ar: "تخطي   hosts: الكتلة موجودة بالفعل", ja: "スキップ hosts: ブロックはすでにあります", pt: "ignorar hosts: o bloco já está lá", zh: "跳过   hosts：该区块已存在", es: "omite  hosts: el bloque ya está", de: "überspr. hosts: Der Block ist bereits vorhanden", fr: "ignoré   hosts : le blocage est déjà en place", tr: "atla   hosts: engelleme zaten var", tw: "略過   hosts：封鎖區塊已存在", uk: "пропуск hosts: блок уже на місці", pl: "pominięto hosts: blok już istnieje"));
        return Ok(0);
    }
    log.line("hosts|block")?;
    let new = format!("{}\r\n\r\n{}", text.trim_end_matches(['\r', '\n']), hosts_block());
    let ok = write_hosts(&path, new.trim_start_matches(['\r', '\n'])).is_ok();
    if !ok && !read_hosts(&path).is_ok_and(|now| now.contains(HOSTS_BEGIN)) {
        let _ = fs::write(undo_path(Group::Dns), ""); // nothing was changed: `apply` removes an empty undo file
    }
    let _ = run("ipconfig.exe", &["/flushdns"]);
    println!("{}", tf!("{0}  hosts: заблокировано доменов: {1}", "{0}  hosts: {1} domains blocked", ar: "{0}  hosts: حُظر {1} نطاقًا", ja: "{0}  hosts: {1} 個のドメインをブロックしました", pt: "{0}  hosts: {1} domínios bloqueados", zh: "{0}  hosts：已拦截 {1} 个域名", es: "{0}  hosts: {1} dominios bloqueados", de: "{0}  hosts: {1} Domains blockiert", fr: "{0}  hosts : {1} domaines bloqués", tr: "{0}  hosts: {1} alan adı engellendi", tw: "{0}  hosts：已封鎖 {1} 個網域", uk: "{0}  hosts: заблоковано доменів: {1}", pl: "{0}  hosts: zablokowane domeny: {1}", done(ok), BLOCK.len()));
    Ok(!ok as u32)
}

pub(crate) fn apply(g: Group) -> Result<(), String> {
    let path = undo_path(g);
    let dir = path.parent().unwrap();
    // a junction put there by another user must not be followed (and re-permissioned below)
    if fs::symlink_metadata(dir).is_ok_and(|m| m.file_type().is_symlink()) {
        let _ = fs::remove_dir(dir);
    }
    fs::create_dir_all(dir).map_err(|e| tf!("не удалось создать {}: {e} (запустите от администратора)", "cannot create {}: {e} (run as admin)", ar: "تعذر إنشاء {}: {e} (شغّل كمسؤول)", ja: "{} を作成できません: {e} (管理者として実行してください)", pt: "não foi possível criar {}: {e} (execute como administrador)", zh: "无法创建 {}：{e}（请以管理员身份运行）", es: "no se puede crear {}: {e} (ejecuta como administrador)", de: "{} kann nicht erstellt werden: {e} (als Administrator ausführen)", fr: "impossible de créer {} : {e} (exécutez en tant qu’administrateur)", tr: "{} oluşturulamadı: {e} (yönetici olarak aç)", tw: "無法建立 {}：{e}（請以系統管理員身分執行）", uk: "не вдалося створити {}: {e} (запустіть від адміністратора)", pl: "nie można utworzyć {}: {e} (uruchom jako administrator)", dir.display()))?;
    // only administrators may write here: the undo files are replayed elevated
    let d = dir.display().to_string();
    let _ = run("icacls.exe", &[&d, "/setowner", "*S-1-5-32-544", "/Q"]);
    let _ = run("icacls.exe", &[&d, "/inheritance:r", "/grant:r", "*S-1-5-32-544:(OI)(CI)F", "*S-1-5-18:(OI)(CI)F", "*S-1-5-32-545:(OI)(CI)RX", "/Q"]);
    let f = OpenOptions::new().create(true).append(true).open(&path).map_err(|e| tf!("{}: {e}", "{}: {e}", ar: "{}: {e}", ja: "{}: {e}", pt: "{}: {e}", zh: "{}: {e}", es: "{}: {e}", fr: "{} : {e}", tw: "{}：{e}", uk: "{}: {e}", pl: "{}: {e}", path.display()))?;
    let mut log = Log(f, path.clone());
    let result = (|| Ok::<u32, String>(match g {
        Group::Base => {
            let failed = apply_services(&services(), &mut log)? + apply_regs(&regs(), &mut log)?;
            apply_tasks(TELEMETRY_TASKS, &mut log)?; // a task this Windows refuses to disable is printed, but must not fail the install
            failed
        }
        Group::Updaters => apply_updaters(&mut log)?,
        Group::Defender => apply_defender(&mut log)?,
        Group::Ntfs => apply_regs(&ntfs_regs(), &mut log)?,
        Group::Dns => apply_dns(&mut log)?,
        Group::Background => apply_regs(&bg_regs(), &mut log)?,
        Group::Vbs => apply_regs(&vbs_regs(), &mut log)?,
    }))();
    drop(log);
    // nothing was changed (all skipped, or an error before the first change): no undo file, so the group does not show as applied
    if fs::metadata(&path).is_ok_and(|m| m.len() == 0) {
        let _ = fs::remove_file(&path);
    }
    let failed = result?;
    println!("{}", tf!("\nИнформация для отмены сохранена в {}. Некоторые изменения вступят в силу после перезагрузки или выхода из учётной записи.", "\nUndo information saved to {}. Some changes need a reboot or sign-out.", ar: "\nحُفظت معلومات التراجع في {}. تحتاج بعض التغييرات إلى إعادة تشغيل أو تسجيل خروج.", ja: "\n元に戻す情報を {} に保存しました。一部の変更は再起動またはサインアウト後に有効になります。", pt: "\nInformações de desfazer salvas em {}. Algumas alterações exigem reiniciar ou sair da conta.", zh: "\n撤销信息已保存到 {}。部分更改需要重启或注销后生效。", es: "\nInformación para deshacer guardada en {}. Algunos cambios necesitan reiniciar o cerrar sesión.", de: "\nRückgängig-Informationen in {} gespeichert. Einige Änderungen erfordern einen Neustart oder eine Abmeldung.", fr: "\nInformations d’annulation enregistrées dans {}. Certaines modifications nécessitent un redémarrage ou une déconnexion.", tr: "\nGeri alma bilgisi {} konumuna kaydedildi. Bazı değişiklikler için yeniden başlatma veya oturumu kapatma gerekir.", tw: "\n還原資訊已儲存至 {}。部分變更需要重新啟動或登出後生效。", uk: "\nДані для скасування збережено у {}. Деякі зміни набудуть чинності після перезавантаження або виходу з облікового запису.", pl: "\nInformacje do cofnięcia zmian zapisano w {}. Niektóre zmiany wymagają ponownego uruchomienia lub wylogowania.", path.display()));
    if failed > 0 { Err(tf!("не удалось применить изменения: {failed} (запустите от администратора)", "{failed} change(s) failed (run as administrator)", ar: "فشل {failed} تغيير(ات) (شغّل كمسؤول)", ja: "{failed} 件の変更に失敗しました (管理者として実行してください)", pt: "falha em {failed} alteração(ões) (execute como administrador)", zh: "{failed} 项更改失败（请以管理员身份运行）", es: "fallaron {failed} cambio(s) (ejecuta como administrador)", de: "{failed} Änderung(en) fehlgeschlagen (als Administrator ausführen)", fr: "{failed} modification(s) échouée(s) (exécutez en tant qu’administrateur)", tr: "{failed} değişiklik başarısız (yönetici olarak aç)", tw: "{failed} 項變更失敗（請以系統管理員身分執行）", uk: "не вдалося застосувати зміни: {failed} (запустіть від імені адміністратора)", pl: "Nieudane zmiany: {failed} (uruchom jako administrator)")) } else { Ok(()) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    fn temp_log() -> (Log, PathBuf) {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let id = NEXT.fetch_add(1, Ordering::Relaxed);
        let path = env::temp_dir().join(format!("winrust-debloat-apply-{}-{id}.txt", std::process::id()));
        let f = OpenOptions::new().create(true).truncate(true).write(true).open(&path).unwrap();
        drop(f);
        let f = OpenOptions::new().create(true).append(true).open(&path).unwrap();
        (Log(f, path.clone()), path)
    }

    #[test]
    fn record_truncates_failed_entry_leaving_no_phantom_undo() {
        let (mut log, path) = temp_log();
        assert_eq!(log.len(), 0);
        let ok = log.record(r"reg|HKLM\Example|Value|-", || {
            assert_eq!(fs::read_to_string(&path).unwrap(), "reg|HKLM\\Example|Value|-\n");
            false
        }).unwrap();
        assert!(!ok);
        assert_eq!(log.len(), 0);
        drop(log);
        assert_eq!(fs::read_to_string(&path).unwrap(), "");
        let _ = fs::remove_file(path);
    }

    #[test]
    fn record_keeps_only_succeeded_entries() {
        let (mut log, path) = temp_log();
        assert!(log.record(r"reg|HKLM\Example|First|-", || true).unwrap());
        let after_first = log.len();
        assert!(!log.record(r"task|\Vendor\Update", || false).unwrap());
        assert_eq!(log.len(), after_first);
        assert_eq!(fs::read_to_string(&path).unwrap(), "reg|HKLM\\Example|First|-\n");

        assert!(log.record("svc|DiagTrack|auto", || true).unwrap());
        drop(log);
        assert_eq!(fs::read_to_string(&path).unwrap(), "reg|HKLM\\Example|First|-\nsvc|DiagTrack|auto\n");
        let _ = fs::remove_file(path);
    }

    #[test]
    fn apply_services_skips_stop_and_rolls_back_when_set_start_fails() {
        let (mut log, path) = temp_log();
        let mut stopped = Vec::new();
        let failed = apply_services_with(
            &[("FailSvc", "why")],
            &mut log,
            |_| Some("auto"),
            |_, _| false,
            |svc| {
                stopped.push(svc.to_owned());
                true
            },
        ).unwrap();
        assert_eq!(failed, 1);
        assert!(stopped.is_empty());
        assert_eq!(log.len(), 0);
        drop(log);
        assert_eq!(fs::read_to_string(&path).unwrap(), "");
        let _ = fs::remove_file(path);

        let (mut log, path) = temp_log();
        let mut stopped = Vec::new();
        let failed = apply_services_with(
            &[("Missing", ""), ("AlreadyOff", ""), ("OkSvc", ""), ("FailSvc", "")],
            &mut log,
            |svc| match svc {
                "Missing" => None,
                "AlreadyOff" => Some("disabled"),
                "OkSvc" => Some("auto"),
                "FailSvc" => Some("demand"),
                _ => unreachable!(),
            },
            |svc, mode| {
                assert_eq!(mode, "disabled");
                svc == "OkSvc"
            },
            |svc| {
                stopped.push(svc.to_owned());
                true
            },
        ).unwrap();
        assert_eq!(failed, 1);
        assert_eq!(stopped, ["OkSvc"]);
        drop(log);
        assert_eq!(fs::read_to_string(&path).unwrap(), "svc|OkSvc|auto\n");
        let _ = fs::remove_file(path);
    }
}

