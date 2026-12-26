// Desktop icon recovery. Independent of the roaming settings; the file-operation undo stack can apply a snapshot
// for Ctrl+Z / Ctrl+Y and records explicit layout actions through callers.
mod store;

pub use store::Store;
use store::{atomic, bad, read, validate, CopyPoint};
#[cfg(test)]
use store::unique;
use super::*;
use std::io;

const FIRST: i32 = 1000;
const SAVE: i32 = 90;
const UNDO: i32 = 91;

fn report(h: HWND, error: io::Error) {
    warn(h, &format!("{}\n{error}", t!("Не удалось сохранить или восстановить расположение значков.", "Could not save or restore the icon layout.", ar: "تعذر حفظ تخطيط الرموز أو استعادته.", tw: "無法儲存或還原圖示版面配置。", zh: "无法保存或恢复图标布局。", es: "No se pudo guardar o restaurar la disposición de los iconos.", uk: "Не вдалося зберегти або відновити розташування значків.", fr: "Impossible d’enregistrer ou de restaurer la disposition des icônes.", de: "Die Symbolanordnung konnte nicht gespeichert oder wiederhergestellt werden.", tr: "Simge düzeni kaydedilemedi veya geri yüklenemedi.", it: "Impossibile salvare o ripristinare la disposizione delle icone.")));
}

pub fn on_first_fill(list: HWND) {
    static SEEN: AtomicBool = AtomicBool::new(false);
    if SEEN.swap(true, Relaxed) { return; }
    let result = Store::local().and_then(|s| {
        // An update or crash that lost the live file gets the last saved arrangement back instead of a fresh auto grid.
        s.restore_backup()?;
        if let Some(raw) = read(&s.live)? {
            if let Some(text) = std::str::from_utf8(&raw).ok().filter(|t| validate(t).is_ok()) {
                s.remember(text)?;
                // a layout edited by hand (or restored from an older backup) becomes the update-safe copy too
                atomic(&s.backup(), &raw)?;
            }
        }
        Ok(())
    });
    if let Err(e) = result { report(unsafe { GetParent(list) }, e); }
}

pub fn persist(list: HWND, text: &str) {
    static REPORTED: AtomicBool = AtomicBool::new(false);
    match Store::local().and_then(|s| s.persist(text)) {
        Ok(()) => REPORTED.store(false, Relaxed),
        Err(e) if !REPORTED.swap(true, Relaxed) => report(unsafe { GetParent(list) }, e),
        Err(_) => {}
    }
}

/// Apply a layout snapshot from Ctrl+Z / Ctrl+Y. Unlike the menu restore, this is not a new manual restore point:
/// it keeps the automatic history up to date and refreshes the live desktop list.
pub fn apply_snapshot(text: &str) -> Result<(), String> {
    let list = ST.with_borrow(|st| st.list);
    Store::local().and_then(|s| s.persist(text))
        .map_err(|e| format!("{}\n{e}", t!("Не удалось сохранить или восстановить расположение значков.", "Could not save or restore the icon layout.", ar: "تعذر حفظ تخطيط الرموز أو استعادته.", tw: "無法儲存或還原圖示版面配置。", zh: "无法保存或恢复图标布局。", es: "No se pudo guardar ni restaurar la disposición de los iconos.", uk: "Не вдалося зберегти або відновити розташування значків.", fr: "Impossible d’enregistrer ou de restaurer la disposition des icônes.", de: "Die Symbolanordnung konnte nicht gespeichert oder wiederhergestellt werden.", tr: "Simge düzeni kaydedilemedi veya geri yüklenemedi.", it: "Impossibile salvare o ripristinare la disposizione delle icone.")))?;
    if !list.is_null() { desk::relayout(list); }
    Ok(())
}

pub(super) fn rename_position(h: HWND, old: &str, new: &str) {
    if let Err(e) = Store::local().and_then(|s| s.rename_position(old, new)) { report(h, e); }
}

/// The icons of a batch rename keep their cells: one new layout for all of them.
pub(super) fn rename_positions(h: HWND, names: &[(String, String)]) {
    if names.is_empty() { return; }
    if let Err(e) = Store::local().and_then(|s| s.rename_positions(names)) { report(h, e); }
}

pub(super) fn add_positions(list: HWND, entries: &[(String, (i32, i32))], stale: Option<&str>) {
    if let Err(e) = Store::local().and_then(|s| s.add_positions(entries, stale)) { report(unsafe { GetParent(list) }, e); }
}

pub fn before_arrange(h: HWND) -> bool {
    if let Err(e) = Store::local().and_then(|s| s.arrange()) { report(h, e); return false; }
    true
}

#[derive(Default)]
pub struct Menu { choices: Vec<CopyPoint>, undo: Option<CopyPoint> }
impl Menu {
    // Bind commands to the exact copies shown. The desktop can refresh during TrackPopupMenu.
    pub unsafe fn append(&mut self, parent: HMENU, store: io::Result<Store>) {
        unsafe {
            let m = CreatePopupMenu();
            menu::item(m, SAVE as usize, "\u{E74E}", t!("Сохранить расположение", "Save layout", ar: "حفظ التخطيط", tw: "儲存版面配置", zh: "保存当前布局", es: "Guardar disposición", uk: "Зберегти розташування", fr: "Enregistrer la disposition", de: "Anordnung speichern", tr: "Düzeni kaydet", it: "Salva disposizione"), false);
            let mut failed = true;
            if let Ok(s) = store {
                self.undo = read(&s.undo()).ok().flatten().and_then(|v| CopyPoint::decode(&v).ok());
                if let (Ok(manual), Ok(auto)) = (s.saved(), s.history()) {
                    failed = false;
                    for (title, items) in [(t!("Восстановить сохранённое", "Restore saved layout", ar: "استعادة التخطيط المحفوظ", tw: "還原已儲存的版面配置", zh: "恢复已保存的布局", es: "Restaurar disposición guardada", uk: "Відновити збережене", fr: "Restaurer une disposition enregistrée", de: "Gespeicherte Anordnung wiederherstellen", tr: "Kayıtlı düzeni geri yükle", it: "Ripristina la disposizione salvata"), manual),
                                           (t!("Восстановить автоматическую копию", "Restore automatic backup", ar: "استعادة النسخة الاحتياطية التلقائية", tw: "還原自動備份", zh: "恢复自动备份", es: "Restaurar copia de seguridad automática", uk: "Відновити автоматичну копію", fr: "Restaurer une sauvegarde automatique", de: "Automatische Sicherung wiederherstellen", tr: "Otomatik yedeği geri yükle", it: "Ripristina il backup automatico"), auto)] {
                        if items.is_empty() { menu::item_off(m, 0, "\u{E8B5}", title); continue; }
                        let sub = CreatePopupMenu();
                        for p in items {
                            let label = format!("{}   ({})", p.date, p.count);
                            menu::item(sub, FIRST as usize + self.choices.len(), "\u{E8B5}", &label, false);
                            self.choices.push(p);
                        }
                        menu::submenu(m, "\u{E8B5}", title, sub);
                    }
                }
            }
            if failed { menu::item_off(m, 0, "", t!("История недоступна", "History unavailable", ar: "المحفوظات غير متوفرة", tw: "無法取得歷史記錄", zh: "布局历史记录不可用", es: "Historial no disponible", uk: "Історія недоступна", fr: "Historique indisponible", de: "Verlauf nicht verfügbar", tr: "Geçmiş kullanılamıyor", it: "Cronologia non disponibile")); }
            let title = t!("Отменить восстановление", "Undo restore", ar: "التراجع عن الاستعادة", tw: "復原還原動作", zh: "撤销恢复", es: "Deshacer restauración", uk: "Скасувати відновлення", fr: "Annuler la restauration", de: "Wiederherstellung rückgängig machen", tr: "Geri yüklemeyi geri al", it: "Annulla ripristino");
            if self.undo.is_some() { menu::item(m, UNDO as usize, "\u{E7A7}", title, false); }
            else { menu::item_off(m, UNDO as usize, "\u{E7A7}", title); }
            menu::submenu(parent, "\u{E8A9}", t!("Расположение значков", "Icon layout", ar: "تخطيط الرموز", tw: "圖示版面配置", zh: "图标布局", es: "Disposición de iconos", uk: "Розташування значків", fr: "Disposition des icônes", de: "Symbolanordnung", tr: "Simge düzeni", it: "Disposizione delle icone"), m);
        }
    }

    pub fn run(&self, h: HWND, id: i32) {
        let list = ST.with_borrow(|st| st.list);
        let (visible, names) = desk::snapshot(list);
        let before = visible.clone();
        let result = Store::local().and_then(|s| {
            if id == SAVE {
                // A manual save follows the visible desktop except when this is a temporary fit.
                let current = if desk::temporary_fit(list, &names) { s.current()?.unwrap_or(visible) } else { visible };
                return s.manual(&current);
            }
            let p = if id == UNDO { self.undo.as_ref() } else { self.choices.get((id - FIRST) as usize) };
            s.restore(p.ok_or_else(bad)?, &visible, &names)
        });
        match result {
            Err(e) => report(h, e),
            Ok(()) if id == SAVE => unsafe {
                MessageBoxW(h, w(t!("Расположение значков сохранено.", "Icon layout saved.", ar: "حُفظ تخطيط الرموز.", tw: "已儲存圖示版面配置。", zh: "图标布局已保存。", es: "Disposición de iconos guardada.", uk: "Розташування значків збережено.", fr: "Disposition des icônes enregistrée.", de: "Symbolanordnung gespeichert.", tr: "Simge düzeni kaydedildi.", it: "Disposizione delle icone salvata.")).as_ptr(),
                    w("WinRust Explorer").as_ptr(), MB_OK | MB_ICONINFORMATION);
            },
            Ok(()) => {
                desk::relayout(list);
                if let Err(e) = Store::local().and_then(|s| {
                    if let Some(data) = s.current()? { s.remember(&data)?; }
                    Ok(())
                }) { report(h, e); }
                let after = desk::snapshot(list).0;
                if !before.is_empty() && !after.is_empty() {
                    super::undo::record_layout(before, after);
                }
            }
        }
    }
}


#[cfg(test)]
mod tests {
    use super::*;
    const A: &str = "-200\t300\t\u{3b1}\n0\t0\tB\n";
    const B: &str = "100\t0\tB\n0\t100\t\u{3b1}\n";
    fn names() -> Vec<String> { vec!["B".into(), "\u{3b1}".into()] }
    fn isolated(test: impl FnOnce(&Store)) {
        let dir = env::temp_dir().join(format!("layout-test-{}", unique()));
        fs::create_dir(&dir).unwrap();
        let store = Store { live: dir.join("roaming").join("desktop-icons.txt"), root: dir.join("local") };
        test(&store);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_renamed_icon_keeps_its_saved_cell() {
        isolated(|s| {
            let (from, to) = (s.root.with_file_name("Name.txt"), s.root.with_file_name("name.txt"));
            let (old, new) = (from.to_str().unwrap(), to.to_str().unwrap());
            let before = format!("#cell\t100\t100\n-200\t300\t{old}\n0\t100\tother\n");
            let after = before.replace(old, new);
            s.persist(&before).unwrap();
            fs::write(&from, b"original").unwrap();
            let (_held, id) = desk::rename_entry(&from).unwrap();
            fs::rename(&from, &to).unwrap();
            assert!(desk::rename_entry(&to).is_some_and(|(_, candidate)| candidate == id));
            s.rename_position(old, new).unwrap();
            assert_eq!(s.current().unwrap().as_deref(), Some(after.as_str()));
            s.rename_position(new, "other").unwrap(); // the file "other" was deleted: its old cell goes, not ours
            assert_eq!(s.current().unwrap().as_deref(), Some("#cell\t100\t100\n-200\t300\tother\n"));
            s.persist(&after).unwrap();
            fs::rename(&to, &from).unwrap();
            assert!(desk::rename_entry(&from).is_some_and(|(_, candidate)| candidate == id));
            s.rename_position(new, old).unwrap(); // undo moves the same cell back
            assert_eq!(s.current().unwrap().as_deref(), Some(before.as_str()));
            fs::rename(&from, from.with_file_name("moved.txt")).unwrap();
            fs::write(&to, b"replacement").unwrap();
            assert!(desk::rename_entry(&to).is_some_and(|(_, candidate)| candidate != id));
        });
    }

    #[test]
    fn icons_renamed_together_keep_their_cells_even_when_they_swap_names() {
        isolated(|s| {
            s.rename_positions(&[("a".into(), "b".into())]).unwrap(); // no saved layout: nothing to do
            s.persist("#cell\t100\t100\n0\t0\ta\n0\t100\tb\n0\t200\tgone\n0\t300\tother\n0\t400\tc\n").unwrap();
            let names = [("a", "b"), ("b", "a"), ("c", "gone"), ("new", "newer")].map(|(old, new)| (old.to_string(), new.to_string()));
            s.rename_positions(&names).unwrap();
            assert_eq!(s.current().unwrap().as_deref(), Some("#cell\t100\t100\n0\t0\tb\n0\t100\ta\n0\t300\tother\n0\t400\tgone\n"));
        });
    }

    #[test]
    fn adding_new_positions_preserves_offscreen_entries_and_supports_rename() {
        isolated(|s| {
            let initial = "-2000\t300\tOffScreen\n0\t0\tKeep\n";
            s.persist(initial).unwrap();
            s.add_positions(&[("New folder".into(), (200, 180)), ("Keep".into(), (400, 400)), ("Collide".into(), (0, 0))], None).unwrap();
            assert_eq!(s.current().unwrap().as_deref(), Some("-2000\t300\tOffScreen\n0\t0\tKeep\n200\t180\tNew folder\n"));
            s.rename_position("New folder", "Notes").unwrap();
            assert_eq!(s.current().unwrap().as_deref(), Some("-2000\t300\tOffScreen\n0\t0\tKeep\n200\t180\tNotes\n"));
            // a new "Notes" after the first one was deleted
            s.add_positions(&[("Notes".into(), (300, 90))], Some("Notes")).unwrap();
            assert_eq!(s.current().unwrap().as_deref(), Some("-2000\t300\tOffScreen\n0\t0\tKeep\n300\t90\tNotes\n"));
        });
    }

    #[test]
    fn reads_old_and_headered_layouts_but_restores_native_rows() {
        isolated(|s| {
            let rows = "-100\t0\tname\twith tab\n0\t100\tB\n";
            let headered = format!("#cell\t100\t100\n{rows}");
            for text in [rows, headered.as_str()] {
                assert_eq!(validate(text).unwrap().1["name\twith tab"], (-100, 0));
                assert!(validate(text.trim_end()).is_err());
                s.persist(A).unwrap();
                s.restore(&CopyPoint::new(0, text).unwrap(), A, &names()).unwrap();
                assert_eq!(fs::read_to_string(&s.live).unwrap(), rows);
            }
            s.arrange().unwrap();
            assert_eq!(s.history().unwrap()[0].data, rows);
        });
    }

    #[test]
    fn ring_is_bounded_and_manual_saves_survive() {
        isolated(|s| {
            s.persist(A).unwrap();
            s.manual(A).unwrap();
            s.manual(A).unwrap();
            s.remember("0\t0\tB\n-200\t300\t\u{3b1}\n").unwrap();
            assert_eq!(s.history().unwrap().len(), 1);
            for i in 1..=25 { s.persist(&format!("{i}\t0\tB\n")).unwrap(); }
            let history = s.history().unwrap();
            assert_eq!(history.len(), 20);
            for (i,p) in history.iter().enumerate() {
                assert_eq!(p.data, format!("{}\t0\tB\n",25-i));
            }
            assert_eq!(s.saved().unwrap().len(), 2);
            assert_eq!(s.saved().unwrap()[0].data,A);
        });
    }

    #[test]
    fn reset_restart_restore_and_undo() {
        isolated(|s| {
            s.persist(A).unwrap();
            s.manual(A).unwrap();
            s.arrange().unwrap();
            assert!(!s.live.exists());
            let reopened = Store { live: s.live.clone(), root: s.root.clone() };
            reopened.persist(B).unwrap();
            let saved = reopened.saved().unwrap().pop().unwrap();
            reopened.restore(&saved,B,&names()).unwrap();
            assert_eq!(fs::read_to_string(&s.live).unwrap(),A);
            let undo = CopyPoint::decode(&fs::read(s.undo()).unwrap()).unwrap();
            assert_eq!(undo.data,B);
            reopened.restore(&undo,A,&names()).unwrap();
            assert_eq!(fs::read_to_string(&s.live).unwrap(),B);
            assert_eq!(CopyPoint::decode(&fs::read(s.undo()).unwrap()).unwrap().data,A);
            assert!(s.restore(&saved,B,&["missing".into()]).is_err());
            assert_eq!(fs::read_to_string(&s.live).unwrap(),B);
        });
    }

    #[test]
    fn malformed_snapshots_cannot_replace_the_live_layout() {
        isolated(|s| {
            s.persist(A).unwrap();
            for text in ["", "#cell\t112\t146\n", "#cell\t1\t1\n0\t0\tB\n", "#cell\t112\t146\n0\t0\tB",
                "#cell\t112\t146\n0\t0\tB\n1\t2\tB\n", "#cell\t112\t146\n0\t0\tA\n0\t0\tB\n",
                "#cell\t112\t146\n0\t0\tB\nbroken\n"] {
                assert!(s.persist(text).is_err());
                assert!(s.manual(text).is_err());
                assert_eq!(fs::read_to_string(&s.live).unwrap(),A);
            }
            let file = s.slot(0);
            let mut raw = fs::read(&file).unwrap();
            raw.truncate(raw.len()-4);
            fs::write(file, raw).unwrap();
            assert!(s.history().unwrap().is_empty());
            s.persist(B).unwrap();
            assert_eq!(s.history().unwrap()[0].data,B);
            fs::write(&s.live, [0xff, 0x02]).unwrap();
            s.restore(&s.history().unwrap()[1], B, &names()).unwrap();
            assert_eq!(fs::read_to_string(&s.live).unwrap(),A);
            assert!(fs::read_dir(&s.root).unwrap().flatten().any(|e| fs::read(e.path()).unwrap() == [0xff, 0x02]));
        });
    }

    #[test]
    fn interrupted_replace_keeps_previous_undo_and_live() {
        use std::os::windows::fs::OpenOptionsExt;
        isolated(|s| {
            s.persist(A).unwrap();
            let b = CopyPoint::new(0,B).unwrap();
            s.restore(&b,A,&names()).unwrap();
            let undo = fs::read(s.undo()).unwrap();
            let lock = fs::OpenOptions::new().read(true).share_mode(1).open(&s.live).unwrap();
            assert!(s.restore(&CopyPoint::new(0,A).unwrap(),B,&names()).is_err());
            assert_eq!(fs::read(&s.live).unwrap(), B.as_bytes());
            assert_eq!(fs::read(s.undo()).unwrap(),undo);
            assert_eq!(s.history().unwrap().first().unwrap().data, B);
            drop(lock);
            s.restore(&CopyPoint::new(0,A).unwrap(),B,&names()).unwrap();
            assert_eq!(fs::read_to_string(&s.live).unwrap(),A);
        });
    }

    #[test]
    fn native_menu_ids_bind_to_the_selected_version() {
        isolated(|s| unsafe {
            s.persist(A).unwrap();
            s.manual(A).unwrap();
            s.persist(B).unwrap();
            let mut menu = Menu::default();
            let root = CreatePopupMenu();
            menu.append(root,Ok(Store { live: s.live.clone(), root: s.root.clone() }));
            let m = GetSubMenu(root,0);
            assert_eq!(GetMenuItemCount(m),4);
            assert_eq!(GetMenuItemID(m,0), SAVE as u32);
            assert_eq!(GetMenuItemID(GetSubMenu(m,1),0),FIRST as u32);
            assert_eq!(GetMenuItemID(GetSubMenu(m,2),0),FIRST as u32+1);
            assert_ne!(GetMenuState(m,UNDO as u32,MF_BYCOMMAND) & MF_DISABLED,0);
            assert_eq!(menu.choices[0].data,A);
            assert_eq!(menu.choices[1].data,B);
            assert_eq!(menu.choices[2].data,A);
            DestroyMenu(root);
        });
    }

    #[test]
    fn backup_restores_the_layout_when_the_live_file_is_lost_or_damaged() {
        isolated(|s| {
            s.persist(A).unwrap();
            assert_eq!(fs::read_to_string(s.backup()).unwrap(), A);
            fs::remove_file(&s.live).unwrap();
            assert!(s.restore_backup().unwrap());
            assert_eq!(fs::read_to_string(&s.live).unwrap(), A);
            fs::write(&s.live, b"not a layout\n").unwrap();
            assert!(s.restore_backup().unwrap());
            assert_eq!(fs::read_to_string(&s.live).unwrap(), A);
            s.persist(B).unwrap();
            assert_eq!(fs::read_to_string(s.backup()).unwrap(), B);
            // "arrange" is the user's own reset: neither file may bring the old layout back
            s.arrange().unwrap();
            assert!(!s.backup().exists());
            assert!(!s.restore_backup().unwrap());
            assert!(!s.live.exists());
        });
    }
}
