# rust-explorer

The file manager, Recycle Bin and desktop. `main.rs` wires modules, re-exports shared state and runs `main()`; `state.rs` holds shared types/TLS state, `wndproc.rs` holds the main window procedure, `wall.rs` paints desktop wallpaper, `main_helpers.rs` holds startup/fullscreen helpers, and `main_tests.rs` holds tests. Test with `scripts\check.ps1 -p rust-explorer`; look at it with `scripts\shot-window.ps1 rust-explorer out.png C:\Windows`.

| Path under `src/` | What |
|---|---|
| `actions/` | open, new, rename, paste (`pasted.rs`: select what came), properties and ZIP handling (`mod.rs`, submodules; `as_admin.rs` = a new item where only an administrator may write; `opening.rs` = what Enter and a double click open). |
| `appchooser/` | the "Choose an app" window of "Open with…" (#667): search field, handlers + Start menu programs, "Browse…" last. |
| `ask_delete.rs` | the question before files go to the Recycle Bin, switched by Windows' own setting (#1931). |
| `batch_rename/` | Rename (F2, toolbar, menus): the name box on one item, a window for several (`mod.rs`, `dialog.rs`; pure: `layout.rs` where its parts are, `plan.rs` new names and conflicts, `steps.rs` order and swaps). |
| `checksum.rs` | "SHA-256 checksum" of one file: progress, result and the comparison with the checksum on the clipboard, in one task dialog on its own thread. |
| `clipcue.rs` | the cue on files waiting on the clipboard (#681): cut = dimmed icon, copy = outline. |
| `desk/` | desktop icon layout, drag-and-drop and Wallpaper Engine host. |
| `desk_alpha/` | Unified Windows 11-style 32-bit ARGB desktop compositor (`mod.rs`, `font.rs`, `label.rs`, `render.rs`, `input.rs`). |
| `desk_icons.rs` | High-DPI desktop shell icon extraction (SHIL_LARGE / EXTRALARGE / JUMBO with GDI+ bicubic scaling) and translucent drag ghost bitmaps. |
| `desk_metrics.rs` | Desktop icon metrics: the icon size, the grid cell and the label font, in DIP. |
| `desktop/` | the desktop: icon options and its background menu. |
| `details/` | the details pane on the right of the list (`mod.rs`, `snapshot.rs`, `layout.rs`, `paint.rs`, `window.rs`). |
| `edits.rs` | the subclassed edit boxes. |
| `exact.rs` | std::fs for files whose name an ordinary path cannot say (`foo.`, `nul`): file jobs use it as `fs`; a row's file is `row_path`, never `dir.join(name)`. |
| `explorer_pins.rs` | Windows Explorer's pinned Quick access folders, read from its `.automaticDestinations-ms` Jump List (`DestList` stream) so a first run can import them (#1109). |
| `fences/` | Desktop fences: persistence and lifecycle, selection, layout/drag mechanics, mirrored folders, painting/text, menus and rename, window procedure and OLE drops (split from `fences.rs`). |
| `finding/` | search, folder sizes, network drives and the pane's "Recent files" (`mod.rs`, `gone.rs`, `indexed.rs` = answers of the rust-search service, on workers, `net.rs`, `recent.rs`, `scope.rs`, `local.rs`, `sizes.rs`). |
| `folders.rs` | what is remembered about each folder: its sort order, its view (a folder without one takes that of the nearest folder above) and how often it is opened (`folders.txt`). |
| `handlers/` | the big arms of the window procedure. |
| `icons_only.rs` | "Always show icons, never thumbnails" (#2856): Windows `IconsOnly` setting and `DisableThumbnails` policy, live sync across windows and desktop. |
| `jobs/` | Background file jobs (`mod.rs`, `walk.rs`, `volume.rs`, `copy.rs`, `delete.rs`, `archive.rs`, `tar_rar.rs`). |
| `jump_list.rs` | the pinned folders in the taskbar's Jump List (#3238): written at window start and after each change of the pins, on a thread of its own. |
| `labels.rs` | colour labels of folders (#2191): the file, the menu, the "Favorites" of the left pane. |
| `layouts/` | desktop icon history, manual checkpoints and undo restore. |
| `listing/` | reading a folder into rows, sorting and grouping them; `reader.rs` reads away from the UI thread (`start` = the window's first folder, `front` = the tab left in front after one closed, both with an empty "Loading…" list if it takes long; `go`, `go_tab`, `reload`; work that needs the new rows goes into `go_then`/`reload_then`), `refresh.rs` is the 1.5 s poll, takes changed files in place and leaves a folder deleted elsewhere for its nearest parent, `load` reads at once, `relist` lays out the rows already read; `icon_groups.rs` fills the grouped icon view by differences, `pictures.rs` keeps pictures across reloads (128 MB at most). |
| `main.rs` | module declarations, re-exports and `fn main()`. |
| `main_helpers.rs` | `namespace_target`, `bin_wanted`, `focus_is_text_input`, `toggle_fullscreen`. |
| `main_tests.rs` | unit tests moved out of `main.rs`. |
| `menu/` | WinRust menu drawing on top of native, keyboard-accessible popup menus. |
| `menus/` | the context menus and "open terminal here". |
| `navigate/` | going to folders, the address bar, tabs and drive names; `typed.rs` makes a full path of what is typed there (`..`, `Sub`, `shell:startup`). |
| `newfile/` | "New" submenu: registry ShellNew file types with their icons, plus "Shortcut…" (`shortcut.rs`, #1888) and "New file type…". |
| `openwith.rs` | "Open with…" (#667): Windows' picker when Explorer is the shell, else our own list of the file type's programs (`IAssocHandler`) and "Choose another app…". |
| `ownstyle.rs` | the file manager's own theme (#1426, "Theme" in the View menu): as the bar, as Windows' app mode, or a fixed style. |
| `pins.rs` | Rust Explorer's ordered Quick access list, independent of the Windows Shell's pins. |
| `places.rs` | wallpaper, the saved window place and where the desktop icons may go. |
| `power.rs` | The shut-down box behind Alt+F4 on the desktop (#189). |
| `preview.rs` | A bigger picture next to the pointer while it rests on a picture or a video (#139). |
| `progress/` | Windows 11 style file-operation progress dialog and `panel.rs`. |
| `recycle/` | rust-explorer --bin: the Recycle Bin window (reads `$Recycle.Bin\<SID>\$I*`; `follow.rs`: the open window follows the bin). |
| `rowicons.rs` | the icons of the file list: the general icon at once, a file's own read by background threads, the row drawn last first. |
| `sh/` | Shell COM integration: file ops, portable/MTP, clipboard/thumbs, context menu, drag-and-drop (`mod.rs`, `portable.rs`, `fileop.rs`, `rename_sink.rs`, `clip.rs`, `later.rs` = pictures Windows is still making (OneDrive), `menu_util.rs`, `menu.rs`, `bg_menu.rs`, `drop_util.rs`, `drop.rs`, `tab_drop.rs`). |
| `share/` | Windows share dialog integration. |
| `shellwin.rs` | Makes the file manager findable as a shell window (`SHOpenFolderAndSelectItems`). |
| `slideshow.rs` | Windows' desktop slideshow (`slideshow.ini`, `Desktop Slideshow` key), moved on by a background thread while Explorer is not the shell (#1934). |
| `startup.rs` | the command line and handing a folder to an open window. |
| `state.rs` | shared types (`Row`, `Hist`, `Tab`, `State`), constants (`MENU_*`, `BIN`) and TLS state. |
| `thumbicons/` | asynchronous, cached placeholder icons for the thumbnail and grouped icon views (`mod.rs`, `cache.rs`: extracts high-DPI shell icons off the UI thread). |
| `thumbq.rs` | which picture of a folder is made next: on-screen rows first, those more than a screenful away wait (pure, tested). |
| `ui/` | window look and controls (`mod.rs`, `frame.rs`, `thumb_rename.rs`, `list_draw.rs`, `overlays.rs` = shortcut arrows and item check boxes (#2759), `groups.rs`, `columns.rs`, `column_drag.rs`, `marquee.rs`, `list_proc.rs`, `layout.rs`, `paint.rs`, `status.rs`, `tips.rs`, `chrome.rs`, `nav_pins.rs`, `drives.rs`, `nav_sections.rs` = the three folding sections of the left pane, `drive_tiles.rs`, `nav_layout.rs`, `nav_bar.rs` = the scrollbar of the left pane, `nav_paint.rs`, `nav_icons.rs` = the pane's coloured icons (off by default), `tests.rs`). |
| `undo/` | Ctrl+Z / Ctrl+Y undo and redo of file operations; `menu.rs` = their rows in the folder's menu. |
| `viewmode.rs` | the named views (extra large, large, medium, small icons, details) and their menu. |
| `wall.rs` | desktop wallpaper painting. |
| `wndproc.rs` | main window procedure (`proc`). |
| `zipx/` | Our own ZIP engine (`mod.rs`, `huffman.rs`, `deflate.rs`, `inflate.rs`, `write.rs`, `read.rs`, `names.rs`). |

`picker/src/` holds the file-only Open dialog: `lib.rs` (public API, `View`, `run`, `open`), `window.rs` (window procedure, layout, controls, navigation, shortcuts), `listing.rs`, `paint.rs` and `main.rs`.
