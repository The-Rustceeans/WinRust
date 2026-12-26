//! Win+V without Explorer (#171): the bar listens to the clipboard and keeps the last texts and images copied;
//! Win+V opens a Windows 11-style clipboard panel with multi-line text cards, image previews, pin/unpin,
//! individual remove, and clear all (preserving pinned and protected entries). In memory only: nothing is written to disk,
//! and copies a password manager marks as private are not kept.
use std::{
    cell::{Cell, RefCell},
    mem::{size_of, zeroed},
    ptr::{null, null_mut},
    sync::{Mutex, atomic::{AtomicBool, AtomicIsize, Ordering}},
};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::{Dwm::*, Gdi::*},
    System::{DataExchange::*, LibraryLoader::GetModuleHandleW, Memory::*},
    UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
};

pub(super) const MAX: usize = 25;
pub(super) const CF_DIB: u32 = 8;
pub(super) const CF_UNICODETEXT: u32 = 13;
pub(super) const MAX_RAW_IMAGE_BYTES: usize = 128 * 1024 * 1024; // as copied: a 4K screen is 32 MB, two are 64
pub(super) const MAX_IMAGE_BYTES: usize = 24 * 1024 * 1024; // as kept: packed
pub(super) const MAX_TOTAL_IMAGE_BYTES: usize = 32 * 1024 * 1024; // as kept: packed
pub(super) const MAX_TEXT_UNITS: usize = 1024 * 1024; // UTF-16 units; a longer copy is left out of history, not cut

// Panel layout in logical pixels (scaled by crate::sc).
pub(super) const PANEL_W: i32 = 356;
pub(super) const PANEL_MAX_H: i32 = 474;
pub(super) const HEAD_H: i32 = 64;
pub(super) const PAD_X: i32 = 14;
pub(super) const CARD_GAP: i32 = 8;
pub(super) const TEXT_CARD_H: i32 = 76;
const IMG_CARD_H: i32 = 108;
pub(super) const BTN_SZ: i32 = 26;
pub(super) const EMPTY_H: i32 = 168;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Content {
    Text(String),
    Image { dib: Packed, thumb: Vec<u8>, w: i32, h: i32 },
    Files(Vec<String>), // the paths of a copy made in a file manager (#3398)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub content: Content,
    pub pinned: bool,
    protected: bool,
    order: u64,
}

impl Entry {
    fn kept(&self) -> bool { self.pinned || self.protected }
    pub(super) fn image_bytes(&self) -> usize {
        match &self.content {
            Content::Image { dib, thumb, .. } => dib.size() + thumb.len(),
            Content::Text(_) | Content::Files(_) => 0,
        }
    }

    pub(super) fn card_height(&self) -> i32 {
        match self.content {
            Content::Text(_) | Content::Files(_) => TEXT_CARD_H,
            Content::Image { .. } => IMG_CARD_H,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Hit {
    Close,
    Clear,
    Card(usize),
    Remove(usize),
    Protect(usize),
    Pin(usize),
}

pub(super) struct PanelState {
    pub(super) hwnd: HWND,
    pub(super) bar: HWND,
    pub(super) target: HWND,
    pub(super) scroll: i32,
    pub(super) sel: usize,
    pub(super) hover: Option<Hit>,
    pub(super) tracking: bool,
    pub(super) dragging: bool,
    pub(super) query: String,     // what was typed to search (#3397); empty: every card shows
    pub(super) shown: Vec<usize>, // the places in HIST of the cards on show, in their order
}

thread_local! {
    pub(super) static HIST: RefCell<Vec<Entry>> = const { RefCell::new(Vec::new()) };
    pub(super) static PANEL: RefCell<Option<PanelState>> = const { RefCell::new(None) };
    pub(super) static CLASS_READY: Cell<bool> = const { Cell::new(false) };
}

/// Starts listening (WM_CLIPBOARDUPDATE comes to `bar`).
pub unsafe fn init(bar: HWND) {
    AddClipboardFormatListener(bar);
}

pub unsafe fn invalidate() {
    PANEL.with_borrow(|p| {
        if let Some(s) = p.as_ref() {
            InvalidateRect(s.hwnd, null(), 0);
        }
    });
}

/// True while the no-activate panel is open; the keyboard hook thread calls this to decide
/// whether to route navigation keys to it instead of the focused window underneath.
pub fn is_open() -> bool {
    PANEL_HW.load(Ordering::SeqCst) != 0
}

/// Forward a navigation key or a typed one to the panel (called from the hook thread). Returns true if the
/// panel is open, so the hook eats the key instead of letting it reach the focused window.
pub unsafe fn forward_key(vk: u16, scan: u16, shift: bool, altgr: bool) -> bool {
    let hw = PANEL_HW.load(Ordering::SeqCst) as HWND;
    if hw.is_null() {
        return false;
    }
    PostMessageW(hw, KEY, vk as usize, search::pack(scan, shift, altgr));
    true
}

pub(super) fn empty_hint(snip: winrust_common::shortcuts::Shortcut) -> String {
    if snip.is_none() {
        winrust_common::t!("Скопируйте текст или сделайте скриншот, чтобы сохранить изображение", "Copy text or take a screenshot to save an image", ar: "انسخ نصًا أو التقط لقطة شاشة لحفظ صورة", ja: "テキストのコピーやスクリーンショットで画像を保存できます", pt: "Copie texto ou faça uma captura de tela para salvar uma imagem", zh: "复制文本或截图以保存图片", es: "Copia texto o haz una captura de pantalla para guardar una imagen", de: "Text kopieren oder einen Screenshot für ein Bild machen", fr: "Copiez du texte ou faites une capture d’écran pour une image", tr: "Metin kopyala veya görsel kaydetmek için ekran görüntüsü al", tw: "複製文字或擷取螢幕畫面以儲存圖片", uk: "Скопіюйте текст або зробіть знімок екрана, щоб зберегти зображення").into()
    } else {
        winrust_common::tf!("Скопируйте текст или сделайте скриншот ({})", "Copy text or press {} to save an image", ar: "انسخ نصًا أو اضغط {} لحفظ صورة", ja: "テキストのコピーや {} で画像を保存できます", pt: "Copie texto ou use {} para salvar uma imagem", zh: "复制文本或按 {} 截取图片", es: "Copia texto o pulsa {} para guardar una imagen", de: "Text kopieren oder {} für ein Bild drücken", fr: "Copiez du texte ou utilisez {} pour une image", tr: "Metin kopyala veya {} ile görsel yakala", tw: "複製文字或按 {} 擷取圖片", uk: "Скопіюйте текст або зробіть знімок екрана ({})", snip.format())
    }
}

mod clipboard;
mod draw;
mod files;
mod layout;
pub(crate) use layout::clamp_to_work;
mod pack;
mod panel;
mod search;
pub use search::hook_key;
mod store;
mod wnd;
#[cfg(test)]
mod hist_tests;

pub use clipboard::{KEY, READ, on_update, read_done};
pub(crate) use clipboard::{get_text_capped, open as open_clipboard, set_text};
use clipboard::PANEL_HW;
use pack::Packed;
pub use panel::show;
