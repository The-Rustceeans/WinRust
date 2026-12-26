//! rust-settings: live wallpapers. With Wallpaper Engine installed, it plays them: every Workshop subscription (scenes, web
//! pages and videos; a new one shows up the next time Settings opens) and the user's own videos (Videos\WinRust Wallpapers)
//! go to it through its command line (`-control openWallpaper`), and what it shows is read from its config.json. Without
//! it there are only the user's own videos, played by rs-wallpaper.exe next to this exe.

use super::*;
use std::{cell::Cell, io::Read, path::Path, path::PathBuf};
use winrust_common::live_wallpaper::{Live, displays};


mod engine;
mod grid;
use grid::grid;
pub(crate) use grid::{PER_LINE, tile, toggle_all, trash};
mod remove;
pub use engine::{engine, open_engine};
use engine::{engine_play, engine_preview, engine_rows, engine_shown, same};
pub use remove::remove;
pub(crate) use remove::{in_own, remove_hit};

pub(super) use winrust_common::startup::RUN_KEY as RUN;
pub(super) const RUN_NAME: &str = "WinRustWallpaper";
const VOLUMES: [u32; 5] = [0, 25, 50, 75, 100];
const SPEEDS: [u32; 6] = [50, 75, 100, 125, 150, 200];
/// What Media Foundation plays without extra codecs.
const EXTS: [&str; 4] = ["mp4", "m4v", "mov", "wmv"];
pub fn filter() -> String {
    format!("{}\0*.mp4;*.m4v;*.mov;*.wmv", winrust_common::t!("Видео", "Video", ar: "الفيديو", zh: "视频", tw: "影片", ja: "動画", pt: "Vídeo", cs: "Video", es: "Vídeo", de: "Videos", fr: "Vidéos", tr: "Video", ko: "비디오", uk: "Відео", it: "Video"))
}

thread_local! { pub(super) static SCREEN: Cell<usize> = const { Cell::new(1) } } // n = the n-th display (the first to begin with), 0 = all

#[derive(Clone)]
pub struct Video {
    pub title: String,
    pub path: String,
    pub preview: Option<PathBuf>,
}


pub fn is_video(p: &Path) -> bool {
    p.extension().and_then(|e| e.to_str()).is_some_and(|e| EXTS.iter().any(|x| e.eq_ignore_ascii_case(x)))
}

pub(super) fn own_dir() -> Option<PathBuf> {
    thread_local! { static DIR: std::cell::OnceCell<Option<PathBuf>> = const { std::cell::OnceCell::new() }; }
    DIR.with(|c| c.get_or_init(known_videos).clone())
}

fn known_videos() -> Option<PathBuf> {
    use windows::Win32::UI::Shell::{FOLDERID_Videos, KF_FLAG_DEFAULT, SHGetKnownFolderPath};
    unsafe {
        let p = SHGetKnownFolderPath(&FOLDERID_Videos, KF_FLAG_DEFAULT, None).ok()?;
        let dir = p.to_string().ok().map(PathBuf::from);
        windows::Win32::System::Com::CoTaskMemFree(Some(p.0 as _));
        Some(dir?.join("WinRust Wallpapers"))
    }
}

/// The videos in the user's own folder, named after their files.
pub(super) fn own(dir: &Path) -> Vec<Video> {
    let files = std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.is_file() && is_video(p));
    let mut v: Vec<Video> = files.map(|p| Video { title: p.file_stem().unwrap_or_default().to_string_lossy().into_owned(), path: p.to_string_lossy().into_owned(), preview: Some(p) }).collect();
    v.sort_by_key(|v| v.title.to_lowercase());
    v
}

/// Reads until `buf` is full or EOF, so short `read()` calls never skew chunk boundaries.
fn read_chunk(r: &mut impl Read, buf: &mut [u8]) -> std::io::Result<usize> {
    let mut n = 0;
    while n < buf.len() {
        match r.read(&mut buf[n..]) {
            Ok(0) => break,
            Ok(k) => n += k,
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(e),
        }
    }
    Ok(n)
}

fn same_readers(a: &mut impl Read, b: &mut impl Read) -> std::io::Result<bool> {
    const CHUNK: usize = 64 * 1024;
    let (mut ba, mut bb) = (vec![0u8; CHUNK], vec![0u8; CHUNK]);
    loop {
        let na = read_chunk(a, &mut ba)?;
        let nb = read_chunk(b, &mut bb)?;
        if na != nb || ba[..na] != bb[..nb] {
            return Ok(false);
        }
        if na == 0 {
            return Ok(true);
        }
    }
}

/// True when `a` and `b` resolve to the same path or hold the same bytes, compared in 64 KiB chunks.
fn same_file(a: &Path, b: &Path) -> std::io::Result<bool> {
    if let (Ok(ca), Ok(cb)) = (std::fs::canonicalize(a), std::fs::canonicalize(b))
        && ca == cb
    {
        return Ok(true);
    }
    if std::fs::metadata(a)?.len() != std::fs::metadata(b)?.len() {
        return Ok(false);
    }
    let (mut fa, mut fb) = (std::fs::File::open(a)?, std::fs::File::open(b)?);
    same_readers(&mut fa, &mut fb)
}

/// Copies `src` into `dir` (the original may be moved or deleted later). A file already there is reused when it is the
/// same, else the copy gets a number.
fn keep(src: &Path, dir: &Path) -> std::io::Result<PathBuf> {
    std::fs::create_dir_all(dir)?;
    let (stem, ext) = (src.file_stem().unwrap_or_default().to_string_lossy(), src.extension().unwrap_or_default().to_string_lossy());
    let mut n = 1;
    loop {
        let dst = dir.join(if n == 1 { format!("{stem}.{ext}") } else { format!("{stem} ({n}).{ext}") });
        if !dst.exists() {
            // shortcut: copied on the UI thread; wallpaper videos are tens of MB, a progress window when someone adds GBs
            std::fs::copy(src, &dst).inspect_err(|_| { let _ = std::fs::remove_file(&dst); })?;
            return Ok(dst);
        }
        if same_file(&dst, src)? {
            return Ok(dst);
        }
        n += 1;
    }
}

/// Keeps a copy of the user's video and plays it.
pub fn add(src: &Path) -> Result<(), String> {
    if !is_video(src) {
        return Err(t!("Нужно видео: mp4, m4v, mov или wmv", "A video is needed: mp4, m4v, mov or wmv", ar: "يلزم مقطع فيديو: mp4 أو m4v أو mov أو wmv", ja: "動画が必要です: mp4、m4v、mov、wmv", pt: "É preciso um vídeo: mp4, m4v, mov ou wmv", zh: "需要视频文件：mp4、m4v、mov 或 wmv", es: "Se necesita un vídeo: mp4, m4v, mov o wmv", de: "Ein Video wird benötigt: mp4, m4v, mov oder wmv", fr: "Il faut une vidéo : mp4, m4v, mov ou wmv", tr: "Video gerekli: mp4, m4v, mov veya wmv", tw: "需要影片：mp4、m4v、mov 或 wmv", ko: "동영상이 필요합니다: mp4, m4v, mov, wmv", uk: "Потрібне відео: mp4, m4v, mov або wmv", it: "Serve un video: mp4, m4v, mov o wmv").into());
    }
    let dir = own_dir().ok_or_else(|| "Videos?".to_string())?;
    let dst = keep(src, &dir).map_err(|e| e.to_string())?;
    play(Some(&dst.to_string_lossy()))
}

/// The frame Windows shows for a video in a folder.
pub fn thumbnail(path: &Path, size: i32) -> Option<HBITMAP> {
    use windows::Win32::{Foundation::SIZE, UI::Shell::{IShellItemImageFactory, SHCreateItemFromParsingName, SIIGBF_THUMBNAILONLY}};
    use windows::core::HSTRING;
    unsafe {
        let item: IShellItemImageFactory = SHCreateItemFromParsingName(&HSTRING::from(path), None).ok()?;
        item.GetImage(SIZE { cx: size, cy: size }, SIIGBF_THUMBNAILONLY).ok().map(|b| b.0 as HBITMAP)
    }
}


/// The key of the `n`th display; None = all of them (0).
pub fn key(n: usize) -> Option<String> {
    displays().into_iter().nth(n.checked_sub(1)?).map(|d| d.key)
}

/// The key of the display the rows act on; None = all of them.
fn screen() -> Option<String> {
    key(SCREEN.get())
}

pub fn chosen(live: &Live, path: &str) -> bool {
    if let Some(exe) = engine() {
        return engine_shown(&exe, SCREEN.get()).iter().any(|s| same(path, s));
    }
    screen().map_or(live.video == path, |m| live.video_for(&m) == Some(path))
}

/// The display the rows act on: the `n`th one, 0 = all of them.
pub fn picked() -> usize {
    SCREEN.get()
}

/// The still picture standing for the video that plays on the `n`th display (0 = any), for the preview box. None = no video.
pub fn shown(live: &Live, n: usize) -> Option<(Option<PathBuf>, Option<std::time::SystemTime>)> {
    if let Some(exe) = engine() {
        let file = engine_shown(&exe, n).into_iter().find(|f| !f.is_empty())?;
        return Some((engine_preview(&file), None));
    }
    let path = match key(n) {
        Some(m) => live.video_for(&m)?,
        None => Some(live.video.as_str()).filter(|v| !v.is_empty()).or_else(|| live.per.iter().map(|(_, v)| v.as_str()).find(|v| !v.is_empty()))?,
    };
    let dir = Path::new(path).parent()?;
    // a video of the user's own has no preview file: the video stands for itself
    let preview = ["preview.jpg", "preview.gif", "preview.png"].iter().map(|n| dir.join(n)).find(|p| p.is_file()).or_else(|| Some(path.into()));
    Some((preview, None))
}

/// Plays `video` on the chosen display (None: stops it), starts the player and keeps it starting at sign-in.
pub fn play(video: Option<&str>) -> Result<(), String> {
    if let Some(exe) = engine() {
        engine_play(&exe, video);
        return Ok(());
    }
    let exe = std::env::current_exe().map_err(|e| e.to_string())?.with_file_name("rs-wallpaper.exe");
    if video.is_some() && !exe.is_file() {
        return Err(t!("Нет rs-wallpaper.exe: переустановите «Параметры» через WinRust", "rs-wallpaper.exe is missing: reinstall Settings with WinRust", ar: "الملف rs-wallpaper.exe مفقود: أعد تثبيت الإعدادات مع WinRust", ja: "rs-wallpaper.exe がありません。WinRust で設定を再インストールしてください", pt: "Falta rs-wallpaper.exe: reinstale as Configurações pelo WinRust", zh: "缺少 rs-wallpaper.exe：请用 WinRust 重新安装“设置”", es: "Falta rs-wallpaper.exe: reinstala Configuración con WinRust", de: "rs-wallpaper.exe fehlt: Einstellungen mit WinRust neu installieren", fr: "rs-wallpaper.exe est absent : réinstallez Paramètres avec WinRust", tr: "rs-wallpaper.exe yok: Ayarlar’ı WinRust ile yeniden kurun", tw: "缺少 rs-wallpaper.exe：請用 WinRust 重新安裝「設定」", ko: "rs-wallpaper.exe가 없습니다. WinRust로 설정을 다시 설치하세요", uk: "Немає rs-wallpaper.exe: перевстановіть «Параметри» через WinRust", it: "rs-wallpaper.exe mancante: reinstalla Impostazioni con WinRust").into());
    }
    let mut live = Live::load();
    live.set_video(screen().as_deref(), video.unwrap_or_default());
    live.save().map_err(|e| e.to_string())?;
    let run = if live.active() { format!("\"{}\"", exe.display()) } else { String::new() };
    sys::set_hkcu_string(RUN, RUN_NAME, &run);
    if video.is_some() {
        // a second copy exits at once: the running one follows the file
        winrust_common::launch::executable_args(&exe, &[]);
    }
    Ok(())
}

fn after(steps: &[u32], now: u32) -> u32 {
    steps.iter().copied().find(|&s| s > now).unwrap_or(steps[0])
}

pub(super) fn change(op: Op) {
    if matches!(op, Op::LiveScreen) {
        SCREEN.set((SCREEN.get() + 1) % (displays().len() + 1));
        return;
    }
    let mut live = Live::load();
    match op {
        Op::LiveVolume => live.volume = after(&VOLUMES, live.volume),
        Op::LiveSpeed => live.speed = after(&SPEEDS, live.speed),
        Op::LiveFit => live.fit = !live.fit,
        Op::LivePause => live.pause = !live.pause,
        _ => return,
    }
    let _ = live.save();
}

/// The displays by number and size (the main one marked), then all of them; and the one the rows act on.
pub fn screen_choices() -> (Vec<String>, Option<usize>) {
    let shown = displays();
    let word = t!("Экран", "Display", ar: "العرض", ja: "ディスプレイ", pt: "Tela", zh: "显示器", es: "Pantalla", de: "Bildschirm", fr: "Écran", tr: "Ekran", tw: "顯示器", ko: "디스플레이", uk: "Екран", it: "Schermo");
    let main = t!("основной", "main", ar: "رئيسية", ja: "メイン", pt: "principal", zh: "主", es: "principal", de: "Hauptbildschirm", fr: "principal", tr: "ana", tw: "主要", ko: "주", uk: "основний", it: "principale");
    let mut list: Vec<String> = shown.iter().enumerate().map(|(i, d)| {
        let (l, t, r, b) = d.rect;
        format!("{word} {} — {} × {}{}", i + 1, r - l, b - t, if (l, t) == (0, 0) { format!(" ({main})") } else { String::new() })
    }).collect();
    list.push(t!("Все экраны", "All displays", ar: "جميع الشاشات", ja: "すべてのディスプレイ", pt: "Todas as telas", zh: "所有显示器", es: "Todas las pantallas", de: "Alle Bildschirme", fr: "Tous les écrans", tr: "Tüm ekranlar", tw: "所有顯示器", ko: "모든 디스플레이", uk: "Усі екрани", it: "Tutti gli schermi").into());
    let cur = match SCREEN.get() {
        0 => shown.len(),
        n => (n - 1).min(shown.len()),
    };
    (list, Some(cur))
}

/// Entry `i` of `screen_choices`.
pub fn pick_screen(i: usize) {
    SCREEN.set(if i >= displays().len() { 0 } else { i + 1 });
}

pub(super) fn screen_text() -> String {
    let (mut list, cur) = screen_choices();
    cur.filter(|&i| i < list.len()).map(|i| list.swap_remove(i)).unwrap_or_default()
}
fn volume_text() -> String { format!("{}%", Live::load().volume) }
fn speed_text() -> String { format!("{}%", Live::load().speed) }
fn fit_text() -> String {
    if Live::load().fit {
        t!("Целиком", "Fit", ar: "ملاءمة", ja: "全体を表示", pt: "Ajustar", zh: "适应", es: "Ajustar", de: "Anpassen", fr: "Ajuster", tr: "Sığdır", tw: "符合", ko: "맞춤", uk: "Умістити", it: "Adatta").into()
    } else {
        t!("Заполнение", "Fill", ar: "تعبئة", ja: "画面に合わせる", pt: "Preencher", zh: "填充", es: "Rellenar", de: "Ausfüllen", fr: "Remplir", tr: "Doldur", tw: "填滿", ko: "채우기", uk: "Заповнення", it: "Riempi").into()
    }
}
fn pause_on() -> Option<bool> { Some(Live::load().pause) }

/// The live part of the Wallpapers page.
pub(super) fn rows() -> Vec<Row> {
    let mut rows = vec![
        Row::Header(t!("Живые обои", "Live wallpapers", ar: "الخلفيات الحية", ja: "ライブ壁紙", pt: "Planos de fundo animados", zh: "动态壁纸", es: "Fondos animados", de: "Live-Hintergründe", fr: "Fonds animés", tr: "Canlı duvar kâğıtları", tw: "動態桌布", ko: "라이브 배경 화면", uk: "Живі шпалери", it: "Sfondi animati").into()),
        Row::Item(t!("Добавить видео…", "Add a video…", ar: "إضافة مقطع فيديو…", ja: "動画を追加…", pt: "Adicionar vídeo…", zh: "添加视频…", es: "Añadir un vídeo…", de: "Video hinzufügen …", fr: "Ajouter une vidéo…", tr: "Video ekle…", tw: "新增影片…", ko: "동영상 추가…", uk: "Додати відео…", it: "Aggiungi un video…").into(), String::new(), Cmd::AddVideo),
    ];
    if let Some(exe) = engine() {
        return engine_rows(rows, &exe);
    }
    let videos = own_dir().map(|d| own(&d)).unwrap_or_default();
    if videos.is_empty() {
        rows.push(Row::Info(t!("Видео", "Videos", ar: "مقاطع الفيديو", ja: "動画", pt: "Vídeos", zh: "视频", es: "Vídeos", de: "Videos", fr: "Vidéos", tr: "Videolar", tw: "影片", ko: "동영상", uk: "Відео", it: "Video").into(), t!("пока нет", "none yet", ar: "لا شيء بعد", ja: "まだありません", pt: "nenhum ainda", zh: "暂无", es: "todavía ninguno", de: "noch keine", fr: "aucune pour l’instant", tr: "henüz yok", tw: "尚無", ko: "아직 없음", uk: "поки немає", it: "ancora nessuno").into()));
        return rows;
    }
    if displays().len() > 1 {
        rows.push(Row::Cycle(t!("Экран", "Display", ar: "العرض", ja: "ディスプレイ", pt: "Tela", zh: "显示器", es: "Pantalla", de: "Bildschirm", fr: "Écran", tr: "Ekran", tw: "顯示器", ko: "디스플레이", uk: "Екран", it: "Schermo").into(), screen_text, Op::LiveScreen));
    }
    rows.extend([
        Row::Cycle(t!("Громкость", "Volume", ar: "مستوى الصوت", ja: "音量", pt: "Volume", zh: "音量", es: "Volumen", de: "Lautstärke", tr: "Ses düzeyi", tw: "音量", ko: "볼륨", uk: "Гучність", fr: "Volume", de: "Lautstärke", tr: "Ses", it: "Volume").into(), volume_text, Op::LiveVolume),
        Row::Cycle(t!("Скорость", "Speed", ar: "السرعة", ja: "速度", pt: "Velocidade", zh: "速度", es: "Velocidad", de: "Geschwindigkeit", fr: "Vitesse", tr: "Hız", tw: "速度", ko: "속도", uk: "Швидкість", it: "Velocità").into(), speed_text, Op::LiveSpeed),
        Row::Cycle(t!("Размещение", "Placement", ar: "الموضع", ja: "表示方法", pt: "Ajuste", zh: "契合度", es: "Ajuste", de: "Anpassung", fr: "Ajustement", tr: "Yerleşim", tw: "顯示方式", ko: "맞춤 방식", uk: "Розміщення", it: "Adattamento").into(), fit_text, Op::LiveFit),
        Row::Switch(t!("Пауза в играх и на весь экран", "Pause in games and fullscreen", ar: "الإيقاف المؤقت في الألعاب وملء الشاشة", ja: "ゲームと全画面表示中は一時停止", pt: "Pausar em jogos e tela cheia", zh: "游戏和全屏时暂停", es: "Pausar en juegos y pantalla completa", de: "Bei Spielen und Vollbild anhalten", fr: "Pause en jeu et en plein écran", tr: "Oyunlarda ve tam ekranda duraklat", tw: "遊戲與全螢幕時暫停", ko: "게임 및 전체 화면에서 일시 중지", uk: "Пауза в іграх і на весь екран", it: "Pausa nei giochi e a schermo intero").into(), pause_on, Op::LivePause),
        Row::Item(t!("Выключить живые обои", "Turn live wallpaper off", ar: "إيقاف تشغيل الخلفية الحية", ja: "ライブ壁紙をオフにする", pt: "Desativar plano de fundo animado", zh: "关闭动态壁纸", es: "Desactivar el fondo animado", de: "Live-Hintergrund ausschalten", fr: "Désactiver le fond animé", tr: "Canlı duvar kâğıdını kapat", tw: "關閉動態桌布", ko: "라이브 배경 화면 끄기", uk: "Вимкнути живі шпалери", it: "Disattiva lo sfondo animato").into(), String::new(), Cmd::LiveOff),
    ]);
    grid(&mut rows, videos);
    rows
}


#[cfg(test)]
mod tests {
    #[test]
    fn remove_in_deletes_only_direct_videos_and_clears_active_entries() {
        let base = std::env::temp_dir().join(format!("winrust-live-rm-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let (own, outside, nested) = (base.join("own"), base.join("outside"), base.join("own").join("sub"));
        std::fs::create_dir_all(&nested).unwrap();
        std::fs::create_dir_all(&outside).unwrap();

        let vid = own.join("Rain.mp4");
        let other = own.join("Waves.mp4");
        let txt = own.join("note.txt");
        let ext_vid = outside.join("Outside.mp4");
        let sub_vid = nested.join("Nested.mp4");
        for p in [&vid, &other, &txt, &ext_vid, &sub_vid] {
            std::fs::write(p, b"data").unwrap();
        }

        let mut live = super::Live {
            video: vid.to_string_lossy().into_owned(),
            per: vec![("M1".into(), vid.to_string_lossy().into_owned()), ("M2".into(), other.to_string_lossy().into_owned())],
            ..super::Live::default()
        };

        // Outside, nested, directory, and non-video paths are rejected and kept intact.
        assert!(super::remove::remove_in(&ext_vid, &own, &mut live, |_| unreachable!()).is_err() && ext_vid.exists());
        assert!(super::remove::remove_in(&own.join("..").join("outside").join("Outside.mp4"), &own, &mut live, |_| unreachable!()).is_err() && ext_vid.exists());
        assert!(super::remove::remove_in(&sub_vid, &own, &mut live, |_| unreachable!()).is_err() && sub_vid.exists());
        assert!(super::remove::remove_in(&own, &own, &mut live, |_| unreachable!()).is_err() && own.exists());
        assert!(super::remove::remove_in(&txt, &own, &mut live, |_| unreachable!()).is_err() && txt.exists());

        // Active video inside own_dir is stopped before deleting, across global and per-monitor entries.
        let mut saved = false;
        let stopped = super::remove::remove_in(&vid, &own, &mut live, |_| {
            assert!(vid.exists());
            saved = true;
            Ok(())
        }).unwrap();
        assert!(saved && stopped && !vid.exists());
        assert_eq!(live.video, "");
        assert_eq!(live.video_for("M1"), None);
        assert_eq!(live.video_for("M2"), Some(other.to_string_lossy().as_ref()));

        // Deleting the last remaining active video clears per-monitor leftovers too.
        let stopped_last = super::remove::remove_in(&other, &own, &mut live, |_| Ok(())).unwrap();
        assert!(stopped_last && !other.exists() && !live.active() && live.per.is_empty());

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn steam_libraries_are_read() {
        let vdf = "\"libraryfolders\"\n{\n\t\"0\"\n\t{\n\t\t\"path\"\t\t\"D:\\\\Games\\\\Steam\"\n\t\t\"label\"\t\t\"\"\n\t}\n}\n";
        assert_eq!(super::engine::libraries(vdf), [r"D:\Games\Steam"]);
    }

    #[test]
    fn a_click_goes_to_the_next_step_and_around() {
        assert_eq!(super::after(&super::SPEEDS, 100), 125);
        assert_eq!(super::after(&super::SPEEDS, 200), 50);
        assert_eq!(super::after(&super::VOLUMES, 30), 50);
    }

    #[test]
    fn own_videos_are_kept_once_and_listed_by_name() {
        let base = std::env::temp_dir().join(format!("winrust-own-{}", std::process::id()));
        let (from, to) = (base.join("from"), base.join("to"));
        std::fs::create_dir_all(&from).unwrap();
        std::fs::write(from.join("Rain.MP4"), b"a").unwrap();
        let first = super::keep(&from.join("Rain.MP4"), &to).unwrap();
        assert_eq!(super::keep(&from.join("Rain.MP4"), &to).unwrap(), first); // the same file: no second copy
        std::fs::write(from.join("Rain.MP4"), b"b").unwrap();
        assert!(super::keep(&from.join("Rain.MP4"), &to).unwrap().ends_with("Rain (2).MP4"));
        std::fs::write(to.join("note.txt"), b"x").unwrap();
        assert_eq!(super::own(&to).iter().map(|v| v.title.as_str()).collect::<Vec<_>>(), ["Rain", "Rain (2)"]);
        let _ = std::fs::remove_dir_all(base);
    }

    #[test]
    fn same_file_compares_by_path_length_and_streaming_chunks() {
        let base = std::env::temp_dir().join(format!("winrust-same-file-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let (from, to) = (base.join("from"), base.join("to"));
        std::fs::create_dir_all(&from).unwrap();

        let big: Vec<u8> = (0..(150 * 1024)).map(|i| (i % 251) as u8).collect();
        let mut diff_last = big.clone();
        *diff_last.last_mut().unwrap() ^= 0xFF;

        let a = from.join("Clip.mp4");
        let b = from.join("Copy.mp4");
        let c = from.join("DiffLast.mp4");
        let short = from.join("Short.mp4");
        std::fs::write(&a, &big).unwrap();
        std::fs::write(&b, &big).unwrap();
        std::fs::write(&c, &diff_last).unwrap();
        std::fs::write(&short, &big[..big.len() - 1]).unwrap();

        // Identical multi-chunk files (> 128 KiB) and canonical same-path fast path.
        assert!(super::same_file(&a, &b).unwrap());
        assert!(super::same_file(&a, &from.join(".").join("clip.mp4")).unwrap());
        // Same-length files differing only in the last byte/chunk.
        assert!(!super::same_file(&a, &c).unwrap());
        // Different-length files short-circuit before reading.
        assert!(!super::same_file(&a, &short).unwrap());

        // keep() reuses an identical multi-chunk file (including itself) and numbers a differing one.
        let kept = super::keep(&a, &to).unwrap();
        assert_eq!(super::keep(&a, &to).unwrap(), kept);
        assert_eq!(super::keep(&kept, &to).unwrap(), kept);
        std::fs::write(&a, &diff_last).unwrap();
        let second = super::keep(&a, &to).unwrap();
        assert!(second.ends_with("Clip (2).mp4"));
        assert_ne!(kept, second);
        assert!(super::same_file(&second, &c).unwrap());

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn same_readers_handles_mismatched_short_reads() {
        struct ShortRead<'a> { data: &'a [u8], max: usize, interrupt_once: bool }
        impl std::io::Read for ShortRead<'_> {
            fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
                if self.interrupt_once {
                    self.interrupt_once = false;
                    return Err(std::io::Error::from(std::io::ErrorKind::Interrupted));
                }
                let n = self.data.len().min(buf.len()).min(self.max);
                buf[..n].copy_from_slice(&self.data[..n]);
                self.data = &self.data[n..];
                Ok(n)
            }
        }

        let data: Vec<u8> = (0..(140 * 1024)).map(|i| (i % 199) as u8).collect();
        let mut r1 = ShortRead { data: &data, max: 137, interrupt_once: true };
        let mut r2 = ShortRead { data: &data, max: 4099, interrupt_once: false };
        assert!(super::same_readers(&mut r1, &mut r2).unwrap());

        let mut changed = data.clone();
        *changed.last_mut().unwrap() ^= 1;
        let mut r3 = ShortRead { data: &data, max: 251, interrupt_once: false };
        let mut r4 = ShortRead { data: &changed, max: 1021, interrupt_once: true };
        assert!(!super::same_readers(&mut r3, &mut r4).unwrap());
    }

    #[test]
    fn every_kind_of_project_is_listed_with_a_preview_inside_its_folder() {
        let dir = std::env::temp_dir().join(format!("winrust-we-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("p.jpg"), b"x").unwrap();
        let project = |t: &str, preview: &str, title: &str| std::fs::write(dir.join("project.json"), format!(r#"{{"general":{{"properties":{{"type":"color"}}}},"type":"{t}","file":"scene.json","preview":"{preview}","title":"{title}"}}"#)).unwrap();
        for kind in ["scene", "web", "Video"] {
            project(kind, "p.jpg", "T");
            let p = super::engine::project(&dir).unwrap();
            assert_eq!((p.title.as_str(), p.preview.is_some()), ("T", true), "{kind}");
            assert!(p.path.ends_with("project.json"));
        }
        project("scene", "..\\\\p.jpg", ""); // a preview outside the folder is not used; no title: the folder's name
        let p = super::engine::project(&dir).unwrap();
        assert!(p.preview.is_none() && p.title.starts_with("winrust-we-"));
        project("", "p.jpg", "T"); // a preset, not a wallpaper
        assert!(super::engine::project(&dir).is_none());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn the_first_display_comes_first_and_all_of_them_is_a_choice() {
        let n = super::displays().len();
        assert_eq!(super::screen_choices(), (super::screen_choices().0, Some(0))); // not every display unasked
        let (list, _) = super::screen_choices();
        assert_eq!(list.len(), n + 1);
        super::pick_screen(n); // the last entry: all
        assert_eq!((super::SCREEN.get(), super::screen_choices().1), (0, Some(n)));
        super::pick_screen(0);
        assert_eq!(super::SCREEN.get(), 1);
    }

    #[test]
    fn what_wallpaper_engine_shows_is_found_in_the_list() {
        let item = r"D:\SteamLibrary\steamapps\workshop\content\431960\2722810197\project.json";
        assert!(super::same(item, "D:/SteamLibrary/steamapps/workshop/content/431960/2722810197/project.json"));
        assert!(super::same(item, "d:/steamlibrary/steamapps/workshop/content/431960/2722810197/scene.pkg"));
        assert!(!super::same(item, "D:/SteamLibrary/steamapps/workshop/content/431960/27228101970/scene.pkg"));
        assert!(super::same(r"C:\Users\a\Videos\WinRust Wallpapers\Rain.mp4", "C:/Users/a/Videos/WinRust Wallpapers/Rain.mp4"));
        assert!(super::same(r"\\?\C:\Users\a\Videos\WinRust Wallpapers\Rain.mp4", "C:/Users/a/Videos/WinRust Wallpapers/Rain.mp4"));
        assert!(super::same(r"\\?\UNC\server\share\Rain.mp4", "//server/share/Rain.mp4"));
        assert!(!super::same(r"C:\Users\a\Videos\WinRust Wallpapers\Rain.mp4", "C:/Users/a/Videos/WinRust Wallpapers/Rain (2).mp4"));
    }
}
