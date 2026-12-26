use super::{layout::{*, ID_CHECK, ID_UPDATE}, paint::{paint, restart_banner}, restart::*, workers::*};
use crate::*;
use i18n::install::stale_components;
use std::collections::HashMap;
#[cfg(debug_assertions)]
use std::collections::HashSet;
use std::sync::{Arc, Mutex};

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_PAINT => { paint(hwnd); 0 }
        WM_UPD_DONE => { InvalidateRect(hwnd, null(), 0); 0 }
        WM_MOUSEMOVE => {
            let (x, y) = ((lp & 0xFFFF) as i16 as i32, ((lp >> 16) & 0xFFFF) as i16 as i32);
            let changed = ST.with_borrow(|c| c.as_ref().is_some_and(|st| {
                let mut s = st.lock().unwrap();
                let h = hit_at(x, y, !s.restart_needed.is_empty(), s.prog_active, s.components.len());
                let ch = s.hover != h;
                s.hover = h;
                ch
            }));
            if changed { InvalidateRect(hwnd, null(), 0); }
            0
        }
        WM_LBUTTONDOWN => {
            let (x, y) = ((lp & 0xFFFF) as i16 as i32, ((lp >> 16) & 0xFFFF) as i16 as i32);
            if let Some(st) = ST.with_borrow(|c| c.clone()) {
                let hit = {
                    let s = st.lock().unwrap();
                    hit_at(x, y, !s.restart_needed.is_empty(), s.prog_active, s.components.len())
                };
                if let Some(id) = hit {
                    match id {
                        ID_CHECK => spawn_check(hwnd, st),
                        ID_UPDATE => {
                            let ver = st.lock().unwrap().latest.clone();
                            if let Some(v) = ver {
                                spawn_apply(hwnd, st, v);
                            }
                        }
                        ID_RESTART_SEL => spawn_restart(hwnd, st, false),
                        ID_RESTART_ALL => spawn_restart(hwnd, st, true),
                        ID_AUTO => {
                            let want = !st.lock().unwrap().auto_on;
                            let r = update::set_autoupdate(want);
                            let mut s = st.lock().unwrap();
                            s.auto_on = i18n::install::autoupdate_enabled();
                            s.has_error = r.is_err();
                            s.status = match r { Ok(m) => m, Err(e) => i18n::install::friendly_update_error(&e) };
                            drop(s);
                            InvalidateRect(hwnd, null(), 0);
                        }
                        ID_NOTIFY => {
                            let want = !st.lock().unwrap().notify_on;
                            let r = update::set_notify_only(want);
                            let mut s = st.lock().unwrap();
                            s.notify_on = i18n::install::notify_only_enabled();
                            s.has_error = r.is_err();
                            s.status = match r { Ok(m) => m, Err(e) => i18n::install::friendly_update_error(&e) };
                            drop(s);
                            InvalidateRect(hwnd, null(), 0);
                        }
                        n if n >= ID_ROW_BASE => {
                            let idx = n - ID_ROW_BASE;
                            let mut s = st.lock().unwrap();
                            if let Some(&(cid, _)) = s.components.get(idx)
                                && s.restart_needed.contains(cid)
                            {
                                if !s.restart_checked.remove(cid) {
                                    s.restart_checked.insert(cid);
                                }
                                drop(s);
                                InvalidateRect(hwnd, null(), 0);
                            }
                        }
                        _ => {}
                    }
                }
            }
            0
        }
        WM_CLOSE if ST.with_borrow(|c| c.as_ref().is_some_and(|st| { let s = st.lock().unwrap(); s.busy && s.prog_active })) => 0, // the work runs in this process: closing would stop it halfway
        WM_DESTROY => { PostQuitMessage(0); 0 }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

fn localize_saved_note(note: &str) -> String {
    if note.is_empty() {
        String::new()
    } else if i18n::install::is_up_to_date(note) {
        t!("Установлена последняя версия", "Everything is up to date", ar: "كل شيء محدّث", ja: "最新バージョンです", pt: "Tudo atualizado", zh: "已是最新版本", es: "Todo está actualizado", de: "Alles auf dem neuesten Stand", fr: "Tout est à jour", tr: "Her şey güncel", tw: "已是最新版本", ko: "최신 버전입니다", uk: "Усе оновлено до останньої версії", it: "Tutto è aggiornato").into()
    } else if let Some(v) = note.strip_prefix("Update available: ") {
        tf!("Доступно обновление: {v}", "Update available: {v}", ar: "يتوفر تحديث: {v}", ja: "利用可能な更新: {v}", pt: "Atualização disponível: {v}", zh: "有可用更新：{v}", es: "Actualización disponible: {v}", de: "Update verfügbar: {v}", fr: "Mise à jour disponible : {v}", tr: "Güncelleme mevcut: {v}", tw: "有可用更新：{v}", ko: "업데이트 가능: {v}", uk: "Доступне оновлення: {v}", it: "Aggiornamento disponibile: {v}")
    } else {
        note.to_string()
    }
}

pub(crate) fn run(#[cfg_attr(not(debug_assertions), allow(unused_variables))] demo: bool, apply_now: Option<String>) {
    let (checked, raw_latest, raw_note) = i18n::install::read_update_state();
    let cur_ver = i18n::install::parse_ver(&update::tracked_version());
    let latest = raw_latest.filter(|l| match (i18n::install::parse_ver(l), &cur_ver) {
        (Some(lv), Some(cv)) => lv > *cv,
        (Some(_), None) => true,
        (None, _) => false,
    });
    let note = if latest.is_none() && raw_note.starts_with("Update available:") {
        localize_saved_note("Up to date")
    } else {
        localize_saved_note(&raw_note)
    };
    let components = i18n::install::installed_components();
    #[cfg(debug_assertions)]
    let stale = if demo { HashSet::new() } else { stale_components(&components) };
    #[cfg(not(debug_assertions))]
    let stale = stale_components(&components);
    let restart_checked = stale.clone();
    #[cfg(debug_assertions)]
    let demo_pair = demo.then(|| (Some("v0.8.8".into()), t!("Демо-режим — доступно обновление v0.8.8", "Demo mode — update available: v0.8.8 (click Update now to preview progress & restart)", ar: "الوضع التجريبي — يتوفر تحديث: v0.8.8 (انقر على التحديث الآن لمعاينة التقدم وإعادة التشغيل)", tw: "示範模式 — 有可用更新：v0.8.8", uk: "Деморежим — доступне оновлення v0.8.8 (натисніть «Оновити» для перегляду)", es: "Modo demostración - actualización disponible: v0.8.8 (haga clic en Actualizar ahora para previsualizar el progreso y reiniciar)", it: "Modalità demo — aggiornamento disponibile: v0.8.8 (fai clic su Aggiorna ora per vedere l'anteprima dell'avanzamento e del riavvio)").into()));
    #[cfg(not(debug_assertions))]
    let demo_pair: Option<(Option<String>, String)> = None;
    let (init_latest, init_status) = if let Some(pair) = demo_pair {
        pair
    } else if !stale.is_empty() {
        (latest, restart_banner(stale.len()))
    } else if !note.is_empty() {
        (latest, note)
    } else if let Some(v) = &latest {
        (latest.clone(), tf!("Доступно обновление: {v}", "Update available: {v}", ar: "يتوفر تحديث: {v}", ja: "利用可能な更新: {v}", pt: "Atualização disponível: {v}", zh: "有可用更新：{v}", es: "Actualización disponible: {v}", de: "Update verfügbar: {v}", fr: "Mise à jour disponible : {v}", tr: "Güncelleme mevcut: {v}", tw: "有可用更新：{v}", ko: "업데이트 가능: {v}", uk: "Доступне оновлення: {v}", it: "Aggiornamento disponibile: {v}"))
    } else {
        (latest, t!("Нажмите «Проверить», чтобы найти обновления", "Click Check to look for updates", ar: "انقر على تحقق للبحث عن التحديثات", ja: "「確認」をクリックして更新を探します", pt: "Clique em Verificar para buscar atualizações", zh: "点击「检查更新」查找更新", es: "Haz clic en Comprobar para buscar actualizaciones", de: "Auf „Prüfen“ klicken, um nach Updates zu suchen", fr: "Cliquez sur Vérifier pour rechercher des mises à jour", tr: "Güncellemeleri aramak için Denetle’ye tıklayın", tw: "按一下「檢查更新」以尋找更新", ko: "‘확인’을 클릭하여 업데이트 찾기", uk: "Натисніть «Перевірити», щоб знайти оновлення", it: "Fai clic su Controlla per cercare aggiornamenti").into())
    };
    let st = Arc::new(Mutex::new(State {
        #[cfg(debug_assertions)]
        demo,
        busy: false,
        has_error: false,
        status: init_status,
        latest: init_latest,
        checked,
        auto_on: i18n::install::autoupdate_enabled(),
        notify_on: i18n::install::notify_only_enabled(),
        prog_active: false,
        prog_label: String::new(),
        prog_pct: 0,
        components,
        row_state: HashMap::new(),
        restart_needed: stale,
        restart_checked,
        hover: None,
    }));
    ST.set(Some(st.clone()));

    unsafe {
        let (mut token, mut input): (usize, GdiplusStartupInput) = (0, zeroed());
        input.GdiplusVersion = 1;
        GdiplusStartup(&mut token, &input, null_mut());
        let hi = GetModuleHandleW(null());
        let cls = wide("WinRustUpdater");
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(wndproc), hInstance: hi, hCursor: LoadCursorW(null_mut(), IDC_ARROW), lpszClassName: cls.as_ptr(), ..zeroed() });
        let s = ui::scale();
        SCALE.set(s);
        let style = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX;
        let mut r = RECT { left: 0, top: 0, right: (UW_W * s) as i32, bottom: (UW_H * s) as i32 };
        AdjustWindowRect(&mut r, style, 0);
        let hwnd = CreateWindowExW(0, cls.as_ptr(), wide("WinRust Updater").as_ptr(), style | WS_VISIBLE, CW_USEDEFAULT, CW_USEDEFAULT, r.right - r.left, r.bottom - r.top, null_mut(), null_mut(), hi, null());
        winrust_common::icons::apply(hwnd, 1);
        DwmSetWindowAttribute(hwnd, 20, &1i32 as *const i32 as *const _, 4);
        DwmSetWindowAttribute(hwnd, 35, &rgb(24, 24, 24) as *const u32 as *const _, 4);
        #[cfg(debug_assertions)]
        let skip_auto_check = demo;
        #[cfg(not(debug_assertions))]
        let skip_auto_check = false;
        if let Some(ver) = apply_now {
            let already = i18n::install::parse_ver(&update::tracked_version())
                .zip(i18n::install::parse_ver(&ver))
                .is_some_and(|(cur, tgt)| cur >= tgt);
            if !already {
                spawn_apply(hwnd, st, ver);
            }
        } else if !skip_auto_check && update::internet_online() {
            spawn_check(hwnd, st);
        }
        let mut m: MSG = zeroed();
        while winrust_common::msg::next(&mut m) {
            TranslateMessage(&m);
            DispatchMessageW(&m);
        }
    }
}
