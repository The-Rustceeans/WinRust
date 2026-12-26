//! Windows Tools grouping, AppsFolder resolution, and catalog sorting.

use super::*;
use super::layout::born_of;
use super::loader::Apartment;

pub(super) fn replaced_by_wintools(path: &str) -> bool {
    let p = path.to_lowercase();
    ["microsoft.windowscalculator_", "microsoft.windowsnotepad_", "microsoft.zunemusic_", r"\devmgmt.msc", r"\diskmgmt.msc", r"\notepad.lnk", r"\calculator.lnk", r"\registry editor.lnk", r"\event viewer.lnk", r"\windows media player legacy.lnk"]
        .iter()
        .any(|x| p.contains(x))
}

/// The Start menu folder a shortcut sits in (the first one below "Programs").
pub(in crate::fly) fn group_of(path: &str) -> Option<&str> {
    path.split_once(r"\Start Menu\Programs\")?.1.split_once('\\').map(|p| p.0)
}

/// What Windows' own Start does with an entry of the list.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(in crate::fly) enum Shown {
    App,
    Tool, // one of Windows' own tools: in the Windows Tools folder, as Windows 11 keeps them
    No,   // a manual, web link, installer or uninstaller: Windows' Start does not list it
}

/// The folder row Windows 11 has in place of Administrative Tools, Accessories, System Tools and Windows PowerShell.
pub(super) fn windows_tools() -> &'static str {
    t!("Инструменты Windows", "Windows Tools", ar: "أدوات Windows", ja: "Windows ツール", pt: "Ferramentas do Windows", zh: "Windows 工具", es: "Herramientas de Windows", de: "Windows-Tools", fr: "Outils Windows", tr: "Windows Araçları", tw: "Windows 工具", ko: "Windows 도구", uk: "Інструменти Windows", it: "Strumenti di Windows")
}

/// How Windows' own Start shows an entry. `folder`: its Start menu folder (None at the top), `target`: what it opens, in lower
/// case (the Apps folder id when it has no shortcut, "" when the shortcut names no file), `windir`: %SystemRoot% in lower case,
/// `shortcut`: the entry is a .lnk of the Start menu folders.
pub(in crate::fly) fn shown_like_windows(folder: Option<&str>, name: &str, target: &str, windir: &str, shortcut: bool) -> Shown {
    const TOOLS: [&str; 7] = ["administrative tools", "accessories", "system tools", "windows powershell", "windows accessories", "windows administrative tools", "windows system"];
    const NOT_APPS: [&str; 16] = ["txt", "rtf", "pdf", "chm", "hlp", "htm", "html", "md", "doc", "docx", "xps", "log", "ini", "nfo", "msi", "url"];
    let folder = folder.map(str::to_lowercase);
    if folder.as_deref().is_some_and(|f| f == "startup" || f == "maintenance") {
        return Shown::No;
    }
    let t = target.trim_matches('"');
    let file = t.rsplit(['\\', '/']).next().unwrap_or(t);
    let doc = file.rsplit_once('.').is_some_and(|(_, ext)| NOT_APPS.contains(&ext));
    if t.starts_with("http://") || t.starts_with("https://") || doc || file.starts_with("unins") {
        return Shown::No; // unins000.exe, uninstall.exe, uninst.exe
    }
    if (folder.is_none() && name.eq_ignore_ascii_case("Administrative Tools")) || t == "microsoft.windows.administrativetools" {
        return Shown::No; // the shortcut and the Apps folder item for the folder that the Windows Tools row stands for
    }
    if folder.as_deref().is_some_and(|f| TOOLS.contains(&f)) {
        return Shown::Tool; // the old folders of Windows' tools
    }
    // Windows' programs the Apps folder lists without any shortcut (Services, Print Management, the Control Panel items), by
    // path or by its known-folder ids (System32, SysWOW64, Windows). A shortcut keeps its place: a Visual Studio prompt is cmd.exe,
    // WSL and Windows Sandbox sit in the Windows folder too, and Windows' Start lists them as apps.
    const WIN_IDS: [&str; 3] = [r"{1ac14e77-02e7-4e5d-b744-2eb1ae5198b7}\", r"{d65231b0-b2f1-4857-a4ce-a8e7c6ea7d27}\", r"{f38bf404-1d43-42f2-9305-67de0b28fc23}\"];
    let in_windir = !windir.is_empty() && t.strip_prefix(windir).is_some_and(|r| r.starts_with('\\'));
    if !shortcut && (in_windir || WIN_IDS.iter().any(|i| t.starts_with(i))) {
        return Shown::Tool;
    }
    Shown::App
}

/// The file an Apps folder item of a desktop app opens, in lower case: its id is that path, often below a known folder
/// ("{6D809377-6AF0-444B-8957-A3773F02200E}\VideoLAN\VLC\vlc.exe" is in Program Files). None for packaged apps and AUMIDs.
#[cfg(test)]
pub(in crate::fly) fn apps_folder_target(id: &str) -> Option<String> {
    folder_target(id, &mut Default::default())
}

fn folder_target(id: &str, roots: &mut std::collections::HashMap<String, String>) -> Option<String> {
    if id.get(1..3) == Some(r":\") {
        return Some(id.to_lowercase());
    }
    let (guid, rest) = id.strip_prefix('{')?.split_once(r"}\")?;
    let base = if let Some(base) = roots.get(guid) { base } else { unsafe {
        use windows::Win32::{System::Com::{CLSIDFromString, CoTaskMemFree}, UI::Shell::{KF_FLAG_DEFAULT, SHGetKnownFolderPath}};
        let g = CLSIDFromString(windows::core::PCWSTR(wide(&format!("{{{guid}}}")).as_ptr())).ok()?;
        let p = SHGetKnownFolderPath(&g, KF_FLAG_DEFAULT, None).ok()?;
        let s = p.to_string().ok();
        CoTaskMemFree(Some(p.0 as *const _));
        roots.entry(guid.to_string()).or_insert(s?)
    }};
    Some(format!(r"{base}\{rest}").to_lowercase())
}

/// The list with nothing typed: `first` (the pinned apps), then loose apps and folders A to Z; the open folder's apps under it.
/// `keys[i]`: (the folder entry i is listed under, the folder whose row entry i is).
pub(in crate::fly) fn grouped(keys: &[(Option<&str>, Option<&str>)], first: Vec<usize>, open: &str) -> Vec<usize> {
    // A folder row may follow its children. Index all rows, even those already listed in first.
    let rows: std::collections::HashSet<&str> = keys.iter().filter_map(|k| k.1).collect();
    let mut pinned = vec![false; if first.is_empty() { 0 } else { keys.len() }];
    for &i in &first {
        if let Some(slot) = pinned.get_mut(i) {
            *slot = true;
        }
    }
    let listed = |i: usize| pinned.get(i).copied().unwrap_or(false);
    let mut v = first;
    for (i, &(parent, row)) in keys.iter().enumerate() {
        if listed(i) || parent.is_some_and(|g| rows.contains(g)) {
            continue;
        }
        v.push(i);
        if row == Some(open) {
            v.extend((0..keys.len()).filter(|&k| keys[k].0 == row && !listed(k)));
        }
    }
    v
}

// Resolve package dates and shortcut aliases while the Start Menu folders are still being read.
pub(super) fn catalog() -> Vec<(String, String, Option<String>, u64)> {
    let _com = Apartment::new();
    let mut roots = Default::default();
    apps_folder().into_iter().map(|(name, id)| {
        let target = folder_target(&id, &mut roots);
        let time = if id.contains('!') { born_of(&format!(r"shell:AppsFolder\{id}")) } else { 0 };
        (name, id, target, time)
    }).collect()
}

/// (display name, app id) of everything in the shell's Apps folder (what the Windows Start menu lists). Shared with the
/// search card, which finds Store apps by the same list.
pub fn apps_folder() -> Vec<(String, String)> {
    winrust_common::apps::apps_folder()
}
