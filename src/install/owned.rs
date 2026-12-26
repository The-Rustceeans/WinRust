//! A Program Files directory can predate the install. Never recurse into it (#3400).
use std::{fs, io::ErrorKind, os::windows::fs::MetadataExt, path::{Path, PathBuf}, thread};

pub(crate) fn plain_dir(dir: &Path) -> Result<bool, String> {
    const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
    match fs::symlink_metadata(dir) {
        Ok(m) if m.is_dir() && m.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT == 0 => Ok(true),
        Ok(_) => Err(format!("{}: {}", dir.display(), ErrorKind::InvalidInput)),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(false),
        Err(e) => Err(format!("{}: {e}", dir.display())),
    }
}

/// Windows or an antivirus can hold a just-ended program for a few seconds (#422).
pub(crate) fn remove_file(path: &Path) -> Result<(), String> {
    for attempt in 0..=30 {
        match fs::remove_file(path) {
            Ok(()) => return Ok(()),
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(()),
            Err(e) if attempt < 30 && matches!(e.raw_os_error(), Some(5 | 32)) => {
                thread::sleep(std::time::Duration::from_millis(200));
            }
            Err(e) => return Err(format!("{}: {e}", path.display())),
        }
    }
    unreachable!()
}

/// Only try to prune the directory if we actually found something of ours.
pub(crate) fn remove(dir: &Path, files: &[PathBuf]) -> Result<(), String> {
    if files.is_empty() || !plain_dir(dir)? { return Ok(()); }
    for file in files {
        if file.parent() == Some(dir) {
            remove_file(file)?;
        }
    }
    match fs::remove_dir(dir) {
        Err(e) if !matches!(e.kind(), ErrorKind::NotFound | ErrorKind::DirectoryNotEmpty) => Err(e.to_string()),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("winrust-owned-{name}-{}", std::process::id()));
        fs::create_dir(&d).unwrap();
        d
    }

    #[test]
    fn unrelated_directory_survives_even_when_staging_failed() {
        let d = dir("purge");
        remove(&d, &[]).unwrap();
        assert!(d.is_dir());
        fs::create_dir(d.join("customer")).unwrap();
        let notes = d.join("customer/notes.txt");
        fs::write(&notes, b"keep").unwrap();
        remove(&d, &[d.join("purge.exe")]).unwrap();
        assert_eq!(fs::read(notes).unwrap(), b"keep");
        fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn uninstall_leaves_other_files_and_subdirectories_alone() {
        let d = dir("mixed");
        let owned = ["app.exe.old", "app.exe", "helper.exe"].map(|n| d.join(n));
        for file in &owned { fs::write(file, b"ours").unwrap(); }
        fs::create_dir(d.join("documents")).unwrap();
        let keep = [d.join("app.exe.old.notes"), d.join("documents/settings.txt")];
        for file in &keep { fs::write(file, b"keep").unwrap(); }
        remove(&d, &owned).unwrap();
        remove(&d, &owned).unwrap();
        assert!(owned.iter().all(|p| !p.exists()));
        for file in &keep { assert_eq!(fs::read(file).unwrap(), b"keep"); }
        fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn waits_for_a_busy_backup_before_removing_the_exe() {
        use std::os::windows::fs::OpenOptionsExt;
        let d = dir("busy");
        let files = [d.join("app.exe.old"), d.join("app.exe")];
        for file in &files { fs::write(file, b"ours").unwrap(); }
        let lock = fs::OpenOptions::new().read(true).share_mode(0).open(&files[0]).unwrap();
        let exe = files[1].clone();
        let release = thread::spawn(move || {
            thread::sleep(std::time::Duration::from_millis(300));
            assert!(exe.exists());
            drop(lock);
        });
        remove(&d, &files).unwrap();
        release.join().unwrap();
        assert!(!d.exists());
    }

    #[test]
    fn removes_an_empty_install_directory_and_tolerates_a_repeat() {
        let d = dir("empty");
        let files = [d.join("purge.exe")];
        fs::write(&files[0], b"ours").unwrap();
        remove(&d, &files).unwrap();
        assert!(!d.exists());
        remove(&d, &files).unwrap();
    }
}
