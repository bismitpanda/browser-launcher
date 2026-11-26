use std::fs;
use std::path::{Path, PathBuf};

use browser_launcher_core::chromium::UserDataError;
use browser_launcher_core::firefox::BrowserDirError;
use browser_launcher_core::icon::{Icon, IconKind};
use browser_launcher_core::installed::{
    Command, DataDirError, Found, Identifier, Installation, Listing, Match, Registration,
    data_dir_family, family_of, found, installations,
};
use browser_launcher_core::table::{
    BrowserEntry, Family, LaunchArguments, Linux, Macos, Native, ProfileSelector, Windows,
};
use tempfile::TempDir;

static QUILLMERE: BrowserEntry = BrowserEntry {
    id: "quillmere",
    name: "Quillmere",
    family: Family::Firefox,
    launch: LaunchArguments {
        profile: ProfileSelector::Separate { flag: "--quill" },
        private_window: "--hush",
    },
    linux: Linux {
        native: Native {
            data_dirs: &[],
            executables: &["quillmere"],
            desktop_ids: &["quillmere.desktop"],
        },
        packages: &[],
    },
    macos: Macos {
        data_dirs: &[],
        executables: &[],
        bundle_ids: &["org.quillmere.Quillmere"],
    },
    windows: Windows {
        data_dirs: &[],
        executables: &[],
        executable_name: None,
    },
};

const LOCAL_STATE: &str =
    r#"{ "profile": { "info_cache": { "Profile 3": { "name": "Saltmarsh" } } } }"#;

const PROFILES_INI: &str = "[Profile0]\nName=Lanternfish\nPath=x7k2.lanternfish\n";

fn chromium_dir(root: &Path, name: &str) -> PathBuf {
    let dir = root.join(name);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("Local State"), LOCAL_STATE).unwrap();
    dir
}

fn firefox_dir(root: &Path, name: &str) -> PathBuf {
    let dir = root.join(name);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("profiles.ini"), PROFILES_INI).unwrap();
    dir
}

fn executable(root: &Path) -> PathBuf {
    let path = root.join("heronwick");
    fs::write(&path, "").unwrap();
    path
}

fn command(program: &Path) -> Command {
    Command {
        program: program.to_path_buf(),
        leading_arguments: vec!["run".to_owned(), "org.heronwick.Heronwick".to_owned()],
    }
}

fn unlisted(name: &str, executable: &Path, candidate_data_dirs: Vec<PathBuf>) -> Registration {
    Registration {
        name: name.to_owned(),
        command: command(executable),
        matched: Match::Unlisted {
            candidate_data_dirs,
        },
        icon: None,
    }
}

const THROUGH_DESKTOP_ID: Identifier = Identifier::DesktopId("quillmere.desktop");

const THROUGH_PATH: Identifier = Identifier::ExecutableName("quillmere");

fn known(name: &str, executable: &Path, through: Identifier) -> Registration {
    Registration {
        name: name.to_owned(),
        command: command(executable),
        matched: Match::Entry {
            entry: &QUILLMERE,
            through,
        },
        icon: None,
    }
}

#[test]
fn a_directory_whose_local_state_lists_profiles_has_the_chromium_shape() {
    let root = TempDir::new().unwrap();

    let dir = chromium_dir(root.path(), "Tidewater");

    assert_eq!(family_of(&dir), Some(Family::Chromium));
}

#[test]
fn a_directory_whose_local_state_has_no_profile_list_has_no_shape() {
    let root = TempDir::new().unwrap();
    fs::write(
        root.path().join("Local State"),
        r#"{ "profile": { "last_used": "Profile 3" } }"#,
    )
    .unwrap();

    assert_eq!(family_of(root.path()), None);
}

#[test]
fn a_directory_holding_profiles_ini_has_the_firefox_shape() {
    let root = TempDir::new().unwrap();

    let dir = firefox_dir(root.path(), "Tidewater");

    assert_eq!(family_of(&dir), Some(Family::Firefox));
}

#[test]
fn a_directory_whose_profiles_ini_holds_no_section_has_no_shape() {
    let root = TempDir::new().unwrap();
    fs::write(root.path().join("profiles.ini"), "Name=Lanternfish\n").unwrap();

    assert_eq!(family_of(root.path()), None);
}

#[test]
fn a_directory_holding_neither_file_has_no_shape() {
    let root = TempDir::new().unwrap();
    fs::write(root.path().join("prefs.js"), "").unwrap();

    assert_eq!(family_of(root.path()), None);
}

#[test]
fn a_missing_directory_has_no_shape() {
    let root = TempDir::new().unwrap();

    assert_eq!(family_of(&root.path().join("Tidewater")), None);
}

#[test]
fn a_directory_with_both_files_has_the_chromium_shape() {
    let root = TempDir::new().unwrap();
    let dir = chromium_dir(root.path(), "Tidewater");
    firefox_dir(root.path(), "Tidewater");

    assert_eq!(family_of(&dir), Some(Family::Chromium));
}

const NO_PROFILE_LIST: &str = r#"{ "browser": { "last_redirect_origin": "wrenfold" } }"#;

const NO_PROFILE_SECTION: &str = "StartWithLastProfile=0\nName=Wrenfold\n";

fn dir_holding(root: &Path, files: &[(&str, &str)]) -> PathBuf {
    let dir = root.join("Harbour");
    fs::create_dir_all(&dir).unwrap();
    for (name, contents) in files {
        fs::write(dir.join(name), contents).unwrap();
    }
    dir
}

#[test]
fn a_data_folder_whose_chromium_profile_file_lists_no_profiles_is_refused_with_that_reason() {
    let root = TempDir::new().unwrap();
    let dir = dir_holding(root.path(), &[("Local State", NO_PROFILE_LIST)]);

    let refused = data_dir_family(&dir);

    assert!(
        matches!(
            &refused,
            Err(DataDirError::Chromium(UserDataError::Refused { path, .. }))
                if *path == root.path().join("Harbour").join("Local State")
        ),
        "{refused:?}"
    );
}

#[test]
fn a_data_folder_whose_firefox_profile_file_holds_no_profile_is_refused_with_that_reason() {
    let root = TempDir::new().unwrap();
    let dir = dir_holding(root.path(), &[("profiles.ini", NO_PROFILE_SECTION)]);

    let refused = data_dir_family(&dir);

    assert!(
        matches!(
            &refused,
            Err(DataDirError::Firefox(BrowserDirError::Refused { path, .. }))
                if *path == root.path().join("Harbour").join("profiles.ini")
        ),
        "{refused:?}"
    );
}

#[test]
fn a_data_folder_whose_two_profile_files_are_both_refused_is_refused_with_the_chromium_reason() {
    let root = TempDir::new().unwrap();
    let dir = dir_holding(
        root.path(),
        &[
            ("Local State", NO_PROFILE_LIST),
            ("profiles.ini", NO_PROFILE_SECTION),
        ],
    );

    let refused = data_dir_family(&dir);

    assert!(
        matches!(
            &refused,
            Err(DataDirError::Chromium(UserDataError::Refused { .. }))
        ),
        "{refused:?}"
    );
}

#[test]
fn a_data_folder_whose_chromium_file_lists_no_profiles_but_whose_firefox_file_does_is_firefoxs() {
    let root = TempDir::new().unwrap();
    let dir = firefox_dir(root.path(), "Harbour");
    fs::write(dir.join("Local State"), NO_PROFILE_LIST).unwrap();

    let family = data_dir_family(&dir);

    assert!(matches!(family, Ok(Family::Firefox)), "{family:?}");
}

#[test]
fn a_registration_matched_to_an_entry_is_that_known_browser() {
    let root = TempDir::new().unwrap();
    let executable = executable(root.path());

    let found = installations([known("Quillmere Nightly", &executable, THROUGH_DESKTOP_ID)]);

    assert_eq!(
        found,
        vec![Installation {
            name: "Quillmere Nightly".to_owned(),
            command: command(&executable),
            listing: Listing::Known {
                id: "quillmere",
                through: THROUGH_DESKTOP_ID,
            },
            icon: None,
        }]
    );
}

#[test]
fn an_unlisted_registration_takes_the_first_candidate_with_a_family_shape() {
    let root = TempDir::new().unwrap();
    let executable = executable(root.path());
    let firefox = firefox_dir(root.path(), "Ferncastle");
    let chromium = chromium_dir(root.path(), "Gullhaven");

    let found = installations([unlisted(
        "Ferncastle",
        &executable,
        vec![root.path().join("Absent"), firefox.clone(), chromium],
    )]);

    assert_eq!(
        found,
        vec![Installation {
            name: "Ferncastle".to_owned(),
            command: command(&executable),
            listing: Listing::Unlisted {
                family: Family::Firefox,
                data_dir: firefox,
            },
            icon: None,
        }]
    );
}

#[test]
fn an_unlisted_registration_with_no_candidate_of_either_shape_is_left_out() {
    let root = TempDir::new().unwrap();
    let executable = executable(root.path());
    fs::create_dir(root.path().join("Ferncastle")).unwrap();

    let found = installations([unlisted(
        "Ferncastle",
        &executable,
        vec![root.path().join("Ferncastle")],
    )]);

    assert_eq!(found, vec![]);
}

#[test]
fn a_registration_whose_program_is_missing_is_left_out() {
    let root = TempDir::new().unwrap();

    let found = installations([known(
        "Quillmere",
        &root.path().join("heronwick"),
        THROUGH_DESKTOP_ID,
    )]);

    assert_eq!(found, vec![]);
}

#[test]
fn a_registration_whose_program_is_a_directory_is_left_out() {
    let root = TempDir::new().unwrap();

    let found = installations([known("Quillmere", root.path(), THROUGH_DESKTOP_ID)]);

    assert_eq!(found, vec![]);
}

#[test]
fn a_registration_whose_program_is_a_relative_path_to_an_existing_file_is_left_out() {
    assert!(Path::new("Cargo.toml").is_file());

    let found = installations([known(
        "Quillmere",
        Path::new("Cargo.toml"),
        THROUGH_DESKTOP_ID,
    )]);

    assert_eq!(found, vec![]);
}

#[test]
fn two_registrations_of_one_entry_with_different_commands_are_both_listed_in_order() {
    let root = TempDir::new().unwrap();
    let executable = executable(root.path());
    let other = root.path().join("ospreyton");
    fs::write(&other, "").unwrap();

    let found = installations([
        known("Quillmere Nightly", &executable, THROUGH_DESKTOP_ID),
        known("Quillmere", &other, THROUGH_PATH),
    ]);

    assert_eq!(
        found,
        vec![
            Installation {
                name: "Quillmere Nightly".to_owned(),
                command: command(&executable),
                listing: Listing::Known {
                    id: "quillmere",
                    through: THROUGH_DESKTOP_ID,
                },
                icon: None,
            },
            Installation {
                name: "Quillmere".to_owned(),
                command: command(&other),
                listing: Listing::Known {
                    id: "quillmere",
                    through: THROUGH_PATH,
                },
                icon: None,
            },
        ]
    );
}

fn drawing(id: &str) -> Icon {
    Icon {
        kind: IconKind::Svg,
        bytes: format!("<svg id=\"{id}\"/>").as_bytes().into(),
    }
}

#[test]
fn a_registrations_icon_reaches_its_installation() {
    let root = TempDir::new().unwrap();
    let executable = executable(root.path());

    let found = installations([Registration {
        icon: Some(drawing("quillmere")),
        ..known("Quillmere", &executable, THROUGH_DESKTOP_ID)
    }]);

    assert_eq!(
        found
            .into_iter()
            .map(|installation| installation.icon)
            .collect::<Vec<_>>(),
        [Some(drawing("quillmere"))]
    );
}

#[test]
fn a_registration_repeating_an_earlier_command_is_dropped_with_its_icon() {
    let root = TempDir::new().unwrap();
    let executable = executable(root.path());

    let found = installations([
        Registration {
            icon: Some(drawing("nightly")),
            ..known("Quillmere Nightly", &executable, THROUGH_DESKTOP_ID)
        },
        Registration {
            icon: Some(drawing("stable")),
            ..known("Quillmere", &executable, THROUGH_PATH)
        },
    ]);

    assert_eq!(
        found
            .into_iter()
            .map(|installation| installation.icon)
            .collect::<Vec<_>>(),
        [Some(drawing("nightly"))]
    );
}

#[test]
fn a_registration_repeating_an_earlier_command_is_listed_once() {
    let root = TempDir::new().unwrap();
    let executable = executable(root.path());

    let found = installations([
        known("Quillmere Nightly", &executable, THROUGH_DESKTOP_ID),
        known("Quillmere", &executable, THROUGH_PATH),
    ]);

    assert_eq!(
        found,
        vec![Installation {
            name: "Quillmere Nightly".to_owned(),
            command: command(&executable),
            listing: Listing::Known {
                id: "quillmere",
                through: THROUGH_DESKTOP_ID,
            },
            icon: None,
        }]
    );
}

fn quillmere_installation(executable: &Path) -> Installation {
    Installation {
        name: "Quillmere".to_owned(),
        command: command(executable),
        listing: Listing::Known {
            id: "quillmere",
            through: THROUGH_DESKTOP_ID,
        },
        icon: None,
    }
}

#[test]
fn a_table_entry_listed_after_an_unlisted_registration_of_its_command_takes_its_place() {
    let root = TempDir::new().unwrap();
    let program = executable(root.path());

    let browsers = found([
        unlisted("Heronwick", &program, vec![root.path().join("Heronwick")]),
        known("Quillmere", &program, THROUGH_DESKTOP_ID),
    ]);

    assert_eq!(browsers, [Found::Known(quillmere_installation(&program))]);
}

#[test]
fn an_unlisted_registration_after_a_table_entry_of_its_command_is_left_out() {
    let root = TempDir::new().unwrap();
    let program = executable(root.path());

    let browsers = found([
        known("Quillmere", &program, THROUGH_DESKTOP_ID),
        unlisted("Heronwick", &program, vec![root.path().join("Heronwick")]),
    ]);

    assert_eq!(browsers, [Found::Known(quillmere_installation(&program))]);
}

#[test]
fn of_two_unlisted_registrations_with_one_command_the_first_is_kept() {
    let root = TempDir::new().unwrap();
    let program = executable(root.path());

    let browsers = found([
        unlisted("Heronwick", &program, vec![root.path().join("Heronwick")]),
        unlisted(
            "Heronwick Beta",
            &program,
            vec![root.path().join("Heronwick Beta")],
        ),
    ]);

    assert_eq!(
        browsers,
        [Found::Unlisted(Registration {
            name: "Heronwick".to_owned(),
            command: command(&program),
            matched: Match::Unlisted {
                candidate_data_dirs: vec![root.path().join("Heronwick")],
            },
            icon: None,
        })]
    );
}
