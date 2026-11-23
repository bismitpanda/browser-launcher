use std::collections::HashSet;
use std::hash::Hash;
use std::path::{Path, PathBuf};

use browser_launcher_core::table::{
    BrowserEntry, Family, LinuxBase, Location, MacosBase, Package, ProfileSelector, Sandbox,
    WindowsBase, browser, browser_at, browser_for_bundle_id, browser_for_desktop_id,
    browser_for_windows_executable_name, browsers,
};
use proptest::prelude::*;

fn ids(entries: impl IntoIterator<Item = &'static BrowserEntry>) -> Vec<&'static str> {
    entries.into_iter().map(|entry| entry.id).collect()
}

fn in_family(family: Family) -> impl Iterator<Item = &'static BrowserEntry> {
    browsers()
        .iter()
        .filter(move |entry| entry.family == family)
}

fn linux_data_dirs(
    entry: &'static BrowserEntry,
) -> impl Iterator<Item = &'static Location<LinuxBase>> {
    entry.linux.native.data_dirs.iter().chain(
        entry
            .linux
            .packages
            .iter()
            .filter_map(|package| package.data_dir.as_ref()),
    )
}

fn packages_with_a_folder(
    sandbox: Sandbox,
) -> impl Iterator<Item = (&'static BrowserEntry, &'static Package, Location<LinuxBase>)> {
    browsers().iter().flat_map(move |entry| {
        entry
            .linux
            .packages
            .iter()
            .filter(move |package| package.sandbox == sandbox)
            .filter_map(move |package| Some((entry, package, package.data_dir?)))
    })
}

fn every_relative_path() -> Vec<(&'static str, &'static [&'static str])> {
    browsers()
        .iter()
        .flat_map(|entry| {
            let linux = linux_data_dirs(entry).map(|dir| dir.relative);
            let macos = entry
                .macos
                .data_dirs
                .iter()
                .chain(entry.macos.executables)
                .map(|location| location.relative);
            let windows = entry
                .windows
                .data_dirs
                .iter()
                .chain(entry.windows.executables)
                .map(|location| location.relative);
            linux
                .chain(macos)
                .chain(windows)
                .map(move |relative| (entry.id, relative))
        })
        .collect()
}

fn claimed_twice<T: Clone + Eq + Hash>(identifiers: impl IntoIterator<Item = T>) -> Vec<T> {
    let mut seen = HashSet::new();
    identifiers
        .into_iter()
        .filter(|identifier| !seen.insert(identifier.clone()))
        .collect()
}

fn with_case_flipped(text: &str, flips: &[bool]) -> String {
    text.chars()
        .zip(flips.iter().chain(std::iter::repeat(&false)))
        .map(|(character, &flip)| {
            if !flip {
                character
            } else if character.is_ascii_lowercase() {
                character.to_ascii_uppercase()
            } else {
                character.to_ascii_lowercase()
            }
        })
        .collect()
}

#[test]
fn the_table_holds_these_browsers_under_these_ids() {
    let mut held = ids(browsers());
    held.sort_unstable();

    assert_eq!(
        held,
        vec![
            "brave",
            "chrome",
            "chromium",
            "edge",
            "firefox",
            "floorp",
            "librewolf",
            "vivaldi",
            "zen"
        ]
    );
}

#[test]
fn the_chromium_family_holds_these_browsers() {
    let mut held = ids(in_family(Family::Chromium));
    held.sort_unstable();

    assert_eq!(held, vec!["brave", "chrome", "chromium", "edge", "vivaldi"]);
}

#[test]
fn the_firefox_family_holds_these_browsers() {
    let mut held = ids(in_family(Family::Firefox));
    held.sort_unstable();

    assert_eq!(held, vec!["firefox", "floorp", "librewolf", "zen"]);
}

#[test]
fn every_id_is_made_of_lowercase_ascii_letters_only() {
    for entry in browsers() {
        assert!(
            !entry.id.is_empty() && entry.id.chars().all(|c| c.is_ascii_lowercase()),
            "{:?}",
            entry.id
        );
    }
}

#[test]
fn no_two_entries_share_a_display_name() {
    let names = browsers().iter().map(|entry| entry.name);

    assert_eq!(claimed_twice(names), Vec::<&str>::new());
}

#[test]
fn every_display_name_holds_more_than_white_space() {
    for entry in browsers() {
        assert!(!entry.name.trim().is_empty(), "{}", entry.id);
    }
}

#[test]
fn every_relative_path_is_a_non_empty_list_of_plain_components() {
    for (id, relative) in every_relative_path() {
        assert!(!relative.is_empty(), "{id}");
        for component in relative {
            assert!(
                !component.is_empty()
                    && *component != "."
                    && *component != ".."
                    && !component.contains(['/', '\\', ':'])
                    && !component.starts_with('~')
                    && component.trim() == *component,
                "{id}: {relative:?}"
            );
        }
    }
}

#[test]
fn no_two_entries_share_a_linux_data_directory() {
    let dirs = browsers().iter().flat_map(linux_data_dirs);

    assert_eq!(claimed_twice(dirs), Vec::<&Location<LinuxBase>>::new());
}

#[test]
fn no_two_entries_share_a_macos_data_directory() {
    let dirs = browsers().iter().flat_map(|entry| entry.macos.data_dirs);

    assert_eq!(claimed_twice(dirs), Vec::<&Location<MacosBase>>::new());
}

#[test]
fn no_two_entries_share_a_windows_data_directory() {
    let dirs = browsers().iter().flat_map(|entry| entry.windows.data_dirs);

    assert_eq!(claimed_twice(dirs), Vec::<&Location<WindowsBase>>::new());
}

#[test]
fn every_entry_is_found_by_its_id() {
    for entry in browsers() {
        assert_eq!(browser(entry.id), Some(entry));
    }
}

#[test]
fn an_id_in_capitals_finds_no_entry() {
    for entry in browsers() {
        assert_eq!(browser(&entry.id.to_ascii_uppercase()), None);
    }
}

#[test]
fn an_id_the_table_does_not_hold_finds_no_entry() {
    for id in ["quillmere", "opera", ""] {
        assert_eq!(browser(id), None, "{id:?}");
    }
}

#[test]
fn every_entry_is_found_by_each_of_its_desktop_ids() {
    for entry in browsers() {
        for desktop_id in entry.linux.desktop_ids() {
            assert_eq!(
                browser_for_desktop_id(desktop_id),
                Some((entry, desktop_id)),
                "{desktop_id}"
            );
        }
    }
}

#[test]
fn every_entry_is_found_by_each_of_its_bundle_ids() {
    for entry in browsers() {
        for bundle_id in entry.macos.bundle_ids {
            assert_eq!(
                browser_for_bundle_id(bundle_id),
                Some((entry, *bundle_id)),
                "{bundle_id}"
            );
        }
    }
}

#[test]
fn every_desktop_id_names_a_desktop_entry_file() {
    for entry in browsers() {
        for desktop_id in entry.linux.desktop_ids() {
            assert!(
                desktop_id.len() > ".desktop".len() && desktop_id.ends_with(".desktop"),
                "{desktop_id}"
            );
        }
    }
}

#[test]
fn a_desktop_id_in_capitals_finds_no_entry() {
    for entry in browsers() {
        for desktop_id in entry.linux.desktop_ids() {
            assert_eq!(
                browser_for_desktop_id(&desktop_id.to_ascii_uppercase()),
                None
            );
        }
    }
}

#[test]
fn a_desktop_id_the_table_does_not_hold_finds_no_entry() {
    assert_eq!(browser_for_desktop_id("quillmere.desktop"), None);
}

#[test]
fn a_bundle_id_the_table_does_not_hold_finds_no_entry() {
    assert_eq!(browser_for_bundle_id("example.quillmere.Browser"), None);
}

#[test]
fn no_desktop_id_is_claimed_by_two_entries() {
    let desktop_ids = browsers()
        .iter()
        .flat_map(|entry| entry.linux.desktop_ids());

    assert_eq!(claimed_twice(desktop_ids), Vec::<&str>::new());
}

#[test]
fn no_linux_executable_name_is_claimed_by_two_entries() {
    let executables = browsers()
        .iter()
        .flat_map(|entry| entry.linux.native.executables);

    assert_eq!(claimed_twice(executables), Vec::<&&str>::new());
}

#[test]
fn no_bundle_id_is_claimed_by_two_entries_in_any_case() {
    let bundle_ids = browsers()
        .iter()
        .flat_map(|entry| entry.macos.bundle_ids)
        .map(|id| id.to_ascii_lowercase());

    assert_eq!(claimed_twice(bundle_ids), Vec::<String>::new());
}

#[test]
fn every_chromium_family_browser_selects_a_profile_with_the_profile_directory_switch() {
    for entry in in_family(Family::Chromium) {
        assert_eq!(
            entry.launch.profile,
            ProfileSelector::Joined {
                prefix: "--profile-directory="
            },
            "{}",
            entry.id
        );
    }
}

#[test]
fn every_firefox_family_browser_selects_a_profile_with_its_directory_after_the_profile_flag() {
    for entry in in_family(Family::Firefox) {
        assert_eq!(
            entry.launch.profile,
            ProfileSelector::Separate { flag: "--profile" },
            "{}",
            entry.id
        );
    }
}

#[test]
fn every_chromium_family_browser_but_edge_opens_a_private_window_with_incognito() {
    let incognito: Vec<_> = in_family(Family::Chromium)
        .filter(|entry| entry.launch.private_window == "--incognito")
        .map(|entry| entry.id)
        .collect();
    let others = ids(in_family(Family::Chromium).filter(|entry| entry.id != "edge"));

    assert_eq!(incognito, others);
}

#[test]
fn edge_opens_a_private_window_with_inprivate() {
    assert_eq!(
        browser("edge").map(|entry| entry.launch.private_window),
        Some("--inprivate")
    );
}

#[test]
fn every_firefox_family_browser_opens_a_private_window_with_the_private_window_flag() {
    for entry in in_family(Family::Firefox) {
        assert_eq!(
            entry.launch.private_window, "--private-window",
            "{}",
            entry.id
        );
    }
}

fn any_bundle_id() -> impl Strategy<Value = (&'static BrowserEntry, &'static str)> {
    let pairs: Vec<_> = browsers()
        .iter()
        .flat_map(|entry| entry.macos.bundle_ids.iter().map(move |id| (entry, *id)))
        .collect();
    proptest::sample::select(pairs)
}

proptest! {
    #[test]
    fn a_bundle_id_in_any_mix_of_cases_finds_its_entry(
        (entry, bundle_id) in any_bundle_id(),
        flips in proptest::collection::vec(any::<bool>(), 0..64),
    ) {
        prop_assert_eq!(
            browser_for_bundle_id(&with_case_flipped(bundle_id, &flips)),
            Some((entry, bundle_id))
        );
    }
}

fn under_srv(base: MacosBase) -> Option<PathBuf> {
    match base {
        MacosBase::Applications => Some(PathBuf::from("/srv/Apps")),
        MacosBase::Home | MacosBase::ApplicationSupport => None,
    }
}

#[test]
fn every_windows_executable_name_held_by_one_entry_finds_that_entry() {
    for entry in browsers() {
        let Some(name) = entry.windows.executable_name else {
            continue;
        };
        let holders = browsers()
            .iter()
            .filter(|other| other.windows.executable_name == Some(name))
            .count();
        if holders == 1 {
            assert_eq!(
                browser_for_windows_executable_name(name),
                Some((entry, name)),
                "{name}"
            );
        }
    }
}

#[test]
fn a_windows_executable_name_in_capitals_finds_its_entry() {
    assert_eq!(
        browser_for_windows_executable_name("FIREFOX.EXE").map(|(entry, name)| (entry.id, name)),
        Some(("firefox", "firefox.exe"))
    );
}

#[test]
fn a_windows_executable_name_held_by_two_entries_finds_no_entry() {
    assert_eq!(browser_for_windows_executable_name("chrome.exe"), None);
}

#[test]
fn a_windows_executable_name_the_table_does_not_hold_finds_no_entry() {
    assert_eq!(browser_for_windows_executable_name("quillmere.exe"), None);
}

#[test]
fn an_executable_at_a_resolved_table_location_finds_that_entry() {
    let found = browser_at(
        Path::new("/srv/Apps/Zen.app/Contents/MacOS/zen"),
        |entry| entry.macos.executables,
        under_srv,
        |left, right| left == right,
    );

    assert_eq!(
        found.map(|(entry, location)| (entry.id, location.relative)),
        Some(("zen", &["Zen.app", "Contents", "MacOS", "zen"][..]))
    );
}

#[test]
fn an_executable_in_other_capitals_finds_its_entry_under_a_case_blind_comparison() {
    let found = browser_at(
        Path::new("/SRV/APPS/ZEN.APP/CONTENTS/MACOS/ZEN"),
        |entry| entry.macos.executables,
        under_srv,
        |left, right| left.as_os_str().eq_ignore_ascii_case(right),
    );

    assert_eq!(
        found.map(|(entry, location)| (entry.id, location.relative)),
        Some(("zen", &["Zen.app", "Contents", "MacOS", "zen"][..]))
    );
}

#[test]
fn an_executable_in_other_capitals_finds_no_entry_under_an_exact_comparison() {
    let found = browser_at(
        Path::new("/SRV/APPS/ZEN.APP/CONTENTS/MACOS/ZEN"),
        |entry| entry.macos.executables,
        under_srv,
        |left, right| left == right,
    );

    assert_eq!(found, None);
}

#[test]
fn an_executable_under_an_unresolved_base_finds_no_entry() {
    let found = browser_at(
        Path::new("/srv/Apps/Zen.app/Contents/MacOS/zen"),
        |entry| entry.macos.executables,
        |_| None,
        |left, right| left == right,
    );

    assert_eq!(found, None);
}

#[test]
fn every_macos_executable_location_finds_its_entry() {
    for entry in browsers() {
        for location in entry.macos.executables {
            let base_path = |base: MacosBase| Some(PathBuf::from(format!("/srv/{base:?}")));
            let executable = location.path(base_path).unwrap();

            let found = browser_at(
                &executable,
                |entry| entry.macos.executables,
                base_path,
                |left, right| left == right,
            );

            assert_eq!(found, Some((entry, *location)), "{}", executable.display());
        }
    }
}

#[test]
fn every_windows_executable_location_finds_its_entry() {
    for entry in browsers() {
        for location in entry.windows.executables {
            let base_path = |base: WindowsBase| Some(PathBuf::from(format!("/srv/{base:?}")));
            let executable = location.path(base_path).unwrap();

            let found = browser_at(
                &executable,
                |entry| entry.windows.executables,
                base_path,
                |left, right| left == right,
            );

            assert_eq!(found, Some((entry, *location)), "{}", executable.display());
        }
    }
}

type HeldPackage = (
    Sandbox,
    &'static str,
    Option<(LinuxBase, &'static [&'static str])>,
);

#[test]
fn the_linux_packages_hold_these_desktop_ids_and_read_these_folders_under_home() {
    let held: Vec<HeldPackage> = browsers()
        .iter()
        .flat_map(|entry| entry.linux.packages)
        .map(|package| {
            (
                package.sandbox,
                package.desktop_id,
                package
                    .data_dir
                    .map(|location| (location.base, location.relative)),
            )
        })
        .collect();

    assert_eq!(
        held,
        vec![
            (
                Sandbox::Flatpak,
                "com.google.Chrome.desktop",
                Some((
                    LinuxBase::Home,
                    &[
                        ".var",
                        "app",
                        "com.google.Chrome",
                        "config",
                        "google-chrome"
                    ][..]
                ))
            ),
            (
                Sandbox::Flatpak,
                "org.chromium.Chromium.desktop",
                Some((
                    LinuxBase::Home,
                    &[".var", "app", "org.chromium.Chromium", "config", "chromium"][..]
                ))
            ),
            (
                Sandbox::Snap,
                "chromium_chromium.desktop",
                Some((
                    LinuxBase::Home,
                    &["snap", "chromium", "common", "chromium"][..]
                ))
            ),
            (
                Sandbox::Flatpak,
                "com.brave.Browser.desktop",
                Some((
                    LinuxBase::Home,
                    &[
                        ".var",
                        "app",
                        "com.brave.Browser",
                        "config",
                        "BraveSoftware",
                        "Brave-Browser"
                    ][..]
                ))
            ),
            (
                Sandbox::Flatpak,
                "com.microsoft.Edge.desktop",
                Some((
                    LinuxBase::Home,
                    &[
                        ".var",
                        "app",
                        "com.microsoft.Edge",
                        "config",
                        "microsoft-edge"
                    ][..]
                ))
            ),
            (
                Sandbox::Flatpak,
                "com.vivaldi.Vivaldi.desktop",
                Some((
                    LinuxBase::Home,
                    &[".var", "app", "com.vivaldi.Vivaldi", "config", "vivaldi"][..]
                ))
            ),
            (
                Sandbox::Flatpak,
                "org.mozilla.firefox.desktop",
                Some((
                    LinuxBase::Home,
                    &[".var", "app", "org.mozilla.firefox", ".mozilla", "firefox"][..]
                ))
            ),
            (
                Sandbox::Snap,
                "firefox_firefox.desktop",
                Some((
                    LinuxBase::Home,
                    &["snap", "firefox", "common", ".mozilla", "firefox"][..]
                ))
            ),
            (
                Sandbox::Flatpak,
                "app.zen_browser.zen.desktop",
                Some((
                    LinuxBase::Home,
                    &[".var", "app", "app.zen_browser.zen", ".zen"][..]
                ))
            ),
            (
                Sandbox::Flatpak,
                "io.gitlab.librewolf-community.desktop",
                Some((
                    LinuxBase::Home,
                    &[".var", "app", "io.gitlab.librewolf-community", ".librewolf"][..]
                ))
            ),
            (
                Sandbox::Flatpak,
                "one.ablaze.floorp.desktop",
                Some((
                    LinuxBase::Home,
                    &[".var", "app", "one.ablaze.floorp", ".floorp"][..]
                ))
            ),
        ]
    );
}

#[test]
fn every_flatpak_folder_is_under_the_apps_own_folder_named_by_its_desktop_id() {
    for (entry, package, location) in packages_with_a_folder(Sandbox::Flatpak) {
        let app_id = package.desktop_id.strip_suffix(".desktop").unwrap();

        assert_eq!(location.base, LinuxBase::Home, "{}", entry.id);
        assert_eq!(
            location.relative[..3],
            [".var", "app", app_id],
            "{}",
            entry.id
        );
    }
}

#[test]
fn every_snap_folder_is_under_the_common_folder_of_the_snap_its_desktop_id_names() {
    for (entry, package, location) in packages_with_a_folder(Sandbox::Snap) {
        let (snap, _) = package.desktop_id.split_once('_').unwrap();

        assert_eq!(location.base, LinuxBase::Home, "{}", entry.id);
        assert_eq!(
            location.relative[..3],
            ["snap", snap, "common"],
            "{}",
            entry.id
        );
    }
}

#[test]
fn every_chromium_family_flatpak_folder_is_the_native_config_folder_inside_the_apps_config() {
    for (entry, _, flatpak) in packages_with_a_folder(Sandbox::Flatpak) {
        if entry.family != Family::Chromium {
            continue;
        }
        let native = entry
            .linux
            .native
            .data_dirs
            .iter()
            .find(|location| location.base == LinuxBase::XdgConfigHome)
            .unwrap();

        assert_eq!(flatpak.relative[3], "config", "{}", entry.id);
        assert_eq!(flatpak.relative[4..], *native.relative, "{}", entry.id);
    }
}
