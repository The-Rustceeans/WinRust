//! Printing via the Windows print spooler (`PrintDlgW` + `StartDocW` + GDI `StretchDIBits`).
//! Honors the current viewer rotation and composites transparent pixels onto white (#FFFFFF) paper.
use crate::{APP, decode, wide};
use std::{path::PathBuf, ptr::null_mut, sync::Arc};
use windows_sys::Win32::{
    Foundation::{GlobalFree, HWND},
    Graphics::Gdi::*,
    Storage::Xps::{AbortDoc, DOCINFOW, EndDoc, EndPage, StartDocW, StartPage},
    UI::{Controls::Dialogs::*, WindowsAndMessaging::*},
};
use winrust_common::t;

const WHITE: [u8; 3] = [255, 255, 255];

/// Centered destination rectangle on the printer page, in printer device pixels.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct PrintRect {
    pub(crate) x: i32,
    pub(crate) y: i32,
    pub(crate) w: i32,
    pub(crate) h: i32,
}

/// Target ~0.25 in page margins beyond the printer's hardware unprintable offset, capped for tiny pages.
pub(crate) fn print_margins(page_w: i32, page_h: i32, dpi_x: i32, dpi_y: i32, off_x: i32, off_y: i32) -> (i32, i32) {
    let m = |page: i32, dpi: i32, off: i32| {
        let want = dpi.max(1) / 4;
        want.saturating_sub(off.max(0)).min(page.max(0) / 10)
    };
    (m(page_w, dpi_x, off_x), m(page_h, dpi_y, off_y))
}

/// Fits an `img_w` x `img_h` picture into `page_w` x `page_h` with margins `(margin_x, margin_y)` and
/// printer DPI `(dpi_x, dpi_y)`, preserving physical aspect ratio even for non-square printer DPIs.
pub(crate) fn fit_print_rect(
    img_w: i32,
    img_h: i32,
    page_w: i32,
    page_h: i32,
    margin_x: i32,
    margin_y: i32,
    dpi_x: i32,
    dpi_y: i32,
) -> Option<PrintRect> {
    if img_w <= 0 || img_h <= 0 || page_w <= 0 || page_h <= 0 || dpi_x <= 0 || dpi_y <= 0 {
        return None;
    }
    let (mx, my) = (margin_x.max(0), margin_y.max(0));
    let avail_w = page_w.saturating_sub(mx.saturating_mul(2));
    let avail_h = page_h.saturating_sub(my.saturating_mul(2));
    if avail_w <= 0 || avail_h <= 0 {
        return None;
    }
    let (dx, dy) = (dpi_x as f64, dpi_y as f64);
    let scale = ((avail_w as f64 / dx) / img_w as f64).min((avail_h as f64 / dy) / img_h as f64);
    let w = (img_w as f64 * scale * dx).round().clamp(1.0, avail_w as f64) as i32;
    let h = (img_h as f64 * scale * dy).round().clamp(1.0, avail_h as f64) as i32;
    let x = mx + (avail_w - w) / 2;
    let y = my + (avail_h - h) / 2;
    Some(PrintRect { x, y, w, h })
}

/// Applies `turns` (clockwise 90° steps) to top-down premultiplied BGRA pixels and composites alpha onto white paper.
pub(crate) fn prepare_print_bgra(img: &decode::Img, turns: u8) -> decode::Img {
    let mut out = match turns % 4 {
        0 => decode::Img { w: img.w, h: img.h, bgra: img.bgra.clone() },
        1 => decode::turned(img, true),
        2 => {
            let mut bgra = img.bgra.clone();
            bgra.as_chunks_mut::<4>().0.reverse();
            decode::Img { w: img.w, h: img.h, bgra }
        }
        _ => decode::turned(img, false),
    };
    decode::composite_over(&mut out.bgra, WHITE);
    out
}

/// Draws top-down 32bpp BGRA pixels onto `dc` at `rect` with `HALFTONE` scaling.
pub(crate) unsafe fn draw_to_dc(dc: HDC, img: &decode::Img, rect: PrintRect) -> bool {
    let needed = (img.w.max(0) as usize).saturating_mul(img.h.max(0) as usize).saturating_mul(4);
    if img.w <= 0 || img.h <= 0 || rect.w <= 0 || rect.h <= 0 || img.bgra.len() < needed {
        return false;
    }
    unsafe {
        let mut bi: BITMAPINFO = std::mem::zeroed();
        bi.bmiHeader = BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: img.w,
            biHeight: -img.h,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB,
            ..std::mem::zeroed()
        };
        SetStretchBltMode(dc, HALFTONE);
        SetBrushOrgEx(dc, 0, 0, null_mut());
        StretchDIBits(
            dc,
            rect.x,
            rect.y,
            rect.w,
            rect.h,
            0,
            0,
            img.w,
            img.h,
            img.bgra.as_ptr().cast(),
            &bi,
            DIB_RGB_COLORS,
            SRCCOPY,
        ) > 0
    }
}

struct Snapshot {
    path: Option<PathBuf>,
    img: Arc<decode::Img>,
    anim_pbgra: Option<Arc<decode::Img>>,
    has_alpha: bool,
    turns: u8,
}

fn snapshot() -> Option<Snapshot> {
    APP.with_borrow(|a| {
        if a.note == "..." {
            return None;
        }
        let img = a.img.clone()?;
        Some(Snapshot {
            path: a.files.get(a.idx).cloned(),
            img,
            anim_pbgra: a.anim_pbgra.clone(),
            has_alpha: a.has_alpha,
            turns: a.turns,
        })
    })
}

fn resolve_print_image(snap: &Snapshot) -> Option<decode::Img> {
    if let Some(raw) = &snap.anim_pbgra {
        return Some(prepare_print_bgra(raw, snap.turns));
    }
    if snap.has_alpha {
        if let Some(path) = &snap.path {
            if let Ok(raw) = decode::decode_pbgra(&path.to_string_lossy()) {
                return Some(prepare_print_bgra(&raw, snap.turns));
            }
        }
    }
    None
}

unsafe fn free_dialog(pd: &mut PRINTDLGW) {
    unsafe {
        if !pd.hDevMode.is_null() {
            GlobalFree(pd.hDevMode);
            pd.hDevMode = null_mut();
        }
        if !pd.hDevNames.is_null() {
            GlobalFree(pd.hDevNames);
            pd.hDevNames = null_mut();
        }
    }
}

fn show_error(hwnd: HWND) {
    let title = t!("Просмотр фото", "Photo viewer", ar: "عارض الصور", ja: "フォト ビューアー", pt: "Visualizador de fotos", zh: "图片查看器", cs: "Prohlížeč fotografií", es: "Visor de fotos", de: "Fotoanzeige", fr: "Visionneuse de photos", tr: "Fotoğraf görüntüleyici", tw: "相片檢視器", ko: "사진 뷰어", uk: "Перегляд фото");
    let msg = t!("Не удалось распечатать изображение.", "Could not print the picture.", ar: "تعذّرت طباعة الصورة.", ja: "画像を印刷できませんでした。", pt: "Não foi possível imprimir a imagem.", zh: "无法打印图片。", cs: "Obrázek se nepodařilo vytisknout.", es: "No se pudo imprimir la imagen.", de: "Das Bild konnte nicht gedruckt werden.", fr: "Impossible d’imprimer l’image.", tr: "Resim yazdırılamadı.", tw: "無法列印圖片。", ko: "이미지를 인쇄할 수 없습니다.", uk: "Не вдалося надрукувати зображення.");
    unsafe { MessageBoxW(hwnd, wide(msg).as_ptr(), wide(title).as_ptr(), MB_OK | MB_ICONERROR) };
}

unsafe fn spool_job(dc: HDC, doc_name: &str, img: &decode::Img, copies: u16) -> bool {
    unsafe {
        let page_w = GetDeviceCaps(dc, HORZRES as i32);
        let page_h = GetDeviceCaps(dc, VERTRES as i32);
        let dpi_x = GetDeviceCaps(dc, LOGPIXELSX as i32).max(1);
        let dpi_y = GetDeviceCaps(dc, LOGPIXELSY as i32).max(1);
        let off_x = GetDeviceCaps(dc, PHYSICALOFFSETX as i32).max(0);
        let off_y = GetDeviceCaps(dc, PHYSICALOFFSETY as i32).max(0);
        let (mx, my) = print_margins(page_w, page_h, dpi_x, dpi_y, off_x, off_y);
        let Some(rect) = fit_print_rect(img.w, img.h, page_w, page_h, mx, my, dpi_x, dpi_y) else {
            return false;
        };
        let doc_wide = wide(doc_name);
        let mut di: DOCINFOW = std::mem::zeroed();
        di.cbSize = size_of::<DOCINFOW>() as i32;
        di.lpszDocName = doc_wide.as_ptr();
        if StartDocW(dc, &di) <= 0 {
            return false;
        }
        let mut ok = true;
        for _ in 0..copies.max(1) {
            if StartPage(dc) <= 0 || !draw_to_dc(dc, img, rect) || EndPage(dc) <= 0 {
                ok = false;
                break;
            }
        }
        if ok { EndDoc(dc) > 0 } else { AbortDoc(dc); false }
    }
}

/// Opens the native Windows Print dialog and spools the currently shown picture.
pub(crate) fn print(hwnd: HWND) {
    let Some(snap) = snapshot() else { return };
    let mut pd: PRINTDLGW = unsafe { std::mem::zeroed() };
    pd.lStructSize = size_of::<PRINTDLGW>() as u32;
    pd.hwndOwner = hwnd;
    pd.Flags = PD_RETURNDC | PD_NOSELECTION | PD_NOPAGENUMS | PD_USEDEVMODECOPIESANDCOLLATE;
    pd.nCopies = 1;
    if unsafe { PrintDlgW(&mut pd) } == 0 {
        let err = unsafe { CommDlgExtendedError() };
        unsafe {
            if !pd.hDC.is_null() {
                DeleteDC(pd.hDC);
            }
            free_dialog(&mut pd);
        }
        if err != 0 {
            show_error(hwnd);
        }
        return;
    }
    let dc = pd.hDC;
    let copies = pd.nCopies;
    unsafe { free_dialog(&mut pd) };
    if dc.is_null() {
        show_error(hwnd);
        return;
    }
    let fallback_name = t!("Просмотр фото", "Photo viewer", ar: "عارض الصور", ja: "フォト ビューアー", pt: "Visualizador de fotos", zh: "图片查看器", cs: "Prohlížeč fotografií", es: "Visor de fotos", de: "Fotoanzeige", fr: "Visionneuse de photos", tr: "Fotoğraf görüntüleyici", tw: "相片檢視器", ko: "사진 뷰어", uk: "Перегляд фото");
    let doc_name = snap
        .path
        .as_deref()
        .and_then(|p| p.file_name())
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| fallback_name.to_string());
    let prepared = resolve_print_image(&snap);
    let img = prepared.as_ref().unwrap_or(snap.img.as_ref());
    let ok = unsafe { spool_job(dc, &doc_name, img, copies) };
    unsafe { DeleteDC(dc) };
    if !ok {
        show_error(hwnd);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fit_print_rect_centers_and_preserves_aspect_ratio() {
        // Landscape 4000x2000 photo on portrait 2400x3300 page (300x300 DPI) with 150px margins -> avail 2100x3000
        let r = fit_print_rect(4000, 2000, 2400, 3300, 150, 150, 300, 300).unwrap();
        assert_eq!(r, PrintRect { x: 150, y: 1125, w: 2100, h: 1050 });
        assert!(r.x >= 150 && r.x + r.w <= 2250 && r.y >= 150 && r.y + r.h <= 3150);

        // Portrait 1500x3000 photo on landscape 3300x2400 page (300x300 DPI) with 150px margins -> avail 3000x2100
        let r = fit_print_rect(1500, 3000, 3300, 2400, 150, 150, 300, 300).unwrap();
        assert_eq!(r, PrintRect { x: 1125, y: 150, w: 1050, h: 2100 });

        // Square 1000x1000 photo on portrait 2400x3300 page with 200px margins -> avail 2000x2900
        let r = fit_print_rect(1000, 1000, 2400, 3300, 200, 200, 300, 300).unwrap();
        assert_eq!(r, PrintRect { x: 200, y: 650, w: 2000, h: 2000 });
    }

    #[test]
    fn fit_print_rect_handles_non_square_printer_dpi() {
        // Square 1000x1000 photo on 600x300 DPI printer: 8in x 10.5in printable area (4800 x 3150 device px)
        // Physical printed size must be 8in x 8in -> 4800 x 2400 device px, vertically centered.
        let r = fit_print_rect(1000, 1000, 4800, 3150, 0, 0, 600, 300).unwrap();
        assert_eq!(r, PrintRect { x: 0, y: 375, w: 4800, h: 2400 });
        let phys_ratio = (r.w as f64 / 600.0) / (r.h as f64 / 300.0);
        assert!((phys_ratio - 1.0).abs() < 1e-9);
    }

    #[test]
    fn fit_print_rect_rejects_zero_and_tiny_pages() {
        assert_eq!(fit_print_rect(0, 100, 2400, 3300, 100, 100, 300, 300), None);
        assert_eq!(fit_print_rect(100, 0, 2400, 3300, 100, 100, 300, 300), None);
        assert_eq!(fit_print_rect(100, 100, 0, 3300, 0, 0, 300, 300), None);
        assert_eq!(fit_print_rect(100, 100, 2400, 0, 0, 0, 300, 300), None);
        assert_eq!(fit_print_rect(100, 100, 2400, 3300, 1200, 0, 300, 300), None);
        assert_eq!(fit_print_rect(100, 100, 2400, 3300, 0, 1650, 300, 300), None);
        assert_eq!(fit_print_rect(100, 100, 2400, 3300, 0, 0, 0, 300), None);
        // Tiny 10x10 page with print_margins still leaves room
        let (mx, my) = print_margins(10, 10, 600, 600, 0, 0);
        assert_eq!((mx, my), (1, 1));
        assert_eq!(fit_print_rect(100, 50, 10, 10, mx, my, 600, 600), Some(PrintRect { x: 1, y: 3, w: 8, h: 4 }));
    }

    #[test]
    fn prepare_print_bgra_rotates_all_angles_and_composites_onto_white() {
        // 2x3 image (premultiplied BGRA):
        // Row 0: [transparent, semi-transparent red (a=128)]
        // Row 1: [opaque green, opaque blue]
        // Row 2: [opaque yellow, opaque black]
        let trans = [0u8, 0, 0, 0];
        let half_red = [0u8, 0, 128, 128];
        let green = [0u8, 255, 0, 255];
        let blue = [255u8, 0, 0, 255];
        let yellow = [0u8, 255, 255, 255];
        let black = [0u8, 0, 0, 255];
        let src = decode::Img { w: 2, h: 3, bgra: [trans, half_red, green, blue, yellow, black].concat() };

        let white = [255u8, 255, 255, 255];
        let pink = [127u8, 127, 255, 255]; // (0 + 255*127/255, 0 + 127, 128 + 127, 255)

        let px = |i: &decode::Img, x: i32, y: i32| -> [u8; 4] {
            let o = ((y * i.w + x) * 4) as usize;
            i.bgra[o..o + 4].try_into().unwrap()
        };

        // 0°
        let r0 = prepare_print_bgra(&src, 0);
        assert_eq!((r0.w, r0.h), (2, 3));
        assert_eq!(px(&r0, 0, 0), white, "transparent pixel must composite to white paper");
        assert_eq!(px(&r0, 1, 0), pink, "semi-transparent red must blend accurately over white");
        assert_eq!(px(&r0, 0, 2), yellow);
        assert_eq!(px(&r0, 1, 2), black);

        // 90° CW: 3x2, row 0 = [yellow, green, white], row 1 = [black, blue, pink]
        let r90 = prepare_print_bgra(&src, 1);
        assert_eq!((r90.w, r90.h), (3, 2));
        assert_eq!((px(&r90, 0, 0), px(&r90, 2, 0), px(&r90, 0, 1), px(&r90, 2, 1)), (yellow, white, black, pink));

        // 180°: 2x3, row 0 = [black, yellow], row 2 = [pink, white]
        let r180 = prepare_print_bgra(&src, 2);
        assert_eq!((r180.w, r180.h), (2, 3));
        assert_eq!((px(&r180, 0, 0), px(&r180, 1, 0), px(&r180, 0, 2), px(&r180, 1, 2)), (black, yellow, pink, white));

        // 270° CW (90° CCW): 3x2, row 0 = [pink, blue, black], row 1 = [white, green, yellow]
        let r270 = prepare_print_bgra(&src, 3);
        assert_eq!((r270.w, r270.h), (3, 2));
        assert_eq!((px(&r270, 0, 0), px(&r270, 2, 0), px(&r270, 0, 1), px(&r270, 2, 1)), (pink, black, white, yellow));
    }

    #[test]
    fn memory_dc_stretch_dibits_draws_centered_picture_on_white_paper() {
        let (pw, ph) = (64, 64);
        unsafe {
            let dc = CreateCompatibleDC(null_mut());
            assert!(!dc.is_null());
            let mut bi: BITMAPINFO = std::mem::zeroed();
            bi.bmiHeader = BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: pw,
                biHeight: -ph,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB,
                ..std::mem::zeroed()
            };
            let mut bits: *mut core::ffi::c_void = null_mut();
            let bmp = CreateDIBSection(dc, &bi, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
            assert!(!bmp.is_null() && !bits.is_null());
            let old = SelectObject(dc, bmp);
            let page = std::slice::from_raw_parts_mut(bits.cast::<u8>(), (pw * ph * 4) as usize);
            page.fill(0xFF); // white paper

            // 2x1 premultiplied source: left opaque red, right fully transparent -> prints red on left, white on right
            let raw = decode::Img { w: 2, h: 1, bgra: vec![0, 0, 255, 255, 0, 0, 0, 0] };
            let prepared = prepare_print_bgra(&raw, 0);
            let rect = fit_print_rect(prepared.w, prepared.h, pw, ph, 8, 8, 96, 96).unwrap();
            assert_eq!(rect, PrintRect { x: 8, y: 20, w: 48, h: 24 });
            assert!(draw_to_dc(dc, &prepared, rect));
            GdiFlush();

            let at = |x: i32, y: i32| -> [u8; 3] {
                let o = ((y * pw + x) * 4) as usize;
                [page[o], page[o + 1], page[o + 2]]
            };
            assert_eq!(at(2, 2), [255, 255, 255], "margin stays white");
            assert_eq!(at(16, 32), [0, 0, 255], "left half prints red");
            assert_eq!(at(48, 32), [255, 255, 255], "transparent right half prints white, not black");

            SelectObject(dc, old);
            DeleteObject(bmp);
            DeleteDC(dc);
        }
    }

    #[test]
    fn sta_thread_decodes_scales_and_prepares_print_image() {
        fn crc(d: &[u8]) -> u32 {
            let mut c = !0u32;
            for &b in d {
                c ^= b as u32;
                for _ in 0..8 {
                    c = if c & 1 != 0 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 };
                }
            }
            !c
        }
        fn chunk(out: &mut Vec<u8>, ty: &[u8], data: &[u8]) {
            out.extend((data.len() as u32).to_be_bytes());
            let mut body = ty.to_vec();
            body.extend(data);
            out.extend(&body);
            out.extend(crc(&body).to_be_bytes());
        }
        // 2x1 8-bit RGBA PNG: left pixel opaque red, right pixel fully transparent.
        let raw_scanline = [0u8, 255, 0, 0, 255, 0, 0, 0, 0];
        let (mut a, mut b) = (1u32, 0u32);
        for &x in &raw_scanline {
            a = (a + x as u32) % 65521;
            b = (b + a) % 65521;
        }
        let mut z = vec![0x78, 0x01, 0x01, raw_scanline.len() as u8, 0, !(raw_scanline.len() as u8), 0xFF];
        z.extend(raw_scanline);
        z.extend(((b << 16) | a).to_be_bytes());
        let mut png = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
        chunk(&mut png, b"IHDR", &[0, 0, 0, 2, 0, 0, 0, 1, 8, 6, 0, 0, 0]);
        chunk(&mut png, b"IDAT", &z);
        chunk(&mut png, b"IEND", &[]);

        let path = std::env::temp_dir().join(format!("photoview-sta-print-test-{}.png", std::process::id()));
        std::fs::write(&path, &png).unwrap();

        let result = std::thread::spawn(move || {
            decode::com_init_sta();
            let sta_check = unsafe {
                windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED)
            };
            let decoded = decode::decode_pbgra(path.to_str().unwrap());
            let _ = std::fs::remove_file(&path);
            assert_eq!(sta_check, windows::Win32::Foundation::RPC_E_CHANGED_MODE, "thread must be initialized in STA");

            let raw = decoded.expect("WIC decode_pbgra must succeed on STA thread");
            assert_eq!((raw.w, raw.h), (2, 1));
            assert_eq!(raw.bgra[..4], [0, 0, 255, 255]);
            assert_eq!(raw.bgra[4..8], [0, 0, 0, 0]);

            let prepared = prepare_print_bgra(&raw, 1);
            assert_eq!((prepared.w, prepared.h), (1, 2));
            assert_eq!(prepared.bgra[..4], [0, 0, 255, 255], "opaque red stays red after 90° CW rotation");
            assert_eq!(prepared.bgra[4..8], [255, 255, 255, 255], "transparent pixel composites onto white paper");

            let scaled = decode::scaled(&prepared, 2, 4).expect("WIC scaled must succeed on STA thread");
            assert_eq!(scaled.len(), 2 * 4 * 4);
            assert_eq!(&scaled[..4], &[0, 0, 255, 255], "top scaled pixel stays red");
            assert_eq!(&scaled[scaled.len() - 4..], &[255, 255, 255, 255], "bottom scaled pixel stays white");

            unsafe { windows::Win32::System::Com::CoUninitialize() };
        })
        .join();
        assert!(result.is_ok(), "STA decode/scale/print thread panicked");
    }
}
