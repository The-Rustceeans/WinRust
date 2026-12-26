//! Shared DirectWrite + Direct2D text rendering onto GDI device contexts.
//!
//! Callers keep their existing `HFONT` selection (`SelectObject(dc, f)`); `draw_text`,
//! `draw_text_clipped`, and `measure_text` read the active `LOGFONTW` from `dc`, render via
//! `ID2D1DCRenderTarget` + `IDWriteFactory`, and fall back cleanly to GDI `DrawTextW` if
//! Direct2D/DirectWrite is unavailable or fails.

mod engine;
mod glyphs;
mod render;

pub use engine::{PremultipliedGuard, invalidate_formats, premultiplied_scope};
pub use glyphs::missing_glyphs;
pub use render::{Run, begin_text_frame, draw_runs, finish_text_frame, flush_text_frame, draw_text, draw_text_batch, draw_text_clipped, measure_text};

// Win32 DT_* bit values used for flag parsing (kept as constants so pure tests stay platform-neutral).
const FLAG_CENTER: u32 = 0x0001;
const FLAG_RIGHT: u32 = 0x0002;
const FLAG_VCENTER: u32 = 0x0004;
const FLAG_BOTTOM: u32 = 0x0008;
const FLAG_WORDBREAK: u32 = 0x0010;
const FLAG_SINGLELINE: u32 = 0x0020;
const FLAG_NOCLIP: u32 = 0x0100;
const FLAG_END_ELLIPSIS: u32 = 0x8000;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct ParsedFlags {
    pub(crate) h_align: u8,
    pub(crate) v_align: u8,
    pub(crate) word_break: bool,
    pub(crate) ellipsis: bool,
    pub(crate) no_clip: bool,
}

pub(crate) fn parse_flags(flags: u32) -> ParsedFlags {
    let h_align = match flags & (FLAG_CENTER | FLAG_RIGHT) {
        FLAG_CENTER => 1,
        FLAG_RIGHT => 2,
        _ => 0,
    };
    let single = flags & FLAG_SINGLELINE != 0;
    // Matches GDI DrawTextW: DT_VCENTER and DT_BOTTOM apply only with DT_SINGLELINE.
    let v_align = if single {
        match flags & (FLAG_VCENTER | FLAG_BOTTOM) {
            FLAG_VCENTER => 1,
            FLAG_BOTTOM => 2,
            _ => 0,
        }
    } else {
        0
    };
    let word_break = !single && (flags & FLAG_WORDBREAK != 0);
    ParsedFlags {
        h_align,
        v_align,
        word_break,
        ellipsis: flags & FLAG_END_ELLIPSIS != 0,
        no_clip: flags & FLAG_NOCLIP != 0,
    }
}

/// Maps `Segoe UI Variable` to its Display optical sub-family at large sizes (`>= 24` px).
pub fn optical_face(face: &str, px: i32) -> &str {
    if px >= 24 && (face == "Segoe UI Variable Text" || face == "Segoe UI Variable") {
        "Segoe UI Variable Display"
    } else {
        face
    }
}

/// Converts a Win32 `COLORREF` (`0x00BBGGRR`) to normalized `(r, g, b)` channels.
pub(crate) fn colorref_to_rgb(color: u32) -> (f32, f32, f32) {
    (
        (color & 0xFF) as f32 / 255.0,
        ((color >> 8) & 0xFF) as f32 / 255.0,
        ((color >> 16) & 0xFF) as f32 / 255.0,
    )
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(super) struct FontSpec {
    pub(super) face: String,
    pub(super) px: i32,
    pub(super) weight: i32,
    pub(super) italic: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(super) struct FormatKey {
    pub(super) spec: FontSpec,
    pub(super) h_align: u8,
    pub(super) v_align: u8,
    pub(super) word_break: bool,
    pub(super) ellipsis: bool,
}

impl FormatKey {
    pub(super) fn new(spec: FontSpec, flags: ParsedFlags) -> Self {
        let face = optical_face(&spec.face, spec.px).to_string();
        Self {
            spec: FontSpec { face, ..spec },
            h_align: flags.h_align,
            v_align: flags.v_align,
            word_break: flags.word_break,
            ellipsis: flags.ellipsis,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn optical_face_switches_to_display_at_large_sizes() {
        assert_eq!(optical_face("Segoe UI Variable Text", 13), "Segoe UI Variable Text");
        assert_eq!(optical_face("Segoe UI Variable Text", 23), "Segoe UI Variable Text");
        assert_eq!(optical_face("Segoe UI Variable Text", 24), "Segoe UI Variable Display");
        assert_eq!(optical_face("Segoe UI Variable", 34), "Segoe UI Variable Display");
        assert_eq!(optical_face("Segoe UI", 34), "Segoe UI");
        assert_eq!(optical_face("Consolas", 28), "Consolas");
    }

    #[test]
    fn parse_flags_decodes_alignment_wrap_and_ellipsis() {
        let f = parse_flags(FLAG_CENTER | FLAG_VCENTER | FLAG_SINGLELINE | FLAG_END_ELLIPSIS);
        assert_eq!(f.h_align, 1);
        assert_eq!(f.v_align, 1);
        assert!(!f.word_break);
        assert!(f.ellipsis);
        assert!(!f.no_clip);

        let w = parse_flags(FLAG_RIGHT | FLAG_VCENTER | FLAG_WORDBREAK | FLAG_NOCLIP);
        assert_eq!(w.h_align, 2);
        assert_eq!(w.v_align, 0); // DT_VCENTER ignored without DT_SINGLELINE
        assert!(w.word_break);
        assert!(!w.ellipsis);
        assert!(w.no_clip);
    }

    #[test]
    fn singleline_overrides_wordbreak() {
        let f = parse_flags(FLAG_SINGLELINE | FLAG_WORDBREAK);
        assert!(!f.word_break);
    }

    #[test]
    fn colorref_splits_bgr_channels() {
        let (r, g, b) = colorref_to_rgb(0x00FF_8000);
        assert!(r.abs() < 1e-6);
        assert!((g - 128.0 / 255.0).abs() < 1e-6);
        assert!((b - 1.0).abs() < 1e-6);
    }
}
