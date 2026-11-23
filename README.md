# browser-launcher

A picker for browser profiles, for Linux, macOS and Windows.

> **Status: early.** The launcher opens one window, shows in it every profile it finds as a grid of cards with the pinned ones in a band above, narrows them by a search and by a folder, orders them in the way chosen, pins and unpins a profile from its card, files it into a folder or out of one from the card's menu, makes, renames and deletes folders in a dialog, changes the settings and adds and removes a browser by hand in a settings dialog, reads the profiles again on request, and starts the browser of the card chosen in that profile, or in a private window of it from the card's menu; started with a web link, it shows that link above the grid and opens it in the profile chosen, and a link it refuses is named in one line and given to no browser; where no card is shown it says why in one sentence. Everything under "What it is built to do" is the design, and the only parts of it written are these: reading the profiles of a Chromium-family browser and choosing the picture each one shows; reading every profile of a Firefox-family browser, the ones made in its own profile manager included; the table of the browsers it knows, with where each keeps its data, how its installation is recognised and how it is started; finding, on Linux, macOS and Windows, which of those data folders exist on the machine and where the launcher keeps its own files; listing, on Linux, macOS and Windows, each installation of a web browser the system registers, with the command that starts it, matched to that table through an identifier the table holds for that system, and an installation the table does not match read through the family whose shape a folder named after it has; and the catalog, which reads every profile of every installation found from the data folders of that installation's own kind into one list, each profile with the command and the arguments that start it, and searches and sorts that list; starting the browser of a profile in that profile on Linux, macOS and Windows, in a private window of it or opening a web link, apart from the launcher and without waiting for it; and what the launcher keeps of its own: the arrangement of folders, the folder each profile is filed in, pins and the chosen ordering, and the settings `crates/core/src/settings/model.rs` holds, among them the browsers added by hand, each read through the family its data folder has. Both change one checked edit at a time and are kept in one database in the launcher's folder, checked on a copy before it is opened, so a database that cannot be opened is left as it is. A browser is matched on a system where `crates/core/src/table/known.rs` holds an identifier for it on that system, and its profiles are read where that file ties a data folder to the identifier. The catalog's search and its orderings are in `crates/core/src/catalog/search.rs` and `crates/core/src/catalog/sort.rs`. The arguments a profile is started with are put together in `crates/core/src/launch.rs` from those `crates/core/src/table/known.rs` gives each browser and `crates/core/src/table/entry.rs` gives each family, the reasons a start fails are in that first file, and the links a browser is given are those `crates/core/src/launch/link.rs` accepts. The edits and the reasons the arrangement refuses one are in `crates/core/src/layout/edit.rs`, and those of the settings in `crates/core/src/settings/edit.rs`; the reasons the database refuses one, and the reasons it cannot be opened, are in `crates/core/src/store.rs`. The session in `crates/core/src/session.rs` holds what a window shows: the profiles, the browsers found, what could not be read, the arrangement, the settings and the folder the launcher keeps its data in. It reads them again on request without writing anything, drops the folder and the pin of a profile only when its data folder was read whole and no longer holds it, and takes each change and each start through the database and the browser's program; what a window draws of the profiles, under a search and within a folder, is put together in `crates/core/src/session/view.rs`. The window is drawn in `crates/app/src`; what a card shows for a profile's picture is chosen in `crates/app/src/face.rs`, the names of the orderings in `crates/app/src/ordering.rs`, the entries of the folder row in `crates/app/src/filter_row.rs`, the entries of a card's menu in `crates/app/src/action.rs`, the profile Enter starts in `crates/app/src/grid.rs`, what the command line's link becomes, the wording of the line above the grid naming a pending link and whether the window closes after a start in `crates/app/src/link.rs`, the sentence and the action shown when no card is in `crates/app/src/empty.rs`, the wording of a refused folder change and the count a folder's delete names in `crates/app/src/folders.rs`, the wording of a refused browser added by hand in `crates/app/src/preferences.rs`, and the names of the themes in `crates/app/src/theme.rs`; the folders dialog is drawn in `crates/app/src/folders_view.rs` and the settings dialog in `crates/app/src/settings_view.rs`. The window applies the theme setting as it opens and as it is chosen, closes after a start when the setting asks it to or the start opened a link, and shows each start that failed, each change refused, each browser folder it could not read and a database it could not open as a line of text. The window opens at the size and position it was left at, on the display holding that position or else the primary one, fitted onto that display; on macOS, where a position is counted from the corner of its own display, a window left on another display than the primary may open on a different one. It records a change of size or position half a second after the last one, or as it closes, while it is neither maximised nor full screen, and reads the profiles again each time it becomes active after the first; `crates/core/src/window.rs` holds those three decisions. A second start brings the open window forward and ends before it opens the launcher's data or reads any profile, through the claim in `crates/core/src/instance.rs`: a file in the launcher's folder naming a port on this computer that the running launcher listens on and answers from until its window closes. A second start given a link hands it over the same way, and the open window holds it as the link a profile is chosen for; one given text that is no web link, or a link longer than that file sets as the longest it hands over, tells the open window so, and the window says it in a line; a link the system hands the launcher directly, as macOS does, takes that path too; a launcher that cannot make the claim opens its window and says why. The packager in `crates/packager` builds the installers from a release build: a deb, an rpm, a pacman package and an AppImage on Linux, an app bundle and a disk image on macOS, and a per-user NSIS installer on Windows. Each package registers the launcher as a web browser for `http` and `https` links under the identifiers `crates/core/src/identity.rs` holds, and the launcher leaves itself out of its own list of browsers by them on each system. The deb, the rpm and the pacman package are built and read back on Linux; the AppImage, the macOS packages, the Windows installer and the icon a Windows build embeds in the program are built by the release workflow and have not been installed on a machine.

Each browser shows its own profiles in its own picker, in a fixed order, with no search and no grouping, and no picker knows about another browser's profiles. browser-launcher reads the profiles of every browser on the machine and shows them as one grid.

A browser's files are only ever read. The arrangement lives in a file of the launcher's own.

## What it is built to do

- Find the browsers installed on the machine without being told where they are, and take any it misses as an executable and a data directory.
- Show every profile of every browser in one grid, with the name and picture the browser itself shows.
- Search by name or account, file profiles into folders, and pin the ones used most.
- Start a browser in the chosen profile, or in a private window of it.
- Act as the system's web browser: a link opened anywhere asks which profile it goes to.
- Raise the window that is already open when it is started a second time.

## Browsers

| Family   | Browsers                               |
| -------- | -------------------------------------- |
| Chromium | Chrome, Chromium, Brave, Edge, Vivaldi |
| Firefox  | Firefox, Zen, LibreWolf, Floorp        |

A derivative outside this list is read through its family when its data directory has that family's shape.

## Building and running

[rustup](https://rustup.rs) and each system's build tools are the requirements. `rust-toolchain.toml` pins the nightly the project builds on, which rustup installs on first use.

| System  | Needs                                                                                                                                                                                                                        |
| ------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Linux   | `gcc g++ clang libfontconfig-dev libwayland-dev libwebkit2gtk-4.1-dev libxkbcommon-x11-dev libx11-xcb-dev libssl-dev libzstd-dev libasound2-dev vulkan-validationlayers libvulkan1`, as Ubuntu 24.04 names them in `apt-get` |
| macOS   | macOS 15 and the Xcode command line tools                                                                                                                                                                                    |
| Windows | The Visual Studio C++ build tools with the Windows SDK, whose resource compiler embeds the icon in the program, the MSVC Rust toolchain and CMake on the `PATH`                                                              |

A window opens on Wayland without `vulkan-validationlayers`.

```bash
cargo run -p browser-launcher-app                        # run it
cargo test --workspace                                   # tests
cargo clippy --workspace --all-targets -- -D warnings    # lints
cargo fmt --all                                          # format
cargo deny check                                         # licences and advisories
```

`cargo deny` is [cargo-deny](https://github.com/EmbarkStudios/cargo-deny): `cargo install --locked cargo-deny`.

## Installing

Each release on GitHub carries the packages; `<version>` below is its number.

| System         | Package                                           | Install with                                                                  |
| -------------- | ------------------------------------------------- | ----------------------------------------------------------------------------- |
| Debian, Ubuntu | `browser-launcher_<version>_amd64.deb`            | `sudo apt install ./browser-launcher_<version>_amd64.deb`                     |
| Fedora         | `browser-launcher-<version>-1.x86_64.rpm`         | `sudo dnf install ./browser-launcher-<version>-1.x86_64.rpm`                  |
| Arch Linux     | `browser-launcher-<version>-1-x86_64.pkg.tar.zst` | `sudo pacman -U browser-launcher-<version>-1-x86_64.pkg.tar.zst`              |
| Any Linux      | `browser-launcher_<version>_x86_64.AppImage`      | `chmod +x` it and run it                                                      |
| macOS          | `browser-launcher_<version>_<processor>.dmg`      | Open it and drag Browser Launcher into Applications                           |
| Windows        | `browser-launcher_<version>_x64-setup.exe`        | Run it; it installs for the current user and asks for no administrator rights |

An AppImage is not registered with the system by running it, so it is offered as a browser only once a tool that integrates AppImages has installed its desktop entry. The macOS app carries an ad-hoc signature only, so macOS refuses it the first time it is opened; allow it with Open Anyway under Privacy & Security in System Settings. The Windows installer is not signed, and SmartScreen may ask before it runs. Uninstall on Windows from Installed apps in Settings, which also removes the launcher's registration as a browser.

## Choosing it as the default browser

Installing the launcher makes it one of the browsers the system offers; nothing sets it as the default. Choose it in the system's settings:

- **Linux**: in the desktop's settings for default applications (on GNOME, Default Apps; on KDE Plasma, Default Applications), choose Browser Launcher as the web browser, or run `xdg-settings set default-web-browser browser-launcher.desktop`.
- **macOS**: in System Settings, Desktop & Dock, choose Browser Launcher as the default web browser.
- **Windows**: in Settings, Apps, Default apps, choose Browser Launcher and set it as the default, or give it the HTTP and HTTPS links.

## Building the packages

```bash
cargo build --release -p browser-launcher-app
cargo run -p browser-launcher-packager -- --program target/release/browser-launcher \
  --target-triple x86_64-unknown-linux-gnu --root . --out dist --formats deb,rpm
```

`--formats` takes `deb`, `rpm`, `pacman` and `appimage` on Linux, `app` and `dmg` on macOS and `nsis` on Windows, and `--program` names `browser-launcher.exe` on Windows. Each format is built by its own tool, which must be on the `PATH`: `dpkg-deb`; `rpmbuild`; `makepkg` with `fakeroot` and `bsdtar`; `objdump`, which reads the glibc version the deb, the rpm and the pacman package require from the program; `ldd`, `patchelf` and the appimagetool and AppImage runtime named by `--appimagetool` and `--appimage-runtime`; `iconutil`, `codesign`, `ditto` and `hdiutil`; `makensis`. The release workflow, `.github/workflows/release.yml`, installs the Linux ones, `objdump` among them through binutils, from Ubuntu's packages and downloads NSIS and the AppImage tools at the versions it pins.

The icon's one source is `brand/logo.svg`, and `brand/icons/` holds it rendered through librsvg at each size `ICON_SIZES` in `crates/packager/src/app.rs` lists. Render them all again with:

```bash
for icon in brand/icons/*.png; do
  size=$(basename "$icon" .png)
  python3 -c 'import sys, gi; gi.require_version("GdkPixbuf", "2.0"); from gi.repository import GdkPixbuf; GdkPixbuf.Pixbuf.new_from_file_at_size(sys.argv[1], int(sys.argv[2]), int(sys.argv[2])).savev(sys.argv[3], "png", [], [])' brand/logo.svg "$size" "$icon"
done
```

The Windows icon file is put together from those images by `crates/packager/src/ico.rs`, never rendered by hand: a Windows build embeds it in the program, which shows it on the window and the taskbar, and the installer places it beside the program for the shortcut and the uninstall entry.

## Layout

| Path              | Holds                                                         |
| ----------------- | ------------------------------------------------------------- |
| `crates/core`     | Profile models, parsers, the catalog and the launcher's files |
| `crates/platform` | What Linux, macOS and Windows each do differently             |
| `crates/app`      | The window, and the `browser-launcher` binary                 |
| `crates/packager` | The installers, and the `browser-launcher-packager` binary    |

`AGENTS.md` holds the rules every change follows: the invariants, the style, testing and commits.

## License

GPL-3.0-or-later, in `LICENSE`.
