# Firefox profiles

How a Firefox-family browser's profiles are read: `profiles.ini` in the browser's folder, the profile group databases beside it, the copy every database is read from, and the order of the joined list. Paths are relative to the repository root.
Which folders are read is in [browsers.md](browsers.md), how the profiles join the catalog in [catalog.md](catalog.md); see also [AGENTS.md](../AGENTS.md).

## Code map

| Concern            | Where                                                                                                                                  |
| ------------------ | -------------------------------------------------------------------------------------------------------------------------------------- |
| Reading the folder | `crates/core/src/firefox/browser_dir.rs` → `read_browser_dir`, `read_listed_profiles`, `BrowserDirError`                               |
| `profiles.ini`     | `crates/core/src/firefox/profiles_ini.rs` → `parse_profiles_ini`, `ProfilesIniError`                                                   |
| Profile groups     | `crates/core/src/firefox/profile_groups.rs` → `read_profile_groups`, `join_row`, `ProfileGroupsError`                                  |
| Group database     | `crates/core/src/firefox/group_database.rs` → `read_group_database`, `GroupRow`, `GroupDatabaseError`                                  |
| Profile fields     | `crates/core/src/firefox/profile.rs` → `FirefoxProfile`, `FirefoxProfiles`, `ListedProfiles`, `SkippedProfile`, `relative_directory`   |
| Tests              | `crates/core/tests/firefox_profiles_ini.rs`, `crates/core/tests/firefox_browser_dir.rs`, `crates/core/tests/firefox_group_database.rs` |

## Rules

- **`profiles.ini` alone undercounts a Firefox-family browser's profiles; the reader joins it with every profile group database.**
  - A profile made in the browser's own profile manager lives in the `Profiles` table (`path`, `name`, `avatar`, theme columns) of `Profile Groups/<store id>.sqlite`.
  - Its group keeps one entry in `profiles.ini`, whose `Path` moves to whichever profile of the group was used last.
  - A `path` in the table is relative to the browser's folder unless it is absolute.
- **A group database is never opened where it lies.** It is in write-ahead-log mode, and opening it in place takes a lock and can create files beside it, which the first invariant forbids.
  - `read_group_database` copies the database and its `-wal` file into a fresh temporary folder, opens the copy read-only, and the folder is deleted once the rows are read; a missing `-wal` is no failure.
- **A group database that cannot be read costs only its own profiles.** The profiles of `profiles.ini` stay listed and the failure is kept beside them (`FirefoxProfiles::unread_groups`), so the folder does not count as read whole ([catalog.md](catalog.md)).
- **The profile's selector is its folder, absolute**, passed after `--profile` ([launch.md](launch.md)); its name never reaches the argument list.
- **`profiles.ini` is read leniently** (`parse_profiles_ini`): only a file that is not UTF-8 or has no section at all is refused, and a section without a usable `Path` is no profile.
- **A section whose `Path` is marked absolute (`IsRelative=0`) and is not absolute on the running system is skipped and kept as a `SkippedProfile`**, Firefox's own rule, so every listed profile starts with an absolute folder and the written text never reaches the argument list.
  - The catalog reports it as `CatalogError::Skipped`, so its folder does not count as read whole ([catalog.md](catalog.md)), and the window names it on a card of its own ([window.md](window.md)).
- **Each way the folder fails to read is its own case of `BrowserDirError`**, because the person fixes each differently; the folder checks are the Chromium reader's.
- **A table row that names a listed profile's folder updates that profile** (the row's name, avatar and theme colours win); any other row is a profile of its own, named by its row or by its folder (`join_row`).

## How it works

- **The joined list is the profiles of `profiles.ini` by section number, then the rows no listed profile names, database by database in the order of their file names** (`read_profile_groups`).
  - So every refresh reads the same list, and a folder listed twice keeps its first entry ([catalog.md](catalog.md)); what is shown is ordered by the view ([session.md](session.md)).
- **A `Profile Groups` folder that cannot be listed is one failure for the whole folder.**

## Deliberate limits

- **The avatar name and the theme colours are read and drawn nowhere**: a Firefox profile's tile shows its initials on the window's own fills ([window.md](window.md)).
- **A Firefox profile has no last use** ([catalog.md](catalog.md)).
