# Store

The launcher's one database: what it holds, how it is opened without ever being written over, how a version 1 file is migrated, the failure it keeps, its tables, the layout and the settings with their edits, the record of use and of sites, and reconciling. Paths are relative to the repository root.
Where the launcher's folder is lies in [browsers.md](browsers.md), the other file in that folder in [instance.md](instance.md), how edits and launches reach the store in [session.md](session.md), what a link's host is in [launch.md](launch.md); see also [AGENTS.md](../AGENTS.md).

## Code map

| Concern            | Where                                                                                                                                                                                                 |
| ------------------ | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Opening and saving | `crates/core/src/store.rs` → `Store`, `StoreError`, `EditError`, `open_database`, `check`, `upgrade`, `uncopyable`, `load`, `change_layout`, `save`, `SCHEMA_VERSION`, `DATABASE_FILE`                |
| Version 1          | `crates/core/src/store/version_one.rs` → `VERSION`, `FOLDERS`, `ORDER`, `migrate`                                                                                                                     |
| Layout tables      | `crates/core/src/store/layout_tables.rs` → `FOLDERS`, `FILED`, `PINNED`, `USES`, `RULES`, `LAST_OPENED`, `encode`, `write_folders`, `key`                                                             |
| Settings tables    | `crates/core/src/store/settings_tables.rs` → `THEME`, `CLOSE_AFTER_LAUNCH`, `WINDOW`, `ADDED`, `encode`                                                                                               |
| Layout             | `crates/core/src/layout/model.rs` → `Layout`, `Folder`, `FolderId`, `Use`, `Site`, `HOSTS_REMEMBERED`; `crates/core/src/layout/edit.rs` → `Edit`, `DeletedFolder`, `LayoutError`, `apply`, `deleting` |
| Folder icons       | `crates/core/src/layout/folder_icon.rs` → `FolderIcon`                                                                                                                                                |
| Reconcile          | `crates/core/src/layout/reconcile.rs` → `reconcile`                                                                                                                                                   |
| Settings           | `crates/core/src/settings/model.rs` → `Settings`, `Theme`, `Geometry`, `Size`, `AddedBrowser`; `crates/core/src/settings/edit.rs` → `SettingsEdit`, `SettingsError`                                   |
| Tests              | `crates/core/src/store/tests.rs`, `crates/core/src/layout/tests.rs`, `crates/core/src/settings/tests.rs`                                                                                              |

## Rules

- **Everything the launcher keeps of its own is in one `redb` database, `launcher.redb`, in the launcher's folder**: the folders and their icons, filings, pins, each profile's use, the site rules, the profile last used for each site, the theme, closing after a start, the window's geometry and the browsers added by hand.
  - No TOML or JSON file holds launcher state, and no configuration file is read; the only other file kept in that folder is the single-instance claim ([instance.md](instance.md)).
- **The real file is opened only after a copy of it is accepted**, which is how a database that fails to open stays untouched ([AGENTS.md](../AGENTS.md) invariants). Opening a `redb` file writes to it and can panic on damaged pages, so `open_database` checks a copy first:
  - the file is copied into a scratch folder named `.checking…` inside the launcher's own private folder ([instance.md](instance.md)), never the system's temporary folder, so the copy is as private as the file and lives only while the database is opened;
  - the copy is opened with redb's integrity check, migrated when it is version 1 and read whole (`check`), and the real file is opened only once its schema and contents are accepted;
  - a database left unclean by a crash is repaired by that real open, after it was accepted;
  - a launcher folder that cannot hold the scratch folder is its own failure (`Uncheckable`), and the scratch folder is removed whatever happens (`scratch_in`);
  - a missing file is a fresh database; a file that cannot be copied is told apart as held open by another launcher (`InUse`) or as the file system's refusal (`uncopyable`).
- **A version 1 database is migrated, never refused or recreated** (`upgrade`): the copy is migrated first, and only when that succeeds is the real file migrated, in one write transaction, so a failure drops the transaction and leaves the real file's contents as they were (`Unmigratable`).
  - Migrating rewrites the folders with the default icon, drops the stored ordering and records `SCHEMA_VERSION`; pins, filings and the other settings stay as they were, and the tables of use, rules and sites start empty.
  - **Migrating drops a stored `false` for closing after a start and keeps a stored `true`**: version 1 wrote that setting with every settings edit, the window's geometry included, so its `false` cannot be told from the old default, and the new default is meant to reach it.
  - The version 1 table definitions the migration reads live in `version_one.rs` and nowhere else.
  - A database with no schema version is one no edit ever wrote, and is read as the current schema.
- **Each way an open fails is its own case of `StoreError`**, because the person fixes each differently.
- **A value this version does not know fails the open**: a schema above `SCHEMA_VERSION`, a folder icon or theme code with no case, or a time of use this system cannot hold is refused rather than read as a default and later written over.
- **A failure is kept, and the launcher still runs**: the layout and settings read as their defaults, the window shows the failure, and every edit is refused with it (`EditError::Unavailable`).
- **An edit is one pure step that yields the new value or a refusal, then one write transaction** (`change_layout`, `save`).
  - An edit whose result equals what is kept writes nothing; a refusal or a failed write leaves the value in memory as it was.
  - A write rewrites the whole tables it owns and records the schema version; the tables are typed `redb` tables, never a serialised document.
- **A profile is kept as the text pair of its `ProfileId`** (`key`): an edit naming a profile whose folder or key is not Unicode is refused (`ProfileNotUnicode`) and never stored lossily, and so is a hand-added browser's path (`PathNotUnicode`).
  - A time of use is kept as seconds and nanoseconds since 1970; a time before 1970 is refused (`BeforeEpoch`).
- **A layout edit naming a profile is refused unless the catalog holds it** (`LayoutError::NoSuchProfile`).
  - A folder name is trimmed, must not be blank and must differ from every other folder's ignoring case; a new folder's id is one above the highest; folders keep their display order, and pins the order they were pinned in.
  - Filing into a folder needs the folder; deleting a folder unfiles its profiles.
- **A folder's icon is one of the built-in set `FolderIcon`, kept as its code**; each case states its code and its name once, and a test writes every code out so that no reorder renumbers stored data.
- **Deleting a folder gives back a `DeletedFolder`** (`deleting`, `Store::delete_folder`) that restores its name, its icon, its place in the order and its profiles still in the catalog, under the id one above the highest held, which is often its old one.
  - Restoring is an edit like any other (`Edit::RestoreFolder`); it is refused while another folder holds that name, ignoring case, whether made, renamed or restored since (`NameReturned`), and a place past the end puts the folder last.
- **A start that succeeded is recorded as one edit** (`Edit::RecordLaunch`): the profile's count of uses and the time of its last use; with a link, the profile last used for its host; with a link and "always", the rule for its host.
  - This record is the launcher's own; the last use a browser keeps for a profile is what the catalog reads ([catalog.md](catalog.md)), and the two are never mixed.
- **A site rule sends a host to one profile**: rules are listed in the order they were made, one per host, and a rule for a host that has one replaces it and goes last; setting the rule a host already has changes nothing.
- **The profile last used for a host is kept for the `HOSTS_REMEMBERED` most recently opened hosts**, most recent first; a host opened again moves first, and the least recent beyond the bound is dropped.
  - It is a record of the hosts the person opened, so it lives only in the launcher's own database and nothing else reads it.
- **Each refusal of a browser added by hand is its own case of `SettingsError`**, because the person fixes each differently; its data folder is judged by `data_dir_family` ([browsers.md](browsers.md)).
  - Its name is the program's file stem, and its id one above the highest.
- **Closing after a start is on by default**; a stored choice is kept as it was.
- **A recorded window size is positive in both directions** (`Size::new`); a non-positive one is refused, and one read back from the file is dropped.
- **Reconciling keeps every key whose data folder was not read whole in this refresh** (the invariant is in [AGENTS.md](../AGENTS.md)), and drops a filed entry whose folder is gone (`reconcile`).
  - It covers every record that names a profile: pins, filings, uses, rules and the profile last used for each host.
  - A profile list that could not be read, followed by any edit, would otherwise erase that browser's pins and folders. A key can outlive its browser in the database; the view shows only catalog profiles.
  - Reconciling runs in memory on each refresh (`Store::reconcile`), and every layout edit reconciles before it applies (`change_layout`), so the dropped keys leave the file with the next layout edit that changes the layout.

## Deliberate limits

- **No test makes a write fail**, so a failed write, or a failed migration of the real file after its copy migrated, leaving the file as it was rests on reading `save`, `upgrade` and the edit functions.
- **The `InUse` case after a failed copy happens on Windows**, where an open file cannot be copied; it is run by CI only.
