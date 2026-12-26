//! Lyrics: fetching them from LRCLIB, reading their timestamps, and picking the lines to show.
use windows::Data::Json::JsonObject;
use windows::Foundation::Uri;
use windows::Web::Http::{HttpClient, HttpStatusCode};
use windows::core::{HSTRING, Result, h};

/// Shown as the current line while nobody sings.
pub const NOTE: &str = "♪";
const MAX_OFF_MS: f64 = 10_000.0;

#[derive(Debug, PartialEq)]
pub struct Line {
    pub at_ms: i64,
    pub text: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Track {
    pub artist: String,
    pub title: String,
    pub len_ms: i64,
}

pub enum State {
    Loading,
    Synced(Vec<Line>),
    NotFound,
    Offline,
}

/// An instrumental gap (a line without words) shows as a note.
fn line(at_ms: i64, text: &str) -> Line {
    let text = text.trim();
    Line { at_ms, text: if text.is_empty() { NOTE } else { text }.into() }
}

/// "01:23.45" in ms. The fraction may have any number of digits.
fn stamp(s: &str) -> Option<i64> {
    let (min, rest) = s.split_once(':')?;
    let (sec, frac) = rest.split_once('.').unwrap_or((rest, "0"));
    let ms = format!("{frac:0<3}").get(..3)?.parse::<u32>().ok()?;
    Some((i64::from(min.parse::<u32>().ok()?) * 60 + i64::from(sec.parse::<u32>().ok()?)) * 1000 + i64::from(ms))
}

fn parse_lrc(text: &str) -> Vec<Line> {
    let mut out = Vec::new();
    for mut rest in text.lines() {
        let mut stamps = Vec::new(); // a repeated line carries several
        while let Some((at, tail)) = rest.strip_prefix('[').and_then(|r| r.split_once(']')).and_then(|(s, tail)| Some((stamp(s)?, tail))) {
            stamps.push(at);
            rest = tail;
        }
        out.extend(stamps.into_iter().map(|at| line(at, rest)));
    }
    out.sort_by_key(|l| l.at_ms);
    out
}

/// Lyrics for a song of this length (0 or none given: unknown). LRCLIB also has previews and live recordings, whose lines
/// come at other times; Spotify's own cut can still be a few seconds off.
fn fits(song: &JsonObject, len_ms: i64) -> bool {
    len_ms == 0 || song.GetNamedNumber(h!("duration")).ok().is_none_or(|s| (s * 1000.0 - len_ms as f64).abs() <= MAX_OFF_MS)
}

/// The artist names to look for: all of them as Spotify gives them, then only the first one.
fn artists(artist: &str) -> Vec<&str> {
    std::iter::once(artist).chain(artist.split_once(", ").map(|(first, _)| first)).collect()
}

/// What stands there instead of lyrics.
fn message(state: &State) -> [&'static str; 2] {
    match state {
        State::NotFound => [
            t!("(◕︿◕✿) О нет, текста нет!", "(◕︿◕✿) Oh no, no lyrics!", ja: "(◕︿◕✿) あれ、歌詞がない！", pt: "(◕︿◕✿) Ah não, sem letra!", zh: "(◕︿◕✿) 呜呜，没有歌词！", cs: "(◕︿◕✿) Ach ne, žádný text!", es: "(◕︿◕✿) ¡Ay, no hay letra!", de: "(◕︿◕✿) Oh nein, keine Lyrics!", fr: "(◕︿◕✿) Oh non, pas de paroles !", tr: "(◕︿◕✿) Olamaz, söz yok!", tw: "(◕︿◕✿) 嗚嗚，沒有歌詞！", ko: "(◕︿◕✿) 이런, 가사가 없어요!", uk: "(◕︿◕✿) Ой, тексту немає!", pl: "(◕︿◕✿) O nie, brak tekstu!"),
            t!("Тогда просто напеваем ♪", "Let's just hum along ♪", ja: "ハミングしよう ♪", pt: "Vamos só cantarolar ♪", zh: "那就一起哼吧 ♪", cs: "Tak si aspoň broukejme ♪", es: "Pues la tarareamos ♪", de: "Dann summen wir eben mit ♪", fr: "Alors on fredonne ♪", tr: "O zaman mırıldanalım ♪", tw: "那就一起哼吧 ♪", ko: "그냥 흥얼거려요 ♪", uk: "Тоді просто наспівуймо ♪", pl: "To po prostu nućmy ♪"),
        ],
        State::Offline => [
            t!("(◕︿◕✿) Нет сети, нет текста", "(◕︿◕✿) No internet, no lyrics", ja: "(◕︿◕✿) オフラインで歌詞なし", pt: "(◕︿◕✿) Sem internet, sem letra", zh: "(◕︿◕✿) 没有网络，没有歌词", cs: "(◕︿◕✿) Bez internetu není text", es: "(◕︿◕✿) Sin conexión no hay letra", de: "(◕︿◕✿) Kein Netz, keine Lyrics", fr: "(◕︿◕✿) Pas de réseau, pas de paroles", tr: "(◕︿◕✿) İnternet yok, söz yok", tw: "(◕︿◕✿) 沒有網路，沒有歌詞", ko: "(◕︿◕✿) 인터넷이 없어 가사도 없어요", uk: "(◕︿◕✿) Немає мережі, немає тексту", pl: "(◕︿◕✿) Nie ma internetu, nie ma tekstu"),
            t!("Скоро попробую ещё раз", "I'll try again in a moment", ja: "すぐにもう一度試します", pt: "Já tento de novo", zh: "我马上再试一次", cs: "Za chvíli to zkusím znovu", es: "Enseguida lo intento otra vez", de: "Ich versuch's gleich nochmal", fr: "Je réessaie dans un instant", tr: "Birazdan yeniden denerim", tw: "我馬上再試一次", ko: "잠시 후 다시 시도할게요", uk: "Скоро спробую ще раз", pl: "Za chwilę spróbuję ponownie"),
        ],
        _ => [NOTE, ""],
    }
}

/// Whether the song has lyrics to show. None: not known yet.
pub fn found(state: &State) -> Option<bool> {
    match state {
        State::Loading => None,
        State::Synced(_) => Some(true),
        State::NotFound | State::Offline => Some(false),
    }
}

/// The two lines on the bar: the current one and the next.
pub fn pair(state: &State, pos_ms: i64) -> [String; 2] {
    let State::Synced(lines) = state else { return message(state).map(Into::into) };
    let next = lines.partition_point(|l| l.at_ms <= pos_ms);
    let at = |i: usize| lines.get(i).map(|l| l.text.clone());
    [next.checked_sub(1).and_then(at).unwrap_or(NOTE.into()), at(next).unwrap_or_default()]
}

/// The whole text, and which line of it is the current one (-1: none yet).
pub fn all(state: &State, pos_ms: i64) -> (Vec<String>, i32) {
    let State::Synced(lines) = state else { return (message(state).map(Into::into).into(), 0) };
    (lines.iter().map(|l| l.text.clone()).collect(), lines.partition_point(|l| l.at_ms <= pos_ms) as i32 - 1)
}

fn get(url: &str) -> Result<(HttpStatusCode, String)> {
    let client = HttpClient::new()?;
    client.DefaultRequestHeaders()?.UserAgent()?.TryParseAdd(&concat!("rusty-lyrics/", env!("CARGO_PKG_VERSION")).into())?;
    let answer = client.GetAsync(&Uri::CreateUri(&url.into())?)?.join()?;
    Ok((answer.StatusCode()?, answer.Content()?.ReadAsStringAsync()?.join()?.to_string()))
}

fn escape(s: &str) -> String {
    Uri::EscapeComponent(&HSTRING::from(s)).unwrap_or_default().to_string()
}

pub fn lrclib(track: &Track) -> State {
    // the exact length first, then any that is close
    let exact = format!("&duration={}", (track.len_ms + 500) / 1000);
    for (len, artist) in [exact.as_str(), ""].into_iter().flat_map(|len| artists(&track.artist).into_iter().map(move |a| (len, a))) {
        match get(&format!("https://lrclib.net/api/get?artist_name={}&track_name={}{len}", escape(artist), escape(&track.title))) {
            Ok((HttpStatusCode::Ok, body)) => {
                let Ok(song) = JsonObject::Parse(&body.into()) else { continue };
                let lines = parse_lrc(&song.GetNamedString(h!("syncedLyrics")).unwrap_or_default().to_string()); // null: only plain lyrics
                if !lines.is_empty() && fits(&song, track.len_ms) {
                    return State::Synced(lines);
                }
            }
            // the service does not know the song (404) or cannot look for it (400: no artist)
            Ok((s, _)) if s.0 / 100 == 4 && s != HttpStatusCode::TooManyRequests => {}
            _ => return State::Offline,
        }
    }
    State::NotFound
}

#[cfg(test)]
mod tests {
    use super::*;

    fn l(at_ms: i64, text: &str) -> Line {
        Line { at_ms, text: text.into() }
    }

    #[test]
    fn parses_lrc() {
        let s = "[ar:Test]\n[00:01.50] Hi\n[00:03.5][00:10.050]Yo\n[00:05.00]\n[xx:yy]broken\n";
        assert_eq!(parse_lrc(s), [l(1500, "Hi"), l(3500, "Yo"), l(5000, "♪"), l(10050, "Yo")]);
    }

    #[test]
    fn lrc_text_may_contain_brackets_and_long_minutes() {
        assert_eq!(parse_lrc("[100:00.00][Chorus] Hey\r\n"), [l(6_000_000, "[Chorus] Hey")]);
        assert!(parse_lrc("[-1:00.00]a\n[00:-5.00]b\n[999999999999999999:00.00]c\n[00:01.ä]d").is_empty());
    }

    #[test]
    fn artists_falls_back_to_first() {
        assert_eq!(artists("Queen"), ["Queen"]);
        assert_eq!(artists("Tyler, The Creator"), ["Tyler, The Creator", "Tyler"]);
    }

    #[test]
    fn the_lines_follow_the_position() {
        let s = State::Synced(vec![l(1000, "a"), l(3000, "b"), l(5000, "c")]);
        for (pos, now, next, i) in [(0, "♪", "a", -1), (1000, "a", "b", 0), (2999, "a", "b", 0), (5000, "c", "", 2)] {
            assert_eq!(pair(&s, pos), [now, next]);
            assert_eq!(all(&s, pos), (vec!["a".into(), "b".into(), "c".into()], i));
        }
    }

    #[test]
    fn without_lyrics_both_places_say_so() {
        for state in [State::NotFound, State::Offline] {
            let two = pair(&state, 9);
            assert!(two[0].starts_with("(◕︿◕✿)") && !two[1].is_empty());
            assert_eq!(all(&state, 9), (two.to_vec(), 0));
        }
        assert_eq!(pair(&State::Loading, 0), [NOTE, ""]);
    }

    #[test]
    #[ignore = "asks the real service"]
    fn the_real_service_answers() {
        let t = |artist: &str, title: &str, len_ms| Track { artist: artist.into(), title: title.into(), len_ms };
        for song in [t("Queen", "Bohemian Rhapsody", 354_000), t("Queen, Nobody", "Bohemian Rhapsody", 354_000), t("Peter Fox", "Haus am See", 225_000)] {
            assert!(matches!(lrclib(&song), State::Synced(l) if l.len() > 10), "{song:?}");
        }
        // LRCLIB has this song at 216 s: 9 s off is another cut, 59 s off another recording
        for unknown in [t("Peter Fox", "Haus am See", 275_000), t("zzqqxx", "nonexistent zzqq", 100_000), t("", "nonexistent & zzqq", 0)] {
            assert!(matches!(lrclib(&unknown), State::NotFound), "{unknown:?}");
        }
    }
}
