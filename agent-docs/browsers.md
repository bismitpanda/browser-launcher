# Browsers

The built-in browser table, the two families, where each system keeps a browser's data and the launcher's own folder, the three ways a browser is found, each system's listing of the browsers it registers and their icons, the launcher leaving itself out, and browsers added by hand. Paths are relative to the repository root.
Each family's reader is in [chromium.md](chromium.md) and [firefox.md](firefox.md), how installations become catalog sources in [catalog.md](catalog.md), the launch arguments in [launch.md](launch.md), the identifiers the launcher is registered under in [packaging.md](packaging.md); see also [AGENTS.md](../AGENTS.md).

## Code map

| Concern                 | Where                                                                                                                                                                                                                                                             |
| ----------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Table entries           | `crates/core/src/table/known.rs` → `BROWSERS`, `browser_for_desktop_id`, `browser_for_bundle_id`, `browser_for_windows_executable_name`, `browser_at`                                                                                                             |
| Entry shape             | `crates/core/src/table/entry.rs` → `BrowserEntry`, `Family`, `Linux`, `Native`, `Package`, `Macos`, `Windows`, `Location`                                                                                                                                         |
| Data folders            | `crates/core/src/locate.rs` → `Directories`, `existing_dirs`, `linux_data_dirs`, `LAUNCHER_DIR`                                                                                                                                                                   |
| Bases on each system    | `crates/platform/src/linux.rs` → `LinuxDirectories`; `crates/platform/src/macos.rs` → `MacosDirectories`; `crates/platform/src/windows.rs` → `WindowsDirectories`                                                                                                 |
| Installations           | `crates/core/src/installed.rs` → `InstalledBrowsers`, `Registration`, `Match`, `Listing`, `Identifier`, `Command`, `installations`, `found`, `Found`                                                                                                                                |
| Family of a folder      | `crates/core/src/installed.rs` → `data_dir_family`, `family_of`, `DataDirError`                                                                                                                                                                                   |
| Linux listing           | `crates/platform/src/linux/browsers.rs` → `LinuxBrowsers`, `share_dirs`, `registers`; `crates/platform/src/linux/desktop_entry.rs` → `http_handler`, `exec_arguments`                                                                                             |
| macOS listing           | `crates/platform/src/macos/browsers.rs` → `MacosBrowsers`, `url_schemes`                                                                                                                                                                                          |
| Windows listing         | `crates/platform/src/windows/browsers.rs` → `WindowsBrowsers`, `start_menu_clients`, `command_program`                                                                                                                                                            |
| Each system's instances | `crates/platform/src/lib.rs` → `directories`, `installed_browsers`                                                                                                                                                                                                |
| Browser icons           | `crates/core/src/icon.rs` → `Icon`, `IconKind`, `read_image`, `read_icns`, `largest_png`; `crates/platform/src/linux/icon.rs` → `desktop_icon`; `crates/platform/src/macos/browsers.rs` → `bundle_icon`; `crates/platform/src/windows/browsers.rs` → `shell_icon` |
| Browsers added by hand  | `crates/core/src/settings/sources.rs` → `added_source`, `UnreadableBrowser`; `crates/core/src/settings/edit.rs` → `SettingsEdit::AddBrowser`, `SettingsEdit::SetBrowserIcon`, `SettingsError`                                                                    |
| Tests                   | `crates/core/tests/table.rs`, `crates/core/tests/locate.rs`, `crates/core/tests/installed.rs`, `crates/core/tests/icon.rs`, and each `platform` module's own tests                                                                                                |

## Rules

- **The table holds only facts confirmed from a source.** An identifier or folder nobody confirmed is left out, and the other two ways of finding a browser cover it; a gap is listed under Deliberate limits, never filled by a guess.
  - The Browsers table of `README.md` lists every entry of `BROWSERS` by family, so an entry added or removed changes it in the same change.
- **The table is Rust code with every system side by side** (`BrowserEntry`: `linux`, `macos`, `windows`), so no function takes an operating system; `platform` resolves each system's bases.
- **One browser has several data folders on Linux, by how it was installed, and an installation reads only its own kind's folders** (`linux_data_dirs`), because a profile is started by the program that reads its folder.
  - Firefox keeps `~/.mozilla/firefox` natively, `~/snap/firefox/common/.mozilla/firefox` as a snap and `~/.var/app/org.mozilla.firefox/.mozilla/firefox` as a Flatpak; LibreWolf keeps `~/.config/librewolf/librewolf`, and `~/.librewolf` where that older folder exists.
  - `Native` holds the native folders, executables and desktop ids; each `Package` is one Flatpak or snap, with its desktop id and its folder. Every folder an entry lists for the kind found is read when it exists.
  - A Chromium profile key is relative to the user data folder of the program started, so a Flatpak's profile started by the native program would open another profile.
  - A Chromium Flatpak's folder follows from Flatpak setting `XDG_CONFIG_HOME` to `~/.var/app/<app id>/config`; a Firefox-family Flatpak's folder is the one its Flathub manifest persists.
  - Each source keeps the kind it was found as and the folder's place in the kind's list (`Origin`, [catalog.md](catalog.md)), from which `blauncher` names the folder ([cli.md](cli.md)).
- **A base the system cannot resolve yields no path and is never guessed, and only folders that exist are returned** (`existing_dirs`).
  - A folder the launcher may not examine counts as there, so its browser is reported as one whose profiles could not be read rather than as one with no profiles; only a path that is not there, or runs through a file, is left out.
  - Linux reads `HOME`, `XDG_CONFIG_HOME` and `XDG_DATA_HOME`, and an empty or relative value counts as unset; macOS reads the home folder; Windows reads the known folders.
  - On macOS and Windows a browser has one set of data folders, whatever identifier found it.
- **An installation is its registration, not its table entry** (`installations`): a native install and a Flatpak of one browser are two installations, each with its own command, and only a repeated command is dropped.
  - A registration whose program is not an absolute path to an existing file is dropped.
  - Each system gives its registrations (`InstalledBrowsers::registrations`) and `list` is `installations` of them; the window sorts the same registrations with `found`, which leaves an unlisted one's family to its own read ([session.md](session.md)).
  - `found` keeps a table entry over an unlisted registration with the same command, wherever each comes, since an unlisted one's family is not known yet.
  - An installation keeps the name its registration gives; a table entry found on `PATH` takes the table's name.
  - A `Command` is the program plus the fixed leading arguments its registration gives: on Linux the whole `Exec` line without its field codes and Flatpak's `@@` markers, so a Flatpak starts as `flatpak run …`; macOS and Windows give none.
- **The launcher leaves itself out of its own list** by the identifier it is registered under: its desktop id on Linux, its bundle identifier on macOS, its client key on Windows (`crates/core/src/identity.rs`, [packaging.md](packaging.md)).
- **An installation carries its browser's own icon when the system has one, and a missing icon is `None`, never a failure** (`Installation::icon`).
  - An icon is image data the window draws as it is, PNG, SVG or ICO, with its kind (`Icon`, `IconKind`); how it reaches each profile is in [catalog.md](catalog.md).
  - The window decodes an ICO file through `image`'s `ico` feature, which takes the entry of most bits per pixel and then most pixels; `core` only checks the file's signature (`read_image`).
  - An icon file is only read, and a file larger than `ICON_FILE_LIMIT` is passed over (`read_image`, `read_icns`).
  - An icon name holding a path separator is never followed, on Linux and macOS alike.
  - A browser found on `PATH` has no icon; a browser added by hand has the icon file the person chose, if any.
- **Of an icon chosen for a browser added by hand only the file's path is kept**, and the file is read with each read of its folder (`added_source`): a file gone or no longer an image gives the globe again, with no failure.
  - The file is the person's own, only read, and a choice is refused unless it is an absolute path to a PNG, SVG or ICO file `read_image` accepts (`SettingsError::NotAnImage`); `core` checks only the signature, so the window decodes the file when it is chosen and refuses what does not decode with the same sentence (`images::decodes`).
- **`unsafe` stays out of the workspace, so Windows reads a program's icon through `windows-icons`**, which keeps the shell calls behind a safe function.
- **`data_dir_family` is the one rule that tells a folder's family**: a readable `Local State` with a profile list makes it Chromium, a readable `profiles.ini` makes it Firefox. Unmatched registrations and browsers added by hand both go through it.
  - Its failures are told apart (`DataDirError`), because the person fixes each differently.

## How it works

- **A browser is found three ways, and each covers what the one before misses**:
  - the table (`BROWSERS`): one entry per known browser, with its family, its data folders, executables and identifiers on each system, and its launch arguments;
  - what the system registers as a handler for `http`, matched to an entry through an identifier the entry holds (`Match::Entry`);
  - the shape of a folder named after a registration nothing matched, read through that shape's family (`Match::Unlisted`), so a derivative nobody listed is still read.
- **A browser none of the three finds is added by hand** in the settings view, as a program, a data folder and, optionally, an icon.
  - It is kept in the database ([store.md](store.md)), read through its folder's family (`added_source`) and started with that family's default arguments.
  - One whose folder lost its shape is reported, and the others are still read.
  - A data folder is added once: a folder another added browser has, or a found browser reads, is refused naming that browser (`SettingsError::DataDirTaken`, `SessionError::DataDirFound`), because both would list the same profiles; folders are compared by where they are ([catalog.md](catalog.md)).
  - Its program, data folder and icon paths fit the system's limits on a whole path and on each name in it, or the edit is refused (`SessionError::Path`, [launch.md](launch.md)); the form's fields keep no more than a path may hold ([window.md](window.md)).
- **Linux** (`LinuxBrowsers`) lists the desktop entries that handle `http` (`http_handler`), from the `applications` folder of each folder `share_dirs` names, in order.
  - The first file with a given desktop id wins, so an entry in the data home hides the system's, even a hidden one that hides the browser.
  - Each table entry that no registration matched through a native desktop id with a usable program is looked up on `PATH` by its native executables (`registers`), so a native install beside a Flatpak, or one whose desktop entry names a missing program, is still listed.
- **macOS** (`MacosBrowsers`) lists the bundles in `/Applications` and `~/Applications` that declare the `http` scheme (`url_schemes`), matched by bundle identifier, then by a table location that is the bundle's program or the bundle itself (`entry_at`).
- **Windows** (`WindowsBrowsers`) lists the `StartMenuInternet` clients of the user, then of the machine (`start_menu_clients`).
- **Each system finds the icon where its registration points**:
  - Linux (`desktop_icon`) reads the desktop entry's `Icon` key: an absolute path is that PNG or SVG file, and a name is looked up in the `hicolor` theme, then in the pixmaps folder, under each folder of `share_dirs`, the roots whose `applications` folders are listed.
  - In the theme it takes `icons/hicolor/<size>/apps/<name>.png` at the size nearest to and not below `PREFERRED_SIZE`, else the largest size below, else `icons/hicolor/scalable/apps/<name>.svg`; an earlier root wins over a later one, whatever their sizes.
  - Only when no root's theme holds the name does it take `pixmaps/<name>.png`, then `pixmaps/<name>.svg`, in the same order of roots.
  - macOS (`bundle_icon`) reads the file `CFBundleIconFile` names in `Contents/Resources`, adding `.icns` when the name lacks it, and takes its PNG entry with the most pixels (`largest_png`).
  - Windows (`shell_icon`) asks the shell for the program's extra-large icon, 256 px, and encodes its pixels as PNG (`Icon::from_rgba`).
- **A registration nothing matched is read from the folder named after it, where one has a family's shape**:
  - Linux tries `$XDG_CONFIG_HOME/<name>` and then `~/.<name>`, where `<name>` is the desktop file's name without `.desktop`;
  - macOS tries `~/Library/Application Support/<bundle name>`;
  - Windows tries `<name>\User Data` and then `<name>`, under local and then roaming application data.
- **The launcher's own folder is `browser-launcher` (`LAUNCHER_DIR`)** under `XDG_DATA_HOME`, or `~/.local/share`, on Linux; under `~/Library/Application Support` on macOS; under roaming application data on Windows. Resolving it creates nothing.

## Deliberate limits

- **Opera is in neither family.** Nothing checked confirms that its profile list is in `Local State`, and the published descriptions of its folders disagree with the `Default` and `Profile N` layout the Chromium reader expects. It joins the table only with a reader written against a real installation.
- **The table's known gaps**:
  - Floorp's Flatpak folder rests on its manifest's `--persist=.floorp` alone.
  - Chromium shares `chrome.exe` with Chrome on Windows and has no confirmed location there, so a name match takes neither and Chromium is found by its folder's shape only.
  - The Flatpak LibreWolf's `config/librewolf/librewolf` folder is absent, the Chromium snap's folder is unconfirmed, and no primary source confirms a Firefox folder under `~/.config/mozilla/firefox`.
- **A snap's wrapper found on `PATH` is listed as a native install** and reads the native folders, where they exist.
- **Linux reads neither the person's chosen icon theme nor `index.theme`, `~/.icons` or the scaled `@2` folders**: the icon wanted is the one the browser ships, which its package installs in `hicolor` or names by path, not a theme's redraw of it. An `.xpm` or `.svgz` icon is not read.
- **A macOS bundle whose icon lives only in its asset catalogue (`Assets.car`) has no icon**, nor does an `.icns` file holding only the older non-PNG entries.
- **On Windows a program with no icon of its own gets the shell's generic program icon**, because `windows-icons` cannot tell a program's own icon from the shell's stand-in; a registered browser carries its own.
- **`windows-icons` 0.4.0 holds an open soundness question**: `get_hicon_from_image_list` in `src/utils/image_utils.rs` asks `SHGetFileInfoW` for `SHGFI_SYSICONINDEX` alone, then treats the whole `SHFILEINFOW` as written, which is undefined behaviour unless the shell writes every byte. `shell_icon` reaches it.
- **macOS reads the two Applications folders, not Launch Services**, so a browser kept elsewhere is added by hand.
- **Windows takes the program from a client's command and none of its arguments.**
- **The macOS and Windows listings and icons are compiled and tested by CI only** ([toolchain.md](toolchain.md)).
