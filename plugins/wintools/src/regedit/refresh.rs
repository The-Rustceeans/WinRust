//! F5: the tree is compared with the registry. Keys made elsewhere appear and deleted ones go; what is open stays open, and
//! the selected key and value stay selected.
use super::{SHOWN, list_h, path_of, select_value, show_values, tree_h, value::readable};
use crate::gui::*;
use std::collections::HashMap;
use winrust_common::reg;

pub(super) fn all() {
    send(tree_h(), WM_SETREDRAW, 0, 0);
    let mut root = tree_next(tree_h(), TVGN_ROOT, 0);
    while root != 0 {
        below(root, &path_of(root));
        root = tree_next(tree_h(), TVGN_NEXT, root);
    }
    send(tree_h(), WM_SETREDRAW, 1, 0);
    let value = selected(list_h()).and_then(|i| SHOWN.with_borrow(|v| v.get(i).map(|v| v.0.clone())));
    show_values();
    if let Some(name) = value {
        select_value(&name);
    }
}

/// The keys under `item`, if they were ever listed; `node` lists the others when they are opened.
fn below(item: HTREEITEM, path: &str) {
    let mut had = HashMap::new();
    let mut c = tree_next(tree_h(), TVGN_CHILD, item);
    while c != 0 {
        had.insert(path_of(c), c);
        c = tree_next(tree_h(), TVGN_NEXT, c);
    }
    if had.is_empty() {
        return;
    }
    let mut names = reg::subkeys(&readable(path));
    names.sort_by_key(|n| n.to_lowercase());
    let mut after = TVI_FIRST;
    for name in &names {
        let full = format!("{path}\\{name}");
        after = match had.remove(&full) {
            Some(c) => {
                below(c, &full);
                c
            }
            None => node_after(tree_h(), item, after, name, 0, true),
        };
    }
    for gone in had.into_values() {
        send(tree_h(), TVM_DELETEITEM, 0, gone);
    }
}
