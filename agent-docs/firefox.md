# Firefox profiles

How a Firefox-family browser's profiles are read: `profiles.ini` in the browser's folder, the profile group databases beside it, the copy every database is read from, the order of the joined list, each profile's avatar and theme colours, and its signed-in account. Paths are relative to the repository root.
Which folders are read is in [browsers.md](browsers.md), how the profiles join the catalog in [catalog.md](catalog.md); see also [AGENTS.md](../AGENTS.md).

## Code map

| Concern            | Where                                                                                                                                  |
| ------------------ | -------------------------------------------------------------------------------------------------------------------------------------- |
| Reading the folder | `crates/core/src/firefox/browser_dir.rs` → `read_browser_dir`, `read_listed_profiles`, `BrowserDirError`                               |
| `profiles.ini`     | `crates/core/src/firefox/profiles_ini.rs` → `parse_profiles_ini`, `ProfilesIniError`                                                   |
| Profile groups     | `crates/core/src/firefox/profile_groups.rs` → `read_profile_groups`, `join_row`, `ProfileGroupsError`                                  |
| Group database     | `crates/core/src/firefox/group_database.rs` → `read_group_database`, `GroupRow`, `GroupDatabaseError`                                  |
| Profile fields     | `crates/core/src/firefox/profile.rs` → `FirefoxProfile`, `FirefoxProfiles`, `ListedProfiles`, `SkippedProfile`, `relative_directory`   |
| Avatar and colours | `crates/core/src/firefox/picture.rs` → `resolve_picture`, `STANDARD_AVATARS`; `crates/core/src/firefox/colour.rs` → `css_colour`       |
| Account            | `crates/core/src/firefox/account.rs` → `signed_in_address`                                                                             |
| Tests              | `crates/core/tests/firefox_profiles_ini.rs`, `crates/core/tests/firefox_browser_dir.rs`, `crates/core/tests/firefox_group_database.rs`, `crates/core/tests/firefox_picture.rs`, `crates/core/tests/firefox_colour.rs`, `crates/core/tests/firefox_account.rs` |

## Rules

- **`profiles.ini` alone undercounts a Firefox-family browser's profiles; the reader joins it with every profile group database.**
  - A profile made in the browser's own profile manager lives in the `Profiles` table (`path`, `name`, `avatar`, theme columns) of `Profile Groups/<store id>.sqlite`.
  - Its group keeps one entry in `profiles.ini`, whose `Path` moves to whichever profile of the group was used last.
  - A `path` in the table is relative to the browser's folder unless it is absolute.
- **A group database is never opened where it lies.** It is in write-ahead-log mode, and opening it in place takes a lock and can create files beside it, which the first invariant forbids.
  - `read_group_database` copies the database and its `-wal` file into a fresh folder in the system's temporary folder (`env::temp_dir`), opens the copy read-only, and the folder is deleted once the rows are read; a missing `-wal` is no failure.
  - The deletion is the folder's destructor, so a panic while the copy is read, which aborts a release program ([packaging.md](packaging.md)), leaves the copy with its profile names behind there.
- **A group database that cannot be read costs only its own profiles.** The profiles of `profiles.ini` stay listed and the failure is kept beside them (`FirefoxProfiles::unread_groups`), so the folder does not count as read whole ([catalog.md](catalog.md)).
- **The profile's selector is its folder, absolute**, passed after `--profile` ([launch.md](launch.md)); its name never reaches the argument list.
- **`profiles.ini` is read leniently** (`parse_profiles_ini`): only a file that is not UTF-8 or has no section at all is refused, and a section without a usable `Path` is no profile.
- **A section whose `Path` is marked absolute (`IsRelative=0`) and is not absolute on the running system is skipped and kept as a `SkippedProfile`**, Firefox's own rule, so every listed profile starts with an absolute folder and the written text never reaches the argument list.
  - The catalog reports it as `CatalogError::Skipped`, so its folder does not count as read whole ([catalog.md](catalog.md)), and the window names it on a card of its own ([window.md](window.md)).
- **Each way the folder fails to read is its own case of `BrowserDirError`**, because the person fixes each differently; the folder checks are the Chromium reader's.
- **A profile shows what the browser's own profile pages show for it** (`resolve_picture`), the rule of `SelectableProfile` in `browser/components/profiles`:
  - an avatar named in `STANDARD_AVATARS`, the browser's own list, is Mozilla's drawing of it (`Drawing::Firefox`), its disc in `themeBg` and its glyph in `themeFg`, as the browser sets `context-fill` and `context-stroke`;
  - any other name is a picture the browser keeps as `Profile Groups/avatars/<name>`, held to the Chromium reader's picture rules (`read_png`, [chromium.md](chromium.md)); a name that is not one plain file name is not read;
  - a name with no such picture, and a picture the launcher cannot show, refused by those rules or not decoding where it is drawn, is the initials on the theme colours, which the picture carries behind it (`Picture::File`);
  - a profile with no avatar at all, one listed only in `profiles.ini`, gives nothing.
- **A theme colour is read as CSS writes it** (`css_colour`): hexadecimal, `rgb()` and `hsl()` with their alpha forms, and the named colours, because the browser stores its default theme as `rgba()` and an installed theme's colours as its manifest writes them.
  - Either colour that does not read gives no colours, and the window fills in its own ([window.md](window.md)).
- **A signed-in profile's account is the address in its folder's `signedInUser.json`** (`signed_in_address`), counted only where the file is format `version` 1 with a non-empty `accountData.uid`, the check `FxAccountsStorage` makes.
  - Only `accountData.email` leaves the function: the document is parsed and dropped there, so the session token and every other field are never kept, logged or shown.
- **A table row that names a listed profile's folder updates that profile** (the row's name, avatar and theme colours win); any other row is a profile of its own, named by its row or by its folder (`join_row`).

## How it works

- **The joined list is the profiles of `profiles.ini` by section number, then the rows no listed profile names, database by database in the order of their file names** (`read_profile_groups`).
  - So every refresh reads the same list, and a folder listed twice keeps its first entry ([catalog.md](catalog.md)); what is shown is ordered by the view ([session.md](session.md)).
- **A `Profile Groups` folder that cannot be listed is one failure for the whole folder.**

## Deliberate limits

- **A custom picture larger than `LARGEST_SIDE` on a side, or a file larger than the read bound, shows the initials on the theme colours**: a picture Firefox crops from a large photograph can be both ([chromium.md](chromium.md)).
- **A Firefox profile has no last use** ([catalog.md](catalog.md)).
