use super::*;

/// `5.min` and friends: seconds.
/// A century: a longer interval does not fit the clock, and adding it would panic.
const LONGEST: f64 = 100.0 * 365.0 * 86400.0;

fn secs(x: &Dynamic) -> Option<f64> {
    x.as_int().map(|i| i as f64).or_else(|_| x.as_float()).ok()
}

pub(super) fn engine(host: Arc<dyn Host>, ctx: Ctx, perms: Perms, reg: Option<Arc<Mutex<Reg>>>) -> Engine {
    let mut e = Engine::new();
    e.set_max_operations(2_000_000);
    e.set_max_call_levels(48);
    e.set_max_expr_depths(64, 32);
    e.set_max_string_size(1 << 20);
    e.set_max_array_size(100_000);
    e.set_max_map_size(100_000);
    e.disable_symbol("eval");
    // Override Rhai's built-in parse_json, which evaluates input as Rhai code when `metadata` is off.
    e.register_fn("parse_json", |s: &str| -> Res<Dynamic> { json::parse(s).map_err(|err| format!("parse_json: {err}").into()) });
    // Override Rhai's built-in sleep(i64)/sleep(f64): it is a CorePackage function (not a keyword), blocks threads, and panics on huge floats.
    e.register_fn("sleep", |_: i64| -> Res<()> { Err("sleep is disabled".into()) });
    e.register_fn("sleep", |_: f64| -> Res<()> { Err("sleep is disabled".into()) });
    {
        let c = ctx.clone();
        e.on_print(move |s| c.log(s));
        let c = ctx.clone();
        e.on_debug(move |s, _, _| c.log(s));
    }
    let p = Arc::new(perms);

    // time units: 5.min, 30.sec, 2.hours
    for (n, m) in [("sec", 1i64), ("secs", 1), ("min", 60), ("mins", 60), ("hour", 3600), ("hours", 3600)] {
        e.register_get(n, move |x: &mut i64| *x * m);
        e.register_get(n, move |x: &mut f64| *x * m as f64);
    }

    // always allowed (web URLs also require net:<host> when the mod holds sensitive permissions)
    let (h, pp) = (host.clone(), p.clone());
    e.register_fn("open", move |t: &str| -> bool {
        let ok = may_open_for(t, &pp);
        if ok {
            h.open(t.trim());
        }
        ok
    });
    let h = host.clone();
    e.register_fn("say", move |text: &str| h.say("WinRust", text));
    let h = host.clone();
    e.register_fn("say", move |title: &str, text: &str| h.say(title, text));
    let h = host.clone();
    e.register_fn("now", move || h.now());
    let h = host.clone();
    e.register_fn("time", move || h.now().get(11..16).unwrap_or("").to_string());
    let h = host.clone();
    e.register_fn("today", move || h.now().get(..10).unwrap_or("").to_string());
    // settings the user edits (the store's gear opens the file) and the mod's own memory
    {
        let c = ctx.clone();
        e.register_fn("setting", move |key: &str, default: Dynamic| -> Res<Dynamic> {
            let f = c.settings_file();
            let mut kv = kv_read(&f);
            match kv.iter().find(|(k, _)| k == key) {
                Some((_, v)) => Ok(value_of(v.clone(), default)),
                None => {
                    let d = text_of(&default).ok_or("setting: value is nested too deep")?;
                    kv.push((key.to_string(), d.clone()));
                    kv_write(&f, &kv, &format!("# {}: change the values, the mod reads them the next time it uses them\n", c.name));
                    Ok(value_of(d, default))
                }
            }
        });
        // setting("n", 5) was text once: a mod may still convert it
        e.register_fn("parse_int", |n: i64| n);
        e.register_fn("parse_float", |n: f64| n);
        e.register_fn("parse_float", |n: i64| n as f64);
        let c = ctx.clone();
        e.register_fn("save", move |key: &str, value: Dynamic| -> Res<()> {
            let text = text_of(&value).ok_or("save: value is nested too deep")?;
            let f = c.file("data", "txt");
            let mut kv = kv_read(&f);
            kv.retain(|(k, _)| k != key);
            kv.push((key.to_string(), escape(&text)));
            kv_write(&f, &kv, "");
            Ok(())
        });
        let c = ctx.clone();
        e.register_fn("load", move |key: &str, default: Dynamic| -> Dynamic {
            match kv_read(&c.file("data", "txt")).into_iter().find(|(k, _)| k == key) {
                Some((_, v)) => value_of(unescape(&v), default),
                None => default,
            }
        });
    }

    // clipboard
    let (h, pp) = (host.clone(), p.clone());
    e.register_fn("copy", move |t: &str| -> Res<()> {
        need(pp.clipboard, "clipboard")?;
        h.copy(t);
        Ok(())
    });
    let (h, pp) = (host.clone(), p.clone());
    e.register_fn("paste", move || -> Res<String> {
        need(pp.clipboard, "clipboard")?;
        Ok(h.paste())
    });

    // windows
    e.register_type_with_name::<Win>("Window");
    e.register_get("title", |w: &mut Win| w.title.clone());
    e.register_get("app", |w: &mut Win| w.app.clone());
    e.register_get("pid", |w: &mut Win| w.pid);
    e.register_fn("to_string", |w: &mut Win| format!("{} ({})", w.title, w.app));
    let (h, pp) = (host.clone(), p.clone());
    e.register_fn("windows", move || -> Res<Array> {
        need(pp.windows, "windows")?;
        Ok(h.windows().into_iter().map(Dynamic::from).collect())
    });
    let (h, pp) = (host.clone(), p.clone());
    e.register_fn("active", move || -> Res<Dynamic> {
        need(pp.windows, "windows")?;
        Ok(h.active().map_or(Dynamic::UNIT, Dynamic::from))
    });
    for op in ["focus", "close", "minimize", "maximize", "restore"] {
        let (h, pp) = (host.clone(), p.clone());
        e.register_fn(op, move |w: &mut Win| -> Res<bool> {
            need(pp.windows, "windows")?;
            Ok(h.win_op(w.hwnd, op, "", [0; 4]))
        });
    }
    let (h, pp) = (host.clone(), p.clone());
    e.register_fn("snap", move |w: &mut Win, side: &str| -> Res<bool> {
        need(pp.windows, "windows")?;
        if !["left", "right", "top", "bottom", "full"].contains(&side) {
            return Err(tf!("snap: неизвестная сторона «{side}» (left, right, top, bottom, full)", "snap: unknown side \"{side}\" (left, right, top, bottom, full)", ar: "snap: جانب غير معروف \"{side}\" (left, right, top, bottom, full)", ja: "snap: 不明な位置「{side}」(left, right, top, bottom, full)", pt: "snap: lado desconhecido \"{side}\" (left, right, top, bottom, full)", zh: "snap：未知位置“{side}”（left、right、top、bottom、full）", es: "snap: lado desconocido \"{side}\" (left, right, top, bottom, full)", de: "snap: unbekannte Seite „{side}“ (left, right, top, bottom, full)", fr: "snap : côté « {side} » inconnu (left, right, top, bottom, full)", tr: "snap: \"{side}\" yönü bilinmiyor (left, right, top, bottom, full)", tw: "snap：未知位置「{side}」（left、right、top、bottom、full）", uk: "snap: невідома сторона «{side}» (left, right, top, bottom, full)", it: "snap: lato sconosciuto \"{side}\" (left, right, top, bottom, full)").into());
        }
        Ok(h.win_op(w.hwnd, "snap", side, [0; 4]))
    });
    let (h, pp) = (host.clone(), p.clone());
    e.register_fn("move", move |w: &mut Win, x: i64, y: i64, wd: i64, ht: i64| -> Res<bool> {
        need(pp.windows, "windows")?;
        Ok(h.win_op(w.hwnd, "move", "", [x, y, wd, ht]))
    });

    // system
    for (name, f) in [("cpu", 0u8), ("ram", 1)] {
        let (h, pp) = (host.clone(), p.clone());
        e.register_fn(name, move || -> Res<i64> {
            need(pp.system, "system")?;
            Ok((if f == 0 { h.cpu() } else { h.ram() }).round() as i64)
        });
    }
    let (h, pp) = (host.clone(), p.clone());
    e.register_fn("battery", move || -> Res<i64> {
        need(pp.system, "system")?;
        Ok(h.battery())
    });
    for op in ["play_pause", "next_track", "previous_track", "volume_up", "volume_down", "mute"] {
        let (h, pp) = (host.clone(), p.clone());
        e.register_fn(op, move || -> Res<()> {
            need(pp.system, "system")?;
            h.media(op);
            Ok(())
        });
    }

    // keyboard
    let (h, pp) = (host.clone(), p.clone());
    e.register_fn("keys", move |combo: &str| -> Res<bool> {
        need(pp.keyboard, "keyboard")?;
        Ok(h.keys(combo))
    });
    let (h, pp) = (host.clone(), p.clone());
    e.register_fn("type", move |text: &str| -> Res<()> {
        need(pp.keyboard, "keyboard")?;
        h.type_text(text);
        Ok(())
    });

    // network: only the declared hosts, only https
    let (h, pp) = (host.clone(), p.clone());
    e.register_fn("fetch", move |url: &str| -> Res<String> {
        let host_ok = url_host(url).is_some_and(|u| pp.net.iter().any(|n| n == &u));
        if !host_ok {
            return Err(tf!("fetch: адрес {url} не разрешён: нужен https и хост из строки // permissions: net:...", "fetch: {url} is not allowed: it must be https and its host listed in // permissions: net:...", ar: "fetch: {url} غير مسموح: يجب أن يكون https وأن يكون مضيفه مدرجًا في // permissions: net:...", ja: "fetch: {url} は許可されていません: https で、ホストが // permissions: net:... にある必要があります", pt: "fetch: {url} não é permitido: precisa ser https e o host estar em // permissions: net:...", zh: "fetch：不允许访问 {url}：必须是 https，且主机列在 // permissions: net:... 里", es: "fetch: {url} no está permitida: debe ser https y su host debe figurar en // permissions: net:...", de: "fetch: {url} ist nicht erlaubt: Es muss https sein und der Host in // permissions: net:... aufgeführt sein", fr: "fetch : {url} n’est pas autorisé ; l’URL doit utiliser https et son hôte doit figurer dans // permissions : net :...", tr: "fetch: {url} adresine izin verilmiyor: https olmalı ve sunucusu // permissions: net:... listesinde bulunmalı", tw: "fetch：不允許存取 {url}：必須為 https，且主機列於 // permissions: net:... 中", uk: "fetch: адреса {url} не дозволена: потрібен https і хост із рядка // permissions: net:...", it: "fetch: {url} non è consentito: deve essere https e il suo host deve essere elencato in // permissions: net:...").into());
        }
        h.fetch(url).ok_or_else(|| tf!("fetch: нет ответа от {url}", "fetch: no answer from {url}", ar: "fetch: لا رد من {url}", ja: "fetch: {url} から応答がありません", pt: "fetch: sem resposta de {url}", zh: "fetch：{url} 没有响应", es: "fetch: sin respuesta de {url}", de: "fetch: keine Antwort von {url}", fr: "fetch : aucune réponse de {url}", tr: "fetch: {url} yanıt vermedi", tw: "fetch：{url} 無回應", uk: "fetch: немає відповіді від {url}", it: "fetch: nessuna risposta da {url}").into())
    });

    // the blocks register only while loading; called later from a block they do nothing
    let p2 = p.clone();
    let reg2 = reg.clone();
    let add = move |f: &dyn Fn(&mut Reg)| {
        if let Some(r) = &reg2 {
            f(&mut r.lock().unwrap());
        }
    };
    let add = Arc::new(add);
    let a = add.clone();
    e.register_fn("hotkey", move |combo: &str, f: FnPtr| -> Res<()> {
        winrust_common::mods::combo(combo).ok_or_else(|| -> Box<EvalAltResult> { tf!("hotkey: не понимаю сочетание «{combo}» (пример: \"Win+Shift+D\")", "hotkey: cannot read the combo \"{combo}\" (example: \"Win+Shift+D\")", ar: "hotkey: تعذرت قراءة التركيبة \"{combo}\" (مثال: \"Win+Shift+D\")", ja: "hotkey: 組み合わせ「{combo}」を解釈できません (例: \"Win+Shift+D\")", pt: "hotkey: não entendi a combinação \"{combo}\" (exemplo: \"Win+Shift+D\")", zh: "hotkey：无法识别组合键“{combo}”（例如 \"Win+Shift+D\"）", es: "hotkey: no se puede leer la combinación \"{combo}\" (ejemplo: \"Win+Shift+D\")", de: "hotkey: Die Tastenkombination „{combo}“ ist nicht lesbar (Beispiel: „Win+Shift+D“)", fr: "hotkey : impossible de lire la combinaison « {combo} » (exemple : « Win+Shift+D »)", tr: "hotkey: \"{combo}\" kısayolu okunamadı (örnek: \"Win+Shift+D\")", tw: "hotkey：無法辨識快速鍵組合「{combo}」（範例：\"Win+Shift+D\"）", uk: "hotkey: не розумію сполучення «{combo}» (приклад: \"Win+Shift+D\")", it: "hotkey: impossibile leggere la combinazione \"{combo}\" (esempio: \"Win+Shift+D\")").into() })?;
        a(&|r| r.hotkeys.push((combo.to_string(), f.clone())));
        Ok(())
    });
    let a = add.clone();
    e.register_fn("command", move |name: &str, f: FnPtr| a(&|r| r.commands.push((name.to_string(), f.clone()))));
    let a = add.clone();
    e.register_fn("every", move |s: Dynamic, f: FnPtr| -> Res<()> {
        let s = secs(&s).filter(|s| *s >= 1.0).map(|s| s.min(LONGEST)).ok_or_else(|| -> Box<EvalAltResult> { t!("every: интервал не меньше 1 секунды (пример: every 5.min { ... })", "every: the interval is at least 1 second (example: every 5.min { ... })", ar: "every: الفاصل ثانية واحدة على الأقل (مثال: every 5.min { ... })", ja: "every: 間隔は 1 秒以上です (例: every 5.min { ... })", pt: "every: o intervalo é de pelo menos 1 segundo (exemplo: every 5.min { ... })", zh: "every：间隔至少 1 秒（例如 every 5.min { ... }）", es: "every: el intervalo es de al menos 1 segundo (ejemplo: every 5.min { ... })", de: "every: Das Intervall beträgt mindestens 1 Sekunde (Beispiel: every 5.min { ... })", fr: "every : l’intervalle doit être d’au moins 1 seconde (exemple : every 5.min { ... })", tr: "every: aralık en az 1 saniye olmalı (örnek: every 5.min { ... })", tw: "every：間隔至少需 1 秒（範例：every 5.min { ... }）", uk: "every: інтервал не менше 1 секунди (приклад: every 5.min { ... })", it: "every: l'intervallo è di almeno 1 secondo (esempio: every 5.min { ... })").into() })?;
        a(&|r| r.every.push((s, f.clone())));
        Ok(())
    });
    let a = add.clone();
    e.register_fn("at", move |hm: &str, f: FnPtr| -> Res<()> {
        let ok = hm.len() == 5 && hm.as_bytes()[2] == b':' && hm[..2].parse::<u8>().is_ok_and(|h| h < 24) && hm[3..].parse::<u8>().is_ok_and(|m| m < 60);
        if !ok {
            return Err(tf!("at: время в виде \"ЧЧ:ММ\", а не «{hm}»", "at: the time is \"HH:MM\", not \"{hm}\"", ar: "at: الوقت هو \"HH:MM\"، وليس \"{hm}\"", ja: "at: 時刻は「{hm}」ではなく \"HH:MM\" 形式です", pt: "at: a hora é \"HH:MM\", não \"{hm}\"", zh: "at：时间格式是 \"HH:MM\"，不是“{hm}”", es: "at: la hora va como \"HH:MM\", no \"{hm}\"", de: "at: Die Zeit hat das Format „HH:MM“, nicht „{hm}“", fr: "at : l’heure doit être au format « HH :MM », et non « {hm} »", tr: "at: saat \"HH:MM\" biçiminde olmalı; \"{hm}\" değil", tw: "at：時間格式為 \"HH:MM\"，而非「{hm}」", uk: "at: час у форматі \"ГГ:ХХ\", а не «{hm}»", it: "at: l'ora è \"HH:MM\", non \"{hm}\"").into());
        }
        a(&|r| r.at.push((hm.to_string(), f.clone())));
        Ok(())
    });
    let (a, pp) = (add.clone(), p2.clone());
    e.register_fn("on", move |ev: &str, f: FnPtr| -> Res<()> {
        let Some((_, perm)) = EVENTS.iter().find(|(n, _)| *n == ev) else {
            let names: Vec<&str> = EVENTS.iter().map(|e| e.0).collect();
            return Err(tf!("on: неизвестное событие «{ev}» (есть: {})", "on: unknown event \"{ev}\" (there are: {})", ar: "on: حدث غير معروف \"{ev}\" (المتاح: {})", ja: "on: 不明なイベント「{ev}」(使えるもの: {})", pt: "on: evento desconhecido \"{ev}\" (existem: {})", zh: "on：未知事件“{ev}”（可用：{}）", es: "on: evento desconocido \"{ev}\" (existen: {})", de: "on: unbekanntes Ereignis „{ev}“ (verfügbar: {})", fr: "on : événement « {ev} » inconnu (événements disponibles : {})", tr: "on: \"{ev}\" olayı bilinmiyor (mevcutlar: {})", tw: "on：未知事件「{ev}」（可用事件：{}）", uk: "on: невідома подія «{ev}» (доступні: {})", it: "on: evento sconosciuto \"{ev}\" (esistono: {})", names.join(", ")).into());
        };
        need(match *perm { "" => true, "windows" => pp.windows, "system" => pp.system, _ => pp.clipboard }, perm)?;
        a(&|r| r.on.push((ev.to_string(), f.clone())));
        Ok(())
    });
    let a = add.clone();
    e.register_fn("widget", move |name: &str, s: Dynamic, f: FnPtr| -> Res<()> {
        let s = secs(&s).filter(|s| *s >= 1.0).map_or(5.0, |s| s.min(LONGEST));
        a(&|r| r.widgets.push((name.to_string(), s, f.clone())));
        Ok(())
    });
    let a = add.clone();
    e.register_fn("search", move |f: FnPtr| a(&|r| r.search.push(f.clone())));
    let (a, pp) = (add.clone(), p2.clone());
    e.register_fn("expand", move |trigger: &str, f: FnPtr| -> Res<()> {
        need(pp.keyboard, "keyboard")?;
        if trigger.chars().count() < 2 {
            return Err(t!("expand: сокращение не короче 2 символов", "expand: the trigger is at least 2 characters", ar: "expand: المشغّل حرفان على الأقل", ja: "expand: 短縮形は 2 文字以上です", pt: "expand: o gatilho tem pelo menos 2 caracteres", zh: "expand：触发词至少 2 个字符", es: "expand: el disparador tiene al menos 2 caracteres", de: "expand: Das Kürzel hat mindestens 2 Zeichen", fr: "expand : le déclencheur doit comporter au moins 2 caractères", tr: "expand: tetikleyici en az 2 karakter olmalı", tw: "expand：觸發詞至少需 2 個字元", uk: "expand: скорочення має містити щонайменше 2 символи", it: "expand: il trigger è di almeno 2 caratteri").into());
        }
        a(&|r| r.expand.push((trigger.to_string(), f.clone())));
        Ok(())
    });
    e
}

/// Every name a script can call: for "did you mean" in errors.
const API: &[&str] = &[
    "open", "say", "now", "time", "today", "setting", "save", "load", "copy", "paste", "windows", "active", "focus", "close", "minimize", "maximize", "restore", "snap", "move", "cpu", "ram", "battery", "play_pause", "next_track", "previous_track", "volume_up", "volume_down", "mute", "keys", "type", "fetch", "hotkey", "command", "every", "at", "on", "widget", "search", "expand", "print", "parse_json", "to_json",
];

fn distance(a: &str, b: &str) -> usize {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.iter().enumerate() {
        let mut cur = vec![i + 1];
        for (j, cb) in b.iter().enumerate() {
            cur.push((prev[j] + usize::from(ca != cb)).min(prev[j + 1] + 1).min(cur[j] + 1));
        }
        prev = cur;
    }
    prev[b.len()]
}

/// An error in words: "line 4: unknown function `cpy` — did you mean `copy`?".
pub fn friendly(e: &EvalAltResult) -> String {
    let pos = e.position();
    let line = pos.line().map(|l| tf!("строка {l}: ", "line {l}: ", ar: "السطر {l}: ", ja: "{l} 行目: ", pt: "linha {l}: ", zh: "第 {l} 行：", es: "línea {l}:", de: "Zeile {l}: ", fr: "ligne {l} : ", tr: "satır {l}: ", tw: "第 {l} 行：", uk: "рядок {l}: ", it: "riga {l}: ")).unwrap_or_default();
    let msg = match e {
        EvalAltResult::ErrorFunctionNotFound(sig, _) => {
            let name = sig.split([' ', '(']).next().unwrap_or(sig).to_string();
            let near = API.iter().map(|a| (distance(a, &name), *a)).min().filter(|(d, _)| *d <= 2 && *d > 0).map(|(_, a)| a);
            match near {
                Some(a) => tf!("неизвестная функция `{name}` — может быть, `{a}`?", "unknown function `{name}` — did you mean `{a}`?", ar: "دالة غير معروفة `{name}` — هل تقصد `{a}`؟", ja: "不明な関数 `{name}` — `{a}` のことですか?", pt: "função desconhecida `{name}` — você quis dizer `{a}`?", zh: "未知函数 `{name}`——是不是 `{a}`？", es: "función desconocida `{name}`: ¿quisiste decir `{a}`?", de: "unbekannte Funktion `{name}` — meinten Sie `{a}`?", fr: "fonction inconnue `{name}` — vouliez-vous dire `{a}` ?", tr: "`{name}` işlevi bilinmiyor; `{a}` demek istemiş olabilir misin?", tw: "未知函式 `{name}`——您是指 `{a}` 嗎？", uk: "невідома функція `{name}` — можливо, `{a}`?", it: "funzione sconosciuta `{name}` — intendevi `{a}`?"),
                None if API.contains(&name.as_str()) => tf!("`{name}` вызвана с неподходящими аргументами", "`{name}` was called with the wrong arguments", ar: "استُدعي `{name}` بوسائط خاطئة", ja: "`{name}` の引数が正しくありません", pt: "`{name}` foi chamada com argumentos errados", zh: "`{name}` 的参数不对", es: "`{name}` se llamó con argumentos incorrectos", de: "`{name}` wurde mit falschen Argumenten aufgerufen", fr: "`{name}` a été appelée avec des arguments incorrects", tr: "`{name}` yanlış parametrelerle çağrıldı", tw: "呼叫 `{name}` 的參數錯誤", uk: "`{name}` викликано з невідповідними аргументами", it: "`{name}` è stata chiamata con argomenti errati"),
                None => tf!("неизвестная функция `{name}`", "unknown function `{name}`", ar: "دالة غير معروفة `{name}`", ja: "不明な関数 `{name}`", pt: "função desconhecida `{name}`", zh: "未知函数 `{name}`", es: "función desconocida `{name}`", de: "unbekannte Funktion `{name}`", fr: "fonction inconnue `{name}`", tr: "`{name}` işlevi bilinmiyor", tw: "未知函式 `{name}`", uk: "невідома функція `{name}`", it: "funzione sconosciuta `{name}`"),
            }
        }
        EvalAltResult::ErrorVariableNotFound(v, _) => tf!("неизвестная переменная `{v}`", "unknown variable `{v}`", ar: "متغير غير معروف `{v}`", ja: "不明な変数 `{v}`", pt: "variável desconhecida `{v}`", zh: "未知变量 `{v}`", es: "variable desconocida `{v}`", de: "unbekannte Variable `{v}`", fr: "variable inconnue `{v}`", tr: "`{v}` değişkeni bilinmiyor", tw: "未知變數 `{v}`", uk: "невідома змінна `{v}`", it: "variabile sconosciuta `{v}`"),
        EvalAltResult::ErrorTooManyOperations(_) => t!("мод работает слишком долго (бесконечный цикл?) и остановлен", "the mod ran too long (an endless loop?) and was stopped", ar: "عملت الإضافة مدة طويلة جدًا (حلقة لا نهائية؟) وأُوقفت", ja: "MOD の実行が長すぎるため停止しました (無限ループ?)", pt: "o mod rodou tempo demais (um loop infinito?) e foi parado", zh: "模组运行太久（死循环？），已停止", es: "el mod tardó demasiado (¿un bucle infinito?) y se detuvo", de: "Der Mod lief zu lange (Endlosschleife?) und wurde angehalten", fr: "le mod a pris trop de temps (boucle infinie ?) et a été interrompu", tr: "Mod çok uzun çalıştı (sonsuz döngü mü?) ve durduruldu", tw: "模組執行過久（無窮迴圈？），已停止執行", uk: "мод працює занадто довго (нескінченний цикл?) і його зупинено", it: "la mod è rimasta in esecuzione troppo a lungo (un ciclo infinito?) ed è stata fermata").to_string(),
        EvalAltResult::ErrorRuntime(v, _) => v.to_string(),
        EvalAltResult::ErrorInFunctionCall(_, _, inner, _) => return friendly(inner),
        EvalAltResult::ErrorParsing(p, _) => tf!("ошибка в записи: {p}", "syntax error: {p}", ar: "خطأ في بناء الجملة: {p}", ja: "構文エラー: {p}", pt: "erro de sintaxe: {p}", zh: "语法错误：{p}", es: "error de sintaxis: {p}", de: "Syntaxfehler: {p}", fr: "erreur de syntaxe : {p}", tr: "Sözdizimi hatası: {p}", tw: "語法錯誤：{p}", uk: "помилка синтаксису: {p}", it: "errore di sintassi: {p}"),
        other => {
            let s = other.to_string();
            s.split(" (line ").next().unwrap_or(&s).to_string()
        }
    };
    format!("{line}{msg}")
}

