# rust-settings

Settings app: Win+I and the bar menus open it instead of Windows Settings (so it works without Explorer). Test with
`scripts\check.ps1 -p rust-settings`; look at it with `scripts\shot-window.ps1 rust-settings out.png`.
It changes real system state (display mode, volume, Wi-Fi, services): run it only for a safe look, not to try risky pages.

The window is `main.rs` (module wiring and entry) plus `types.rs`, `state.rs`, `wndproc.rs`, and feature modules that use
documented Win32 or WinRT calls only: no `reg.exe`, no shell, no strings run as commands.

| File or directory under `src/` | What |
|---|---|
| `main.rs`, `types.rs`, `state.rs`, `wndproc.rs`, `events.rs` | entry point and CLI helpers; shared UI/command types; `App` state and constants; main window procedure and its longer arms |
| `rows/` (`mod`, `app_meta`, `devices`, `system`, `pages`, `winrust_updates`, `winrust_apply`) | row builders for every page and WinRust updater status/apply rows |
| `overview/` (`mod`, `layout`, `state`, `paint`) | the first view: cards with the most used controls, on live data read in a thread |
| `sidebar.rs`, `chrome.rs` | the sidebar with its search and badges; the window's own caption buttons and scroll thumb |
| `glass/` (`mod`, `back`), `fx.rs`, `frame.rs` | cards, sliders and switches, the backdrop behind them; animations and their pacing |
| `draw/` (`mod`, `paint`, `ink`, `rows`, `values`, `popups`, `cache`, `video`) | colours (`theme`) and shapes, one frame, its texts, page rows, their cached values, bottom bar and open list, GDI caches |
| `bright.rs` | brightness of the selected display (its own panel, or DDC/CI for a monitor on a cable) |
| `handlers.rs`, `input/` (`mod`, `nav`, `commands`) | window-procedure helpers; clicks, navigation, and command dispatch |
| `labels/` (`mod`, `picker`), `pick_keys.rs`, `prompts.rs`, `fields.rs` | formatted values, `ms-settings:` routing, and dropdown picker; its keys; text prompt and Wi-Fi dialogs; the text fields' key handling |
| `find.rs` | what the sidebar's search finds: rows by the labels the pages have in memory; opens a result's page with the row in view and marked |
| `sys.rs`, `look.rs`, `default_apps.rs` | registry reads/writes; WinRust style/appearance choices; default apps status |
| `startmenu_rows.rs` | Start menu switches (list/grid, first-letter grouping) on Personalization |
| `display/` (`mod`, `config`, `refresh`, `arrange`) | resolution, refresh rate (with DisplayConfig VRR reconciliation), orientation, DisplayConfig topology/DPI/HDR, and monitor arrangement |
| `audio.rs` | volume, mute, device lists (uses `winrust-common` feature `audio`) |
| `netdata.rs` | the Network page's data, read in a thread (`WM_NET`) |
| `net/` (`mod`, `dns`, `dns_apply`), `wifi/` (`mod`, `profile`), `hotspot.rs`, `bt/` (`mod`, `device`) | adapters and DNS presets/custom config, WLAN API and XML profiles, mobile hotspot, Bluetooth radios/pairing/audio |
| `power.rs`, `power_mode.rs`, `disk.rs` | battery, power plan, lid/timeout actions; power mode row; drive info and free space |
| `security/` (`mod`, `ops`, `wmi`, `defender`, `status`, `cards`, `icons`, `paint`, `rows`), `wu.rs` | Security Center, WMI/Defender CLI, security page cards/painting/rows; Windows Update Agent |
| `wall/` (`mod`, `link`, `address`, `download`, `image`) | a solid color as the wallpaper and keeping a picture as the wallpaper; the rows for wallpaper sites and a copied link; which addresses may be opened; the download (WinINet); whether the picture is complete |
| `backdrop.rs` | the desktop picture, on every display or on one |
| `live/` (`mod`, `engine`, `grid`, `remove`) | local video wallpapers and Wallpaper Engine Workshop integration (played by `plugins/rs-wallpaper`) |
| `ext/` (`mod`, `proxy_vpn`, `cleanup`, `night`, `apps`, `app_sizes`), `menu.rs` | proxy, VPN, disk cleanup, night light, installed apps and sizes; right-click menu extensions |

A frame draws its shapes first and all its texts in one pass at the end (`Ink`): every Direct2D pass copies the whole window, so
do not call `text()` per row. Values of the rows on screen are cached between frames; `stale()` drops them after every message
that can change something. Painting never waits for the compositor (`frame.rs` paces it). Check that a frame of a new view stays
near 10 ms at 1515 x 1110.

A page that has no own implementation opens Windows' Settings page (`common::settings`), which works only while Explorer is the shell.
