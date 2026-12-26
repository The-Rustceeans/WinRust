//! The settings as the user sees them: their names, what there is to choose from, and what each choice writes into the file.
//! The menu and the settings window both show this one list.
use crate::settings::{Click, Monitors, Settings};

pub struct Pick {
    pub name: String,
    pub word: String,
    pub on: bool,
}

/// A setting. Without picks it is a switch.
pub struct Opt {
    pub name: &'static str,
    pub key: &'static str,
    pub picks: Vec<Pick>,
    pub on: bool,
    pub menu: bool, // it is in the menu, too
}

impl Opt {
    /// What a click on a switch writes.
    pub fn other(&self) -> &'static str {
        if self.on { "off" } else { "on" }
    }
}

fn pick(name: impl Into<String>, word: impl ToString, on: bool) -> Pick {
    Pick { name: name.into(), word: word.to_string(), on }
}

/// Numbers to choose from. One that the user wrote into the file is there as well, in its place.
fn numbers<T: Copy + Ord + ToString>(all: &[T], now: T, name: impl Fn(T) -> String) -> Vec<Pick> {
    let mut all = all.to_vec();
    if !all.contains(&now) { all.push(now); }
    all.sort_unstable();
    all.into_iter().map(|n| pick(name(n), n, n == now)).collect()
}

fn choice(name: &'static str, key: &'static str, menu: bool, picks: Vec<Pick>) -> Opt {
    Opt { name, key, picks, on: false, menu }
}

fn switch(name: &'static str, key: &'static str, menu: bool, on: bool) -> Opt {
    Opt { name, key, picks: vec![], on, menu }
}

fn pause(secs: u64) -> String {
    match secs {
        0 => t!("Никогда", "Never", ja: "なし", pt: "Nunca", zh: "从不", cs: "Nikdy", es: "Nunca", de: "Nie", fr: "Jamais", tr: "Asla", tw: "永不", ko: "안 함", uk: "Ніколи", it: "Mai").into(),
        60 => t!("1 минута", "1 minute", ja: "1 分", pt: "1 minuto", zh: "1 分钟", cs: "1 minuta", es: "1 minuto", de: "1 Minute", fr: "1 minute", tr: "1 dakika", tw: "1 分鐘", ko: "1분", uk: "1 хвилина", it: "1 minuto").into(),
        n => tf!("{} с", "{} seconds", ja: "{} 秒", pt: "{} segundos", zh: "{} 秒", cs: "{} s", es: "{} segundos", de: "{} Sekunden", fr: "{} secondes", tr: "{} saniye", tw: "{} 秒", ko: "{}초", uk: "{} с", it: "{} secondi", n),
    }
}

/// How much earlier (or, below 0, later) than the song says the lyrics come.
fn shift(ms: i64) -> String {
    let secs = ms.unsigned_abs() as f64 / 1000.0;
    match ms {
        0 => t!("Точно по песне", "As timed", ja: "そのまま", pt: "Como na música", zh: "与歌曲同步", cs: "Podle skladby", es: "Como en la canción", de: "Wie im Lied", fr: "Comme la chanson", tr: "Şarkıyla aynı", tw: "與歌曲同步", ko: "노래에 맞춤", uk: "Точно за піснею", it: "Come da tempi").into(),
        1.. => tf!("На {} с раньше", "{} s earlier", ja: "{} 秒早く", pt: "{} s antes", zh: "提前 {} 秒", cs: "O {} s dříve", es: "{} s antes", de: "{} s früher", fr: "{} s plus tôt", tr: "{} sn önce", tw: "提前 {} 秒", ko: "{}초 빠르게", uk: "На {} с раніше", it: "{} s prima", secs),
        _ => tf!("На {} с позже", "{} s later", ja: "{} 秒遅く", pt: "{} s depois", zh: "延后 {} 秒", cs: "O {} s později", es: "{} s después", de: "{} s später", fr: "{} s plus tard", tr: "{} sn sonra", tw: "延後 {} 秒", ko: "{}초 느리게", uk: "На {} с пізніше", it: "{} s dopo", secs),
    }
}

/// All of them in groups, each with its title.
pub fn all(s: &Settings) -> Vec<(&'static str, Vec<Opt>)> {
    let monitors = |name: &str, word, of| pick(name, word, s.monitors == of);
    let click = |name: &str, word, of| pick(name, word, s.click == of);
    vec![
        ("", vec![
            switch(t!("Показывать текст песен", "Show lyrics", ja: "歌詞を表示", pt: "Mostrar letras", zh: "显示歌词", cs: "Zobrazovat texty", es: "Mostrar letras", de: "Lyrics anzeigen", fr: "Afficher les paroles", tr: "Şarkı sözlerini göster", tw: "顯示歌詞", ko: "가사 표시", uk: "Показувати тексти пісень", it: "Mostra il testo"), "show", false, s.show),
            choice(t!("Место на панели", "Place on the bar", ja: "バー上の位置", pt: "Lugar na barra", zh: "在任务栏上的位置", cs: "Místo na liště", es: "Lugar en la barra", de: "Platz auf der Leiste", fr: "Place sur la barre", tr: "Çubuktaki yeri", tw: "在工作列上的位置", ko: "작업 표시줄 위치", uk: "Місце на панелі", it: "Posizione sulla barra"), "side", false, vec![
                pick(t!("Слева", "At the left end", ja: "左端", pt: "Na ponta esquerda", zh: "最左端", cs: "Na levém konci", es: "En el extremo izquierdo", de: "Am linken Ende", fr: "À l’extrémité gauche", tr: "Sol uçta", tw: "最左端", ko: "왼쪽 끝", uk: "Ліворуч", it: "All'estremità sinistra"), "left", s.left),
                pick(t!("Рядом с треем", "Beside the tray", ja: "トレイの隣", pt: "Ao lado da bandeja", zh: "托盘旁边", cs: "Vedle oznamovací oblasti", es: "Junto a la bandeja", de: "Neben dem Infobereich", fr: "À côté de la zone de notification", tr: "Tepsinin yanında", tw: "系統匣旁邊", ko: "트레이 옆", uk: "Поруч із треєм", it: "Accanto all'area di notifica"), "right", !s.left),
            ]),
            choice(t!("Показывать на", "Show on", ja: "表示するモニター", pt: "Mostrar em", zh: "显示在", cs: "Zobrazit na", es: "Mostrar en", de: "Anzeigen auf", fr: "Afficher sur", tr: "Gösterileceği yer", tw: "顯示在", ko: "표시할 모니터", uk: "Показувати на", it: "Mostra su"), "monitors", true, vec![
                monitors(t!("Все мониторы", "All monitors", ja: "すべてのモニター", pt: "Todos os monitores", zh: "所有显示器", cs: "Všechny monitory", es: "Todos los monitores", de: "Alle Monitore", fr: "Tous les écrans", tr: "Tüm monitörler", tw: "所有顯示器", ko: "모든 모니터", uk: "Усі монітори", it: "Tutti i monitor"), "all", Monitors::All),
                monitors(t!("Только основной монитор", "Primary monitor only", ja: "メイン モニターのみ", pt: "Apenas o monitor principal", zh: "仅主显示器", cs: "Jen hlavní monitor", es: "Solo el monitor principal", de: "Nur Hauptmonitor", fr: "Écran principal uniquement", tr: "Yalnızca ana monitör", tw: "僅主要顯示器", ko: "주 모니터만", uk: "Лише основний монітор", it: "Solo monitor principale"), "primary", Monitors::Primary),
                monitors(t!("Только остальные мониторы", "Other monitors only", ja: "メイン以外のモニターのみ", pt: "Apenas os outros monitores", zh: "仅其他显示器", cs: "Jen ostatní monitory", es: "Solo los demás monitores", de: "Nur andere Monitore", fr: "Autres écrans uniquement", tr: "Yalnızca diğer monitörler", tw: "僅其他顯示器", ko: "다른 모니터만", uk: "Лише інші монітори", it: "Solo altri monitor"), "others", Monitors::Others),
            ]),
        ]),
        (t!("Текст", "Text", ja: "文字", pt: "Texto", zh: "文字", cs: "Text", es: "Texto", de: "Text", fr: "Texte", tr: "Metin", tw: "文字", ko: "텍스트", uk: "Текст", it: "Testo"), vec![
            choice(t!("Размер", "Size", ja: "サイズ", pt: "Tamanho", zh: "大小", cs: "Velikost", es: "Tamaño", de: "Größe", fr: "Taille", tr: "Boyut", tw: "大小", ko: "크기", uk: "Розмір", it: "Dimensione"), "size", false, numbers(&[80, 90, 100, 110, 120, 130], s.size, |n| format!("{n} %"))),
            choice(t!("Ширина", "Width", ja: "幅", pt: "Largura", zh: "宽度", cs: "Šířka", es: "Ancho", de: "Breite", fr: "Largeur", tr: "Genişlik", tw: "寬度", ko: "너비", uk: "Ширина", it: "Larghezza"), "width", false, numbers(&[200, 240, 300, 360, 420, 500, 600], s.width, |n| format!("{n} px"))),
            choice(t!("Строки", "Lines", ja: "行数", pt: "Linhas", zh: "行数", cs: "Řádky", es: "Líneas", de: "Zeilen", fr: "Lignes", tr: "Satırlar", tw: "行數", ko: "줄 수", uk: "Рядки", it: "Linee"), "lines", false, vec![
                pick(t!("Только текущая", "Only the current one", ja: "現在の行のみ", pt: "Só a atual", zh: "仅当前行", cs: "Jen aktuální", es: "Solo la actual", de: "Nur die aktuelle", fr: "Seulement l’actuelle", tr: "Yalnızca geçerli satır", tw: "僅目前這行", ko: "현재 줄만", uk: "Лише поточний", it: "Solo quella attuale"), "1", s.one),
                pick(t!("Текущая и следующая", "Current and next", ja: "現在の行と次の行", pt: "Atual e próxima", zh: "当前行和下一行", cs: "Aktuální a další", es: "Actual y siguiente", de: "Aktuelle und nächste", fr: "Actuelle et suivante", tr: "Geçerli ve sonraki", tw: "目前與下一行", ko: "현재 줄과 다음 줄", uk: "Поточний і наступний", it: "Attuale e successiva"), "2", !s.one),
            ]),
            choice(t!("Время", "Timing", ja: "タイミング", pt: "Tempo", zh: "时间", cs: "Časování", es: "Sincronización", de: "Zeitpunkt", fr: "Synchronisation", tr: "Zamanlama", tw: "時間", ko: "타이밍", uk: "Час", it: "Sincronizzazione"), "offset", false, numbers(&[-2000, -1000, -500, -250, 0, 250, 500, 1000, 2000], s.offset, shift)),
        ]),
        (t!("Когда скрывать", "When to hide", ja: "隠すとき", pt: "Quando ocultar", zh: "何时隐藏", cs: "Kdy skrýt", es: "Cuándo ocultar", de: "Wann ausblenden", fr: "Quand masquer", tr: "Ne zaman gizlensin", tw: "何時隱藏", ko: "숨길 때", uk: "Коли ховати", it: "Quando nascondere"), vec![
            choice(t!("Скрывать после паузы", "Hide after a pause of", ja: "一時停止後に隠すまで", pt: "Ocultar após pausa de", zh: "暂停多久后隐藏", cs: "Skrýt po pauze", es: "Ocultar tras una pausa de", de: "Ausblenden nach einer Pause von", fr: "Masquer après une pause de", tr: "Duraklatınca gizleme süresi", tw: "暫停多久後隱藏", ko: "일시 중지 후 숨기기", uk: "Ховати після паузи", it: "Nascondi dopo una pausa di"), "hide", true, {
                let mut all = numbers(&[10, 30, 60, 0], s.hide, pause);
                all.rotate_left(1); // "never" last
                all
            }),
            switch(t!("Скрывать, если текста нет", "Hide when there are no lyrics", ja: "歌詞がないときは隠す", pt: "Ocultar quando não houver letra", zh: "没有歌词时隐藏", cs: "Skrýt, když chybí text", es: "Ocultar si no hay letra", de: "Ausblenden, wenn es keine Lyrics gibt", fr: "Masquer s’il n’y a pas de paroles", tr: "Söz yoksa gizle", tw: "沒有歌詞時隱藏", ko: "가사가 없으면 숨기기", uk: "Ховати, якщо немає тексту", it: "Nascondi quando non c'è testo"), "hide_no_lyrics", true, s.hide_no_lyrics),
        ]),
        (t!("Мышь", "Mouse", ja: "マウス", pt: "Mouse", zh: "鼠标", cs: "Myš", es: "Ratón", de: "Maus", fr: "Souris", tr: "Fare", tw: "滑鼠", ko: "마우스", uk: "Миша", it: "Mouse"), vec![
            switch(t!("Карточка при наведении", "Preview on hover", ja: "マウスを置くとプレビュー", pt: "Prévia ao passar o mouse", zh: "悬停时显示预览", cs: "Náhled po najetí myší", es: "Vista previa al pasar el ratón", de: "Vorschau beim Darüberfahren", fr: "Aperçu au survol", tr: "Üzerine gelince önizleme", tw: "停留時顯示預覽", ko: "마우스를 올리면 미리 보기", uk: "Картка при наведенні", it: "Anteprima al passaggio del mouse"), "card", true, s.card),
            choice(t!("Левый клик", "Left click", ja: "左クリック", pt: "Clique esquerdo", zh: "左键点击", cs: "Levé kliknutí", es: "Clic izquierdo", de: "Linksklick", fr: "Clic gauche", tr: "Sol tıklama", tw: "左鍵點擊", ko: "왼쪽 클릭", uk: "Ліве клацання", it: "Clic sinistro"), "click", true, vec![
                click(t!("Ничего не делает", "Does nothing", ja: "何もしない", pt: "Não faz nada", zh: "无操作", cs: "Nedělá nic", es: "No hace nada", de: "Macht nichts", fr: "Ne fait rien", tr: "Hiçbir şey yapmaz", tw: "無動作", ko: "아무 동작 안 함", uk: "Нічого не робить", it: "Non fa nulla"), "nothing", Click::Nothing),
                click(t!("Открывает Spotify", "Opens Spotify", ja: "Spotify を開く", pt: "Abre o Spotify", zh: "打开 Spotify", cs: "Otevře Spotify", es: "Abre Spotify", de: "Öffnet Spotify", fr: "Ouvre Spotify", tr: "Spotify’ı açar", tw: "開啟 Spotify", ko: "Spotify 열기", uk: "Відкриває Spotify", it: "Apre Spotify"), "spotify", Click::Spotify),
                click(t!("Пауза и воспроизведение", "Pauses and plays", ja: "一時停止 / 再生", pt: "Pausa e reproduz", zh: "暂停 / 播放", cs: "Pozastaví a přehraje", es: "Pausa y reproduce", de: "Pausiert und spielt ab", fr: "Met en pause et relance", tr: "Duraklatır ve oynatır", tw: "暫停 / 播放", ko: "일시 중지 / 재생", uk: "Пауза та відтворення", it: "Mette in pausa e riproduce"), "pause", Click::Pause),
            ]),
        ]),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::tests::{FIRST, after};

    fn flat(s: &Settings) -> Vec<Opt> {
        all(s).into_iter().flat_map(|g| g.1).collect()
    }

    #[test]
    fn what_is_picked_is_what_is_ticked_the_next_time() {
        for (r, o) in flat(&FIRST).iter().enumerate() {
            if o.picks.is_empty() {
                assert_eq!(flat(&after(o.key, o.other()))[r].on, !o.on, "{}", o.key);
            }
            for (i, p) in o.picks.iter().enumerate() {
                let now = &flat(&after(o.key, &p.word))[r].picks;
                assert_eq!(now.iter().map(|p| p.on).collect::<Vec<_>>(), (0..o.picks.len()).map(|n| n == i).collect::<Vec<_>>(), "{} = {}", o.key, p.word);
            }
        }
    }

    #[test]
    fn a_number_of_the_users_own_stands_in_its_place() {
        let picks = |s: Settings, key| flat(&s).into_iter().find(|o| o.key == key).unwrap().picks.into_iter().map(|p| (p.word, p.on)).collect::<Vec<_>>();
        let of = |all: &[&str], on: &str| all.iter().map(|w| (w.to_string(), *w == on)).collect::<Vec<_>>();
        assert_eq!(picks(Settings { hide: 45, ..FIRST }, "hide"), of(&["10", "30", "45", "60", "0"], "45"));
        assert_eq!(picks(Settings { hide: 0, ..FIRST }, "hide"), of(&["10", "30", "60", "0"], "0"));
        assert_eq!((shift(0), shift(250), shift(-1500)), ("Точно по песне".into(), "На 0.25 с раньше".into(), "На 1.5 с позже".into()));
    }
}
