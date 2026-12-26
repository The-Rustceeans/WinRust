use super::*;

use super::capture::{window_shot};
use super::notice::{notice, notice_as};

/// What the last upload gave: the picture's address, or what went wrong.
static UPLOADED: std::sync::Mutex<Option<Result<String, String>>> = std::sync::Mutex::new(None);

/// Uploads with Windows' own curl.exe on its own thread; `upload_notice` says how it went.
pub(super) fn send(c: shotcfg::Cfg, name: String, mime: &'static str, bytes: Vec<u8>) {
    let run = move || {
        let result = curl(&c, &name, mime, &bytes);
        if let Ok(mut u) = UPLOADED.lock() {
            *u = Some(result);
        }
        unsafe { PostMessageW(BAR.load(Relaxed) as HWND, SNIP, 4, 0) };
    };
    if BAR.load(Relaxed) == 0 {
        run(); // `--shot`: the process ends right after
    } else {
        crate::shared::spawn(run);
    }
}

fn curl(c: &shotcfg::Cfg, name: &str, mime: &str, bytes: &[u8]) -> Result<String, String> {
    use std::{io::Write, os::windows::process::CommandExt, process::{Command, Stdio}};
    let (args, input) = shotcfg::upload(c, name, mime, bytes).map_err(|what| format!("topbar-shot.txt: {what}"))?;
    let mut dir = [0u16; 260];
    let n = unsafe { windows_sys::Win32::System::SystemInformation::GetSystemDirectoryW(dir.as_mut_ptr(), 260) } as usize;
    let exe = PathBuf::from(String::from_utf16_lossy(&dir[..n.min(260)])).join("curl.exe"); // not by PATH: the bar runs elevated
    let mut child = Command::new(exe).args(args).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).creation_flags(0x0800_0000).spawn().map_err(|e| e.to_string())?;
    let mut pipe = child.stdin.take();
    let writer = std::thread::spawn(move || pipe.take().map(|mut p| p.write_all(&input)));
    let out = child.wait_with_output().map_err(|e| e.to_string())?;
    let _ = writer.join();
    let body = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        return Err(format!("{} {}", err.trim(), body).chars().take(200).collect());
    }
    let link = if c.link.is_empty() { Some(body.clone()) } else { json_at(&body, &c.link) };
    link.filter(|l| l.starts_with("http") && !l.contains(char::is_whitespace)).ok_or_else(|| body.chars().take(200).collect())
}

/// The string at `path` ("attachments.0.url") of a JSON answer.
fn json_at(body: &str, path: &str) -> Option<String> {
    use windows::{Data::Json::JsonValue, core::HSTRING};
    let mut v = JsonValue::Parse(&HSTRING::from(body)).ok()?;
    for key in path.split('.') {
        v = match key.parse::<u32>() {
            Ok(i) => windows::core::Interface::cast(&v.GetArray().ok()?.GetAt(i).ok()?).ok()?,
            Err(_) => windows::core::Interface::cast(&v.GetObject().ok()?.GetNamedValue(&HSTRING::from(key)).ok()?).ok()?,
        };
    }
    Some(v.GetString().ok()?.to_string())
}

/// The upload is over: the address goes to the clipboard, and either way the bar says so.
pub(crate) unsafe fn upload_notice(bar: HWND) {
    let Some(result) = UPLOADED.lock().ok().and_then(|mut u| u.take()) else { return };
    let msg = match result {
        Ok(link) => {
            hist::set_text(bar, &link);
            tf!("Загружено, ссылка в буфере обмена:\n{link}", "Uploaded, the link is on the clipboard:\n{link}", ar: "رُفع، الرابط على الحافظة:\n{link}", tw: "已上傳，連結已複製到剪貼簿：\n{link}", zh: "上传成功，链接已复制到剪贴板：\n{link}", es: "Subido, el enlace está en el portapapeles:\n{link}", uk: "Завантажено, посилання в буфері обміну:\n{link}", fr: "Envoyée, le lien est dans le presse-papiers :\n{link}", de: "Hochgeladen, der Link ist in der Zwischenablage:\n{link}", tr: "Yüklendi, bağlantı panoda:\n{link}", it: "Caricato, il link è negli Appunti:\n{link}")
        }
        Err(e) => tf!("Не удалось загрузить скриншот:\n{e}", "Could not upload the screenshot:\n{e}", ar: "تعذّر رفع لقطة الشاشة:\n{e}", tw: "無法上傳截圖：\n{e}", zh: "截图上传失败：\n{e}", es: "No se pudo subir la captura:\n{e}", uk: "Не вдалося завантажити знімок екрана:\n{e}", fr: "Impossible d’envoyer la capture d’écran :\n{e}", de: "Bildschirmfoto konnte nicht hochgeladen werden:\n{e}", tr: "Ekran görüntüsü yüklenemedi:\n{e}", it: "Impossibile caricare lo screenshot:\n{e}"),
    };
    say(bar, msg);
}

/// The clipper saved a region (its file is left in `clip::DONE`): say so above the bar for a moment.
pub(crate) unsafe fn clip_notice(bar: HWND) {
    let path = clip::DONE.lock().ok().and_then(|mut d| d.take()).unwrap_or_default();
    notice(bar, &path, saved_text(&path));
}

fn saved_text(path: &str) -> String {
    let n = std::path::Path::new(path).file_name().unwrap_or_default().to_string_lossy();
    if n.is_empty() {
        t!("Скриншот сделан", "Screenshot taken", ar: "التُقطت لقطة الشاشة", tw: "已擷取螢幕畫面", zh: "已截图", es: "Captura realizada", uk: "Знімок екрана зроблено", fr: "Capture d’écran effectuée", de: "Bildschirmfoto aufgenommen", tr: "Ekran görüntüsü alındı", it: "Screenshot acquisito").to_string()
    } else {
        tf!("Скриншот сохранён: {n}", "Screenshot saved: {n}", ar: "حُفظت لقطة الشاشة: {n}", ja: "スクリーンショットを保存しました: {n}", pt: "Captura de tela salva: {n}", zh: "截图已保存：{n}", es: "Captura guardada: {n}", de: "Screenshot gespeichert: {n}", fr: "Capture d’écran enregistrée : {n}", tr: "Ekran görüntüsü kaydedildi: {n}", tw: "截圖已儲存：{n}", uk: "Знімок екрана збережено: {n}", it: "Screenshot salvato: {n}")
    }
}

/// The screenshot folder got no file. Said whatever the confirmation setting is: the picture may be gone with the next copy.
pub(crate) unsafe fn unsaved_notice(bar: HWND, on_clipboard: bool) {
    let mut msg = t!("Не удалось сохранить снимок в файл", "Could not save the screenshot to a file", ar: "تعذّر حفظ لقطة الشاشة في ملف", ja: "スクリーンショットをファイルに保存できませんでした", pt: "Não foi possível salvar a captura de tela em um arquivo", zh: "无法将截图保存为文件", cs: "Snímek obrazovky se nepodařilo uložit do souboru", es: "No se pudo guardar la captura en un archivo", de: "Der Screenshot konnte nicht als Datei gespeichert werden", fr: "Impossible d’enregistrer la capture d’écran dans un fichier", tr: "Ekran görüntüsü dosyaya kaydedilemedi", tw: "無法將截圖儲存為檔案", ko: "스크린샷을 파일로 저장할 수 없습니다", uk: "Не вдалося зберегти знімок екрана у файл", it: "Impossibile salvare lo screenshot in un file").to_string();
    if on_clipboard {
        msg = msg + "\n" + t!("Снимок на буфере обмена", "Copied to the clipboard", ar: "نُسخ إلى الحافظة", ja: "クリップボードにコピーしました", pt: "Copiado para a área de transferência", zh: "已复制到剪贴板", cs: "Zkopírováno do schránky", es: "Copiado al portapapeles", de: "In die Zwischenablage kopiert", fr: "Copié dans le presse-papiers", tr: "Panoya kopyalandı", tw: "已複製到剪貼簿", ko: "클립보드에 복사됨", uk: "Скопійовано до буфера обміну", it: "Copiato negli Appunti");
    }
    say(bar, msg);
}

/// A screen recording ended (how is left in `rec::DONE`): say so above the bar for a moment.
pub(crate) unsafe fn rec_notice(bar: HWND) {
    let Some(result) = rec::DONE.lock().ok().and_then(|mut d| d.take()) else { return };
    match result {
        Ok((path, why, no_mic)) => {
            let n = std::path::Path::new(&path).file_name().unwrap_or_default().to_string_lossy().into_owned();
            let saved = if no_mic {
                tf!("Сохранено без микрофона: {n}", "Saved without the microphone: {n}", ar: "حُفظ دون الميكروفون: {n}", ja: "マイクなしで保存しました: {n}", pt: "Salva sem o microfone: {n}", zh: "已保存（无麦克风）：{n}", cs: "Uloženo bez mikrofonu: {n}", es: "Guardada sin el micrófono: {n}", de: "Ohne Mikrofon gespeichert: {n}", fr: "Sauvegardé sans le micro : {n}", tr: "Mikrofon olmadan kaydedildi: {n}", tw: "已儲存（沒有麥克風）：{n}", ko: "마이크 없이 저장됨: {n}", uk: "Збережено без мікрофона: {n}", it: "Salvato senza il microfono: {n}")
            } else {
                tf!("Запись сохранена: {n}", "Recording saved: {n}", ar: "حُفظ التسجيل: {n}", ja: "録画を保存しました: {n}", pt: "Gravação salva: {n}", zh: "录制已保存：{n}", cs: "Nahrávka uložena: {n}", es: "Grabación guardada: {n}", de: "Aufnahme gespeichert: {n}", fr: "Enregistrement sauvegardé : {n}", tr: "Kayıt kaydedildi: {n}", tw: "錄影已儲存：{n}", ko: "녹화 저장됨: {n}", uk: "Запис збережено: {n}", it: "Registrazione salvata: {n}")
            };
            let text = match why {
                // it ended by itself: the file holds only what was recorded until then
                Some(e) => tf!("Запись прервалась: {e}", "The recording broke off: {e}", ar: "انقطع التسجيل: {e}", ja: "録画が中断されました: {e}", pt: "A gravação foi interrompida: {e}", zh: "录制中断：{e}", cs: "Nahrávání se přerušilo: {e}", es: "La grabación se interrumpió: {e}", de: "Die Aufnahme brach ab: {e}", fr: "L’enregistrement s’est interrompu : {e}", tr: "Kayıt yarıda kesildi: {e}", tw: "錄影中斷：{e}", ko: "녹화가 중단됨: {e}", uk: "Запис перервався: {e}", it: "La registrazione si è interrotta: {e}") + "\n" + &saved,
                None => saved,
            };
            notice_as(bar, &path, text, true);
        }
        Err(e) => say(bar, tf!("Не удалось записать экран:\n{e}", "Could not record the screen:\n{e}", ar: "تعذّر تسجيل الشاشة:\n{e}", ja: "画面を録画できませんでした:\n{e}", pt: "Não foi possível gravar a tela:\n{e}", zh: "无法录制屏幕：\n{e}", cs: "Obrazovku se nepodařilo nahrát:\n{e}", es: "No se pudo grabar la pantalla:\n{e}", de: "Der Bildschirm konnte nicht aufgenommen werden:\n{e}", fr: "Impossible d’enregistrer l’écran :\n{e}", tr: "Ekran kaydedilemedi:\n{e}", tw: "無法錄製螢幕：\n{e}", ko: "화면을 녹화할 수 없습니다:\n{e}", uk: "Не вдалося записати екран:\n{e}", it: "Impossibile registrare lo schermo:\n{e}")),
    }
}

/// A video only plays; a picture can be edited.
pub(super) fn is_video(file: &std::path::Path) -> bool {
    file.extension().is_some_and(|e| e.eq_ignore_ascii_case("mp4"))
}

/// PrtSc pressed (`window`: with Alt): take the screenshot, then say so above the bar for a moment.
pub(crate) unsafe fn screenshot_notice(bar: HWND, window: bool) {
    match if window { window_shot() } else { screenshot() } {
        Some(path) => notice(bar, &path, saved_text(&path)),
        None => say(bar, t!("Не удалось сделать скриншот", "Could not take a screenshot", ar: "تعذّر التقاط لقطة شاشة", ja: "スクリーンショットを撮影できませんでした", pt: "Não foi possível capturar a tela", zh: "无法截图", es: "No se pudo hacer la captura de pantalla", de: "Screenshot konnte nicht erstellt werden", fr: "Impossible de prendre une capture d’écran", tr: "Ekran görüntüsü alınamadı", tw: "無法擷取螢幕畫面", uk: "Не вдалося зробити знімок екрана", it: "Impossibile acquisire uno screenshot").to_string()),
    }
}

pub(crate) unsafe fn say(bar: HWND, msg: String) {
    KillTimer(bar, 2);
    if show_tip(msg, crate::barmon::left() + crate::barmon::width() / 2, false) {
        SetTimer(bar, 6, 2500, None); // timer 6 hides the tip
    }
}
