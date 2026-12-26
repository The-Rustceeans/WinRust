//! A tab closed with the middle button, and tabs opened again after they were closed.
use super::{state::{CUR, DOCS}, tabs::{close_tab, open, switch}};
use crate::gui::*;
use std::{cell::RefCell, path::PathBuf};

thread_local!(static CLOSED: RefCell<Vec<PathBuf>> = const { RefCell::new(Vec::new()) }); // files of closed tabs, the last one at the end

/// The tab of `path` was closed.
pub(super) fn keep(path: PathBuf) {
    CLOSED.with_borrow_mut(|c| c.push(path));
}

/// Opens the file of the tab closed last; files that are gone by now are passed over.
pub(super) fn reopen() {
    if let Some(p) = CLOSED.with_borrow_mut(last_there) {
        open(p);
    }
}

fn last_there(closed: &mut Vec<PathBuf>) -> Option<PathBuf> {
    std::iter::from_fn(|| closed.pop()).find(|p| p.is_file())
}

/// A tab's button, or anything else in the window, was pressed with the middle button at `lp`: tells which tab it was.
pub(super) fn tab_under(h: HWND, lp: LPARAM) -> Option<isize> {
    let at = POINT { x: lp as i16 as i32, y: (lp >> 16) as i16 as i32 };
    let hit = unsafe { ChildWindowFromPointEx(h, at, CWP_SKIPINVISIBLE) } as isize;
    DOCS.with_borrow(|d| d.iter().any(|d| d.tab == hit)).then_some(hit)
}

/// Closes the tab with the button `tab`. The tab that was on screen stays there.
pub(super) fn close(tab: isize) {
    let place = |tab| DOCS.with_borrow(|d| d.iter().position(|d| d.tab == tab));
    let Some(i) = place(tab) else { return };
    let before = DOCS.with_borrow(|d| d[CUR.get()].tab);
    if i != CUR.get() {
        switch(i); // it may have to ask about changes
    }
    close_tab();
    if place(tab).is_none() && let Some(back) = place(before) {
        switch(back);
    }
}

#[cfg(test)]
mod tests {
    use super::last_there;

    #[test]
    fn the_last_closed_file_that_still_exists_comes_back() {
        let here = std::env::current_exe().unwrap();
        let gone = here.with_extension("no-such-file");
        let mut closed = vec![here.clone(), gone.clone(), here.clone(), gone];
        assert_eq!(last_there(&mut closed), Some(here.clone()));
        assert_eq!(last_there(&mut closed), Some(here));
        assert_eq!(last_there(&mut closed), None);
        assert!(closed.is_empty());
    }
}
