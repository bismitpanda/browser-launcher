# Store

The launcher's one database: what it holds, how it is opened without ever being written over, the version it is stamped with and how an older one is migrated, the failure it keeps, its tables, the layout and the settings with their edits, the record of use and of sites, and reconciling. Paths are relative to the repository root.
Where the launcher's folder is lies in [browsers.md](browsers.md), the other file in that folder in [instance.md](instance.md), how edits and launches reach the store in [session.md](session.md), what a link's host is in [launch.md](launch.md); see also [AGENTS.md](../AGENTS.md).

## Code map

| Concern            | Where                                                                                                                                                                                                                                 |
| ------------------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Opening and saving | `crates/core/src/store.rs` → `Store`, `StoreError`, `EditError`, `open_database`, `check`, `upgrade`, `Upgrade`, `compatible`, `uncopyable`, `load`, `change_layout`, `name_profile`, `save`, `VERSION`, `DATABASE_FILE`                              |
| Migrations         | `crates/core/src/store/migration.rs` → `MIGRATIONS`, `Migration`, `Line`, `steps`                                                                                                                                                     |
| Layout tables      | `crates/core/src/store/layout_tables.rs` → `FOLDERS`, `FILED`, `PINNED`, `USES`, `RULES`, `LAST_OPENED`, `NAMES`, `encode`, `write_folders`, `key`                                                                                             |
| Settings tables    | `crates/core/src/store/settings_tables.rs` → `THEME`, `CLOSE_AFTER_LAUNCH`, `WINDOW`, `ADDED`, `ADDED_ICONS`, `WORK_MARK`, `SPACING`, `encode`                                                                                        |
| Layout             | `crates/core/src/layout/model.rs` → `Layout`, `Folder`, `FolderId`, `Use`, `Site`, `LocalName`, `HOSTS_REMEMBERED`, `LONGEST_LOCAL_NAME`; `crates/core/src/layout/edit.rs` → `Edit`, `DeletedFolder`, `RemovedRule`, `DroppedName`, `Naming`, `LayoutError`, `apply`, `deleting`, `removing_rule`, `naming` |
| Folder icons       | `crates/core/src/layout/folder_icon.rs` → `FolderIcon`                                                                                                                                                                                |
| Reconcile          | `crates/core/src/layout/reconcile.rs` → `reconcile`, `without_browsers_names`                                                                                                                                                         |
| Settings           | `crates/core/src/settings/model.rs` → `Settings`, `Theme`, `WorkMark`, `Geometry`, `Size`, `AddedBrowser`, `RemovedBrowser`; `crates/core/src/settings/edit.rs` → `SettingsEdit`, `SettingsError`, `removing`                         |
| Tests              | `crates/core/src/store/tests.rs`, `crates/core/src/layout/tests.rs`, `crates/core/src/settings/tests.rs`                                                                                                                              |

## Rules

- **Everything the launcher keeps of its own is in one `redb` database, `launcher.redb`, in the launcher's folder.**
  - The arrangement: the folders and their icons, filings, pins, each profile's use, the site rules, the profile last used for each site and the names the person gave profiles.
  - The settings: the theme, closing after a start, the mark on managed profiles, the window's geometry and the browsers added by hand with the path of each one's icon.
  - No TOML or JSON file holds launcher state, and no configuration file is read; the only other file kept in that folder is the single-instance claim ([instance.md](instance.md)).
- **The real file is opened only after a copy of it is accepted**, which is how a database that fails to open stays untouched ([AGENTS.md](../AGENTS.md) invariants). Opening a `redb` file writes to it and can panic on damaged pages, so `open_database` checks a copy first:
  - the file is copied into a scratch folder named `.checking…` inside the launcher's own private folder ([instance.md](instance.md)), never the system's temporary folder, so the copy is as private as the file and lives only while the database is opened;
  - the copy is opened with redb's integrity check, its version is judged once (`upgrade`), any migration runs on it, and it is read whole (`check`); the real file is opened only once its version and contents are accepted;
  - a database left unclean by a crash is repaired by that real open, after it was accepted;
  - a launcher folder that cannot hold the scratch folder is its own failure (`Uncheckable`), and the scratch folder is removed whatever happens (`scratch_in`);
  - a missing file is a fresh database; a file that cannot be copied is told apart as held open by another launcher (`InUse`) or as the file system's refusal (`uncopyable`).
- **The database's version follows semantic versioning** (`compatible`); each write stamps it with the running launcher's version, the workspace's.
  - A database with no stamp is one no edit ever wrote, and is read as the current layout.
- **A database the version check refuses is migrated only when it is older than the running launcher** (`upgrade`): one written by a newer launcher is refused (`NewerVersion`), and which of two versions is older is the `semver` crate's order.
  - The walk (`steps`) starts at the database's `Line`, the part of its version the caret rule holds fixed, takes the migration whose `from` is that line, moves to its `to`, and stops at the running launcher's line; a migration before the database's line never runs.
  - A missing step, migrations that lead back to a line already walked, or a database on the running launcher's own line is refused (`NoMigration`): zero steps never turn the check's refusal into an open.
- **A migration runs once, on the checked copy, and the migrated copy replaces the real file**: its steps and the new stamp run in one write transaction (`Upgrade::apply`), the copy is read whole and closed, then renamed over the real file, which is opened only after that.
  - The scratch folder is inside the launcher's folder, so the rename is one atomic step on one file system: a launcher stopped at any point leaves the old file or the migrated one, never part of each.
  - A step that fails (`MigrationFailed`), a result this version cannot read, or a rename that fails (`Unswappable`) leaves the real file's bytes as they were.
  - The migrated file keeps the permissions `fs::copy` carried from the real file to the copy; the copy is closed before the rename, so the open that follows finds no lock held on the file.
  - The swap relies on one launcher having the database, which the single-instance claim provides; [instance.md](instance.md) holds the two ways that can fail.
- **A migration is a module under `crates/core/src/store/migration/` named for the line it starts from, such as `from_0_4`**, exporting one constant `MIGRATION` built with `Migration::new`.
  - It reads the old tables through table definitions of its own, since `layout_tables` and `settings_tables` describe the running version's tables only.
  - `MIGRATIONS` lists every such constant and is the record of them; it is empty, since no released version has broken the database.
  - A migration has no reverse: an older launcher never opens a newer database.
- **Each way an open fails is its own case of `StoreError`**, because the person fixes each differently.
- **A value this version does not know fails the open**: a stamp that is not a version, a folder icon or theme code with no case, or a time of use this system cannot hold is refused rather than read as a default and later written over.
- **A failure is kept, and the launcher still runs**: the layout and settings read as their defaults, the window shows the failure, and every edit is refused with it (`EditError::Unavailable`).
- **An edit is one pure step that yields the new value or a refusal, then one write transaction** (`change_layout`, `save`).
  - An edit whose result equals what is kept writes nothing; a refusal or a failed write leaves the value in memory as it was.
  - A write rewrites the whole tables it owns and stamps the running version; the tables are typed `redb` tables, never a serialised document.
- **A profile is kept as the text pair of its `ProfileId`** (`key`): an edit naming a profile whose folder or key is not Unicode is refused (`ProfileNotUnicode`) and never stored lossily, and so is a hand-added browser's path (`PathNotUnicode`).
  - A time of use is kept as seconds and nanoseconds since 1970; a time before 1970 is refused (`BeforeEpoch`).
- **A layout edit naming a profile is refused unless the catalog holds it** (`LayoutError::NoSuchProfile`).
  - A folder name is trimmed, must not be blank, holds at most `LONGEST_FOLDER_NAME` characters, counted as code points (`NameTooLong`), and must differ from every other folder's ignoring case; a refusal names the folder that holds the name (`NameTaken`).
  - A new folder's id is one above the highest; folders keep their display order, and pins the order they were pinned in.
  - Filing into a folder needs the folder; deleting a folder unfiles its profiles.
- **A folder's icon is one of the built-in set `FolderIcon`, kept as its code**; each case states its code and its name once, and a test writes every code out so that no reorder renumbers stored data.
- **Deleting a folder gives back a `DeletedFolder`** (`deleting`, `Store::delete_folder`) that restores its name, its icon, its place in the order and its profiles still in the catalog, under the id one above the highest held, which is often its old one.
- **A removed item's place is the order it stood in, not an index** (`crates/core/src/order.rs` → `Order`), so two Undos taken in either order put both back where they stood.
  - Each removal record carries the order of every folder, rule or added browser the session has seen, merged from the order the session remembers before each removal (`Session::delete_folder`, `remove_rule`, `remove_browser`).
  - A restored item goes before the first item it stood before, else after the last it stood after; an item the order does not know was made since, at the end, and stays after it. Folders are known by their name ignoring case, rules by their host, added browsers by their data folder.
  - Restoring is an edit like any other (`Edit::RestoreFolder`); it is refused while another folder holds that name, ignoring case, whether made, renamed or restored since (`NameReturned`), and a place past the end puts the folder last.
- **Removing a site rule through `Store::remove_rule` gives back a `RemovedRule`** (`removing_rule`) that restores the rule for its host and profile at its place in the order (`Edit::RestoreRule`); the window offers no Undo for a rule whose profile is not in the catalog, since restoring it would write a key for a profile not in the catalog.
  - It is refused while the host has a rule again (`RuleReturned`) or when its profile left the catalog (`NoSuchProfile`), as any edit naming a profile is; removing a host without a rule is `NoSuchRule`.
- **Removing a browser added by hand through `Store::remove_browser` gives back a `RemovedBrowser`** (`Settings::removing`) that restores its program, data folder, icon and place (`SettingsEdit::RestoreBrowser`).
  - It keeps its id unless another browser holds it, and then takes one above the highest; it is refused while another browser has its data folder (`DataDirTaken`).
- **A start that succeeded is recorded as one edit** (`Edit::RecordLaunch`): the profile's count of uses and the time of its last use; with a link, the profile last used for its host; with a link and "always", the rule for its host.
  - This record is the launcher's own; the last use a browser keeps for a profile is what the catalog reads ([catalog.md](catalog.md)), and the two are never mixed.
- **A site rule sends a host to one profile**: rules are listed in the order they were made, one per host, and a rule for a host that has one replaces it and goes last; setting the rule a host already has changes nothing.
- **A profile's name of its own is the launcher's record, kept in `NAMES` in the order the names were given** (`Layout::naming`); the browser's name for the profile stays as the browser keeps it, and no browser file is touched.
  - A typed name is trimmed and holds at most `LONGEST_LOCAL_NAME` characters, counted as code points (`LocalNameTooLong`); renaming a profile that has a name keeps its place in the order.
  - A name equal to the browser's own after trimming keeps no name (`Naming::MatchesBrowser`), a blank one drops the name the profile had (`Naming::Cleared`), and the name it already has changes nothing; the comparison keeps case.
  - Dropping gives back a `DroppedName` that restores the name at its place (`Edit::RestoreName`), refused while the profile has another name of its own (`RenamedSince`) or once it left the catalog (`NoSuchProfile`).
  - A database with no `NAMES` table holds no name of its own, so one written before the table existed opens as it was.
  - A name that has come to equal the browser's own for a profile shown, by the browser renaming the profile or an Undo, is dropped in memory after every refresh and layout edit (`without_browsers_names`, `Store::forget_browsers_names`) and leaves the file with the next layout edit, as reconciling does.
- **The profile last used for a host is kept for the `HOSTS_REMEMBERED` most recently opened hosts**, most recent first; a host opened again moves first, and the least recent beyond the bound is dropped.
  - It is a record of the hosts the person opened, so it lives only in the launcher's own database and nothing else reads it.
- **Each refusal of a browser added by hand is its own case of `SettingsError`**, because the person fixes each differently; its data folder is judged by `data_dir_family` ([browsers.md](browsers.md)).
  - Its name is the program's file stem, and its id one above the highest; its data folder is not another added browser's (`DataDirTaken`), and its icon, when given, is an image file `read_image` accepts (`NotAnImage`), a check of its signature only.
  - The icon path is kept in its own table, `ADDED_ICONS`, keyed by the browser's id.
- **Closing after a start is on by default**; a stored choice is kept as it was.
- **The mark on profiles an organisation manages is `WorkMark::BeforeName` by default**, kept as its code in `WORK_MARK`; a code this version does not know fails the open (`UnknownWorkMark`).
- **The grid's spacing is `Spacing::Compact` by default**, kept as its code in `SPACING`; a database with no such table reads as compact, and a code this version does not know fails the open (`UnknownSpacing`).
- **A recorded window size is positive in both directions** (`Size::new`); a non-positive one is refused, and one read back from the file is dropped.
- **Reconciling keeps every key whose data folder was not read whole in this refresh** (the invariant is in [AGENTS.md](../AGENTS.md)), and drops a filed entry whose folder is gone (`reconcile`).
  - It covers every record that names a profile: pins, filings, uses, rules, the profile last used for each host and names of their own.
  - A profile list that could not be read, followed by any edit, would otherwise erase that browser's pins and folders. A key can outlive its browser in the database; the view shows only catalog profiles.
  - Reconciling runs in memory on each refresh (`Store::reconcile`), and every layout edit reconciles before it applies (`change_layout`), so the dropped keys leave the file with the next layout edit that changes the layout.

## Deliberate limits

- **No test makes a write or the rename of a migrated copy fail**, so a failed write or rename leaving the file as it was rests on reading `save`, the edit functions and `open_database`.
- **Whether Windows copies a database another launcher holds open is unconfirmed, and only CI runs it.**
  - The database library opens its file with the standard library's sharing and locks single bytes far past the data, so the copy may succeed there as on Linux.
  - Where the copy fails, `uncopyable` reports `InUse`; where it succeeds, the open that follows does (`open_failure`).
