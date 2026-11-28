use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

use proptest::prelude::*;

use crate::DirectoryError;
use crate::catalog::{Origin, Source};
use crate::fixture::{add, any_settings_edits, machine, record, settings_edits};
use crate::installed::{Command, DataDirError};
use crate::order::Order;
use crate::settings::{
    AddedBrowser, BrowserId, Geometry, Position, Settings, SettingsEdit, SettingsError, Size,
    Theme, UnreadableBrowser, added_source, checked_browser,
};
use crate::table::{Family, LaunchArguments, ProfileSelector};

fn applied(edits: &[SettingsEdit]) -> Settings {
    edits.iter().fold(Settings::default(), |settings, edit| {
        settings.apply(edit).unwrap()
    })
}

fn refusal(settings: &Settings, edit: &SettingsEdit) -> SettingsError {
    settings.apply(edit).unwrap_err()
}

fn added(id: u64, name: &str, executable: &Path, data_dir: &Path) -> AddedBrowser {
    AddedBrowser {
        id: BrowserId(id),
        name: name.to_owned(),
        executable: executable.to_path_buf(),
        data_dir: data_dir.to_path_buf(),
        icon: None,
    }
}

fn ids(settings: &Settings) -> Vec<u64> {
    settings.added.iter().map(|browser| browser.id.0).collect()
}

#[test]
fn choosing_a_theme_replaces_the_one_chosen_before() {
    let settings = applied(&[
        SettingsEdit::ChooseTheme(Theme::Light),
        SettingsEdit::ChooseTheme(Theme::Dark),
    ]);

    assert_eq!(settings.theme, Theme::Dark);
}

#[test]
fn closing_after_a_launch_can_be_turned_off() {
    let settings = applied(&[SettingsEdit::SetCloseAfterLaunch(false)]);

    assert!(!settings.close_after_launch);
}

#[test]
fn closing_after_a_launch_can_be_turned_back_on() {
    let settings = applied(&[
        SettingsEdit::SetCloseAfterLaunch(false),
        SettingsEdit::SetCloseAfterLaunch(true),
    ]);

    assert!(settings.close_after_launch);
}

#[test]
fn a_recorded_geometry_keeps_its_position_even_when_negative_and_its_size() {
    let settings = applied(&[record(-1440, -32, 1180, 760)]);

    let geometry = settings.geometry.unwrap();
    assert_eq!(
        (
            geometry.position,
            geometry.size.width(),
            geometry.size.height()
        ),
        (Position { x: -1440, y: -32 }, 1180, 760)
    );
}

#[test]
fn a_recorded_geometry_replaces_the_one_recorded_before() {
    let settings = applied(&[record(40, 60, 900, 640), record(15, 25, 1024, 700)]);

    assert_eq!(
        settings.geometry,
        Some(Geometry {
            position: Position { x: 15, y: 25 },
            size: Size::new(1024, 700).unwrap(),
        })
    );
}

#[test]
fn a_window_one_pixel_wide_and_high_is_recorded() {
    let settings = applied(&[record(0, 0, 1, 1)]);

    assert_eq!(
        settings
            .geometry
            .map(|geometry| (geometry.size.width(), geometry.size.height())),
        Some((1, 1))
    );
}

#[test]
fn a_window_of_no_width_is_refused() {
    let settings = applied(&[record(40, 60, 900, 640)]);

    let refused = refusal(&settings, &record(10, 10, 0, 480));

    assert!(
        matches!(
            refused,
            SettingsError::InvalidSize {
                width: 0,
                height: 480
            }
        ),
        "{refused:?}"
    );
}

#[test]
fn a_window_of_negative_height_is_refused() {
    let refused = refusal(&Settings::default(), &record(10, 10, 640, -3));

    assert!(
        matches!(
            refused,
            SettingsError::InvalidSize {
                width: 640,
                height: -3
            }
        ),
        "{refused:?}"
    );
}

#[test]
fn an_added_browser_is_named_after_its_executable_and_numbered_one() {
    let machine = machine();

    let settings = applied(&[add(&machine.heronwick, &machine.tidewater)]);

    assert_eq!(
        settings.added,
        vec![added(
            1,
            "heronwick",
            &machine.root.path().join("heronwick.AppImage"),
            &machine.root.path().join("Tidewater")
        )]
    );
}

#[test]
fn a_checked_browser_is_added_named_after_its_executable_and_numbered_above_the_others() {
    let machine = machine();
    let settings = applied(&[add(&machine.ospreyton, &machine.kiln)]);
    let checked = checked_browser(
        &settings.added,
        &machine.heronwick,
        &machine.tidewater,
        None,
    )
    .unwrap();

    let added_now = settings.with_checked(checked);

    assert_eq!(
        added_now.added,
        vec![
            added(1, "ospreyton", &machine.ospreyton, &machine.kiln),
            added(2, "heronwick", &machine.heronwick, &machine.tidewater),
        ]
    );
}

#[test]
fn a_browser_with_a_firefox_family_data_folder_is_added() {
    let machine = machine();

    let settings = applied(&[add(&machine.ospreyton, &machine.kiln)]);

    assert_eq!(
        settings.added,
        vec![added(1, "ospreyton", &machine.ospreyton, &machine.kiln)]
    );
}

#[test]
fn added_browsers_are_kept_in_the_order_added() {
    let machine = machine();

    let settings = applied(&[
        add(&machine.ospreyton, &machine.kiln),
        add(&machine.heronwick, &machine.tidewater),
    ]);

    assert_eq!(
        settings.added,
        vec![
            added(1, "ospreyton", &machine.ospreyton, &machine.kiln),
            added(2, "heronwick", &machine.heronwick, &machine.tidewater),
        ]
    );
}

#[test]
fn an_added_browser_is_numbered_one_above_the_highest_number_kept() {
    let machine = machine();

    let settings = applied(&[
        add(&machine.heronwick, &machine.tidewater),
        add(&machine.heronwick, &machine.kiln),
        add(&machine.ospreyton, &machine.saltmarsh),
        SettingsEdit::RemoveBrowser(BrowserId(3)),
        SettingsEdit::RemoveBrowser(BrowserId(1)),
        add(&machine.ospreyton, &machine.tidewater),
    ]);

    assert_eq!(ids(&settings), [2, 3]);
}

#[test]
fn one_executable_is_added_once_for_each_data_folder() {
    let machine = machine();

    let settings = applied(&[
        add(&machine.heronwick, &machine.tidewater),
        add(&machine.heronwick, &machine.kiln),
    ]);

    assert_eq!(ids(&settings), [1, 2]);
}

#[test]
fn an_executable_given_by_a_relative_path_is_refused() {
    let machine = machine();
    assert!(Path::new("Cargo.toml").is_file());

    let refused = refusal(
        &Settings::default(),
        &add(Path::new("Cargo.toml"), &machine.tidewater),
    );

    assert!(
        matches!(&refused, SettingsError::NotAnExecutable { executable } if *executable == Path::new("Cargo.toml")),
        "{refused:?}"
    );
}

#[test]
fn an_executable_that_does_not_exist_is_refused() {
    let machine = machine();
    let missing = machine.root.path().join("marrowby");

    let refused = refusal(&Settings::default(), &add(&missing, &machine.tidewater));

    assert!(
        matches!(&refused, SettingsError::NotAnExecutable { executable } if *executable == machine.root.path().join("marrowby")),
        "{refused:?}"
    );
}

#[test]
fn a_folder_given_as_the_executable_is_refused() {
    let machine = machine();

    let refused = refusal(
        &Settings::default(),
        &add(&machine.kiln, &machine.tidewater),
    );

    assert!(
        matches!(&refused, SettingsError::NotAnExecutable { executable } if *executable == machine.root.path().join("Kiln")),
        "{refused:?}"
    );
}

#[test]
fn a_data_folder_that_does_not_exist_is_refused_as_missing() {
    let machine = machine();
    let missing = machine.root.path().join("Harbour");

    let refused = refusal(&Settings::default(), &add(&machine.heronwick, &missing));

    assert!(
        matches!(
            &refused,
            SettingsError::DataDir(DataDirError::Directory(DirectoryError::Missing { path }))
                if *path == machine.root.path().join("Harbour")
        ),
        "{refused:?}"
    );
}

#[test]
fn a_file_given_as_the_data_folder_is_refused_as_not_a_folder() {
    let machine = machine();

    let refused = refusal(
        &Settings::default(),
        &add(&machine.heronwick, &machine.ospreyton),
    );

    assert!(
        matches!(
            &refused,
            SettingsError::DataDir(DataDirError::Directory(DirectoryError::NotADirectory { path }))
                if *path == machine.root.path().join("ospreyton")
        ),
        "{refused:?}"
    );
}

#[test]
fn a_data_folder_holding_no_profile_file_is_refused_as_not_a_browser_folder() {
    let machine = machine();
    let empty = machine.root.path().join("Harbour");
    fs::create_dir(&empty).unwrap();

    let refused = refusal(&Settings::default(), &add(&machine.heronwick, &empty));

    assert!(
        matches!(
            &refused,
            SettingsError::DataDir(DataDirError::NotABrowserFolder { data_dir })
                if *data_dir == machine.root.path().join("Harbour")
        ),
        "{refused:?}"
    );
}

#[test]
fn a_data_folder_already_added_is_refused_naming_the_browser_that_has_it() {
    let machine = machine();
    let settings = applied(&[
        add(&machine.heronwick, &machine.tidewater),
        add(&machine.ospreyton, &machine.kiln),
    ]);

    let refused = refusal(&settings, &add(&machine.ospreyton, &machine.tidewater));

    assert!(
        matches!(
            &refused,
            SettingsError::DataDirTaken { name, data_dir }
                if name == "heronwick" && *data_dir == machine.root.path().join("Tidewater")
        ),
        "{refused:?}"
    );
}

#[test]
fn a_data_folder_already_added_spelled_through_a_parent_reference_is_refused() {
    let machine = machine();
    let settings = applied(&[add(&machine.heronwick, &machine.tidewater)]);
    fs::create_dir(machine.tidewater.join("Default")).unwrap();
    let through_parent = machine.tidewater.join("Default").join("..");

    let refused = refusal(&settings, &add(&machine.ospreyton, &through_parent));

    assert!(
        matches!(
            &refused,
            SettingsError::DataDirTaken { name, data_dir }
                if name == "heronwick" && *data_dir == through_parent
        ),
        "{refused:?}"
    );
}

#[test]
fn an_icon_that_is_not_an_image_is_refused() {
    let machine = machine();
    let notes = machine.root.path().join("notes.png");
    fs::write(&notes, "Kestrel nightly notes").unwrap();

    let refused = refusal(
        &Settings::default(),
        &SettingsEdit::AddBrowser {
            executable: machine.heronwick.clone(),
            data_dir: machine.tidewater,
            icon: Some(notes.clone()),
        },
    );

    assert!(
        matches!(&refused, SettingsError::NotAnImage { path } if *path == notes),
        "{refused:?}"
    );
}

#[test]
fn a_removed_browser_comes_back_in_its_place_with_its_id_program_folder_and_icon() {
    let machine = machine();
    let settings = applied(&[
        add(&machine.heronwick, &machine.tidewater),
        add(&machine.ospreyton, &machine.kiln),
        add(&machine.ospreyton, &machine.saltmarsh),
        SettingsEdit::SetBrowserIcon {
            browser: BrowserId(2),
            icon: Some(machine.picture.clone()),
        },
    ]);
    let (removed, gone) = settings.removing(BrowserId(2), &Order::default()).unwrap();

    let restored = removed.apply(&SettingsEdit::RestoreBrowser(gone)).unwrap();

    assert_eq!(
        restored.added,
        vec![
            added(1, "heronwick", &machine.heronwick, &machine.tidewater),
            AddedBrowser {
                icon: Some(machine.root.path().join("Kestrel Mark.png")),
                ..added(2, "ospreyton", &machine.ospreyton, &machine.kiln)
            },
            added(3, "ospreyton", &machine.ospreyton, &machine.saltmarsh),
        ]
    );
}

#[test]
fn a_removed_browser_whose_id_was_given_again_comes_back_one_above_the_highest() {
    let machine = machine();
    let settings = applied(&[add(&machine.heronwick, &machine.tidewater)]);
    let (removed, gone) = settings.removing(BrowserId(1), &Order::default()).unwrap();
    let readded = removed
        .apply(&add(&machine.ospreyton, &machine.kiln))
        .unwrap();

    let restored = readded.apply(&SettingsEdit::RestoreBrowser(gone)).unwrap();

    assert_eq!(
        restored.added,
        vec![
            added(2, "heronwick", &machine.heronwick, &machine.tidewater),
            added(1, "ospreyton", &machine.ospreyton, &machine.kiln),
        ]
    );
}

#[test]
fn a_removed_browser_whose_data_folder_was_added_again_does_not_come_back() {
    let machine = machine();
    let settings = applied(&[add(&machine.heronwick, &machine.tidewater)]);
    let (removed, gone) = settings.removing(BrowserId(1), &Order::default()).unwrap();
    let readded = removed
        .apply(&add(&machine.ospreyton, &machine.tidewater))
        .unwrap();

    let refused = refusal(&readded, &SettingsEdit::RestoreBrowser(gone));

    assert!(
        matches!(&refused, SettingsError::DataDirTaken { name, .. } if name == "ospreyton"),
        "{refused:?}"
    );
}

#[test]
fn removing_a_browser_keeps_the_others_in_order() {
    let machine = machine();

    let settings = applied(&[
        add(&machine.heronwick, &machine.tidewater),
        add(&machine.ospreyton, &machine.kiln),
        add(&machine.ospreyton, &machine.saltmarsh),
        SettingsEdit::RemoveBrowser(BrowserId(2)),
    ]);

    assert_eq!(ids(&settings), [1, 3]);
}

#[test]
fn removing_a_browser_that_is_not_there_is_refused() {
    let machine = machine();
    let settings = applied(&[add(&machine.heronwick, &machine.tidewater)]);

    let refused = refusal(&settings, &SettingsEdit::RemoveBrowser(BrowserId(2)));

    assert!(
        matches!(
            refused,
            SettingsError::NoSuchBrowser {
                browser: BrowserId(2)
            }
        ),
        "{refused:?}"
    );
}

#[test]
fn each_added_browser_is_read_and_started_as_its_folders_family_with_its_executable_alone() {
    let machine = machine();
    let settings = applied(&[
        add(&machine.heronwick, &machine.tidewater),
        add(&machine.ospreyton, &machine.kiln),
    ]);

    let found: Result<Vec<Source>, _> = settings.added.iter().map(added_source).collect();

    assert_eq!(
        found.unwrap(),
        vec![
            Source {
                browser: "heronwick".to_owned(),
                family: Family::Chromium,
                launch: LaunchArguments {
                    profile: ProfileSelector::Joined {
                        prefix: "--profile-directory=",
                    },
                    private_window: "--incognito",
                },
                command: Command {
                    program: machine.root.path().join("heronwick.AppImage"),
                    leading_arguments: Vec::new(),
                },
                data_dir: machine.root.path().join("Tidewater"),
                icon: None,
                origin: Origin::Added(BrowserId(1)),
            },
            Source {
                browser: "ospreyton".to_owned(),
                family: Family::Firefox,
                launch: LaunchArguments {
                    profile: ProfileSelector::Separate { flag: "--profile" },
                    private_window: "--private-window",
                },
                command: Command {
                    program: machine.root.path().join("ospreyton"),
                    leading_arguments: Vec::new(),
                },
                data_dir: machine.root.path().join("Kiln"),
                icon: None,
                origin: Origin::Added(BrowserId(2)),
            },
        ]
    );
}

#[test]
fn an_added_browser_whose_folder_is_gone_is_reported_and_the_others_still_read() {
    let machine = machine();
    let settings = applied(&[
        add(&machine.heronwick, &machine.tidewater),
        add(&machine.ospreyton, &machine.kiln),
    ]);
    fs::remove_dir_all(&machine.tidewater).unwrap();

    let found: Vec<_> = settings.added.iter().map(added_source).collect();

    assert!(
        matches!(&found[1], Ok(source) if source.data_dir == machine.root.path().join("Kiln")),
        "{found:?}"
    );
    assert!(
        matches!(
            &found[0],
            Err(UnreadableBrowser {
                browser: BrowserId(1),
                name,
                data_dir,
                reason: DataDirError::Directory(DirectoryError::Missing { path }),
            }) if name == "heronwick"
                && *data_dir == machine.root.path().join("Tidewater")
                && *path == machine.root.path().join("Tidewater")
        ),
        "{found:?}"
    );
}

#[test]
fn an_added_browser_whose_folder_lost_its_profile_file_is_reported() {
    let machine = machine();
    let settings = applied(&[add(&machine.ospreyton, &machine.kiln)]);
    fs::remove_file(machine.kiln.join("profiles.ini")).unwrap();

    let found = added_source(&settings.added[0]);

    assert!(
        matches!(
            &found,
            Err(UnreadableBrowser {
                browser: BrowserId(1),
                name,
                data_dir,
                reason: DataDirError::NotABrowserFolder { data_dir: named },
            }) if name == "ospreyton"
                && *data_dir == machine.root.path().join("Kiln")
                && *named == machine.root.path().join("Kiln")
        ),
        "{found:?}"
    );
}

fn assert_rules(settings: &Settings) {
    let ids = ids(settings);
    let data_dirs: HashSet<&PathBuf> = settings
        .added
        .iter()
        .map(|browser| &browser.data_dir)
        .collect();
    assert!(ids.is_sorted_by(|a, b| a < b), "{settings:?}");
    assert_eq!(data_dirs.len(), settings.added.len(), "{settings:?}");
    assert!(
        settings
            .geometry
            .is_none_or(|geometry| geometry.size.width() > 0 && geometry.size.height() > 0),
        "{settings:?}"
    );
}

proptest! {
    #[test]
    fn two_removed_browsers_come_back_in_their_places_whichever_is_undone_first(
        count in 2_u64..7,
        first in 0_u64..7,
        second in 0_u64..7,
        oldest_first in any::<bool>(),
    ) {
        let (first, second) = (first % count + 1, second % count + 1);
        prop_assume!(first != second);
        let settings = Settings {
            added: (1..=count)
                .map(|id| {
                    added(
                        id,
                        "ospreyton",
                        Path::new("/opt/ospreyton/ospreyton"),
                        &PathBuf::from(format!("/srv/wren/Kiln {id}")),
                    )
                })
                .collect(),
            ..Settings::default()
        };
        let (once, older) = settings.removing(BrowserId(first), &Order::default()).unwrap();
        let (twice, newer) = once.removing(BrowserId(second), older.order()).unwrap();
        let undos = if oldest_first { [older, newer] } else { [newer, older] };
        let restored = undos.into_iter().fold(twice, |settings, undo| {
            settings.apply(&SettingsEdit::RestoreBrowser(undo)).unwrap()
        });
        prop_assert_eq!(restored.added, settings.added);
    }

    #[test]
    fn any_sequence_of_edits_keeps_the_rules_of_the_settings(steps in any_settings_edits()) {
        let machine = machine();
        let mut settings = Settings::default();
        for edit in settings_edits(&machine, &steps) {
            if let Ok(edited) = settings.apply(&edit) {
                settings = edited;
            }
            assert_rules(&settings);
        }
    }
}
