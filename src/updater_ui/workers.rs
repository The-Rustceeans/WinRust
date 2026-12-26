use super::{layout::*, paint::restart_banner};
use crate::*;
use i18n::install::stale_components;
use std::collections::HashSet;
use std::sync::{Arc, Mutex};

pub(super) fn post(h: isize) {
    unsafe { PostMessageW(h as HWND, WM_UPD_DONE, 0, 0) };
}

pub(super) fn apply_restart_state(s: &mut State, stale: HashSet<&'static str>) {
    s.restart_checked.retain(|id| stale.contains(id));
    for &id in &stale {
        if !s.restart_needed.contains(id) {
            s.restart_checked.insert(id);
        }
    }
    s.restart_needed = stale;
}

pub(super) fn spawn_check(hwnd: HWND, st: Arc<Mutex<State>>) {
    let mut s = st.lock().unwrap();
    if s.busy { return; }
    s.busy = true;
    s.has_error = false;
    s.prog_active = false;
    s.row_state.clear();
    s.status = t!("Проверка обновлений…", "Checking for updates…", ar: "جارٍ التحقق من وجود تحديثات…", ja: "更新を確認中…", pt: "Verificando atualizações…", zh: "正在检查更新…", es: "Buscando actualizaciones…", de: "Nach Updates wird gesucht…", fr: "Recherche de mises à jour…", tr: "Güncellemeler denetleniyor…", tw: "正在檢查更新…", ko: "업데이트 확인 중…", uk: "Перевірка оновлень…", pl: "Sprawdzanie aktualizacji…").into();
    drop(s);
    let h = hwnd as isize;
    unsafe { InvalidateRect(hwnd, null(), 0) };
    thread::spawn(move || {
        let res = update::probe_latest();
        let (checked, _, _) = i18n::install::read_update_state();
        let comps = i18n::install::installed_components();
        let stale = stale_components(&comps);
        let mut s = st.lock().unwrap();
        s.busy = false;
        s.checked = checked;
        s.components = comps;
        apply_restart_state(&mut s, stale);
        match res {
            Ok(Some(v)) => {
                s.has_error = false;
                s.latest = Some(v.clone());
                s.status = tf!("Доступно обновление: {v}", "Update available: {v}", ar: "يتوفر تحديث: {v}", ja: "利用可能な更新: {v}", pt: "Atualização disponível: {v}", zh: "有可用更新：{v}", es: "Actualización disponible: {v}", de: "Update verfügbar: {v}", fr: "Mise à jour disponible : {v}", tr: "Güncelleme mevcut: {v}", tw: "有可用更新：{v}", ko: "업데이트 가능: {v}", uk: "Доступне оновлення: {v}", pl: "Dostępna aktualizacja: {v}");
            }
            Ok(None) if !s.restart_needed.is_empty() => {
                s.has_error = false;
                s.latest = None;
                s.status = restart_banner(s.restart_needed.len());
            }
            Ok(None) => {
                s.has_error = false;
                s.latest = None;
                s.status = t!("Установлена последняя версия", "Everything is up to date", ar: "كل شيء محدّث", ja: "最新バージョンです", pt: "Tudo atualizado", zh: "已是最新版本", es: "Todo está actualizado", de: "Alles auf dem neuesten Stand", fr: "Tout est à jour", tr: "Her şey güncel", tw: "已是最新版本", ko: "최신 버전입니다", uk: "Усе оновлено до останньої версії", pl: "Wszystko jest aktualne").into();
            }
            Err(e) => {
                s.has_error = true;
                s.status = i18n::install::friendly_update_error(&e);
            }
        }
        drop(s);
        post(h);
    });
}

#[cfg(debug_assertions)]
pub(super) fn spawn_demo_apply(hwnd: HWND, st: Arc<Mutex<State>>, version: String) {
    let mut s = st.lock().unwrap();
    if s.busy { return; }
    s.busy = true;
    s.has_error = false;
    s.prog_active = true;
    s.prog_pct = 0;
    let comps = s.components.clone();
    s.row_state.clear();
    for &(id, _) in &comps {
        s.row_state.insert(id, RowBadge::Waiting);
    }
    s.prog_label = tf!("Обновление до {version}…", "Updating to {version}…", ar: "جارٍ التحديث إلى {version}…", ja: "{version} に更新中…", pt: "Atualizando para {version}…", zh: "正在更新到 {version}…", es: "Actualizando a {version}…", de: "Wird auf {version} aktualisiert…", fr: "Mise à jour vers {version}…", tr: "{version} sürümüne güncelleniyor…", tw: "正在更新至 {version}…", ko: "{version}(으)로 업데이트 중…", uk: "Оновлення до {version}…", pl: "Aktualizowanie do wersji {version}…");
    s.status = tf!("Демо-обновление до {version}…", "Demo: updating to {version}…", ar: "عرض تجريبي: جارٍ التحديث إلى {version}…", ja: "デモ: {version} に更新中…", pt: "Demo: atualizando para {version}…", zh: "演示：正在更新到 {version}…", es: "Demostración: actualizando a {version}.", tw: "示範：正在更新至 {version}…", uk: "Демооновлення до {version}…", pl: "Demo: aktualizowanie do {version}…");
    drop(s);
    let h = hwnd as isize;
    post(h);
    thread::spawn(move || {
        let total = comps.len().max(1);
        for (idx, &(id, label)) in comps.iter().enumerate() {
            {
                let mut s = st.lock().unwrap();
                s.row_state.insert(id, RowBadge::Updating);
                s.prog_label = tf!("Обновление: {label} ({} / {total})", "Updating: {label}  ({} / {total})", ar: "جارٍ التحديث: {label}  ({} / {total})", ja: "更新中: {label} ({} / {total})", pt: "Atualizando: {label} ({} / {total})", zh: "正在更新：{label} ({} / {total})", es: "Actualizando: {label} ({} / {total})", de: "Wird aktualisiert: {label} ({} / {total})", fr: "Mise à jour : {label} ({} / {total})", tr: "Güncelleniyor: {label} ({} / {total})", tw: "正在更新：{label} ({} / {total})", ko: "업데이트 중: {label} ({} / {total})", uk: "Оновлення: {label} ({} / {total})", pl: "Aktualizowanie: {label}  ({} / {total})", idx + 1);
                s.prog_pct = (((idx * 100) + 50) / total).min(99) as u8;
            }
            post(h);
            thread::sleep(std::time::Duration::from_millis(450));
            {
                let mut s = st.lock().unwrap();
                s.row_state.insert(id, RowBadge::Updated);
                s.prog_pct = (((idx + 1) * 100) / total) as u8;
            }
            post(h);
            thread::sleep(std::time::Duration::from_millis(120));
        }
        let mut s = st.lock().unwrap();
        s.busy = false;
        s.latest = None;
        s.prog_active = false;
        s.row_state.clear();
        let demo_stale: HashSet<&'static str> = comps.iter().map(|&(id, _)| id).collect();
        apply_restart_state(&mut s, demo_stale);
        s.status = if s.restart_needed.is_empty() {
            tf!("Демо завершено ({version})", "Demo complete ({version}) — nothing changed on disk", ar: "اكتمل العرض التجريبي ({version}) — لم يتغير شيء على القرص", tw: "示範完成 ({version}) — 磁碟未變更", uk: "Демо завершено ({version}) — на диску нічого не змінено", es: "Demostración completada ({version}) - no se cambió nada en el disco", pl: "Demo zakończone ({version}) — nic nie zmieniono na dysku")
        } else {
            restart_banner(s.restart_needed.len())
        };
        drop(s);
        post(h);
    });
}

pub(super) fn spawn_apply(hwnd: HWND, st: Arc<Mutex<State>>, version: String) {
    #[cfg(debug_assertions)]
    if st.lock().unwrap().demo {
        spawn_demo_apply(hwnd, st, version);
        return;
    }
    let mut s = st.lock().unwrap();
    if s.busy { return; }
    s.busy = true;
    s.has_error = false;
    s.prog_active = true;
    s.prog_pct = 5;
    let comps = s.components.clone();
    s.row_state.clear();
    for &(id, _) in &comps {
        s.row_state.insert(id, RowBadge::Waiting);
    }
    s.prog_label = tf!("Обновление до {version}…", "Updating to {version}…", ar: "جارٍ التحديث إلى {version}…", ja: "{version} に更新中…", pt: "Atualizando para {version}…", zh: "正在更新到 {version}…", es: "Actualizando a {version}…", de: "Wird auf {version} aktualisiert…", fr: "Mise à jour vers {version}…", tr: "{version} sürümüne güncelleniyor…", tw: "正在更新至 {version}…", ko: "{version}(으)로 업데이트 중…", uk: "Оновлення до {version}…", pl: "Aktualizowanie do wersji {version}…");
    s.status = s.prog_label.clone();
    drop(s);
    let h = hwnd as isize;
    post(h);

    // Smooth single progress bar while downloading, verifying, swapping, and applying components.
    let done_flag = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let df = done_flag.clone();
    let st_anim = st.clone();
    let comps_anim = comps.clone();
    thread::spawn(move || {
        let total = comps_anim.len().max(1);
        let mut pct: u8 = 5;
        let mut cur_idx: usize = 0;
        while !df.load(Relaxed) && pct < 92 {
            thread::sleep(std::time::Duration::from_millis(380));
            if df.load(Relaxed) { break; }
            pct = (pct + 4).min(92);
            let target_idx = ((pct as usize) * total / 100).min(total - 1);
            let mut s = st_anim.lock().unwrap();
            // Re-check after locking so a completed update cannot be overwritten with RowBadge::Updating.
            if df.load(Relaxed) { break; }
            s.prog_pct = pct;
            // no component found: the update goes on, only the bar moves
            let Some(&(id, label)) = comps_anim.get(target_idx) else { drop(s); post(h); continue };
            if target_idx != cur_idx {
                for &(prev_id, _) in comps_anim.iter().take(target_idx) {
                    s.row_state.insert(prev_id, RowBadge::Updated);
                }
                cur_idx = target_idx;
            }
            s.row_state.insert(id, RowBadge::Updating);
            s.prog_label = tf!("Обновление: {label} ({} / {total})", "Updating: {label}  ({} / {total})", ar: "جارٍ التحديث: {label}  ({} / {total})", ja: "更新中: {label} ({} / {total})", pt: "Atualizando: {label} ({} / {total})", zh: "正在更新：{label} ({} / {total})", es: "Actualizando: {label} ({} / {total})", de: "Wird aktualisiert: {label} ({} / {total})", fr: "Mise à jour : {label} ({} / {total})", tr: "Güncelleniyor: {label} ({} / {total})", tw: "正在更新：{label} ({} / {total})", ko: "업데이트 중: {label} ({} / {total})", uk: "Оновлення: {label} ({} / {total})", pl: "Aktualizowanie: {label}  ({} / {total})", target_idx + 1);
            drop(s);
            post(h);
        }
    });

    thread::spawn(move || {
        let res = update::autoupdate(Some(&version));
        done_flag.store(true, Relaxed);
        let new_comps = i18n::install::installed_components();
        let stale = stale_components(&new_comps);
        let mut s = st.lock().unwrap();
        s.busy = false;
        s.components = new_comps;
        match res {
            Ok(m) => {
                s.has_error = false;
                s.latest = None;
                s.prog_pct = 100;
                s.prog_active = false;
                s.row_state.clear();
                apply_restart_state(&mut s, stale);
                if !s.restart_needed.is_empty() {
                    for &(id, _) in &s.components.clone() {
                        if !s.restart_needed.contains(id) {
                            s.row_state.insert(id, RowBadge::Updated);
                        }
                    }
                    s.status = restart_banner(s.restart_needed.len());
                } else {
                    for &(id, _) in &s.components.clone() {
                        s.row_state.insert(id, RowBadge::Updated);
                    }
                    s.status = if m.is_empty() { t!("Обновление завершено", "Update complete", ar: "اكتمل التحديث", ja: "更新が完了しました", pt: "Atualização concluída", zh: "更新完成", es: "Actualización completada", de: "Update abgeschlossen", fr: "Mise à jour terminée", tr: "Güncelleme tamamlandı", tw: "更新完成", ko: "업데이트 완료", uk: "Оновлення завершено", pl: "Aktualizacja zakończona").into() } else { m };
                }
            }
            Err(e) => {
                s.has_error = true;
                s.prog_active = false;
                for &(id, _) in &s.components.clone() {
                    s.row_state.insert(id, RowBadge::Failed);
                }
                s.status = i18n::install::friendly_update_error(&e);
            }
        }
        drop(s);
        post(h);
    });
}
