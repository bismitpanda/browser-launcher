use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use browser_launcher_core::DirectoryError;
use browser_launcher_core::chromium::{UserDataError, parse_local_state};
use browser_launcher_core::firefox::BrowserDirError;
use browser_launcher_core::installed::DataDirError;
use browser_launcher_core::session::SessionError;
use browser_launcher_core::settings::SettingsError;
use browser_launcher_core::store::{EditError, StoreError};
use gpui_kit::{Pixels, px};

use super::{
    Refusal, RefusalLines, ToAdd, browser_refusal, browser_to_add, data_folder_line, refusal_lines,
};

const FULL_PATH_ON_EVERY_SYSTEM: &str = "//wren-desk/opt/ospreyton/ospreyton";
const LONG_FULL_PATH_ON_EVERY_SYSTEM: &str =
    "//wren-desk/home/wren/.local/opt/browsers/kestrel-nightly/2026-11-24/bin/kestrel";

fn said(error: &SessionError) -> String {
    browser_refusal(error).line
}

fn slash(letter: char) -> bool {
    letter == '/'
}

fn one_per_letter(text: &str) -> Pixels {
    px(f32::from(u16::try_from(text.chars().count()).unwrap()))
}

fn refused(error: SettingsError) -> SessionError {
    SessionError::Edit(EditError::Settings(error))
}

fn folder_refused(error: DirectoryError) -> SessionError {
    refused(SettingsError::DataDir(DataDirError::Directory(error)))
}

#[test]
fn the_data_folder_found_is_shown_as_its_path() {
    assert_eq!(
        data_folder_line(Some(Path::new("/srv/wren/.local/share/browser-launcher"))),
        "/srv/wren/.local/share/browser-launcher"
    );
}

#[test]
fn a_data_folder_that_cannot_be_found_is_said_to_be_missing() {
    assert_eq!(
        data_folder_line(None),
        "The launcher cannot find a folder to keep its data in."
    );
}

#[test]
fn a_browser_with_a_blank_program_is_not_sent_and_the_program_is_asked_for() {
    assert_eq!(
        browser_to_add("  ", "/srv/wren/.ospreyton", ""),
        Err("Give the full path to the browser’s program.")
    );
}

#[test]
fn a_browser_with_a_blank_data_folder_is_not_sent_and_the_folder_is_asked_for() {
    assert_eq!(
        browser_to_add("/opt/ospreyton/ospreyton", " \t ", ""),
        Err("Give the folder the browser keeps its profiles in.")
    );
}

#[test]
fn a_browser_with_both_paths_given_is_sent_as_those_paths() {
    assert_eq!(
        browser_to_add("/opt/ospreyton/ospreyton", "/srv/wren/.ospreyton", " "),
        Ok(ToAdd {
            executable: PathBuf::from("/opt/ospreyton/ospreyton"),
            data_dir: PathBuf::from("/srv/wren/.ospreyton"),
            icon: None,
        })
    );
}

#[test]
fn a_full_path_with_no_program_is_refused_by_naming_the_path_last() {
    assert_eq!(
        said(&refused(SettingsError::NotAnExecutable {
            executable: PathBuf::from(FULL_PATH_ON_EVERY_SYSTEM),
        })),
        "No program at //wren-desk/opt/ospreyton/ospreyton."
    );
}

#[test]
fn a_program_that_is_not_a_full_path_to_a_file_is_refused_by_naming_it() {
    assert_eq!(
        said(&refused(SettingsError::NotAnExecutable {
            executable: PathBuf::from("ospreyton"),
        })),
        "ospreyton is not a full path to a program file. Give the full path to the browser’s program."
    );
}

#[test]
fn a_data_folder_that_is_missing_is_refused_by_naming_its_path() {
    assert_eq!(
        said(&folder_refused(DirectoryError::Missing {
            path: PathBuf::from("/srv/wren/.ospreyton"),
        })),
        "There is no folder at /srv/wren/.ospreyton. Check the path of the data folder."
    );
}

#[test]
fn a_data_folder_that_is_a_file_is_refused_by_saying_so() {
    assert_eq!(
        said(&folder_refused(DirectoryError::NotADirectory {
            path: PathBuf::from("/srv/wren/notes.txt"),
        })),
        "/srv/wren/notes.txt is a file. Give the folder the browser keeps its profiles in."
    );
}

#[test]
fn a_data_folder_that_cannot_be_opened_is_refused_by_saying_so() {
    assert_eq!(
        said(&folder_refused(DirectoryError::Inaccessible {
            path: PathBuf::from("/srv/marrow/.ospreyton"),
            source: io::Error::from(io::ErrorKind::PermissionDenied),
        })),
        "The folder /srv/marrow/.ospreyton cannot be opened. Check that you may read it."
    );
}

#[test]
fn a_data_folder_that_is_not_a_browsers_is_refused_by_saying_it_holds_no_profiles() {
    assert_eq!(
        said(&refused(SettingsError::DataDir(
            DataDirError::NotABrowserFolder {
                data_dir: PathBuf::from("/srv/wren/Pictures"),
            }
        ))),
        "/srv/wren/Pictures holds no browser profiles. Give the folder the browser keeps its profiles in."
    );
}

#[test]
fn a_data_folder_already_added_is_refused_by_naming_the_browser_that_has_it() {
    assert_eq!(
        said(&refused(SettingsError::DataDirTaken {
            name: "ospreyton".to_owned(),
            data_dir: PathBuf::from("/srv/wren/.ospreyton"),
        })),
        "That data folder is already added for ospreyton. Each browser added by hand needs a \
         data folder of its own."
    );
}

#[test]
fn a_data_folder_a_found_browser_reads_is_refused_by_naming_that_browser() {
    assert_eq!(
        said(&SessionError::DataDirFound {
            name: "Quillmere".to_owned(),
            data_dir: PathBuf::from("/srv/wren/.config/quillmere/Default/.."),
        }),
        "Quillmere already uses that data folder, so its profiles are listed already."
    );
}

#[test]
fn a_data_folder_whose_profile_list_cannot_be_read_is_refused_with_its_reason() {
    assert_eq!(
        said(&refused(SettingsError::DataDir(DataDirError::Chromium(
            UserDataError::Unreadable {
                path: PathBuf::from("/srv/wren/.ospreyton/Local State"),
                source: io::Error::other("input/output error"),
            }
        )))),
        "The list of profiles in that folder could not be read from the disk. Check the drive, \
         then try again."
    );
}

#[test]
fn a_data_folder_whose_profile_list_may_not_be_read_asks_for_read_access_without_the_systems_words()
{
    assert_eq!(
        said(&refused(SettingsError::DataDir(DataDirError::Firefox(
            BrowserDirError::Unreadable {
                path: PathBuf::from("/srv/wren/.ospreyton/profiles.ini"),
                source: io::Error::from(io::ErrorKind::PermissionDenied),
            }
        )))),
        "The launcher is not allowed to read the list of profiles in that folder. Give your \
         account read access to the folder and what it holds, then try again."
    );
}

#[test]
fn a_data_folder_whose_profile_list_is_damaged_says_so_without_the_parsers_words() {
    assert_eq!(
        said(&refused(SettingsError::DataDir(DataDirError::Chromium(
            UserDataError::Refused {
                path: PathBuf::from("/srv/wren/.ospreyton/Local State"),
                source: parse_local_state(b"{\"profile\": ").unwrap_err(),
            }
        )))),
        "The list of profiles in that folder is damaged. Open the browser once so it rebuilds \
         the list, then try again."
    );
}

#[test]
fn an_addition_refused_by_an_unavailable_database_says_the_change_was_not_kept_and_why() {
    let failure = StoreError::InUse {
        path: PathBuf::from("/srv/wren/.local/share/browser-launcher/launcher.redb"),
    };

    assert_eq!(
        said(&SessionError::Edit(EditError::Unavailable(Arc::new(
            failure
        )))),
        "The change was not kept. The launcher’s database is unavailable. \
         /srv/wren/.local/share/browser-launcher/launcher.redb is held open by another running \
         launcher that does not share it."
    );
}

#[test]
fn a_refusal_naming_a_path_knows_where_the_path_is_in_its_line() {
    let refusal = browser_refusal(&folder_refused(DirectoryError::Missing {
        path: PathBuf::from("/srv/wren/.ospreyton"),
    }));
    assert_eq!(refusal.path, Some(22..42));
    assert_eq!(&refusal.line[22..42], "/srv/wren/.ospreyton");
}

#[test]
fn a_refusal_too_long_for_its_line_drops_whole_folder_names_from_its_path() {
    let refusal = browser_refusal(&refused(SettingsError::NotAnExecutable {
        executable: PathBuf::from(LONG_FULL_PATH_ON_EVERY_SYSTEM),
    }));
    assert_eq!(
        refusal_lines(&refusal, slash, px(56.), one_per_letter),
        Some(RefusalLines {
            above: None,
            before: "No program at ".to_owned(),
            path: "//wren-desk/home/…/2026-11-24/bin/kestrel".to_owned(),
            after: ".".to_owned(),
            below: None,
            cut: true,
        })
    );
}

#[test]
fn a_refusal_too_long_for_one_line_puts_the_sentence_after_its_path_on_a_second_line() {
    let refusal = browser_refusal(&folder_refused(DirectoryError::NotADirectory {
        path: PathBuf::from("/srv/wren/notes.txt"),
    }));
    assert_eq!(
        refusal_lines(&refusal, slash, px(40.), one_per_letter),
        Some(RefusalLines {
            above: None,
            before: String::new(),
            path: "/srv/wren/notes.txt".to_owned(),
            after: " is a file.".to_owned(),
            below: Some("Give the folder the browser keeps its profiles in.".to_owned()),
            cut: false,
        })
    );
}

#[test]
fn a_refusal_that_names_no_path_is_left_to_the_line_rule() {
    assert_eq!(
        refusal_lines(
            &Refusal::from("That path is longer than this system allows. Check the path."),
            slash,
            px(40.),
            one_per_letter
        ),
        None
    );
}

#[test]
fn a_refusal_that_fits_its_line_keeps_the_sentence_after_its_path_on_that_line() {
    let refusal = browser_refusal(&folder_refused(DirectoryError::NotADirectory {
        path: PathBuf::from("/srv/wren/notes.txt"),
    }));
    assert_eq!(
        refusal_lines(&refusal, slash, px(100.), one_per_letter),
        Some(RefusalLines {
            above: None,
            before: String::new(),
            path: "/srv/wren/notes.txt".to_owned(),
            after: " is a file. Give the folder the browser keeps its profiles in.".to_owned(),
            below: None,
            cut: false,
        })
    );
}

#[test]
fn a_refusal_from_an_unavailable_database_drops_folder_names_from_the_database_path() {
    let refusal = browser_refusal(&SessionError::Edit(EditError::Unavailable(Arc::new(
        StoreError::InUse {
            path: PathBuf::from("/srv/wren/.local/share/browser-launcher/launcher.redb"),
        },
    ))));
    assert_eq!(
        refusal_lines(&refusal, slash, px(92.), one_per_letter),
        Some(RefusalLines {
            above: Some(
                "The change was not kept. The launcher’s database is unavailable.".to_owned()
            ),
            before: String::new(),
            path: "/srv/wren/…/launcher.redb".to_owned(),
            after: " is held open by another running launcher that does not share it.".to_owned(),
            below: None,
            cut: true,
        })
    );
}
