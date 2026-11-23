use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::{fs, io};

use proptest::prelude::*;
use redb::{Database, ReadableDatabase, ReadableTable, TableDefinition, TableHandle};
use tempfile::TempDir;

use crate::catalog::{Order, ProfileId};
use crate::fixture::{
    KESTREL, Machine, QUILLMERE, add, any_settings_edits, catalog, launcher_at, machine, profile,
    profile_in, read_whole, record, settings_edits,
};
use crate::installed::Identifier;
use crate::layout::{Edit, Folder, FolderId, Layout, LayoutError};
use crate::locate::Directories;
use crate::settings::{
    AddedBrowser, BrowserId, Geometry, Position, Settings, SettingsEdit, SettingsError, Size, Theme,
};
use crate::store::layout_tables::ORDER;
use crate::store::settings_tables::{THEME, WINDOW};
use crate::store::{DATABASE_FILE, EditError, SCHEMA, Store, StoreError};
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

fn every_edit() -> [Edit; 8] {
    [
        Edit::Pin(profile("p1")),
        Edit::Unpin(profile("p1")),
        Edit::File {
            profile: profile("p1"),
            folder: FolderId(1),
        },
        Edit::Unfile(profile("p1")),
        Edit::CreateFolder("Tidewater".to_owned()),
        Edit::RenameFolder {
            folder: FolderId(1),
            name: "Kiln".to_owned(),
        },
        Edit::DeleteFolder(FolderId(1)),
        Edit::ChooseOrder(Order::Name),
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
    let before = fs::read(database_path(launcher_dir)).unwrap();
    let mut store = open(launcher_dir);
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

fn launcher_dir_with_order_table_of_another_shape() -> TempDir {
    let reshaped: TableDefinition<(), u64> = TableDefinition::new(ORDER.name());
    launcher_dir_with_row(reshaped, 1)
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
            Edit::CreateFolder("Tidewater".to_owned()),
            Edit::CreateFolder("Kiln".to_owned()),
            Edit::CreateFolder("Harbour".to_owned()),
            Edit::DeleteFolder(FolderId(2)),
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
            Edit::ChooseOrder(Order::Recent),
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
                },
                Folder {
                    id: FolderId(3),
                    name: "Harbour".to_owned(),
                },
            ],
            filed: BTreeMap::from([(profile("p1"), FolderId(3)), (profile("p3"), FolderId(1)),]),
            pinned: vec![profile("p3"), profile("p2")],
            order: Order::Recent,
        }
    );
}

#[test]
fn every_ordering_survives_a_reopen() {
    for order in [Order::Name, Order::Recent, Order::Browser] {
        let launcher_dir = tempfile::tempdir().unwrap();
        edited(
            &mut open(launcher_dir.path()),
            &[
                Edit::CreateFolder("Tidewater".to_owned()),
                Edit::ChooseOrder(order),
            ],
        );

        assert_eq!(open(launcher_dir.path()).layout().order, order);
    }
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
        &[Edit::Pin(profile("p2")), Edit::ChooseOrder(Order::Name)],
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
            Edit::CreateFolder("Tidewater".to_owned()),
            Edit::File {
                profile: profile("p2"),
                folder: FolderId(1),
            },
            Edit::Pin(profile("p2")),
            Edit::Pin(profile("p3")),
        ],
    );

    store
        .edit_layout(
            &Edit::ChooseOrder(Order::Name),
            &catalog(&["p3"]),
            &read_whole(&[QUILLMERE]),
        )
        .unwrap();
    drop(store);

    let reopened = open(launcher_dir.path());
    assert_eq!(
        (&reopened.layout().pinned, &reopened.layout().filed),
        (&vec![profile("p3")], &BTreeMap::new())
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
        Edit::CreateFolder("Tidewater".to_owned()),
        Edit::File {
            profile: kestrel.clone(),
            folder: FolderId(1),
        },
        Edit::Pin(kestrel.clone()),
        Edit::Pin(profile("p1")),
    ] {
        store.edit_layout(&edit, &read, &BTreeSet::new()).unwrap();
    }

    store
        .edit_layout(
            &Edit::ChooseOrder(Order::Name),
            &BTreeSet::new(),
            &read_whole(&[QUILLMERE]),
        )
        .unwrap();
    drop(store);

    let reopened = open(launcher_dir.path());
    assert_eq!(
        (&reopened.layout().pinned, &reopened.layout().filed),
        (
            &vec![kestrel.clone()],
            &BTreeMap::from([(kestrel, FolderId(1))])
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

#[test]
fn a_database_of_a_newer_schema_is_reported_refuses_every_edit_and_is_left_as_it_was() {
    let launcher_dir = launcher_dir_with_row(SCHEMA, 2);

    let failure = failure_leaving_the_file_as_it_was(launcher_dir.path());

    assert!(
        matches!(
            &*failure,
            StoreError::NewerSchema { path, version: 2 } if *path == database_path(launcher_dir.path())
        ),
        "{failure:?}"
    );
}

#[test]
fn an_unclean_database_of_a_newer_schema_is_reported_refuses_every_edit_and_is_left_as_it_was() {
    let launcher_dir = launcher_dir_with_row(SCHEMA, 2);
    left_unclean(launcher_dir.path());

    let failure = failure_leaving_the_file_as_it_was(launcher_dir.path());

    assert!(
        matches!(&*failure, StoreError::NewerSchema { version: 2, .. }),
        "{failure:?}"
    );
}

#[test]
fn a_database_of_the_current_schema_opens() {
    let launcher_dir = launcher_dir_with_row(SCHEMA, 1);

    let store = open(launcher_dir.path());

    assert!(store.failure().is_none(), "{:?}", store.failure());
}

#[test]
fn an_edit_records_the_schema_version() {
    let launcher_dir = tempfile::tempdir().unwrap();
    edited(
        &mut open(launcher_dir.path()),
        &[Edit::CreateFolder("Tidewater".to_owned())],
    );

    let database = Database::create(database_path(launcher_dir.path())).unwrap();
    let transaction = database.begin_read().unwrap();
    let version = transaction
        .open_table(SCHEMA)
        .unwrap()
        .get(())
        .unwrap()
        .map(|version| version.value());

    assert_eq!(version, Some(1));
}

#[test]
fn a_database_another_launcher_holds_open_is_reported_as_in_use() {
    let launcher_dir = tempfile::tempdir().unwrap();
    let holding = open(launcher_dir.path());

    let store = open(launcher_dir.path());

    assert!(holding.failure().is_none(), "{:?}", holding.failure());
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
            Edit::CreateFolder("Tidewater".to_owned()),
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
    let launcher_dir = launcher_dir_with_order_table_of_another_shape();

    let failure = failure_leaving_the_file_as_it_was(launcher_dir.path());

    assert!(
        matches!(&*failure, StoreError::Unreadable { .. }),
        "{failure:?}"
    );
}

#[test]
fn an_unclean_database_with_a_table_of_another_shape_is_unreadable_and_left_as_it_was() {
    let launcher_dir = launcher_dir_with_order_table_of_another_shape();
    left_unclean(launcher_dir.path());

    let failure = failure_leaving_the_file_as_it_was(launcher_dir.path());

    assert!(
        matches!(&*failure, StoreError::Unreadable { .. }),
        "{failure:?}"
    );
}

#[test]
fn an_ordering_this_version_does_not_know_is_reported_and_the_database_left_as_it_was() {
    let launcher_dir = launcher_dir_with_row(ORDER, 9);

    let failure = failure_leaving_the_file_as_it_was(launcher_dir.path());

    assert!(
        matches!(&*failure, StoreError::UnknownOrder { code: 9, .. }),
        "{failure:?}"
    );
}

#[test]
fn an_unclean_database_with_an_ordering_this_version_does_not_know_is_left_as_it_was() {
    let launcher_dir = launcher_dir_with_row(ORDER, 9);
    left_unclean(launcher_dir.path());

    let failure = failure_leaving_the_file_as_it_was(launcher_dir.path());

    assert!(
        matches!(&*failure, StoreError::UnknownOrder { code: 9, .. }),
        "{failure:?}"
    );
}

#[test]
fn a_settings_edit_returns_the_settings_it_made() {
    let launcher_dir = tempfile::tempdir().unwrap();
    let mut store = open(launcher_dir.path());

    let settings = store
        .edit_settings(&SettingsEdit::SetCloseAfterLaunch(true))
        .unwrap()
        .clone();

    assert_eq!(
        settings,
        Settings {
            close_after_launch: true,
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
            SettingsEdit::SetCloseAfterLaunch(true),
            record(-1280, 64, 1366, 742),
            add(&machine.ospreyton, &machine.kiln),
            add(&machine.heronwick, &machine.kiln),
            add(&machine.heronwick, &machine.tidewater),
            SettingsEdit::RemoveBrowser(BrowserId(2)),
        ],
    );

    let reopened = open(launcher_dir.path());

    assert_eq!(
        reopened.settings(),
        &Settings {
            theme: Theme::Dark,
            close_after_launch: true,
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
                },
                AddedBrowser {
                    id: BrowserId(3),
                    name: "heronwick".to_owned(),
                    executable: machine.root.path().join("heronwick.AppImage"),
                    data_dir: machine.root.path().join("Tidewater"),
                },
            ],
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
                SettingsEdit::SetCloseAfterLaunch(true),
                SettingsEdit::ChooseTheme(theme),
            ],
        );

        assert_eq!(open(launcher_dir.path()).settings().theme, theme);
    }
}

#[test]
fn closing_after_a_launch_turned_back_off_survives_a_reopen() {
    let launcher_dir = tempfile::tempdir().unwrap();
    with_settings(
        &mut open(launcher_dir.path()),
        &[
            SettingsEdit::SetCloseAfterLaunch(true),
            SettingsEdit::SetCloseAfterLaunch(false),
        ],
    );

    assert!(!open(launcher_dir.path()).settings().close_after_launch);
}

#[test]
fn a_settings_edit_that_changes_nothing_writes_nothing() {
    let launcher_dir = tempfile::tempdir().unwrap();
    with_settings(
        &mut open(launcher_dir.path()),
        &[
            SettingsEdit::ChooseTheme(Theme::Light),
            SettingsEdit::SetCloseAfterLaunch(true),
            record(30, 45, 1100, 700),
        ],
    );
    let database = fs::read(database_path(launcher_dir.path())).unwrap();

    let unchanged = after_a_session(&database, |store| {
        with_settings(
            store,
            &[
                SettingsEdit::ChooseTheme(Theme::Light),
                SettingsEdit::SetCloseAfterLaunch(true),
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
            Err(EditError::Settings(SettingsError::AlreadyAdded { .. }))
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
            Edit::CreateFolder("Tidewater".to_owned()),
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
            Edit::CreateFolder("Tidewater".to_owned()),
            Edit::Pin(profile("p1")),
            Edit::ChooseOrder(Order::Recent),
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
fn a_stored_window_of_no_height_reads_back_as_no_geometry() {
    let launcher_dir = launcher_dir_with_row(WINDOW, (20, 35, 960, 0));

    let store = open(launcher_dir.path());

    assert!(store.failure().is_none(), "{:?}", store.failure());
    assert_eq!(store.settings().geometry, None);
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
}
