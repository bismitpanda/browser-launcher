use std::io;
use std::path::PathBuf;

use browser_launcher_core::instance::ClaimError;
use browser_launcher_core::launch::StartError;
use browser_launcher_core::layout::{FolderId, LayoutError};
use browser_launcher_core::session::SessionError;
use browser_launcher_core::store::{EditError, StoreError};

use super::{
    chooser_line, edit_line, explained, start_line, store_line, unchangeable_line, unclaimed_line,
    unrecorded_line,
};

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
fn a_database_that_cannot_open_says_folders_pins_and_settings_cannot_be_kept() {
    let error = StoreError::InUse {
        path: PathBuf::from("/srv/wren/.local/share/browser-launcher/launcher.redb"),
    };

    assert_eq!(
        store_line(&error),
        "Folders, pins and settings cannot be kept. \
         /srv/wren/.local/share/browser-launcher/launcher.redb is held open by another running launcher."
    );
}

#[test]
fn a_start_that_failed_names_the_profile_and_its_browser() {
    let error = SessionError::Start(StartError::NoProgram {
        program: PathBuf::from("/opt/quillmere/quillmere"),
    });

    assert_eq!(
        start_line("Saltmarsh Ledger", "Quillmere", &error),
        "Saltmarsh Ledger in Quillmere did not start. \
         No program file can be found at /opt/quillmere/quillmere."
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
fn a_database_that_cannot_open_is_shown_among_the_files_as_blocking_every_change() {
    let error = StoreError::NewerSchema {
        path: PathBuf::from("/srv/wren/.local/share/browser-launcher/launcher.redb"),
        version: 4,
    };

    assert_eq!(
        unchangeable_line(&error),
        "/srv/wren/.local/share/browser-launcher/launcher.redb was written by a newer version \
         of the launcher, with schema version 4. Nothing can be changed until this is fixed."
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

#[test]
fn a_launcher_that_cannot_claim_the_window_says_a_second_start_opens_another_and_why() {
    let error = ClaimError::Unwritable {
        path: PathBuf::from("/srv/wren/.local/share/browser-launcher/instance.port"),
        source: io::Error::other("read-only file system"),
    };

    assert_eq!(
        unclaimed_line(&error),
        "Starting the launcher again opens a second window instead of bringing back this one. \
         /srv/wren/.local/share/browser-launcher/instance.port cannot be written to tell a second \
         start where to reach this one. Read-only file system."
    );
}

#[test]
fn a_start_whose_use_was_not_kept_says_the_profile_started_and_why_its_use_was_not_kept() {
    let error = EditError::ProfileNotUnicode {
        profile: browser_launcher_core::catalog::ProfileId {
            data_dir: PathBuf::from("/srv/wren/.config/quillmere"),
            selector: "Profile 3".into(),
        },
    };

    assert_eq!(
        unrecorded_line(&error),
        "The profile started, but its use was not kept. \
         The profile Profile 3 of the browser data in /srv/wren/.config/quillmere has a folder path or a key that is not valid Unicode, so it cannot be kept."
    );
}
