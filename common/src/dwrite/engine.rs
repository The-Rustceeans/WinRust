use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::ptr::null_mut;
use std::sync::OnceLock;

use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_ALPHA_MODE, D2D1_ALPHA_MODE_IGNORE, D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_COLOR_F,
    D2D1_PIXEL_FORMAT,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1_FACTORY_TYPE_SINGLE_THREADED, D2D1_RENDER_TARGET_PROPERTIES,
    D2D1_RENDER_TARGET_TYPE_SOFTWARE, D2D1_TEXT_ANTIALIAS_MODE_CLEARTYPE,
    D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE, D2D1CreateFactory, ID2D1DCRenderTarget, ID2D1Factory,
    ID2D1SolidColorBrush,
};
use windows::Win32::Graphics::DirectWrite::{
    DWRITE_FACTORY_TYPE_SHARED, DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_ITALIC,
    DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_WEIGHT, DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
    DWRITE_PARAGRAPH_ALIGNMENT_FAR, DWRITE_PARAGRAPH_ALIGNMENT_NEAR, DWRITE_TEXT_ALIGNMENT_CENTER,
    DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_TEXT_ALIGNMENT_TRAILING, DWRITE_TRIMMING,
    DWRITE_TRIMMING_GRANULARITY_CHARACTER, DWRITE_WORD_WRAPPING_NO_WRAP, DWRITE_WORD_WRAPPING_WRAP,
    DWriteCreateFactory, IDWriteFactory, IDWriteTextFormat,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::core::{PCWSTR, w};
use windows_sys::Win32::System::LibraryLoader::{LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW};

use super::FormatKey;

const MAX_CACHED_FORMATS: usize = 128;

pub(super) fn dwrite_dlls_present() -> bool {
    static OK: OnceLock<bool> = OnceLock::new();
    *OK.get_or_init(|| {
        let has = |dll: &str| {
            let w: Vec<u16> = dll.encode_utf16().chain([0]).collect();
            !unsafe { LoadLibraryExW(w.as_ptr(), null_mut(), LOAD_LIBRARY_SEARCH_SYSTEM32) }.is_null()
        };
        has("d2d1.dll") && has("dwrite.dll")
    })
}

pub(super) struct Engine {
    pub(super) rt_opaque: ID2D1DCRenderTarget,
    pub(super) brush_opaque: ID2D1SolidColorBrush,
    pub(super) rt_alpha: Option<ID2D1DCRenderTarget>,
    pub(super) brush_alpha: Option<ID2D1SolidColorBrush>,
    pub(super) dw: IDWriteFactory,
    formats: HashMap<FormatKey, IDWriteTextFormat>,
}

impl Engine {
    unsafe fn create_rt(
        factory: &ID2D1Factory,
        alpha_mode: D2D1_ALPHA_MODE,
        grayscale: bool,
    ) -> Option<(ID2D1DCRenderTarget, ID2D1SolidColorBrush)> {
        let props = D2D1_RENDER_TARGET_PROPERTIES {
            // the pixels end in a GDI bitmap: on the GPU each label went there and back, and the 3D driver took 50 MB
            r#type: D2D1_RENDER_TARGET_TYPE_SOFTWARE,
            pixelFormat: D2D1_PIXEL_FORMAT {
                format: DXGI_FORMAT_B8G8R8A8_UNORM,
                alphaMode: alpha_mode,
            },
            dpiX: 96.0,
            dpiY: 96.0,
            ..Default::default()
        };
        let rt = unsafe { factory.CreateDCRenderTarget(&props) }.ok()?;
        unsafe {
            rt.SetTextAntialiasMode(if grayscale {
                D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE
            } else {
                D2D1_TEXT_ANTIALIAS_MODE_CLEARTYPE
            });
        }
        let brush = unsafe {
            rt.CreateSolidColorBrush(&D2D1_COLOR_F { r: 1.0, g: 1.0, b: 1.0, a: 1.0 }, None)
        }
        .ok()?;
        Some((rt, brush))
    }

    unsafe fn new() -> Option<Self> {
        if !dwrite_dlls_present() {
            return None;
        }
        let factory: ID2D1Factory =
            unsafe { D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None) }.ok()?;
        let (rt_opaque, brush_opaque) =
            unsafe { Self::create_rt(&factory, D2D1_ALPHA_MODE_IGNORE, false) }?;
        let (rt_alpha, brush_alpha) =
            unsafe { Self::create_rt(&factory, D2D1_ALPHA_MODE_PREMULTIPLIED, true) }.unzip();
        let dw: IDWriteFactory = unsafe { DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED) }.ok()?;
        Some(Self {
            rt_opaque,
            brush_opaque,
            rt_alpha,
            brush_alpha,
            dw,
            formats: HashMap::new(),
        })
    }

    pub(super) unsafe fn format(&mut self, key: FormatKey) -> Option<&IDWriteTextFormat> {
        if self.formats.contains_key(&key) {
            return self.formats.get(&key);
        }
        if self.formats.len() >= MAX_CACHED_FORMATS {
            self.formats.clear();
        }
        let face_w: Vec<u16> = key.spec.face.encode_utf16().chain([0]).collect();
        let style = if key.spec.italic { DWRITE_FONT_STYLE_ITALIC } else { DWRITE_FONT_STYLE_NORMAL };
        let fmt = unsafe {
            self.dw.CreateTextFormat(
                PCWSTR(face_w.as_ptr()),
                None,
                DWRITE_FONT_WEIGHT(key.spec.weight),
                style,
                DWRITE_FONT_STRETCH_NORMAL,
                key.spec.px as f32,
                w!(""),
            )
        }
        .ok()?;
        let _ = unsafe {
            fmt.SetTextAlignment(match key.h_align {
                1 => DWRITE_TEXT_ALIGNMENT_CENTER,
                2 => DWRITE_TEXT_ALIGNMENT_TRAILING,
                _ => DWRITE_TEXT_ALIGNMENT_LEADING,
            })
        };
        let _ = unsafe {
            fmt.SetParagraphAlignment(match key.v_align {
                1 => DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
                2 => DWRITE_PARAGRAPH_ALIGNMENT_FAR,
                _ => DWRITE_PARAGRAPH_ALIGNMENT_NEAR,
            })
        };
        let _ = unsafe {
            fmt.SetWordWrapping(if key.word_break {
                DWRITE_WORD_WRAPPING_WRAP
            } else {
                DWRITE_WORD_WRAPPING_NO_WRAP
            })
        };
        if key.ellipsis {
            if let Ok(sign) = unsafe { self.dw.CreateEllipsisTrimmingSign(&fmt) } {
                let trim = DWRITE_TRIMMING {
                    granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER,
                    delimiter: 0,
                    delimiterCount: 0,
                };
                let _ = unsafe { fmt.SetTrimming(&trim, &sign) };
            }
        }
        Some(self.formats.entry(key).or_insert(fmt))
    }
}

/// A thread that drew text keeps its Direct2D objects when it ends. Thread-local values are dropped under the loader lock, and
/// some display drivers (AMD's) stop their own threads while the last Direct3D device goes: each waits for the other for ever.
struct Kept(Option<Engine>);

impl Drop for Kept {
    fn drop(&mut self) {
        std::mem::forget(self.0.take());
    }
}

thread_local! {
    static ENGINE: RefCell<Kept> = const { RefCell::new(Kept(None)) };
    static PREMULTIPLIED: Cell<bool> = const { Cell::new(false) };
}

pub(super) fn with_engine<R>(f: impl FnOnce(&mut Option<Engine>) -> R) -> R {
    ENGINE.with_borrow_mut(|kept| {
        let slot = &mut kept.0;
        if slot.is_none() {
            *slot = unsafe { Engine::new() };
        }
        f(slot)
    })
}

/// RAII guard that switches `draw_text` to premultiplied grayscale alpha for translucent surfaces.
pub struct PremultipliedGuard(bool);

impl Drop for PremultipliedGuard {
    fn drop(&mut self) {
        PREMULTIPLIED.set(self.0);
    }
}

/// Enables or disables premultiplied-alpha grayscale DirectWrite rendering on the current thread
/// until the returned guard is dropped.
pub fn premultiplied_scope(enabled: bool) -> PremultipliedGuard {
    PremultipliedGuard(PREMULTIPLIED.replace(enabled))
}

pub(super) fn is_premultiplied() -> bool {
    PREMULTIPLIED.get()
}

/// Drops cached DirectWrite text formats on the current thread (call after a theme or UI font change).
pub fn invalidate_formats() {
    ENGINE.with_borrow_mut(|kept| {
        if let Some(eng) = kept.0.as_mut() {
            eng.formats.clear();
        }
    });
}
