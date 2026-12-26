use crate::{
    APP, DECODING, GEN, SCALE_GEN, TIMER_HQ, WM_IMG, WM_SCALED, start_decode,
    anim, buttons, cache, decode, frame, full, go, menu, open, title, view, wide, zoom_by,
};
use crate::render::{cancel_hq, paint, spawn_hq_scale, wanted_scale, wheel_zoom_factor};
use std::{
    path::Path,
    ptr::null,
    sync::{Arc, atomic::Ordering::Relaxed},
};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    UI::{
        HiDpi::GetDpiForSystem,
        Input::KeyboardAndMouse::*,
        Shell::{DragAcceptFiles, DragFinish, DragQueryFileW, HDROP},
        WindowsAndMessaging::*,
    },
};

/// Does what a key or an on-screen button asks for.
pub(crate) fn run(hwnd: HWND, act: KeyAction) {
    match act {
        KeyAction::Close if full::on() => run(hwnd, KeyAction::FullScreen), // the first Esc only leaves full screen
        KeyAction::Close => unsafe { DestroyWindow(hwnd); },
        KeyAction::FullScreen => {
            full::toggle(hwnd);
            run(hwnd, KeyAction::Fit); // a zoom chosen for the other size would leave it small or cut
        }
        KeyAction::Next => go(hwnd, |i, n| (i + 1).min(n.saturating_sub(1))),
        KeyAction::Prev => go(hwnd, |i, _| i.saturating_sub(1)),
        KeyAction::First => go(hwnd, |_, _| 0),
        KeyAction::Last => go(hwnd, |_, n| n.saturating_sub(1)),
        KeyAction::Delete => menu::delete_current(hwnd),
        KeyAction::Copy => menu::copy(hwnd),
        KeyAction::Print => crate::print::print(hwnd),
        KeyAction::Reveal | KeyAction::Background => menu::file(hwnd, act),
        KeyAction::Zoom(closer) => {
            let mut rc: RECT = unsafe { std::mem::zeroed() };
            unsafe { GetClientRect(hwnd, &mut rc) };
            zoom_by(hwnd, (rc.right as f64 / 2.0, rc.bottom as f64 / 2.0), wheel_zoom_factor(if closer { 120 } else { -120 }));
        }
        KeyAction::ActualSize | KeyAction::Fit => {
            let one = act == KeyAction::ActualSize;
            cancel_hq(hwnd);
            APP.with_borrow_mut(|a| {
                a.immediate_hq = !one;
                (a.zoom, a.off) = (if one { Some(1.0) } else { None }, (0.0, 0.0));
            });
            unsafe { InvalidateRect(hwnd, null(), 0) };
            title(hwnd);
        }
        KeyAction::Rotate(cw) => {
            // R: a quarter turn right (Shift: left); the view fits again
            cancel_hq(hwnd);
            APP.with_borrow_mut(|a| {
                if let Some(i) = a.img.as_ref() {
                    a.img = Some(Arc::new(decode::turned(i, cw)));
                    a.turns = (a.turns + if cw { 1 } else { 3 }) % 4;
                    a.img_gen = a.img_gen.wrapping_add(1);
                    (a.zoom, a.off) = (None, (0.0, 0.0));
                    a.small.clear();
                    a.immediate_hq = true;
                }
            });
            unsafe { InvalidateRect(hwnd, null(), 0) };
            title(hwnd);
        }
    }
}

pub(crate) unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        if msg == winrust_common::style::msg() {
            frame::refresh(hwnd);
            winrust_common::icons::apply(hwnd, 1);
            return 0;
        }
        if let Some(r) = buttons::message(hwnd, msg, wp, lp).or_else(|| anim::message(hwnd, msg, lp)) {
            return r;
        }
        let client = || {
            let mut rc: RECT = std::mem::zeroed();
            GetClientRect(hwnd, &mut rc);
            (rc.right as f64, rc.bottom as f64)
        };
        match msg {
            WM_CREATE => {
                let dpi = GetDpiForSystem() as i32;
                let f = CreateFontW(-(18 * dpi / 96), 0, 0, 0, 400, 0, 0, 0, 1, 0, 0, 5, 0, wide(winrust_common::style::sans_face()).as_ptr());
                APP.with_borrow_mut(|a| (a.dpi, a.font) = (dpi, f as isize));
                DragAcceptFiles(hwnd, 1);
                0
            }
            WM_THEMECHANGED | WM_SETTINGCHANGE => {
                let result = DefWindowProcW(hwnd, msg, wp, lp);
                frame::refresh(hwnd);
                result
            }
            WM_PAINT => {
                paint(hwnd);
                0
            }
            WM_CONTEXTMENU => {
                menu::open(hwnd, lp);
                0
            }
            WM_ERASEBKGND => 1,
            WM_SIZE => {
                InvalidateRect(hwnd, null(), 0);
                title(hwnd); // a fitted picture changes its zoom with the window
                0
            }
            WM_DROPFILES => {
                let d = wp as HDROP;
                let mut buf = [0u16; 1024];
                let n = DragQueryFileW(d, 0, buf.as_mut_ptr(), buf.len() as u32) as usize;
                DragFinish(d);
                open(hwnd, Path::new(&String::from_utf16_lossy(&buf[..n])));
                0
            }
            WM_IMG => {
                let (g, r) = *Box::from_raw(lp as *mut (u32, Result<(decode::Img, bool), String>));
                DECODING.fetch_sub(1, Relaxed);
                if g != GEN.load(Relaxed) {
                    start_decode(hwnd); // skipped while the decoders were busy
                } else {
                    anim::reset();
                    cancel_hq(hwnd);
                    APP.with_borrow_mut(|a| match r {
                        Ok((i, alpha)) => {
                            a.img_gen = a.img_gen.wrapping_add(1); // new pixels: the scaled copy is stale even at the same size (#510)
                            a.small.clear();
                            a.immediate_hq = true;
                            (a.img, a.has_alpha, a.note) = (Some(Arc::new(i)), alpha, String::new())
                        }
                        Err(e) => (a.img, a.has_alpha, a.note) = (None, false, winrust_common::tf!("Не удалось открыть это изображение: {}", "Cannot open this picture: {}", ar: "تعذّر فتح هذه الصورة: {}", ja: "この画像を開けません: {}", pt: "Não foi possível abrir esta imagem: {}", zh: "无法打开这张图片：{}", es: "No se puede abrir esta imagen: {}", de: "Dieses Bild kann nicht geöffnet werden: {}", fr: "Impossible d’ouvrir cette image : {}", tr: "Bu resim açılamadı: {}", tw: "無法開啟此圖片：{}", uk: "Не вдалося відкрити це зображення: {}", e)),
                    });
                    InvalidateRect(hwnd, null(), 0);
                    title(hwnd);
                }
                0
            }
            WM_SCALED => {
                let (g, key, px) = *Box::from_raw(lp as *mut (u32, cache::ScaleKey, Vec<u8>));
                if g == SCALE_GEN.load(Relaxed) {
                    let applied = APP.with_borrow_mut(|a| {
                        if a.img_gen == key.shot {
                            a.small.set(key, px);
                            a.pending_scale = None;
                            true
                        } else {
                            false
                        }
                    });
                    if applied {
                        InvalidateRect(hwnd, null(), 0);
                    }
                }
                0
            }
            WM_TIMER => {
                if wp == TIMER_HQ {
                    KillTimer(hwnd, TIMER_HQ);
                    let (cw, ch) = client();
                    let job = APP.with_borrow_mut(|a| {
                        let (key, _, _) = wanted_scale(a, cw as i32, ch as i32)?;
                        if a.small.get(key).is_some() || a.pending_scale == Some(key) {
                            return None;
                        }
                        let img = a.img.clone()?;
                        a.pending_scale = Some(key);
                        Some((img, key))
                    });
                    if let Some((img, key)) = job {
                        spawn_hq_scale(hwnd, img, key);
                    }
                }
                0
            }
            WM_MOUSEWHEEL => {
                let mut p = POINT { x: (lp & 0xFFFF) as i16 as i32, y: (lp >> 16) as i16 as i32 };
                ScreenToClient(hwnd, &mut p);
                zoom_by(hwnd, (p.x as f64, p.y as f64), wheel_zoom_factor((wp >> 16) as i16));
                0
            }
            WM_LBUTTONDOWN => {
                SetCapture(hwnd);
                APP.with_borrow_mut(|a| a.drag = Some(((lp & 0xFFFF) as i16 as i32, (lp >> 16) as i16 as i32)));
                0
            }
            WM_MOUSEMOVE => {
                let (x, y) = ((lp & 0xFFFF) as i16 as i32, (lp >> 16) as i16 as i32);
                let (cw, ch) = client();
                let moved = APP.with_borrow_mut(|a| {
                    let Some((px, py)) = a.drag else { return false };
                    a.immediate_hq = false;
                    if let (Some(i), Some((z, vx, vy))) = (&a.img, view(a, cw, ch)) {
                        let (w, h) = (i.w as f64 * z, i.h as f64 * z);
                        a.off = (crate::kept(vx - (cw - w) / 2.0 + (x - px) as f64, w, cw), crate::kept(vy - (ch - h) / 2.0 + (y - py) as f64, h, ch));
                    }
                    a.drag = Some((x, y));
                    true
                });
                if moved {
                    InvalidateRect(hwnd, null(), 0);
                }
                0
            }
            // the button, or the mouse going to another window in the middle of a drag (Alt+Tab, a message)
            WM_LBUTTONUP | WM_CAPTURECHANGED => {
                if msg == WM_LBUTTONUP {
                    ReleaseCapture();
                }
                APP.with_borrow_mut(|a| a.drag = None);
                0
            }
            WM_LBUTTONDBLCLK => {
                cancel_hq(hwnd);
                let (cw, ch) = client();
                APP.with_borrow_mut(|a| {
                    a.immediate_hq = a.zoom.is_some();
                    if a.zoom.is_none() {
                        crate::zoom_at(a, ((lp & 0xFFFF) as i16 as f64, (lp >> 16) as i16 as f64), 1.0, cw, ch);
                    } else {
                        (a.zoom, a.off) = (None, (0.0, 0.0));
                    }
                });
                InvalidateRect(hwnd, null(), 0);
                title(hwnd);
                0
            }
            m if m == winrust_common::shortcuts::msg() => {
                winrust_common::shortcuts::reload();
                0
            }
            WM_KEYDOWN | WM_SYSKEYDOWN => {
                use winrust_common::shortcuts::{current_mods, snapshot};
                if let Some(act) = photo_key_action(&snapshot(), wp as u32, current_mods()) {
                    if allow_key_event(act, lp) {
                        run(hwnd, act);
                    }
                } else if msg == WM_SYSKEYDOWN {
                    return DefWindowProcW(hwnd, msg, wp, lp); // Alt+F4, Alt+Space
                }
                0
            }
            WM_DESTROY => {
                cancel_hq(hwnd);
                PostQuitMessage(0);
                0
            }
            _ => DefWindowProcW(hwnd, msg, wp, lp),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum KeyAction { Close, Next, Prev, First, Last, Delete, Copy, Print, Reveal, Background, ActualSize, Fit, Rotate(bool), Zoom(bool), FullScreen }

/// Maps a key press in PhotoView to its action, keeping navigation alternatives free from other tools' shortcuts.
pub(crate) fn photo_key_action(table: &winrust_common::shortcuts::Table, vk: u32, mods: u32) -> Option<KeyAction> {
    use winrust_common::shortcuts::{ALL, Action, MOD_CONTROL, MOD_SHIFT, Tool};
    let is = |a: Action| table[a as usize].matches(mods, vk);
    if vk == VK_ESCAPE as u32 && mods == 0 { return Some(KeyAction::Close); }
    const BINDINGS: [(Action, KeyAction); 10] = [
        (Action::PhotoNext, KeyAction::Next), (Action::PhotoPrev, KeyAction::Prev), (Action::PhotoFirst, KeyAction::First),
        (Action::PhotoLast, KeyAction::Last), (Action::PhotoDelete, KeyAction::Delete), (Action::PhotoPrint, KeyAction::Print),
        (Action::PhotoActualSize, KeyAction::ActualSize), (Action::PhotoFit, KeyAction::Fit),
        (Action::PhotoRotateCw, KeyAction::Rotate(true)), (Action::PhotoRotateCcw, KeyAction::Rotate(false)),
    ];
    if let Some((_, act)) = BINDINGS.into_iter().find(|&(a, _)| is(a)) { return Some(act); }
    let taken = |m: u32, k: u32| ALL.iter().any(|&a| a.tool() == Tool::PhotoView && table[a as usize].matches(m, k));
    // "+" needs Shift on some keyboards; Ctrl as in a browser
    if [0, MOD_SHIFT, MOD_CONTROL, MOD_CONTROL | MOD_SHIFT].contains(&mods) && !taken(mods, vk) {
        match vk as u16 {
            VK_OEM_PLUS | VK_ADD => return Some(KeyAction::Zoom(true)),
            VK_OEM_MINUS | VK_SUBTRACT => return Some(KeyAction::Zoom(false)),
            _ => {}
        }
    }
    if mods == 0 {
        return match vk as u16 {
            VK_F11 if !taken(0, vk) => Some(KeyAction::FullScreen),
            VK_SPACE | VK_NEXT if !taken(0, vk) => Some(KeyAction::Next),
            VK_BACK | VK_PRIOR if !taken(0, vk) => Some(KeyAction::Prev),
            k if k == b'0' as u16 && !taken(0, vk) => Some(KeyAction::Fit),
            _ => None,
        };
    }
    (mods == MOD_CONTROL && vk == b'C' as u32 && !taken(mods, vk)).then_some(KeyAction::Copy)
}

/// Skips Windows key auto-repeat (bit 30 of `lParam`) for full-bitmap rotations and print dialogs, keeping repeat for navigation and zoom.
pub(crate) const fn allow_key_event(act: KeyAction, lp: LPARAM) -> bool { !((lp & (1 << 30)) != 0 && matches!(act, KeyAction::Rotate(_) | KeyAction::Print)) }

#[cfg(test)]
mod tests {
    use super::{APP, DECODING, KeyAction, Relaxed, WM_IMG, allow_key_event, anim, decode, proc};

    #[test]
    fn stale_decode_leaves_the_current_animation_rotated() {
        APP.with_borrow_mut(|a| a.turns = 1);
        anim::MOVING.store(true, Relaxed);
        DECODING.fetch_add(1, Relaxed);
        let stale: (u32, Result<(decode::Img, bool), String>) = (u32::MAX, Err(String::new()));
        // The album is empty in this test, so the stale result cannot start another decode.
        unsafe { proc(std::ptr::null_mut(), WM_IMG, 0, Box::into_raw(Box::new(stale)) as isize) };
        let moving = anim::MOVING.swap(false, Relaxed);
        assert_eq!(APP.with_borrow(|a| a.turns), 1);
        assert!(moving);
    }

    #[test]
    fn rotate_skips_key_auto_repeat_while_other_actions_keep_repeating() {
        const FIRST: isize = 0x0013_0001; // scan code + repeat count 1, previous state up
        const REPEAT: isize = (1 << 30) | 0x0013_0001;

        assert!(allow_key_event(KeyAction::Rotate(true), 0));
        assert!(allow_key_event(KeyAction::Rotate(false), 0));
        assert!(allow_key_event(KeyAction::Print, 0));
        assert!(allow_key_event(KeyAction::Rotate(true), FIRST));
        assert!(allow_key_event(KeyAction::Rotate(false), FIRST));
        assert!(allow_key_event(KeyAction::Print, FIRST));
        assert!(!allow_key_event(KeyAction::Rotate(true), 1 << 30));
        assert!(!allow_key_event(KeyAction::Rotate(false), 1 << 30));
        assert!(!allow_key_event(KeyAction::Print, 1 << 30));
        assert!(!allow_key_event(KeyAction::Rotate(true), REPEAT));
        assert!(!allow_key_event(KeyAction::Rotate(false), REPEAT));
        assert!(!allow_key_event(KeyAction::Print, REPEAT));

        for act in [
            KeyAction::Close,
            KeyAction::Next,
            KeyAction::Prev,
            KeyAction::First,
            KeyAction::Last,
            KeyAction::Delete,
            KeyAction::Copy,
            KeyAction::Reveal,
            KeyAction::Background,
            KeyAction::ActualSize,
            KeyAction::Fit,
            KeyAction::Zoom(true),
            KeyAction::Zoom(false),
            KeyAction::FullScreen,
        ] {
            assert!(allow_key_event(act, FIRST), "{act:?} should fire on initial press");
            assert!(allow_key_event(act, REPEAT), "{act:?} should keep working on key auto-repeat");
        }
    }
}

