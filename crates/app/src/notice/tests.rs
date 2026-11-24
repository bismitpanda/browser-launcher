use std::io;
use std::path::PathBuf;

use browser_launcher_core::launch::StartError;
use browser_launcher_core::layout::{FolderId, LayoutError};
use browser_launcher_core::session::SessionError;
use browser_launcher_core::store::{EditError, StoreError};

use super::{article, chooser_line, edit_line, explained, unchangeable_line};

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
fn the_article_before_a_scheme_follows_how_the_scheme_is_said() {
    for (scheme, expected) in [
        ("file", "a"),
        ("ftp", "an"),
        ("irc", "an"),
        ("mailto", "a"),
        ("sms", "an"),
        ("ws", "a"),
        ("xmpp", "an"),
    ] {
        assert_eq!(article(scheme), expected, "{scheme}");
    }
}
