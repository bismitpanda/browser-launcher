use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Barrier};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use std::{fs, io, thread};

use proptest::prelude::*;
use redb::{
    Database, ReadableDatabase, ReadableTable, ReadableTableMetadata, TableDefinition, TableHandle,
};
use tempfile::TempDir;

use crate::catalog::ProfileId;
use crate::fixture::{
    KESTREL, Machine, QUILLMERE, add, any_edit, any_settings_edits, at, catalog, host, launcher_at,
    listed, machine, profile, profile_in, read_whole, record, settings_edits, site,
};
use crate::installed::Identifier;
use crate::layout::{
    DeletedFolder, Edit, Folder, FolderIcon, FolderId, Layout, LayoutError, LocalName, Naming, Use,
};
use crate::locate::Directories;
use crate::order::Order;
use crate::settings::{
    AddedBrowser, BrowserId, Geometry, Position, Settings, SettingsEdit, SettingsError, Size,
    SortBy, Spacing, Theme, WorkMark,
};
use crate::store::layout_tables::{FOLDERS, USES};
use crate::store::migration::{Line, MIGRATIONS, Migration};
use crate::store::settings_tables::{SORT_BY, SPACING, THEME, WINDOW, WORK_MARK};
use crate::store::{
    Access, COPY_ATTEMPTS, DATABASE_FILE, EditError, Store, StoreError, VERSION, scratch_in,
};
use crate::table::BrowserEntry;

const UNCLEAN_FLAG_BYTE: usize = 9;

const UNCLEAN_FLAG: u8 = 2;

struct NoLauncherDir;

impl Directories for NoLauncherDir {
    type LauncherDirError = io::Error;

    fn data_dirs(&self, _: &BrowserEntry, _: Identifier) -> Vec<PathBuf> {
        Vec::new()
    }

    fn launcher_dir(&self) -> Result<PathBuf, io::Error> {
        Err(io::Error::from(io::ErrorKind::NotFound))
    }
}

fn open(launcher_dir: &Path) -> Store {
    Store::open(&launcher_at(launcher_dir))
}

fn open_as(launcher_dir: &Path, running: &str) -> Store {
    Store::open_as(&launcher_at(launcher_dir), running, MIGRATIONS)
}

fn open_migrating(launcher_dir: &Path, running: &str, migrations: &[Migration]) -> Store {
    Store::open_as(&launcher_at(launcher_dir), running, migrations)
}

fn database_path(launcher_dir: &Path) -> PathBuf {
    launcher_dir.join(DATABASE_FILE)
}

fn the_catalog() -> BTreeSet<ProfileId> {
    catalog(&["p1", "p2", "p3"])
}

fn edited(store: &mut Store, edits: &[Edit]) -> Layout {
    for edit in edits {
        store
            .edit_layout(edit, &the_catalog(), &BTreeSet::new())
            .unwrap();
    }
    store.layout().clone()
}

fn create(name: &str, icon: FolderIcon) -> Edit {
    Edit::CreateFolder {
        name: name.to_owned(),
        icon,
    }
}

fn launch(selector: &str, seconds: u64, link_host: Option<&str>, always: bool) -> Edit {
    Edit::RecordLaunch {
        profile: profile(selector),
        at: at(seconds, 125_000_007),
        host: link_host.map(host),
        always,
    }
}

fn undo_of_harbour() -> DeletedFolder {
    let layout = Layout {
        folders: vec![Folder {
            id: FolderId(1),
            name: "Harbour".to_owned(),
            icon: FolderIcon::Landmark,
        }],
        filed: BTreeMap::from([(profile("p2"), FolderId(1))]),
        ..Layout::default()
    };
    layout.deleting(FolderId(1)).unwrap().1
}

fn every_edit() -> [Edit; 13] {
    [
        Edit::Pin(profile("p1")),
        Edit::Unpin(profile("p1")),
        Edit::File {
            profile: profile("p1"),
            folder: FolderId(1),
        },
        Edit::Unfile(profile("p1")),
        create("Tidewater", FolderIcon::Coffee),
        Edit::RenameFolder {
            folder: FolderId(1),
            name: "Kiln".to_owned(),
        },
        Edit::SetFolderIcon {
            folder: FolderId(1),
            icon: FolderIcon::Plane,
        },
        Edit::DeleteFolder(FolderId(1)),
        Edit::RestoreFolder(undo_of_harbour()),
        Edit::SetRule(site("mail.larchmere.example", profile("p1"))),
        Edit::RemoveRule(host("mail.larchmere.example")),
        launch("p1", 1_700_000_000, None, false),
        launch("p2", 1_700_000_000, Some("docs.larchmere.example"), true),
    ]
}

fn every_settings_edit(machine: &Machine) -> [SettingsEdit; 5] {
    [
        SettingsEdit::ChooseTheme(Theme::Dark),
        SettingsEdit::SetCloseAfterLaunch(true),
        record(30, 45, 1100, 700),
        add(&machine.heronwick, &machine.tidewater),
        SettingsEdit::RemoveBrowser(BrowserId(1)),
    ]
}

fn assert_every_edit_refused_with_the_failure(store: &mut Store) {
    let failure = Arc::clone(store.failure().unwrap());
    let refused_with_the_failure = |refused: &Result<_, EditError>| matches!(refused, Err(EditError::Unavailable(kept)) if Arc::ptr_eq(kept, &failure));
    for edit in every_edit() {
        let refused = store
            .edit_layout(&edit, &the_catalog(), &BTreeSet::new())
            .map(drop);
        assert!(refused_with_the_failure(&refused), "{edit:?}: {refused:?}");
    }
    let deleted = store
        .delete_folder(
            FolderId(1),
            &Order::default(),
            &the_catalog(),
            &BTreeSet::new(),
        )
        .map(drop);
    assert!(refused_with_the_failure(&deleted), "{deleted:?}");
    let machine = machine();
    for edit in every_settings_edit(&machine) {
        let refused = store.edit_settings(&edit).map(drop);
        assert!(refused_with_the_failure(&refused), "{edit:?}: {refused:?}");
    }
}

fn left_unclean(launcher_dir: &Path) {
    let mut database = fs::read(database_path(launcher_dir)).unwrap();
    database[UNCLEAN_FLAG_BYTE] |= UNCLEAN_FLAG;
    fs::write(database_path(launcher_dir), database).unwrap();
}

fn failure_leaving_the_file_as_it_was(launcher_dir: &Path) -> Arc<StoreError> {
    refusal_leaving_the_file_as_it_was(launcher_dir, open)
}

fn refusal_leaving_the_file_as_it_was(
    launcher_dir: &Path,
    opening: impl FnOnce(&Path) -> Store,
) -> Arc<StoreError> {
    let before = fs::read(database_path(launcher_dir)).unwrap();
    let mut store = opening(launcher_dir);
    let failure = Arc::clone(store.failure().unwrap());
    assert_eq!(
        (store.layout(), store.settings()),
        (&Layout::default(), &Settings::default())
    );
    assert_every_edit_refused_with_the_failure(&mut store);
    drop(store);
    assert_eq!(fs::read(database_path(launcher_dir)).unwrap(), before);
    failure
}

fn after_a_session(database: &[u8], session: impl FnOnce(&mut Store)) -> Vec<u8> {
    let launcher_dir = tempfile::tempdir().unwrap();
    fs::write(database_path(launcher_dir.path()), database).unwrap();
    session(&mut open(launcher_dir.path()));
    fs::read(database_path(launcher_dir.path())).unwrap()
}

fn with_settings(store: &mut Store, edits: &[SettingsEdit]) -> Settings {
    for edit in edits {
        store.edit_settings(edit).unwrap();
    }
    store.settings().clone()
}

fn with_database(launcher_dir: &Path, write: impl FnOnce(&redb::WriteTransaction)) {
    let database = Database::create(database_path(launcher_dir)).unwrap();
    let transaction = database.begin_write().unwrap();
    write(&transaction);
    transaction.commit().unwrap();
}

fn launcher_dir_with_row<V: redb::Value + 'static>(
    table: TableDefinition<(), V>,
    value: V::SelfType<'_>,
) -> TempDir {
    let launcher_dir = tempfile::tempdir().unwrap();
    with_database(launcher_dir.path(), |transaction| {
        transaction
            .open_table(table)
            .unwrap()
            .insert((), value)
            .unwrap();
    });
    launcher_dir
}

fn launcher_dir_with_folders_table_of_another_shape() -> TempDir {
    let launcher_dir = tempfile::tempdir().unwrap();
    with_database(launcher_dir.path(), |transaction| {
        let reshaped: TableDefinition<u64, u64> = TableDefinition::new(FOLDERS.name());
        transaction
            .open_table(reshaped)
            .unwrap()
            .insert(0, 1)
            .unwrap();
    });
    launcher_dir
}

#[test]
fn the_scratch_folder_is_made_in_the_launchers_folder_and_an_open_leaves_only_the_database() {
    let launcher_dir = tempfile::tempdir().unwrap();
    edited(
        &mut open(launcher_dir.path()),
        &[create("Harbour", FolderIcon::Briefcase)],
    );

    let scratch = scratch_in(launcher_dir.path()).unwrap();
    let made_in = scratch.path().parent().map(Path::to_path_buf);
    drop(scratch);
    drop(open(launcher_dir.path()));

    assert_eq!(
        (
            made_in,
            fs::read_dir(launcher_dir.path())
                .unwrap()
                .map(|entry| entry.unwrap().file_name())
                .collect::<Vec<_>>()
        ),
        (
            Some(launcher_dir.path().to_path_buf()),
            vec!["launcher.redb".into()]
        )
    );
}

#[test]
fn a_launcher_folder_that_does_not_exist_yet_opens_as_an_empty_layout() {
    let root = tempfile::tempdir().unwrap();

    let store = open(&root.path().join("Wren").join("launcher"));

    assert!(store.failure().is_none(), "{:?}", store.failure());
    assert_eq!(store.layout(), &Layout::default());
}

#[test]
fn an_edit_returns_the_layout_it_made() {
    let launcher_dir = tempfile::tempdir().unwrap();
    let mut store = open(launcher_dir.path());

    let layout = store
        .edit_layout(&Edit::Pin(profile("p2")), &the_catalog(), &BTreeSet::new())
        .unwrap()
        .clone();

    assert_eq!(
        layout,
        Layout {
            pinned: vec![profile("p2")],
            ..Layout::default()
        }
    );
}

#[test]
fn every_part_of_the_layout_survives_a_reopen() {
    let launcher_dir = tempfile::tempdir().unwrap();
    edited(
        &mut open(launcher_dir.path()),
        &[
            create("Tidewater", FolderIcon::Building),
            create("Kiln", FolderIcon::Folder),
            create("Harbour", FolderIcon::ShoppingBag),
            Edit::DeleteFolder(FolderId(2)),
            Edit::SetFolderIcon {
                folder: FolderId(1),
                icon: FolderIcon::Baby,
            },
            Edit::File {
                profile: profile("p1"),
                folder: FolderId(3),
            },
            Edit::File {
                profile: profile("p2"),
                folder: FolderId(1),
            },
            Edit::File {
                profile: profile("p3"),
                folder: FolderId(1),
            },
            Edit::Unfile(profile("p2")),
            Edit::Pin(profile("p3")),
            Edit::Pin(profile("p1")),
            Edit::Pin(profile("p2")),
            Edit::Unpin(profile("p1")),
            launch("p2", 1_716_942_211, Some("mail.larchmere.example"), false),
            launch("p3", 1_716_942_300, Some("docs.larchmere.example"), true),
            launch("p2", 1_716_942_500, None, false),
            Edit::SetRule(site("tide.birchgate.example", profile("p1"))),
        ],
    );

    let reopened = open(launcher_dir.path());

    assert_eq!(
        reopened.layout(),
        &Layout {
            folders: vec![
                Folder {
                    id: FolderId(1),
                    name: "Tidewater".to_owned(),
                    icon: FolderIcon::Baby,
                },
                Folder {
                    id: FolderId(3),
                    name: "Harbour".to_owned(),
                    icon: FolderIcon::ShoppingBag,
                },
            ],
            filed: BTreeMap::from([(profile("p1"), FolderId(3)), (profile("p3"), FolderId(1)),]),
            pinned: vec![profile("p3"), profile("p2")],
            uses: BTreeMap::from([
                (
                    profile("p2"),
                    Use {
                        last: at(1_716_942_500, 125_000_007),
                        count: 2,
                    }
                ),
                (
                    profile("p3"),
                    Use {
                        last: at(1_716_942_300, 125_000_007),
                        count: 1,
                    }
                ),
            ]),
            rules: vec![
                site("docs.larchmere.example", profile("p3")),
                site("tide.birchgate.example", profile("p1")),
            ],
            last_opened: vec![
                site("docs.larchmere.example", profile("p3")),
                site("mail.larchmere.example", profile("p2")),
            ],
            names: Vec::new(),
        }
    );
}

#[test]
fn every_folder_icon_survives_a_reopen() {
    let launcher_dir = tempfile::tempdir().unwrap();
    let names: Vec<String> = (0..FolderIcon::ALL.len())
        .map(|index| format!("Folder {index}"))
        .collect();
    let edits: Vec<Edit> = names
        .iter()
        .zip(FolderIcon::ALL)
        .map(|(name, icon)| create(name, icon))
        .collect();
    edited(&mut open(launcher_dir.path()), &edits);

    let icons: Vec<FolderIcon> = open(launcher_dir.path())
        .layout()
        .folders
        .iter()
        .map(|folder| folder.icon)
        .collect();

    assert_eq!(icons, FolderIcon::ALL);
}

#[test]
fn a_deleted_folder_comes_back_through_its_undo_value_after_a_reopen() {
    let launcher_dir = tempfile::tempdir().unwrap();
    let mut store = open(launcher_dir.path());
    edited(
        &mut store,
        &[
            create("Tidewater", FolderIcon::Leaf),
            create("Kiln", FolderIcon::Camera),
            Edit::File {
                profile: profile("p2"),
                folder: FolderId(1),
            },
        ],
    );
    let undo = store
        .delete_folder(
            FolderId(1),
            &Order::default(),
            &the_catalog(),
            &BTreeSet::new(),
        )
        .unwrap();
    let deleted = store.layout().clone();

    edited(&mut store, &[Edit::RestoreFolder(undo)]);
    drop(store);

    assert_eq!(
        (deleted.folders.len(), open(launcher_dir.path()).layout()),
        (
            1,
            &Layout {
                folders: vec![
                    Folder {
                        id: FolderId(3),
                        name: "Tidewater".to_owned(),
                        icon: FolderIcon::Leaf,
                    },
                    Folder {
                        id: FolderId(2),
                        name: "Kiln".to_owned(),
                        icon: FolderIcon::Camera,
                    },
                ],
                filed: BTreeMap::from([(profile("p2"), FolderId(3))]),
                ..Layout::default()
            }
        )
    );
}

#[test]
fn deleting_a_folder_that_does_not_exist_is_refused_and_changes_nothing() {
    let launcher_dir = tempfile::tempdir().unwrap();
    let mut store = open(launcher_dir.path());
    let layout = edited(&mut store, &[create("Tidewater", FolderIcon::Leaf)]);

    let refused = store.delete_folder(
        FolderId(4),
        &Order::default(),
        &the_catalog(),
        &BTreeSet::new(),
    );

    assert!(
        matches!(
            &refused,
            Err(EditError::Layout(LayoutError::NoSuchFolder {
                folder: FolderId(4)
            }))
        ),
        "{refused:?}"
    );
    assert_eq!(store.layout(), &layout);
}

#[test]
fn a_launch_at_a_time_before_1970_is_refused_and_leaves_the_layout_and_the_database_as_they_were() {
    let launcher_dir = tempfile::tempdir().unwrap();
    let mut store = open(launcher_dir.path());
    let layout = edited(&mut store, &[launch("p1", 1_700_000_000, None, false)]);
    let before = UNIX_EPOCH - Duration::from_secs(1);

    let refused = store.edit_layout(
        &Edit::RecordLaunch {
            profile: profile("p2"),
            at: before,
            host: None,
            always: false,
        },
        &the_catalog(),
        &BTreeSet::new(),
    );

    assert!(
        matches!(&refused, Err(EditError::BeforeEpoch { at }) if *at == before),
        "{refused:?}"
    );
    assert_eq!(store.layout(), &layout);
    drop(store);
    assert_eq!(open(launcher_dir.path()).layout(), &layout);
}

#[test]
fn a_new_edit_that_changes_nothing_writes_nothing() {
    let launcher_dir = tempfile::tempdir().unwrap();
    edited(
        &mut open(launcher_dir.path()),
        &[
            create("Tidewater", FolderIcon::Heart),
            Edit::SetRule(site("mail.larchmere.example", profile("p1"))),
        ],
    );
    let database = fs::read(database_path(launcher_dir.path())).unwrap();

    let unchanged = after_a_session(&database, |store| {
        edited(
            store,
            &[
                Edit::SetFolderIcon {
                    folder: FolderId(1),
                    icon: FolderIcon::Heart,
                },
                Edit::SetRule(site("mail.larchmere.example", profile("p1"))),
                Edit::RemoveRule(host("docs.larchmere.example")),
            ],
        );
    });

    assert_eq!(unchanged, after_a_session(&database, |_| ()));
}

#[test]
fn an_edit_that_changes_nothing_writes_nothing() {
    let launcher_dir = tempfile::tempdir().unwrap();
    edited(&mut open(launcher_dir.path()), &[Edit::Pin(profile("p1"))]);
    let database = fs::read(database_path(launcher_dir.path())).unwrap();

    let unchanged = after_a_session(&database, |store| {
        edited(
            store,
            &[Edit::Pin(profile("p1")), Edit::Unpin(profile("p2"))],
        );
    });

    assert_eq!(unchanged, after_a_session(&database, |_| ()));
}

#[test]
fn a_database_left_unclean_by_a_launcher_that_stopped_abruptly_opens_with_its_layout() {
    let launcher_dir = tempfile::tempdir().unwrap();
    let layout = edited(
        &mut open(launcher_dir.path()),
        &[
            Edit::Pin(profile("p2")),
            launch("p2", 1_700_000_000, Some("mail.larchmere.example"), true),
        ],
    );
    left_unclean(launcher_dir.path());

    let store = open(launcher_dir.path());

    assert!(store.failure().is_none(), "{:?}", store.failure());
    assert_eq!(store.layout(), &layout);
}

#[test]
fn a_refused_edit_leaves_the_layout_as_it_was() {
    let launcher_dir = tempfile::tempdir().unwrap();
    let mut store = open(launcher_dir.path());
    let layout = edited(&mut store, &[Edit::Pin(profile("p1"))]);

    let refused = store.edit_layout(&Edit::Pin(profile("p9")), &the_catalog(), &BTreeSet::new());

    assert!(
        matches!(
            &refused,
            Err(EditError::Layout(LayoutError::NoSuchProfile { profile: named }))
                if *named == profile("p9")
        ),
        "{refused:?}"
    );
    assert_eq!(store.layout(), &layout);
}

#[test]
fn an_edit_drops_from_the_database_the_keys_of_profiles_gone_from_the_catalog() {
    let launcher_dir = tempfile::tempdir().unwrap();
    let mut store = open(launcher_dir.path());
    edited(
        &mut store,
        &[
            create("Tidewater", FolderIcon::Folder),
            Edit::File {
                profile: profile("p2"),
                folder: FolderId(1),
            },
            Edit::Pin(profile("p2")),
            Edit::Pin(profile("p3")),
            launch("p2", 1_700_000_000, Some("mail.larchmere.example"), true),
            launch("p3", 1_700_000_100, Some("docs.larchmere.example"), true),
        ],
    );

    store
        .edit_layout(
            &create("Kiln", FolderIcon::Folder),
            &catalog(&["p3"]),
            &read_whole(&[QUILLMERE]),
        )
        .unwrap();
    drop(store);

    let reopened = open(launcher_dir.path());
    let layout = reopened.layout();
    assert_eq!(
        (
            &layout.pinned,
            &layout.filed,
            layout.uses.keys().collect::<Vec<_>>(),
            &layout.rules,
            &layout.last_opened
        ),
        (
            &vec![profile("p3")],
            &BTreeMap::new(),
            vec![&profile("p3")],
            &vec![site("docs.larchmere.example", profile("p3"))],
            &vec![site("docs.larchmere.example", profile("p3"))]
        )
    );
}

#[test]
fn reconciling_the_store_drops_keys_from_the_layout_and_writes_nothing() {
    let launcher_dir = tempfile::tempdir().unwrap();
    let mut store = open(launcher_dir.path());
    edited(
        &mut store,
        &[Edit::Pin(profile("p2")), Edit::Pin(profile("p3"))],
    );

    store.reconcile(&catalog(&["p3"]), &read_whole(&[QUILLMERE]));
    let reconciled = store.layout().pinned.clone();
    drop(store);

    assert_eq!(
        (
            reconciled,
            open(launcher_dir.path()).layout().pinned.clone()
        ),
        (vec![profile("p3")], vec![profile("p2"), profile("p3")])
    );
}

#[test]
fn an_edit_keeps_in_the_database_the_keys_under_a_folder_that_was_not_read_whole() {
    let launcher_dir = tempfile::tempdir().unwrap();
    let mut store = open(launcher_dir.path());
    let kestrel = profile_in(KESTREL, "Profile 2");
    let read = BTreeSet::from([kestrel.clone(), profile("p1")]);
    for edit in [
        create("Tidewater", FolderIcon::Folder),
        Edit::File {
            profile: kestrel.clone(),
            folder: FolderId(1),
        },
        Edit::Pin(kestrel.clone()),
        Edit::Pin(profile("p1")),
        Edit::RecordLaunch {
            profile: kestrel.clone(),
            at: at(1_700_000_000, 0),
            host: Some(host("mail.larchmere.example")),
            always: true,
        },
    ] {
        store.edit_layout(&edit, &read, &BTreeSet::new()).unwrap();
    }

    store
        .edit_layout(
            &create("Kiln", FolderIcon::Folder),
            &BTreeSet::new(),
            &read_whole(&[QUILLMERE]),
        )
        .unwrap();
    drop(store);

    let reopened = open(launcher_dir.path());
    let layout = reopened.layout();
    let mail = vec![site("mail.larchmere.example", kestrel.clone())];
    assert_eq!(
        (
            &layout.pinned,
            &layout.filed,
            layout.uses.keys().collect::<Vec<_>>(),
            &layout.rules,
            &layout.last_opened
        ),
        (
            &vec![kestrel.clone()],
            &BTreeMap::from([(kestrel.clone(), FolderId(1))]),
            vec![&kestrel],
            &mail,
            &mail
        )
    );
}

#[test]
fn a_file_that_is_not_a_database_is_reported_refuses_every_edit_and_is_left_as_it_was() {
    let launcher_dir = tempfile::tempdir().unwrap();
    let garbage = b"Wren and Kiln, a ledger of tidewater accounts\n".repeat(200);
    fs::write(database_path(launcher_dir.path()), &garbage).unwrap();

    let failure = failure_leaving_the_file_as_it_was(launcher_dir.path());

    assert!(
        matches!(&*failure, StoreError::NotADatabase { path } if *path == database_path(launcher_dir.path())),
        "{failure:?}"
    );
}

fn written_at(version: &str) -> TempDir {
    let launcher_dir = tempfile::tempdir().unwrap();
    edited(
        &mut open_as(launcher_dir.path(), version),
        &[create("Tidewater", FolderIcon::Flask)],
    );
    launcher_dir
}

fn stamp_of(launcher_dir: &Path) -> Option<String> {
    let database = Database::create(database_path(launcher_dir)).unwrap();
    let transaction = database.begin_read().unwrap();
    transaction
        .open_table(VERSION)
        .unwrap()
        .get(())
        .unwrap()
        .map(|stamp| stamp.value().to_owned())
}

#[test]
fn an_edit_stamps_the_database_with_the_version_of_the_launcher_that_made_it() {
    let launcher_dir = written_at("1.2.0");
    let first = stamp_of(launcher_dir.path());

    edited(
        &mut open_as(launcher_dir.path(), "1.9.0"),
        &[Edit::Pin(profile("p2"))],
    );

    assert_eq!(
        (first, stamp_of(launcher_dir.path())),
        (Some("1.2.0".to_owned()), Some("1.9.0".to_owned()))
    );
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Opening {
    Opens,
    Newer,
    Older,
}

#[test]
fn a_database_opens_only_in_a_launcher_whose_version_is_compatible_with_the_one_that_wrote_it() {
    for (written, running, opening) in [
        ("0.1.0", "0.1.0", Opening::Opens),
        ("0.1.2", "0.1.5", Opening::Opens),
        ("0.1.5", "0.1.2", Opening::Newer),
        ("0.4.0", "0.5.0", Opening::Older),
        ("0.5.0", "0.4.0", Opening::Newer),
        ("1.2.0", "1.9.0", Opening::Opens),
        ("1.9.0", "1.2.0", Opening::Newer),
        ("1.4.0", "2.0.0", Opening::Older),
        ("2.0.0", "1.4.0", Opening::Newer),
        ("1.4.0-beta.2", "1.4.0", Opening::Opens),
        ("1.4.0-beta.2", "1.4.0-beta.2", Opening::Opens),
        ("1.4.0-beta.1", "1.4.0-beta.2", Opening::Opens),
        ("1.4.0", "1.4.0-beta.2", Opening::Newer),
    ] {
        let launcher_dir = written_at(written);

        if opening == Opening::Opens {
            let store = open_as(launcher_dir.path(), running);
            assert!(
                store.failure().is_none(),
                "{written} in {running}: {:?}",
                store.failure()
            );
            assert_eq!(
                store.layout().folders,
                vec![Folder {
                    id: FolderId(1),
                    name: "Tidewater".to_owned(),
                    icon: FolderIcon::Flask,
                }],
                "{written} in {running}"
            );
        } else {
            let failure = refusal_leaving_the_file_as_it_was(launcher_dir.path(), |launcher_dir| {
                open_as(launcher_dir, running)
            });
            let refused = match (&*failure, opening) {
                (
                    StoreError::NewerVersion {
                        path,
                        written,
                        running,
                    },
                    Opening::Newer,
                )
                | (
                    StoreError::NoMigration {
                        path,
                        written,
                        running,
                    },
                    Opening::Older,
                ) => Some((path.clone(), written.to_string(), running.to_string())),
                _ => None,
            };
            assert_eq!(
                refused,
                Some((
                    database_path(launcher_dir.path()),
                    written.to_owned(),
                    running.to_owned()
                )),
                "{written} in {running}: {failure:?}"
            );
        }
    }
}

#[test]
fn an_unclean_database_written_by_an_incompatible_version_is_refused_and_left_as_it_was() {
    let launcher_dir = written_at("0.5.0");
    left_unclean(launcher_dir.path());

    let failure = refusal_leaving_the_file_as_it_was(launcher_dir.path(), |launcher_dir| {
        open_as(launcher_dir, "0.4.0")
    });

    assert!(
        matches!(&*failure, StoreError::NewerVersion { .. }),
        "{failure:?}"
    );
}

#[test]
fn a_stamp_that_is_not_a_version_is_reported_and_the_database_left_as_it_was() {
    let launcher_dir = launcher_dir_with_row(VERSION, "the spring release");

    let failure = failure_leaving_the_file_as_it_was(launcher_dir.path());

    assert!(
        matches!(
            &*failure,
            StoreError::UnknownVersion { path, stamp, .. }
                if *path == database_path(launcher_dir.path()) && stamp == "the spring release"
        ),
        "{failure:?}"
    );
}

#[test]
fn a_database_with_no_stamp_opens_with_what_it_holds() {
    let launcher_dir = launcher_dir_with_row(THEME, 2);

    let store = open_as(launcher_dir.path(), "3.1.4");

    assert!(store.failure().is_none(), "{:?}", store.failure());
    assert_eq!(store.settings().theme, Theme::Dark);
}

#[test]
fn a_launcher_whose_own_version_is_not_a_version_refuses_every_edit_and_leaves_the_file_as_it_was()
{
    let launcher_dir = written_at("0.1.0");

    let failure = refusal_leaving_the_file_as_it_was(launcher_dir.path(), |launcher_dir| {
        open_as(launcher_dir, "nightly")
    });

    assert!(
        matches!(&*failure, StoreError::LauncherVersion { version, .. } if version == "nightly"),
        "{failure:?}"
    );
}

#[test]
fn a_database_held_open_by_a_program_that_does_not_share_it_is_reported_as_in_use() {
    let launcher_dir = tempfile::tempdir().unwrap();
    edited(&mut open(launcher_dir.path()), &[Edit::Pin(profile("p1"))]);
    let holding = Database::create(database_path(launcher_dir.path())).unwrap();

    let store = open(launcher_dir.path());

    drop(holding);
    assert!(
        matches!(
            store.failure().map(AsRef::as_ref),
            Some(StoreError::InUse { path }) if *path == database_path(launcher_dir.path())
        ),
        "{:?}",
        store.failure()
    );
}

#[test]
fn a_launcher_folder_that_cannot_be_resolved_is_reported() {
    let store = Store::open(&NoLauncherDir);

    assert!(
        matches!(
            store.failure().map(AsRef::as_ref),
            Some(StoreError::LauncherDirUnresolved { .. })
        ),
        "{:?}",
        store.failure()
    );
}

#[test]
fn an_opened_store_names_the_folder_it_keeps_its_database_in() {
    let root = tempfile::tempdir().unwrap();
    let launcher_dir = root.path().join("Wren").join("launcher");

    let store = open(&launcher_dir);

    assert_eq!(store.launcher_dir(), Some(launcher_dir.as_path()));
}

#[test]
fn a_store_whose_folder_cannot_be_created_still_names_that_folder() {
    let root = tempfile::tempdir().unwrap();
    fs::write(root.path().join("Wren"), "a file in the way").unwrap();
    let launcher_dir = root.path().join("Wren").join("launcher");

    let store = open(&launcher_dir);

    assert_eq!(store.launcher_dir(), Some(launcher_dir.as_path()));
}

#[test]
fn a_store_whose_folder_cannot_be_resolved_names_no_folder() {
    let store = Store::open(&NoLauncherDir);

    assert_eq!(store.launcher_dir(), None);
}

#[test]
fn a_launcher_folder_that_cannot_be_created_is_reported() {
    let root = tempfile::tempdir().unwrap();
    fs::write(root.path().join("Wren"), "a file in the way").unwrap();
    let launcher_dir = root.path().join("Wren").join("launcher");

    let store = open(&launcher_dir);

    assert!(
        matches!(
            store.failure().map(AsRef::as_ref),
            Some(StoreError::LauncherDirUncreatable { path, .. }) if *path == launcher_dir
        ),
        "{:?}",
        store.failure()
    );
}

#[test]
fn a_database_file_the_file_system_refuses_is_reported() {
    let launcher_dir = tempfile::tempdir().unwrap();
    fs::create_dir(database_path(launcher_dir.path())).unwrap();

    let store = open(launcher_dir.path());

    assert!(
        matches!(
            store.failure().map(AsRef::as_ref),
            Some(StoreError::FileSystem { path, .. }) if *path == database_path(launcher_dir.path())
        ),
        "{:?}",
        store.failure()
    );
}

#[test]
fn a_file_with_the_database_signature_and_nothing_readable_after_it_is_unreadable_and_left_as_it_was()
 {
    let launcher_dir = tempfile::tempdir().unwrap();
    let mut damaged = b"redb\x1A\x0A\xA9\x0D\x0A".to_vec();
    damaged.resize(8192, 0);
    fs::write(database_path(launcher_dir.path()), &damaged).unwrap();

    let failure = failure_leaving_the_file_as_it_was(launcher_dir.path());

    assert!(
        matches!(
            &*failure,
            StoreError::Unreadable { path, .. } if *path == database_path(launcher_dir.path())
        ),
        "{failure:?}"
    );
}

#[test]
fn a_database_with_damaged_pages_is_unreadable_and_left_as_it_was() {
    let written = tempfile::tempdir().unwrap();
    edited(
        &mut open(written.path()),
        &[
            create("Tidewater", FolderIcon::Folder),
            Edit::Pin(profile("p2")),
        ],
    );
    let database = fs::read(database_path(written.path())).unwrap();

    for divisor in [16, 8, 4, 2] {
        let launcher_dir = tempfile::tempdir().unwrap();
        let mut damaged = database.clone();
        let start = damaged.len() / divisor;
        damaged[start..start + 4096].fill(0xA5);
        fs::write(database_path(launcher_dir.path()), &damaged).unwrap();

        let failure = failure_leaving_the_file_as_it_was(launcher_dir.path());

        assert!(
            matches!(&*failure, StoreError::Unreadable { .. }),
            "{divisor}: {failure:?}"
        );
    }
}

#[test]
fn a_table_of_another_shape_makes_the_database_unreadable_and_leaves_it_as_it_was() {
    let launcher_dir = launcher_dir_with_folders_table_of_another_shape();

    let failure = failure_leaving_the_file_as_it_was(launcher_dir.path());

    assert!(
        matches!(&*failure, StoreError::Unreadable { .. }),
        "{failure:?}"
    );
}

#[test]
fn an_unclean_database_with_a_table_of_another_shape_is_unreadable_and_left_as_it_was() {
    let launcher_dir = launcher_dir_with_folders_table_of_another_shape();
    left_unclean(launcher_dir.path());

    let failure = failure_leaving_the_file_as_it_was(launcher_dir.path());

    assert!(
        matches!(&*failure, StoreError::Unreadable { .. }),
        "{failure:?}"
    );
}

fn launcher_dir_with_folder_icon(code: u8) -> TempDir {
    let launcher_dir = tempfile::tempdir().unwrap();
    with_database(launcher_dir.path(), |transaction| {
        transaction
            .open_table(FOLDERS)
            .unwrap()
            .insert(0, (1, "Tidewater", code))
            .unwrap();
    });
    launcher_dir
}

#[test]
fn a_folder_icon_this_version_does_not_know_is_reported_and_the_database_left_as_it_was() {
    let launcher_dir = launcher_dir_with_folder_icon(30);

    let failure = failure_leaving_the_file_as_it_was(launcher_dir.path());

    assert!(
        matches!(
            &*failure,
            StoreError::UnknownFolderIcon { path, code: 30 } if *path == database_path(launcher_dir.path())
        ),
        "{failure:?}"
    );
}

#[test]
fn an_unclean_database_with_a_folder_icon_this_version_does_not_know_is_left_as_it_was() {
    let launcher_dir = launcher_dir_with_folder_icon(200);
    left_unclean(launcher_dir.path());

    let failure = failure_leaving_the_file_as_it_was(launcher_dir.path());

    assert!(
        matches!(&*failure, StoreError::UnknownFolderIcon { code: 200, .. }),
        "{failure:?}"
    );
}

#[test]
fn a_use_at_a_time_this_system_cannot_hold_is_reported_and_the_database_left_as_it_was() {
    let launcher_dir = tempfile::tempdir().unwrap();
    with_database(launcher_dir.path(), |transaction| {
        transaction
            .open_table(USES)
            .unwrap()
            .insert((QUILLMERE, "p1"), (u64::MAX, 0, 1))
            .unwrap();
    });

    let failure = failure_leaving_the_file_as_it_was(launcher_dir.path());

    assert!(
        matches!(
            &*failure,
            StoreError::TimeOutOfRange { path, seconds: u64::MAX } if *path == database_path(launcher_dir.path())
        ),
        "{failure:?}"
    );
}

#[test]
fn a_settings_edit_returns_the_settings_it_made() {
    let launcher_dir = tempfile::tempdir().unwrap();
    let mut store = open(launcher_dir.path());

    let settings = store
        .edit_settings(&SettingsEdit::SetCloseAfterLaunch(false))
        .unwrap()
        .clone();

    assert_eq!(
        settings,
        Settings {
            close_after_launch: false,
            ..Settings::default()
        }
    );
}

#[test]
fn every_setting_and_every_added_browser_survive_a_reopen() {
    let launcher_dir = tempfile::tempdir().unwrap();
    let machine = machine();
    with_settings(
        &mut open(launcher_dir.path()),
        &[
            SettingsEdit::ChooseTheme(Theme::Dark),
            SettingsEdit::SetCloseAfterLaunch(false),
            record(-1280, 64, 1366, 742),
            SettingsEdit::ChooseWorkMark(WorkMark::Badge),
            SettingsEdit::ChooseSpacing(Spacing::Spacious),
            SettingsEdit::ChooseSortBy(SortBy::RecentlyUsed),
            add(&machine.ospreyton, &machine.kiln),
            add(&machine.heronwick, &machine.saltmarsh),
            add(&machine.heronwick, &machine.tidewater),
            SettingsEdit::SetBrowserIcon {
                browser: BrowserId(3),
                icon: Some(machine.picture.clone()),
            },
            SettingsEdit::RemoveBrowser(BrowserId(2)),
        ],
    );

    let reopened = open(launcher_dir.path());

    assert_eq!(
        reopened.settings(),
        &Settings {
            theme: Theme::Dark,
            close_after_launch: false,
            geometry: Some(Geometry {
                position: Position { x: -1280, y: 64 },
                size: Size::new(1366, 742).unwrap(),
            }),
            added: vec![
                AddedBrowser {
                    id: BrowserId(1),
                    name: "ospreyton".to_owned(),
                    executable: machine.root.path().join("ospreyton"),
                    data_dir: machine.root.path().join("Kiln"),
                    icon: None,
                },
                AddedBrowser {
                    id: BrowserId(3),
                    name: "heronwick".to_owned(),
                    executable: machine.root.path().join("heronwick.AppImage"),
                    data_dir: machine.root.path().join("Tidewater"),
                    icon: Some(machine.root.path().join("Kestrel Mark.png")),
                },
            ],
            work_mark: WorkMark::Badge,
            spacing: Spacing::Spacious,
            sort_by: SortBy::RecentlyUsed,
        }
    );
}

#[test]
fn every_theme_survives_a_reopen() {
    for theme in [Theme::System, Theme::Light, Theme::Dark] {
        let launcher_dir = tempfile::tempdir().unwrap();
        with_settings(
            &mut open(launcher_dir.path()),
            &[
                SettingsEdit::SetCloseAfterLaunch(false),
                SettingsEdit::ChooseTheme(theme),
            ],
        );

        assert_eq!(open(launcher_dir.path()).settings().theme, theme);
    }
}

#[test]
fn closing_after_a_launch_turned_back_on_survives_a_reopen() {
    let launcher_dir = tempfile::tempdir().unwrap();
    with_settings(
        &mut open(launcher_dir.path()),
        &[
            SettingsEdit::SetCloseAfterLaunch(false),
            SettingsEdit::SetCloseAfterLaunch(true),
        ],
    );

    assert!(open(launcher_dir.path()).settings().close_after_launch);
}

#[test]
fn a_database_that_never_kept_the_choice_closes_after_a_launch() {
    let launcher_dir = tempfile::tempdir().unwrap();
    edited(
        &mut open(launcher_dir.path()),
        &[create("Tidewater", FolderIcon::Folder)],
    );

    assert!(open(launcher_dir.path()).settings().close_after_launch);
}

#[test]
fn a_settings_edit_that_changes_nothing_writes_nothing() {
    let launcher_dir = tempfile::tempdir().unwrap();
    with_settings(
        &mut open(launcher_dir.path()),
        &[
            SettingsEdit::ChooseTheme(Theme::Light),
            SettingsEdit::SetCloseAfterLaunch(false),
            record(30, 45, 1100, 700),
        ],
    );
    let database = fs::read(database_path(launcher_dir.path())).unwrap();

    let unchanged = after_a_session(&database, |store| {
        with_settings(
            store,
            &[
                SettingsEdit::ChooseTheme(Theme::Light),
                SettingsEdit::SetCloseAfterLaunch(false),
                record(30, 45, 1100, 700),
            ],
        );
    });

    assert_eq!(unchanged, after_a_session(&database, |_| ()));
}

#[test]
fn a_refused_settings_edit_leaves_the_settings_and_the_database_as_they_were() {
    let launcher_dir = tempfile::tempdir().unwrap();
    let machine = machine();
    let mut store = open(launcher_dir.path());
    let settings = with_settings(
        &mut store,
        &[
            SettingsEdit::ChooseTheme(Theme::Light),
            add(&machine.heronwick, &machine.tidewater),
        ],
    );

    let refused = store.edit_settings(&add(&machine.heronwick, &machine.tidewater));
    assert!(
        matches!(
            &refused,
            Err(EditError::Settings(SettingsError::DataDirTaken { .. }))
        ),
        "{refused:?}"
    );
    assert_eq!(store.settings(), &settings);
    drop(store);
    assert_eq!(open(launcher_dir.path()).settings(), &settings);
}

#[test]
fn a_layout_edit_leaves_the_settings_as_they_were_after_a_reopen() {
    let launcher_dir = tempfile::tempdir().unwrap();
    let machine = machine();
    let mut store = open(launcher_dir.path());
    let settings = with_settings(
        &mut store,
        &[
            SettingsEdit::ChooseTheme(Theme::Dark),
            add(&machine.ospreyton, &machine.kiln),
        ],
    );

    edited(
        &mut store,
        &[
            create("Tidewater", FolderIcon::Folder),
            Edit::Pin(profile("p1")),
        ],
    );
    drop(store);

    assert_eq!(open(launcher_dir.path()).settings(), &settings);
}

#[test]
fn a_settings_edit_leaves_the_layout_as_it_was_after_a_reopen() {
    let launcher_dir = tempfile::tempdir().unwrap();
    let machine = machine();
    let mut store = open(launcher_dir.path());
    let layout = edited(
        &mut store,
        &[
            create("Tidewater", FolderIcon::Folder),
            Edit::Pin(profile("p1")),
            launch("p1", 1_700_000_000, Some("mail.larchmere.example"), true),
        ],
    );

    with_settings(
        &mut store,
        &[
            SettingsEdit::ChooseTheme(Theme::Dark),
            add(&machine.ospreyton, &machine.kiln),
        ],
    );
    drop(store);

    assert_eq!(open(launcher_dir.path()).layout(), &layout);
}

#[test]
fn a_theme_this_version_does_not_know_is_reported_and_the_database_left_as_it_was() {
    let launcher_dir = launcher_dir_with_row(THEME, 7);

    let failure = failure_leaving_the_file_as_it_was(launcher_dir.path());

    assert!(
        matches!(
            &*failure,
            StoreError::UnknownTheme { path, code: 7 } if *path == database_path(launcher_dir.path())
        ),
        "{failure:?}"
    );
}

#[test]
fn a_mark_this_version_does_not_know_is_reported_and_the_database_left_as_it_was() {
    let launcher_dir = launcher_dir_with_row(WORK_MARK, 9);

    let failure = failure_leaving_the_file_as_it_was(launcher_dir.path());

    assert!(
        matches!(
            &*failure,
            StoreError::UnknownWorkMark { path, code: 9 } if *path == database_path(launcher_dir.path())
        ),
        "{failure:?}"
    );
}

#[test]
fn each_stored_mark_reads_back_as_the_mark_written() {
    for (code, mark) in [
        (0, WorkMark::Badge),
        (1, WorkMark::BeforeName),
        (2, WorkMark::Unmarked),
    ] {
        let launcher_dir = launcher_dir_with_row(WORK_MARK, code);

        assert_eq!(
            open(launcher_dir.path()).settings().work_mark,
            mark,
            "{code}"
        );
    }
}

#[test]
fn a_spacing_this_version_does_not_know_is_reported_and_the_database_left_as_it_was() {
    let launcher_dir = launcher_dir_with_row(SPACING, 5);

    let failure = failure_leaving_the_file_as_it_was(launcher_dir.path());

    assert!(
        matches!(
            &*failure,
            StoreError::UnknownSpacing { path, code: 5 } if *path == database_path(launcher_dir.path())
        ),
        "{failure:?}"
    );
}

#[test]
fn each_stored_spacing_reads_back_as_the_spacing_written() {
    for (code, spacing) in [
        (0, Spacing::Compact),
        (1, Spacing::Comfortable),
        (2, Spacing::Spacious),
    ] {
        let launcher_dir = launcher_dir_with_row(SPACING, code);

        assert_eq!(
            open(launcher_dir.path()).settings().spacing,
            spacing,
            "{code}"
        );
    }
}

#[test]
fn a_database_written_with_no_spacing_reads_as_compact() {
    let launcher_dir = launcher_dir_with_row(WORK_MARK, 0);

    assert_eq!(
        open(launcher_dir.path()).settings().spacing,
        Spacing::Compact
    );
}

#[test]
fn a_sort_order_this_version_does_not_know_is_reported_and_the_database_left_as_it_was() {
    let launcher_dir = launcher_dir_with_row(SORT_BY, 7);

    let failure = failure_leaving_the_file_as_it_was(launcher_dir.path());

    assert!(
        matches!(
            &*failure,
            StoreError::UnknownSortBy { path, code: 7 } if *path == database_path(launcher_dir.path())
        ),
        "{failure:?}"
    );
}

#[test]
fn each_stored_sort_order_reads_back_as_the_order_written() {
    for (code, order) in [(0, SortBy::Name), (1, SortBy::RecentlyUsed)] {
        let launcher_dir = launcher_dir_with_row(SORT_BY, code);

        assert_eq!(
            open(launcher_dir.path()).settings().sort_by,
            order,
            "{code}"
        );
    }
}

#[test]
fn a_database_written_with_no_sort_order_reads_as_by_name() {
    let launcher_dir = launcher_dir_with_row(SPACING, 2);

    assert_eq!(open(launcher_dir.path()).settings().sort_by, SortBy::Name);
}

#[test]
fn a_settings_edit_leaves_a_table_this_version_does_not_name_as_it_was() {
    let later: TableDefinition<(), u8> = TableDefinition::new("a_later_setting");
    let launcher_dir = launcher_dir_with_row(later, 3);

    with_settings(
        &mut open(launcher_dir.path()),
        &[SettingsEdit::ChooseSortBy(SortBy::RecentlyUsed)],
    );

    let database = Database::open(database_path(launcher_dir.path())).unwrap();
    let read = database.begin_read().unwrap();
    assert_eq!(
        (
            read.open_table(later)
                .unwrap()
                .get(())
                .unwrap()
                .unwrap()
                .value(),
            read.open_table(SORT_BY)
                .unwrap()
                .get(())
                .unwrap()
                .unwrap()
                .value(),
        ),
        (3, 1)
    );
}

#[test]
fn a_stored_window_of_no_height_reads_back_as_no_geometry() {
    let launcher_dir = launcher_dir_with_row(WINDOW, (20, 35, 960, 0));

    let store = open(launcher_dir.path());

    assert!(store.failure().is_none(), "{:?}", store.failure());
    assert_eq!(store.settings().geometry, None);
}

const RAN: TableDefinition<u64, &str> = TableDefinition::new("migrations_ran");

fn ran(transaction: &redb::WriteTransaction, step: &str) -> Result<(), redb::Error> {
    let mut table = transaction.open_table(RAN)?;
    let next = table.len()?;
    table.insert(next, step)?;
    Ok(())
}

fn from_0_1(transaction: &redb::WriteTransaction) -> Result<(), redb::Error> {
    ran(transaction, "0.1 to 0.2")
}

fn from_0_2(transaction: &redb::WriteTransaction) -> Result<(), redb::Error> {
    ran(transaction, "0.2 to 0.3")
}

fn from_0_3(transaction: &redb::WriteTransaction) -> Result<(), redb::Error> {
    ran(transaction, "0.3 to 0.4")
}

fn from_0_4(transaction: &redb::WriteTransaction) -> Result<(), redb::Error> {
    ran(transaction, "0.4 to 0.5")
}

fn darkening(transaction: &redb::WriteTransaction) -> Result<(), redb::Error> {
    transaction.open_table(THEME)?.insert((), 2)?;
    Ok(())
}

fn writing_a_theme_this_version_does_not_know(
    transaction: &redb::WriteTransaction,
) -> Result<(), redb::Error> {
    transaction.open_table(THEME)?.insert((), 99)?;
    Ok(())
}

fn reading_folders_as_another_shape(
    transaction: &redb::WriteTransaction,
) -> Result<(), redb::Error> {
    let reshaped: TableDefinition<u64, u64> = TableDefinition::new(FOLDERS.name());
    transaction.open_table(reshaped)?;
    Ok(())
}

fn steps_ran(launcher_dir: &Path) -> Vec<String> {
    let database = Database::create(database_path(launcher_dir)).unwrap();
    let transaction = database.begin_read().unwrap();
    transaction
        .open_table(RAN)
        .unwrap()
        .iter()
        .unwrap()
        .map(|entry| entry.unwrap().1.value().to_owned())
        .collect()
}

#[test]
fn a_database_from_the_line_before_is_migrated_read_and_stamped_with_the_running_version() {
    let launcher_dir = written_at("0.4.2");

    let store = open_migrating(
        launcher_dir.path(),
        "0.5.1",
        &[Migration::new(Line::Minor(4), Line::Minor(5), darkening)],
    );

    assert!(store.failure().is_none(), "{:?}", store.failure());
    assert_eq!(
        (store.settings().theme, store.layout().folders.len()),
        (Theme::Dark, 1)
    );
    drop(store);
    assert_eq!(
        (
            stamp_of(launcher_dir.path()),
            fs::read_dir(launcher_dir.path())
                .unwrap()
                .map(|entry| entry.unwrap().file_name())
                .collect::<Vec<_>>()
        ),
        (Some("0.5.1".to_owned()), vec!["launcher.redb".into()])
    );
}

#[test]
fn the_steps_from_the_databases_line_run_in_order_and_none_before_it_runs() {
    let launcher_dir = written_at("0.3.0");

    let store = open_migrating(
        launcher_dir.path(),
        "0.5.0",
        &[
            Migration::new(Line::Minor(4), Line::Minor(5), from_0_4),
            Migration::new(Line::Minor(1), Line::Minor(2), from_0_1),
            Migration::new(Line::Minor(3), Line::Minor(4), from_0_3),
            Migration::new(Line::Minor(2), Line::Minor(3), from_0_2),
        ],
    );

    assert!(store.failure().is_none(), "{:?}", store.failure());
    drop(store);
    assert_eq!(steps_ran(launcher_dir.path()), ["0.3 to 0.4", "0.4 to 0.5"]);
}

#[test]
fn a_database_with_a_step_missing_on_its_way_is_refused_and_left_as_it_was() {
    let launcher_dir = written_at("0.3.0");

    let failure = refusal_leaving_the_file_as_it_was(launcher_dir.path(), |launcher_dir| {
        open_migrating(
            launcher_dir,
            "0.6.0",
            &[
                Migration::new(Line::Minor(3), Line::Minor(4), from_0_3),
                Migration::new(Line::Minor(5), Line::Minor(6), from_0_4),
            ],
        )
    });

    assert!(
        matches!(
            &*failure,
            StoreError::NoMigration { written, running, .. }
                if written.to_string() == "0.3.0" && running.to_string() == "0.6.0"
        ),
        "{failure:?}"
    );
}

#[test]
fn a_step_that_fails_refuses_the_database_and_leaves_it_as_it_was() {
    let launcher_dir = written_at("0.3.0");

    let failure = refusal_leaving_the_file_as_it_was(launcher_dir.path(), |launcher_dir| {
        open_migrating(
            launcher_dir,
            "0.5.0",
            &[
                Migration::new(Line::Minor(3), Line::Minor(4), from_0_3),
                Migration::new(
                    Line::Minor(4),
                    Line::Minor(5),
                    reading_folders_as_another_shape,
                ),
            ],
        )
    });

    assert!(
        matches!(
            &*failure,
            StoreError::MigrationFailed { written, running, .. }
                if written.to_string() == "0.3.0" && running.to_string() == "0.5.0"
        ),
        "{failure:?}"
    );
}

#[test]
fn a_migration_whose_result_this_version_cannot_read_is_refused_and_leaves_the_file_as_it_was() {
    let launcher_dir = written_at("0.3.0");

    let failure = refusal_leaving_the_file_as_it_was(launcher_dir.path(), |launcher_dir| {
        open_migrating(
            launcher_dir,
            "0.4.0",
            &[Migration::new(
                Line::Minor(3),
                Line::Minor(4),
                writing_a_theme_this_version_does_not_know,
            )],
        )
    });

    assert!(
        matches!(
            &*failure,
            StoreError::UnknownTheme { path, code: 99 } if *path == database_path(launcher_dir.path())
        ),
        "{failure:?}"
    );
}

#[test]
fn a_database_from_a_newer_launcher_is_refused_and_no_migration_runs() {
    let launcher_dir = written_at("0.5.0");

    let failure = refusal_leaving_the_file_as_it_was(launcher_dir.path(), |launcher_dir| {
        open_migrating(
            launcher_dir,
            "0.4.0",
            &[Migration::new(Line::Minor(5), Line::Minor(4), from_0_4)],
        )
    });

    assert!(
        matches!(&*failure, StoreError::NewerVersion { .. }),
        "{failure:?}"
    );
}

#[test]
fn a_database_on_the_launchers_own_line_that_it_refuses_is_not_migrated() {
    let launcher_dir = written_at("1.4.0-beta.1");

    let failure = refusal_leaving_the_file_as_it_was(launcher_dir.path(), |launcher_dir| {
        open_migrating(
            launcher_dir,
            "1.5.0-beta.1",
            &[Migration::new(Line::Major(1), Line::Major(1), from_0_4)],
        )
    });

    assert!(
        matches!(&*failure, StoreError::NoMigration { .. }),
        "{failure:?}"
    );
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(48))]

    #[test]
    fn any_sequence_of_settings_edits_reads_back_equal_after_a_reopen(steps in any_settings_edits()) {
        let launcher_dir = tempfile::tempdir().unwrap();
        let machine = machine();
        let mut store = open(launcher_dir.path());
        for edit in settings_edits(&machine, &steps) {
            let _ = store.edit_settings(&edit);
        }
        let settings = store.settings().clone();
        drop(store);

        let reopened = open(launcher_dir.path());
        prop_assert_eq!(reopened.settings(), &settings);
    }

    #[test]
    fn any_sequence_of_layout_edits_reads_back_equal_after_a_reopen(
        edits in prop::collection::vec(any_edit(), 0..30),
    ) {
        let launcher_dir = tempfile::tempdir().unwrap();
        let mut store = open(launcher_dir.path());
        for edit in &edits {
            let _ = store.edit_layout(edit, &the_catalog(), &BTreeSet::new());
        }
        let layout = store.layout().clone();
        drop(store);

        let reopened = open(launcher_dir.path());
        prop_assert_eq!(reopened.layout(), &layout);
    }
}

fn name(store: &mut Store, selector: &str, own: &str, typed: &str) -> Naming {
    store
        .name_profile(
            &listed(selector, own),
            typed,
            &Order::default(),
            &the_catalog(),
            &BTreeSet::new(),
        )
        .unwrap()
}

fn local(selector: &str, name: &str) -> LocalName {
    LocalName {
        profile: profile(selector),
        name: name.to_owned(),
    }
}

#[test]
fn names_of_its_own_survive_a_reopen_in_the_order_they_were_given() {
    let launcher_dir = tempfile::tempdir().unwrap();
    let mut store = open(launcher_dir.path());
    name(&mut store, "p3", "Saltmarsh", "Okafors");
    name(&mut store, "p1", "Kiln", "Dzień pracy");
    name(&mut store, "p2", "Heron", "Home");
    name(&mut store, "p3", "Saltmarsh", "Okafor family");
    drop(store);

    assert_eq!(
        open(launcher_dir.path()).layout().names,
        [
            local("p3", "Okafor family"),
            local("p1", "Dzień pracy"),
            local("p2", "Home")
        ]
    );
}

#[test]
fn a_dropped_name_leaves_the_database_and_comes_back_through_its_undo_value_after_a_reopen() {
    let launcher_dir = tempfile::tempdir().unwrap();
    let mut store = open(launcher_dir.path());
    name(&mut store, "p1", "Kiln", "Day job");
    name(&mut store, "p2", "Heron", "Home");
    let Naming::Cleared(dropped) = name(&mut store, "p1", "Kiln", "") else {
        panic!("the name was not dropped");
    };
    drop(store);
    let mut reopened = open(launcher_dir.path());
    let after_drop = reopened.layout().names.clone();

    edited(&mut reopened, &[Edit::RestoreName(dropped)]);
    drop(reopened);

    assert_eq!(
        (after_drop, open(launcher_dir.path()).layout().names.clone()),
        (
            vec![local("p2", "Home")],
            vec![local("p1", "Day job"), local("p2", "Home")]
        )
    );
}

#[test]
fn a_database_written_before_names_of_their_own_opens_with_none() {
    let launcher_dir = tempfile::tempdir().unwrap();
    with_database(launcher_dir.path(), |transaction| {
        transaction
            .open_table(FOLDERS)
            .unwrap()
            .insert(0, (1, "Tidewater", 0))
            .unwrap();
    });

    let store = open(launcher_dir.path());

    assert_eq!(
        (
            store.failure().map(ToString::to_string),
            store.layout().folders.len(),
            store.layout().names.clone()
        ),
        (None, 1, Vec::new())
    );
}

#[test]
fn a_name_that_changes_nothing_writes_nothing() {
    let launcher_dir = tempfile::tempdir().unwrap();
    name(&mut open(launcher_dir.path()), "p1", "Kiln", "Day job");
    let database = fs::read(database_path(launcher_dir.path())).unwrap();

    let unchanged = after_a_session(&database, |store| {
        name(store, "p1", "Kiln", "Day job");
        name(store, "p2", "Heron", "Heron");
        name(store, "p3", "Saltmarsh", "");
    });

    assert_eq!(unchanged, after_a_session(&database, |_| ()));
}

#[test]
fn naming_a_profile_is_refused_with_the_failure_of_a_database_that_did_not_open() {
    let launcher_dir = tempfile::tempdir().unwrap();
    fs::write(database_path(launcher_dir.path()), b"not a database").unwrap();
    let mut store = open(launcher_dir.path());
    let failure = Arc::clone(store.failure().unwrap());

    let refused = store.name_profile(
        &listed("p1", "Kiln"),
        "Day job",
        &Order::default(),
        &the_catalog(),
        &BTreeSet::new(),
    );

    assert!(
        matches!(&refused, Err(EditError::Unavailable(kept)) if Arc::ptr_eq(kept, &failure)),
        "{refused:?}"
    );
}

fn pin(store: &mut Store, selector: &str) -> Result<Vec<ProfileId>, EditError> {
    store
        .edit_layout(
            &Edit::Pin(profile(selector)),
            &the_catalog(),
            &BTreeSet::new(),
        )
        .map(|layout| layout.pinned.clone())
}

#[test]
fn neither_of_two_stores_pins_is_lost_whichever_of_them_pins_first() {
    for one_first in [true, false] {
        let launcher_dir = tempfile::tempdir().unwrap();
        let (mut one, mut other) = (open(launcher_dir.path()), open(launcher_dir.path()));
        let (first, second) = if one_first {
            (&mut one, &mut other)
        } else {
            (&mut other, &mut one)
        };

        pin(first, "p3").unwrap();
        let seen_by_second = pin(second, "p1").unwrap();
        drop((one, other));

        assert_eq!(
            (
                seen_by_second,
                open(launcher_dir.path()).layout().pinned.clone()
            ),
            (
                vec![profile("p3"), profile("p1")],
                vec![profile("p3"), profile("p1")]
            ),
            "{one_first}"
        );
    }
}

#[test]
fn neither_of_two_stores_settings_is_lost_whichever_of_them_changes_first() {
    for one_first in [true, false] {
        let launcher_dir = tempfile::tempdir().unwrap();
        let (mut one, mut other) = (open(launcher_dir.path()), open(launcher_dir.path()));
        let (first, second) = if one_first {
            (&mut one, &mut other)
        } else {
            (&mut other, &mut one)
        };

        first
            .edit_settings(&SettingsEdit::ChooseTheme(Theme::Dark))
            .unwrap();
        let seen_by_second = second
            .edit_settings(&SettingsEdit::ChooseSpacing(Spacing::Spacious))
            .unwrap()
            .clone();
        drop((one, other));

        let reopened = open(launcher_dir.path()).settings().clone();
        assert_eq!(
            (
                (seen_by_second.theme, seen_by_second.spacing),
                (reopened.theme, reopened.spacing)
            ),
            (
                (Theme::Dark, Spacing::Spacious),
                (Theme::Dark, Spacing::Spacious)
            ),
            "{one_first}"
        );
    }
}

#[test]
fn a_layout_edit_and_a_settings_edit_from_two_stores_both_survive() {
    let launcher_dir = tempfile::tempdir().unwrap();
    let (mut one, mut other) = (open(launcher_dir.path()), open(launcher_dir.path()));

    edited(&mut one, &[create("Tidewater", FolderIcon::Camera)]);
    other
        .edit_settings(&SettingsEdit::ChooseWorkMark(WorkMark::Unmarked))
        .unwrap();
    edited(&mut one, &[Edit::Pin(profile("p2"))]);
    drop((one, other));

    let reopened = open(launcher_dir.path());
    assert_eq!(
        (
            reopened.layout().folders.len(),
            reopened.layout().pinned.clone(),
            reopened.settings().work_mark
        ),
        (1, vec![profile("p2")], WorkMark::Unmarked)
    );
}

#[test]
fn an_edit_another_store_has_made_impossible_is_refused_with_its_error_and_writes_nothing() {
    let launcher_dir = tempfile::tempdir().unwrap();
    let mut one = open(launcher_dir.path());
    edited(&mut one, &[create("Tidewater", FolderIcon::Leaf)]);
    let mut other = open(launcher_dir.path());
    edited(&mut one, &[Edit::DeleteFolder(FolderId(1))]);

    let refused = other
        .edit_layout(
            &Edit::RenameFolder {
                folder: FolderId(1),
                name: "Kiln".to_owned(),
            },
            &the_catalog(),
            &BTreeSet::new(),
        )
        .map(drop);
    drop((one, other));

    assert!(
        matches!(
            &refused,
            Err(EditError::Layout(LayoutError::NoSuchFolder {
                folder: FolderId(1)
            }))
        ),
        "{refused:?}"
    );
    assert_eq!(open(launcher_dir.path()).layout().folders, Vec::new());
}

#[test]
fn a_store_that_meets_the_stamp_of_a_newer_launcher_stops_editing_with_that_failure() {
    let launcher_dir = written_at("0.5.1");
    let mut older = open_as(launcher_dir.path(), "0.5.1");
    let mut newer = open_as(launcher_dir.path(), "0.5.3");
    edited(&mut newer, &[Edit::Pin(profile("p2"))]);

    let refused = pin(&mut older, "p1");

    assert!(
        matches!(
            &refused,
            Err(EditError::Unavailable(failure)) if matches!(
                &**failure,
                StoreError::NewerVersion { written, running, .. }
                    if written.to_string() == "0.5.3" && running.to_string() == "0.5.1"
            )
        ),
        "{refused:?}"
    );
    assert!(older.stopped());
    assert_every_edit_refused_with_the_failure(&mut older);
    drop((older, newer));
    assert_eq!(
        open_as(launcher_dir.path(), "0.5.3").layout().pinned,
        [profile("p2")]
    );
}

#[test]
fn reading_again_shows_the_layout_and_the_settings_another_store_wrote() {
    let launcher_dir = tempfile::tempdir().unwrap();
    let mut one = open(launcher_dir.path());
    let mut other = open(launcher_dir.path());
    edited(
        &mut other,
        &[
            create("Harbour", FolderIcon::Plane),
            Edit::Pin(profile("p3")),
        ],
    );
    other
        .edit_settings(&SettingsEdit::ChooseTheme(Theme::Light))
        .unwrap();

    one.read_again();

    assert_eq!(
        (
            one.layout().folders.len(),
            one.layout().pinned.clone(),
            one.settings().theme,
            one.failure().is_none()
        ),
        (1, vec![profile("p3")], Theme::Light, true)
    );
}

#[test]
fn reading_again_a_database_a_newer_launcher_stamped_stops_editing_and_keeps_what_was_read() {
    let launcher_dir = written_at("0.5.1");
    let mut older = open_as(launcher_dir.path(), "0.5.1");
    edited(
        &mut open_as(launcher_dir.path(), "0.5.4"),
        &[Edit::Pin(profile("p2"))],
    );

    older.read_again();

    assert!(
        matches!(
            older.failure().map(AsRef::as_ref),
            Some(StoreError::NewerVersion { written, .. }) if written.to_string() == "0.5.4"
        ),
        "{:?}",
        older.failure()
    );
    assert_eq!(
        (
            older.stopped(),
            older.layout().folders.len(),
            older.layout().pinned.len()
        ),
        (true, 1, 0)
    );
    assert_every_edit_refused_with_the_failure(&mut older);
}

#[test]
fn reading_again_writes_nothing() {
    let launcher_dir = tempfile::tempdir().unwrap();
    edited(
        &mut open(launcher_dir.path()),
        &[
            create("Tidewater", FolderIcon::Heart),
            Edit::Pin(profile("p1")),
        ],
    );
    let database = fs::read(database_path(launcher_dir.path())).unwrap();

    let read_again = after_a_session(&database, Store::read_again);

    assert_eq!(read_again, after_a_session(&database, |_| ()));
}

#[test]
fn a_migration_runs_on_the_file_another_store_holds_open_and_that_store_then_stops_editing() {
    let launcher_dir = written_at("0.4.2");
    let mut older = open_as(launcher_dir.path(), "0.4.2");

    let migrated = open_migrating(
        launcher_dir.path(),
        "0.5.1",
        &[Migration::new(Line::Minor(4), Line::Minor(5), darkening)],
    );
    let refused = older
        .edit_settings(&SettingsEdit::ChooseTheme(Theme::Light))
        .map(drop);

    assert_eq!(
        (migrated.failure().is_none(), migrated.settings().theme),
        (true, Theme::Dark)
    );
    assert!(
        matches!(
            &refused,
            Err(EditError::Unavailable(failure)) if matches!(&**failure, StoreError::NewerVersion { .. })
        ),
        "{refused:?}"
    );
    drop((older, migrated));
    assert_eq!(stamp_of(launcher_dir.path()), Some("0.5.1".to_owned()));
}

static DARKENED_ONCE: AtomicUsize = AtomicUsize::new(0);

fn darkening_on_the_copy_alone(transaction: &redb::WriteTransaction) -> Result<(), redb::Error> {
    if DARKENED_ONCE.fetch_add(1, Ordering::SeqCst) == 0 {
        darkening(transaction)
    } else {
        reading_folders_as_another_shape(transaction)
    }
}

#[test]
fn a_migration_that_passes_on_the_copy_and_fails_on_the_file_leaves_the_contents_as_they_were() {
    let launcher_dir = written_at("0.3.0");

    let store = open_migrating(
        launcher_dir.path(),
        "0.4.0",
        &[Migration::new(
            Line::Minor(3),
            Line::Minor(4),
            darkening_on_the_copy_alone,
        )],
    );

    assert!(
        matches!(
            store.failure().map(AsRef::as_ref),
            Some(StoreError::MigrationFailed { written, running, .. })
                if written.to_string() == "0.3.0" && running.to_string() == "0.4.0"
        ),
        "{:?}",
        store.failure()
    );
    drop(store);
    let reopened = open_as(launcher_dir.path(), "0.3.0");
    assert_eq!(
        (reopened.settings().theme, reopened.layout().folders.clone()),
        (
            Theme::System,
            vec![Folder {
                id: FolderId(1),
                name: "Tidewater".to_owned(),
                icon: FolderIcon::Flask,
            }]
        )
    );
    drop(reopened);
    assert_eq!(stamp_of(launcher_dir.path()), Some("0.3.0".to_owned()));
}

static UNKNOWN_ONCE: AtomicUsize = AtomicUsize::new(0);

fn writing_an_unknown_theme_on_the_file_alone(
    transaction: &redb::WriteTransaction,
) -> Result<(), redb::Error> {
    if UNKNOWN_ONCE.fetch_add(1, Ordering::SeqCst) == 0 {
        darkening(transaction)
    } else {
        writing_a_theme_this_version_does_not_know(transaction)
    }
}

#[test]
fn a_migration_whose_result_on_the_file_this_version_cannot_read_leaves_the_contents_as_they_were()
{
    let launcher_dir = written_at("0.3.0");

    let store = open_migrating(
        launcher_dir.path(),
        "0.4.0",
        &[Migration::new(
            Line::Minor(3),
            Line::Minor(4),
            writing_an_unknown_theme_on_the_file_alone,
        )],
    );

    assert!(
        matches!(
            store.failure().map(AsRef::as_ref),
            Some(StoreError::UnknownTheme { code: 99, .. })
        ),
        "{:?}",
        store.failure()
    );
    drop(store);
    let theme = open_as(launcher_dir.path(), "0.3.0").settings().theme;
    assert_eq!(
        (theme, stamp_of(launcher_dir.path())),
        (Theme::System, Some("0.3.0".to_owned()))
    );
}

#[test]
fn two_launchers_starting_at_once_on_a_database_that_needs_a_migration_both_open_and_it_runs_once()
{
    let launcher_dir = written_at("0.4.2");
    let together = Barrier::new(2);

    let stores: Vec<Store> = thread::scope(|scope| {
        let starting: Vec<_> = (0..2)
            .map(|_| {
                scope.spawn(|| {
                    together.wait();
                    open_migrating(
                        launcher_dir.path(),
                        "0.5.0",
                        &[Migration::new(Line::Minor(4), Line::Minor(5), from_0_4)],
                    )
                })
            })
            .collect();
        starting
            .into_iter()
            .map(|started| started.join().unwrap())
            .collect()
    });

    let failures: Vec<Option<String>> = stores
        .iter()
        .map(|store| store.failure().map(ToString::to_string))
        .collect();
    drop(stores);
    assert_eq!(
        (failures, steps_ran(launcher_dir.path())),
        (vec![None, None], vec!["0.4 to 0.5".to_owned()])
    );
}

fn torn(copy: &Path) {
    let mut bytes = fs::read(copy).unwrap();
    bytes[4096..].fill(0xA5);
    fs::write(copy, bytes).unwrap();
}

fn opened_copying(
    launcher_dir: &Path,
    copying: &mut dyn FnMut(&Path, &Path) -> io::Result<u64>,
) -> Store {
    Store::open_with(
        &launcher_at(launcher_dir),
        env!("CARGO_PKG_VERSION"),
        MIGRATIONS,
        copying,
        Access::Writing,
    )
}

#[test]
fn a_copy_torn_by_another_stores_commit_is_taken_again_and_the_database_opens() {
    let launcher_dir = tempfile::tempdir().unwrap();
    edited(
        &mut open(launcher_dir.path()),
        &[create("Tidewater", FolderIcon::Leaf)],
    );
    let mut writer = open(launcher_dir.path());
    let mut taken = 0;

    let store = opened_copying(launcher_dir.path(), &mut |from: &Path, to: &Path| {
        taken += 1;
        let copied = fs::copy(from, to)?;
        if taken == 1 {
            pin(&mut writer, "p2").unwrap();
            torn(to);
        }
        Ok(copied)
    });

    assert_eq!(
        (
            store.failure().map(ToString::to_string),
            taken,
            store.layout().pinned.clone()
        ),
        (None, 2, vec![profile("p2")])
    );
}

#[test]
fn a_damaged_database_no_other_store_is_writing_is_refused_at_its_first_copy() {
    let launcher_dir = tempfile::tempdir().unwrap();
    edited(
        &mut open(launcher_dir.path()),
        &[
            create("Tidewater", FolderIcon::Leaf),
            Edit::Pin(profile("p1")),
        ],
    );
    torn(&database_path(launcher_dir.path()));
    let before = fs::read(database_path(launcher_dir.path())).unwrap();
    let mut taken = 0;

    let store = opened_copying(launcher_dir.path(), &mut |from: &Path, to: &Path| {
        taken += 1;
        fs::copy(from, to)
    });

    assert!(
        matches!(
            store.failure().map(AsRef::as_ref),
            Some(StoreError::Unreadable { .. })
        ),
        "{:?}",
        store.failure()
    );
    drop(store);
    assert_eq!(
        (
            taken,
            fs::read(database_path(launcher_dir.path())).unwrap() == before
        ),
        (1, true)
    );
}

#[test]
fn a_copy_torn_at_every_attempt_while_another_store_keeps_committing_is_refused() {
    let launcher_dir = tempfile::tempdir().unwrap();
    edited(
        &mut open(launcher_dir.path()),
        &[create("Tidewater", FolderIcon::Leaf)],
    );
    let mut writer = open(launcher_dir.path());
    let mut taken = 0;

    let store = opened_copying(launcher_dir.path(), &mut |from: &Path, to: &Path| {
        taken += 1;
        let copied = fs::copy(from, to)?;
        let edit = if taken % 2 == 1 {
            Edit::Pin(profile("p1"))
        } else {
            Edit::Unpin(profile("p1"))
        };
        writer
            .edit_layout(&edit, &the_catalog(), &BTreeSet::new())
            .unwrap();
        torn(to);
        Ok(copied)
    });

    assert!(
        matches!(
            store.failure().map(AsRef::as_ref),
            Some(StoreError::Unreadable { .. })
        ),
        "{:?}",
        store.failure()
    );
    assert_eq!(taken, COPY_ATTEMPTS);
}

#[test]
fn an_edit_keeps_a_pin_another_store_commits_between_its_reading_and_its_writing() {
    let launcher_dir = tempfile::tempdir().unwrap();
    let mut one = open(launcher_dir.path());
    let mut other = open(launcher_dir.path());

    let pinned = one
        .edit_layout_with(
            &[Edit::Pin(profile("p1"))],
            &the_catalog(),
            &BTreeSet::new(),
            &mut || {
                pin(&mut other, "p3").unwrap();
            },
        )
        .unwrap()
        .pinned
        .clone();
    drop((one, other));

    assert_eq!(
        (pinned, open(launcher_dir.path()).layout().pinned.clone()),
        (
            vec![profile("p3"), profile("p1")],
            vec![profile("p3"), profile("p1")]
        )
    );
}

#[test]
fn a_settings_edit_keeps_a_setting_another_store_commits_between_its_reading_and_its_writing() {
    let launcher_dir = tempfile::tempdir().unwrap();
    let mut one = open(launcher_dir.path());
    let mut other = open(launcher_dir.path());

    one.edit_settings_with(
        &[SettingsEdit::ChooseSpacing(Spacing::Spacious)],
        &mut || {
            other
                .edit_settings(&SettingsEdit::ChooseTheme(Theme::Dark))
                .unwrap();
        },
    )
    .unwrap();
    drop((one, other));

    let reopened = open(launcher_dir.path()).settings().clone();
    assert_eq!(
        (reopened.theme, reopened.spacing),
        (Theme::Dark, Spacing::Spacious)
    );
}

#[test]
fn an_edit_another_store_makes_impossible_between_its_reading_and_its_writing_is_refused() {
    let launcher_dir = tempfile::tempdir().unwrap();
    let mut one = open(launcher_dir.path());
    edited(&mut one, &[create("Tidewater", FolderIcon::Leaf)]);
    let mut other = open(launcher_dir.path());

    let refused = one
        .edit_layout_with(
            &[Edit::RenameFolder {
                folder: FolderId(1),
                name: "Kiln".to_owned(),
            }],
            &the_catalog(),
            &BTreeSet::new(),
            &mut || {
                edited(&mut other, &[Edit::DeleteFolder(FolderId(1))]);
            },
        )
        .map(drop);
    drop(one);

    assert!(
        matches!(
            &refused,
            Err(EditError::Layout(LayoutError::NoSuchFolder {
                folder: FolderId(1)
            }))
        ),
        "{refused:?}"
    );
    assert_eq!(open(launcher_dir.path()).layout().folders, Vec::new());
}

#[test]
fn an_edit_keeps_a_key_another_store_wrote_for_a_profile_outside_its_catalog_and_reports_it() {
    let launcher_dir = tempfile::tempdir().unwrap();
    let mut one = open(launcher_dir.path());
    let mut other = open(launcher_dir.path());
    other
        .edit_layout(
            &Edit::Pin(profile("p9")),
            &catalog(&["p9"]),
            &BTreeSet::new(),
        )
        .unwrap();

    one.edit_layout(
        &create("Kiln", FolderIcon::Folder),
        &the_catalog(),
        &read_whole(&[QUILLMERE]),
    )
    .unwrap();
    let unseen = one.take_unseen();
    drop((one, other));

    assert_eq!(
        (unseen, open(launcher_dir.path()).layout().pinned.clone()),
        (catalog(&["p9"]), vec![profile("p9")])
    );
}

#[test]
fn an_edit_drops_a_key_it_had_already_read_when_its_folder_is_read_whole_without_the_profile() {
    let launcher_dir = tempfile::tempdir().unwrap();
    open(launcher_dir.path())
        .edit_layout(
            &Edit::Pin(profile("p9")),
            &catalog(&["p9"]),
            &BTreeSet::new(),
        )
        .unwrap();
    let mut store = open(launcher_dir.path());

    store
        .edit_layout(
            &create("Kiln", FolderIcon::Folder),
            &the_catalog(),
            &read_whole(&[QUILLMERE]),
        )
        .unwrap();
    drop(store);

    assert_eq!(open(launcher_dir.path()).layout().pinned, Vec::new());
}

#[test]
fn reading_again_reports_once_the_profiles_another_store_wrote_keys_for() {
    let launcher_dir = tempfile::tempdir().unwrap();
    let mut one = open(launcher_dir.path());
    pin(&mut one, "p1").unwrap();
    open(launcher_dir.path())
        .edit_layout(
            &Edit::Pin(profile("p9")),
            &catalog(&["p9"]),
            &BTreeSet::new(),
        )
        .unwrap();

    one.read_again();
    let first = one.take_unseen();
    one.read_again();

    assert_eq!(
        (first, one.take_unseen()),
        (catalog(&["p9"]), BTreeSet::new())
    );
}

#[test]
fn edits_given_together_are_kept_together_after_a_reopen() {
    let launcher_dir = tempfile::tempdir().unwrap();
    let mut store = open(launcher_dir.path());

    store
        .edit_layout_all(
            &[
                create("Tidewater", FolderIcon::Leaf),
                Edit::Pin(profile("p2")),
                Edit::File {
                    profile: profile("p2"),
                    folder: FolderId(1),
                },
            ],
            &the_catalog(),
            &BTreeSet::new(),
        )
        .unwrap();
    drop(store);

    let reopened = open(launcher_dir.path()).layout().clone();
    assert_eq!(
        (reopened.folders, reopened.pinned, reopened.filed),
        (
            vec![Folder {
                id: FolderId(1),
                name: "Tidewater".to_owned(),
                icon: FolderIcon::Leaf,
            }],
            vec![profile("p2")],
            BTreeMap::from([(profile("p2"), FolderId(1))]),
        )
    );
}

#[test]
fn edits_given_together_change_nothing_when_one_of_them_is_refused() {
    let launcher_dir = tempfile::tempdir().unwrap();
    let mut store = open(launcher_dir.path());

    let refused = store
        .edit_layout_all(
            &[
                Edit::Pin(profile("p2")),
                Edit::File {
                    profile: profile("p2"),
                    folder: FolderId(4),
                },
            ],
            &the_catalog(),
            &BTreeSet::new(),
        )
        .map(drop);
    let held = store.layout().clone();
    drop(store);

    assert!(
        matches!(
            refused,
            Err(EditError::Layout(LayoutError::NoSuchFolder {
                folder: FolderId(4)
            }))
        ),
        "{refused:?}"
    );
    assert_eq!(
        (held, open(launcher_dir.path()).layout().clone()),
        (Layout::default(), Layout::default())
    );
}

#[test]
fn settings_given_together_change_nothing_when_one_of_them_is_refused() {
    let launcher_dir = tempfile::tempdir().unwrap();
    let mut store = open(launcher_dir.path());

    let refused = store
        .edit_settings_all(&[
            SettingsEdit::ChooseTheme(Theme::Dark),
            SettingsEdit::SetBrowserIcon {
                browser: BrowserId(6),
                icon: None,
            },
        ])
        .map(drop);
    drop(store);

    assert!(
        matches!(
            refused,
            Err(EditError::Settings(SettingsError::NoSuchBrowser {
                browser: BrowserId(6)
            }))
        ),
        "{refused:?}"
    );
    assert_eq!(open(launcher_dir.path()).settings().theme, Theme::System);
}

#[test]
fn settings_given_together_are_kept_together_after_a_reopen() {
    let launcher_dir = tempfile::tempdir().unwrap();
    let mut store = open(launcher_dir.path());

    store
        .edit_settings_all(&[
            SettingsEdit::ChooseTheme(Theme::Dark),
            SettingsEdit::ChooseSpacing(Spacing::Spacious),
            SettingsEdit::ChooseWorkMark(WorkMark::Badge),
        ])
        .unwrap();
    drop(store);

    let reopened = open(launcher_dir.path()).settings().clone();
    assert_eq!(
        (reopened.theme, reopened.spacing, reopened.work_mark),
        (Theme::Dark, Spacing::Spacious, WorkMark::Badge)
    );
}

fn open_reading_as(launcher_dir: &Path, running: &str) -> Store {
    Store::open_with(
        &launcher_at(launcher_dir),
        running,
        MIGRATIONS,
        &mut |from, to| fs::copy(from, to),
        Access::Reading,
    )
}

fn file_as_it_stands(launcher_dir: &Path) -> (Vec<u8>, SystemTime) {
    let path = database_path(launcher_dir);
    (
        fs::read(&path).unwrap(),
        fs::metadata(&path).unwrap().modified().unwrap(),
    )
}

#[test]
fn a_store_opened_for_reading_leaves_the_file_as_it_was_from_its_open_to_its_close() {
    let launcher_dir = tempfile::tempdir().unwrap();
    edited(&mut open(launcher_dir.path()), &[Edit::Pin(profile("p2"))]);
    let before = file_as_it_stands(launcher_dir.path());

    let store = Store::open_reading(&launcher_at(launcher_dir.path()));
    let pinned = store.layout().pinned.clone();
    drop(store);

    assert_eq!(pinned, [profile("p2")]);
    assert!(
        file_as_it_stands(launcher_dir.path()) == before,
        "the database file changed"
    );
}

#[test]
fn a_store_opened_for_reading_beside_a_store_that_writes_leaves_the_file_as_it_was() {
    let launcher_dir = tempfile::tempdir().unwrap();
    let mut writer = open(launcher_dir.path());
    edited(&mut writer, &[Edit::Pin(profile("p2"))]);
    let before = file_as_it_stands(launcher_dir.path());

    let store = Store::open_reading(&launcher_at(launcher_dir.path()));
    let pinned = store.layout().pinned.clone();
    drop(store);

    assert_eq!(pinned, [profile("p2")]);
    assert!(
        file_as_it_stands(launcher_dir.path()) == before,
        "the database file changed"
    );
    drop(writer);
}

#[test]
fn a_store_opened_for_reading_follows_what_a_store_that_writes_commits() {
    let launcher_dir = tempfile::tempdir().unwrap();
    let mut writer = open(launcher_dir.path());
    edited(&mut writer, &[Edit::Pin(profile("p2"))]);
    let mut store = Store::open_reading(&launcher_at(launcher_dir.path()));

    edited(&mut writer, &[Edit::Pin(profile("p3"))]);
    store.read_again();

    assert_eq!(store.layout().pinned, [profile("p2"), profile("p3")]);
}

#[test]
fn an_edit_through_a_store_opened_for_reading_is_written() {
    let launcher_dir = tempfile::tempdir().unwrap();
    edited(&mut open(launcher_dir.path()), &[Edit::Pin(profile("p2"))]);
    let mut store = Store::open_reading(&launcher_at(launcher_dir.path()));

    edited(&mut store, &[Edit::Pin(profile("p3"))]);
    drop(store);

    assert_eq!(
        open(launcher_dir.path()).layout().pinned,
        [profile("p2"), profile("p3")]
    );
}

#[test]
fn a_database_left_unclean_opened_for_reading_opens_with_its_layout() {
    let launcher_dir = tempfile::tempdir().unwrap();
    let layout = edited(&mut open(launcher_dir.path()), &[Edit::Pin(profile("p2"))]);
    left_unclean(launcher_dir.path());

    let store = Store::open_reading(&launcher_at(launcher_dir.path()));

    assert!(store.failure().is_none(), "{:?}", store.failure());
    assert_eq!(store.layout(), &layout);
}

#[test]
fn a_database_a_newer_launcher_wrote_opened_for_reading_is_refused_and_left_as_it_was() {
    let launcher_dir = written_at("0.9.0");

    let failure = refusal_leaving_the_file_as_it_was(launcher_dir.path(), |launcher_dir| {
        open_reading_as(launcher_dir, "0.5.1")
    });

    assert!(
        matches!(&*failure, StoreError::NewerVersion { .. }),
        "{failure:?}"
    );
}
