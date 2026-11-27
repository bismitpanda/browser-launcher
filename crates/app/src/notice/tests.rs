use std::io;
use std::path::PathBuf;

use browser_launcher_core::launch::StartError;
use browser_launcher_core::layout::{FolderId, LayoutError};
use browser_launcher_core::session::SessionError;
use browser_launcher_core::settings::{BrowserId, SettingsError};
use browser_launcher_core::store::EditError;

use super::{Undone, chooser_line, edit_line, explained, named_again, not_undone, own_name_tip};

fn refused(cause: &str) -> StartError {
    StartError::Refused {
        program: PathBuf::from("/opt/quillmere/quillmere"),
        source: io::Error::other(cause.to_owned()),
    }
}

#[test]
fn a_failure_is_told_as_its_own_message_then_each_cause_in_turn() {
    assert_eq!(
        explained(&refused("Exec format error (os error 8)")),
        "The system refused to start /opt/quillmere/quillmere. Exec format error (os error 8)."
    );
}

#[test]
fn a_cause_written_in_lower_case_starts_with_a_capital() {
    assert_eq!(
        explained(&refused("permission denied")),
        "The system refused to start /opt/quillmere/quillmere. Permission denied."
    );
}

#[test]
fn a_cause_ending_in_a_full_stop_is_not_given_a_second_one() {
    assert_eq!(
        explained(&refused("The file is busy.")),
        "The system refused to start /opt/quillmere/quillmere. The file is busy."
    );
}

#[test]
fn a_refused_edit_says_the_change_was_not_kept_and_why() {
    let error = SessionError::Edit(EditError::Layout(LayoutError::NoSuchFolder {
        folder: FolderId(7),
    }));

    assert_eq!(
        edit_line(&error),
        "The change was not kept. There is no folder with the id 7."
    );
}

#[test]
fn a_file_chooser_that_did_not_open_says_so_and_why() {
    let error = io::Error::other("no portal answers");

    assert_eq!(
        chooser_line(&error),
        "The file chooser did not open. No portal answers."
    );
}

fn retried(error: &SessionError) -> bool {
    not_undone(error, "bring back the folder “Kiln”").retry
}

#[test]
fn an_undo_refused_by_a_clash_the_person_can_clear_offers_to_try_again() {
    assert!(retried(&SessionError::Edit(EditError::Layout(
        LayoutError::NameReturned {
            name: "Kiln".to_owned(),
        }
    ))));
    assert!(retried(&SessionError::Edit(EditError::Settings(
        SettingsError::DataDirTaken {
            name: "ospreyton".to_owned(),
            data_dir: PathBuf::from("/srv/wren/Kiln"),
        }
    ))));
}

#[test]
fn an_undo_of_a_rule_whose_profile_is_gone_offers_to_try_again_once_it_is_back() {
    assert!(retried(&SessionError::Edit(EditError::Layout(
        LayoutError::NoSuchProfile {
            profile: browser_launcher_core::catalog::ProfileId {
                data_dir: PathBuf::from("/srv/wren/Kiln"),
                selector: "q3m8.gullhaven".into(),
            },
        }
    ))));
}

#[test]
fn an_undo_of_something_gone_for_good_offers_no_retry() {
    assert!(!retried(&SessionError::Edit(EditError::Settings(
        SettingsError::NoSuchBrowser {
            browser: BrowserId(4)
        }
    ))));
    assert!(!retried(&SessionError::Edit(EditError::Layout(
        LayoutError::NoSuchFolder {
            folder: FolderId(3)
        }
    ))));
}

#[test]
fn a_dropped_name_is_told_as_the_profile_called_by_the_browsers_name_again() {
    assert_eq!(
        named_again("Okafors", "Family"),
        "“Okafors” is called “Family” again."
    );
}

#[test]
fn an_undo_of_a_dropped_name_refused_by_a_newer_name_offers_to_try_again() {
    let undone = not_undone(
        &SessionError::Edit(EditError::Layout(LayoutError::RenamedSince {
            name: "Night shift".to_owned(),
        })),
        "bring back the name “Day job”",
    );

    assert_eq!(
        undone,
        Undone {
            text: "Could not bring back the name “Day job”, because the profile is called “Night \
                   shift” now. Give it the browser’s name back, then try again."
                .to_owned(),
            retry: true,
        }
    );
}

#[test]
fn the_browsers_own_name_cut_in_the_footer_shows_whole_in_its_tooltip() {
    let name = "Client: A very long client name that will not fit on one line";

    assert_eq!(
        [own_name_tip(name, false), own_name_tip(name, true)],
        [
            "The browser’s own name for this profile".to_owned(),
            format!("{name}\nThe browser’s own name for this profile")
        ]
    );
}
