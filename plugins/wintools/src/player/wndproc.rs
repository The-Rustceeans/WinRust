use super::layout::{activate, fullscreen, hit, layout, make_menus};
use super::media::{frac, load_subs, open_all, save_list, seek_by, seek_to, set_rate, step, tick, toggle};
use super::paint::{paint_main, paint_screen};
use super::state::*;
use crate::{draw, gui::*};
use windows_sys::Win32::{
    Graphics::Gdi::*,
    System::LibraryLoader::GetModuleHandleW,
    UI::Shell::{DragAcceptFiles, DragFinish, DragQueryFileW, HDROP},
};
use winrust_common::t;

thread_local!(static WHEEL: std::cell::Cell<i32> = const { std::cell::Cell::new(0) }); // what is left of a row over the playlist

pub(super) unsafe extern "system" fn screen_proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_ERASEBKGND => 1,
        WM_PAINT => {
            // the video keeps its frame here, also while it is paused; our own paint would cover it with black
            let video = SCREEN.with_borrow(|s| *s == ScreenKind::Video);
            if let Some(p) = player().filter(|_| video) {
                unsafe {
                    let mut ps: PAINTSTRUCT = std::mem::zeroed();
                    let dc = BeginPaint(h, &mut ps);
                    if p.UpdateVideo().is_err() {
                        draw::fill(dc, &ps.rcPaint, 0);
                    }
                    EndPaint(h, &ps);
                }
            } else {
                draw::paint(h, paint_screen);
            }
            0
        }
        WM_LBUTTONDOWN => {
            unsafe { SetFocus(GetParent(h)) };
            0
        }
        WM_LBUTTONDBLCLK => {
            let parent = unsafe { GetParent(h) };
            unsafe { PostMessageW(parent, WM_COMMAND, 21, 0) };
            0
        }
        _ => unsafe { DefWindowProcW(h, msg, wp, lp) },
    }
}

pub(super) unsafe extern "system" fn proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_CREATE => {
            let screen = unsafe {
                let inst = GetModuleHandleW(std::ptr::null());
                let cls = w("wintools-player-screen");
                let wc = WNDCLASSW {
                    style: CS_DBLCLKS,
                    lpfnWndProc: Some(screen_proc),
                    hInstance: inst,
                    hCursor: LoadCursorW(std::ptr::null_mut(), IDC_ARROW),
                    lpszClassName: cls.as_ptr(),
                    ..std::mem::zeroed()
                };
                RegisterClassW(&wc);
                CreateWindowExW(0, cls.as_ptr(), w("").as_ptr(), WS_CHILD | WS_VISIBLE | WS_CLIPSIBLINGS, 0, 0, 0, 0, h, std::ptr::null_mut(), inst, std::ptr::null())
            };
            SCREEN_HWND.set(screen as isize);
            make_menus();
            unsafe {
                DragAcceptFiles(h, 1);
                SetTimer(h, 1, 250, None);
            }
        }
        WM_GETMINMAXINFO if FULL.get().is_none() => {
            let mm = unsafe { &mut *(lp as *mut MINMAXINFO) };
            mm.ptMinTrackSize = POINT { x: px(700), y: px(420) };
        }
        WM_SIZE if SCREEN_HWND.get() != 0 => {
            layout(h);
        }
        WM_PAINT => {
            draw::paint(h, paint_main);
        }
        WM_ERASEBKGND => {}
        WM_TIMER => {
            tick(h);
        }
        WM_MOUSEMOVE => {
            let (x, y) = draw::point(lp);
            let g = geom();
            let part = hit(&g, x, y);
            let drag = UI.with_borrow(|u| u.drag);
            match drag {
                Some(Part::Seek) => PROG.set(frac(&g.seek, x)),
                Some(Part::Volume) => set_vol(frac(&g.vol, x)),
                _ => {}
            }
            let tracking = UI.with_borrow(|u| u.tracking);
            if !tracking {
                draw::track_leave(h);
            }
            let mut changed = false;
            UI.with_borrow_mut(|u| {
                u.tracking = true;
                if u.hot != part {
                    u.hot = part;
                    changed = true;
                }
            });
            if changed || drag.is_some() {
                redraw(h);
            }
        }
        WM_MOUSELEAVE => {
            UI.with_borrow_mut(|u| {
                u.tracking = false;
                if u.drag.is_none() {
                    u.hot = Part::None;
                }
            });
            redraw(h);
        }
        WM_LBUTTONDOWN => {
            let (x, y) = draw::point(lp);
            let g = geom();
            let part = hit(&g, x, y);
            unsafe { SetFocus(h) };
            match part {
                Part::Seek => {
                    UI.with_borrow_mut(|u| {
                        u.drag = Some(Part::Seek);
                        u.pressed = None;
                    });
                    PROG.set(frac(&g.seek, x));
                    unsafe { SetCapture(h) };
                }
                Part::Volume => {
                    UI.with_borrow_mut(|u| {
                        u.drag = Some(Part::Volume);
                        u.pressed = None;
                    });
                    set_vol(frac(&g.vol, x));
                    unsafe { SetCapture(h) };
                }
                Part::None => UI.with_borrow_mut(|u| u.pressed = None),
                p => UI.with_borrow_mut(|u| u.pressed = Some(p)),
            }
            redraw(h);
        }
        WM_LBUTTONUP => {
            let (x, y) = draw::point(lp);
            let g = geom();
            let drag = UI.with_borrow(|u| u.drag);
            match drag {
                Some(Part::Seek) => {
                    UI.with_borrow_mut(|u| u.drag = None);
                    unsafe { ReleaseCapture() };
                    seek_to(frac(&g.seek, x));
                }
                Some(Part::Volume) => {
                    set_vol(frac(&g.vol, x));
                    UI.with_borrow_mut(|u| u.drag = None);
                    unsafe { ReleaseCapture() };
                }
                _ => {
                    let pressed = UI.with_borrow_mut(|u| u.pressed.take());
                    if let Some(p) = pressed {
                        if p != Part::None && p == hit(&g, x, y) {
                            activate(h, p);
                        }
                    }
                }
            }
            redraw(h);
        }
        WM_CAPTURECHANGED => {
            UI.with_borrow_mut(|u| {
                u.drag = None;
                u.pressed = None;
            });
            redraw(h);
        }
        WM_MOUSEWHEEL => {
            let g = geom();
            let (sx, sy) = draw::point(lp);
            let mut pt = POINT { x: sx, y: sy };
            unsafe { ScreenToClient(h, &mut pt) };
            if g.list_shown && draw::inside(&g.playlist, (pt.x, pt.y)) {
                let delta = (wp >> 16) as i16 as i32;
                // three rows a notch; touchpads and fine wheels send small parts of one
                let rest = WHEEL.get();
                let sum = delta * 3 + if rest.signum() == delta.signum() { rest } else { 0 };
                WHEEL.set(sum % 120);
                let by = -(sum / 120);
                let count = LIST.with_borrow(Vec::len);
                let max = count.saturating_sub(g.visible) as i32;
                UI.with_borrow_mut(|u| u.scroll = (u.scroll as i32 + by).clamp(0, max) as usize);
                redraw(h);
                return 0;
            }
            // elsewhere the wheel is the volume: a notch is as much as an arrow key
            set_vol(volume() + (wp >> 16) as i16 as f32 / 120.0 * 0.05);
            redraw(h);
        }
        WM_SETCURSOR if wp as HWND == h && (lp & 0xffff) == HTCLIENT as isize => {
            let mut pt = POINT { x: 0, y: 0 };
            unsafe { GetCursorPos(&mut pt); ScreenToClient(h, &mut pt) };
            let g = geom();
            if hit(&g, pt.x, pt.y) != Part::None {
                draw::hand();
                return 1;
            }
            return unsafe { DefWindowProcW(h, msg, wp, lp) };
        }
        WM_COMMAND => {
            match wp & 0xffff {
            3 => {
                if let Some(p) = open_file(h, FILTER) {
                    open_all(h, vec![p]);
                }
            }
            4 => step(h, -1),
            5 => toggle(h),
            6 => step(h, 1),
            20 => save_list(h),
            21 => fullscreen(h, FULL.get().is_none()),
            22 => {
                LIST_SHOWN.set(!LIST_SHOWN.get());
                layout(h);
            }
            23 => {
                if let Some(p) = open_file(h, "*.srt|*.srt|") {
                    load_subs(h, &p);
                    if SUBS.with_borrow(Vec::is_empty) {
                        info(h, t!("В файле нет субтитров", "No subtitles in that file", ar: "لا توجد ترجمة مرئية في هذا الملف", tw: "該檔案中沒有字幕", uk: "У файлі немає субтитрів", es: "Ese archivo no tiene subtítulos", fr: "Ce fichier ne contient aucun sous-titre", de: "Keine Untertitel in dieser Datei", tr: "Bu dosyada altyazı yok", it: "Nessun sottotitolo in questo file"));
                    }
                }
            }
            24 => {
                SUBS.set(vec![]);
                SUB_LINE.with_borrow_mut(|s| s.clear());
                layout(h);
            }
            25 => fullscreen(h, false),
            26 => {
                mute();
                redraw(h);
            }
            id @ 30..=35 => set_rate(RATES[id - 30]),
            id @ 50..=52 => REPEAT.set(REPEATS[id - 50].1),
            40 => seek_by(h, -5),
            41 => seek_by(h, 5),
            id @ 42..=43 => {
                set_vol(volume() + if id == 42 { 0.05 } else { -0.05 });
                redraw(h);
            }
            _ => {}
            }
        }
        WM_DROPFILES => {
            let drop = wp as HDROP;
            let mut b = vec![0u16; 32768];
            let count = unsafe { DragQueryFileW(drop, u32::MAX, std::ptr::null_mut(), 0) };
            let files = (0..count)
                .filter_map(|i| (unsafe { DragQueryFileW(drop, i, b.as_mut_ptr(), b.len() as u32) } > 0).then(|| from_w(&b).into()))
                .collect();
            unsafe { DragFinish(drop) };
            open_all(h, files);
        }
        WM_DESTROY => {
            save_vol();
            unsafe {
                KillTimer(h, 1);
                MENUS.with_borrow_mut(|v| for m in v.drain(..) {
                    DestroyMenu(m as HMENU);
                });
                TITLES.with_borrow_mut(Vec::clear);
                if let Some(p) = PLAYER.take() {
                    let _ = p.Shutdown();
                }
                PostQuitMessage(0)
            }
        }
        _ => return unsafe { DefWindowProcW(h, msg, wp, lp) },
    }
    0
}

