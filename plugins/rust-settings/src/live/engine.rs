//! Steam Wallpaper Engine discovery, Workshop parsing, config polling, and playback control.

use super::{RUN, RUN_NAME, SCREEN, Video, is_video, own, own_dir, screen_text};
use crate::*;
use std::{path::{Path, PathBuf}, sync::atomic::{AtomicU64, Ordering}};
use winrust_common::live_wallpaper::{Live, displays};

/// Wallpaper Engine's Steam app id.
const APP_ID: &str = "431960";

/// The `"path"  "D:\\SteamLibrary"` lines of libraryfolders.vdf.
pub(super) fn libraries(vdf: &str) -> Vec<String> {
    vdf.lines()
        .filter_map(|l| l.trim().strip_prefix("\"path\"")?.trim().strip_prefix('"')?.strip_suffix('"'))
        .map(|p| p.replace(r"\\", r"\"))
        .collect()
}

fn json(path: &Path) -> Option<windows::Data::Json::JsonObject> {
    let text = std::fs::read_to_string(path).ok()?;
    windows::Data::Json::JsonObject::Parse(&windows::core::HSTRING::from(text.trim_start_matches('\u{feff}'))).ok()
}

/// A wallpaper of Wallpaper Engine's (a Workshop folder or one of the user's own projects): a scene, a web page, a video,
/// played by Wallpaper Engine from its project.json. None for folders without a type (presets, asset packs).
pub(super) fn project(dir: &Path) -> Option<Video> {
    use windows::core::HSTRING;
    let json = json(&dir.join("project.json"))?;
    let get = |k: &str| json.GetNamedString(&HSTRING::from(k)).ok().map(|s| s.to_string());
    get("type").filter(|t| !t.trim().is_empty())?;
    // a file name only: the folder is Workshop content, somebody else's data
    let inside = |k: &str| get(k).filter(|n| Path::new(n).file_name().is_some_and(|f| f == n.as_str())).map(|n| dir.join(n)).filter(|p| p.is_file());
    let title = get("title").filter(|t| !t.trim().is_empty()).unwrap_or_else(|| dir.file_name().unwrap_or_default().to_string_lossy().into_owned());
    Some(Video { title, path: dir.join("project.json").to_string_lossy().into_owned(), preview: inside("preview") })
}


/// Every Steam library folder, lower case.
fn steam_libraries() -> Vec<String> {
    let Some(steam) = sys::string_long(HKEY_CURRENT_USER, r"Software\Valve\Steam", "SteamPath") else { return vec![] };
    let steam = steam.replace('/', r"\");
    let mut libs = libraries(&std::fs::read_to_string(format!(r"{steam}\steamapps\libraryfolders.vdf")).unwrap_or_default());
    libs.push(steam);
    libs.iter_mut().for_each(|l| *l = l.to_lowercase());
    libs.sort();
    libs.dedup();
    libs
}

/// Wallpaper Engine's program, when it is installed: wallpaper64.exe, or wallpaper32.exe where that is all there is.
/// Looked for once a run of Settings (it is asked for every row drawn).
pub fn engine() -> Option<PathBuf> {
    thread_local! { static FOUND: std::cell::OnceCell<Option<PathBuf>> = const { std::cell::OnceCell::new() } }
    FOUND.with(|f| f.get_or_init(find_engine).clone())
}

fn find_engine() -> Option<PathBuf> {
    steam_libraries().into_iter().map(|l| PathBuf::from(l).join(r"steamapps\common\wallpaper_engine")).find_map(|dir| {
        ["wallpaper64.exe", "wallpaper32.exe"].into_iter().map(|e| dir.join(e)).find(|p| p.is_file())
    })
}

/// The Workshop subscriptions and the user's own Wallpaper Engine projects.
fn workshop(exe: &Path) -> Vec<Video> {
    let mut dirs: Vec<PathBuf> = steam_libraries().iter().map(|l| PathBuf::from(format!(r"{l}\steamapps\workshop\content\{APP_ID}"))).collect();
    dirs.extend(exe.parent().map(|d| d.join(r"projects\myprojects")));
    let mut v: Vec<Video> = dirs.iter().flat_map(|d| std::fs::read_dir(d).into_iter().flatten().flatten()).filter_map(|e| project(&e.path())).collect();
    v.sort_by_key(|v| v.title.to_lowercase());
    v
}

/// A path as Wallpaper Engine and Windows write it, made comparable (including canonical `\\?\` paths).
fn norm(p: &str) -> String {
    super::remove::norm_video_path(p)
}

/// Whether Wallpaper Engine's `selected` file is the wallpaper `item`: a project is its whole folder (it names the
/// project.json, scene.pkg or index.html in it), a video of the user's own is the file itself.
pub(super) fn same(item: &str, selected: &str) -> bool {
    let (item, selected) = (norm(item), norm(selected));
    match item.strip_suffix(r"\project.json") {
        Some(dir) => selected.strip_prefix(dir).is_some_and(|rest| rest.starts_with('\\')),
        None => item == selected,
    }
}

static SELECTED_GEN: AtomicU64 = AtomicU64::new(0);

fn bump_selected_cache() {
    SELECTED_GEN.fetch_add(1, Ordering::Relaxed);
}

fn parse_monitor_entries(raw: impl IntoIterator<Item = (usize, Option<String>)>) -> Vec<(usize, String)> {
    raw.into_iter().filter_map(|(i, file)| file.map(|f| (i, f))).collect()
}

fn shown_for_screen(monitors: &[(usize, String)], screen: usize) -> Vec<String> {
    match screen {
        0 => monitors.iter().filter(|(_, f)| !f.is_empty()).map(|(_, f)| f.clone()).collect(),
        n => monitors.iter().find(|(idx, _)| *idx == n - 1).filter(|(_, f)| !f.is_empty()).map(|(_, f)| vec![f.clone()]).unwrap_or_default(),
    }
}

fn matching_monitors(monitors: &[(usize, String)], target: &str) -> Vec<usize> {
    monitors.iter().filter(|(_, shown)| !shown.is_empty() && same(target, shown)).map(|(i, _)| *i).collect()
}

/// What Wallpaper Engine shows on each of its monitors (Monitor0, Monitor1, …), from its config.json for this Windows user.
fn engine_selected(exe: &Path) -> Vec<(usize, String)> {
    thread_local! { static SEEN: std::cell::RefCell<(u64, Option<std::time::Instant>, Vec<(usize, String)>)> = const { std::cell::RefCell::new((0, None, Vec::new())) } }
    let cur = SELECTED_GEN.load(Ordering::Relaxed);
    // drawn for every row of the list: looked at again at most twice a second unless invalidated
    if let Some(v) = SEEN.with_borrow(|(seen_gen, at, v)| (*seen_gen == cur).then_some(()).and(at.filter(|a| a.elapsed().as_millis() < 500)).map(|_| v.clone())) {
        return v;
    }
    let v: Vec<(usize, String)> = (|| {
        use windows::core::HSTRING;
        let cfg = json(&exe.parent()?.join("config.json"))?;
        let user = std::env::var("USERNAME").unwrap_or_default();
        let mine = cfg.GetNamedObject(&HSTRING::from(user)).ok()?;
        let picked = mine.GetNamedObject(&"general".into()).ok()?.GetNamedObject(&"wallpaperconfig".into()).ok()?.GetNamedObject(&"selectedwallpapers".into()).ok()?;
        Some(parse_monitor_entries((0..16).map(|i| {
            let file = picked.GetNamedObject(&HSTRING::from(format!("Monitor{i}"))).ok().map(|m| m.GetNamedString(&"file".into()).map(|s| s.to_string()).unwrap_or_default());
            (i, file)
        })))
    })()
    .unwrap_or_default();
    SEEN.set((cur, Some(std::time::Instant::now()), v.clone()));
    v
}

/// The wallpapers Wallpaper Engine shows on the `screen`th display (all of them for 0).
pub(super) fn engine_shown(exe: &Path, screen: usize) -> Vec<String> {
    shown_for_screen(&engine_selected(exe), screen)
}

/// The still picture of a wallpaper Wallpaper Engine plays: its project's preview, a video of the user's own itself.
pub(super) fn engine_preview(file: &str) -> Option<PathBuf> {
    let file = PathBuf::from(file.replace('/', r"\"));
    if is_video(&file) && !file.parent()?.join("project.json").is_file() {
        return Some(file);
    }
    let dir = file.parent()?;
    project(dir).and_then(|p| p.preview).or_else(|| ["preview.jpg", "preview.gif", "preview.png"].iter().map(|n| dir.join(n)).find(|p| p.is_file()))
}

fn engine_running() -> bool {
    ["wallpaper64.exe", "wallpaper32.exe"].iter().any(|n| !winrust_common::proc::pids(n).is_empty())
}

fn run_engine_control(exe: &Path, args: &[&str]) {
    use std::{os::windows::process::CommandExt, process::Stdio};
    const NO_WINDOW: u32 = 0x0800_0000;
    if winrust_common::proc::elevated() {
        winrust_common::launch::executable_args(exe, args);
        std::thread::sleep(std::time::Duration::from_millis(250));
        return;
    }
    let mut cmd = std::process::Command::new(exe);
    cmd.args(args).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).creation_flags(NO_WINDOW);
    if let Some(dir) = exe.parent().filter(|p| !p.as_os_str().is_empty()) {
        cmd.current_dir(dir);
    }
    let _ = cmd.status();
}

/// Has Wallpaper Engine play `video` on the chosen display, or take its wallpaper away (None). Our own player steps
/// aside; a Wallpaper Engine that is not running is started first. On a thread: starting it takes seconds.
pub(super) fn engine_play(exe: &Path, video: Option<&str>) {
    let mut live = Live::load();
    if live.active() {
        live.set_video(None, "");
        let _ = live.save(); // rs-wallpaper exits once nothing is chosen
    }
    sys::set_hkcu_string(RUN, RUN_NAME, "");
    let monitors: Vec<usize> = match SCREEN.get() {
        0 => (0..displays().len().max(1)).collect(),
        n => vec![n - 1],
    };
    let (exe, video) = (exe.to_path_buf(), video.map(str::to_string));
    std::thread::spawn(move || {
        if !engine_running() {
            if video.is_none() {
                return; // nothing shows: nothing to take away
            }
            winrust_common::launch::executable_args(&exe, &["-silent"]);
            let started = (0..40).any(|_| {
                std::thread::sleep(std::time::Duration::from_millis(500));
                engine_running()
            });
            if !started {
                return;
            }
            std::thread::sleep(std::time::Duration::from_secs(3)); // it answers commands once its window is up
        }
        bump_selected_cache();
        for m in monitors {
            let m = m.to_string();
            let args: Vec<&str> = match &video {
                Some(v) => vec!["-control", "openWallpaper", "-file", v, "-monitor", &m],
                None => vec!["-control", "closeWallpaper", "-monitor", &m],
            };
            run_engine_control(&exe, &args);
        }
        bump_selected_cache();
    });
}

/// Stops Wallpaper Engine on any monitor currently displaying `target` (never launches it).
/// Returns whether any monitor matched.
pub(crate) fn engine_stop_if(exe: &Path, target: &Path) -> bool {
    let target_s = target.to_string_lossy();
    let monitors = matching_monitors(&engine_selected(exe), &target_s);
    if monitors.is_empty() {
        return false;
    }
    if engine_running() {
        for m in monitors {
            let m = m.to_string();
            run_engine_control(exe, &["-control", "closeWallpaper", "-monitor", &m]);
        }
        bump_selected_cache();
    }
    true
}

/// Wallpaper Engine's own window, to browse the Workshop or change a wallpaper's settings.
pub fn open_engine() {
    if let Some(exe) = engine() {
        winrust_common::launch::executable_args(&exe, &[]);
    }
}


/// With Wallpaper Engine: it plays everything, and its own window has the settings of each wallpaper.
pub(super) fn engine_rows(mut rows: Vec<Row>, exe: &Path) -> Vec<Row> {
    if displays().len() > 1 {
        rows.push(Row::Cycle(t!("Экран", "Display", ar: "العرض", ja: "ディスプレイ", pt: "Tela", zh: "显示器", es: "Pantalla", de: "Bildschirm", fr: "Écran", tr: "Ekran", tw: "顯示器", ko: "디스플레이", uk: "Екран").into(), screen_text, Op::LiveScreen));
    }
    rows.push(Row::Item(t!("Открыть Wallpaper Engine", "Open Wallpaper Engine", ar: "فتح Wallpaper Engine", ja: "Wallpaper Engine を開く", pt: "Abrir o Wallpaper Engine", zh: "打开 Wallpaper Engine", es: "Abrir Wallpaper Engine", de: "Wallpaper Engine öffnen", fr: "Ouvrir Wallpaper Engine", tr: "Wallpaper Engine'i aç", tw: "開啟 Wallpaper Engine", ko: "Wallpaper Engine 열기", uk: "Відкрити Wallpaper Engine").into(), String::new(), Cmd::Engine));
    rows.push(Row::Item(t!("Выключить живые обои", "Turn live wallpaper off", ar: "إيقاف تشغيل الخلفية الحية", ja: "ライブ壁紙をオフにする", pt: "Desativar plano de fundo animado", zh: "关闭动态壁纸", es: "Desactivar el fondo animado", de: "Live-Hintergrund ausschalten", fr: "Désactiver le fond animé", tr: "Canlı duvar kâğıdını kapat", tw: "關閉動態桌布", ko: "라이브 배경 화면 끄기", uk: "Вимкнути живі шпалери").into(), String::new(), Cmd::LiveOff));
    let own = own_dir().map(|d| own(&d)).unwrap_or_default();
    if !own.is_empty() {
        rows.push(Row::Header(t!("Ваши видео", "Your videos", ar: "مقاطع الفيديو الخاصة بك", ja: "自分の動画", pt: "Seus vídeos", zh: "你的视频", es: "Tus vídeos", de: "Eigene Videos", fr: "Vos vidéos", tr: "Videolarınız", tw: "你的影片", ko: "내 동영상", uk: "Ваші відео").into()));
        super::grid(&mut rows, own);
    }
    rows.push(Row::Header("Wallpaper Engine".into()));
    super::grid(&mut rows, workshop(exe));
    rows
}

#[cfg(test)]
mod tests {
    use super::{matching_monitors, parse_monitor_entries, shown_for_screen};

    #[test]
    fn parse_monitor_entries_keeps_indices_across_gaps() {
        let entries = parse_monitor_entries([
            (0, Some("D:/Steam/431960/100/scene.pkg".into())),
            (1, None),
            (2, Some("C:/Users/me/Videos/WinRust Wallpapers/Rain.mp4".into())),
            (3, None),
            (4, Some(String::new())),
        ]);
        assert_eq!(entries, vec![
            (0, "D:/Steam/431960/100/scene.pkg".into()),
            (2, "C:/Users/me/Videos/WinRust Wallpapers/Rain.mp4".into()),
            (4, String::new()),
        ]);

        let leading_gap = parse_monitor_entries([(0, None), (1, Some("C:/a.mp4".into()))]);
        assert_eq!(leading_gap, vec![(1, "C:/a.mp4".into())]);
    }

    #[test]
    fn shown_for_screen_uses_actual_monitor_indices() {
        let monitors = vec![
            (0, "D:/Steam/431960/100/scene.pkg".into()),
            (2, "C:/Users/me/Videos/WinRust Wallpapers/Rain.mp4".into()),
            (3, String::new()),
        ];
        assert_eq!(shown_for_screen(&monitors, 0), vec![
            "D:/Steam/431960/100/scene.pkg".to_string(),
            "C:/Users/me/Videos/WinRust Wallpapers/Rain.mp4".to_string(),
        ]);
        assert_eq!(shown_for_screen(&monitors, 1), vec!["D:/Steam/431960/100/scene.pkg".to_string()]);
        assert!(shown_for_screen(&monitors, 2).is_empty(), "missing Monitor1 must not shift Monitor2");
        assert_eq!(shown_for_screen(&monitors, 3), vec!["C:/Users/me/Videos/WinRust Wallpapers/Rain.mp4".to_string()]);
        assert!(shown_for_screen(&monitors, 4).is_empty(), "empty Monitor3 entry counts as none");
    }

    #[test]
    fn matching_monitors_returns_real_indices_for_projects_and_videos() {
        let monitors = vec![
            (0, "D:/Steam/431960/100/scene.pkg".into()),
            (2, "D:/Steam/431960/200/index.html".into()),
            (4, "C:/Users/me/Videos/WinRust Wallpapers/Rain.mp4".into()),
            (5, String::new()),
        ];
        assert_eq!(matching_monitors(&monitors, r"D:\Steam\431960\200\project.json"), vec![2]);
        assert_eq!(matching_monitors(&monitors, r"D:\Steam\431960\100\project.json"), vec![0]);
        assert_eq!(matching_monitors(&monitors, r"C:\Users\me\Videos\WinRust Wallpapers\Rain.mp4"), vec![4]);
        assert!(matching_monitors(&monitors, r"C:\Users\me\Videos\WinRust Wallpapers\Other.mp4").is_empty());
        assert!(matching_monitors(&monitors, "").is_empty());
    }
}
