use std::io;
use std::path::PathBuf;

use browser_launcher_core::DirectoryError;
use browser_launcher_core::catalog::CatalogError;
use browser_launcher_core::chromium::{UserDataError, parse_local_state};
use browser_launcher_core::firefox::{
    BrowserDirError, GroupDatabaseError, ProfileGroupsError, SkippedProfile,
};
use browser_launcher_core::installed::DataDirError;
use browser_launcher_core::session::RefreshFailure;
use browser_launcher_core::settings::{BrowserId, UnreadableBrowser};

use super::{Reach, Unread, unread};

fn quillmere() -> PathBuf {
    PathBuf::from("/home/wren/.config/quillmere")
}

fn chromium(source: UserDataError) -> RefreshFailure {
    RefreshFailure::Catalog(CatalogError::Chromium {
        browser: "Quillmere".to_owned(),
        data_dir: quillmere(),
        source,
    })
}

fn firefox(source: BrowserDirError) -> RefreshFailure {
    RefreshFailure::Catalog(CatalogError::Firefox {
        browser: "Fernhollow".to_owned(),
        data_dir: PathBuf::from("/home/wren/.fernhollow"),
        source,
    })
}

fn added(reason: DataDirError) -> RefreshFailure {
    RefreshFailure::AddedBrowser(UnreadableBrowser {
        browser: BrowserId(3),
        name: "kestrel".to_owned(),
        data_dir: PathBuf::from("/media/wren/kestrel-data"),
        reason,
    })
}

fn inaccessible(kind: io::ErrorKind, message: &str) -> DirectoryError {
    DirectoryError::Inaccessible {
        path: quillmere(),
        source: io::Error::new(kind, message.to_owned()),
    }
}

fn told(unread: &Unread) -> (&str, &str) {
    (&unread.reason, &unread.help)
}

#[test]
fn a_damaged_list_of_profiles_says_so_and_to_open_the_browser_once_without_the_parsers_words() {
    let refused = parse_local_state(b"{\"profile\": ").unwrap_err();
    let failure = chromium(UserDataError::Refused {
        path: quillmere().join("Local State"),
        source: refused,
    });

    let unread = unread(&failure);

    assert_eq!(
        told(&unread),
        (
            "Its list of profiles is damaged.",
            "Quillmere’s list of profiles in /home/wren/.config/quillmere is damaged. Open \
             Quillmere once; it rebuilds the list, and the launcher reads it the next time it \
             opens."
        )
    );
}

#[test]
fn a_folder_the_launcher_may_not_read_asks_for_read_access_without_the_systems_words() {
    let failure = chromium(UserDataError::Directory(inaccessible(
        io::ErrorKind::PermissionDenied,
        "Permission denied (os error 13)",
    )));

    assert_eq!(
        told(&unread(&failure)),
        (
            "The launcher may not read its folder.",
            "The launcher is not allowed to read /home/wren/.config/quillmere. Give your account \
             read access to that folder, then open the launcher again."
        )
    );
}

#[test]
fn a_folder_that_fails_to_open_otherwise_points_at_the_drive() {
    let failure = chromium(UserDataError::Directory(inaccessible(
        io::ErrorKind::TimedOut,
        "Connection timed out (os error 110)",
    )));

    assert_eq!(
        told(&unread(&failure)),
        (
            "Its folder could not be opened.",
            "/home/wren/.config/quillmere could not be opened. If it is on a drive that is slow \
             or not connected, check the drive, then open the launcher again."
        )
    );
}

#[test]
fn a_list_of_profiles_the_launcher_may_not_read_is_told_apart_from_one_the_disk_failed() {
    let list = |kind, message: &str| {
        unread(&firefox(BrowserDirError::Unreadable {
            path: PathBuf::from("/home/wren/.fernhollow/profiles.ini"),
            source: io::Error::new(kind, message.to_owned()),
        }))
        .reason
    };

    assert_eq!(
        [
            list(io::ErrorKind::PermissionDenied, "Permission denied"),
            list(io::ErrorKind::Other, "Input/output error (os error 5)"),
        ],
        [
            "The launcher may not read its list of profiles.",
            "Its list of profiles could not be read.",
        ]
    );
}

#[test]
fn a_found_folder_with_no_list_asks_to_open_the_browser_and_an_added_one_to_add_it_again() {
    let found = unread(&firefox(BrowserDirError::NotFirefoxDirectory {
        path: PathBuf::from("/home/wren/.fernhollow"),
    }));
    let by_hand = unread(&added(DataDirError::NotABrowserFolder {
        data_dir: PathBuf::from("/media/wren/kestrel-data"),
    }));

    assert_eq!(
        [told(&found), told(&by_hand)],
        [
            (
                "It has no list of profiles yet.",
                "/home/wren/.fernhollow holds no list of profiles. Open Fernhollow once; it makes \
                 the list, and the launcher reads it the next time it opens."
            ),
            (
                "Its data folder holds no list of profiles.",
                "/media/wren/kestrel-data holds no list of profiles. If kestrel keeps its \
                 profiles in another folder, remove it in the settings and add it again with \
                 that folder."
            ),
        ]
    );
}

#[test]
fn an_added_browser_whose_folder_is_gone_asks_to_connect_the_drive_or_add_it_again() {
    let failure = added(DataDirError::Directory(DirectoryError::Missing {
        path: PathBuf::from("/media/wren/kestrel-data"),
    }));

    assert_eq!(
        told(&unread(&failure)),
        (
            "Its data folder is missing.",
            "There is no folder at /media/wren/kestrel-data. If it is on a drive that is not \
             connected, connect it, then open the launcher again. If the folder moved, remove \
             kestrel in the settings and add it again."
        )
    );
}

#[test]
fn a_damaged_profile_group_costs_some_profiles_of_the_browser() {
    let failure = RefreshFailure::Catalog(CatalogError::ProfileGroup {
        browser: "Fernhollow".to_owned(),
        data_dir: PathBuf::from("/home/wren/.fernhollow"),
        source: ProfileGroupsError::Database(GroupDatabaseError::NoProfileTable {
            path: PathBuf::from("/home/wren/.fernhollow/Profile Groups/5be0c2d4.sqlite"),
        }),
    });

    let unread = unread(&failure);

    assert_eq!(
        (unread.reach.clone(), unread.line()),
        (
            Reach::Some,
            "some profiles of Fernhollow. One of its profile groups is damaged.".to_owned()
        )
    );
}

#[test]
fn a_profile_skipped_for_its_path_is_named_with_the_path_its_browser_wrote() {
    let failure = RefreshFailure::Catalog(CatalogError::Skipped {
        browser: "Fernhollow".to_owned(),
        data_dir: PathBuf::from("/home/wren/.fernhollow"),
        profile: SkippedProfile {
            name: "Old work".to_owned(),
            written: "Profiles/k2j4.old-work".to_owned(),
        },
    });

    let unread = unread(&failure);

    assert_eq!(
        (unread.line().as_str(), unread.help.as_str()),
        (
            "One Fernhollow profile, “Old work”, was skipped because its folder’s location is \
             incomplete.",
            "“Old work” is stored at Profiles/k2j4.old-work, which is not a full location, so \
             Fernhollow cannot open it either. If its folder still exists, add it again in \
             Fernhollow’s profile manager."
        )
    );
}

#[test]
fn a_whole_browser_not_read_is_named_in_its_line() {
    let failure = chromium(UserDataError::NotChromiumDirectory { path: quillmere() });

    assert_eq!(
        unread(&failure).line(),
        "the profiles of Quillmere. It has no list of profiles yet."
    );
}

#[test]
fn profile_groups_the_launcher_may_not_read_ask_for_read_access_without_the_systems_words() {
    let failure = RefreshFailure::Catalog(CatalogError::ProfileGroup {
        browser: "Fernhollow".to_owned(),
        data_dir: PathBuf::from("/home/wren/.fernhollow"),
        source: ProfileGroupsError::Unlistable {
            path: PathBuf::from("/home/wren/.fernhollow/Profile Groups"),
            source: io::Error::new(io::ErrorKind::PermissionDenied, "Permission denied"),
        },
    });

    assert_eq!(
        told(&unread(&failure)),
        (
            "The launcher may not read its profile groups.",
            "The launcher is not allowed to read Fernhollow’s profile groups in \
             /home/wren/.fernhollow, so some of Fernhollow’s profiles are not shown. Give your \
             account read access to that folder and what it holds, then open the launcher again."
        )
    );
}
