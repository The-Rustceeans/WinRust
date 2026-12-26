use super::*;

pub(super) struct Panel {
    pub(super) bar: Rect,
    counter: Rect,
    buttons: [Rect; 4],
}

pub(super) fn layout(area: Rect, screen: Rect, scale: f32) -> Panel {
    let px = |n: i32| (scale * n as f32).round() as i32;
    let (pad, gap, bh) = (px(5), px(10), px(32));
    let (cw, bw) = (px(198), px(86));
    let horizontal = (cw + 4 * bw + 2 * pad, bh + 2 * pad);
    let vertical = (cw + 2 * pad, bh * 5 + 2 * pad);
    let (w, h) = horizontal;
    let above = area.top - gap - h;
    let below = area.bottom + gap;
    let beside = area.right + gap + vertical.0 <= screen.right || area.left - gap - vertical.0 >= screen.left;
    let side = above<screen.top && below + h>screen.bottom && beside && vertical.1 <= screen.h();
    let (x, y, width, height) = if side {
        let x = if area.right + gap + vertical.0 <= screen.right { area.right + gap } else { area.left - gap - vertical.0 };
        let y = ((area.top + area.bottom - vertical.1) / 2).clamp(screen.top, screen.bottom - vertical.1);
        (x, y, vertical.0, vertical.1)
    } else {
        let x = ((area.left + area.right - w) / 2).clamp(screen.left, (screen.right - w).max(screen.left));
        let y = if below + h <= screen.bottom { below } else if above >= screen.top { above } else { screen.top + gap };
        (x, y, w, h)
    };
    let bar = Rect::from_corners((x, y), (x + width, y + height));
    let counter = Rect::from_corners((x + pad, y + pad), (x + pad + cw, y + pad + bh));
    let buttons = std::array::from_fn(|i| {
        let i = i as i32;
        if side { counter.offset(0, (i + 1) * bh) } else {
            let l = counter.right + i * bw;
            Rect { left: l, right: l + bw, ..counter }
        }
    });
    Panel { bar, counter, buttons }
}


enum Output { Copy, Save, Pin }

unsafe fn failed(hw: HWND, message: &'static str) {
    SESSION.with_borrow_mut(|slot| {
        if let Some(s) = slot { s.set_phase(hw, Phase::Export, message); }
    });
}

unsafe fn output(hw: HWND, kind: Output) {
    let path = if matches!(kind, Output::Save) {
        let Some(path) = crate::settings::pick_file(hw, true, "PNG (*.png)\0*.png\0", "png", "WinRust.png") else { return };
        Some(path)
    } else { None };
    let Some((bmp, area, screen, h)) = SESSION.with_borrow(|slot| {
        let s = slot.as_ref()?;
        Some((s.bitmap()?, s.view.rect, s.screen, s.image.height() as i32))
    }) else {
        failed(hw, t!("Не удалось создать длинный снимок", "Could not create scrolling capture", ar: "تعذّر إنشاء لقطة تمرير", zh: "无法创建长截屏画布", tw: "無法建立長截圖畫布", ja: "スクロール画像を作成できません", pt: "Não foi possível criar a captura", cs: "Nelze vytvořit dlouhý snímek", es: "No se pudo crear la captura larga", de: "Scrollaufnahme konnte nicht erstellt werden", fr: "Création de la capture impossible", tr: "Uzun görüntü oluşturulamadı", ko: "스크롤 캡처를 만들 수 없습니다", it: "Impossibile creare la cattura con scorrimento"));
        return;
    };
    let ok = match kind {
        Output::Copy => crate::copy_bitmap(bmp),
        Output::Save => {
            let ok = crate::shot::encode(bmp, std::path::Path::new(path.as_ref().unwrap()),"png");
            DeleteObject(bmp);
            ok
        }
        Output::Pin => {
            pin::spawn_long(bmp, area, screen, h);
            true
        }
    };
    if ok {
        DestroyWindow(hw);
        if !matches!(kind, Output::Pin) { crate::shot::success(path.as_deref().unwrap_or("")); }
    } else {
        failed(hw, t!("Не удалось экспортировать длинный снимок. Повторите попытку.", "Could not export scrolling capture. Try again.", ar: "تعذّر تصدير لقطة التمرير. حاول مرة أخرى.", zh: "长截屏导出失败，请重试", tw: "長截圖匯出失敗，請重試", ja: "スクロール画像の出力に失敗しました。再試行してください", pt: "Falha ao exportar. Tente novamente.", cs: "Export snímku se nezdařil. Zkuste to znovu.", es: "Error al exportar. Inténtalo de nuevo.", de: "Export fehlgeschlagen. Erneut versuchen.", fr: "Échec de l’exportation. Réessayez.", tr: "Aktarılamadı, tekrar deneyin.", ko: "긴 캡처 내보내기 실패. 다시 시도하세요", it: "Impossibile esportare la cattura con scorrimento. Riprova."));
    }
}

unsafe fn click(hw: HWND, i: usize) {
    if i == 3 { DestroyWindow(hw); return; }
    if SESSION.with_borrow(|slot|slot.as_ref().is_some_and(|s|s.phase == Phase::Export)) {
        output(hw, match i {0 => Output::Copy, 1 => Output::Save, _ => Output::Pin});
    } else if i == 2 {
        tick(hw, true);
    } else {
        SESSION.with_borrow_mut(|slot|if let Some(s) = slot {
            s.set_phase(hw, if i == 0 { Phase::Auto}else { Phase::Manual },"");
        });
    }
}

unsafe fn paint(hw: HWND) {
    let mut ps: PAINTSTRUCT = zeroed();
    let dc = BeginPaint(hw, &mut ps);
    SESSION.with_borrow(|slot | ST.with_borrow(|state|{
        let (Some(s), Some(st)) = (slot, state) else { return };
        let p = pal();
        let px = |d: f32|(d * st.scale).round() as i32;
        let brush = CreateSolidBrush(p.accent);
        FillRect(dc, &ps.rcPaint, brush);
        DeleteObject(brush);
        let panel = &s.panel;
        draw_rrect(dc, panel.bar, p.bg, Some(p.line), px(10.));
        let old = SelectObject(dc, st.f_ui);
        SetBkMode(dc, TRANSPARENT as i32);
        let draw = |rect: Rect, txt: &str, col: u32| {
            SetTextColor(dc, col);
            DrawTextW(dc, crate::wide(txt).as_ptr(), -1, &mut to_win_rect(rect), DT_CENTER | DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX | DT_END_ELLIPSIS);
        };
        let mut info = format!("{} px · {} {}", s.image.height(), s.image.frames, t!("кадр.", "frames", ar: "إطارات", zh: "张", tw: "張", ja: "枚", pt: "quadros", cs: "snímků", es: "tomas", de: "Bilder", fr: "images", tr: "kare", ko: "장", it: "fotogrammi"));
        if !s.status.is_empty() {
            info = format!("{} px · {}", s.image.height(), s.status);
        }
        draw(panel.counter, &info, p.text);
        let labels = if s.phase == Phase::Export {
            [
                t!("Копировать", "Copy", ar: "نسخ", zh: "复制", tw: "複製", ja: "コピー", pt: "Copiar", cs: "Kopírovat", es: "Copiar", de: "Kopieren", fr: "Copier", tr: "Kopyala", ko: "복사", it: "Copia"),
                t!("В PNG", "Save PNG", ar: "حفظ PNG", zh: "另存为 PNG", tw: "另存為 PNG", ja: "PNG 保存", pt: "Salvar PNG", cs: "Uložit PNG", es: "Guardar PNG", de: "Als PNG", fr: "En PNG", tr: "PNG kaydet", ko: "PNG 저장", it: "Salva PNG"),
                t!("Закрепить", "Pin", ar: "تثبيت", zh: "贴图", tw: "釘圖", ja: "ピン留め", pt: "Fixar", cs: "Připnout", es: "Fijar", de: "Anheften", fr: "Épingler", tr: "Sabitle", ko: "고정", it: "Fissa"),
                t!("Отмена", "Cancel", ar: "إلغاء الأمر", zh: "取消", tw: "取消", ja: "キャンセル", pt: "Cancelar", cs: "Zrušit", es: "Cancelar", de: "Abbrechen", fr: "Annuler", tr: "İptal", ko: "취소", it: "Annulla"),
            ]
        } else {
            [
                t!("Авто", "Auto scroll", ar: "تمرير تلقائي", zh: "自动滚动", tw: "自動捲動", ja: "自動", pt: "Automático", cs: "Auto", es: "Automático", de: "Automatisch", fr: "Auto", tr: "Otomatik", ko: "자동 스크롤", it: "Scorrimento automatico"),
                t!("Вручную", "Manual", ar: "يدوي", zh: "手动滚轮", tw: "手動滾輪", ja: "手動", pt: "Manual", cs: "Ručně", es: "Manual", de: "Manuell", fr: "Manuel", tr: "Elle", ko: "수동 스크롤", it: "Manuale"),
                t!("Готово", "Finish", ar: "إنهاء", zh: "完成", tw: "完成", ja: "完了", pt: "Concluir", cs: "Hotovo", es: "Terminar", de: "Fertig", fr: "Terminer", tr: "Bitir", ko: "완료", it: "Fine"),
                t!("Отмена", "Cancel", ar: "إلغاء الأمر", zh: "取消", tw: "取消", ja: "キャンセル", pt: "Cancelar", cs: "Zrušit", es: "Cancelar", de: "Abbrechen", fr: "Annuler", tr: "İptal", ko: "취소", it: "Annulla"),
            ]
        };
        let selected = match s.phase { Phase::Export | Phase::Auto => 0, Phase::Manual => 1, Phase::Paused => 2 };
        for (i, &r) in panel.buttons.iter().enumerate() {
            if i == selected || s.hover == Some(i) {
                draw_rrect(dc, r, if i == selected { p.accent}else { p.hover }, None, px(7.));
            }
            draw(r, labels[i], if i == selected { on_accent()}else { p.text});
        }
        SelectObject(dc, old);
    }));
    EndPaint(hw, &ps);
}

pub(in crate::clip) unsafe fn dispatch(hw: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let pt = ((lp & 0xffff) as i16 as i32, (lp>>16) as i16 as i32);
    match msg {
        WM_ERASEBKGND => return 1,
        WM_PAINT => paint(hw),
        WM_SETCURSOR => { SetCursor(LoadCursorW(null_mut(), IDC_ARROW)); return 1; }
        WM_TIMER if wp == TICK => tick(hw, false),
        WM_MOUSEMOVE | WM_MOUSELEAVE | WM_LBUTTONDOWN => {
            let hit = SESSION.with_borrow_mut(|slot| {
                let s = slot.as_mut()?;
                let hit = s.panel.buttons.iter().position(|r|msg != WM_MOUSELEAVE && r.contains(pt));
                if s.hover != hit {
                    s.hover = hit;
                    InvalidateRect(hw, &to_win_rect(s.panel.bar), 0);
                    if hit.is_some() {
                        TrackMouseEvent(&mut TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                            dwFlags: TME_LEAVE, hwndTrack: hw, dwHoverTime: 0});
                    }
                }
                hit
            });
            if msg == WM_LBUTTONDOWN && let Some(i) = hit { click(hw, i); }
        }
        // Windows normally routes the real wheel through the open region.
        // Forward it only when the user's wheel policy targets the focus window.
        WM_MOUSEWHEEL => SESSION.with_borrow(|slot| {
            if let Some(s) = slot && matches!(s.phase, Phase::Auto | Phase::Manual) && s.view.rect.contains(pt)
                && let Some(t) = s.target(POINT { x: pt.0, y: pt.1}) && t != hw {
                PostMessageW(t, msg, wp, lp);
            }
        }),
        WM_KEYDOWN if lp & (1 << 30) == 0 => {
            let ready = SESSION.with_borrow(|slot|slot.as_ref().is_some_and(|s|s.phase == Phase::Export));
            match wp as u16 {
                VK_RETURN | VK_ESCAPE if !ready => tick(hw, true),
                VK_RETURN => click(hw, 0),
                VK_ESCAPE => click(hw, 3),
                k if ready && GetKeyState(VK_CONTROL as i32) < 0 => match k {
                    VK_C => click(hw, 0), VK_S => click(hw, 1), VK_T => click(hw, 2), _ => {}
                },
                _ => {}
            }
        }
        _ => return DefWindowProcW(hw, msg, wp, lp),
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn controls_stay_outside_the_viewport_above_below_or_beside_it() {
        let screen = Rect::from_corners((-1920, 0), (0, 1080));
        for area in [Rect::from_corners((-1750, 700), (-250, 1080)),
                     Rect::from_corners((-1740, 0), (-80, 920)),
                     Rect::from_corners((-1920, 0), (-550, 1080))] {
            let panel = layout(area, screen, 1.5);
            assert!(!panel.bar.intersects(area));
            assert_eq!(panel.bar.clamp_to(screen), panel.bar);
            for b in panel.buttons { assert_eq!(b.clamp_to(panel.bar), b); }
        }
    }
}
