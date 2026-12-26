use super::{layout::*, paint::restart_banner, workers::*};
use crate::*;
use i18n::install::stale_components;
use std::sync::{Arc, Mutex};

pub(super) fn spawn_restart(hwnd: HWND, st: Arc<Mutex<State>>, all: bool) {
    #[cfg(debug_assertions)]
    let is_demo = st.lock().unwrap().demo;
    let targets = {
        let mut s = st.lock().unwrap();
        if s.busy || s.restart_needed.is_empty() {
            return;
        }
        let targets: Vec<(&'static str, &'static str)> = s
            .components
            .iter()
            .copied()
            .filter(|(id, _)| s.restart_needed.contains(id) && (all || s.restart_checked.contains(id)))
            .collect();
        if targets.is_empty() {
            return;
        }
        s.busy = true;
        s.has_error = false;
        s.prog_active = true;
        s.prog_pct = 10;
        s.prog_label = t!("Перезапуск приложений…", "Restarting apps…", ar: "جارٍ إعادة تشغيل التطبيقات…", ja: "アプリを再起動中…", pt: "Reiniciando apps…", zh: "正在重启应用…", es: "Reiniciando aplicaciones…", de: "Apps werden neu gestartet…", fr: "Redémarrage des applications…", tr: "Uygulamalar yeniden başlatılıyor…", tw: "正在重新啟動應用程式…", ko: "앱 다시 시작 중…", uk: "Перезапуск програм…", pl: "Ponowne uruchamianie aplikacji…").into();
        s.status = s.prog_label.clone();
        for &(id, _) in &targets {
            s.row_state.insert(id, RowBadge::Waiting);
        }
        targets
    };
    let h = hwnd as isize;
    post(h);

    thread::spawn(move || {
        let total = targets.len().max(1);
        #[cfg(debug_assertions)]
        if is_demo {
            for (idx, &(id, label)) in targets.iter().enumerate() {
                {
                    let mut s = st.lock().unwrap();
                    s.row_state.insert(id, RowBadge::Updating);
                    s.prog_label = tf!("Перезапуск: {label} ({} / {total})", "Restarting: {label}  ({} / {total})", ar: "جارٍ إعادة التشغيل: {label}  ({} / {total})", ja: "再起動中: {label} ({} / {total})", pt: "Reiniciando: {label} ({} / {total})", zh: "正在重启：{label} ({} / {total})", es: "Reiniciando: {label} ({} / {total})", de: "Wird neu gestartet: {label} ({} / {total})", fr: "Redémarrage : {label} ({} / {total})", tr: "Yeniden başlatılıyor: {label} ({} / {total})", tw: "正在重新啟動：{label} ({} / {total})", ko: "다시 시작 중: {label} ({} / {total})", uk: "Перезапуск: {label} ({} / {total})", pl: "Ponowne uruchamianie: {label}  ({} / {total})", idx + 1);
                    s.prog_pct = (((idx * 100) + 50) / total).min(99) as u8;
                }
                post(h);
                thread::sleep(std::time::Duration::from_millis(260));
                let mut s = st.lock().unwrap();
                s.restart_needed.remove(id);
                s.restart_checked.remove(id);
                s.row_state.insert(id, RowBadge::Restarted);
                s.prog_pct = (((idx + 1) * 100) / total) as u8;
                drop(s);
                post(h);
            }
            let mut s = st.lock().unwrap();
            s.busy = false;
            s.prog_active = false;
            s.status = if s.restart_needed.is_empty() {
                t!("Демо: все обновлённые приложения перезапущены.", "Demo: all updated apps restarted.", ar: "عرض تجريبي: أُعيد تشغيل كل التطبيقات المحدّثة.", tw: "示範：所有已更新的應用程式均已重新啟動。", uk: "Демо: усі оновлені програми перезапущено.", es: "Demostración: todas las aplicaciones actualizadas se reiniciaron.", pl: "Demo: ponownie uruchomiono wszystkie zaktualizowane aplikacje.").into()
            } else {
                restart_banner(s.restart_needed.len())
            };
            drop(s);
            post(h);
            return;
        }

        let mut errs: Vec<String> = vec![];
        for (idx, &(id, label)) in targets.iter().enumerate() {
            {
                let mut s = st.lock().unwrap();
                s.row_state.insert(id, RowBadge::Updating);
                s.prog_label = tf!("Перезапуск: {label} ({} / {total})", "Restarting: {label}  ({} / {total})", ar: "جارٍ إعادة التشغيل: {label}  ({} / {total})", ja: "再起動中: {label} ({} / {total})", pt: "Reiniciando: {label} ({} / {total})", zh: "正在重启：{label} ({} / {total})", es: "Reiniciando: {label} ({} / {total})", de: "Wird neu gestartet: {label} ({} / {total})", fr: "Redémarrage : {label} ({} / {total})", tr: "Yeniden başlatılıyor: {label} ({} / {total})", tw: "正在重新啟動：{label} ({} / {total})", ko: "다시 시작 중: {label} ({} / {total})", uk: "Перезапуск: {label} ({} / {total})", pl: "Ponowne uruchamianie: {label}  ({} / {total})", idx + 1);
                s.prog_pct = (((idx * 100) + 50) / total).min(99) as u8;
            }
            post(h);
            if let Err(e) = restart_component(id) {
                errs.push(format!("{id}: {e}"));
            }
        }
        thread::sleep(std::time::Duration::from_millis(300));
        let comps = i18n::install::installed_components();
        let remaining = stale_components(&comps);
        let mut s = st.lock().unwrap();
        s.busy = false;
        s.prog_active = false;
        s.components = comps;
        for &(id, _) in &targets {
            if !remaining.contains(id) {
                s.row_state.insert(id, RowBadge::Restarted);
            } else {
                s.row_state.remove(id);
            }
        }
        apply_restart_state(&mut s, remaining);
        if !errs.is_empty() {
            s.has_error = true;
            s.status = errs.join("; ");
        } else if !s.restart_needed.is_empty() {
            s.has_error = false;
            s.status = restart_banner(s.restart_needed.len());
        } else {
            s.has_error = false;
            s.status = tf!(
                "Готово — все обновлённые приложения перезапущены ({}).",
                "Done — all updated apps restarted and are now running {}.", ar: "تم — أُعيد تشغيل كل التطبيقات المحدّثة وهي تعمل الآن {}.",
                ja: "完了 — 更新されたアプリをすべて再起動しました ({})。",
                pt: "Concluído — todos os apps atualizados foram reiniciados ({}).",
                zh: "完成 — 所有已更新的应用已重启 ({})。",
                es: "Listo — todas las aplicaciones actualizadas se reiniciaron ({}).",
                de: "Fertig — alle aktualisierten Apps wurden neu gestartet ({}).",
                fr: "Terminé — toutes les applications mises à jour ont redémarré ({}).",
                tr: "Tamamlandı — güncellenen tüm uygulamalar yeniden başlatıldı ({}).",
                tw: "完成 — 所有已更新的應用程式均已重新啟動 ({})。",
                ko: "완료 — 업데이트된 모든 앱을 다시 시작했습니다 ({}).", uk: "Готово — усі оновлені програми перезапущено ({}).", pl: "Gotowe — wszystkie zaktualizowane aplikacje uruchomiono ponownie i działają w wersji {}.",
                update::tracked_version()
            );
        }
        drop(s);
        post(h);
    });
}
