//! Invalidate only the open tree. On Windows a handle to an open child
//! can prevent its parent from being renamed, even with FILE_SHARE_DELETE.
//! Subscribe at the first directory below the drive and filter by path
//! before recording a change. No journal access or elevation is required.
use super::*;
use std::os::windows::{ffi::OsStrExt, fs::OpenOptionsExt, io::AsRawHandle};
use windows_sys::Win32::{
    Foundation::{GetLastError, WAIT_TIMEOUT, ERROR_NOTIFY_ENUM_DIR},
    Storage::FileSystem::*,
    System::IO::{CancelIoEx, GetOverlappedResult, GetOverlappedResultEx, OVERLAPPED},
};

fn scope(dir: &Path) -> Option<(PathBuf, Vec<u16>)> {
    if !dir.is_absolute() || drive_of(dir).is_none() { return None; }
    let base: PathBuf = dir.components().take(3).collect();
    let mut prefix = Vec::new();
    for component in dir.strip_prefix(&base).ok()?.components() {
        let std::path::Component::Normal(name) = component else { return None; };
        prefix.extend(name.encode_wide());
        prefix.push(b'\\' as u16);
    }
    Some((base, prefix))
}

fn relative<'a>(path: &'a [u16], prefix: &[u16]) -> Option<&'a [u16]> {
    use windows_sys::Win32::Globalization::{CSTR_EQUAL, CompareStringOrdinal};
    if prefix.len() >= path.len() { return None; }
    let (parent, name) = path.split_at(prefix.len());
    if parent == prefix { return Some(name); }
    let len = prefix.len() as i32;
    (unsafe { CompareStringOrdinal(parent.as_ptr(), len, prefix.as_ptr(), len, 1) } == CSTR_EQUAL).then_some(name)
}

fn records(mut data: &[u8], mut visit: impl FnMut(&[u16], bool)) -> Option<()> {
    while data.len() >= 12 {
        let next = u32::from_le_bytes(data[..4].try_into().ok()?) as usize;
        let action = u32::from_le_bytes(data[4..8].try_into().ok()?);
        let len = u32::from_le_bytes(data[8..12].try_into().ok()?) as usize;
        if len == 0 || !len.is_multiple_of(2) || len > data.len() - 12 { return None; }
        let name: Vec<_> = data[12..12 + len].chunks_exact(2).map(|p| u16::from_le_bytes([p[0], p[1]])).collect();
        visit(&name, matches!(action, FILE_ACTION_REMOVED | FILE_ACTION_RENAMED_OLD_NAME));
        if next == 0 { return Some(()); }
        if next < 12 + len || !next.is_multiple_of(4) { return None; }
        data = data.get(next..)?;
    }
    None
}

pub(super) fn observe(watch: &Watch, ready: impl FnOnce(), live: impl Fn() -> bool) {
    let Some(letter) = drive_of(&watch.dir) else { return ready() };
    let root = w(&format!("{letter}:\\"));
    // Never hold removable media open while waiting for changes.
    if unsafe { GetDriveTypeW(root.as_ptr()) } != 3 { return ready(); }
    let Some((base, prefix)) = scope(&watch.dir) else { return ready() };
    if exact::symlink_metadata(&base).map_or(true, |m| m.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0) { return ready(); }
    let Ok(file) = fs::OpenOptions::new().access_mode(FILE_LIST_DIRECTORY)
        .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OVERLAPPED | FILE_FLAG_OPEN_NO_RECALL | FILE_FLAG_OPEN_REPARSE_POINT)
        .open(exact::exact(&base)) else { return ready() };
    let handle = file.as_raw_handle();
    let mut buffer = vec![0u32; 16384];
    let filters = FILE_NOTIFY_CHANGE_FILE_NAME | FILE_NOTIFY_CHANGE_DIR_NAME | FILE_NOTIFY_CHANGE_SIZE;
    let mut launch = Some(ready);
    while live() {
        // Only one outstanding operation per handle. The file itself signals
        // completion. Keep both buffers alive until completion or cancellation.
        let mut op = OVERLAPPED::default();
        let mut n = 0;
        let ok = unsafe { ReadDirectoryChangesW(handle, buffer.as_mut_ptr().cast(), size_of_val(&buffer[..]) as u32,
            1, filters, ptr::null_mut(), &mut op, None) };
        if let Some(start) = launch.take() { start(); }
        if ok == 0 { watch.overflow(); break; }
        loop {
            if unsafe { GetOverlappedResultEx(handle, &op, &mut n, 200, 0) } != 0 { break; }
            match unsafe { GetLastError() } {
                WAIT_TIMEOUT if live() => continue,
                WAIT_TIMEOUT => {
                    unsafe {
                        CancelIoEx(handle, &op);
                        GetOverlappedResult(handle, &op, &mut n, 1);
                    }
                    return;
                }
                ERROR_NOTIFY_ENUM_DIR => { n = 0; break; }
                _ => { watch.overflow(); return; }
            }
        }
        let data = unsafe { std::slice::from_raw_parts(buffer.as_ptr().cast::<u8>(), size_of_val(&buffer[..])) };
        if data.get(..n as usize).and_then(|b| records(b, |path, _| {
            if let Some(local) = relative(path, &prefix) { watch.changed(local); }
        })).is_none() {
            watch.overflow();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{sync::{atomic::AtomicBool, mpsc}, time::{Duration, Instant}};

    fn event(action: u32, path: &str, more: bool) -> Vec<u8> {
        let name: Vec<_> = path.encode_utf16().flat_map(u16::to_le_bytes).collect();
        let size = (12 + name.len()).next_multiple_of(4);
        let mut buf = vec![0; size];
        if more { buf[..4].copy_from_slice(&(size as u32).to_le_bytes()); }
        buf[4..8].copy_from_slice(&action.to_le_bytes());
        buf[8..12].copy_from_slice(&(name.len() as u32).to_le_bytes());
        buf[12..12 + name.len()].copy_from_slice(&name);
        buf
    }

    #[test]
    fn both_halves_of_a_move_and_truncated_data() {
        let mut change = event(FILE_ACTION_RENAMED_OLD_NAME, r"parent\old", true);
        change.extend(event(FILE_ACTION_RENAMED_NEW_NAME, r"other\音楽", false));
        let mut seen = Vec::new();
        assert_eq!(records(&change, |name, gone| seen.push((String::from_utf16_lossy(name), gone))), Some(()));
        assert_eq!(seen, [(r"parent\old".to_owned(), true), (r"other\音楽".to_owned(), false)]);
        for end in [0, 3, 10, 12, 16, change.len() - 3] {
            assert!(records(&change[..end], |_, _| {}).is_none());
        }
        change[0] = 4;
        assert!(records(&change, |_, _| {}).is_none());
    }

    #[test]
    fn filter_keeps_only_the_requested_branch_on_component_boundaries() {
        let (base, prefix) = scope(Path::new(r"C:\Work\Source\demo")).unwrap();
        assert_eq!(base, Path::new(r"C:\Work"));
        let included = |s: &str| relative(&s.encode_utf16().collect::<Vec<_>>(), &prefix).map(String::from_utf16_lossy);
        assert_eq!(included(r"source\DEMO\Docs\a"), Some(r"Docs\a".into()));
        assert_eq!(included(r"Source\demo2\file"), None);
        assert_eq!(included(r"Other\demo\file"), None);
        assert_eq!(included(r"Source\demo"), None);
        assert!(scope(Path::new(r"\\server\share\Docs")).is_none());
    }

    #[test]
    fn deep_edits_are_reported_and_the_directory_handle_is_released() {
        let parent = env::temp_dir().join(format!("rx-size-watch-{}", std::process::id()));
        fs::create_dir(&parent).unwrap();
        let dir = parent.join("listing");
        fs::create_dir(&dir).unwrap();
        let nested = dir.join(r"Résumé 音楽\one\two");
        fs::create_dir_all(&nested).unwrap();
        let sample = nested.join("changed.txt");
        fs::write(&sample, "a").unwrap();
        let index = Arc::new(Watch { dir: dir.clone(), era: 0, dirty: Mutex::default() });
        let (tx, rx) = mpsc::channel();
        let live = Arc::new(AtomicBool::new(true));
        let child = index.clone();
        let keep = live.clone();
        let handle = std::thread::spawn(move || {
            observe(&child, || { let _ = tx.send(()); }, || keep.load(Relaxed));
        });
        rx.recv_timeout(Duration::from_secs(5)).unwrap();
        fs::write(&sample, "larger").unwrap();
        let start = Instant::now();
        let changed = loop {
            if index.dirty.lock().unwrap().matches("Résumé 音楽") { break true; }
            if handle.is_finished() || start.elapsed() > Duration::from_secs(3) { break false; }
            std::thread::sleep(Duration::from_millis(25));
        };
        let renamed = parent.with_file_name(format!("rx-size-watch-moved-{}", std::process::id()));
        let moved = fs::rename(&parent, &renamed);
        live.store(false, Relaxed);
        handle.join().unwrap();
        fs::remove_dir_all(if moved.is_ok() { &renamed } else { &parent }).unwrap();
        moved.expect("watch must allow renaming the parent");
        assert!(changed);
    }
}
