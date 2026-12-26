use crate::rows::*;
use crate::state::*;
use crate::{APP, wide};
use std::{mem::zeroed, ptr::null};
use windows_sys::Win32::{
    Foundation::{HWND, POINT, RECT},
    Graphics::Gdi::{ClientToScreen, InvalidateRect},
    UI::{Input::KeyboardAndMouse::VK_ESCAPE, WindowsAndMessaging::*},
};
use winrust_common::shortcuts::{self as sc, Action, Shortcut, Tool, TOOLS};

pub(super) const TIMER_SEARCH_ANIM: usize = 1;
pub(super) const TIMER_SEARCH_CARET: usize = 2;

pub(super) unsafe fn set_search_focus(hwnd: HWND, focused: bool) {
    let target = if focused { 1.0 } else { 0.0 };
    let need_anim = APP.with_borrow_mut(|a| {
        a.search_focused = focused;
        a.search_caret_on = focused;
        (a.search_anim - target).abs() > 1e-4
    });
    if focused {
        SetTimer(hwnd, TIMER_SEARCH_CARET, 530, None);
    } else {
        KillTimer(hwnd, TIMER_SEARCH_CARET);
    }
    if need_anim {
        SetTimer(hwnd, TIMER_SEARCH_ANIM, 16, None);
    }
    InvalidateRect(hwnd, null(), 0);
}

pub(super) unsafe fn reset_caret_blink(hwnd: HWND) {
    APP.with_borrow_mut(|a| a.search_caret_on = true);
    SetTimer(hwnd, TIMER_SEARCH_CARET, 530, None);
}

pub(super) fn stop_recording() {
    APP.with_borrow_mut(|a| {
        a.recording = None;
        a.rec_mods = 0;
        a.rec_win = false;
    });
}

pub(super) fn start_recording(hwnd: HWND, act: Action) {
    unsafe { set_search_focus(hwnd, false) };
    stop_recording();
    APP.with_borrow_mut(|a| {
        a.recording = Some(act);
        a.rec_mods = sc::current_mods();
        a.rec_win = false;
        a.armed_reset = false;
        a.status = None;
    });
    unsafe { InvalidateRect(hwnd, null(), 0) };
}

pub(super) fn apply_shortcut(hwnd: HWND, act: Action, s: Shortcut) {
    APP.with_borrow_mut(|a| a.armed_reset = false); // the next click on "Reset defaults" asks again
    let current = sc::snapshot();
    if let Err(other) = check_assignment(act, s, &current, act.tool().is_installed()) {
        APP.with_borrow_mut(|a| {
            a.status = Some((
                tf!(
                    "Конфликт: уже занято действием «{}» ({})",
                    "Conflict: already used by \"{}\" ({})", ar: "تعارض: مستخدم بالفعل بواسطة \"{}\" ({})",
                    ja: "競合: 「{}」({}) で使用中",
                    pt: "Conflito: já usado por \"{}\" ({})",
                    zh: "冲突：已被「{}」({}) 占用", es: "Conflicto: ya lo usa «{}» ({})",
                    tw: "衝突：已被「{}」({}) 使用", uk: "Конфлікт: уже зайнято дією «{}» ({})", fr: "Conflit : déjà utilisé par « {} » ({})", de: "Konflikt: bereits von „{}“ ({}) verwendet", tr: "Çakışma: \"{}\" ({}) zaten kullanıyor", it: "Conflitto: già usata da \"{}\" ({})",
                    other.label(),
                    other.tool().name()
                ),
                true,
            ));
        });
        unsafe { InvalidateRect(hwnd, null(), 0) };
        return;
    }
    let msg = match sc::set(act, s) {
        Ok(()) => {
            let t = sc::snapshot();
            APP.with_borrow_mut(|a| a.table = t);
            Some((
                tf!(
                    "Сохранено: {} -> {}",
                    "Saved: {} -> {}", ar: "تم الحفظ: {} -> {}",
                    ja: "保存しました: {} -> {}",
                    pt: "Salvo: {} -> {}",
                    zh: "已保存：{} -> {}", es: "Guardado: {} -> {}",
                    tw: "已儲存：{} -> {}", uk: "Збережено: {} -> {}", fr: "Enregistré : {} -> {}", de: "Gespeichert: {} -> {}", tr: "Kaydedildi: {} -> {}", it: "Salvato: {} -> {}",
                    act.label(),
                    s.display()
                ),
                false,
            ))
        }
        Err(e) => Some((e, true)),
    };
    APP.with_borrow_mut(|a| a.status = msg);
    unsafe { InvalidateRect(hwnd, null(), 0) };
}

pub(super) unsafe fn show_row_menu(hwnd: HWND, act: Action, x: i32, y: i32) {
    let now = APP.with_borrow(|a| a.table[act as usize]);
    let on = |changes| if changes { MF_STRING } else { MF_STRING | MF_GRAYED }; // grey: it is so already
    let m = CreatePopupMenu();
    AppendMenuW(m, MF_STRING, 1, wide(t!("Изменить клавишу", "Change shortcut", ar: "تغيير الاختصار", ja: "ショートカットを変更", pt: "Alterar atalho", zh: "修改快捷键", es: "Cambiar atajo", tw: "變更快速鍵", uk: "Змінити сполучення клавіш", fr: "Modifier le raccourci", de: "Tastenkürzel ändern", tr: "Kısayolu değiştir", it: "Cambia scorciatoia")).as_ptr());
    AppendMenuW(m, on(!now.is_none()), 2, wide(t!("Отключить", "Disable", ar: "تعطيل", ja: "無効にする", pt: "Desativar", zh: "禁用快捷键", es: "Desactivar", tw: "停用", uk: "Вимкнути", fr: "Désactiver", de: "Deaktivieren", tr: "Devre dışı bırak", it: "Disabilita")).as_ptr());
    AppendMenuW(m, on(now != act.default()), 3, wide(t!("Сбросить по умолчанию", "Reset to default", ar: "إعادة التعيين إلى الافتراضي", ja: "既定に戻す", pt: "Restaurar padrão", zh: "恢复默认", es: "Restablecer predeterminado", tw: "重設為預設值", uk: "Скинути до типових", fr: "Rétablir le raccourci par défaut", de: "Auf Standard zurücksetzen", tr: "Varsayılana sıfırla", it: "Ripristina predefinita")).as_ptr());
    let mut pt = POINT { x, y };
    ClientToScreen(hwnd, &mut pt);
    winrust_common::style::menus();
    let cmd = TrackPopupMenu(m, TPM_RETURNCMD | TPM_RIGHTBUTTON, pt.x, pt.y, 0, hwnd, null());
    DestroyMenu(m);
    match cmd {
        1 => start_recording(hwnd, act),
        2 => apply_shortcut(hwnd, act, sc::NONE),
        3 => apply_shortcut(hwnd, act, act.default()),
        _ => {}
    }
}

pub(super) unsafe fn record_key(hwnd: HWND, act: Action, vk: u32) {
    let mods = APP.with_borrow_mut(|a| {
        let m = sc::current_mods() | if a.rec_win { sc::MOD_WIN } else { 0 };
        a.rec_mods = m;
        m
    });
    if sc::is_modifier_vk(vk) {
        InvalidateRect(hwnd, null(), 0);
        return;
    }
    if vk == VK_ESCAPE as u32 && mods == 0 {
        stop_recording();
        InvalidateRect(hwnd, null(), 0);
        return;
    }
    let s = Shortcut::new(mods, vk);
    if act.global() && !s.valid_global() {
        APP.with_borrow_mut(|a| {
            a.status = Some((t!("Глобальной клавише нужен модификатор (Win / Ctrl / Alt / Shift)", "A global shortcut needs Win, Ctrl, Alt or Shift", ar: "يحتاج الاختصار العام إلى Win أو Ctrl أو Alt أو Shift", ja: "グローバルショートカットには Win / Ctrl / Alt / Shift が必要です", pt: "Um atalho global precisa de Win, Ctrl, Alt ou Shift", zh: "全局快捷键需要包含 Win / Ctrl / Alt / Shift 修饰键", es: "Un atajo global necesita Win, Ctrl, Alt o Shift", tw: "全域快速鍵必須包含修飾鍵（Win / Ctrl / Alt / Shift）", uk: "Глобальній клавіші потрібен модифікатор (Win / Ctrl / Alt / Shift)", fr: "Un raccourci global doit contenir Win, Ctrl, Alt ou Shift", de: "Ein globales Tastenkürzel braucht Win, Ctrl, Alt oder Shift", tr: "Genel bir kısayolda Win, Ctrl, Alt veya Shift olmalı", it: "Una scorciatoia globale richiede Win, Ctrl, Alt o Shift").into(), true));
        });
        InvalidateRect(hwnd, null(), 0);
        return;
    }
    stop_recording();
    apply_shortcut(hwnd, act, s);
}

pub(super) unsafe fn scroll_list(hwnd: HWND, position: impl FnOnce(i32, i32) -> i32) {
    let mut rc: RECT = zeroed();
    GetClientRect(hwnd, &mut rc);
    APP.with_borrow_mut(|a| {
        let (page, limit) = scroll_bounds(&visible_items(a), (rc.bottom as f64 * 96.0 / a.dpi as f64).round() as i32);
        a.scroll = position(a.scroll, page).clamp(0, limit);
    });
    InvalidateRect(hwnd, null(), 0);
}

/// Moves the picked row by what `by` makes of the list's height, see `pick_row`.
pub(super) unsafe fn pick_list(hwnd: HWND, by: impl FnOnce(i32) -> i32) {
    let mut rc: RECT = zeroed();
    GetClientRect(hwnd, &mut rc);
    APP.with_borrow_mut(|a| {
        let (page, _) = scroll_bounds(&visible_items(a), (rc.bottom as f64 * 96.0 / a.dpi as f64).round() as i32);
        pick_row(a, by(page), page);
    });
    InvalidateRect(hwnd, null(), 0);
}

/// The row picked with the keyboard, when it is still listed.
pub(super) fn picked_row() -> Option<Action> {
    APP.with_borrow(|a| a.row.filter(|&act| row_top(a, act).is_some()))
}

pub(super) unsafe fn reload_state(hwnd: HWND) {
    sc::reload();
    let t = sc::snapshot();
    let inst = TOOLS.map(Tool::is_installed);
    APP.with_borrow_mut(|a| {
        a.table = t;
        a.installed = inst;
        if !any_installed(&inst) {
            a.show_all = true;
        }
    });
    InvalidateRect(hwnd, null(), 0);
}

