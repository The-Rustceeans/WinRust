//! Clipboard history DIB validation, retention trimming, and list mutations.

use super::*;

pub(super) fn dib_dims(dib: &[u8]) -> Option<(i32, i32)> {
    if dib.len() < 40 {
        return None;
    }
    let header_size = u32::from_le_bytes(dib[0..4].try_into().ok()?);
    if header_size < 40 {
        return None;
    }
    let w = i32::from_le_bytes(dib[4..8].try_into().ok()?);
    let h = i32::from_le_bytes(dib[8..12].try_into().ok()?).saturating_abs();
    (w > 0 && h > 0).then_some((w, h))
}

pub(super) fn dib_pixel_offset(dib: &[u8]) -> Option<usize> {
    if dib.len() < 40 {
        return None;
    }
    let header_size = u32::from_le_bytes(dib[0..4].try_into().ok()?) as usize;
    let bpp = u16::from_le_bytes(dib[14..16].try_into().ok()?);
    let compression = u32::from_le_bytes(dib[16..20].try_into().ok()?);
    let clr_used = u32::from_le_bytes(dib[32..36].try_into().ok()?) as usize;
    let mut off = header_size;
    // BI_BITFIELDS (3) on a 40-byte BITMAPINFOHEADER stores 3 DWORD color masks right after the header.
    if header_size == 40 && compression == 3 {
        off += 12;
    }
    let palette = if clr_used != 0 {
        clr_used * 4
    } else if bpp <= 8 {
        (1usize << bpp) * 4
    } else {
        0
    };
    off = off.checked_add(palette)?;
    (off < dib.len()).then_some(off)
}

/// Are all the pixels the header promises really there? Any program can put a header on the clipboard that claims more,
/// and drawing it would read past the buffer. Only uncompressed and bitfield DIBs are taken.
pub(super) fn dib_complete(dib: &[u8]) -> bool {
    let (Some((w, h)), Some(off)) = (dib_dims(dib), dib_pixel_offset(dib)) else { return false };
    let bpp = u16::from_le_bytes([dib[14], dib[15]]);
    let compression = u32::from_le_bytes([dib[16], dib[17], dib[18], dib[19]]);
    let stride = (w as u64 * bpp as u64).div_ceil(32) * 4;
    matches!(bpp, 1 | 4 | 8 | 16 | 24 | 32) && matches!(compression, 0 | 3) && stride.saturating_mul(h as u64) <= (dib.len() - off) as u64
}

/// Microsoft's `CanIncludeInClipboardHistory` format carries a DWORD: 0 forbids saving, non-zero allows it.
pub(super) fn allows_history(dword_bytes: Option<&[u8]>) -> bool {
    match dword_bytes {
        Some(b) if b.len() >= 4 => u32::from_le_bytes([b[0], b[1], b[2], b[3]]) != 0,
        _ => true,
    }
}

pub(super) fn trim(v: &mut Vec<Entry>) {
    // Enforce MAX only on ordinary (unkept) entries so pins and protected entries never shrink history.
    let unkept = v.iter().filter(|e| !e.kept()).count();
    for _ in 0..unkept.saturating_sub(MAX) {
        if let Some(pos) = v.iter().rposition(|e| !e.kept()) {
            v.remove(pos);
        }
    }
    // Bound total in-memory image bytes by dropping oldest unpinned images first.
    let mut total: usize = v.iter().map(Entry::image_bytes).sum();
    while total > MAX_TOTAL_IMAGE_BYTES {
        if let Some(pos) = v.iter().rposition(|e| !e.kept() && matches!(e.content, Content::Image { .. })) {
            total -= v[pos].image_bytes();
            v.remove(pos);
        } else {
            break;
        }
    }
}

/// A repeat updates recency for unpinned entries whilst keeping pinned entries in their pin order.
pub fn push(v: &mut Vec<Entry>, content: Content) {
    match &content {
        Content::Text(s) if s.trim().is_empty() => return,
        Content::Files(f) if f.is_empty() => return,
        Content::Image { dib, w, h, .. } if dib.size() == 0 || dib.size() > MAX_IMAGE_BYTES || *w <= 0 || *h <= 0 => return,
        _ => {}
    }
    let next_order = v.iter().map(|e| e.order).max().unwrap_or_default() + 1;
    let (pinned, protected, order) = v.iter().position(|e| e.content == content).map(|i| {
        let old = v.remove(i);
        (old.pinned, old.protected, if old.pinned { old.order } else { next_order })
    }).unwrap_or((false, false, next_order));
    v.push(Entry { content, pinned, protected, order });
    by_recency(v);
    trim(v);
}

fn by_recency(v: &mut [Entry]) {
    v.sort_by_key(|e| std::cmp::Reverse((e.pinned, e.order)));
}

pub(super) fn toggle_protection(v: &mut [Entry], idx: usize) {
    if let Some(entry) = v.get_mut(idx) { entry.protected = !entry.protected; }
}
pub(super) fn toggle_pin(v: &mut [Entry], idx: usize) {
    if let Some(entry) = v.get_mut(idx) {
        entry.pinned = !entry.pinned;
        by_recency(v);
    }
}

/// Removes a single entry by index.
pub fn remove(v: &mut Vec<Entry>, idx: usize) {
    if idx < v.len() {
        v.remove(idx);
    }
}

/// Clear only ordinary history. An explicit removal still works for every card.
pub fn clear(v: &mut Vec<Entry>) {
    v.retain(Entry::kept);
}

pub(super) fn format(name: &str) -> u32 {
    let w: Vec<u16> = name.encode_utf16().chain([0]).collect();
    unsafe { RegisterClipboardFormatW(w.as_ptr()) }
}

