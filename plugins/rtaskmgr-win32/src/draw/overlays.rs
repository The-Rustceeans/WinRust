use crate::{app::*, data::*, ui::*};
use super::{SettingId, setting_on, setting_text};

impl App {
    pub fn draw_insights(&self, g: &G, ui: &Ui, d: &Data, lay: &Lay) {
        let th = g.th;
        let mut y = lay.body.t + g.px(16.0) - ui.scroll as i32;
        let w = (lay.body.w() - g.px(48.0)).min(g.px(900.0));
        g.clip(lay.body);
        for h in d.hints() {
            let th_h = g.wrap_h(&h, Font::Ui, w - g.px(32.0)) + g.px(24.0);
            let r = R::new(lay.body.l + g.px(24.0), y, lay.body.l + g.px(24.0) + w, y + th_h);
            g.round(r, g.px(6.0), Some(th.panel), Some(th.border));
            g.text_wrapped(R::new(r.l + g.px(16.0), r.t + g.px(12.0), r.r - g.px(16.0), r.b - g.px(12.0)), &h, Font::Ui, th.text);
            y += th_h + g.px(10.0);
        }
        g.unclip();
    }

    // ---------------- «Параметры» ----------------
    pub fn draw_settings(&self, g: &G, ui: &Ui, d: &Data, lay: &Lay) {
        let th = g.th;
        g.clip(lay.body);
        for (r, id) in &lay.setting_cards {
            g.round(*r, g.px(6.0), Some(th.panel), Some(th.border));
            let (title, mut desc) = setting_text(*id);
            let fixed = *id == SettingId::Theme && crate::ui::theme_fixed();
            if fixed { desc = crate::ui::theme_fixed_note().into(); }
            g.text(R::new(r.l + g.px(16.0), r.t + g.px(8.0), r.r - g.px(220.0), r.t + g.px(30.0)), title, Font::Semibold, th.text);
            g.text(R::new(r.l + g.px(16.0), r.t + g.px(30.0), r.r - g.px(220.0), r.b - g.px(6.0)), &desc, Font::Small, th.dim);
            let ctl = R::new(r.r - g.px(200.0), r.t, r.r - g.px(16.0), r.b);
            match id {
                SettingId::Theme => {
                    let seg = [t!("Светлая", "Light", ar: "فاتح", ja: "ライト", pt: "Claro", zh: "浅色", es: "Claro", de: "Hell", fr: "Clair", tr: "Açık", tw: "淺色", uk: "Світла", pl: "Jasny"), t!("Тёмная", "Dark", ar: "داكن", ja: "ダーク", pt: "Escuro", zh: "深色", es: "Oscuro", de: "Dunkel", fr: "Sombre", tr: "Koyu", tw: "深色", uk: "Темна", pl: "Ciemny"), t!("Системная", "System", ar: "النظام", ja: "システム", pt: "Sistema", zh: "系统", es: "Sistema", fr: "Système", tr: "Sistem", tw: "系統", uk: "Системна", pl: "Systemowy")];
                    let sw = ctl.w() / 3;
                    for (i, s) in seg.iter().enumerate() {
                        let sr = R::new(ctl.l + i as i32 * sw, r.t + g.px(14.0), ctl.l + (i as i32 + 1) * sw, r.b - g.px(14.0));
                        let on = !fixed && d.cfg.theme as usize == i;
                        g.round(sr, g.px(4.0), Some(if on { th.accent } else if fixed { th.panel } else { th.bg }), Some(th.border));
                        g.text_center(sr, s, Font::Small, if on { if th.dark { Rgb(0, 0, 0) } else { Rgb(255, 255, 255) } } else if fixed { th.dim } else { th.text });
                    }
                }
                _ => {
                    let on = setting_on(*id, d);
                    let enabled = !(*id == SettingId::Etw && !d.is_admin);
                    let t = R::new(ctl.r - g.px(44.0), r.t + r.h() / 2 - g.px(10.0), ctl.r, r.t + r.h() / 2 + g.px(10.0));
                    g.round(t, g.px(10.0), Some(if on { th.accent } else { th.bg }), Some(if on { th.accent } else { th.dim }));
                    let kn = g.px(7.0);
                    let cx = if on { t.r - g.px(11.0) } else { t.l + g.px(11.0) };
                    g.round(R::new(cx - kn, t.t + g.px(10.0) - kn, cx + kn, t.t + g.px(10.0) + kn), kn, Some(if on { if th.dark { Rgb(0, 0, 0) } else { Rgb(255, 255, 255) } } else { th.dim }), None);
                    if !enabled {
                        g.text_right(R::new(ctl.l, r.t, t.l - g.px(10.0), r.b), t!("нужен администратор", "administrator needed", ar: "يلزم المسؤول", ja: "管理者権限が必要です", pt: "requer administrador", zh: "需要管理员权限", es: "se necesita administrador", de: "Administrator erforderlich", fr: "droits d’administrateur requis", tr: "yönetici izni gerekiyor", tw: "需要系統管理員權限", uk: "потрібен адміністратор", pl: "wymagane uprawnienia administratora"), Font::Small, th.dim);
                    }
                }
            }
        }
        g.unclip();
        let _ = ui;
    }

    // ---------------- «Производительность» ----------------

    pub fn draw_run_dialog(&self, g: &G, ui: &Ui, lay: &Lay) {
        if !ui.run {
            return;
        }
        let th = g.th;
        let p = lay.run_panel;
        // затемняем рабочую область: окно читается как модальное
        g.fill(lay.body, th.bg.lerp(Rgb(0, 0, 0), if th.dark { 0.45 } else { 0.10 }));
        g.round(p, g.px(8.0), Some(th.panel), Some(th.dim.lerp(th.bg, 0.25)));
        g.text(R::new(p.l + g.px(24.0), p.t + g.px(16.0), p.r - g.px(24.0), p.t + g.px(42.0)), t!("Запустить новую задачу", "Run new task", ar: "تشغيل مهمة جديدة", ja: "新しいタスクの実行", pt: "Executar nova tarefa", zh: "运行新任务", es: "Ejecutar nueva tarea", de: "Neuen Task ausführen", fr: "Exécuter une nouvelle tâche", tr: "Yeni görev çalıştır", tw: "執行新工作", uk: "Запустити нове завдання", pl: "Uruchom nowe zadanie"), Font::Semibold, th.text);
        g.text_right(lay.run_label, t!("Открыть:", "Open:", ar: "فتح:", ja: "開く:", pt: "Abrir:", zh: "打开:", es: "Abrir:", tw: "開啟：", uk: "Відкрити:", fr: "Ouvrir :", de: "Öffnen:", tr: "Aç:", pl: "Otwórz:"), Font::Ui, th.text);
        // рамка поля ввода: сам контрол лежит поверх неё (place_run_input)
        g.round(lay.run_input, g.px(5.0), Some(th.bg), Some(th.border));
        let hint = R::new(lay.run_input.l, lay.run_input.b + g.px(6.0), p.r - g.px(24.0), lay.run_input.b + g.px(28.0));
        g.text(hint, t!("Имя программы, папки, документа или веб-адреса", "A program, folder, document or web address", ar: "برنامج أو مجلد أو مستند أو عنوان ويب", ja: "プログラム、フォルダー、ドキュメント、または Web アドレス", pt: "Um programa, pasta, documento ou endereço web", zh: "程序、文件夹、文档或网址", es: "Un programa, carpeta, documento o dirección web", tw: "程式、資料夾、檔案或網址", uk: "Ім'я програми, теки, документа або вебадреси", fr: "Un programme, un dossier, un document ou une adresse web", de: "Ein Programm, Ordner, Dokument oder eine Webadresse", tr: "Program, klasör, belge veya web adresi", pl: "Program, folder, dokument lub adres internetowy"), Font::Small, th.dim);
        let buttons = [
            (lay.run_ok, t!("ОК", "OK", ar: "موافق", ja: "OK", pt: "OK", zh: "确定", es: "Aceptar", tw: "確定", uk: "ОК", pl: "OK"), Hit::RunOk, true),
            (lay.run_cancel, t!("Отмена", "Cancel", ar: "إلغاء", ja: "キャンセル", pt: "Cancelar", zh: "取消", es: "Cancelar", de: "Abbrechen", fr: "Annuler", tr: "İptal", tw: "取消", uk: "Скасувати", pl: "Anuluj"), Hit::RunCancel, false),
            (lay.run_browse, t!("Обзор…", "Browse…", ar: "استعراض…", ja: "参照…", pt: "Procurar…", zh: "浏览…", es: "Examinar…", tw: "瀏覽…", uk: "Огляд…", fr: "Parcourir…", de: "Durchsuchen…", tr: "Gözat…", pl: "Przeglądaj…"), Hit::RunBrowse, false),
        ];
        for (r, label, hit, primary) in buttons {
            let hov = ui.hit == hit;
            if primary {
                g.round(r, g.px(5.0), Some(th.accent.lerp(if th.dark { Rgb(255, 255, 255) } else { Rgb(0, 0, 0) }, if hov { 0.18 } else { 0.0 })), None);
                g.text_center(r, label, Font::Ui, if th.dark { Rgb(0, 0, 0) } else { Rgb(255, 255, 255) });
            } else {
                g.round(r, g.px(5.0), Some(if hov { th.hover } else { th.panel }), Some(th.border));
                g.text_center(r, label, Font::Ui, th.text);
            }
        }
    }

    pub fn draw_overlay(&self, g: &G, ui: &Ui, client: R) {
        let th = g.th;
        if let Some((text, (mx, my))) = &ui.tip {
            let w = (g.text_w(text, Font::Small) + g.px(26.0)).min(g.px(430.0));
            let h = g.wrap_h(text, Font::Small, w - g.px(24.0)) + g.px(20.0);
            let mut x = mx + g.px(14.0);
            let mut y = my + g.px(20.0);
            if x + w > client.r {
                x = client.r - w - g.px(6.0);
            }
            if y + h > client.b {
                y = my - h - g.px(8.0);
            }
            let r = R::new(x, y, x + w, y + h);
            g.round(r, g.px(6.0), Some(th.panel), Some(th.dim.lerp(th.bg, 0.4)));
            g.text_wrapped(R::new(r.l + g.px(12.0), r.t + g.px(8.0), r.r - g.px(12.0), r.b - g.px(8.0)), text, Font::Small, th.text);
        }
        if let Some((msg, _)) = &ui.toast {
            let tw = g.text_w(msg, Font::Ui).min(client.w() - g.px(160.0)) + g.px(40.0);
            let r = R::new(client.l + (client.w() - tw) / 2 + g.px(20.0), client.b - g.px(60.0), client.l + (client.w() + tw) / 2 + g.px(20.0), client.b - g.px(20.0));
            g.round(r, g.px(6.0), Some(th.panel), Some(th.dim.lerp(th.bg, 0.5)));
            g.text_center(r.inset(g.px(8.0)), msg, Font::Ui, th.text);
        }
    }
}

