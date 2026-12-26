//! Removing user-owned live wallpaper videos strictly inside `own_dir()`.

use super::{RUN, RUN_NAME, engine, engine::engine_stop_if, is_video, own_dir};
use crate::{App, ROW_H, ROWS_TOP, sys};
use std::path::{Path, PathBuf};
use winrust_common::live_wallpaper::Live;

const SHARING_VIOLATION: i32 = 32;
const REMOVE_RETRY_DELAY: std::time::Duration = std::time::Duration::from_millis(200);
const REMOVE_RETRY_COUNT: usize = 10;

/// A path made comparable: `/` as `\`, no `\\?\` or `\\?\UNC\` prefix, no trailing `\`, lower case.
fn path_key(p: &str) -> String {
    let p = p.replace('/', r"\");
    let p = match p.get(..4) {
        Some(head) if head.eq_ignore_ascii_case(r"\\?\") => {
            let rest = &p[4..];
            match rest.get(..4) {
                Some(unc) if unc.eq_ignore_ascii_case(r"UNC\") => format!(r"\\{}", &rest[4..]),
                _ => rest.to_string(),
            }
        }
        _ => p,
    };
    p.trim_end_matches('\\').to_lowercase()
}

pub(super) fn norm_video_path(p: &str) -> String {
    if p.is_empty() { return String::new(); }
    let resolved = std::fs::canonicalize(p);
    let s = resolved.as_ref().map(|path| path.to_string_lossy());
    path_key(s.as_deref().unwrap_or(p))
}

fn same_video_path(a: &str, b: &str) -> bool {
    !a.is_empty() && norm_video_path(a) == norm_video_path(b)
}

/// Whether `path` is a video directly inside `dir`: never nested, never another folder, never a Wallpaper Engine project.
fn in_dir(dir: &Path, path: &str) -> bool {
    let p = Path::new(path);
    let parent = p.parent().map(|par| path_key(&par.to_string_lossy())).unwrap_or_default();
    is_video(p) && !parent.is_empty() && parent == path_key(&dir.to_string_lossy())
}

/// Whether `path` is one of the user's own videos (a row that offers the trash button).
pub(crate) fn in_own(path: &str) -> bool {
    own_dir().is_some_and(|dir| in_dir(&dir, path))
}

fn checked_own_video(path: &Path, dir: &Path) -> Result<PathBuf, String> {
    let base = std::fs::canonicalize(dir).map_err(|e| e.to_string())?;
    let target = std::fs::canonicalize(path).map_err(|e| e.to_string())?;
    if !target.starts_with(&base) || target == base || target.parent() != Some(base.as_path()) || !target.is_file() || !is_video(&target) {
        return Err(t!("Можно удалять только свои видео из папки WinRust Wallpapers", "Only your own videos in WinRust Wallpapers can be removed", ar: "لا يمكن إزالة إلا مقاطع الفيديو الخاصة بك في WinRust Wallpapers", ja: "WinRust Wallpapers フォルダー内の自分の動画のみ削除できます", pt: "Apenas seus próprios vídeos em WinRust Wallpapers podem ser removidos", zh: "只能删除 WinRust Wallpapers 文件夹中的自有视频", es: "Solo se pueden quitar tus propios vídeos de WinRust Wallpapers", de: "Es können nur eigene Videos aus WinRust Wallpapers entfernt werden", fr: "Seules vos propres vidéos dans WinRust Wallpapers peuvent être supprimées", tr: "Yalnızca WinRust Wallpapers klasöründeki kendi videolarınız kaldırılabilir", tw: "只能移除 WinRust Wallpapers 資料夾中的自有影片", ko: "WinRust Wallpapers 폴더의 내 동영상만 제거할 수 있습니다", uk: "Можна видаляти лише власні відео з теки WinRust Wallpapers", pl: "Można usuwać tylko własne filmy z folderu WinRust Wallpapers").into());
    }
    Ok(target)
}

fn clear_video(live: &mut Live, target: &Path) -> bool {
    let t = target.to_string_lossy();
    let mut changed = false;
    if same_video_path(&live.video, &t) {
        live.video.clear();
        changed = true;
    }
    for (_, v) in &mut live.per {
        if same_video_path(v, &t) {
            v.clear();
            changed = true;
        }
    }
    if changed && !live.active() {
        live.per.clear();
    }
    changed
}

fn remove_with_retry(
    retries: usize,
    mut remove_file: impl FnMut() -> std::io::Result<()>,
    mut wait: impl FnMut(),
) -> Result<(), String> {
    let mut left = retries;
    loop {
        match remove_file() {
            Ok(()) => return Ok(()),
            Err(e) if left > 0 && e.raw_os_error() == Some(SHARING_VIOLATION) => {
                left -= 1;
                wait();
            }
            Err(e) => return Err(e.to_string()),
        }
    }
}

#[cfg(test)]
pub(super) fn remove_in(
    path: &Path,
    dir: &Path,
    live: &mut Live,
    save: impl FnOnce(&Live) -> Result<(), String>,
) -> Result<bool, String> {
    remove_in_with(path, dir, live, save, |_| false)
}

fn remove_in_with(
    path: &Path,
    dir: &Path,
    live: &mut Live,
    save: impl FnOnce(&Live) -> Result<(), String>,
    stop_engine: impl FnOnce(&Path) -> bool,
) -> Result<bool, String> {
    let target = checked_own_video(path, dir)?;
    let mut stopped = clear_video(live, &target);
    if stopped { save(live)?; }
    stopped |= stop_engine(&target);
    // rs-wallpaper.exe polls wallpaper.txt every 500 ms and Wallpaper Engine may close its handle asynchronously.
    remove_with_retry(
        if stopped { REMOVE_RETRY_COUNT } else { 0 },
        || std::fs::remove_file(&target),
        || std::thread::sleep(REMOVE_RETRY_DELAY),
    )?;
    Ok(stopped)
}

/// Removes one of the user's own videos inside `own_dir()`, stopping it first if it is active.
pub fn remove(path: &Path) -> Result<(), String> {
    let dir = own_dir().ok_or_else(|| "Videos?".to_string())?;
    let mut live = Live::load();
    remove_in_with(
        path,
        &dir,
        &mut live,
        |l| {
            l.save().map_err(|e| e.to_string())?;
            if !l.active() { sys::set_hkcu_string(RUN, RUN_NAME, ""); }
            Ok(())
        },
        |target| engine().is_some_and(|exe| engine_stop_if(&exe, target)),
    ).map(|_| ())
}

/// Whether the pointer (`x`, `y` device px) is on the trash button of picture `c` in the line whose first row is `row`.
pub(crate) fn remove_hit(a: &App, cw: i32, row: usize, c: usize, x: i32, y: i32) -> bool {
    let p = |v: i32| (v as f64 * (a.dpi as f64 / 96.0)) as i32;
    let (l, r) = crate::draw::col(cw, a.dpi);
    let b = super::trash(super::tile(l, r, p(ROWS_TOP + ROW_H * row as i32) - p(a.scroll), c, a.dpi), a.dpi);
    x >= b.left && x < b.right && y >= b.top && y < b.bottom
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remove_retries_only_sharing_violations() {
        let mut calls = 0;
        let mut waits = 0;
        remove_with_retry(
            3,
            || {
                calls += 1;
                if calls < 3 { Err(std::io::Error::from_raw_os_error(SHARING_VIOLATION)) } else { Ok(()) }
            },
            || waits += 1,
        ).unwrap();
        assert_eq!((calls, waits), (3, 2));

        let mut other_waits = 0;
        let err = remove_with_retry(
            3,
            || Err(std::io::Error::from_raw_os_error(5)),
            || other_waits += 1,
        );
        assert!(err.is_err() && other_waits == 0);
    }

    #[test]
    fn only_direct_videos_in_the_own_folder_are_own() {
        let base = std::env::temp_dir().join(format!("winrust-in-own-{}", std::process::id()));
        let own = base.join("WinRust Wallpapers");
        let other = base.join("workshop");
        let nested = own.join("sub");
        for d in [&own, &other, &nested] { std::fs::create_dir_all(d).unwrap(); }
        let video = own.join("Rain.mp4");
        let outside = other.join("Other.mp4");
        let sub = nested.join("Nested.mp4");
        let note = own.join("note.txt");
        let project = own.join("project.json");
        for p in [&video, &outside, &sub, &note, &project] { std::fs::write(p, b"x").unwrap(); }
        let shown = |p: &Path| p.to_string_lossy().into_owned();
        assert!(in_dir(&own, &shown(&video)));
        assert!(in_dir(&own, &format!(r"\\?\{}", shown(&video))), "canonicalize's extended prefix");
        assert!(in_dir(&own, &shown(&video).replace('\\', "/")), "forward slashes");
        assert!(!in_dir(&own, &shown(&outside)), "a video outside the folder");
        assert!(!in_dir(&own, &shown(&sub)), "a nested video");
        assert!(!in_dir(&own, &shown(&note)), "not a video");
        assert!(!in_dir(&own, &shown(&project)), "a Wallpaper Engine project");
        assert!(!in_dir(&own, "Rain.mp4"), "a bare relative path");
        assert!(!in_own(r"C:\Games\Steam\steamapps\workshop\content\431960\1\project.json"));
        assert!(!in_own(r"C:\Games\Steam\steamapps\workshop\content\431960\1\rain.mp4"));
        assert!(!in_own("rain.mp4"));
        let _ = std::fs::remove_dir_all(base);
    }

    #[test]
    fn path_key_ignores_prefix_separators_and_case() {
        let plain = r"C:\Users\a\Videos\WinRust Wallpapers\Rain.mp4";
        assert_eq!(path_key(r"\\?\C:\Users\a\Videos\WinRust Wallpapers\Rain.mp4"), path_key(plain));
        assert_eq!(path_key(plain), r"c:\users\a\videos\winrust wallpapers\rain.mp4");
        assert_eq!(path_key(r"C:/Users/a/Videos/WinRust Wallpapers/Rain.mp4"), path_key(plain));
        assert_eq!(path_key(r"\\?\UNC\server\share\Rain.mp4"), r"\\server\share\rain.mp4");
        assert_ne!(path_key(plain), path_key(r"\\?\C:\Users\a\Videos\WinRust Wallpapers\Rain (2).mp4"));
    }

    #[test]
    fn the_trash_button_is_the_corner_of_its_picture() {
        let mut a = App { dpi: 96, ..App::default() };
        let (l, r) = crate::draw::col(940, 96);
        let second = l + (r - l) / super::super::PER_LINE as i32 * 2; // the right end of the second picture's column
        let hit = |a: &App, row, c, x, y| remove_hit(a, 940, row, c, x, y);
        assert!(hit(&a, 0, 1, second - 24, ROWS_TOP + 20));
        assert!(!hit(&a, 0, 1, second - 60, ROWS_TOP + 20), "the picture itself is a play click");
        assert!(!hit(&a, 0, 1, second - 24, ROWS_TOP + 60), "below the button");
        assert!(!hit(&a, 0, 0, second - 24, ROWS_TOP + 20), "another picture");
        assert!(hit(&a, 2, 1, second - 24, ROWS_TOP + ROW_H * 2 + 20));
        a.scroll = ROW_H;
        assert!(hit(&a, 2, 1, second - 24, ROWS_TOP + ROW_H + 20), "it scrolls with the page");
    }
}
