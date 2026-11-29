# Store

The launcher's one database: what it holds, how two programs share it, how it is opened without ever being written over, the version it is stamped with and how an older one is migrated, the failure it keeps, its tables, the layout and the settings with their edits, the record of use and of sites, and reconciling. Paths are relative to the repository root.
Where the launcher's folder is lies in [browsers.md](browsers.md), the other file in that folder in [instance.md](instance.md), how edits and launches reach the store in [session.md](session.md), what a link's host is in [launch.md](launch.md); see also [AGENTS.md](../AGENTS.md).

## Code map

| Concern            | Where                                                                                                                                                                                                                                 |
| ------------------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Opening and saving | `crates/core/src/store.rs` → `Store`, `StoreError`, `EditError`, `open_database`, `Store::open_reading`, `Access`, `Handle`, `accepted`, `read_only`, `writable`, `written_at`, `checked_copy`, `header`, `check`, `migrate`, `upgrade`, `compatible`, `uncopyable`, `open_failure`, `load`, `judged_in`, `edit_in`, `written`, `Part`, `Tables`, `change_layout`, `change_layout_where`, `Store::forget_rule`, `named_in`, `Store::read_again`, `Store::take_unseen`, `Store::stopped`, `VERSION`, `DATABASE_FILE`, `COPY_ATTEMPTS` |
| Migrations         | `crates/core/src/store/migration.rs` → `MIGRATIONS`, `Migration`, `Line`, `steps`                                                                                                                                                     |
| Layout tables      | `crates/core/src/store/layout_tables.rs` → `FOLDERS`, `FILED`, `PINNED`, `USES`, `RULES`, `LAST_OPENED`, `NAMES`, `encode`, `write_folders`, `key`                                                                                             |
| Settings tables    | `crates/core/src/store/settings_tables.rs` → `THEME`, `CLOSE_AFTER_LAUNCH`, `WINDOW`, `ADDED`, `ADDED_ICONS`, `WORK_MARK`, `SPACING`, `SORT_BY`, `encode`                                                                                        |
| Layout             | `crates/core/src/layout/model.rs` → `Layout`, `Folder`, `FolderId`, `Use`, `Site`, `LocalName`, `HOSTS_REMEMBERED`, `LONGEST_LOCAL_NAME`; `crates/core/src/layout/edit.rs` → `Edit`, `DeletedFolder`, `RemovedRule`, `DroppedName`, `Naming`, `LayoutError`, `apply`, `deleting`, `removing_rule`, `naming` |
| Folder icons       | `crates/core/src/layout/folder_icon.rs` → `FolderIcon`                                                                                                                                                                                |
| Reconcile          | `crates/core/src/layout/reconcile.rs` → `reconcile`, `without_browsers_names`; `crates/core/src/layout/moving.rs` → `Move`, `Stored`, `Count`, `Item`                                                                                                                                                       |
| Settings           | `crates/core/src/settings/model.rs` → `Settings`, `Theme`, `WorkMark`, `Spacing`, `SortBy`, `Geometry`, `Size`, `AddedBrowser`, `RemovedBrowser`; `crates/core/src/settings/edit.rs` → `SettingsEdit`, `SettingsError`, `removing`                         |
| Tests              | `crates/core/src/store/tests.rs`, `crates/core/src/layout/tests.rs`, `crates/core/src/settings/tests.rs`                                                                                                                              |

## Rules

- **Everything the launcher keeps of its own is in one `redb` database, `launcher.redb`, in the launcher's folder.**
  - The arrangement: the folders and their icons, filings, pins, each profile's use, the site rules, the profile last used for each site and the names the person gave profiles.
  - The settings: the theme, closing after a start, the mark on managed profiles, the grid's spacing, the list's order, the window's geometry and the browsers added by hand with the path of each one's icon.
  - No TOML or JSON file holds launcher state, and no configuration file is read; the only other file kept in that folder is the single-instance claim ([instance.md](instance.md)).
- **The database is shared: every open of the real file is in redb's `ConcurrencyMode::MultiWriter`**, so the window and another program have it open at once.
  - redb lets one write transaction be open at a time across every process, which is what makes an edit exact; every commit in this mode is two-phase, two flushes where the default makes one.
  - A program holding the file in another mode, such as a launcher from before the file was shared, or one speaking another generation of redb's locking protocol, makes the open fail as `InUse` (`open_failure`).
- **The real file is opened only after a copy of it is accepted**, which is how a database that fails to open stays untouched ([AGENTS.md](../AGENTS.md) invariants). Opening a `redb` file writes to it and can panic on damaged pages, so `open_database` checks a copy first:
  - the file is copied into a scratch folder named `.checking…` inside the launcher's own private folder ([instance.md](instance.md)), never the system's temporary folder, so the copy is as private as the file and lives only while the database is opened, unless a panic ends the program first (below);
  - the copy is opened with redb's integrity check, its version is judged (`upgrade`), any migration runs on it, and it is read whole (`check`); the real file is opened only once its version and contents are accepted;
  - a database left unclean by a crash is repaired by that real open, after it was accepted; a panic in a release program is such a crash, since it aborts before redb's `Database` destructor writes the clean shutdown ([packaging.md](packaging.md));
  - a launcher folder that cannot hold the scratch folder is its own failure (`Uncheckable`);
  - the scratch folder is removed by its destructor when the open returns, accepted or refused (`scratch_in`); a panic while the copy is checked, such as redb's on a damaged page, aborts a release program without it, and the folder and its copy stay, with nothing that removes them;
  - a missing file is a fresh database; a file that cannot be copied is told apart as held open by a program that does not share it (`InUse`) or as the file system's refusal (`uncopyable`).
- **A store opened for reading opens the real file read-only, so that a program which only reads leaves it byte for byte as it was, its modification time included** (`Store::open_reading`, `Access::Reading`, `read_only`).
  - A writable redb handle writes its allocator state and a shutdown header when it closes, even after reads alone; a read-only one opens the file for reading and takes only its locks, in the writer's sharing mode, so it follows the commits of a program writing beside it.
  - The checked copy still comes first; a file that needs a migration, a missing file and one a crash left unclean with no writer to repair it are opened for writing instead, as `Store::open` does.
  - The first edit opens the file for writing, after a new checked copy, and drops the read-only handle (`State::writable`, `written_at`); a failure there stops the store with its reason.
  - A start with a link opens its store this way ([instance.md](instance.md)).
- **A copy taken while another program commits is taken again, and the check itself is never relaxed** (`checked_copy`).
  - The copy is plain file reads that hold no redb lock, so a commit landing during it can leave the copy with the header of one commit and pages a later commit reused: a torn copy the integrity check refuses although the real file is sound.
  - Every commit rewrites the header, the first `HEADER_BYTES` of the file, which hold both commit slots. A copy the check refuses is taken again, after `BETWEEN_COPIES`, only when those bytes differ before and after it, at most `COPY_ATTEMPTS` times; the last refusal stands.
  - A file no program is writing keeps its header, so a damaged one is refused at its first copy. A copy the check accepts passed the full checksum walk of a commit slot, so it is a whole commit even when taken during others.
- **The database's version follows semantic versioning** (`compatible`); each write stamps it with the running launcher's version, the workspace's.
- **Every read of the database judges the stamp first** (`judged_in`): the open, each edit's transactions and each re-read.
  - A database with no stamp is one no edit ever wrote, and is read as the current layout.
- **A database the version check refuses is migrated only when it is older than the running launcher** (`upgrade`): one written by a newer launcher is refused (`NewerVersion`), and which of two versions is older is the `semver` crate's order.
  - The walk (`steps`) starts at the database's `Line`, the part of its version the caret rule holds fixed, takes the migration whose `from` is that line, moves to its `to`, and stops at the running launcher's line; a migration before the database's line never runs.
  - A missing step, migrations that lead back to a line already walked, or a database on the running launcher's own line is refused (`NoMigration`): zero steps never turn the check's refusal into an open.
- **A migration is rehearsed on the checked copy, then runs on the real file in one write transaction** (`migrate`, the same function for both).
  - Inside that transaction the stamp is read again: one another program has brought up to date meanwhile is left alone, so two launchers starting at once on an old database migrate it once.
  - The steps and the new stamp run, then the layout and the settings are read through the same transaction before it commits, so a step that fails (`MigrationFailed`) or a result this version cannot read leaves the file's contents as they were, on the copy and on the real file alike.
  - A program that already has the file open meets the new stamp at its next read and stops, as below.
- **A migration is a module under `crates/core/src/store/migration/` named for the line it starts from, such as `from_0_4`**, exporting one constant `MIGRATION` built with `Migration::new`.
  - It reads the old tables through table definitions of its own, since `layout_tables` and `settings_tables` describe the running version's tables only.
  - `MIGRATIONS` lists every such constant and is the record of them; it is empty, since no released version has broken the database.
  - A migration has no reverse: an older launcher never opens a newer database.
- **Each way an open fails is its own case of `StoreError`**, because the person fixes each differently.
- **A value this version does not know fails the open**: a stamp that is not a version, a folder icon or theme code with no case, or a time of use this system cannot hold is refused rather than read as a default and later written over.
- **A failure is kept, and the launcher still runs**: the layout and settings read as their defaults, the window shows the failure, and every edit is refused with it (`EditError::Unavailable`).
- **A program that finds, after it opened, a stamp its own start would refuse, or a value it does not know, stops editing** (`State::Stopped`, `Store::stopped`).
  - It keeps that failure, `NewerVersion` for a database a newer launcher wrote, refuses every edit with it and keeps showing what it last read; the window says so and asks the person to close and reopen the launcher ([window.md](window.md)). It does not restart itself.
- **An edit is one pure step applied to what the database holds, never to the copy in memory** (`edit_in`, `change_layout`); the copy in memory is for drawing, and is set from the edit's result.
  - The step first runs on a read transaction. A refusal or a result equal to what is held ends the edit there, and nothing is written.
  - Several edits given together are one step that applies each in order (`Store::edit_layout_all`, `Store::edit_settings_all`), so one refusal refuses them all and the rest are never written.
  - Moving a browser added by hand to another data folder is one step over the layout and the settings together (`Store::move_browser`, `Part` for both): the browser's change and what becomes of its profiles' keys ([cli.md](cli.md)) commit together or not at all.
  - A change opens a write transaction, reads and judges again, runs the step again on what it reads, writes and commits (`written`): no other program commits in between, so no edit of either is lost, and an edit another program has made impossible is refused with its own error.
  - The read transaction comes first because an aborted write transaction leaves the library's own bookkeeping committed when the file closes, so an edit that changes nothing would still change the file; a program that only reads leaves it as it was.
  - Tests reach the moment between the two transactions through `edit_layout_with` and `edit_settings_with`, which run a function there, as `Store::open_with` takes the copy.
  - A failure of the database library while editing refuses that edit (`EditError::Write`); a refusal or a failed write leaves the value in memory as it was.
  - A write rewrites the whole tables it owns and stamps the running version; the tables are typed `redb` tables, never a serialised document.
- **`Store::read_again` reads the layout and the settings again in one read transaction**, judged as above, and writes nothing.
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
- **Changing a browser added by hand keeps its id and its place** (`Settings::with_change`, `checked_change`): only the program, data folder or icon given is replaced, the name with the program, and a data folder another added browser has is refused (`DataDirTaken`).
- **Removing a browser added by hand through `Store::remove_browser` gives back a `RemovedBrowser`** (`Settings::removing`) that restores its program, data folder, icon and place (`SettingsEdit::RestoreBrowser`).
  - It keeps its id unless another browser holds it, and then takes one above the highest; it is refused while another browser has its data folder (`DataDirTaken`).
- **A start that succeeded is recorded as one edit** (`Edit::RecordLaunch`): the profile's count of uses and the time of its last use; with a link, the profile last used for its host; with a link and "always", the rule for its host.
  - This record is the launcher's own; the last use a browser keeps for a profile is what the catalog reads ([catalog.md](catalog.md)), and the two are never mixed.
  - A link opened by its site's rule writes nothing, not even the file's bookkeeping, so the record holds only what the person opened ([instance.md](instance.md)).
- **A site rule sends a host to one profile**: rules are listed in the order they were made, one per host, and a rule for a host that has one replaces it and goes last; setting the rule a host already has changes nothing.
- **A rule a link could not use is taken out of the file whenever the file holds it** (`Store::forget_rule`), even when reconciling had already dropped it in memory, which would otherwise make the edit equal to what is held and write nothing; no record of it is given back.
  - The write is the reconciled layout without the rule, as any layout edit writes (`change_layout_where`), so other keys reconciling dropped leave the file with it.
- **A profile's name of its own is the launcher's record, kept in `NAMES` in the order the names were given** (`Layout::naming`); the browser's name for the profile stays as the browser keeps it, and no browser file is touched.
  - A typed name is trimmed and holds at most `LONGEST_LOCAL_NAME` characters, counted as code points (`LocalNameTooLong`); renaming a profile that has a name keeps its place in the order.
  - A name equal to the browser's own after trimming keeps no name (`Naming::MatchesBrowser`), a blank one drops the name the profile had (`Naming::Cleared`), and the name it already has changes nothing; the comparison keeps case.
  - Dropping gives back a `DroppedName` that restores the name at its place (`Edit::RestoreName`), refused while the profile has another name of its own (`RenamedSince`) or once it left the catalog (`NoSuchProfile`).
  - `Edit::Name` carries the profile, the typed text and the browser's own name, and follows the same rule as `naming` with no record given back, for an edit made with others ([cli.md](cli.md)).
  - A database with no `NAMES` table holds no name of its own, so one written before the table existed opens as it was.
  - A name that has come to equal the browser's own for a profile shown, by the browser renaming the profile or an Undo, is dropped in memory after every refresh and layout edit (`without_browsers_names`, `Store::forget_browsers_names`) and leaves the file with the next layout edit, as reconciling does; the store keeps the profiles last shown for that.
- **The profile last used for a host is kept for the `HOSTS_REMEMBERED` most recently opened hosts**, most recent first; a host opened again moves first, and the least recent beyond the bound is dropped.
  - It is a record of the hosts the person opened, so it lives only in the launcher's own database and nothing else reads it.
- **Each refusal of a browser added by hand is its own case of `SettingsError`**, because the person fixes each differently; its data folder is judged by `data_dir_family` ([browsers.md](browsers.md)).
  - Its name is the program's file stem, and its id one above the highest; its data folder is not another added browser's (`DataDirTaken`), and its icon, when given, is an image file `read_image` accepts (`NotAnImage`), a check of its signature only.
  - The icon path is kept in its own table, `ADDED_ICONS`, keyed by the browser's id.
- **Closing after a start is on by default**; a stored choice is kept as it was.
- **The mark on profiles an organisation manages is `WorkMark::BeforeName` by default**, kept as its code in `WORK_MARK`; a code this version does not know fails the open (`UnknownWorkMark`).
- **The grid's spacing is `Spacing::Compact` by default**, kept as its code in `SPACING`; a database with no such table reads as compact, and a code this version does not know fails the open (`UnknownSpacing`).
- **The list's order is `SortBy::Name` by default**, kept as its code in `SORT_BY`; a database with no such table reads as by name, and a code this version does not know fails the open (`UnknownSortBy`).
- **A setting is added as a table of its own, read as its default when the table is missing**, so a database written before the setting existed opens unchanged and no migration or new version line is needed.
  - A launcher on the same line from before the setting opens the database too: a write rewrites only the tables it owns, and a table it does not name stays as it was.
- **A recorded window size is positive in both directions** (`Size::new`); a non-positive one is refused, and one read back from the file is dropped.
- **Reconciling keeps every key whose data folder was not read whole in this refresh** (the invariant is in [AGENTS.md](../AGENTS.md)), and drops a filed entry whose folder is gone (`reconcile`).
  - It covers every record that names a profile: pins, filings, uses, rules, the profile last used for each host and names of their own.
  - A profile list that could not be read, followed by any edit, would otherwise erase that browser's pins and folders. A key can outlive its browser in the database; the view shows only catalog profiles.
  - Reconciling runs in memory on each refresh (`Store::reconcile`), and every layout edit reconciles what the database holds before it applies (`change_layout`), so the dropped keys leave the file with the next layout edit that changes the layout.
- **A layout edit never drops a key for a profile the store has not read in the database before**: another program may have written it for a profile made after this program last read its browser, so the store's catalog cannot judge it.
  - The store keeps every profile its reads have named (`named_in`); a profile named in what an edit reads and not among them is kept whatever the catalog says, and is handed to the session once (`Store::take_unseen`), as is one a re-read finds.
  - The session then holds that profile's data folder out of the folders read whole until an answer asked after it arrives ([session.md](session.md)), so a later edit keeps the key until a fresh read of the folder shows the profile or shows it gone.

## Deliberate limits

- **No test makes a write or a commit fail**, so a failed write leaving the file as it was rests on reading `edit_in` and `migrate`.
- **A torn copy is tested through a copy function the test supplies** (`Store::open_with`); a copy torn by a commit of another process is not reproduced.
- **How Windows copies a database another program holds open is unconfirmed, and only CI runs it.**
  - redb's range locks are mandatory there, and a writer holds the header bytes exclusively while it writes them, so a copy taken then fails; the header read beside it fails too and the copy is taken again.
  - A copy that fails under the brief exclusive hold a write transaction takes when it begins, with the header unchanged, is reported as the file system's refusal (`FileSystem`).
- **An edit takes about twice as long as with one program alone**, from the two-phase commit: about 1 ms against 0.5 ms for a pin on an NVMe disk.
