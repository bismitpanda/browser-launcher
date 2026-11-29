use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use std::{fs, thread};

use tempfile::TempDir;

use crate::catalog::{CatalogError, Origin, Profile, ProfileId};
use crate::chromium::UserDataError;
use crate::fixture::{
    Folders, ROOMY, Unguarded, add, at, bytes_of, chromium_dir, executable, firefox_dir, host,
    launcher_at, picture, write_local_state,
};
use crate::icon::{Icon, IconKind};
use crate::installed::{
    Command, Identifier, Installation, InstalledBrowsers, Listing, Match, Registration,
    installations,
};
use crate::instance::{Claim, Holder, Refusal, Request, claim};
use crate::launch::{LaunchRequest, Link, StartError, Starter};
use crate::layout::{
    Edit, Folder, FolderIcon, FolderId, Layout, LayoutError, LocalName, Naming, Site, Stored, Use,
};
use crate::limits::{Limits, PathError, SystemLimits};
use crate::locate::Directories;
use crate::order::Order;
use crate::session::{
    Adding, Answered, Arriving, Asking, Browser, BrowserChange, Delivered, Opening, Read,
    RefreshFailure, Session, SessionError, Shown,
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
        installations(self.registrations())
    }

    fn registrations(&self) -> Vec<Registration> {
        vec![Registration {
            name: "Osprey".to_owned(),
            command: Command {
                program: self.program.clone(),
                leading_arguments: Vec::new(),
            },
            matched: Match::Unlisted {
                candidate_data_dirs: vec![self.data_dir.clone()],
            },
            icon: None,
        }]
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

fn waiting<I: InstalledBrowsers, S: Starter>(
    session: &Session<Folders, I, S>,
) -> Vec<(String, bool)> {
    session
        .still_reading()
        .into_iter()
        .map(|waiting| (waiting.browser.to_owned(), waiting.answered_before))
        .collect()
}

#[derive(Clone)]
struct Shared(Vec<Installation>);

impl InstalledBrowsers for Shared {
    fn list(&self) -> Vec<Installation> {
        self.0.clone()
    }
}

fn shared() -> Shared {
    Shared(installed().0.into_inner())
}

type Background<'a> = Session<Folders, Shared, &'a Recording>;

fn opened<'a>(desk: &Desk, recording: &'a Recording) -> Background<'a> {
    Session::open(desk.folders(), shared(), recording)
}

fn found<D, I, S>(session: &mut Session<D, I, S>) -> Vec<Read>
where
    D: Directories + Send + Sync + 'static,
    I: InstalledBrowsers + Send + Sync + 'static,
    S: Starter,
{
    session.reread();
    let (listing, mut others): (Vec<Read>, Vec<Read>) =
        session.reads().into_iter().partition(Read::finds_browsers);
    for read in listing {
        session.take(read.answer());
    }
    others.extend(session.reads());
    others
}

fn answer_reads<I: InstalledBrowsers, S: Starter>(session: &mut Session<Folders, I, S>) -> Shown {
    let mut shown = Shown::Unchanged;
    for read in session.reads() {
        if session.take(read.answer()) == Shown::Changed {
            shown = Shown::Changed;
        }
    }
    shown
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
    answer_reads(&mut session);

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
fn a_link_whose_rule_named_a_profile_since_removed_finds_its_rule_unusable() {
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
        (Vec::new(), Arriving::Unusable)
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
            session.failures().as_slice(),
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
    answer_reads(&mut session);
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
fn a_browser_added_by_hand_shows_no_profile_before_its_folder_answers() {
    let (desk, listed, recording) = (desk(), installed(), Recording::default());
    let mut session = start(&desk, &listed, &recording);

    session
        .edit_settings(&add(&desk.heronwick, &desk.added_dir()))
        .unwrap();

    assert_eq!(
        waiting(&session).last(),
        Some(&("heronwick".to_owned(), false))
    );
    assert_eq!(
        names(session.profiles()),
        named(&[("Kestrel", "Brackenfold"), ("Wolfsbane", "Gullhaven")])
    );
}

#[test]
fn adding_a_browser_by_hand_lists_its_profiles_once_its_folder_answers() {
    let (desk, listed, recording) = (desk(), installed(), Recording::default());
    let mut session = start(&desk, &listed, &recording);
    session
        .edit_settings(&add(&desk.heronwick, &desk.added_dir()))
        .unwrap();

    let shown = answer_reads(&mut session);

    assert_eq!(shown, Shown::Changed);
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
    let named = session
        .name_profile(&kestrel(&desk, "Profile 4"), "Day job")
        .map(drop);
    let settings_edits = [
        SettingsEdit::ChooseTheme(Theme::Dark),
        add(&desk.heronwick, &desk.added_dir()),
    ]
    .map(|edit| session.edit_settings(&edit));

    assert!(
        matches!(&*failure, StoreError::LauncherDirUncreatable { path, .. } if *path == desk.launcher_dir()),
        "{failure:?}"
    );
    for refused in layout_edits
        .iter()
        .chain(&settings_edits)
        .chain([&deleted, &named])
    {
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
fn a_link_whose_site_has_a_rule_starts_that_profile_with_the_link_and_records_nothing() {
    let (desk, listed, recording) = (desk(), installed(), Recording::default());
    let mut session = start(&desk, &listed, &recording);
    rule_for_tessel(&desk, &mut session);

    let delivered = session.deliver("https://tessel.example/ledger".parse().unwrap());

    assert!(matches!(delivered, Delivered::Opened), "{delivered:?}");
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
                BTreeMap::new(),
                vec![kestrel_site(&desk, "tessel.example")],
                Vec::new()
            )
        )
    );
}

fn database_as_it_stands(desk: &Desk) -> (Vec<u8>, SystemTime) {
    let path = desk.launcher_dir().join("launcher.redb");
    (
        fs::read(&path).unwrap(),
        fs::metadata(&path).unwrap().modified().unwrap(),
    )
}

fn ruled_and_closed(desk: &Desk) {
    let (listed, recording) = (installed(), Recording::default());
    let mut session = start(desk, &listed, &recording);
    rule_for_tessel(desk, &mut session);
}

fn received_alone(desk: &Desk, recording: &Recording) -> Delivered {
    let mut session = Session::open_reading(desk.folders(), shared(), recording);
    let mut queued = Vec::new();
    session.receive("https://tessel.example/ledger".parse().unwrap(), |reads| {
        queued.extend(reads);
        (!queued.is_empty()).then(|| queued.remove(0).answer())
    })
}

#[test]
fn a_start_whose_link_its_rule_opens_leaves_the_database_file_as_it_was_from_open_to_close() {
    let (desk, recording) = (desk(), Recording::default());
    ruled_and_closed(&desk);
    let before = database_as_it_stands(&desk);

    let delivered = received_alone(&desk, &recording);

    assert!(matches!(delivered, Delivered::Opened), "{delivered:?}");
    assert_eq!(recording.0.borrow().len(), 1);
    assert!(
        database_as_it_stands(&desk) == before,
        "the database file changed"
    );
}

#[test]
fn a_start_whose_link_its_rule_opens_beside_an_open_launcher_leaves_the_database_file_as_it_was() {
    let (desk, listed, recording) = (desk(), installed(), Recording::default());
    ruled_and_closed(&desk);
    let window = start(&desk, &listed, &recording);
    let before = database_as_it_stands(&desk);

    let delivered = received_alone(&desk, &recording);

    assert!(matches!(delivered, Delivered::Opened), "{delivered:?}");
    assert!(
        database_as_it_stands(&desk) == before,
        "the database file changed"
    );
    drop(window);
}

fn removed_for(delivered: &Delivered) -> Option<(&str, bool)> {
    match delivered {
        Delivered::Asking(Asking {
            link,
            always,
            unkept: None,
        }) => Some((link.as_str(), *always)),
        _ => None,
    }
}

fn gone_from_its_folder<I: InstalledBrowsers, S: Starter>(
    desk: &Desk,
    session: &mut Session<Folders, I, S>,
) {
    write_local_state(&desk.kestrel, &[("Profile 9", "Saltmarsh")]);
    session.refresh();
}

fn unreadable_folder<I: InstalledBrowsers, S: Starter>(
    desk: &Desk,
    session: &mut Session<Folders, I, S>,
) {
    fs::write(desk.kestrel.join("Local State"), "{ damaged").unwrap();
    session.refresh();
}

#[test]
fn a_link_whose_rules_profile_fails_to_start_loses_its_rule_and_is_asked_for_with_always_ticked() {
    let (desk, listed) = (desk(), installed());
    let link: Link = "https://tessel.example/ledger".parse().unwrap();
    let mut session = Session::start(desk.folders(), &listed, NoProgram);
    rule_for_tessel(&desk, &mut session);

    let delivered = session.deliver(link.clone());

    assert_eq!(
        (removed_for(&delivered), session.arriving(&link)),
        (Some(("https://tessel.example/ledger", true)), Arriving::Ask),
        "{delivered:?}"
    );
    drop(session);
    assert_eq!(desk.reopened().layout().rules, Vec::new());
}

#[test]
fn a_link_whose_rules_profile_is_gone_loses_its_rule_and_is_asked_for_with_always_ticked() {
    let (desk, listed, recording) = (desk(), installed(), Recording::default());
    let link: Link = "https://tessel.example/ledger".parse().unwrap();
    let mut session = start(&desk, &listed, &recording);
    rule_for_tessel(&desk, &mut session);
    gone_from_its_folder(&desk, &mut session);

    let delivered = session.deliver(link.clone());

    assert_eq!(
        (removed_for(&delivered), session.arriving(&link)),
        (Some(("https://tessel.example/ledger", true)), Arriving::Ask),
        "{delivered:?}"
    );
    assert_eq!(recording.0.borrow().len(), 0);
    drop(session);
    assert_eq!(desk.reopened().layout().rules, Vec::new());
}

#[test]
fn a_link_whose_rules_browser_cannot_be_read_loses_its_rule_and_is_asked_for_with_always_ticked() {
    let (desk, listed, recording) = (desk(), installed(), Recording::default());
    let link: Link = "https://tessel.example/ledger".parse().unwrap();
    let mut session = start(&desk, &listed, &recording);
    rule_for_tessel(&desk, &mut session);
    unreadable_folder(&desk, &mut session);

    let delivered = session.deliver(link.clone());

    assert_eq!(
        (removed_for(&delivered), session.arriving(&link)),
        (Some(("https://tessel.example/ledger", true)), Arriving::Ask),
        "{delivered:?}"
    );
    assert_eq!(recording.0.borrow().len(), 0);
    drop(session);
    assert_eq!(desk.reopened().layout().rules, Vec::new());
}

#[test]
fn a_link_whose_rules_browser_is_still_being_read_loses_its_rule_and_is_asked_for_with_always_ticked()
 {
    let (desk, recording) = (desk(), Recording::default());
    let mut session = Session::start(desk.folders(), shared(), &recording);
    rule_for_tessel(&desk, &mut session);
    found(&mut session);

    let delivered = session.deliver("https://tessel.example/ledger".parse().unwrap());

    assert_eq!(
        removed_for(&delivered),
        Some(("https://tessel.example/ledger", true)),
        "{delivered:?}"
    );
    assert_eq!(recording.0.borrow().len(), 0);
    drop(session);
    assert_eq!(desk.reopened().layout().rules, Vec::new());
}

fn gullhaven(desk: &Desk) -> ProfileId {
    ProfileId {
        data_dir: desk.wolfsbane.clone(),
        selector: desk.wolfsbane.join("q3m8.gullhaven").into_os_string(),
    }
}

struct FirstFails<'a>(&'a Recording);

impl SystemLimits for FirstFails<'_> {
    fn length(&self, text: &OsStr) -> usize {
        bytes_of(text)
    }

    fn limits(&self) -> Limits {
        ROOMY
    }
}

impl Starter for FirstFails<'_> {
    fn start(&self, program: &Path, arguments: &[OsString]) -> Result<(), StartError> {
        if program == Path::new("/opt/kestrel/run") {
            return Err(StartError::NoProgram {
                program: program.to_path_buf(),
            });
        }
        (&self.0).start(program, arguments)
    }
}

#[test]
fn the_profile_picked_for_a_link_whose_rule_could_not_be_used_becomes_its_sites_rule() {
    type Unusing = fn(&Desk, &mut Session<Folders, Shared, FirstFails<'_>>);
    let cases: [(&str, Unusing); 4] = [
        ("gone", |desk, session| {
            gone_from_its_folder(desk, session);
        }),
        ("unread", |desk, session| {
            unreadable_folder(desk, session);
        }),
        ("still read", |_, session| drop(found(session))),
        ("not started", |_, _| {}),
    ];

    for (case, unusing) in cases {
        let (desk, recording) = (desk(), Recording::default());
        let link: Link = "https://tessel.example/ledger".parse().unwrap();
        let mut session = Session::start(desk.folders(), shared(), FirstFails(&recording));
        rule_for_tessel(&desk, &mut session);
        unusing(&desk, &mut session);
        let Delivered::Asking(asking) = session.deliver(link.clone()) else {
            panic!("{case}: the link was opened by a rule that could not be used");
        };

        let _ = session
            .launch(
                &gullhaven(&desk),
                &opening(link.as_str()),
                at(1_716_942_211, 0),
                asking.always,
            )
            .unwrap();
        drop(session);

        assert_eq!(
            desk.reopened().layout().rules,
            vec![Site {
                host: host("tessel.example"),
                profile: gullhaven(&desk),
            }],
            "{case}"
        );
    }
}

fn second_start_holder(desk: &Desk) -> (Holder, Receiver<Request>) {
    let (sender, received) = mpsc::channel();
    match claim(
        &desk.folders(),
        &Unguarded,
        &Request::Show,
        move |request| {
            sender.send(request).ok();
        },
    ) {
        Claim::Holding(holder) => (holder, received),
        other => panic!("the first claimant does not hold the role: {other:?}"),
    }
}

fn hand_over(desk: &Desk, delivered: &Delivered) {
    if let Delivered::Asking(asking) = delivered {
        let handed = claim(&desk.folders(), &Unguarded, &asking.request(), |_| {});
        assert!(matches!(handed, Claim::Answered), "{handed:?}");
    }
}

#[test]
fn a_second_start_with_a_link_its_rule_opens_starts_that_profile_and_hands_nothing_over() {
    let (desk, recording) = (desk(), Recording::default());
    ruled_and_closed(&desk);
    let (_holder, received) = second_start_holder(&desk);

    let delivered = received_alone(&desk, &recording);
    hand_over(&desk, &delivered);

    assert!(matches!(delivered, Delivered::Opened), "{delivered:?}");
    assert_eq!(
        recording.0.borrow().clone(),
        vec![(
            PathBuf::from("/opt/kestrel/run"),
            [
                "--class=Kestrel",
                "--profile-directory=Profile 4",
                "https://tessel.example/ledger"
            ]
            .map(OsString::from)
            .to_vec()
        )]
    );
    assert_eq!(
        received.recv_timeout(Duration::from_secs(2)),
        Err(RecvTimeoutError::Timeout)
    );
}

#[test]
fn a_second_start_whose_rule_is_still_read_when_its_time_is_up_hands_the_link_over_with_its_rule_removed()
 {
    let (desk, recording) = (desk(), Recording::default());
    ruled_and_closed(&desk);
    let (_holder, received) = second_start_holder(&desk);
    let mut session = Session::open_reading(desk.folders(), shared(), &recording);

    let delivered = session.receive("https://tessel.example/ledger".parse().unwrap(), |_| None);
    hand_over(&desk, &delivered);

    assert_eq!(
        received.recv_timeout(Duration::from_secs(5)),
        Ok(Request::Unruled(
            "https://tessel.example/ledger".parse().unwrap()
        ))
    );
    assert_eq!(recording.0.borrow().len(), 0);
    drop(session);
    assert_eq!(desk.reopened().layout().rules, Vec::new());
}

#[test]
fn a_second_start_with_a_link_whose_site_has_no_rule_reads_no_browser_and_hands_the_link_over() {
    let (desk, recording) = (desk(), Recording::default());
    let (_holder, received) = second_start_holder(&desk);
    let mut session = Session::open_reading(desk.folders(), shared(), &recording);
    let mut asked = 0;

    let delivered = session.receive("https://harbor.example/dock".parse().unwrap(), |reads| {
        asked += 1 + reads.len();
        reads.into_iter().next().map(Read::answer)
    });
    hand_over(&desk, &delivered);

    assert_eq!(
        (
            asked,
            received.recv_timeout(Duration::from_secs(5)),
            recording.0.borrow().len()
        ),
        (
            0,
            Ok(Request::Open(
                "https://harbor.example/dock".parse().unwrap()
            )),
            0
        )
    );
}

#[test]
fn a_rule_reconciling_already_dropped_leaves_the_database_when_a_link_finds_it_gone() {
    let (desk, listed, recording) = (desk(), installed(), Recording::default());
    ruled_and_closed(&desk);
    write_local_state(&desk.kestrel, &[("Profile 9", "Saltmarsh")]);
    let mut session = start(&desk, &listed, &recording);

    let delivered = session.deliver("https://tessel.example/ledger".parse().unwrap());
    drop(session);

    assert_eq!(
        (
            removed_for(&delivered),
            Store::open(&launcher_at(&desk.launcher_dir()))
                .layout()
                .rules
                .clone()
        ),
        (Some(("https://tessel.example/ledger", true)), Vec::new())
    );
}

enum Reached {
    Port(Request),
    System(&'static str),
}

type Case = (
    Option<bool>,
    Vec<Reached>,
    bool,
    Option<(&'static str, bool)>,
    Option<Refusal>,
    usize,
);

#[test]
fn a_window_opens_at_start_for_what_the_port_carries_and_for_what_no_rule_could_start() {
    let ruled = || Reached::System("https://tessel.example/ledger");
    let cases: [Case; 13] = [
        (None, vec![ruled()], false, None, None, 1),
        (None, vec![ruled(), ruled()], false, None, None, 2),
        (
            None,
            vec![Reached::Port(Request::Show)],
            true,
            None,
            None,
            0,
        ),
        (
            None,
            vec![ruled(), Reached::Port(Request::Show)],
            true,
            None,
            None,
            1,
        ),
        (
            None,
            vec![ruled(), Reached::System("https://harbor.example/dock")],
            true,
            Some(("https://harbor.example/dock", false)),
            None,
            1,
        ),
        (
            None,
            vec![Reached::Port(Request::Open(
                "https://tessel.example/ledger".parse().unwrap(),
            ))],
            true,
            Some(("https://tessel.example/ledger", false)),
            None,
            0,
        ),
        (
            None,
            vec![Reached::Port(Request::Unruled(
                "https://harbor.example/dock".parse().unwrap(),
            ))],
            true,
            Some(("https://harbor.example/dock", true)),
            None,
            0,
        ),
        (
            None,
            vec![Reached::Port(Request::Refused(Refusal::NotALink)), ruled()],
            true,
            None,
            Some(Refusal::NotALink),
            1,
        ),
        (Some(false), vec![], true, None, None, 0),
        (Some(false), vec![ruled()], true, None, None, 1),
        (Some(true), vec![], true, None, None, 0),
        (Some(true), vec![ruled()], false, None, None, 1),
        (
            Some(true),
            vec![Reached::Port(Request::Changed)],
            true,
            None,
            None,
            0,
        ),
    ];

    for (plain, reached, window, asking, refused, starts) in cases {
        let (desk, listed, recording) = (desk(), installed(), Recording::default());
        let mut session = start(&desk, &listed, &recording);
        rule_for_tessel(&desk, &mut session);
        let mut opening = Opening::default();
        let told = reached.len();

        for each in reached {
            match each {
                Reached::Port(request) => session.arrive(&mut opening, request),
                Reached::System(link) => {
                    opening.delivered(session.deliver(link.parse().unwrap()));
                }
            }
        }
        if let Some(links_by_callback) = plain {
            opening.started_plainly(links_by_callback);
        }

        assert_eq!(
            (
                opening.window,
                opening
                    .asking
                    .as_ref()
                    .map(|asking| (asking.link.as_str(), asking.always)),
                opening.refused,
                recording.0.borrow().len()
            ),
            (window, asking, refused, starts),
            "{plain:?} with {told} arrived"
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

#[test]
fn a_session_opened_reads_no_browser_until_asked() {
    let (desk, recording) = (desk(), Recording::default());

    let mut session = opened(&desk, &recording);

    let reads = session.reads().len();
    assert_eq!(
        (
            session.profiles(),
            reads,
            waiting(&session),
            session.finding()
        ),
        (&[][..], 0, Vec::new(), None)
    );
}

#[test]
fn rereading_first_finds_the_browsers_and_asks_for_no_folder_until_they_are_found() {
    let (desk, recording) = (desk(), Recording::default());
    let mut session = opened(&desk, &recording);

    session.reread();

    let reads = session.reads().len();
    assert_eq!(
        (
            reads,
            session.finding().map(|finding| finding.found_before),
            waiting(&session)
        ),
        (1, Some(false), Vec::new())
    );
}

#[test]
fn once_the_browsers_are_found_each_folder_is_asked_for_and_none_shows_before_it_answers() {
    let (desk, recording) = (desk(), Recording::default());
    let mut session = opened(&desk, &recording);

    found(&mut session);

    assert_eq!(
        (
            waiting(&session),
            session.nothing_answered(),
            session.finding(),
            session.profiles().len()
        ),
        (
            vec![
                ("Kestrel".to_owned(), false),
                ("Wolfsbane".to_owned(), false),
            ],
            true,
            None,
            0
        )
    );
}

#[test]
fn the_profiles_of_a_folder_appear_when_it_answers_while_another_is_still_read() {
    let (desk, recording) = (desk(), Recording::default());
    let mut session = opened(&desk, &recording);
    let wolfsbane = found(&mut session).pop().unwrap();

    let shown = session.take(wolfsbane.answer());

    assert_eq!(
        (
            shown,
            names(session.profiles()),
            waiting(&session),
            session.nothing_answered()
        ),
        (
            Shown::Changed,
            named(&[("Wolfsbane", "Gullhaven")]),
            vec![("Kestrel".to_owned(), false)],
            false
        )
    );
}

#[test]
fn the_profiles_of_each_browser_follow_those_of_the_one_found_before_it_whichever_answers_first() {
    let (desk, recording) = (desk(), Recording::default());
    let mut session = opened(&desk, &recording);
    let mut reads = found(&mut session);
    let wolfsbane = reads.pop().unwrap();
    let kestrel = reads.pop().unwrap();

    session.take(wolfsbane.answer());
    session.take(kestrel.answer());

    assert_eq!(
        names(session.profiles()),
        named(&[("Kestrel", "Brackenfold"), ("Wolfsbane", "Gullhaven")])
    );
}

#[test]
fn a_folder_still_being_read_is_not_asked_for_again() {
    let (desk, recording) = (desk(), Recording::default());
    let mut session = opened(&desk, &recording);
    let kestrel = found(&mut session).into_iter().next().unwrap();
    session.take(kestrel.answer());

    let asked = found(&mut session);

    assert_eq!(asked.len(), 1);
    assert_eq!(
        waiting(&session),
        [
            ("Kestrel".to_owned(), true),
            ("Wolfsbane".to_owned(), false)
        ]
    );
}

#[test]
fn a_reread_finds_the_browsers_again_while_their_earlier_profiles_stay() {
    let (desk, recording) = (desk(), Recording::default());
    let mut session = Session::start(desk.folders(), shared(), &recording);

    session.reread();

    assert_eq!(
        (
            session.finding().map(|finding| finding.found_before),
            names(session.profiles())
        ),
        (
            Some(true),
            named(&[("Kestrel", "Brackenfold"), ("Wolfsbane", "Gullhaven")])
        )
    );
}

#[test]
fn a_folder_read_again_keeps_its_earlier_profiles_until_it_answers() {
    let (desk, recording) = (desk(), Recording::default());
    let mut session = Session::start(desk.folders(), shared(), &recording);
    write_local_state(&desk.kestrel, &[("Profile 4", "Saltmarsh")]);

    let reads = found(&mut session);

    assert_eq!(
        (names(session.profiles()), waiting(&session)),
        (
            named(&[("Kestrel", "Brackenfold"), ("Wolfsbane", "Gullhaven")]),
            vec![("Kestrel".to_owned(), true), ("Wolfsbane".to_owned(), true),]
        )
    );
    for read in reads {
        session.take(read.answer());
    }
    assert_eq!(
        names(session.profiles()),
        named(&[("Kestrel", "Saltmarsh"), ("Wolfsbane", "Gullhaven")])
    );
}

#[test]
fn an_answer_to_a_read_a_later_refresh_replaced_changes_nothing() {
    let (desk, recording) = (desk(), Recording::default());
    let mut session = Session::start(desk.folders(), shared(), &recording);
    let mut early: Vec<Answered> = Vec::new();
    for read in found(&mut session) {
        early.push(read.answer());
    }
    write_local_state(&desk.kestrel, &[("Profile 4", "Saltmarsh")]);
    session.refresh();

    let shown: Vec<Shown> = early
        .into_iter()
        .map(|answered| session.take(answered))
        .collect();

    assert_eq!(
        (shown, names(session.profiles())),
        (
            vec![Shown::Unchanged, Shown::Unchanged],
            named(&[("Kestrel", "Saltmarsh"), ("Wolfsbane", "Gullhaven")])
        )
    );
}

#[derive(Clone)]
struct Counted(Arc<AtomicUsize>);

impl InstalledBrowsers for Counted {
    fn list(&self) -> Vec<Installation> {
        self.0.fetch_add(1, Ordering::SeqCst);
        installed().0.into_inner()
    }
}

#[test]
fn a_refresh_in_place_finds_the_browsers_once_and_drops_the_reads_asked_before_it() {
    let (desk, recording) = (desk(), Recording::default());
    let lists = Arc::new(AtomicUsize::new(0));
    let mut session = Session::open(desk.folders(), Counted(Arc::clone(&lists)), &recording);
    session.reread();

    session.refresh();

    assert_eq!(
        (
            lists.load(Ordering::SeqCst),
            session.reads().len(),
            session.finding()
        ),
        (1, 0, None)
    );
}

#[test]
fn a_pin_in_a_folder_not_yet_answered_is_kept_while_another_folder_answers() {
    let (desk, recording) = (desk(), Recording::default());
    let mut session = Session::start(desk.folders(), shared(), &recording);
    let profile = kestrel(&desk, "Profile 4");
    pin_and_file(&mut session, &profile);
    drop(session);
    let mut session = opened(&desk, &recording);
    let wolfsbane = found(&mut session).pop().unwrap();

    session.take(wolfsbane.answer());
    session.edit_layout(&create("Kiln")).unwrap();
    drop(session);

    assert_eq!(kept(&desk.reopened()), pinned_and_filed(&profile));
}

#[test]
fn a_link_whose_rule_names_a_folder_still_being_read_awaits_that_folder_alone() {
    let (desk, recording) = (desk(), Recording::default());
    let mut session = Session::start(desk.folders(), shared(), &recording);
    rule_for_tessel(&desk, &mut session);
    let link: Link = "https://tessel.example/ledger".parse().unwrap();
    let other: Link = "https://birchgate.example/".parse().unwrap();
    let mut reads = found(&mut session);
    let wolfsbane = reads.pop().unwrap();
    let kestrel = reads.pop().unwrap();

    let while_both = (session.awaits(&link), session.awaits(&other));
    session.take(kestrel.answer());
    let while_another = session.awaits(&link);
    session.take(wolfsbane.answer());

    assert_eq!((while_both, while_another), ((true, false), false));
}

#[test]
fn a_link_with_a_rule_awaits_the_browsers_being_found() {
    let (desk, recording) = (desk(), Recording::default());
    let mut session = Session::start(desk.folders(), shared(), &recording);
    rule_for_tessel(&desk, &mut session);
    let link: Link = "https://tessel.example/ledger".parse().unwrap();

    session.reread();

    assert!(session.awaits(&link));
}

fn twice_named(desk: &Desk, second: PathBuf) -> (Folders, Shared) {
    let folders = Folders {
        launcher_dir: desk.launcher_dir(),
        data_dirs: vec![("brave", desk.kestrel.clone()), ("vivaldi", second)],
    };
    let installed = Shared(vec![
        installation("Kestrel", "brave"),
        installation("Heronwick", "vivaldi"),
    ]);
    (folders, installed)
}

#[test]
fn a_folder_two_browsers_name_counts_once_for_the_first_whichever_answers_first() {
    let (desk, recording) = (desk(), Recording::default());
    fs::create_dir(desk.kestrel.join("Default")).unwrap();
    let (folders, installed) = twice_named(&desk, desk.kestrel.join("Default").join(".."));
    let mut session = Session::open(folders, installed, &recording);
    session.reread();
    let listing = session.reads().pop().unwrap();
    session.take(listing.answer());
    let mut reads = session.reads();
    let heronwick = reads.pop().unwrap();
    let kestrel = reads.pop().unwrap();

    session.take(heronwick.answer());
    session.take(kestrel.answer());

    assert_eq!(
        names(session.profiles()),
        named(&[("Kestrel", "Brackenfold")])
    );
}

#[test]
fn a_folder_two_browsers_name_that_cannot_be_read_is_reported_once_for_the_first() {
    let (desk, recording) = (desk(), Recording::default());
    fs::create_dir(desk.kestrel.join("Default")).unwrap();
    fs::write(desk.kestrel.join("Local State"), "{ damaged").unwrap();
    let (folders, installed) = twice_named(&desk, desk.kestrel.join("Default").join(".."));

    let session = Session::start(folders, installed, &recording);

    assert!(
        matches!(
            session.failures().as_slice(),
            [RefreshFailure::Catalog(CatalogError::Chromium { browser, .. })] if browser == "Kestrel"
        ),
        "{:?}",
        session.failures()
    );
}

#[test]
fn a_found_folder_added_by_hand_through_another_spelling_is_refused_while_it_is_first_read() {
    let (desk, recording) = (desk(), Recording::default());
    fs::create_dir(desk.kestrel.join("Default")).unwrap();
    let folders = Folders {
        launcher_dir: desk.launcher_dir(),
        data_dirs: vec![("brave", desk.kestrel.join("Default").join(".."))],
    };
    let mut session = Session::open(folders, shared(), &recording);
    session.reread();
    let listing = session.reads().pop().unwrap();
    session.take(listing.answer());

    let refused = session.edit_settings(&add(&desk.heronwick, &desk.kestrel));

    assert!(
        matches!(&refused, Err(SessionError::DataDirFound { name, .. }) if name == "Kestrel"),
        "{refused:?}"
    );
}

#[test]
fn a_found_folder_added_by_hand_is_refused_before_the_browsers_are_found() {
    let (desk, recording) = (desk(), Recording::default());
    let mut session = opened(&desk, &recording);
    session.reread();

    let refused = session.edit_settings(&add(&desk.heronwick, &desk.kestrel));

    assert!(
        matches!(&refused, Err(SessionError::DataDirFound { name, .. }) if name == "Kestrel"),
        "{refused:?}"
    );
}

#[test]
fn a_browser_to_add_is_checked_away_from_the_session_and_added_when_the_check_is_taken() {
    let (desk, recording) = (desk(), Recording::default());
    let mut session = Session::start(desk.folders(), shared(), &recording);
    let check = session.check_added(&desk.heronwick, &desk.added_dir(), None);

    let checked = thread::spawn(move || check.run()).join().unwrap();
    let before = session.settings().added.len();
    let adding = session.add_checked(checked).unwrap();

    let reads = session.reads().len();
    let added: Vec<&str> = session
        .settings()
        .added
        .iter()
        .map(|added| added.name.as_str())
        .collect();
    assert_eq!(
        (before, matches!(adding, Adding::Added), added, reads),
        (0, true, vec!["heronwick"], 1)
    );
}

#[test]
fn a_browser_checked_before_another_browser_was_added_is_checked_again_instead_of_added() {
    let (desk, recording) = (desk(), Recording::default());
    let mut session = Session::start(desk.folders(), shared(), &recording);
    let checked = session
        .check_added(&desk.heronwick, &desk.added_dir(), None)
        .run();
    session
        .edit_settings(&add(&desk.heronwick, &desk.added_dir()))
        .unwrap();

    let Ok(Adding::Again(again)) = session.add_checked(checked) else {
        panic!("a check made against other added browsers was not checked again");
    };
    let refused = session.add_checked(again.run());

    assert!(
        matches!(
            &refused,
            Err(SessionError::Edit(EditError::Settings(SettingsError::DataDirTaken { name, .. })))
                if name == "heronwick"
        ),
        "{:?}",
        refused.err()
    );
    assert_eq!(session.settings().added.len(), 1);
}

#[test]
fn a_browser_checked_with_an_icon_is_added_with_that_icon() {
    let (desk, recording) = (desk(), Recording::default());
    let mut session = Session::start(desk.folders(), shared(), &recording);
    let mark = picture(desk.root.path(), "Heronwick Mark.png");
    let check = session.check_added(&desk.heronwick, &desk.added_dir(), Some(&mark));

    let adding = session.add_checked(check.run()).unwrap();

    let icons: Vec<Option<&Path>> = session
        .settings()
        .added
        .iter()
        .map(|added| added.icon.as_deref())
        .collect();
    assert!(matches!(adding, Adding::Added));
    assert_eq!(
        icons,
        vec![Some(desk.root.path().join("Heronwick Mark.png").as_path())]
    );
}

fn refused_by_a_check<'a>(
    session: &mut Fake<'a, &'a Recording>,
    executable: &Path,
    data_dir: &Path,
) -> SessionError {
    let checked = session.check_added(executable, data_dir, None).run();
    match session.add_checked(checked) {
        Ok(_) => panic!("the check let {} through", data_dir.display()),
        Err(refused) => refused,
    }
}

#[test]
fn with_a_database_that_failed_to_open_a_check_refuses_a_missing_program_as_that_failure() {
    let (desk, listed, recording) = (desk(), installed(), Recording::default());
    block_launcher_dir(&desk);
    let mut session = start(&desk, &listed, &recording);

    let refused = refused_by_a_check(
        &mut session,
        &desk.root.path().join("marrowby"),
        &desk.added_dir(),
    );

    assert!(
        matches!(refused, SessionError::Edit(EditError::Unavailable(_))),
        "{refused:?}"
    );
}

#[test]
fn with_a_database_that_failed_to_open_a_check_still_names_the_browser_that_reads_the_folder() {
    let (desk, listed, recording) = (desk(), installed(), Recording::default());
    block_launcher_dir(&desk);
    let mut session = start(&desk, &listed, &recording);

    let refused = refused_by_a_check(&mut session, &desk.heronwick, &desk.kestrel);

    assert!(
        matches!(&refused, SessionError::DataDirFound { name, .. } if name == "Kestrel"),
        "{refused:?}"
    );
}

#[test]
fn with_a_database_that_failed_to_open_a_check_still_refuses_a_name_too_long_for_the_system() {
    let (desk, listed, recording) = (desk(), installed(), Recording::default());
    block_launcher_dir(&desk);
    let mut session = start(&desk, &listed, &recording);

    let refused = refused_by_a_check(
        &mut session,
        &desk.heronwick,
        &desk.root.path().join("h".repeat(256)),
    );

    assert!(
        matches!(refused, SessionError::Path(PathError::NameTooLong { .. })),
        "{refused:?}"
    );
}

#[test]
fn a_folder_that_appeared_after_its_browser_answered_is_not_refused_as_that_browsers_folder() {
    let (desk, recording) = (desk(), Recording::default());
    let installed = Shared(vec![
        installation("Kestrel", "brave"),
        installation("Vivaldi", "vivaldi"),
    ]);
    let mut session = Session::start(desk.folders(), installed, &recording);
    let appeared = chromium_dir(desk.root.path(), "Vivaldi Never Run");
    let check = session.check_added(&desk.heronwick, &appeared, None);

    let adding = session.add_checked(check.run());

    assert!(matches!(adding, Ok(Adding::Added)), "{:?}", adding.err());
}

#[test]
fn a_check_of_a_browser_to_add_refuses_a_found_folder_before_the_browsers_are_found() {
    let (desk, recording) = (desk(), Recording::default());
    let mut session = opened(&desk, &recording);
    session.reread();
    let check = session.check_added(&desk.heronwick, &desk.kestrel, None);

    let refused = session.add_checked(thread::spawn(move || check.run()).join().unwrap());

    assert!(
        matches!(&refused, Err(SessionError::DataDirFound { name, .. }) if name == "Kestrel"),
        "{:?}",
        refused.err()
    );
}

#[test]
fn finding_the_browsers_leaves_an_unlisted_browsers_family_to_its_own_read() {
    let (desk, recording) = (desk(), Recording::default());
    let registered = Registered {
        program: desk.heronwick.clone(),
        data_dir: chromium_dir(desk.root.path(), "Osprey"),
    };
    let mut session = Session::open(desk.folders(), registered, &recording);

    let reads = found(&mut session);
    let before = (session.browsers().to_vec(), waiting(&session));
    for read in reads {
        session.take(read.answer());
    }

    assert_eq!(
        (before, session.browsers().to_vec()),
        (
            (Vec::new(), vec![("Osprey".to_owned(), false)]),
            vec![Browser {
                name: "Osprey".to_owned(),
                family: Some(Family::Chromium),
                icon: None,
            }]
        )
    );
}

#[test]
fn each_browser_found_is_one_read_of_its_own() {
    let (desk, recording) = (desk(), Recording::default());
    let mut session = opened(&desk, &recording);

    let reads = found(&mut session);

    assert_eq!(
        (reads.len(), waiting(&session)),
        (
            2,
            vec![
                ("Kestrel".to_owned(), false),
                ("Wolfsbane".to_owned(), false)
            ]
        )
    );
}

#[test]
fn rereading_while_the_browsers_are_still_being_found_reads_the_browsers_found_before() {
    let (desk, recording) = (desk(), Recording::default());
    let mut session = Session::start(desk.folders(), shared(), &recording);
    session.reread();
    let first: Vec<Read> = session.reads();

    session.reread();

    assert_eq!(
        (
            first.iter().filter(|read| read.finds_browsers()).count(),
            first.len(),
            session.reads().len()
        ),
        (1, 3, 0)
    );
}

#[test]
fn adding_a_browser_by_hand_asks_for_its_read_alone() {
    let (desk, listed, recording) = (desk(), installed(), Recording::default());
    let mut session = start(&desk, &listed, &recording);

    session
        .edit_settings(&add(&desk.heronwick, &desk.added_dir()))
        .unwrap();

    assert_eq!(session.reads().len(), 1);
}

#[test]
fn finding_the_browsers_answered_after_a_refresh_in_place_changes_nothing() {
    let (desk, recording) = (desk(), Recording::default());
    let mut session = opened(&desk, &recording);
    session.reread();
    let early = session.reads().pop().unwrap();
    session.refresh();

    let shown = session.take(early.answer());

    assert_eq!((shown, session.reads().len()), (Shown::Unchanged, 0));
}

#[test]
fn a_browser_with_no_folder_on_this_computer_answers_nothing_for_the_reading_card() {
    let (desk, recording) = (desk(), Recording::default());
    let installed = Shared(vec![
        installation("Kestrel", "brave"),
        installation("Vivaldi", "vivaldi"),
    ]);
    let mut session = Session::open(desk.folders(), installed, &recording);
    let mut reads = found(&mut session);
    let vivaldi = reads.pop().unwrap();

    session.take(vivaldi.answer());

    assert!(session.nothing_answered());
}

#[test]
fn a_ruled_link_awaits_its_browsers_first_read_after_the_browsers_are_found() {
    let (desk, recording) = (desk(), Recording::default());
    let mut session = Session::start(desk.folders(), shared(), &recording);
    rule_for_tessel(&desk, &mut session);
    drop(session);
    let mut session = opened(&desk, &recording);
    let link: Link = "https://tessel.example/ledger".parse().unwrap();

    let reads = found(&mut session);

    assert_eq!(
        (reads.len(), session.finding(), session.awaits(&link)),
        (2, None, true)
    );
}

#[test]
fn a_ruled_link_whose_profile_is_shown_awaits_no_other_browsers_first_read() {
    let (desk, recording) = (desk(), Recording::default());
    let mut session = Session::start(desk.folders(), shared(), &recording);
    rule_for_tessel(&desk, &mut session);
    drop(session);
    let mut session = opened(&desk, &recording);
    let link: Link = "https://tessel.example/ledger".parse().unwrap();
    let kestrel = found(&mut session).into_iter().next().unwrap();

    session.take(kestrel.answer());

    assert_eq!(
        (waiting(&session), session.awaits(&link)),
        (vec![("Wolfsbane".to_owned(), false)], false)
    );
}

fn shown_names(profiles: &[Profile]) -> Vec<(String, String)> {
    profiles
        .iter()
        .map(|profile| (profile.name.clone(), profile.shown_name().to_owned()))
        .collect()
}

fn day_job(desk: &Desk) -> Vec<LocalName> {
    vec![LocalName {
        profile: kestrel(desk, "Profile 4"),
        name: "Day job".to_owned(),
    }]
}

#[test]
fn a_profile_given_a_name_of_its_own_shows_it_and_keeps_the_browsers_name_beside_it() {
    let (desk, listed, recording) = (desk(), installed(), Recording::default());
    let mut session = start(&desk, &listed, &recording);

    let named = session
        .name_profile(&kestrel(&desk, "Profile 4"), "Day job")
        .unwrap();

    assert_eq!(
        (named, shown_names(session.profiles())),
        (
            Naming::Named,
            vec![
                ("Brackenfold".to_owned(), "Day job".to_owned()),
                ("Gullhaven".to_owned(), "Gullhaven".to_owned())
            ]
        )
    );
}

#[test]
fn a_name_of_its_own_survives_a_restart() {
    let (desk, listed, recording) = (desk(), installed(), Recording::default());
    let mut session = start(&desk, &listed, &recording);
    session
        .name_profile(&kestrel(&desk, "Profile 4"), "Day job")
        .unwrap();
    drop(session);

    let restarted = start(&desk, &listed, &recording);

    assert_eq!(
        shown_names(restarted.profiles())[0],
        ("Brackenfold".to_owned(), "Day job".to_owned())
    );
}

#[test]
fn a_name_of_its_own_is_dropped_once_its_browsers_list_is_read_whole_without_the_profile() {
    let (desk, listed, recording) = (desk(), installed(), Recording::default());
    let mut session = start(&desk, &listed, &recording);
    session
        .name_profile(&kestrel(&desk, "Profile 4"), "Day job")
        .unwrap();
    write_local_state(&desk.kestrel, &[("Profile 9", "Saltmarsh")]);
    session.refresh();
    let in_memory = session.layout().names.clone();

    session.edit_layout(&create("Kiln")).unwrap();
    drop(session);

    assert_eq!(
        (in_memory, desk.reopened().layout().names.clone()),
        (Vec::new(), Vec::new())
    );
}

#[test]
fn a_name_of_its_own_is_kept_while_its_browsers_list_cannot_be_read_and_shows_when_it_can() {
    let (desk, listed, recording) = (desk(), installed(), Recording::default());
    let mut session = start(&desk, &listed, &recording);
    session
        .name_profile(&kestrel(&desk, "Profile 4"), "Day job")
        .unwrap();
    fs::write(desk.kestrel.join("Local State"), "{ damaged").unwrap();
    session.refresh();
    session.edit_layout(&create("Kiln")).unwrap();
    let while_unread = session.layout().names.clone();
    write_local_state(&desk.kestrel, &[("Profile 4", "Brackenfold")]);

    session.refresh();
    let shown = shown_names(session.profiles())[0].clone();
    drop(session);

    assert_eq!(
        (while_unread, desk.reopened().layout().names.clone(), shown),
        (
            day_job(&desk),
            day_job(&desk),
            ("Brackenfold".to_owned(), "Day job".to_owned())
        )
    );
}

#[test]
fn naming_a_profile_outside_the_catalog_is_refused_and_changes_nothing() {
    let (desk, listed, recording) = (desk(), installed(), Recording::default());
    let mut session = start(&desk, &listed, &recording);

    let refused = session.name_profile(&kestrel(&desk, "Profile 7"), "Day job");

    assert!(
        matches!(
            &refused,
            Err(SessionError::Edit(EditError::Layout(LayoutError::NoSuchProfile { profile })))
                if *profile == kestrel(&desk, "Profile 7")
        ),
        "{refused:?}"
    );
    assert_eq!(session.layout(), &Layout::default());
}

#[test]
fn an_empty_name_gives_the_profile_back_its_browsers_name_and_its_undo_restores_the_name() {
    let (desk, listed, recording) = (desk(), installed(), Recording::default());
    let mut session = start(&desk, &listed, &recording);
    session
        .name_profile(&kestrel(&desk, "Profile 4"), "Day job")
        .unwrap();

    let Naming::Cleared(dropped) = session
        .name_profile(&kestrel(&desk, "Profile 4"), "")
        .unwrap()
    else {
        panic!("the name was not dropped");
    };
    let cleared = shown_names(session.profiles())[0].clone();
    session.edit_layout(&Edit::RestoreName(dropped)).unwrap();

    assert_eq!(
        (cleared, shown_names(session.profiles())[0].clone()),
        (
            ("Brackenfold".to_owned(), "Brackenfold".to_owned()),
            ("Brackenfold".to_owned(), "Day job".to_owned())
        )
    );
}

#[test]
fn two_names_dropped_and_restored_in_the_order_they_were_dropped_return_to_their_places() {
    let (desk, listed, recording) = (desk(), installed(), Recording::default());
    write_local_state(
        &desk.kestrel,
        &[
            ("Profile 4", "Brackenfold"),
            ("Profile 5", "Saltmarsh"),
            ("Profile 6", "Kiln"),
        ],
    );
    let mut session = start(&desk, &listed, &recording);
    for (key, name) in [
        ("Profile 4", "Day job"),
        ("Profile 5", "Home"),
        ("Profile 6", "Okafors"),
    ] {
        session.name_profile(&kestrel(&desk, key), name).unwrap();
    }
    let before = session.layout().names.clone();
    let mut undos = Vec::new();
    for key in ["Profile 4", "Profile 6"] {
        if let Naming::Cleared(dropped) = session.name_profile(&kestrel(&desk, key), "").unwrap() {
            undos.push(dropped);
        }
    }

    for dropped in undos {
        session.edit_layout(&Edit::RestoreName(dropped)).unwrap();
    }

    assert_eq!(session.layout().names, before);
}

#[test]
fn the_middle_name_then_the_first_dropped_and_restored_in_the_order_dropped_return_to_their_places()
{
    let (desk, listed, recording) = (desk(), installed(), Recording::default());
    write_local_state(
        &desk.kestrel,
        &[
            ("Profile 4", "Brackenfold"),
            ("Profile 5", "Saltmarsh"),
            ("Profile 6", "Kiln"),
        ],
    );
    let mut session = start(&desk, &listed, &recording);
    for (key, name) in [
        ("Profile 4", "Day job"),
        ("Profile 5", "Home"),
        ("Profile 6", "Okafors"),
    ] {
        session.name_profile(&kestrel(&desk, key), name).unwrap();
    }
    let mut undos = Vec::new();
    for key in ["Profile 5", "Profile 4"] {
        if let Naming::Cleared(dropped) = session.name_profile(&kestrel(&desk, key), "").unwrap() {
            undos.push(dropped);
        }
    }

    for dropped in undos {
        session.edit_layout(&Edit::RestoreName(dropped)).unwrap();
    }

    assert_eq!(
        session
            .layout()
            .names
            .iter()
            .map(|named| named.name.as_str())
            .collect::<Vec<_>>(),
        ["Day job", "Home", "Okafors"]
    );
}

#[test]
fn a_name_the_browser_comes_to_give_the_profile_itself_leaves_the_layout_and_the_database() {
    let (desk, listed, recording) = (desk(), installed(), Recording::default());
    let mut session = start(&desk, &listed, &recording);
    session
        .name_profile(&kestrel(&desk, "Profile 4"), "Day job")
        .unwrap();
    write_local_state(&desk.kestrel, &[("Profile 4", "Day job")]);

    session.refresh();
    let in_memory = (
        session.layout().names.clone(),
        session.profiles()[0].local_name.clone(),
    );
    session.edit_layout(&create("Kiln")).unwrap();
    drop(session);

    assert_eq!(
        (in_memory, desk.reopened().layout().names.clone()),
        ((Vec::new(), None), Vec::new())
    );
}

#[test]
fn an_undo_restoring_a_name_the_browser_has_since_given_the_profile_keeps_no_name() {
    let (desk, listed, recording) = (desk(), installed(), Recording::default());
    let mut session = start(&desk, &listed, &recording);
    session
        .name_profile(&kestrel(&desk, "Profile 4"), "Day job")
        .unwrap();
    let Naming::Cleared(dropped) = session
        .name_profile(&kestrel(&desk, "Profile 4"), "")
        .unwrap()
    else {
        panic!("the name was not dropped");
    };
    write_local_state(&desk.kestrel, &[("Profile 4", "Day job")]);
    session.refresh();

    session.edit_layout(&Edit::RestoreName(dropped)).unwrap();

    assert_eq!(
        (
            session.layout().names.clone(),
            session.profiles()[0].local_name.clone()
        ),
        (Vec::new(), None)
    );
}

fn catalog_of<I: InstalledBrowsers, S: Starter>(
    session: &Session<Folders, I, S>,
) -> BTreeSet<ProfileId> {
    session
        .profiles()
        .iter()
        .map(|profile| profile.id.clone())
        .collect()
}

#[test]
fn reading_the_store_again_shows_a_name_and_a_theme_another_program_gave() {
    let (desk, listed, recording) = (desk(), installed(), Recording::default());
    let mut session = start(&desk, &listed, &recording);
    let mut other = desk.reopened();
    let brackenfold = session.profiles()[0].clone();
    other
        .name_profile(
            &brackenfold,
            "Day job",
            &Order::default(),
            &catalog_of(&session),
            &BTreeSet::new(),
        )
        .unwrap();
    other
        .edit_settings(&SettingsEdit::ChooseTheme(Theme::Dark))
        .unwrap();

    let shown = session.read_store_again();

    assert_eq!(
        (
            shown,
            shown_names(session.profiles())[0].clone(),
            session.settings().theme
        ),
        (
            Shown::Changed,
            ("Brackenfold".to_owned(), "Day job".to_owned()),
            Theme::Dark
        )
    );
}

#[test]
fn reading_the_store_again_when_nothing_was_written_shows_no_change() {
    let (desk, listed, recording) = (desk(), installed(), Recording::default());
    let mut session = start(&desk, &listed, &recording);
    session.edit_layout(&create("Kiln")).unwrap();

    assert_eq!(session.read_store_again(), Shown::Unchanged);
}

#[test]
fn a_browser_another_program_added_by_hand_is_read_once_the_store_is_read_again() {
    let (desk, recording) = (desk(), Recording::default());
    let listed = Listed(RefCell::new(Vec::new()));
    let mut session = start(&desk, &listed, &recording);
    desk.reopened()
        .edit_settings(&add(&desk.heronwick, &desk.added_dir()))
        .unwrap();

    session.read_store_again();
    answer_reads(&mut session);

    assert_eq!(
        session
            .browsers()
            .iter()
            .map(|browser| browser.name.as_str())
            .collect::<Vec<_>>(),
        ["heronwick"]
    );
}

#[test]
fn a_change_arriving_at_start_reads_the_store_again_and_opens_no_window() {
    let (desk, listed, recording) = (desk(), installed(), Recording::default());
    let mut session = start(&desk, &listed, &recording);
    desk.reopened()
        .edit_layout(
            &Edit::Pin(kestrel(&desk, "Profile 4")),
            &catalog_of(&session),
            &BTreeSet::new(),
        )
        .unwrap();
    let mut opening = Opening::default();

    session.arrive(&mut opening, Request::Changed);

    assert_eq!(
        (opening.window, session.layout().pinned.clone()),
        (false, vec![kestrel(&desk, "Profile 4")])
    );
}

#[test]
fn a_change_arriving_first_leaves_a_plain_start_that_awaits_its_link_callback_to_open_its_window() {
    let (desk, listed, recording) = (desk(), installed(), Recording::default());
    let mut session = start(&desk, &listed, &recording);
    let mut opening = Opening::default();

    session.arrive(&mut opening, Request::Changed);
    opening.started_plainly(true);

    assert!(opening.window);
}

#[test]
fn reading_the_store_again_reconciles_keys_of_a_profile_gone_from_a_folder_read_whole() {
    let (desk, listed, recording) = (desk(), installed(), Recording::default());
    let mut session = start(&desk, &listed, &recording);
    session
        .edit_layout(&Edit::Pin(kestrel(&desk, "Profile 4")))
        .unwrap();
    write_local_state(&desk.kestrel, &[("Profile 9", "Saltmarsh")]);
    session.refresh();

    session.read_store_again();

    assert_eq!(session.layout().pinned, Vec::new());
}

fn pinned_elsewhere(desk: &Desk, key: &str) {
    let profile = kestrel(desk, key);
    desk.reopened()
        .edit_layout(
            &Edit::Pin(profile.clone()),
            &BTreeSet::from([profile]),
            &BTreeSet::new(),
        )
        .unwrap();
}

#[test]
fn an_edit_keeps_a_pin_another_program_made_on_a_profile_newer_than_the_windows_last_read() {
    let (desk, listed, recording) = (desk(), installed(), Recording::default());
    let mut session = start(&desk, &listed, &recording);
    write_local_state(
        &desk.kestrel,
        &[("Profile 4", "Brackenfold"), ("Profile 9", "Saltmarsh")],
    );
    pinned_elsewhere(&desk, "Profile 9");

    session.edit_layout(&create("Kiln")).unwrap();
    session.edit_layout(&create("Tidewater")).unwrap();

    assert_eq!(
        desk.reopened().layout().pinned,
        [kestrel(&desk, "Profile 9")]
    );
}

#[test]
fn a_pin_another_program_made_on_a_profile_newer_than_the_windows_last_read_survives_until_it_shows()
 {
    let (desk, listed, recording) = (desk(), installed(), Recording::default());
    let mut session = start(&desk, &listed, &recording);
    write_local_state(
        &desk.kestrel,
        &[("Profile 4", "Brackenfold"), ("Profile 9", "Saltmarsh")],
    );
    pinned_elsewhere(&desk, "Profile 9");

    session.read_store_again();
    session.edit_layout(&create("Kiln")).unwrap();
    let kept = desk.reopened().layout().pinned.clone();
    answer_reads(&mut session);

    assert_eq!(
        (
            kept,
            session.layout().pinned.clone(),
            session.position(&kestrel(&desk, "Profile 9")).is_some()
        ),
        (
            vec![kestrel(&desk, "Profile 9")],
            vec![kestrel(&desk, "Profile 9")],
            true
        )
    );
}

#[test]
fn a_pin_another_program_made_on_a_profile_a_fresh_read_does_not_find_leaves_with_the_next_edit() {
    let (desk, listed, recording) = (desk(), installed(), Recording::default());
    let mut session = start(&desk, &listed, &recording);
    pinned_elsewhere(&desk, "Profile 9");

    session.read_store_again();
    answer_reads(&mut session);
    session.edit_layout(&create("Kiln")).unwrap();

    assert_eq!(desk.reopened().layout().pinned, Vec::new());
}

#[test]
fn a_read_already_under_way_when_another_program_pinned_a_new_profile_does_not_let_an_edit_drop_it()
{
    let (desk, recording) = (desk(), Recording::default());
    let installed = Shared(vec![installation("Kestrel", "brave")]);
    let mut session = Session::start(desk.folders(), installed, &recording);
    let under_way: Vec<_> = found(&mut session).into_iter().map(Read::answer).collect();
    write_local_state(
        &desk.kestrel,
        &[("Profile 4", "Brackenfold"), ("Profile 9", "Saltmarsh")],
    );
    pinned_elsewhere(&desk, "Profile 9");

    session.read_store_again();
    for answered in under_way {
        session.take(answered);
    }
    session.edit_layout(&create("Kiln")).unwrap();

    assert_eq!(
        desk.reopened().layout().pinned,
        [kestrel(&desk, "Profile 9")]
    );
}

#[test]
fn a_change_shows_a_new_profile_another_program_pinned_after_an_edit_of_the_window_saw_the_pin() {
    let (desk, listed, recording) = (desk(), installed(), Recording::default());
    let mut session = start(&desk, &listed, &recording);
    write_local_state(
        &desk.kestrel,
        &[("Profile 4", "Brackenfold"), ("Profile 9", "Saltmarsh")],
    );
    pinned_elsewhere(&desk, "Profile 9");
    session.edit_layout(&create("Kiln")).unwrap();

    session.read_store_again();
    answer_reads(&mut session);

    assert_eq!(
        (
            session.position(&kestrel(&desk, "Profile 9")).is_some(),
            session.layout().pinned.clone()
        ),
        (true, vec![kestrel(&desk, "Profile 9")])
    );
}

#[test]
fn the_sources_shown_are_each_folder_read_with_where_it_was_found() {
    let desk = desk();
    let listed = Listed(RefCell::new(vec![
        installation("Kestrel", "brave"),
        installation("Kestrel Again", "brave"),
        installation("Wolfsbane", "firefox"),
    ]));
    let recording = Recording::default();
    let mut session = start(&desk, &listed, &recording);
    session
        .edit_settings(&add(&desk.heronwick, &desk.added_dir()))
        .unwrap();
    for read in session.reads() {
        session.take(read.answer());
    }

    let shown: Vec<(PathBuf, Origin)> = session
        .sources()
        .into_iter()
        .map(|source| (source.data_dir.clone(), source.origin))
        .collect();

    assert_eq!(
        shown,
        [
            (
                desk.kestrel.clone(),
                Origin::Listed {
                    id: "brave",
                    sandbox: None,
                    place: 0
                }
            ),
            (
                desk.wolfsbane.clone(),
                Origin::Listed {
                    id: "firefox",
                    sandbox: None,
                    place: 0
                }
            ),
            (
                desk.root.path().join("Heronwick"),
                Origin::Added(BrowserId(1))
            ),
        ]
    );
}

#[test]
fn settings_edits_given_together_keep_none_when_one_is_refused() {
    let (desk, recording) = (desk(), Recording::default());
    let listed = installed();
    let mut session = start(&desk, &listed, &recording);

    let refused = session.edit_settings_all(&[
        SettingsEdit::ChooseTheme(Theme::Dark),
        SettingsEdit::SetBrowserIcon {
            browser: BrowserId(5),
            icon: None,
        },
    ]);

    assert!(
        matches!(
            refused,
            Err(SessionError::Edit(EditError::Settings(
                SettingsError::NoSuchBrowser {
                    browser: BrowserId(5)
                }
            )))
        ),
        "{refused:?}"
    );
    assert_eq!(
        (session.settings().theme, desk.reopened().settings().theme),
        (Theme::System, Theme::System)
    );
}

#[test]
fn a_browser_added_among_settings_edits_is_refused_for_a_found_browsers_folder_and_nothing_is_kept()
{
    let (desk, recording) = (desk(), Recording::default());
    let listed = installed();
    let mut session = start(&desk, &listed, &recording);

    let refused = session.edit_settings_all(&[
        SettingsEdit::ChooseTheme(Theme::Dark),
        add(&desk.heronwick, &desk.kestrel),
    ]);

    assert!(
        matches!(
            &refused,
            Err(SessionError::DataDirFound { name, .. }) if name == "Kestrel"
        ),
        "{refused:?}"
    );
    let reopened = desk.reopened();
    assert_eq!(
        (reopened.settings().theme, reopened.settings().added.len()),
        (Theme::System, 0)
    );
}

#[test]
fn the_browsers_found_are_given_their_folders_once_without_reading_a_profile() {
    let desk = desk();
    let listed = Listed(RefCell::new(vec![
        installation("Kestrel", "brave"),
        installation("Kestrel Again", "brave"),
        installation("Wolfsbane", "firefox"),
    ]));
    let recording = Recording::default();
    start(&desk, &listed, &recording)
        .edit_settings(&add(&desk.heronwick, &desk.added_dir()))
        .unwrap();
    let session = Session::open(desk.folders(), &listed, &recording);

    let found: Vec<(String, PathBuf, Origin)> = session
        .found_folders()
        .into_iter()
        .map(|folder| (folder.browser, folder.data_dir, folder.origin))
        .collect();

    assert_eq!(
        (found, session.profiles().len(), session.sources().len()),
        (
            vec![
                (
                    "Kestrel".to_owned(),
                    desk.kestrel.clone(),
                    Origin::Listed {
                        id: "brave",
                        sandbox: None,
                        place: 0
                    }
                ),
                (
                    "Wolfsbane".to_owned(),
                    desk.wolfsbane,
                    Origin::Listed {
                        id: "firefox",
                        sandbox: None,
                        place: 0
                    }
                ),
            ],
            0,
            0
        )
    );
}

struct Candidates {
    program: PathBuf,
    data_dirs: Vec<PathBuf>,
}

impl InstalledBrowsers for Candidates {
    fn list(&self) -> Vec<Installation> {
        installations(self.registrations())
    }

    fn registrations(&self) -> Vec<Registration> {
        vec![Registration {
            name: "Osprey".to_owned(),
            command: Command {
                program: self.program.clone(),
                leading_arguments: Vec::new(),
            },
            matched: Match::Unlisted {
                candidate_data_dirs: self.data_dirs.clone(),
            },
            icon: None,
        }]
    }
}

fn found_osprey(desk: &Desk, data_dirs: Vec<PathBuf>) -> Vec<(String, PathBuf, Origin)> {
    let candidates = Candidates {
        program: desk.heronwick.clone(),
        data_dirs,
    };
    Session::open(desk.folders(), candidates, NoProgram)
        .found_folders()
        .into_iter()
        .map(|folder| (folder.browser, folder.data_dir, folder.origin))
        .collect()
}

#[test]
fn an_unlisted_browser_is_found_in_the_first_of_its_folders_holding_a_profile_list_left_unread() {
    let desk = desk();
    let empty = desk.root.path().join("Osprey Empty");
    fs::create_dir_all(&empty).unwrap();
    let unread = desk.root.path().join("Osprey Unread");
    fs::create_dir_all(&unread).unwrap();
    fs::write(
        unread.join("Local State"),
        "Ossian's notes, not a profile list",
    )
    .unwrap();

    let found = found_osprey(
        &desk,
        vec![
            desk.root.path().join("Osprey Never Run"),
            empty,
            unread.clone(),
            desk.added_dir(),
        ],
    );

    assert_eq!(found, [("Osprey".to_owned(), unread, Origin::Unlisted)]);
}

#[test]
fn an_unlisted_browser_none_of_whose_folders_holds_a_profile_list_is_not_found() {
    let desk = desk();
    let empty = desk.root.path().join("Osprey Empty");
    fs::create_dir_all(empty.join("Default")).unwrap();

    let found = found_osprey(
        &desk,
        vec![desk.root.path().join("Osprey Never Run"), empty],
    );

    assert_eq!(found, []);
}

#[test]
fn a_move_whose_browser_another_program_removed_meanwhile_keeps_the_arrangement_as_it_was() {
    let (desk, recording) = (desk(), Recording::default());
    let listed = installed();
    let mut session = start(&desk, &listed, &recording);
    session
        .edit_settings(&add(&desk.heronwick, &desk.added_dir()))
        .unwrap();
    for read in session.reads() {
        session.take(read.answer());
    }
    let kept = ProfileId {
        data_dir: desk.added_dir(),
        selector: OsString::from("Profile 4"),
    };
    session.edit_layout(&Edit::Pin(kept.clone())).unwrap();
    let moved = chromium_dir(desk.root.path(), "Heronwick Moved");
    let changing = session
        .check_change(
            BrowserId(1),
            &BrowserChange {
                data_dir: Some(moved),
                ..BrowserChange::default()
            },
        )
        .unwrap();
    Store::open(&launcher_at(&desk.launcher_dir()))
        .remove_browser(BrowserId(1), &Order::default())
        .unwrap();

    let refused = session.change_browser(&changing, Stored::Carry);

    assert!(
        matches!(
            refused,
            Err(SessionError::Edit(EditError::Settings(
                SettingsError::NoSuchBrowser {
                    browser: BrowserId(1)
                }
            )))
        ),
        "{refused:?}"
    );
    assert_eq!(desk.reopened().layout().pinned, [kept]);
}
