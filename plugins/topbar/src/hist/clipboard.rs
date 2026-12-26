//! Background Win32 clipboard reading and writing.

use super::*;
use super::panel::resize_and_repaint;
use super::pack::*;
use super::store::*;

/// Posted to the bar when a copy has been read: `read_done` keeps it.
pub const READ: u32 = WM_APP + 61;
/// A navigation key forwarded from the low-level hook. The panel is WS_EX_NOACTIVATE and never takes the focus,
/// so it cannot receive WM_KEYDOWN itself; the hook posts this instead (same trick as the Alt+Tab switcher).
pub const KEY: u32 = WM_APP + 62;
/// Panel hwnd exposed to the hook thread; the panel state itself is thread-local on the UI thread.
pub(super) static PANEL_HW: AtomicIsize = AtomicIsize::new(0);
pub(super) const CLOSE_TIMER: usize = 1;
static READING: AtomicBool = AtomicBool::new(false);
static AGAIN: AtomicBool = AtomicBool::new(false);
static READ_OUT: Mutex<Vec<Content>> = Mutex::new(Vec::new());
/// The clipboard as `set_entry` left it. That change is not read back: the reader would hold the clipboard open just
/// when the app the paste goes to asks for it, and a file manager that finds it taken reports an error (#3398).
static OWN: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// WM_CLIPBOARDUPDATE. Asking for the data can wait for the app that copied it (it may render it only when asked), and a
/// busy one held the bar meanwhile: the clipboard is read on a thread of its own, one copy after the other.
pub unsafe fn on_update(bar: HWND) {
    if GetClipboardSequenceNumber() == OWN.load(Ordering::SeqCst) {
        return; // our own paste: `paste_index` has put the entry first already
    }
    AGAIN.store(true, Ordering::SeqCst);
    if READING.swap(true, Ordering::SeqCst) {
        return; // the reader looks again when it is done
    }
    let bar = bar as usize;
    let started = std::thread::Builder::new().name("clipboard".into()).spawn(move || loop {
        while AGAIN.swap(false, Ordering::SeqCst) {
            if let Some(c) = unsafe { read() } {
                READ_OUT.lock().unwrap_or_else(|e| e.into_inner()).push(c);
                unsafe { PostMessageW(bar as HWND, READ, 0, 0) };
            }
        }
        READING.store(false, Ordering::SeqCst);
        // a copy that came in between the last look and now
        if !AGAIN.load(Ordering::SeqCst) || READING.swap(true, Ordering::SeqCst) {
            break;
        }
    });
    if started.is_err() {
        READING.store(false, Ordering::SeqCst);
    }
}

/// The copies the reader has kept go into the history, on the bar's thread.
pub unsafe fn read_done() {
    let fresh = std::mem::take(&mut *READ_OUT.lock().unwrap_or_else(|e| e.into_inner()));
    if fresh.is_empty() {
        return;
    }
    HIST.with_borrow_mut(|v| fresh.into_iter().for_each(|c| push(v, c)));
    if let Some(hw) = PANEL.with_borrow(|p| p.as_ref().map(|s| s.hwnd)) {
        resize_and_repaint(hw);
    }
}

/// The new text, image or list of files, unless the copying app asked clipboard history not to keep it.
pub(super) unsafe fn read() -> Option<Content> {
    let excluded = ["ExcludeClipboardContentFromMonitorProcessing", "Clipboard Viewer Ignore"].iter().any(|f| IsClipboardFormatAvailable(format(f)) != 0);
    let has_text = IsClipboardFormatAvailable(CF_UNICODETEXT) != 0;
    let has_dib = IsClipboardFormatAvailable(CF_DIB) != 0;
    let has_files = IsClipboardFormatAvailable(files::CF_HDROP) != 0;
    if excluded || (!has_text && !has_dib && !has_files) {
        return None;
    }
    if !open(null_mut()) {
        return None;
    }
    let can_include_fmt = format("CanIncludeInClipboardHistory");
    let mut allowed = true;
    if IsClipboardFormatAvailable(can_include_fmt) != 0 {
        let h = GetClipboardData(can_include_fmt);
        if !h.is_null() {
            let len = GlobalSize(h as _);
            let p = GlobalLock(h as _) as *const u8;
            if !p.is_null() {
                allowed = allows_history(Some(std::slice::from_raw_parts(p, len.min(4))));
                GlobalUnlock(h as _);
            }
        }
    }
    let mut captured = None;
    let mut image = None;
    if allowed && has_text {
        let h = GetClipboardData(CF_UNICODETEXT);
        if !h.is_null() {
            let p = GlobalLock(h as _) as *const u16;
            if !p.is_null() {
                let n = (0..(GlobalSize(h as _) / 2).min(MAX_TEXT_UNITS + 1)).take_while(|&i| *p.add(i) != 0).count();
                let s = if n <= MAX_TEXT_UNITS { String::from_utf16_lossy(std::slice::from_raw_parts(p, n)) } else { String::new() };
                GlobalUnlock(h as _);
                if !s.trim().is_empty() {
                    captured = Some(Content::Text(s));
                }
            }
        }
    }
    if allowed && captured.is_none() && has_dib {
        let h = GetClipboardData(CF_DIB);
        if !h.is_null() {
            let len = GlobalSize(h as _);
            if (40..=MAX_RAW_IMAGE_BYTES).contains(&len) {
                let p = GlobalLock(h as _) as *const u8;
                if !p.is_null() {
                    let bytes = std::slice::from_raw_parts(p, len).to_vec();
                    GlobalUnlock(h as _);
                    if let Some((w, h)) = dib_dims(&bytes).filter(|_| dib_complete(&bytes)) {
                        image = Some((bytes, w, h));
                    }
                }
            }
        }
    }
    // a text or a picture that came with the files says more than their names: the files are for a copy that is only files
    let copied = if allowed && captured.is_none() && image.is_none() && has_files { files::read() } else { None };
    CloseClipboard();
    // packed only now: other programs must not wait for the clipboard meanwhile
    captured.or_else(|| image.map(|(dib, w, h)| Content::Image { thumb: thumbnail(&dib, w, h), dib: Packed::new(dib), w, h })).or(copied)
}

/// Opens the clipboard; another program may have it open for a moment.
pub(crate) unsafe fn open(owner: HWND) -> bool {
    (0..5).any(|i| {
        if i > 0 {
            std::thread::sleep(std::time::Duration::from_millis(30));
        }
        OpenClipboard(owner) != 0
    })
}

/// Puts these formats on the clipboard in place of what is there (a list of files goes with its drop effect).
pub(super) unsafe fn set_formats(bar: HWND, formats: &[(u32, &[u8])]) -> bool {
    let blocks: Vec<HGLOBAL> = formats
        .iter()
        .map(|&(_, bytes)| {
            let g = GlobalAlloc(GMEM_MOVEABLE, bytes.len());
            if !g.is_null() {
                std::ptr::copy_nonoverlapping(bytes.as_ptr(), GlobalLock(g) as *mut u8, bytes.len());
                GlobalUnlock(g);
            }
            g
        })
        .collect();
    if blocks.iter().any(|g| g.is_null()) || !open(bar) {
        blocks.iter().filter(|g| !g.is_null()).for_each(|&g| _ = GlobalFree(g));
        return false;
    }
    EmptyClipboard();
    let mut ok = true;
    for (&(fmt, _), &g) in formats.iter().zip(&blocks) {
        if SetClipboardData(fmt, g as _).is_null() {
            GlobalFree(g); // the clipboard owns only the memory it took
            ok = false;
        }
    }
    CloseClipboard();
    ok
}

unsafe fn set_bytes(bar: HWND, fmt: u32, bytes: &[u8]) -> bool {
    set_formats(bar, &[(fmt, bytes)])
}

/// Reads up to `max_chars` characters of Unicode clipboard text without allocating unbounded buffers.
pub(crate) unsafe fn get_text_capped(hw: HWND, max_chars: usize) -> Option<String> {
    if max_chars == 0 || IsClipboardFormatAvailable(CF_UNICODETEXT) == 0 || OpenClipboard(hw) == 0 {
        return None;
    }
    let h = GetClipboardData(CF_UNICODETEXT);
    let mut s = None;
    if !h.is_null() {
        let p = GlobalLock(h as _) as *const u16;
        if !p.is_null() {
            // Allow up to 2 UTF-16 code units per requested char for surrogate pairs.
            let cap = (GlobalSize(h as _) / 2).min(max_chars.saturating_mul(2));
            let n = (0..cap).take_while(|&i| *p.add(i) != 0).count();
            s = Some(String::from_utf16_lossy(std::slice::from_raw_parts(p, n)).chars().take(max_chars).collect());
            GlobalUnlock(h as _);
        }
    }
    CloseClipboard();
    s
}

pub(crate) unsafe fn set_text(bar: HWND, s: &str) -> bool {
    let w: Vec<u16> = s.encode_utf16().chain([0]).collect();
    let bytes = std::slice::from_raw_parts(w.as_ptr() as *const u8, w.len() * 2);
    set_bytes(bar, CF_UNICODETEXT, bytes)
}

pub(super) unsafe fn set_entry(bar: HWND, entry: &Entry) -> bool {
    let set = match &entry.content {
        Content::Text(s) => set_text(bar, s),
        Content::Image { dib, .. } => dib.unpack().is_some_and(|b| set_bytes(bar, CF_DIB, &b)),
        Content::Files(f) => files::set(bar, f),
    };
    if set {
        OWN.store(GetClipboardSequenceNumber(), Ordering::SeqCst);
    }
    set
}

