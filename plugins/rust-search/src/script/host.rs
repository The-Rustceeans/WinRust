use super::*;

// ---------------------------------------------------------------- the host: what the sandbox may reach

/// A window as scripts see it.
#[derive(Clone, Debug, Default)]
pub struct Win {
    pub hwnd: i64,
    pub title: String,
    pub app: String,
    pub pid: i64,
}

/// The desktop side of the API. rs-launcher implements it on Win32; tests and `--check` use `NullHost`.
pub trait Host: Send + Sync {
    fn open(&self, target: &str);
    fn say(&self, title: &str, text: &str);
    fn copy(&self, text: &str);
    fn paste(&self) -> String;
    fn now(&self) -> String;
    fn windows(&self) -> Vec<Win>;
    fn active(&self) -> Option<Win>;
    /// focus, close, minimize, maximize, restore, snap (side in `arg`), move (`nums` = x, y, w, h)
    fn win_op(&self, hwnd: i64, op: &str, arg: &str, nums: [i64; 4]) -> bool;
    fn cpu(&self) -> f64;
    fn ram(&self) -> f64;
    fn battery(&self) -> i64;
    /// play_pause, next, previous, volume_up, volume_down, mute
    fn media(&self, op: &str);
    fn keys(&self, combo: &str) -> bool;
    fn type_text(&self, text: &str);
    fn fetch(&self, url: &str) -> Option<String>;
}

/// Does nothing: for `--check` and the store's check before installing.
pub struct NullHost;
impl Host for NullHost {
    fn open(&self, _: &str) {}
    fn say(&self, _: &str, _: &str) {}
    fn copy(&self, _: &str) {}
    fn paste(&self) -> String {
        String::new()
    }
    fn now(&self) -> String {
        "2026-01-01 00:00:00".into()
    }
    fn windows(&self) -> Vec<Win> {
        vec![]
    }
    fn active(&self) -> Option<Win> {
        None
    }
    fn win_op(&self, _: i64, _: &str, _: &str, _: [i64; 4]) -> bool {
        false
    }
    fn cpu(&self) -> f64 {
        0.0
    }
    fn ram(&self) -> f64 {
        0.0
    }
    fn battery(&self) -> i64 {
        -1
    }
    fn media(&self, _: &str) {}
    fn keys(&self, _: &str) -> bool {
        false
    }
    fn type_text(&self, _: &str) {}
    fn fetch(&self, _: &str) -> Option<String> {
        None
    }
}

/// What `open()` may open: web pages, Windows settings pages, shell folders, existing folders and safe documents or
/// media. Never a program, installer, script, or unknown handler: a script mod must not run code outside the sandbox.
pub fn may_open(t: &str) -> bool {
    may_open_for(t, &Perms::default())
}

/// Like [`may_open`], also requiring `https://` and a host declared in `perms.net` whenever the mod holds sensitive
/// read permissions (`clipboard`, `windows`, `system`, or `net:`) so data cannot be exfiltrated via URL query strings.
pub fn may_open_for(t: &str, perms: &Perms) -> bool {
    let trimmed = t.trim();
    if trimmed.is_empty() || trimmed.chars().any(char::is_control) {
        return false;
    }
    let l = trimmed.to_ascii_lowercase();
    if l.starts_with("https://") {
        let Some(host) = url_host(&l) else { return false };
        return !perms.reads_sensitive() || perms.net.iter().any(|n| n == &host);
    }
    if let Some(rest) = l.strip_prefix("http://") {
        return !perms.reads_sensitive() && host_of(rest).is_some();
    }
    if l.starts_with("ms-settings:") {
        return true;
    }
    if let Some(folder) = l.strip_prefix("shell:") {
        // a folder's name only: shell:System\cmd.exe and shell:AppsFolder\... start programs
        return !folder.is_empty() && folder.chars().all(|c| c.is_ascii_alphanumeric() || c == ' ');
    }
    // no UNC (merely looking at it logs on to that server), no stream names, no trailing dot Windows would drop
    let slash = |c: &&u8| matches!(**c, b'\\' | b'/');
    if l.as_bytes().iter().take(2).filter(slash).count() == 2 || l.ends_with('.') || l.get(2..).is_some_and(|r| r.contains(':')) {
        return false;
    }
    const SAFE_EXTS: &[&str] = &[
        "txt", "md", "log", "json", "csv", "tsv", "xml", "yaml", "yml", "toml", "ini", "cfg",
        "pdf", "rtf", "epub",
        "png", "jpg", "jpeg", "webp", "gif", "bmp", "ico", "tif", "tiff", "avif", "heic",
        "mp3", "mp4", "wav", "flac", "ogg", "m4a", "aac", "mkv", "webm", "avi", "mov",
        "docx", "xlsx", "pptx", "odt", "ods", "odp",
        "zip", "7z", "tar", "gz",
    ];
    let p = std::path::Path::new(trimmed);
    p.is_absolute() && (p.is_dir() || (p.is_file() && p.extension().is_some_and(|e| SAFE_EXTS.contains(&e.to_string_lossy().to_ascii_lowercase().as_str()))))
}

// ---------------------------------------------------------------- permissions

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Perms {
    pub clipboard: bool,
    pub windows: bool,
    pub system: bool,
    pub keyboard: bool,
    pub net: Vec<String>, // hosts `fetch` may reach
}

/// `// permissions: clipboard, windows, net:api.example.com other.org` from the head comment.
pub fn perms_of(src: &str) -> Perms {
    let mut p = Perms::default();
    let Some(line) = header(src, "permissions") else { return p };
    let mut net = false;
    for w in line.split([',', ' ']).map(str::trim).filter(|w| !w.is_empty()) {
        let w = w.to_ascii_lowercase();
        match w.split_once(':') {
            Some(("net", h)) => {
                net = true;
                if !h.is_empty() {
                    p.net.push(h.to_string());
                }
            }
            _ if w == "clipboard" => p.clipboard = true,
            _ if w == "windows" => p.windows = true,
            _ if w == "system" => p.system = true,
            _ if w == "keyboard" => p.keyboard = true,
            _ if net && w.contains('.') => p.net.push(w), // further hosts after net:
            _ => net = false,
        }
    }
    p
}

impl Perms {
    /// True when the mod can read host or network data that must not be leaked to undeclared `open()` URLs.
    pub fn reads_sensitive(&self) -> bool {
        self.clipboard || self.windows || self.system || !self.net.is_empty()
    }

    /// One line per permission, in words, for the store's install dialog.
    pub fn describe(&self) -> Vec<String> {
        let mut v = vec![];
        if self.clipboard {
            v.push(t!("буфер обмена: читать и менять", "clipboard: read and change", ar: "الحافظة: القراءة والتغيير", ja: "クリップボード: 読み取りと変更", pt: "área de transferência: ler e alterar", zh: "剪贴板：读取和修改", es: "portapapeles: leer y cambiar", de: "Zwischenablage: lesen und ändern", fr: "presse-papiers : lire et modifier", tr: "pano: oku ve değiştir", tw: "剪貼簿：讀取與修改", uk: "буфер обміну: читати та змінювати", pl: "schowek: odczyt i zmiana").to_string());
        }
        if self.windows {
            v.push(t!("окна: видеть, переключать, двигать и закрывать", "windows: see, switch, move and close", ar: "النوافذ: العرض والتبديل والنقل والإغلاق", ja: "ウィンドウ: 表示、切り替え、移動、閉じる", pt: "janelas: ver, alternar, mover e fechar", zh: "窗口：查看、切换、移动和关闭", es: "ventanas: ver, cambiar, mover y cerrar", de: "Fenster: ansehen, wechseln, verschieben und schließen", fr: "fenêtres : afficher, basculer, déplacer et fermer", tr: "pencereler: gör, değiştir, taşı ve kapat", tw: "視窗：檢視、切換、移動與關閉", uk: "вікна: бачити, перемикати, переміщувати й закривати", pl: "okna: podgląd, przełączanie, przenoszenie i zamykanie").to_string());
        }
        if self.system {
            v.push(t!("система: процессор, память, батарея, громкость и музыка", "system: CPU, memory, battery, volume and media", ar: "النظام: وحدة المعالجة المركزية والذاكرة والبطارية ومستوى الصوت والوسائط", ja: "システム: CPU、メモリ、バッテリー、音量、メディア", pt: "sistema: CPU, memória, bateria, volume e mídia", zh: "系统：CPU、内存、电池、音量和媒体", es: "sistema: CPU, memoria, batería, volumen y multimedia", de: "System: CPU, Arbeitsspeicher, Akku, Lautstärke und Medien", fr: "système : processeur, mémoire, batterie, volume et médias", tr: "sistem: CPU, bellek, pil, ses ve medya", tw: "系統：CPU、記憶體、電池、音量與媒體", uk: "система: процесор, пам'ять, батарея, гучність і медіа", pl: "system: procesor, pamięć, bateria, głośność i multimedia").to_string());
        }
        if self.keyboard {
            v.push(t!("клавиатура: нажимать клавиши и печатать текст, сокращения", "keyboard: press keys and type text, text expansions", ar: "لوحة المفاتيح: ضغط المفاتيح وكتابة النص وتوسيعات النص", ja: "キーボード: キー入力と文字入力、テキスト展開", pt: "teclado: pressionar teclas e digitar texto, expansões", zh: "键盘：按键和输入文字、文本扩展", es: "teclado: pulsar teclas, escribir texto y expansiones de texto", de: "Tastatur: Tasten drücken und Text eingeben, Textkürzel", fr: "clavier : appuyer sur des touches, saisir du texte et développer du texte", tr: "klavye: tuşlara bas, yazı yaz, metin genişlet", tw: "鍵盤：按鍵與輸入文字、文字擴展", uk: "клавіатура: натискати клавіші та вводити текст, скорочення", pl: "klawiatura: naciskanie klawiszy i wpisywanie tekstu, rozwijanie skrótów tekstowych").to_string());
        }
        if !self.net.is_empty() {
            v.push(tf!("сеть: только {}", "network: only {}", ar: "الشبكة: {} فقط", ja: "ネットワーク: {} のみ", pt: "rede: apenas {}", zh: "网络：仅 {}", es: "red: solo {}", de: "Netzwerk: nur {}", fr: "réseau : uniquement {}", tr: "ağ: yalnızca {}", tw: "網路：僅限 {}", uk: "мережа: лише {}", pl: "sieć: tylko {}", self.net.join(", ")));
        }
        v
    }
}

pub(super) fn need(ok: bool, perm: &str) -> Res<()> {
    if ok {
        Ok(())
    } else {
        Err(tf!("нужно разрешение «{perm}»: добавьте в шапку мода строку // permissions: {perm}", "the permission \"{perm}\" is needed: add // permissions: {perm} to the mod's head comment", ar: "الإذن \"{perm}\" مطلوب: أضف // permissions: {perm} إلى تعليق رأس الإضافة", ja: "権限「{perm}」が必要です: MOD の先頭コメントに // permissions: {perm} を追加してください", pt: "é preciso a permissão \"{perm}\": adicione // permissions: {perm} ao comentário inicial do mod", zh: "需要权限“{perm}”：在模组开头注释里加上 // permissions: {perm}", es: "hace falta el permiso \"{perm}\": añade // permissions: {perm} al comentario inicial del mod", de: "Die Berechtigung „{perm}“ ist erforderlich: Fügen Sie // permissions: {perm} zum Kopfkommentar des Mods hinzu", fr: "l’autorisation « {perm} » est requise : ajoutez // permissions : {perm} au commentaire d’en-tête du mod", tr: "\"{perm}\" izni gerekiyor: modun başındaki yoruma // permissions: {perm} ekle", tw: "需要「{perm}」權限：請在模組開頭註解加入 // permissions: {perm}", uk: "потрібен дозвіл «{perm}»: додайте в заголовок мода рядок // permissions: {perm}", pl: "wymagane jest uprawnienie „{perm}”: dodaj // permissions: {perm} do komentarza na początku moda").into())
    }
}

fn host_of(rest: &str) -> Option<String> {
    let host = rest.split(['/', '?', '#']).next()?;
    // no user@, \ or %xx: nothing curl could read differently than this does
    let (host, port) = host.split_once(':').unwrap_or((host, ""));
    (!host.is_empty() && host.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_')) && port.chars().all(|c| c.is_ascii_digit())).then(|| host.to_ascii_lowercase())
}

/// The host of an https URL, lower case.
pub(super) fn url_host(url: &str) -> Option<String> {
    host_of(url.strip_prefix("https://")?)
}

