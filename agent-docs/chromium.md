# Chromium profiles

How a Chromium-family browser's profiles are read from `Local State` in its user data folder, and the picture or mark each one shows. Paths are relative to the repository root.
Which folders are read is in [browsers.md](browsers.md), how the profiles join the catalog in [catalog.md](catalog.md), how a tile draws the result in [window.md](window.md); see also [AGENTS.md](../AGENTS.md).

## Code map

| Concern            | Where                                                                                                                                |
| ------------------ | ------------------------------------------------------------------------------------------------------------------------------------ |
| Reading the folder | `crates/core/src/chromium/user_data.rs` → `read_user_data_dir`, `UserDataError`                                                      |
| Parsing            | `crates/core/src/chromium/local_state.rs` → `parse_local_state`, `LocalState`, `LocalStateError`, `read_profile`                     |
| Profile fields     | `crates/core/src/chromium/profile.rs` → `ChromiumProfile`, `PictureFields`, `ProfileKey`, `ArgbColor`                                |
| Pictures and marks | `crates/core/src/chromium/picture.rs` → `resolve_picture`, `placeholder`, `STOCK_AVATARS`, `stock_avatar_file`; `crates/core/src/picture.rs` → `Picture`, `Drawing`, `Paint`, `PictureFile`, `read_png`, `drawable`, `read_picture`, `LARGEST_SIDE` |
| Managed            | `crates/core/src/chromium/local_state.rs` → `is_managed`                                                                             |
| Folder checks      | `crates/core/src/directory.rs` → `check_directory`, `file_read_failure`, `DirectoryError`                                            |
| Tests              | `crates/core/tests/chromium_local_state.rs`, `crates/core/tests/chromium_user_data.rs`, `crates/core/tests/chromium_picture.rs`      |

## Rules

- **The profile list is `profile.info_cache` in `Local State`, one entry per profile folder.** The entry's key (`Default`, `Profile 1`) is the profile key: the selector a launch passes ([launch.md](launch.md)) and half of the profile's id in the database ([store.md](store.md)).
- **The parser is lenient per field and strict per document**, so a browser version that renames one field cannot empty the grid, while a file that holds no profile list is refused by name (`NoProfileObject`, `NoInfoCache`).
  - A missing or malformed field leaves its value empty or default: a blank name falls back to the key, text counts only when non-empty, a colour is a signed 32-bit integer or nothing.
- **Each way the folder fails to read is its own case of `UserDataError`**, because the person fixes each differently.
  - A denied read is the folder's problem when the file cannot even be examined, and the file's problem otherwise (`file_read_failure`).
- **A profile shows what the browser's own picker shows for it, each step falling through to the next when its file is missing or its header is refused** (`resolve_picture`), because the browser deletes and downloads both kinds of file on its own schedule:
  - the account picture, `<key>/<gaia_picture_file_name>`, when the profile uses it or uses the default avatar; a file name that leaves the profile's folder is refused;
  - the stock avatar its `avatar_icon` index names, from the `Avatars` folder (`STOCK_AVATARS` maps each index to its file, with the gap the browser's own list has);
  - Chrome's own placeholder (`Drawing::ChromiumPlaceholder`), the person in a circle on the profile's `default_avatar_fill_color` in its `default_avatar_stroke_color`, which `ProfileAttributesEntry::GetAvatarIconWithType` draws for a profile with no picture through `profiles::GetPlaceholderAvatarIconWithColors`.
  - A profile with either colour missing gives the placeholder with no colour (`placeholder`), and the window fills in its own ([window.md](window.md)).
- **A picture is decided from its first 24 bytes alone: it counts when they are a PNG's signature and header, square and at most `LARGEST_SIDE` pixels on a side** (`read_png`, `drawable`), so a refresh decodes no picture and a picture that would spill over its name or the grid is never drawn.
  - The catalog carries the file's path and its time of change (`PictureFile`), so a picture written again under the same name is a change a refresh reports.
  - The window reads the file and decodes it once per drawn size (`read_picture`, which checks the header again); one whose data does not decode shows the initials on the launcher's own colour ([window.md](window.md)).
- **A profile is managed by an organisation when its entry's `is_managed` is the integer 1, or, with no `is_managed` at all, when it names a non-empty `hosted_domain` other than `NO_HOSTED_DOMAIN`** (`is_managed`), the rule the browser's own picker badges a profile by.
  - `NO_HOSTED_DOMAIN` is what the browser stores for a personal account (`signin::constants::kNoHostedDomainFound`), and its `GetHostedDomain` reads it as no domain.
  - An `is_managed` of any other value, 0 included, outweighs a hosted domain. How the window marks a managed profile is the person's setting ([window.md](window.md)).

## Deliberate limits

- **Only `Local State` and the two picture files are read**; nothing else under a profile's folder is opened.
- **A stock avatar whose high-resolution file is not in `Avatars` shows Chrome's placeholder**: the browser draws a smaller copy built into itself, which the launcher does not have.
- **The document's `last_used` and each profile's `active_time` are read and drawn nowhere**; `active_time` becomes the profile's `last_used` ([catalog.md](catalog.md)).
