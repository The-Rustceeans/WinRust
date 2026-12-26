//! The table header as in Windows' Task Manager: right-click picks the columns, dragging a header moves its column.
use super::*;

/// A pressed column header: a click sorts, a drag moves the column.
#[derive(Clone, Copy)]
pub struct HeadDrag {
    page: Page,
    /// The number of the header among the shown ones.
    at: usize,
    x0: i32,
    moving: bool,
}

impl App {
    /// The page's columns in their order, the hidden ones too.
    fn col_order(&self, page: Page) -> order::Order {
        order::whole(self.data.borrow().cfg.cols.get(&(page as usize)), columns(page).len())
    }

    fn set_col_order(&self, page: Page, o: Option<order::Order>) {
        {
            let mut d = self.data.borrow_mut();
            match o {
                Some(o) => {
                    d.cfg.cols.insert(page as usize, o);
                }
                None => {
                    d.cfg.cols.remove(&(page as usize));
                    d.cfg.colw.remove(&(page as usize));
                }
            }
        }
        self.save_settings();
        self.invalidate();
    }

    /// The header's menu; the first column (the name) cannot be hidden, so it is not listed.
    pub(super) fn header_menu(&self) -> Vec<MI> {
        let page = self.ui.borrow().page;
        let shown = order::shown(&self.col_order(page));
        let mut v: Vec<MI> = columns(page).iter().enumerate().skip(1).map(|(i, c)| MI::Check(c.title, Act::ToggleCol(i), shown.contains(&i))).collect();
        v.push(MI::Sep);
        v.push(MI::Item(t!("Вернуть колонки по умолчанию", "Reset columns", ar: "إعادة تعيين الأعمدة", ja: "列を既定に戻す", pt: "Restaurar colunas", zh: "恢复默认列", es: "Restablecer columnas", de: "Spalten zurücksetzen", fr: "Réinitialiser les colonnes", tr: "Sütunları sıfırla", tw: "重設欄位", cs: "Obnovit sloupce", ko: "열 초기화", uk: "Скинути стовпці", pl: "Przywróć domyślne kolumny"), Act::ResetCols));
        v
    }

    pub(super) fn toggle_col(&self, col: usize) {
        let page = self.ui.borrow().page;
        let mut o = self.col_order(page);
        order::toggle(&mut o, col);
        // sorted by a column that is gone, the list would look unsorted: go back to the name
        let unsort = !order::shown(&o).contains(&self.ui.borrow().sort_of(page).0);
        if unsort {
            self.sort_by(page, (0, false));
        }
        self.set_col_order(page, Some(o));
    }

    pub(super) fn reset_cols(&self) {
        let page = self.ui.borrow().page;
        self.set_col_order(page, None);
    }

    fn sort_by(&self, page: Page, by: (usize, bool)) {
        {
            let mut ui = self.ui.borrow_mut();
            ui.sorts.insert(page, by);
            // an explicit sort click must apply at once, even though the pointer is in the header
            ui.hold = None;
            ui.rows.clear();
        }
        self.rebuild();
    }

    /// A click on the shown header number `at`: sorts by it, a second click turns the order around.
    fn sort_click(&self, page: Page, at: usize) {
        let by = {
            let ui = self.ui.borrow();
            let Some(i) = ui.lay.as_ref().and_then(|l| l.cols.get(at).copied()) else { return };
            let Some(c) = columns(page).get(i).copied() else { return };
            let cur = ui.sort_of(page);
            (i, if cur.0 == i { !cur.1 } else { c.align == Align::Right || c.metric.is_some() })
        };
        self.sort_by(page, by);
    }

    pub(super) fn head_down(&self, at: usize, x: i32) {
        let mut ui = self.ui.borrow_mut();
        ui.head_drag = Some(HeadDrag { page: ui.page, at, x0: x, moving: false });
    }

    /// True while a header is pressed: the pointer then does nothing else.
    pub(super) fn head_move(&self, ui: &mut Ui, x: i32) -> bool {
        let Some(h) = ui.head_drag.as_mut() else { return false };
        h.moving |= (x - h.x0).abs() > (6.0 * self.scale) as i32;
        ui.hit = Hit::Header(h.at);
        true
    }

    /// The button went up over the header drag `h`: a click sorts, a drag drops the column.
    pub(super) fn head_up(&self, h: HeadDrag) {
        let (page, gap) = {
            let ui = self.ui.borrow();
            (ui.page, ui.lay.as_ref().and_then(|l| order::drop_gap(&l.col_x, h.at, ui.mouse.0)))
        };
        if page != h.page {
            return; // the page changed under the pressed button
        }
        if !h.moving {
            self.sort_click(page, h.at);
        } else if let Some(gap) = gap {
            let mut o = self.col_order(page);
            order::move_to(&mut o, h.at, gap);
            self.set_col_order(page, Some(o));
        }
    }

    /// The mouse was taken away in the middle of a drag (Alt+Tab, a message box): a moved column stays where it was, a
    /// width or the scroll bar stays as it is now. The button goes up elsewhere, so nobody else ends the drag.
    pub fn on_capture_lost(&self) {
        let (any, resized) = {
            let Ok(mut ui) = self.ui.try_borrow_mut() else { return };
            let resized = ui.col_drag.take().is_some();
            (ui.head_drag.take().is_some() | ui.drag.take().is_some() | resized, resized)
        };
        if resized {
            self.save_settings();
        }
        if any {
            self.invalidate();
        }
    }

    /// The border where the dragged column would land; None while it would stay.
    pub fn drop_line(&self, ui: &Ui, lay: &Lay) -> Option<i32> {
        let h = ui.head_drag.filter(|h| h.moving && h.page == ui.page)?;
        lay.col_x.get(order::drop_gap(&lay.col_x, h.at, ui.mouse.0)?).copied()
    }
}
