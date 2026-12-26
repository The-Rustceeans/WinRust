//! Windows' own three-finger swipe settings, and the part of them the bar takes over. Pure (host-tested); touchpad.rs reads and
//! writes them and tells Explorer.
//!
//! Explorer (twinui) runs the three-finger swipes. With its taskbar hidden, "Show desktop" does nothing and "Switch apps" opens
//! Explorer's own switcher, not the bar's. Instead of racing Explorer for the gesture, the bar rewrites Windows' setting while
//! it runs: the directions it takes over are set to "Nothing" (a custom set, as Settings writes it), so Explorer never acts on
//! them, and the bar does them itself (gesture.rs). The user's own values are kept in a file and put back when the bar stops.

/// Where Windows keeps the touchpad settings (per user).
pub(crate) const KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\PrecisionTouchPad";

/// The swipe set, then the custom action of each direction (Left, Up, Right, Down).
pub(crate) const VALUES: [&str; 5] = ["ThreeFingerSlideEnabled", "ThreeFingerLeft", "ThreeFingerUp", "ThreeFingerRight", "ThreeFingerDown"];

/// The ids under which Explorer's settings cache knows `VALUES`, per Windows build that is known: the cache re-reads a value when
/// told its id (what Settings does after writing one). They differ between builds, so the bar takes the swipes only once the
/// cache confirms it holds the bar's values under one of these sets.
pub(crate) const IDS: [[u32; 5]; 2] = [
    [0x0B, 0x0E, 0x10, 0x12, 0x14], // Windows 10 21H2 / 22H2 (twinui 10.0.19041)
    [0x11, 0x14, 0x16, 0x18, 0x1A], // Windows 11 24H2 / 25H2 (twinui 10.0.26100)
];

/// A swipe direction; the index into `Raw::dirs` and the bar's `[Take; 4]`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Dir {
    Left = 0,
    Up = 1,
    Right = 2,
    Down = 3,
}

/// `ThreeFingerSlideEnabled`: the swipe sets of Settings' list. Missing = the default, `SWITCH_APPS_SET`.
const NOTHING_SET: u32 = 0;
const SWITCH_APPS_SET: u32 = 1; // "Switch apps and show desktop"
const SWITCH_DESKTOPS_SET: u32 = 2; // "Switch desktops and show desktop"
const CUSTOM_SET: u32 = 0xFFFF; // each direction has its own action (`ThreeFingerLeft` ...)

/// A direction's action in a custom set (the values Settings writes; Explorer's defaults below).
const NOTHING: u32 = 0;
const SWITCH_APPS: u32 = 1;
const TASK_VIEW: u32 = 2;
const SHOW_DESKTOP: u32 = 3;
const SWITCH_DESKTOPS: u32 = 4;
/// What Explorer assumes for a missing direction value in a custom set.
const CUSTOM_DEFAULTS: [u32; 4] = [SWITCH_APPS, TASK_VIEW, SWITCH_APPS, SHOW_DESKTOP];

/// The values as they are in the registry, in `VALUES` order; None = missing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct Raw(pub [Option<u32>; 5]);

impl Raw {
    fn slide(self) -> Option<u32> {
        self.0[0]
    }
}

/// What the bar does for a swipe in one direction.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum Take {
    /// not the bar's: Windows does what its setting says (or nothing)
    #[default]
    None,
    /// the bar's app switcher (left and right only)
    Switch,
    /// show the desktop
    Desktop,
    /// multitasking view (window grid) when Explorer is absent
    TaskView,
}

pub(crate) fn has_take(take: [Take; 4]) -> bool {
    take.iter().any(|&t| t != Take::None)
}

/// What each direction does under the user's setting. None: a set the bar leaves alone entirely (nothing, audio, unknown).
fn actions(user: Raw) -> Option<[u32; 4]> {
    match user.slide() {
        None | Some(SWITCH_APPS_SET) => Some([SWITCH_APPS, TASK_VIEW, SWITCH_APPS, SHOW_DESKTOP]),
        Some(SWITCH_DESKTOPS_SET) => Some([SWITCH_DESKTOPS, TASK_VIEW, SWITCH_DESKTOPS, SHOW_DESKTOP]),
        Some(CUSTOM_SET) => Some(std::array::from_fn(|i| user.0[i + 1].unwrap_or(CUSTOM_DEFAULTS[i]))),
        Some(NOTHING_SET) | Some(_) => None,
    }
}

/// The bar's part of the user's setting: per direction what it does, and the values Windows runs with meanwhile
/// (None: nothing is taken, Windows' values stay as they are).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct Plan {
    pub take: [Take; 4],
    pub windows: Option<Raw>,
}

pub(crate) fn plan(user: Raw) -> Plan {
    let Some(act) = actions(user) else { return Plan::default() };
    let take: [Take; 4] = std::array::from_fn(|i| match act[i] {
        // a vertical "switch apps" stays Windows': the bar's switcher steps sideways
        SWITCH_APPS if i == Dir::Left as usize || i == Dir::Right as usize => Take::Switch,
        SHOW_DESKTOP => Take::Desktop,
        _ => Take::None,
    });
    if take.iter().all(|&t| t == Take::None) {
        return Plan { take, windows: None };
    }
    let mut windows = [Some(CUSTOM_SET); 5];
    for i in 0..4 {
        windows[i + 1] = Some(if take[i] == Take::None { act[i] } else { NOTHING });
    }
    Plan { take, windows: Some(Raw(windows)) }
}

/// What the bar takes when Explorer is absent (`Replace Explorer` / `rs-shell`): nobody in Windows handles Precision
/// Touchpad swipes then, so the bar also takes Task View (multitasking view) and needs no registry rewrite.
pub(crate) fn plan_without_explorer(user: Raw) -> Plan {
    let Some(act) = actions(user) else { return Plan::default() };
    let take: [Take; 4] = std::array::from_fn(|i| match act[i] {
        SWITCH_APPS if i == Dir::Left as usize || i == Dir::Right as usize => Take::Switch,
        SHOW_DESKTOP => Take::Desktop,
        TASK_VIEW => Take::TaskView,
        _ => Take::None,
    });
    Plan { take, windows: None }
}

/// The backup file: the user's values, and whether Windows is known to hold exactly the bar's (`settled`). It is not settled
/// while a write is under way, either way: a run killed then may have left a mix of the two, which is nobody's setting.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Backup {
    pub user: Raw,
    pub settled: bool,
}

/// The backup as text: `name=value` per line (`-` for a missing value), then `settled=0|1`.
pub(crate) fn encode(b: Backup) -> String {
    let values: String =
        VALUES.iter().zip(b.user.0).map(|(name, v)| format!("{name}={}\n", v.map_or("-".to_string(), |v| v.to_string()))).collect();
    format!("{values}settled={}\n", u8::from(b.settled))
}

/// Reads `encode`'s text back; None when it is not complete (a broken file is not taken for the user's setting).
pub(crate) fn decode(s: &str) -> Option<Backup> {
    let mut out = [None; 5];
    let mut seen = [false; 5];
    let mut settled = None;
    for line in s.lines() {
        let (name, v) = line.trim().split_once('=')?;
        if name == "settled" {
            settled = Some(match v { "0" => false, "1" => true, _ => return None });
            continue;
        }
        let i = VALUES.iter().position(|n| *n == name)?;
        out[i] = if v == "-" { None } else { Some(v.parse().ok()?) };
        seen[i] = true;
    }
    let settled = settled?;
    seen.iter().all(|&s| s).then_some(Backup { user: Raw(out), settled })
}

/// The user's setting, from the backup (if any) and the values Windows holds now. They are the backup's when a run was writing
/// (Windows may hold a mix). Otherwise a value that is still the bar's is the backup's too, and any other one the user chose in
/// Settings since: it writes only what was changed, and the bar's "Nothing" beside it must not become the user's.
///
/// A direction changed under a preset makes the user's set a custom one. Settings leaves the set as it is then, as the bar's is
/// custom already, so the direction alone shows it; the other directions go on doing what the preset did.
pub(crate) fn recover(backup: Option<Backup>, now: Raw) -> Raw {
    let Some(b) = backup else { return now };
    if !b.settled {
        return b.user;
    }
    let (Some(ours), Some(act)) = (plan(b.user).windows, actions(b.user)) else { return now };
    let mut user = b.user;
    if user.slide() != Some(CUSTOM_SET) && now.slide() == Some(CUSTOM_SET) && now != ours {
        user = Raw([Some(CUSTOM_SET), Some(act[0]), Some(act[1]), Some(act[2]), Some(act[3])]);
    }
    Raw(std::array::from_fn(|i| if now.0[i] == ours.0[i] { user.0[i] } else { now.0[i] }))
}

/// Whether the bar takes its part anew after Explorer's cache re-read a value: the values Windows holds `now` are not the ones the
/// bar wrote last (`written`), so the user picked them in Settings. Never once the bar has given the swipes back (`stopped`):
/// Explorer's notice of the user's values coming back must not be taken for such a choice.
pub(crate) fn takes_anew(stopped: bool, written: Option<Raw>, now: Raw) -> bool {
    !stopped && Some(now) != written && (written.is_some() || plan(now).windows.is_some())
}

#[cfg(test)]
mod tests {
    use super::*;

    const D: Take = Take::Desktop;
    const S: Take = Take::Switch;
    const T: Take = Take::TaskView;
    const N: Take = Take::None;

    #[test]
    fn without_explorer_takes_task_view_too_and_leaves_the_registry_alone() {
        let p = plan_without_explorer(Raw::default());
        assert_eq!(p.take, [S, T, S, D]);
        assert_eq!(p.windows, None);
        assert!(has_take(p.take));
        assert_eq!(plan_without_explorer(Raw([Some(1), None, None, None, None])), p);
        // Switch desktops preset: left/right stay None, up/down take TaskView and Desktop
        assert_eq!(plan_without_explorer(Raw([Some(2), None, None, None, None])), Plan { take: [N, T, N, D], windows: None });
        // Nothing / audio / unknown sets take nothing
        for set in [0, 3, 7] {
            let off = plan_without_explorer(Raw([Some(set), Some(3), Some(2), Some(1), Some(3)]));
            assert_eq!(off, Plan::default());
            assert!(!has_take(off.take));
        }
        // Custom set: Switch (left/right only), TaskView, Desktop anywhere, no registry write
        assert_eq!(
            plan_without_explorer(Raw([Some(0xFFFF), Some(2), Some(1), Some(3), Some(4)])),
            Plan { take: [T, N, D, N], windows: None },
        );
    }

    #[test]
    fn default_setting_hands_switch_and_desktop_to_the_bar_and_keeps_task_view_windows() {
        let p = plan(Raw::default());
        assert_eq!(p.take, [S, N, S, D]);
        assert_eq!(p.windows, Some(Raw([Some(0xFFFF), Some(0), Some(2), Some(0), Some(0)])));
        assert_eq!(plan(Raw([Some(1), None, None, None, None])), p);
    }

    #[test]
    fn switch_desktops_set_keeps_left_right_windows() {
        let p = plan(Raw([Some(2), None, None, None, None]));
        assert_eq!(p.take, [N, N, N, D]);
        assert_eq!(p.windows, Some(Raw([Some(0xFFFF), Some(4), Some(2), Some(4), Some(0)])));
    }

    #[test]
    fn nothing_audio_and_unknown_sets_are_left_alone() {
        for set in [0, 3, 7] {
            assert_eq!(plan(Raw([Some(set), Some(3), Some(3), Some(3), Some(3)])), Plan::default());
        }
    }

    #[test]
    fn custom_set_takes_exactly_switch_apps_sideways_and_show_desktop_anywhere() {
        // up = show desktop, down = volume (a custom choice), left = switch apps, right = a custom shortcut
        let p = plan(Raw([Some(0xFFFF), Some(1), Some(3), Some(19), Some(12)]));
        assert_eq!(p.take, [S, D, N, N]);
        assert_eq!(p.windows, Some(Raw([Some(0xFFFF), Some(0), Some(0), Some(19), Some(12)])));
        // a vertical switch apps stays Windows'
        assert_eq!(plan(Raw([Some(0xFFFF), Some(4), Some(1), Some(4), Some(2)])), Plan::default());
        // missing directions are Explorer's defaults
        assert_eq!(plan(Raw([Some(0xFFFF), None, None, None, None])).take, [S, N, S, D]);
    }

    #[test]
    fn the_windows_values_are_a_fixed_point() {
        // after the bar wrote its values, reading them back as "the user's" takes nothing more
        let p = plan(Raw::default());
        assert_eq!(plan(p.windows.unwrap()), Plan::default());
    }

    #[test]
    fn a_change_in_settings_is_taken_only_while_the_bar_runs() {
        let user = Raw::default();
        let ours = plan(user).windows;
        let chosen = Raw([Some(2), None, None, None, None]);
        // running: the bar's own write coming back is nothing new, a choice in Settings is
        assert!(!takes_anew(false, ours, ours.unwrap()));
        assert!(takes_anew(false, ours, chosen));
        // running, but the user's set left nothing to take: only a set with something in it is taken
        assert!(!takes_anew(false, None, Raw([Some(0), None, None, None, None])));
        assert!(takes_anew(false, None, chosen));
        // stopped: the user's values are back (nothing is written any more), and nothing is taken again
        assert!(!takes_anew(true, None, user));
        assert!(!takes_anew(true, None, chosen));
        assert!(!takes_anew(true, ours, chosen));
    }

    #[test]
    fn backup_round_trips_and_rejects_broken_files() {
        for user in [Raw::default(), Raw([Some(1), None, Some(2), None, Some(3)]), Raw([Some(0xFFFF), Some(0), Some(1), Some(2), Some(4)])] {
            for settled in [false, true] {
                let b = Backup { user, settled };
                assert_eq!(decode(&encode(b)), Some(b));
            }
        }
        let text = encode(Backup { user: Raw([Some(1), None, None, None, None]), settled: true });
        assert_eq!(text.lines().next(), Some("ThreeFingerSlideEnabled=1"));
        assert_eq!(text.lines().last(), Some("settled=1"));
        assert_eq!(decode(""), None);
        assert_eq!(decode("ThreeFingerSlideEnabled=1\nsettled=1\n"), None); // values missing
        assert_eq!(decode(&text.replace("settled=1\n", "")), None); // cut off before the state
        assert_eq!(decode(&text.replace("settled=1", "settled=2")), None);
        assert_eq!(decode(&text.replace("Left=-", "Left=x")), None);
        assert_eq!(decode(&text.replace("ThreeFingerLeft", "Other")), None);
    }

    #[test]
    fn a_choice_in_settings_keeps_the_users_other_values() {
        let custom = |l, u, r, d| Raw([Some(0xFFFF), Some(l), Some(u), Some(r), Some(d)]);
        let after = |user: Raw, now: Raw| recover(Some(Backup { user, settled: true }), now);
        // Windows runs with the bar's values; Settings then writes the one value the user changed
        let picked = |user: Raw, i: usize, v: u32| {
            let mut now = plan(user).windows.unwrap();
            now.0[i] = Some(v);
            after(user, now)
        };
        // another set: the directions were never written by the user, and stay so
        let desktops = Raw([Some(2), None, None, None, None]);
        assert_eq!(picked(Raw::default(), 0, 2), desktops);
        // ... and on to "Nothing", then "Custom" (the bar holds nothing meanwhile): Explorer's defaults, down shows the desktop
        assert_eq!(picked(desktops, 0, 0), Raw([Some(0), None, None, None, None]));
        assert_eq!(plan(Raw([Some(0xFFFF), None, None, None, None])).take, [S, N, S, D]);
        // directions the user has written stay theirs under another set
        assert_eq!(picked(custom(1, 2, 19, 3), 0, 1), Raw([Some(1), Some(1), Some(2), Some(19), Some(3)]));
        // one direction of a custom set: the others do not become the bar's "Nothing"
        assert_eq!(picked(custom(1, 2, 1, 3), 4, 12), custom(1, 2, 1, 12));
        // "Nothing" where the bar holds "Nothing" writes nothing new: it cannot be seen. By way of another action it can
        assert_eq!(picked(custom(1, 2, 1, 3), 4, 0), custom(1, 2, 1, 3));
        assert_eq!(picked(custom(1, 2, 1, 12), 4, 0), custom(1, 2, 1, 0));
    }

    #[test]
    fn a_direction_changed_in_settings_makes_a_preset_custom() {
        let custom = |l, u, r, d| Raw([Some(0xFFFF), Some(l), Some(u), Some(r), Some(d)]);
        let preset = |set| Raw([set, None, None, None, None]);
        // the bar runs through the user's changes in Settings, one value each: Windows holds the bar's part of the last one
        let run = |user: Raw, picks: &[(usize, u32)]| {
            picks.iter().fold(user, |user, &(i, v)| {
                let mut now = plan(user).windows.unwrap_or(user);
                now.0[i] = Some(v);
                recover(plan(user).windows.map(|_| Backup { user, settled: true }), now)
            })
        };
        // the set is the bar's "custom" already, so only the direction shows it: the others are what the preset did
        for set in [None, Some(1)] {
            assert_eq!(run(preset(set), &[(4, 13)]), custom(1, 2, 1, 13));
            assert_eq!(run(preset(set), &[(4, 11)]), custom(1, 2, 1, 11));
            assert_eq!(run(preset(set), &[(1, 19)]), custom(19, 2, 1, 3));
        }
        assert_eq!(run(preset(Some(2)), &[(4, 13)]), custom(4, 2, 4, 13));
        assert_eq!(run(preset(Some(2)), &[(1, 1)]), custom(1, 2, 4, 3));
        // the preset did its own actions, not the ones left over from an older custom set
        assert_eq!(run(Raw([Some(1), Some(19), Some(12), None, Some(0)]), &[(4, 13)]), custom(1, 2, 1, 13));
        // the bar then takes what the new choice leaves it
        assert_eq!(plan(custom(1, 2, 1, 13)).take, [S, N, S, N]);
        assert_eq!(plan(custom(1, 2, 1, 13)).windows, Some(custom(0, 2, 0, 13)));
        assert_eq!(plan(custom(19, 2, 1, 3)).take, [N, N, S, D]);
        assert_eq!(plan(custom(1, 2, 4, 3)).take, [S, N, N, D]);
        assert_eq!(plan(custom(4, 2, 4, 13)), Plan::default());
        // several changes in a row, also through a set the bar takes nothing of
        assert_eq!(run(preset(None), &[(4, 13), (4, 11), (1, 19)]), custom(19, 2, 1, 11));
        assert_eq!(run(preset(None), &[(4, 13), (4, 0)]), custom(1, 2, 1, 0));
        assert_eq!(run(preset(None), &[(0, 2), (4, 13), (4, 3)]), custom(4, 2, 4, 3));
        // back to a preset: that one, and changed again it is custom again
        assert_eq!(run(preset(None), &[(4, 13), (0, 1)]), Raw([Some(1), Some(1), Some(2), Some(1), Some(13)]));
        assert_eq!(run(preset(None), &[(4, 13), (0, 1), (1, 19)]), custom(19, 2, 1, 3));
        // from one preset to the other and back: no custom set
        assert_eq!(run(preset(Some(1)), &[(0, 2), (0, 1)]), preset(Some(1)));
        // a custom set stays one, with its missing directions
        assert_eq!(run(preset(Some(0xFFFF)), &[(4, 13)]), Raw([Some(0xFFFF), None, None, None, Some(13)]));
        // nothing changed (a kill, then the next start or --restore): the preset; killed while writing: also the preset
        let ours = plan(preset(None)).windows.unwrap();
        assert_eq!(recover(Some(Backup { user: preset(None), settled: true }), ours), preset(None));
        assert_eq!(recover(Some(Backup { user: preset(None), settled: false }), custom(0, 2, 0, 13)), preset(None));
    }

    #[test]
    fn recovery_after_a_run_that_did_not_stop_cleanly() {
        let user = Raw([Some(1), None, None, None, None]);
        let ours = plan(user).windows.unwrap();
        let mix = Raw([ours.0[0], ours.0[1], None, None, None]); // killed after two of five writes
        let chosen = Raw([Some(2), None, None, None, None]); // picked in Settings while the bar was down
        // no backup: what Windows holds is the user's
        assert_eq!(recover(None, chosen), chosen);
        // killed while running: Windows holds the bar's values, the backup the user's
        assert_eq!(recover(Some(Backup { user, settled: true }), ours), user);
        // the user changed the setting since: that is their setting, the stale backup is not
        assert_eq!(recover(Some(Backup { user, settled: true }), chosen), chosen);
        // killed half-way through a write (taking over or giving back): the backup is the user's setting, whatever the mix
        assert_eq!(recover(Some(Backup { user, settled: false }), mix), user);
        assert_eq!(recover(Some(Backup { user, settled: false }), ours), user);
        assert_eq!(recover(Some(Backup { user, settled: false }), user), user);
        // recovering twice gives the same answer (a killed --restore is run again)
        assert_eq!(recover(Some(Backup { user, settled: true }), user), user);
    }
}
