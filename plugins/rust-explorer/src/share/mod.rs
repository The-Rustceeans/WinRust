//! Share submenu: Windows 11 ModernSharing, auto-detected apps (Telegram, LocalSend), and `share.txt` targets.
mod config;
mod system;

pub use config::{CustomTarget, expand_placeholders, ext_matches, load_config};
use config::{detect_localsend, detect_telegram, is_batch_target, open_config_file};
use system::show_system_share;

use std::{path::PathBuf, process::Command, ptr};
use windows_sys::Win32::{
    Foundation::HWND,
    UI::{Shell::ShellExecuteW, WindowsAndMessaging::{CreatePopupMenu, HMENU, SW_SHOWNORMAL}},
};
use winrust_common::{t, tf};
use crate::{menu, w, warn};

pub const MENU_SHARE_BASE: u32 = 0x9100;
const MENU_SHARE_MAX: u32 = 0x91FF;


#[derive(Clone, Debug)]
pub enum ShareKind {
    SystemShare,
    Telegram(PathBuf),
    LocalSend(PathBuf),
    Custom(CustomTarget),
    OpenConfig,
}

#[derive(Clone, Debug)]
pub struct ShareEntry {
    pub id: u32,
    pub glyph: &'static str,
    pub label: String,
    pub kind: ShareKind,
    pub sep_before: bool,
}

pub fn build_entries(paths: &[PathBuf]) -> Vec<ShareEntry> {
    let cfg = load_config();
    let mut out = Vec::new();
    let mut next_id = MENU_SHARE_BASE;
    let mut push = |glyph: &'static str, label: String, kind: ShareKind, sep_before: bool| {
        if next_id <= MENU_SHARE_MAX {
            out.push(ShareEntry { id: next_id, glyph, label, kind, sep_before });
            next_id += 1;
        }
    };

    push(
        "\u{E72D}",
        t!("Системный обмен", "Windows Share", ar: "Windows Share", ja: "Windows 共有", pt: "Compartilhar do Windows", zh: "系统分享", es: "Compartir de Windows", de: "Windows-Freigabe", fr: "Partage Windows", tr: "Windows Paylaşımı", tw: "系統分享", ko: "Windows 공유", uk: "Системний обмін", it: "Condivisione di Windows").into(),
        ShareKind::SystemShare,
        false,
    );

    if !paths.is_empty() && paths.iter().all(|p| p.is_file()) {
        if let Some(tg) = detect_telegram() { push("\u{E724}", "Telegram".into(), ShareKind::Telegram(tg), false); }
    }
    if let Some(ls) = detect_localsend() { push("\u{E701}", "LocalSend".into(), ShareKind::LocalSend(ls), false); }

    let mut first_custom = true;
    for target in cfg.targets {
        if !ext_matches(&target.exts, paths) { continue; }
        push("\u{E8A7}", target.label.clone(), ShareKind::Custom(target), first_custom);
        first_custom = false;
    }
    push(
        "\u{E713}",
        t!("Изменить…", "Edit…", ar: "تحرير…", ja: "編集…", pt: "Editar…", zh: "编辑…", es: "Editar…", de: "Bearbeiten…", fr: "Modifier…", tr: "Düzenle…", tw: "編輯…", ko: "편집…", uk: "Змінити…", it: "Modifica…").into(),
        ShareKind::OpenConfig,
        true,
    );
    out
}

pub unsafe fn append_submenu(parent_menu: HMENU, paths: &[PathBuf]) -> Vec<ShareEntry> {
    let entries = build_entries(paths);
    if entries.is_empty() { return entries; }
    let sub = unsafe { CreatePopupMenu() };
    for e in &entries {
        if e.sep_before { unsafe { menu::sep(sub) }; }
        unsafe { menu::item(sub, e.id as usize, e.glyph, &e.label, false) };
    }
    let lbl = t!("Поделиться", "Share", ar: "مشاركة", ja: "共有", pt: "Compartilhar", zh: "分享", es: "Compartir", de: "Teilen", fr: "Partager", tr: "Paylaş", tw: "分享", ko: "공유", uk: "Поділитися", it: "Condividi");
    unsafe { menu::submenu(parent_menu, "\u{E72D}", lbl, sub) };
    entries
}

pub fn is_share_id(id: u32) -> bool { (MENU_SHARE_BASE..=MENU_SHARE_MAX).contains(&id) }

pub fn execute(h: HWND, id: u32, entries: &[ShareEntry], paths: &[PathBuf]) -> bool {
    let Some(entry) = entries.iter().find(|e| e.id == id) else { return false };
    match &entry.kind {
        ShareKind::SystemShare => {
            if let Err(e) = show_system_share(h, paths) {
                let msg = tf!("Не удалось открыть системный обмен: {}", "Couldn't open Windows Share: {}", ar: "تعذر فتح Windows Share: {}", ja: "Windows 共有を開けませんでした: {}", pt: "Não foi possível abrir o Compartilhamento do Windows: {}", zh: "无法打开系统分享面板：{}", es: "No se pudo abrir Compartir de Windows: {}", de: "Windows-Freigabe konnte nicht geöffnet werden: {}", fr: "Impossible d’ouvrir le partage Windows : {}", tr: "Windows Paylaşımı açılamadı: {}", tw: "無法開啟系統分享面板：{}", ko: "Windows 공유를 열 수 없습니다: {}", uk: "Не вдалося відкрити системний обмін: {}", it: "Impossibile aprire la Condivisione di Windows: {}", e);
                warn(h, &msg);
            }
        }
        ShareKind::Telegram(exe) => {
            let mut cmd = Command::new(exe);
            cmd.arg("-sendpath");
            for p in paths { cmd.arg(p); }
            if let Some(dir) = exe.parent() { cmd.current_dir(dir); }
            let _ = cmd.spawn();
        }
        ShareKind::LocalSend(exe) => {
            let mut cmd = Command::new(exe);
            for p in paths { cmd.arg(p); }
            let _ = cmd.spawn();
        }
        ShareKind::Custom(target) => {
            let args = expand_placeholders(&target.args, paths, is_batch_target(&target.exe));
            let cwd = paths.first().and_then(|p| p.parent()).map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
            let (verb_w, exe_w, args_w, cwd_w) = (w("open"), w(&target.exe), w(&args), w(&cwd));
            unsafe {
                ShellExecuteW(
                    h, verb_w.as_ptr(), exe_w.as_ptr(),
                    if args.is_empty() { ptr::null() } else { args_w.as_ptr() },
                    if cwd.is_empty() { ptr::null() } else { cwd_w.as_ptr() },
                    SW_SHOWNORMAL,
                );
            }
        }
        ShareKind::OpenConfig => open_config_file(h),
    }
    true
}

