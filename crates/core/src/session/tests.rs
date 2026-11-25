use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::ffi::{OsStr, OsString};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, UNIX_EPOCH};

use tempfile::TempDir;

use crate::catalog::{CatalogError, Profile, ProfileId};
use crate::chromium::UserDataError;
use crate::fixture::{
    Folders, ROOMY, add, at, bytes_of, chromium_dir, executable, firefox_dir, host, launcher_at,
    write_local_state,
};
use crate::icon::{Icon, IconKind};
use crate::installed::{
    Command, Identifier, Installation, InstalledBrowsers, Listing, Match, Registration,
    installations,
};
use crate::instance::{Refusal, Request};
use crate::launch::{LaunchRequest, Link, StartError, Starter};
use crate::layout::{Edit, Folder, FolderIcon, FolderId, Layout, LayoutError, Site, Use};
use crate::limits::{Limits, PathError, SystemLimits};
use crate::session::{
    Arriving, Asking, Browser, Delivered, Opening, RefreshFailure, Session, SessionError, Shown,
    Unruled,
};
use crate::settings::{BrowserId, SettingsEdit, SettingsError, Theme};
use crate::store::{EditError, Store, StoreError};
use crate::table::Family;

struct Listed(RefCell<Vec<Installation>>);

impl InstalledBrowsers for &Listed {
    fn list(&self) -> Vec<Installation> {
        self.0.borrow().clone()
    }
}

#[derive(Default)]
struct Recording(RefCell<Vec<(PathBuf, Vec<OsString>)>>);

impl SystemLimits for &Recording {
    fn length(&self, text: &OsStr) -> usize {
        bytes_of(text)
    }

    fn limits(&self) -> Limits {
        ROOMY
    }
}

impl Starter for &Recording {
    fn start(&self, program: &Path, arguments: &[OsString]) -> Result<(), StartError> {
        self.0
            .borrow_mut()
            .push((program.to_path_buf(), arguments.to_vec()));
        Ok(())
    }
}

struct Registered {
    program: PathBuf,
    data_dir: PathBuf,
}

impl InstalledBrowsers for Registered {
    fn list(&self) -> Vec<Installation> {
        installations([Registration {
            name: "Osprey".to_owned(),
            command: Command {
                program: self.program.clone(),
                leading_arguments: Vec::new(),
            },
            matched: Match::Unlisted {
                candidate_data_dirs: vec![self.data_dir.clone()],
            },
            icon: None,
        }])
    }
}

struct NoProgram;

impl SystemLimits for NoProgram {
    fn length(&self, text: &OsStr) -> usize {
        bytes_of(text)
    }

    fn limits(&self) -> Limits {
        ROOMY
    }
}

impl Starter for NoProgram {
    fn start(&self, program: &Path, _: &[OsString]) -> Result<(), StartError> {
        Err(StartError::NoProgram {
            program: program.to_path_buf(),
        })
    }
}

struct Desk {
    root: TempDir,
    kestrel: PathBuf,
    wolfsbane: PathBuf,
    heronwick: PathBuf,
}

fn desk() -> Desk {
    let root = tempfile::tempdir().unwrap();
    Desk {
        kestrel: chromium_dir(root.path(), "Kestrel"),
        wolfsbane: firefox_dir(root.path(), "Wolfsbane"),
        heronwick: executable(root.path(), "heronwick.AppImage"),
        root,
    }
}

impl Desk {
    fn launcher_dir(&self) -> PathBuf {
        self.root.path().join("launcher")
    }

    fn folders(&self) -> Folders {
        Folders {
            launcher_dir: self.launcher_dir(),
            data_dirs: vec![
                ("brave", self.kestrel.clone()),
                ("firefox", self.wolfsbane.clone()),
                ("vivaldi", self.root.path().join("Vivaldi Never Run")),
            ],
        }
    }

    fn reopened(&self) -> Store {
        Store::open(&launcher_at(&self.launcher_dir()))
    }

    fn added_dir(&self) -> PathBuf {
        chromium_dir(self.root.path(), "Heronwick")
    }
}

fn installation(name: &str, id: &'static str) -> Installation {
    Installation {
        name: name.to_owned(),
        command: Command {
            program: PathBuf::from(format!("/opt/{}/run", name.to_lowercase())),
            leading_arguments: vec![format!("--class={name}")],
        },
        listing: Listing::Known {
            id,
            through: Identifier::ExecutableName("wren-browser"),
        },
        icon: None,
    }
}

fn icon(drawing: &str) -> Icon {
    Icon {
        kind: IconKind::Svg,
        bytes: drawing.as_bytes().into(),
    }
}

fn with_icon(installation: Installation, drawing: &str) -> Installation {
    Installation {
        icon: Some(icon(drawing)),
        ..installation
    }
}

fn installed() -> Listed {
    Listed(RefCell::new(vec![
        installation("Kestrel", "brave"),
        installation("Wolfsbane", "firefox"),
    ]))
}

type Fake<'a, S> = Session<Folders, &'a Listed, S>;

fn start<'a>(desk: &Desk, listed: &'a Listed, recording: &'a Recording) -> Fake<'a, &'a Recording> {
    Session::start(desk.folders(), listed, recording)
}

fn kestrel(desk: &Desk, key: &str) -> ProfileId {
    ProfileId {
        data_dir: desk.kestrel.clone(),
        selector: key.into(),
    }
}

fn names(profiles: &[Profile]) -> Vec<(String, String)> {
    profiles
        .iter()
        .map(|profile| (profile.browser.clone(), profile.name.clone()))
        .collect()
}

fn named(pairs: &[(&str, &str)]) -> Vec<(String, String)> {
    pairs
        .iter()
        .map(|(browser, name)| ((*browser).to_owned(), (*name).to_owned()))
        .collect()
}

fn create(name: &str) -> Edit {
    Edit::CreateFolder {
        name: name.to_owned(),
        icon: FolderIcon::Briefcase,
    }
}

fn opening(link: &str) -> LaunchRequest {
    LaunchRequest {
        private_window: false,
        link: Some(link.parse::<Link>().unwrap()),
    }
}

fn kestrel_site(desk: &Desk, name: &str) -> Site {
    Site {
        host: host(name),
        profile: kestrel(desk, "Profile 4"),
    }
}

fn recorded(layout: &Layout) -> (BTreeMap<ProfileId, Use>, Vec<Site>, Vec<Site>) {
    (
        layout.uses.clone(),
        layout.rules.clone(),
        layout.last_opened.clone(),
    )
}

fn nothing_recorded() -> (BTreeMap<ProfileId, Use>, Vec<Site>, Vec<Site>) {
    (BTreeMap::new(), Vec::new(), Vec::new())
}

fn pin_and_file<I: InstalledBrowsers, S: Starter>(
    session: &mut Session<Folders, I, S>,
    profile: &ProfileId,
) {
    for edit in [
        create("Tidewater"),
        Edit::File {
            profile: profile.clone(),
            folder: FolderId(1),
        },
        Edit::Pin(profile.clone()),
    ] {
        session.edit_layout(&edit).unwrap();
    }
}

fn kept(store: &Store) -> (Vec<ProfileId>, BTreeMap<ProfileId, FolderId>) {
    (store.layout().pinned.clone(), store.layout().filed.clone())
}

fn pinned_and_filed(profile: &ProfileId) -> (Vec<ProfileId>, BTreeMap<ProfileId, FolderId>) {
    (
        vec![profile.clone()],
        BTreeMap::from([(profile.clone(), FolderId(1))]),
    )
}

fn block_launcher_dir(desk: &Desk) {
    fs::write(desk.launcher_dir(), "a file in the way").unwrap();
}

#[test]
fn starting_reads_the_profiles_of_a_chromium_and_a_firefox_folder() {
    let (desk, listed, recording) = (desk(), installed(), Recording::default());

    let session = start(&desk, &listed, &recording);

    assert_eq!(
        names(session.profiles()),
        named(&[("Kestrel", "Brackenfold"), ("Wolfsbane", "Gullhaven")])
    );
}

#[test]
fn starting_over_folders_that_read_cleanly_reports_no_failure() {
    let (desk, listed, recording) = (desk(), installed(), Recording::default());

    let session = start(&desk, &listed, &recording);

    assert!(session.failures().is_empty(), "{:?}", session.failures());
}

#[test]
fn starting_opens_the_database_with_the_layout_it_holds() {
    let desk = desk();
    {
        let mut store = desk.reopened();
        store
            .edit_layout(&create("Harbour"), &BTreeSet::new(), &BTreeSet::new())
            .unwrap();
    }
    let (listed, recording) = (installed(), Recording::default());

    let session = start(&desk, &listed, &recording);

    assert_eq!(
        session.layout().folders,
        [Folder {
            id: FolderId(1),
            name: "Harbour".to_owned(),
            icon: FolderIcon::Briefcase,
        }]
    );
}

#[test]
fn each_browser_found_is_listed_once_with_its_family() {
    let (desk, recording) = (desk(), Recording::default());
    let listed = Listed(RefCell::new(vec![
        installation("Kestrel", "brave"),
        installation("Wolfsbane", "firefox"),
        installation("Wolfsbane", "firefox"),
    ]));

    let session = start(&desk, &listed, &recording);

    assert_eq!(
        session.browsers(),
        [
            Browser {
                name: "Kestrel".to_owned(),
                family: Some(Family::Chromium),
                icon: None,
            },
            Browser {
                name: "Wolfsbane".to_owned(),
                family: Some(Family::Firefox),
                icon: None,
            },
        ]
    );
}

#[test]
fn each_profile_carries_the_icon_of_the_browser_installation_that_lists_it() {
    let (desk, recording) = (desk(), Recording::default());
    let listed = Listed(RefCell::new(vec![
        with_icon(installation("Kestrel", "brave"), "<svg id=\"kestrel\"/>"),
        installation("Wolfsbane", "firefox"),
    ]));

    let session = start(&desk, &listed, &recording);

    assert_eq!(
        session
            .profiles()
            .iter()
            .map(|profile| (profile.name.as_str(), profile.icon.clone()))
            .collect::<Vec<_>>(),
        [
            ("Brackenfold", Some(icon("<svg id=\"kestrel\"/>"))),
            ("Gullhaven", None),
        ]
    );
}

#[test]
fn each_browser_found_is_listed_with_its_installations_icon() {
    let (desk, recording) = (desk(), Recording::default());
    let listed = Listed(RefCell::new(vec![with_icon(
        installation("Kestrel", "brave"),
        "<svg id=\"kestrel\"/>",
    )]));

    let session = start(&desk, &listed, &recording);

    assert_eq!(
        session.browsers(),
        [Browser {
            name: "Kestrel".to_owned(),
            family: Some(Family::Chromium),
            icon: Some(icon("<svg id=\"kestrel\"/>")),
        }]
    );
}

#[test]
fn two_installations_of_one_name_and_family_with_other_icons_are_listed_once_with_the_first_icon() {
    let (desk, recording) = (desk(), Recording::default());
    let listed = Listed(RefCell::new(vec![
        with_icon(installation("Wolfsbane", "firefox"), "<svg id=\"native\"/>"),
        with_icon(
            installation("Wolfsbane", "firefox"),
            "<svg id=\"flatpak\"/>",
        ),
    ]));

    let session = start(&desk, &listed, &recording);

    assert_eq!(
        session.browsers(),
        [Browser {
            name: "Wolfsbane".to_owned(),
            family: Some(Family::Firefox),
            icon: Some(icon("<svg id=\"native\"/>")),
        }]
    );
}

#[test]
fn a_browser_the_table_does_not_list_is_listed_with_the_family_its_folder_has() {
    let (desk, recording) = (desk(), Recording::default());
    let listed = Listed(RefCell::new(vec![Installation {
        listing: Listing::Unlisted {
            family: Family::Firefox,
            data_dir: desk.wolfsbane.clone(),
        },
        ..installation("Osprey", "firefox")
    }]));

    let session = start(&desk, &listed, &recording);

    assert_eq!(
        session.browsers(),
        [Browser {
            name: "Osprey".to_owned(),
            family: Some(Family::Firefox),
            icon: None,
        }]
    );
}

#[test]
fn a_browser_added_by_hand_whose_folder_cannot_be_read_is_listed_with_no_family() {
    let (desk, recording) = (desk(), Recording::default());
    let listed = Listed(RefCell::new(Vec::new()));
    let mut session = start(&desk, &listed, &recording);
    let added_dir = desk.added_dir();
    session
        .edit_settings(&add(&desk.heronwick, &added_dir))
        .unwrap();
    fs::remove_file(added_dir.join("Local State")).unwrap();

    session.refresh();

    assert_eq!(
        session.browsers(),
        [Browser {
            name: "heronwick".to_owned(),
            family: None,
            icon: None,
        }]
    );
}

#[test]
fn a_browser_whose_path_holds_a_name_longer_than_the_system_allows_is_refused_and_not_added() {
    let (desk, recording) = (desk(), Recording::default());
    let listed = Listed(RefCell::new(Vec::new()));
    let mut session = start(&desk, &listed, &recording);
    let data_dir = desk.root.path().join("h".repeat(256));

    let refused = session.edit_settings(&add(&desk.heronwick, &data_dir));

    assert!(matches!(
        refused,
        Err(SessionError::Path(PathError::NameTooLong { .. }))
    ));
    assert_eq!(session.settings().added, []);
}

#[test]
fn a_data_folder_a_found_browser_reads_is_refused_naming_that_browser_and_not_added() {
    let (desk, recording) = (desk(), Recording::default());
    let listed = installed();
    let mut session = start(&desk, &listed, &recording);
    fs::create_dir(desk.kestrel.join("Default")).unwrap();
    let through_parent = desk.kestrel.join("Default").join("..");

    let refused = session.edit_settings(&add(&desk.heronwick, &through_parent));

    assert!(
        matches!(
            &refused,
            Err(SessionError::DataDirFound { name, data_dir })
                if name == "Kestrel" && *data_dir == through_parent
        ),
        "{refused:?}"
    );
    assert_eq!(session.settings().added, []);
}

#[test]
fn an_installation_naming_no_entry_of_the_table_is_not_listed() {
    let (desk, recording) = (desk(), Recording::default());
    let listed = Listed(RefCell::new(vec![installation("Osprey", "osprey")]));

    let session = start(&desk, &listed, &recording);

    assert_eq!(session.browsers(), []);
}

#[test]
fn a_browser_added_by_hand_is_listed_with_the_family_its_folder_has() {
    let (desk, recording) = (desk(), Recording::default());
    let listed = Listed(RefCell::new(Vec::new()));
    let mut session = start(&desk, &listed, &recording);

    session
        .edit_settings(&add(&desk.heronwick, &desk.added_dir()))
        .unwrap();

    assert_eq!(
        session.browsers(),
        [Browser {
            name: "heronwick".to_owned(),
            family: Some(Family::Chromium),
            icon: None,
        }]
    );
}

#[test]
fn a_browser_installed_and_never_run_is_listed_with_no_profiles() {
    let (desk, recording) = (desk(), Recording::default());
    let listed = Listed(RefCell::new(vec![installation("Vivaldi", "vivaldi")]));

    let session = start(&desk, &listed, &recording);

    assert_eq!(
        (session.browsers(), session.profiles().len()),
        (
            [Browser {
                name: "Vivaldi".to_owned(),
                family: Some(Family::Chromium),
                icon: None,
            }]
            .as_slice(),
            0
        )
    );
}

#[test]
fn no_browser_installed_lists_no_browser() {
    let (desk, recording) = (desk(), Recording::default());
    let listed = Listed(RefCell::new(Vec::new()));

    let session = start(&desk, &listed, &recording);

    assert_eq!(session.browsers(), []);
}

#[test]
fn a_profile_added_to_a_folder_between_two_refreshes_appears() {
    let (desk, listed, recording) = (desk(), installed(), Recording::default());
    let mut session = start(&desk, &listed, &recording);
    write_local_state(
        &desk.kestrel,
        &[("Profile 4", "Brackenfold"), ("Profile 9", "Saltmarsh")],
    );

    session.refresh();

    assert_eq!(
        names(session.profiles()),
        named(&[
            ("Kestrel", "Brackenfold"),
            ("Kestrel", "Saltmarsh"),
            ("Wolfsbane", "Gullhaven"),
        ])
    );
}

#[test]
fn a_refresh_that_finds_a_new_profile_reports_a_change() {
    let (desk, listed, recording) = (desk(), installed(), Recording::default());
    let mut session = start(&desk, &listed, &recording);
    write_local_state(
        &desk.kestrel,
        &[("Profile 4", "Brackenfold"), ("Profile 9", "Saltmarsh")],
    );

    assert_eq!(session.refresh(), Shown::Changed);
}

#[test]
fn a_refresh_that_finds_nothing_new_reports_no_change() {
    let (desk, listed, recording) = (desk(), installed(), Recording::default());
    let mut session = start(&desk, &listed, &recording);

    assert_eq!(session.refresh(), Shown::Unchanged);
}

#[test]
fn a_refresh_that_finds_the_same_failure_again_reports_no_change() {
    let (desk, listed, recording) = (desk(), installed(), Recording::default());
    fs::write(desk.kestrel.join("Local State"), "{ damaged").unwrap();
    let mut session = start(&desk, &listed, &recording);

    assert_eq!(session.refresh(), Shown::Unchanged);
}

#[test]
fn a_refresh_that_finds_a_new_browser_without_profiles_reports_a_change() {
    let (desk, listed, recording) = (desk(), installed(), Recording::default());
    let mut session = start(&desk, &listed, &recording);
    listed
        .0
        .borrow_mut()
        .push(installation("Vivaldi", "vivaldi"));

    assert_eq!(session.refresh(), Shown::Changed);
}

#[test]
fn a_refresh_that_finds_another_icon_for_a_browser_reports_a_change() {
    let (desk, recording) = (desk(), Recording::default());
    let listed = Listed(RefCell::new(vec![with_icon(
        installation("Vivaldi", "vivaldi"),
        "<svg id=\"vivaldi-red\"/>",
    )]));
    let mut session = start(&desk, &listed, &recording);
    listed.0.borrow_mut()[0] = with_icon(
        installation("Vivaldi", "vivaldi"),
        "<svg id=\"vivaldi-blue\"/>",
    );

    assert_eq!(session.refresh(), Shown::Changed);
}

#[test]
fn a_refresh_that_finds_a_failure_for_another_reason_reports_a_change() {
    let (desk, listed, recording) = (desk(), installed(), Recording::default());
    let mut session = start(&desk, &listed, &recording);
    let added_dir = desk.added_dir();
    session
        .edit_settings(&add(&desk.heronwick, &added_dir))
        .unwrap();
    fs::remove_file(added_dir.join("Local State")).unwrap();
    session.refresh();
    fs::remove_dir(&added_dir).unwrap();

    assert_eq!(session.refresh(), Shown::Changed);
}

#[test]
fn a_profile_removed_from_a_folder_disappears_and_its_pin_leaves_the_layout() {
    let (desk, listed, recording) = (desk(), installed(), Recording::default());
    let mut session = start(&desk, &listed, &recording);
    session
        .edit_layout(&Edit::Pin(kestrel(&desk, "Profile 4")))
        .unwrap();
    write_local_state(&desk.kestrel, &[("Profile 9", "Saltmarsh")]);

    session.refresh();

    assert_eq!(
        (names(session.profiles()), session.layout().pinned.clone()),
        (
            named(&[("Kestrel", "Saltmarsh"), ("Wolfsbane", "Gullhaven")]),
            Vec::new()
        )
    );
}

#[test]
fn a_link_whose_rule_named_a_profile_since_removed_is_asked_for_with_its_rule_gone() {
    let (desk, listed, recording) = (desk(), installed(), Recording::default());
    let link: Link = "https://tessel.example/ledger".parse().unwrap();
    let mut session = start(&desk, &listed, &recording);
    let _ = session
        .launch(
            &kestrel(&desk, "Profile 4"),
            &opening(link.as_str()),
            at(1_716_942_211, 0),
            true,
        )
        .unwrap();
    write_local_state(&desk.kestrel, &[("Profile 9", "Saltmarsh")]);

    session.refresh();

    assert_eq!(
        (session.layout().rules.clone(), session.arriving(&link)),
        (Vec::new(), Arriving::RuleGone)
    );
}

#[test]
fn a_refresh_writes_nothing_to_the_database() {
    let (desk, listed, recording) = (desk(), installed(), Recording::default());
    let mut session = start(&desk, &listed, &recording);
    session
        .edit_layout(&Edit::Pin(kestrel(&desk, "Profile 4")))
        .unwrap();
    write_local_state(&desk.kestrel, &[("Profile 9", "Saltmarsh")]);

    session.refresh();
    drop(session);

    assert_eq!(
        desk.reopened().layout().pinned,
        [kestrel(&desk, "Profile 4")]
    );
}

#[test]
fn the_failures_of_a_refresh_name_the_browser_and_the_folder_that_could_not_be_read() {
    let (desk, listed, recording) = (desk(), installed(), Recording::default());
    let mut session = start(&desk, &listed, &recording);
    let added_dir = desk.added_dir();
    session
        .edit_settings(&add(&desk.heronwick, &added_dir))
        .unwrap();
    fs::write(desk.kestrel.join("Local State"), "{ damaged").unwrap();
    fs::remove_file(added_dir.join("Local State")).unwrap();

    session.refresh();

    assert_eq!(
        session
            .failures()
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>(),
        [
            format!(
                "The profiles of Kestrel in {} cannot be read",
                desk.kestrel.display()
            ),
            format!(
                "The profiles of heronwick, a browser added by hand, in {} cannot be read",
                added_dir.display()
            ),
        ]
    );
}

#[test]
fn a_failure_of_a_refresh_keeps_its_reason() {
    let (desk, listed, recording) = (desk(), installed(), Recording::default());
    fs::write(desk.kestrel.join("Local State"), "{ damaged").unwrap();

    let session = start(&desk, &listed, &recording);

    assert!(
        matches!(
            session.failures(),
            [RefreshFailure::Catalog(CatalogError::Chromium {
                source: UserDataError::Refused { path, .. },
                ..
            })] if *path == desk.kestrel.join("Local State")
        ),
        "{:?}",
        session.failures()
    );
}

#[test]
fn a_folder_that_could_not_be_read_keeps_its_pins_and_filed_profiles_through_an_edit_and_a_reopen()
{
    let (desk, listed, recording) = (desk(), installed(), Recording::default());
    let mut session = start(&desk, &listed, &recording);
    pin_and_file(&mut session, &kestrel(&desk, "Profile 4"));
    fs::write(desk.kestrel.join("Local State"), "{ damaged").unwrap();
    session.refresh();

    session.edit_layout(&create("Kiln")).unwrap();
    drop(session);

    assert_eq!(
        kept(&desk.reopened()),
        pinned_and_filed(&kestrel(&desk, "Profile 4"))
    );
}

#[test]
fn a_folder_that_could_not_be_read_keeps_its_pins_and_filed_profiles_in_memory() {
    let (desk, listed, recording) = (desk(), installed(), Recording::default());
    let mut session = start(&desk, &listed, &recording);
    pin_and_file(&mut session, &kestrel(&desk, "Profile 4"));
    fs::write(desk.kestrel.join("Local State"), "{ damaged").unwrap();

    session.refresh();

    assert_eq!(
        (
            session.layout().pinned.clone(),
            session.layout().filed.clone()
        ),
        pinned_and_filed(&kestrel(&desk, "Profile 4"))
    );
}

#[test]
fn a_browser_added_by_hand_that_could_not_be_read_keeps_its_pins_through_an_edit_and_a_reopen() {
    let (desk, listed, recording) = (desk(), installed(), Recording::default());
    let mut session = start(&desk, &listed, &recording);
    let added_dir = desk.added_dir();
    session
        .edit_settings(&add(&desk.heronwick, &added_dir))
        .unwrap();
    let added = ProfileId {
        data_dir: added_dir.clone(),
        selector: "Profile 4".into(),
    };
    pin_and_file(&mut session, &added);
    fs::remove_file(added_dir.join("Local State")).unwrap();
    session.refresh();

    session.edit_layout(&create("Kiln")).unwrap();
    drop(session);

    assert_eq!(kept(&desk.reopened()), pinned_and_filed(&added));
}

#[test]
fn a_browser_the_table_does_not_list_whose_profile_file_is_damaged_keeps_its_pins_through_an_edit_and_a_reopen()
 {
    let (desk, recording) = (desk(), Recording::default());
    let osprey = chromium_dir(desk.root.path(), "Osprey");
    let registered = Registered {
        program: desk.heronwick.clone(),
        data_dir: osprey.clone(),
    };
    let mut session = Session::start(desk.folders(), registered, &recording);
    let profile = ProfileId {
        data_dir: osprey.clone(),
        selector: "Profile 4".into(),
    };
    pin_and_file(&mut session, &profile);
    fs::write(osprey.join("Local State"), "{ damaged").unwrap();
    session.refresh();

    session.edit_layout(&create("Kiln")).unwrap();
    drop(session);

    assert_eq!(kept(&desk.reopened()), pinned_and_filed(&profile));
}

#[test]
fn a_profile_gone_from_a_folder_that_was_read_loses_its_pin_through_an_edit_and_a_reopen() {
    let (desk, listed, recording) = (desk(), installed(), Recording::default());
    let mut session = start(&desk, &listed, &recording);
    pin_and_file(&mut session, &kestrel(&desk, "Profile 4"));
    write_local_state(&desk.kestrel, &[("Profile 9", "Saltmarsh")]);
    session.refresh();

    session.edit_layout(&create("Kiln")).unwrap();
    drop(session);

    assert_eq!(kept(&desk.reopened()), (Vec::new(), BTreeMap::new()));
}

#[test]
fn a_layout_edit_is_applied_and_shown() {
    let (desk, listed, recording) = (desk(), installed(), Recording::default());
    let mut session = start(&desk, &listed, &recording);

    session
        .edit_layout(&Edit::Pin(kestrel(&desk, "Profile 4")))
        .unwrap();

    assert_eq!(session.layout().pinned, [kestrel(&desk, "Profile 4")]);
}

#[test]
fn a_layout_edit_naming_a_profile_outside_the_catalog_is_refused_and_changes_nothing() {
    let (desk, listed, recording) = (desk(), installed(), Recording::default());
    let mut session = start(&desk, &listed, &recording);
    session
        .edit_layout(&Edit::Pin(kestrel(&desk, "Profile 4")))
        .unwrap();

    let refused = session.edit_layout(&Edit::Pin(kestrel(&desk, "Profile 9")));

    assert!(
        matches!(
            &refused,
            Err(SessionError::Edit(EditError::Layout(LayoutError::NoSuchProfile { profile })))
                if *profile == kestrel(&desk, "Profile 9")
        ),
        "{refused:?}"
    );
    assert_eq!(session.layout().pinned, [kestrel(&desk, "Profile 4")]);
}

#[test]
fn a_settings_edit_is_applied_and_shown() {
    let (desk, listed, recording) = (desk(), installed(), Recording::default());
    let mut session = start(&desk, &listed, &recording);

    session
        .edit_settings(&SettingsEdit::ChooseTheme(Theme::Dark))
        .unwrap();

    assert_eq!(session.settings().theme, Theme::Dark);
}

#[test]
fn a_refused_settings_edit_changes_nothing() {
    let (desk, listed, recording) = (desk(), installed(), Recording::default());
    let mut session = start(&desk, &listed, &recording);
    session
        .edit_settings(&SettingsEdit::ChooseTheme(Theme::Light))
        .unwrap();
    let settings = session.settings().clone();

    let refused = session.edit_settings(&SettingsEdit::RemoveBrowser(BrowserId(4)));

    assert!(
        matches!(
            &refused,
            Err(SessionError::Edit(EditError::Settings(
                SettingsError::NoSuchBrowser {
                    browser: BrowserId(4)
                }
            )))
        ),
        "{refused:?}"
    );
    assert_eq!(session.settings(), &settings);
}

#[test]
fn adding_a_browser_by_hand_reads_its_profiles() {
    let (desk, listed, recording) = (desk(), installed(), Recording::default());
    let mut session = start(&desk, &listed, &recording);

    session
        .edit_settings(&add(&desk.heronwick, &desk.added_dir()))
        .unwrap();

    assert_eq!(
        names(session.profiles()),
        named(&[
            ("Kestrel", "Brackenfold"),
            ("Wolfsbane", "Gullhaven"),
            ("heronwick", "Brackenfold"),
        ])
    );
}

#[test]
fn removing_a_browser_added_by_hand_takes_its_profiles_away() {
    let (desk, listed, recording) = (desk(), installed(), Recording::default());
    let mut session = start(&desk, &listed, &recording);
    session
        .edit_settings(&add(&desk.heronwick, &desk.added_dir()))
        .unwrap();

    session
        .edit_settings(&SettingsEdit::RemoveBrowser(BrowserId(1)))
        .unwrap();

    assert_eq!(
        names(session.profiles()),
        named(&[("Kestrel", "Brackenfold"), ("Wolfsbane", "Gullhaven")])
    );
}

#[test]
fn a_settings_edit_that_leaves_the_added_browsers_alone_reads_no_browser_again() {
    let (desk, listed, recording) = (desk(), installed(), Recording::default());
    let mut session = start(&desk, &listed, &recording);
    write_local_state(&desk.kestrel, &[("Profile 9", "Saltmarsh")]);

    session
        .edit_settings(&SettingsEdit::SetCloseAfterLaunch(true))
        .unwrap();

    assert_eq!(
        names(session.profiles()),
        named(&[("Kestrel", "Brackenfold"), ("Wolfsbane", "Gullhaven")])
    );
}

#[test]
fn a_refused_addition_of_a_browser_reads_no_browser_again() {
    let (desk, listed, recording) = (desk(), installed(), Recording::default());
    let mut session = start(&desk, &listed, &recording);
    write_local_state(&desk.kestrel, &[("Profile 9", "Saltmarsh")]);

    let refused =
        session.edit_settings(&add(&desk.root.path().join("marrowby"), &desk.added_dir()));

    assert!(
        matches!(
            &refused,
            Err(SessionError::Edit(EditError::Settings(
                SettingsError::NotAnExecutable { .. }
            )))
        ),
        "{refused:?}"
    );
    assert_eq!(
        names(session.profiles()),
        named(&[("Kestrel", "Brackenfold"), ("Wolfsbane", "Gullhaven")])
    );
}

#[test]
fn the_session_names_the_folder_the_launcher_keeps_its_data_in() {
    let (desk, listed, recording) = (desk(), installed(), Recording::default());

    let session = start(&desk, &listed, &recording);

    assert_eq!(session.launcher_dir(), Some(desk.launcher_dir().as_path()));
}

#[test]
fn a_database_that_failed_to_open_refuses_every_edit_with_its_failure() {
    let (desk, listed, recording) = (desk(), installed(), Recording::default());
    block_launcher_dir(&desk);
    let mut session = start(&desk, &listed, &recording);
    let failure = Arc::clone(session.store_failure().unwrap());
    let refused_with_the_failure = |refused: &Result<(), SessionError>| matches!(refused, Err(SessionError::Edit(EditError::Unavailable(kept))) if Arc::ptr_eq(kept, &failure));

    let undo = Layout {
        folders: vec![Folder {
            id: FolderId(1),
            name: "Harbour".to_owned(),
            icon: FolderIcon::Star,
        }],
        ..Layout::default()
    }
    .deleting(FolderId(1))
    .unwrap()
    .1;
    let layout_edits = [
        create("Tidewater"),
        Edit::Pin(kestrel(&desk, "Profile 4")),
        Edit::SetFolderIcon {
            folder: FolderId(1),
            icon: FolderIcon::Music,
        },
        Edit::RestoreFolder(undo),
        Edit::SetRule(kestrel_site(&desk, "mail.larchmere.example")),
        Edit::RemoveRule(host("mail.larchmere.example")),
    ]
    .map(|edit| session.edit_layout(&edit));
    let deleted = session.delete_folder(FolderId(1)).map(drop);
    let settings_edits = [
        SettingsEdit::ChooseTheme(Theme::Dark),
        add(&desk.heronwick, &desk.added_dir()),
    ]
    .map(|edit| session.edit_settings(&edit));

    assert!(
        matches!(&*failure, StoreError::LauncherDirUncreatable { path, .. } if *path == desk.launcher_dir()),
        "{failure:?}"
    );
    for refused in layout_edits.iter().chain(&settings_edits).chain([&deleted]) {
        assert!(refused_with_the_failure(refused), "{refused:?}");
    }
}

#[test]
fn a_database_that_failed_to_open_leaves_the_catalog_readable() {
    let (desk, listed, recording) = (desk(), installed(), Recording::default());
    block_launcher_dir(&desk);

    let session = start(&desk, &listed, &recording);

    assert_eq!(
        names(session.profiles()),
        named(&[("Kestrel", "Brackenfold"), ("Wolfsbane", "Gullhaven")])
    );
}

#[test]
fn a_database_that_failed_to_open_leaves_the_catalog_launchable_and_records_nothing() {
    let (desk, listed, recording) = (desk(), installed(), Recording::default());
    block_launcher_dir(&desk);
    let mut session = start(&desk, &listed, &recording);

    let launched = session
        .launch(
            &kestrel(&desk, "Profile 4"),
            &opening("https://mail.larchmere.example/inbox"),
            at(1_700_000_000, 0),
            true,
        )
        .unwrap();

    assert!(launched.unrecorded.is_none(), "{launched:?}");
    assert_eq!(recording.0.borrow().len(), 1);
    assert_eq!(recorded(session.layout()), nothing_recorded());
}

#[test]
fn a_launch_starts_the_profiles_program_with_its_argument_list() {
    let (desk, listed, recording) = (desk(), installed(), Recording::default());
    let mut session = start(&desk, &listed, &recording);
    let request = LaunchRequest {
        private_window: true,
        link: Some("https://birchgate.example/ledger".parse::<Link>().unwrap()),
    };

    let launched = session
        .launch(
            &kestrel(&desk, "Profile 4"),
            &request,
            at(1_700_000_000, 0),
            false,
        )
        .unwrap();
    assert!(launched.unrecorded.is_none(), "{launched:?}");

    assert_eq!(
        recording.0.into_inner(),
        [(
            PathBuf::from("/opt/kestrel/run"),
            [
                "--class=Kestrel",
                "--profile-directory=Profile 4",
                "--incognito",
                "https://birchgate.example/ledger"
            ]
            .map(OsString::from)
            .to_vec()
        )]
    );
}

#[test]
fn a_launch_of_a_profile_outside_the_catalog_is_refused_and_starts_nothing() {
    let (desk, listed, recording) = (desk(), installed(), Recording::default());
    let mut session = start(&desk, &listed, &recording);

    let refused = session.launch(
        &kestrel(&desk, "Profile 9"),
        &LaunchRequest::default(),
        at(1_700_000_000, 0),
        false,
    );

    assert!(
        matches!(&refused, Err(SessionError::NoSuchProfile { profile }) if *profile == kestrel(&desk, "Profile 9")),
        "{refused:?}"
    );
    assert!(recording.0.borrow().is_empty());
}

#[test]
fn a_launch_whose_program_cannot_be_started_reports_the_start_failure() {
    let (desk, listed) = (desk(), installed());
    let mut session = Session::start(desk.folders(), &listed, NoProgram);

    let failed = session.launch(
        &kestrel(&desk, "Profile 4"),
        &opening("https://mail.larchmere.example/inbox"),
        at(1_700_000_000, 0),
        true,
    );

    assert!(
        matches!(
            &failed,
            Err(SessionError::Start(StartError::NoProgram { program })) if *program == Path::new("/opt/kestrel/run")
        ),
        "{failed:?}"
    );
    assert_eq!(recorded(session.layout()), nothing_recorded());
    drop(session);
    assert_eq!(recorded(desk.reopened().layout()), nothing_recorded());
}

#[test]
fn a_launch_that_started_records_the_use_the_host_and_the_rule_asked_for() {
    let (desk, listed, recording) = (desk(), installed(), Recording::default());
    let mut session = start(&desk, &listed, &recording);

    let launched = session
        .launch(
            &kestrel(&desk, "Profile 4"),
            &opening("https://mail.larchmere.example/inbox"),
            at(1_716_942_211, 500),
            true,
        )
        .unwrap();
    assert!(launched.unrecorded.is_none(), "{launched:?}");
    let shown = recorded(session.layout());
    drop(session);

    let expected = (
        BTreeMap::from([(
            kestrel(&desk, "Profile 4"),
            Use {
                last: at(1_716_942_211, 500),
                count: 1,
            },
        )]),
        vec![kestrel_site(&desk, "mail.larchmere.example")],
        vec![kestrel_site(&desk, "mail.larchmere.example")],
    );
    assert_eq!(
        (shown, recorded(desk.reopened().layout())),
        (expected.clone(), expected)
    );
}

#[test]
fn a_launch_with_a_link_and_without_always_records_the_host_and_no_rule() {
    let (desk, listed, recording) = (desk(), installed(), Recording::default());
    let mut session = start(&desk, &listed, &recording);

    let launched = session
        .launch(
            &kestrel(&desk, "Profile 4"),
            &opening("https://docs.larchmere.example/sheet"),
            at(1_716_942_211, 0),
            false,
        )
        .unwrap();

    assert!(launched.unrecorded.is_none(), "{launched:?}");
    assert_eq!(
        (&session.layout().rules, &session.layout().last_opened),
        (
            &Vec::new(),
            &vec![kestrel_site(&desk, "docs.larchmere.example")]
        )
    );
}

#[test]
fn a_launch_at_a_time_before_1970_starts_the_browser_and_reports_the_use_not_kept() {
    let (desk, listed, recording) = (desk(), installed(), Recording::default());
    let mut session = start(&desk, &listed, &recording);
    let before = UNIX_EPOCH - Duration::from_secs(30);

    let launched = session
        .launch(
            &kestrel(&desk, "Profile 4"),
            &LaunchRequest::default(),
            before,
            false,
        )
        .unwrap();

    assert!(
        matches!(&launched.unrecorded, Some(EditError::BeforeEpoch { at }) if *at == before),
        "{launched:?}"
    );
    assert_eq!(recording.0.borrow().len(), 1);
    assert_eq!(recorded(session.layout()), nothing_recorded());
}

fn rule_for_tessel<I: InstalledBrowsers, S: Starter>(
    desk: &Desk,
    session: &mut Session<Folders, I, S>,
) {
    session
        .edit_layout(&Edit::SetRule(kestrel_site(desk, "tessel.example")))
        .unwrap();
}

#[test]
fn a_link_whose_site_has_a_rule_starts_that_profile_with_the_link_and_records_it() {
    let (desk, listed, recording) = (desk(), installed(), Recording::default());
    let mut session = start(&desk, &listed, &recording);
    rule_for_tessel(&desk, &mut session);

    let delivered = session.deliver(
        "https://tessel.example/ledger".parse().unwrap(),
        at(1_716_942_211, 0),
    );

    assert!(
        matches!(&delivered, Delivered::Started(launched) if launched.unrecorded.is_none()),
        "{delivered:?}"
    );
    assert_eq!(
        (recording.0.borrow().clone(), recorded(session.layout())),
        (
            vec![(
                PathBuf::from("/opt/kestrel/run"),
                [
                    "--class=Kestrel",
                    "--profile-directory=Profile 4",
                    "https://tessel.example/ledger"
                ]
                .map(OsString::from)
                .to_vec()
            )],
            (
                BTreeMap::from([(
                    kestrel(&desk, "Profile 4"),
                    Use {
                        last: at(1_716_942_211, 0),
                        count: 1,
                    },
                )]),
                vec![kestrel_site(&desk, "tessel.example")],
                vec![kestrel_site(&desk, "tessel.example")],
            )
        )
    );
}

#[test]
fn a_link_whose_rules_profile_fails_to_start_is_asked_for_with_the_reason_and_keeps_its_rule() {
    let (desk, listed) = (desk(), installed());
    let mut session = Session::start(desk.folders(), &listed, NoProgram);
    rule_for_tessel(&desk, &mut session);

    let delivered = session.deliver(
        "https://tessel.example/ledger".parse().unwrap(),
        at(1_716_942_211, 0),
    );

    assert!(
        matches!(
            &delivered,
            Delivered::Asking(Asking {
                link,
                unruled: Some(Unruled::NotStarted {
                    profile,
                    error: SessionError::Start(StartError::NoProgram { .. }),
                }),
            }) if link.as_str() == "https://tessel.example/ledger"
                && *profile == kestrel(&desk, "Profile 4")
        ),
        "{delivered:?}"
    );
    drop(session);
    assert_eq!(
        desk.reopened().layout().rules,
        vec![kestrel_site(&desk, "tessel.example")]
    );
}

type Case = (
    Option<bool>,
    Vec<Request>,
    bool,
    Option<&'static str>,
    Option<Refusal>,
    usize,
);

#[test]
fn a_window_opens_at_start_only_for_what_no_rule_could_start() {
    let ruled = || Request::Open("https://tessel.example/ledger".parse().unwrap());
    let unruled = || Request::Open("https://harbor.example/dock".parse().unwrap());
    let cases: [Case; 10] = [
        (None, vec![ruled()], false, None, None, 1),
        (None, vec![ruled(), ruled()], false, None, None, 2),
        (None, vec![Request::Show], true, None, None, 0),
        (None, vec![ruled(), Request::Show], true, None, None, 1),
        (
            None,
            vec![ruled(), unruled()],
            true,
            Some("https://harbor.example/dock"),
            None,
            1,
        ),
        (
            None,
            vec![Request::Refused(Refusal::NotALink), ruled()],
            true,
            None,
            Some(Refusal::NotALink),
            1,
        ),
        (Some(false), vec![], true, None, None, 0),
        (Some(false), vec![ruled()], true, None, None, 1),
        (Some(true), vec![], true, None, None, 0),
        (Some(true), vec![ruled()], false, None, None, 1),
    ];

    for (plain, requests, window, asking, refused, starts) in cases {
        let (desk, listed, recording) = (desk(), installed(), Recording::default());
        let mut session = start(&desk, &listed, &recording);
        rule_for_tessel(&desk, &mut session);
        let mut opening = Opening::default();

        for request in requests.clone() {
            session.arrive(&mut opening, request, at(1_716_942_211, 0));
        }
        if let Some(links_by_callback) = plain {
            opening.started_plainly(links_by_callback);
        }

        assert_eq!(
            (
                opening.window,
                opening.asking.as_ref().map(|asking| asking.link.as_str()),
                opening.refused,
                recording.0.borrow().len()
            ),
            (window, asking, refused, starts),
            "{plain:?} {requests:?}"
        );
    }
}

#[test]
fn deleting_a_folder_gives_back_a_value_that_restores_it() {
    let (desk, listed, recording) = (desk(), installed(), Recording::default());
    let mut session = start(&desk, &listed, &recording);
    pin_and_file(&mut session, &kestrel(&desk, "Profile 4"));
    let before = session.layout().folders.clone();

    let undo = session.delete_folder(FolderId(1)).unwrap();
    let deleted = session.layout().clone();
    session.edit_layout(&Edit::RestoreFolder(undo)).unwrap();

    assert_eq!(
        (
            before,
            deleted.folders,
            deleted.filed,
            session.layout().folders.clone(),
            session.layout().filed.clone()
        ),
        (
            vec![Folder {
                id: FolderId(1),
                name: "Tidewater".to_owned(),
                icon: FolderIcon::Briefcase,
            }],
            Vec::new(),
            BTreeMap::new(),
            vec![Folder {
                id: FolderId(1),
                name: "Tidewater".to_owned(),
                icon: FolderIcon::Briefcase,
            }],
            BTreeMap::from([(kestrel(&desk, "Profile 4"), FolderId(1))])
        )
    );
}

#[test]
fn restoring_a_folder_after_another_of_its_name_was_made_is_refused_and_changes_nothing() {
    let (desk, listed, recording) = (desk(), installed(), Recording::default());
    let mut session = start(&desk, &listed, &recording);
    pin_and_file(&mut session, &kestrel(&desk, "Profile 4"));
    let undo = session.delete_folder(FolderId(1)).unwrap();
    session.edit_layout(&create("tidewater")).unwrap();
    let layout = session.layout().clone();

    let refused = session.edit_layout(&Edit::RestoreFolder(undo));

    assert!(
        matches!(
            &refused,
            Err(SessionError::Edit(EditError::Layout(LayoutError::NameReturned { name })))
                if name == "Tidewater"
        ),
        "{refused:?}"
    );
    assert_eq!(session.layout(), &layout);
}
