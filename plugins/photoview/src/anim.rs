//! Animated GIFs. One thread puts the frames together and sends each to the window when its turn comes, so that only one of
//! them is in memory. It works on a copy of the file: the file itself stays free to be moved or deleted.
use crate::{APP, GEN, decode::{Img, MAX_PIXELS, composite_over, turned}, title};
use std::{
    path::Path,
    ptr::null,
    sync::{Arc, atomic::{AtomicBool, Ordering::Relaxed}},
    time::{Duration, Instant},
};
use windows::{
    Win32::{Graphics::Imaging::*, System::Com::*},
    core::{Interface, PCWSTR, w},
};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::InvalidateRect,
    UI::WindowsAndMessaging::*,
};

const WM_FRAME: u32 = WM_APP + 3; // lparam = Box<(u32, Img, Option<Img>)>
const MAX_FILE: u64 = 256 << 20;

/// The picture on screen is an animation: it is stretched by GDI, there is no time for WIC's filter.
pub(crate) static MOVING: AtomicBool = AtomicBool::new(false);
/// A frame is on its way to the window; the next one waits for it.
static SENT: AtomicBool = AtomicBool::new(false);

struct Gif {
    dec: IWICBitmapDecoder,
    all: IWICImagingFactory,
    canvas: Vec<u8>, // premultiplied BGRA, what the frames so far have left
    size: (usize, usize),
    count: u32,
    next: u32,
    _file: Vec<u8>, // read by `dec` until it is dropped
}

unsafe fn number(q: &IWICMetadataQueryReader, name: PCWSTR) -> usize {
    let mut v = StructuredStorage::PROPVARIANT::default();
    unsafe { q.GetMetadataByName(name, &mut v) }.ok().and_then(|()| u16::try_from(&v).ok()).unwrap_or(0) as usize
}

/// A part of the canvas: left, top, width, height.
type Part = (usize, usize, usize, usize);

/// The rows of `part` that are on a canvas of this size: where each starts, in bytes, and how long it is.
fn rows((w, h): (usize, usize), (x, y, pw, ph): Part) -> impl Iterator<Item = (usize, usize)> {
    let len = pw.min(w.saturating_sub(x)) * 4;
    (y..(y + ph).min(h)).map(move |r| ((r * w + x) * 4, len)).filter(|r| r.1 > 0)
}

/// Draws `px`, a frame that fills `part`, over the canvas. A GIF's pixel is either there or not.
fn draw(canvas: &mut [u8], size: (usize, usize), part: Part, px: &[u8]) {
    for ((at, len), row) in rows(size, part).zip(px.chunks_exact(part.2 * 4)) {
        for (to, from) in canvas[at..at + len].as_chunks_mut::<4>().0.iter_mut().zip(row.as_chunks::<4>().0) {
            if from[3] != 0 {
                *to = *from;
            }
        }
    }
}

/// How long a frame stays. Files that ask for no time at all get what browsers give them.
fn delay(hundredths: usize) -> Duration {
    Duration::from_millis(if hundredths < 2 { 100 } else { hundredths as u64 * 10 })
}

impl Gif {
    /// None: not a GIF, or one with a single picture.
    fn open(file: Vec<u8>) -> Option<Gif> {
        if !file.starts_with(b"GIF8") {
            return None;
        }
        unsafe {
            let all: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).ok()?;
            let bytes = all.CreateStream().ok()?;
            bytes.InitializeFromMemory(&file).ok()?;
            let dec = all.CreateDecoderFromStream(&bytes, std::ptr::null(), WICDecodeMetadataCacheOnDemand).ok()?;
            let count = dec.GetFrameCount().ok().filter(|&n| n > 1)?;
            let q = dec.GetMetadataQueryReader().ok()?;
            let size = (number(&q, w!("/logscrdesc/Width")), number(&q, w!("/logscrdesc/Height")));
            let pixels = size.0 * size.1;
            (pixels > 0 && pixels as u64 <= MAX_PIXELS / 8).then(|| Gif { dec, all, canvas: vec![0; pixels * 4], size, count, next: 0, _file: file })
        }
    }

    /// The next picture over `bg`, its uncomposited canvas when translucent (for white-paper printing), and how long it stays.
    fn step(&mut self, bg: [u8; 3]) -> windows::core::Result<(Img, Option<Img>, Duration)> {
        unsafe {
            if self.next == 0 {
                self.canvas.fill(0);
            }
            let frame = self.dec.GetFrame(self.next)?;
            self.next = (self.next + 1) % self.count;
            let q = frame.GetMetadataQueryReader()?;
            let conv = self.all.CreateFormatConverter()?;
            conv.Initialize(&frame, &GUID_WICPixelFormat32bppPBGRA, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom)?;
            let src: IWICBitmapSource = conv.cast()?;
            let (mut fw, mut fh) = (0, 0);
            src.GetSize(&mut fw, &mut fh)?;
            let part = (number(&q, w!("/imgdesc/Left")), number(&q, w!("/imgdesc/Top")), fw as usize, fh as usize);
            // only what the file says: a few bytes may claim gigabytes, and a failed allocation ends the program
            if fw as u64 * fh as u64 > MAX_PIXELS / 8 {
                return Err(windows::Win32::Foundation::E_OUTOFMEMORY.into());
            }
            let mut px = vec![0; part.2 * part.3 * 4];
            src.CopyPixels(std::ptr::null(), fw * 4, &mut px)?;
            // what the canvas is afterwards: this picture stays (0, 1), its place is empty (2), or as it was before (3)
            let after = number(&q, w!("/grctlext/Disposal"));
            let before = (after == 3).then(|| self.canvas.clone());
            draw(&mut self.canvas, self.size, part, &px);
            let mut bgra = self.canvas.clone();
            let raw = (composite_over(&mut bgra, bg) > 0).then(|| Img { w: self.size.0 as i32, h: self.size.1 as i32, bgra: self.canvas.clone() });
            if let Some(b) = before {
                self.canvas = b;
            } else if after == 2 {
                rows(self.size, part).for_each(|(at, len)| self.canvas[at..at + len].fill(0));
            }
            Ok((Img { w: self.size.0 as i32, h: self.size.1 as i32, bgra }, raw, delay(number(&q, w!("/grctlext/Delay")))))
        }
    }
}

/// Plays `path` for load `g` until another picture is loaded; returns at once when it does not move.
pub(crate) fn play(hwnd: isize, g: u32, path: &Path, bg: [u8; 3]) {
    let current = || GEN.load(Relaxed) == g;
    if !current() || !std::fs::metadata(path).is_ok_and(|m| m.len() <= MAX_FILE) {
        return;
    }
    let Some(mut gif) = std::fs::read(path).ok().and_then(Gif::open) else { return };
    let mut due = Instant::now();
    SENT.store(false, Relaxed);
    while current() {
        let Ok((img, raw, stay)) = gif.step(bg) else { return };
        // a window that is busy or minimized gets the frames later, not all at once
        while current() && (Instant::now() < due || SENT.load(Relaxed) || unsafe { IsIconic(hwnd as HWND) } != 0) {
            std::thread::sleep(due.saturating_duration_since(Instant::now()).clamp(Duration::from_millis(5), Duration::from_millis(50)));
        }
        SENT.store(true, Relaxed);
        due = Instant::now() + stay;
        let ptr = Box::into_raw(Box::new((g, img, raw)));
        if unsafe { PostMessageW(hwnd as HWND, WM_FRAME, 0, ptr as isize) } == 0 {
            drop(unsafe { Box::from_raw(ptr) });
            return; // the window is gone
        }
    }
}

/// The current decode replaces the previous picture and starts with no rotation.
pub(crate) fn reset() {
    MOVING.store(false, Relaxed);
    APP.with_borrow_mut(|a| (a.turns, a.anim_pbgra) = (0, None));
}

/// Sees every message before the viewer does; Some = it was a frame.
pub(crate) fn message(hwnd: HWND, msg: u32, lp: LPARAM) -> Option<LRESULT> {
    if msg != WM_FRAME {
        return None;
    }
    let (g, mut img, raw) = *unsafe { Box::from_raw(lp as *mut (u32, Img, Option<Img>)) };
    SENT.store(false, Relaxed);
    if g == GEN.load(Relaxed) {
        MOVING.store(true, Relaxed);
        APP.with_borrow_mut(|a| {
            for _ in 0..a.turns {
                img = turned(&img, true);
            }
            a.img_gen = a.img_gen.wrapping_add(1);
            a.img = Some(Arc::new(img));
            a.has_alpha = raw.is_some();
            a.anim_pbgra = raw.map(Arc::new);
        });
        unsafe { InvalidateRect(hwnd, null(), 0) };
        title(hwnd);
    }
    Some(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    // 4 x 2: all red, 50 ms; blue at (1, 1) and (2, 1), no time given, its place emptied afterwards; green at (0, 0),
    // 200 ms, taken back afterwards
    const FILE: &[u8] = &[
        71, 73, 70, 56, 57, 97, 4, 0, 2, 0, 240, 0, 0, 255, 0, 0, 0, 0, 0, 33, 255, 11, 78, 69, 84, 83, 67, 65, 80, 69, 50, 46, 48, 3, 1, 0, 0, 0,
        33, 249, 4, 4, 5, 0, 0, 0, 44, 0, 0, 0, 0, 4, 0, 2, 0, 0, 2, 3, 132, 111, 5, 0,
        33, 249, 4, 8, 0, 0, 0, 0, 44, 1, 0, 1, 0, 2, 0, 1, 0, 128, 0, 0, 255, 0, 0, 0, 2, 2, 4, 10, 0,
        33, 249, 4, 12, 20, 0, 0, 0, 44, 0, 0, 0, 0, 1, 0, 1, 0, 128, 0, 255, 0, 0, 0, 0, 2, 2, 68, 1, 0, 59,
    ];

    #[test]
    fn frames_build_on_what_the_ones_before_left() {
        crate::decode::com_init();
        let mut gif = Gif::open(FILE.to_vec()).unwrap();
        let mut next = || {
            let (i, _, stay) = gif.step([9, 9, 9]).unwrap();
            assert_eq!((i.w, i.h), (4, 2));
            let letter = |p: &[u8; 4]| match p { [0, 0, 255, 255] => 'r', [255, 0, 0, 255] => 'b', [0, 255, 0, 255] => 'g', [9, 9, 9, 255] => '.', _ => '?' };
            (i.bgra.as_chunks::<4>().0.iter().map(letter).collect::<String>(), stay.as_millis())
        };
        for _ in 0..2 {
            assert_eq!(next(), ("rrrrrrrr".into(), 50));
            assert_eq!(next(), ("rrrrrbbr".into(), 100));
            assert_eq!(next(), ("grrrr..r".into(), 200));
        }
    }

    #[test]
    fn a_frame_that_claims_to_be_huge_is_refused() {
        crate::decode::com_init();
        let mut file = FILE.to_vec();
        let at = file.windows(9).position(|w| w == [44, 1, 0, 1, 0, 2, 0, 1, 0]).unwrap(); // the second picture: left, top, width, height
        file[at + 5..at + 9].copy_from_slice(&[0x20, 0x4E, 0x20, 0x4E]); // 20000 x 20000
        let mut gif = Gif::open(file).unwrap();
        assert!(gif.step([9, 9, 9]).is_ok());
        assert_eq!(gif.step([9, 9, 9]).err().map(|e| e.code()), Some(windows::Win32::Foundation::E_OUTOFMEMORY));
    }

    #[test]
    fn a_picture_that_does_not_move_is_left_to_the_decoder() {
        crate::decode::com_init();
        let one = [&FILE[..62], &[59]].concat();
        assert!(Gif::open(one).is_none());
        assert!(Gif::open(b"\x89PNG".to_vec()).is_none());
        assert!(Gif::open(FILE[..30].to_vec()).is_none());
    }

    #[test]
    fn a_frame_over_the_edge_is_cut() {
        let mut canvas = vec![0; 2 * 2 * 4];
        draw(&mut canvas, (2, 2), (1, 1, 2, 2), &[7; 16]);
        assert_eq!(canvas, [[0; 12].as_slice(), &[7; 4]].concat());
        draw(&mut canvas, (2, 2), (5, 5, 1, 1), &[8; 4]);
        assert_eq!(canvas[12..], [7; 4]);
    }
}
