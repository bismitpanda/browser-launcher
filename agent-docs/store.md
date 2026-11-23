# Store

The launcher's one database: what it holds, how it is opened without ever being written over, the failure it keeps, its tables, the layout and the settings with their edits, and reconciling. Paths are relative to the repository root.
Where the launcher's folder is lies in [browsers.md](browsers.md), the other file in that folder in [instance.md](instance.md), how edits reach the store in [session.md](session.md); see also [AGENTS.md](../AGENTS.md).

## Code map

| Concern            | Where                                                                                                                                                               |
| ------------------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Opening and saving | `crates/core/src/store.rs` → `Store`, `StoreError`, `EditError`, `open_database`, `check`, `uncopyable`, `load`, `save`, `SCHEMA_VERSION`, `DATABASE_FILE`          |
| Layout tables      | `crates/core/src/store/layout_tables.rs` → `FOLDERS`, `FILED`, `PINNED`, `ORDER`, `encode`, `key`                                                                   |
| Settings tables    | `crates/core/src/store/settings_tables.rs` → `THEME`, `CLOSE_AFTER_LAUNCH`, `WINDOW`, `ADDED`, `encode`                                                             |
| Layout             | `crates/core/src/layout/model.rs` → `Layout`, `Folder`, `FolderId`; `crates/core/src/layout/edit.rs` → `Edit`, `LayoutError`, `apply`                               |
| Reconcile          | `crates/core/src/layout/reconcile.rs` → `reconcile`                                                                                                                 |
| Settings           | `crates/core/src/settings/model.rs` → `Settings`, `Theme`, `Geometry`, `Size`, `AddedBrowser`; `crates/core/src/settings/edit.rs` → `SettingsEdit`, `SettingsError` |
| Tests              | `crates/core/src/store/tests.rs`, `crates/core/src/layout/tests.rs`, `crates/core/src/settings/tests.rs`                                                            |

## Rules

- **Everything the launcher keeps of its own is in one `redb` database, `launcher.redb`, in the launcher's folder**: the folders, the folder each profile is filed in, the pins, the ordering, the theme, closing after a start, the window's geometry and the browsers added by hand.
  - No TOML or JSON file holds launcher state, and no configuration file is read; the only other file in that folder is the single-instance claim ([instance.md](instance.md)).
- **The real file is opened only after a copy of it is accepted**, which is how a database that fails to open stays untouched ([AGENTS.md](../AGENTS.md) invariants). Opening a `redb` file writes to it and can panic on damaged pages, so `open_database` checks a copy first:
  - the file is copied into a temporary folder, the copy is opened with redb's integrity check and read whole (`check`), and the real file is opened only once its schema and contents are accepted;
  - a database of this schema left unclean by a crash is repaired by that real open, after it was accepted;
  - a missing file is a fresh database; a file that cannot be copied is told apart as held open by another launcher (`InUse`) or as the file system's refusal (`uncopyable`).
- **Each way an open fails is its own case of `StoreError`**, because the person fixes each differently.
- **A value this version does not know fails the open**: a schema above `SCHEMA_VERSION`, or an ordering or theme code with no case, is refused rather than read as a default and later written over.
- **A failure is kept, and the launcher still runs**: the layout and settings read as their defaults, the window shows the failure, and every edit is refused with it (`EditError::Unavailable`).
- **An edit is one pure step that yields the new value or a refusal, then one write transaction** (`save`).
  - An edit whose result equals what is kept writes nothing; a refusal or a failed write leaves the value in memory as it was.
  - A write rewrites the whole tables it owns and records the schema version; the tables are typed `redb` tables, never a serialised document.
- **A profile is kept as the text pair of its `ProfileId`** (`key`): an edit naming a profile whose folder or key is not Unicode is refused (`ProfileNotUnicode`) and never stored lossily, and so is a hand-added browser's path (`PathNotUnicode`).
- **A layout edit naming a profile is refused unless the catalog holds it** (`LayoutError::NoSuchProfile`).
  - A folder name is trimmed, must not be blank and must differ from every other folder's ignoring case; a new folder's id is one above the highest; folders keep their display order, and pins the order they were pinned in.
  - Filing into a folder needs the folder; deleting a folder unfiles its profiles.
- **Each refusal of a browser added by hand is its own case of `SettingsError`**, because the person fixes each differently; its data folder is judged by `data_dir_family` ([browsers.md](browsers.md)).
  - Its name is the program's file stem, and its id one above the highest.
- **A recorded window size is positive in both directions** (`Size::new`); a non-positive one is refused, and one read back from the file is dropped.
- **Reconciling keeps every key whose data folder was not read whole in this refresh** (the invariant is in [AGENTS.md](../AGENTS.md)), and drops a filed entry whose folder is gone (`reconcile`).
  - A profile list that could not be read, followed by any edit, would otherwise erase that browser's pins and folders. A key can outlive its browser in the database; the view shows only catalog profiles.
  - Reconciling runs in memory on each refresh (`Store::reconcile`), and `edit_layout` reconciles before it applies an edit, so the dropped keys leave the file with the next layout edit that changes the layout.

## Deliberate limits

- **No test makes a write fail**, so a failed write leaving the value as it was rests on reading `save` and the edit functions.
- **The `InUse` case after a failed copy happens on Windows**, where an open file cannot be copied; it is run by CI only.
