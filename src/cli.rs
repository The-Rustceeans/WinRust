//! Command line: list / install / update / uninstall / rollback (see README).
use crate::*;

mod list;
mod preview;
mod wintools;

fn preview_usage() -> &'static str {
    t!("Usage: plugin-launcher install <plugin>...|all [--wintools <list>] --dry-run --json", "Usage: plugin-launcher install <plugin>...|all [--wintools <list>] --dry-run --json", tw: "用法：plugin-launcher install <外掛程式>...|all [--wintools <清單>] --dry-run --json", uk: "Використання: plugin-launcher install <plugin>...|all [--wintools <list>] --dry-run --json", es: "Uso: plugin-launcher install <plugin>...|all [--wintools <lista>] --dry-run --json", pl: "Użycie: plugin-launcher install <plugin>...|all [--wintools <lista>] --dry-run --json")
}

fn plugin_index(name: &str) -> Option<usize> {
    PLUGINS.iter().position(|p| p.name == name)
}

fn install_indices<'a>(names: &[&'a str]) -> Result<Vec<usize>, &'a str> {
    install_order(names, || ready().filter(|&i| selected_by_default(PLUGINS[i].name, false)), plugin_index)
}

fn unknown_plugin(n: &str) -> String {
    tf!("неизвестный плагин: {n}", "unknown plugin: {n}", ar: "مكوّن إضافي غير معروف: {n}", ja: "不明なプラグイン: {n}", pt: "plugin desconhecido: {n}", zh: "未知插件：{n}", es: "plugin desconocido: {n}", de: "unbekanntes Plugin: {n}", fr: "composant inconnu : {n}", tr: "bilinmeyen plugin(sanırım): {n}", tw: "未知的外掛程式：{n}", uk: "невідомий плагін: {n}", pl: "nieznana wtyczka: {n}")
}

fn install_preview(args: Result<preview::PreviewArgs<'_>, preview::PreviewError>) -> i32 {
    let req = match args {
        Ok(req) => req,
        Err(preview::PreviewError::Usage) => {
            eprintln!("{}", preview_usage());
            return 2;
        }
        Err(preview::PreviewError::InvalidWintools(bad)) => {
            let err = if bad.is_empty() { wintools::WtArgError::MissingValue } else { wintools::WtArgError::InvalidTool(bad) };
            eprintln!("{}", wintools::format_wintools_error(&err));
            return 2;
        }
    };
    let indices = match install_indices(&req.names) {
        Ok(indices) => indices,
        Err(name) => {
            eprintln!("{}", unknown_plugin(name));
            return 2;
        }
    };

    let wt_sel = req.wintools.unwrap_or_else(wt_effective_selection);
    let rows: Vec<(&str, String, Option<Vec<&'static str>>)> = indices.into_iter().map(|i| {
        let plugin = &PLUGINS[i];
        let (warning, tools) = if plugin.name == "wintools" {
            (wt_warning(wt_sel, plugin.warn.get()), Some(wt_sel.ids()))
        } else if plugin.actions.is_some() {
            (kept_text(plugin.name).unwrap_or(plugin.warn.get()).to_string(), None)
        } else {
            (plugin.desc.get().to_string(), None)
        };
        (plugin.name, warning, tools)
    }).collect();
    let document = preview::json_with_tools(rows.iter().map(|(n, w, t)| (*n, w.as_str(), t.clone())));
    let mut stdout = std::io::stdout().lock();
    match writeln!(stdout, "{document}").and_then(|_| stdout.flush()) {
        Ok(()) => 0,
        Err(error) => {
            eprintln!("{}", winrust_common::tf!("Could not write the install preview: {error}", "Could not write the install preview: {error}", ar: "تعذر كتابة معاينة التثبيت: {error}", tw: "無法輸出安裝預覽：{error}", uk: "Не вдалося записати попередній перегляд установлення: {error}", es: "No se pudo escribir la vista previa de instalación: {error}", pl: "Nie udało się zapisać podglądu instalacji: {error}"));
            1
        }
    }
}

// ---------- command line ----------
//
//   plugin-launcher list
//   plugin-launcher install <plugin>... --yes   (several names, or `all` for the defaults; without --yes it only prints warnings)
//   plugin-launcher uninstall <plugin>
//   plugin-launcher rollback --yes
//   plugin-launcher try [minutes]           (the bar for a while from a temporary folder, then everything as it was)
//   plugin-launcher autoupdate               (what the WinRust-update task runs as SYSTEM: src/update)
// Exit code 0 = done, 1 = failed, 2 = bad arguments or --yes missing. Run it from an elevated terminal: the manifest
// demands admin, and from a normal one Windows opens a separate elevated console whose output is lost.

pub(crate) fn cli(args: &[String]) -> i32 {
    // A windows-subsystem exe has no console of its own: use stdout if the caller redirected it (pipe, file),
    // else attach to the parent's console and write to it directly.
    let stdout_available = || {
        let output = unsafe { GetStdHandle(STD_OUTPUT_HANDLE) };
        !output.is_null() && output != INVALID_HANDLE_VALUE
    };
    let redirected = stdout_available();
    if let Some(args) = preview::install_args(args) {
        if !redirected {
            unsafe { AttachConsole(ATTACH_PARENT_PROCESS) };
            if !stdout_available() {
                return 1;
            }
        }
        return install_preview(args);
    }
    let mut out: Box<dyn Write> = if redirected {
        Box::new(std::io::stdout())
    } else {
        unsafe { AttachConsole(ATTACH_PARENT_PROCESS) };
        winrust_common::utf8_console();
        fs::OpenOptions::new().write(true).open("CONOUT$").map_or_else(|_| Box::new(std::io::sink()) as Box<dyn Write>, |f| Box::new(f))
    };
    let mut say = |s: &str| {
        let _ = writeln!(out, "{s}");
    };
    let yes = args.iter().any(|a| a == "--yes");
    // `--lang zh` (or `--lang=zh`) also switches the interface language, so one elevated command installs and enables
    // it: the components restarted below read lang.txt and start in it.
    let lang_arg = args.iter().enumerate().find_map(|(i, a)| match a.strip_prefix("--lang=") {
        Some(v) => Some(v.to_string()),
        None if a == "--lang" => args.get(i + 1).cloned(),
        None => None,
    });
    let (wt_sel, raw_words) = match wintools::extract_wintools_arg(args) {
        Ok(v) => v,
        Err(e) => return { say(&wintools::format_wintools_error(&e)); 2 },
    };
    set_wt_target(wt_sel);
    let mut words: Vec<&str> = Vec::new();
    let mut skip = false;
    for a in raw_words {
        if skip {
            skip = false;
        } else if a == "--yes" || a.starts_with("--lang=") {
            continue;
        } else if a == "--lang" {
            skip = true;
        } else {
            words.push(a);
        }
    }
    if let Some(code) = &lang_arg {
        let l = i18n::Lang::parse(code);
        i18n::set_lang(l);
        say(&tf!("Язык: {}", "Language: {}", ar: "اللغة: {}", ja: "言語: {}", pt: "Idioma: {}", zh: "语言：{}", es: "Idioma: {}", de: "Sprache: {}", fr: "Langue\u{00a0}: {}", tr: "Dil: {}", tw: "語言：{}", ko: "언어: {}", uk: "Мова: {}", pl: "Język: {}", l.name()));
    }
    let usage = t!("использование: plugin-launcher list | install <плагин>...|all [--wintools <список>] --yes | update <плагин>|all [--wintools <список>] | uninstall <плагин> | rollback --yes | try [минут] [--lang en|ru|ja|pt|zh|cs|es|de|fr|tr|zh-TW|ko|uk|ar|pl]", "usage: plugin-launcher list | install <plugin>...|all [--wintools <list>] --yes | update <plugin>|all [--wintools <list>] | uninstall <plugin> | rollback --yes | try [minutes] [--lang en|ru|ja|pt|zh|cs|es|de|fr|tr|zh-TW|ko|uk|ar|pl]", ar: "الاستخدام: plugin-launcher list | install <plugin>...|all [--wintools <list>] --yes | update <plugin>|all [--wintools <list>] | uninstall <plugin> | rollback --yes | try [minutes] [--lang en|ru|ja|pt|zh|cs|es|de|fr|tr|zh-TW|ko|uk|ar|pl]", ja: "使い方: plugin-launcher list | install <プラグイン>...|all [--wintools <一覧>] --yes | update <プラグイン>|all | uninstall <プラグイン> | rollback --yes [--lang en|ru|ja|pt|zh|cs|es|de|fr|tr|zh-TW|ko|uk|ar|pl]", pt: "uso: plugin-launcher list | install <plugin>...|all [--wintools <lista>] --yes | update <plugin>|all | uninstall <plugin> | rollback --yes [--lang en|ru|ja|pt|zh|cs|es|de|fr|tr|zh-TW|ko|uk|ar|pl]", zh: "用法：plugin-launcher list | install <插件>...|all [--wintools <列表>] --yes | update <插件>|all | uninstall <插件> | rollback --yes [--lang en|ru|ja|pt|zh|cs|es|de|fr|tr|zh-TW|ko|uk|ar|pl]", es: "uso: plugin-launcher list | install <plugin>...|all [--wintools <lista>] --yes | update <plugin>|all | uninstall <plugin> | rollback --yes | try [minutos] [--lang en|ru|ja|pt|zh|cs|es|uk|ar|pl]", de: "Verwendung: plugin-launcher list | install <Plugin>...|all [--wintools <Liste>] --yes | update <Plugin>|all | uninstall <Plugin> | rollback --yes | try [Minuten] [--lang en|ru|ja|pt|zh|de|uk|ar|pl]", tw: "用法：plugin-launcher list | install <外掛程式>...|all [--wintools <清單>] --yes | update <外掛程式>|all [--wintools <清單>] | uninstall <外掛程式> | rollback --yes | try [分鐘] [--lang en|ru|ja|pt|zh|cs|es|de|fr|tr|zh-TW|ko|uk|ar|pl]", uk: "використання: plugin-launcher list | install <плагін>...|all [--wintools <список>] --yes | update <плагін>|all [--wintools <список>] | uninstall <плагін> | rollback --yes | try [хвилин] [--lang en|ru|ja|pt|zh|cs|es|de|fr|tr|zh-TW|ko|uk|ar|pl]", pl: "użycie: plugin-launcher list | install <plugin>...|all [--wintools <lista>] --yes | update <plugin>|all [--wintools <lista>] | uninstall <plugin> | rollback --yes | try [minuty] [--lang en|ru|ja|pt|zh|cs|es|de|fr|tr|zh-TW|ko|uk|ar|pl]");
    let result = match words.as_slice() {
        ["list"] => {
            let rows: Vec<(&str, &str)> = PLUGINS.iter().map(|p| {
                let status = if p.actions.is_none() {
                    t!("заглушка", "stub", ar: "بديل مؤقت", ja: "未実装", pt: "esboço", zh: "占位", es: "provisional", de: "Platzhalter", fr: "non implémenté", tw: "預留位置", uk: "заглушка", pl: "atrapa")
                } else if (p.installed)() {
                    t!("установлен", "installed", ar: "مثبّت", ja: "インストール済み", pt: "instalado", zh: "已安装", es: "instalado", de: "installiert", fr: "installé", tr: "yüklendi", tw: "已安裝", uk: "установлено", pl: "zainstalowano")
                } else {
                    t!("не установлен", "not installed", ar: "غير مثبّت", ja: "未インストール", pt: "não instalado", zh: "未安装", es: "no instalado", de: "nicht installiert", fr: "non installé", tr: "yüklenmedi", tw: "未安裝", uk: "не встановлено", pl: "nie zainstalowano")
                };
                (p.name, status)
            }).collect();
            for line in list::format_rows(&rows) {
                say(&line);
            }
            return 0;
        }
        ["install", names @ ..] if !names.is_empty() => {
            let idx = match install_indices(names) {
                Ok(indices) => indices,
                Err(name) => return { say(&unknown_plugin(name)); 2 },
            };
            if !yes {
                for &i in &idx {
                    let warn = if PLUGINS[i].name == "wintools" {
                        wt_warning(wt_sel.unwrap_or_else(wt_effective_selection), PLUGINS[i].warn.get())
                    } else {
                        kept_text(PLUGINS[i].name).unwrap_or(PLUGINS[i].warn.get()).to_string()
                    };
                    say(&format!("{}: {}", PLUGINS[i].name, warn));
                    if let Some(note) = (PLUGINS[i].name == RUST_EXPLORER).then(rx_guests_note).flatten() {
                        say(&note);
                    }
                }
                return { say(t!("Ничего не изменено. Повторите с --yes, чтобы установить.", "Nothing changed. Repeat with --yes to install.", ar: "لم يتغير شيء. كرر الأمر مع --yes للتثبيت.", ja: "何も変更していません。--yes を付けてやり直してください。", pt: "Nada foi alterado. Repita com --yes para instalar.", zh: "没有任何更改。请加上 --yes 重新执行以安装。", es: "No se cambió nada. Repite con --yes para instalar.", de: "Nichts geändert. Zum Installieren mit --yes wiederholen.", fr: "Aucune modification. Relancez avec --yes pour installer.", tr: "Hiçbirşey değişikliğe uğramadı Lütfen indirmeyi --yes yazarak tekrar deneyin.", tw: "沒有任何變更。請加上 --yes 重新執行以安裝。", uk: "Нічого не змінено. Повторіть із --yes, щоб встановити.", pl: "Nic nie zmieniono. Powtórz z --yes, aby zainstalować.")); 2 };
            }
            // one that fails or is already there does not stop the rest
            let mut failed = false;
            for i in idx {
                if (PLUGINS[i].installed)() && !(PLUGINS[i].name == "wintools" && wt_sel.is_some()) {
                    say(&tf!("{} уже установлен", "{} is already installed", ar: "{} مثبّت بالفعل", ja: "{} はインストール済みです", pt: "{} já está instalado", zh: "{} 已经安装", es: "{} ya está instalado", de: "{} ist bereits installiert", fr: "{} est déjà installé", tr: "{} zaten inik aslanım", tw: "{} 已經安裝", uk: "{} уже встановлено", pl: "{} jest już zainstalowany", PLUGINS[i].name));
                    continue;
                }
                match install_plugin(i) {
                    Ok(m) => say(&m),
                    Err(e) => {
                        failed = true;
                        say(&tf!("ошибка: {0}: {1}", "error: {0}: {1}", ar: "خطأ: {0}: {1}", ja: "エラー: {0}: {1}", pt: "erro: {0}: {1}", zh: "错误：{0}：{1}", es: "error: {0}: {1}", de: "Fehler: {0}: {1}", fr: "erreur : {0} : {1}", tr: "hata: {0}: {1}", tw: "錯誤：{0}：{1}", uk: "помилка: {0}: {1}", pl: "błąd: {0}: {1}", PLUGINS[i].name, e));
                    }
                }
            }
            return if failed { 1 } else { 0 };
        }
        // every installed bulk plugin in table order (one UAC prompt for all); extras like purge/debloat are skipped
        ["update", "all"] => {
            let mut failed = false;
            for i in updatable_all((0..PLUGINS.len()).map(|i| (i, PLUGINS[i].actions.is_some(), PLUGINS[i].bulk, (PLUGINS[i].installed)()))) {
                match install_plugin(i) {
                    Ok(m) => say(&m),
                    Err(e) => {
                        failed = true;
                        say(&tf!("ошибка: {0}: {1}", "error: {0}: {1}", ar: "خطأ: {0}: {1}", ja: "エラー: {0}: {1}", pt: "erro: {0}: {1}", zh: "错误：{0}：{1}", es: "error: {0}: {1}", de: "Fehler: {0}: {1}", fr: "erreur : {0} : {1}", tr: "hata: {0}: {1}", tw: "錯誤：{0}：{1}", uk: "помилка: {0}: {1}", pl: "błąd: {0}: {1}", PLUGINS[i].name, e));
                    }
                }
            }
            return if failed { 1 } else { 0 };
        }
        ["update", n] => match plugin_index(n) {
            None => return { say(&tf!("неизвестный плагин: {n}", "unknown plugin: {n}", ar: "مكوّن إضافي غير معروف: {n}", ja: "不明なプラグイン: {n}", pt: "plugin desconhecido: {n}", zh: "未知插件：{n}", es: "plugin desconocido: {n}", de: "unbekanntes Plugin: {n}", fr: "composant inconnu : {n}", tr: "bilinmeyen plugin(sanırım): {n}", tw: "未知的外掛程式：{n}", uk: "невідомий плагін: {n}", pl: "nieznana wtyczka: {n}")); 2 },
            Some(i) if !(PLUGINS[i].installed)() => return { say(&tf!("{n} не установлен (используйте install)", "{n} is not installed (use install)", ar: "{n} غير مثبّت (استخدم install)", ja: "{n} はインストールされていません (install を使用してください)", pt: "{n} não está instalado (use install)", zh: "{n} 未安装（请使用 install）", es: "{n} no está instalado (usa install)", de: "{n} ist nicht installiert (install verwenden)", fr: "{n} n’est pas installé (utilisez install)", tr: "{n} inik değil (indirmeyi kullansana :( )", tw: "{n} 尚未安裝（請使用 install）", uk: "{n} не встановлено (використовуйте install)", pl: "{n} nie jest zainstalowany (użyj install)")); 2 },
            Some(i) => match update_action(n, PLUGINS[i].bulk, yes) {
                UpdateAction::Confirm => {
                    let warn = if PLUGINS[i].name == "wintools" {
                        wt_warning(wt_sel.unwrap_or_else(wt_effective_selection), PLUGINS[i].warn.get())
                    } else {
                        PLUGINS[i].warn.get().to_string()
                    };
                    say(&format!("{}: {}", PLUGINS[i].name, warn));
                    return { say(t!("Ничего не изменено. Повторите с --yes, чтобы обновить.", "Nothing changed. Repeat with --yes to update.", ar: "لم يتغير شيء. كرر الأمر مع --yes للتحديث.", ja: "何も変更していません。--yes を付けてやり直してください。", pt: "Nada foi alterado. Repita com --yes para atualizar.", zh: "没有任何更改。请加上 --yes 重新执行以更新。", es: "No se cambió nada. Repite con --yes para actualizar.", de: "Nichts geändert. Zum Aktualisieren mit --yes wiederholen.", fr: "Aucune modification. Relancez avec --yes pour mettre à jour.", tr: "Hiçbir şey değiştirilmedi. Güncellemek için --yes ile tekrar deneyin.", tw: "沒有任何變更。請加上 --yes 重新執行以更新。", uk: "Нічого не змінено. Повторіть із --yes, щоб оновити.", pl: "Nic nie zmieniono. Powtórz z --yes, aby zaktualizować.")); 2 };
                }
                UpdateAction::RefreshPurge => tool_install("purge.exe", &pu_dir(), None).map(|_| n.to_string()),
                UpdateAction::RefreshDebloat => tool_install("debloat.exe", &db_dir(), None).map(|_| n.to_string()),
                UpdateAction::Install => install_plugin(i),
            },
        },
        ["uninstall", n] => match plugin_index(n) {
            None => return { say(&tf!("неизвестный плагин: {n}", "unknown plugin: {n}", ar: "مكوّن إضافي غير معروف: {n}", ja: "不明なプラグイン: {n}", pt: "plugin desconhecido: {n}", zh: "未知插件：{n}", es: "plugin desconocido: {n}", de: "unbekanntes Plugin: {n}", fr: "composant inconnu : {n}", tr: "bilinmeyen plugin(sanırım): {n}", tw: "未知的外掛程式：{n}", uk: "невідомий плагін: {n}", pl: "nieznana wtyczka: {n}")); 2 },
            Some(i) if !(PLUGINS[i].installed)() && !leftovers(n) => return { say(&tf!("{n} не установлен", "{n} is not installed", ar: "{n} غير مثبّت", ja: "{n} はインストールされていません", pt: "{n} não está instalado", zh: "{n} 未安装", es: "{n} no está instalado", de: "{n} ist nicht installiert", fr: "{n} n’est pas installé", tr: "{n} inik değil", tw: "{n} 尚未安裝", uk: "{n} не встановлено", pl: "{n} nie jest zainstalowany")); 0 },
            Some(i) => match linked(PLUGINS[i].name, false).and_then(|(dep, _)| plugin_index(dep)).filter(|&d| (PLUGINS[d].installed)()) {
                // the window switches the dependent off first; without its bar the replaced Explorer has no taskbar
                Some(d) => return { say(&tf!("сначала удалите {}: он не работает без {n}", "uninstall {} first: it needs {n}", ar: "ألغِ تثبيت {} أولًا: فهو يحتاج إلى {n}", tw: "請先解除安裝 {}：它需要 {n}", uk: "спочатку видаліть {}: він не працює без {n}", es: "desinstale {} primero: necesita {n}", pl: "najpierw odinstaluj {}: wymaga {n}", PLUGINS[d].name)); 2 },
                None => uninstall_plugin(i),
            },
        },
        ["autoupdate"] => autoupdate(None),
        ["autoupdate", "apply"] => autoupdate_apply(),
        ["autoupdate", "approved", ver] => autoupdate(Some(ver)),
        ["autoupdate", "restart", "all"] => updater_ui::restart_all_stale().map(|n| format!("restarted {n}")),
        ["autoupdate", "restart", id] => updater_ui::restart_component(id).map(|()| format!("restarted {id}")),
        ["autoupdate", "watch"] => autoupdate_watch(),
        ["autoupdate", "notify", "on"] => set_notify_only(true),
        ["autoupdate", "notify", "off"] => set_notify_only(false),
        #[cfg(debug_assertions)]
        ["--debug-check"] => {
            let online = internet_online();
            let ver = tracked_version();
            let comps: Vec<&str> = i18n::install::installed_components().into_iter().map(|(id, _)| id).collect();
            let busy = i18n::install::is_fullscreen_or_busy();
            let res = if online { probe_latest() } else { Ok(None) };
            say(&format!("online={online} fullscreen_busy={busy} installed={ver} components={comps:?} probe={res:?}"));
            Ok(String::new())
        }
        #[cfg(debug_assertions)]
        ["--debug-notify"] => {
            let shown = notify_ui::show("v0.8.8", false);
            say(&format!("debug-notify: shown={shown} (false means suppressed due to fullscreen/busy mode)"));
            Ok(String::new())
        }
        #[cfg(debug_assertions)]
        ["--debug-notify", ver] => {
            let shown = notify_ui::show(ver, false);
            say(&format!("debug-notify: ver={ver} shown={shown}"));
            Ok(String::new())
        }
        // Settings > About > Check for updates: the answer in a box, the caller has no console
        ["autoupdate", "now"] => {
            let r = manual_check(|new| {
                let old = current();
                let prompt = tf!("Установить WinRust {new} вместо {old}? Локальные изменения будут заменены.", "Install WinRust {new} over {old}? This replaces local builds.", ar: "هل تريد تثبيت WinRust {new} فوق {old}؟ سيستبدل هذا الإصدارات المحلية.", tw: "要將 WinRust 從 {old} 更新到 {new} 嗎？更新會覆蓋目前的客製版本。", uk: "Установити WinRust {new} замість {old}? Локальні збірки буде замінено.", es: "¿Instalar WinRust {new} sobre {old}? Esto reemplaza las compilaciones locales.", pl: "Zainstalować WinRust {new} w miejsce {old}? To zastąpi lokalne kompilacje.");
                unsafe { MessageBoxW(std::ptr::null_mut(), wide(&prompt).as_ptr(), wide("WinRust").as_ptr(), MB_YESNO | MB_DEFBUTTON2 | MB_ICONQUESTION) == IDYES }
            });
            let text = match &r {
                Ok(m) if m.is_empty() => t!("Всё актуально", "Up to date", ar: "محدّث", ja: "最新です", pt: "Atualizado", zh: "已是最新", es: "Al día", de: "Auf dem neuesten Stand", fr: "À jour", tr: "Güncel", tw: "已是最新版本", ko: "최신 상태입니다", uk: "Усе актуально", pl: "Aktualne").to_string(),
                Ok(m) | Err(m) => m.clone(),
            };
            let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
            let icon = if r.is_ok() { MB_ICONINFORMATION } else { MB_ICONWARNING };
            unsafe { MessageBoxW(std::ptr::null_mut(), wide(&text).as_ptr(), wide("WinRust").as_ptr(), icon) };
            r
        }
        ["autoupdate", "on"] => set_autoupdate(true),
        ["autoupdate", "off"] => set_autoupdate(false),
        ["try", rest @ ..] if rest.len() <= 1 => match minutes(rest.first().copied()) {
            Some(m) => trial(m),
            None => return { say(usage); 2 },
        },
        ["rollback"] if yes => rollback(),
        ["rollback"] => return { say(t!("Удаляет все установленные плагины. Повторите с --yes.", "Removes every installed plugin. Repeat with --yes.", ja: "インストール済みのプラグインをすべて削除します。--yes を付けてやり直してください。", pt: "Remove todos os plugins instalados. Repita com --yes.", zh: "会移除所有已安装的插件。请加上 --yes 重新执行。", es: "Quita todos los plugins instalados. Repite con --yes para instalar.", de: "Entfernt jedes installierte Plugin. Mit --yes wiederholen.", fr: "Supprime tous les composants installés. Relancez avec --yes.", tr: "Bütün pluginler yok olacak, emin misiniz? Eminseniz --yes yazın", tw: "將移除所有已安裝的外掛程式。請加上 --yes 重新執行。", uk: "Видаляє всі встановлені плагіни. Повторіть із --yes.", ar: "يزيل كل المكونات الإضافية المثبّتة. كرر الأمر مع --yes.", pl: "Usuwa wszystkie zainstalowane wtyczki. Powtórz z --yes.")); 2 },
        _ => return { say(usage); say(preview_usage()); 2 },
    };
    match result {
        Ok(m) => { say(&m); 0 }
        Err(e) => { say(&tf!("ошибка: {e}", "error: {e}", ar: "خطأ: {e}", ja: "エラー: {e}", pt: "erro: {e}", zh: "错误：{e}", es: "error: {e}", de: "Fehler: {e}", fr: "erreur : {e}", tr: "hata: {e}", tw: "錯誤：{e}", uk: "помилка: {e}", pl: "błąd: {e}")); 1 }
    }
}
