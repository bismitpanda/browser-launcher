# browser-launcher

A picker for browser profiles, for Linux, macOS and Windows.

> **Status: early.** The interface is complete: it works by keyboard alone, holds its contrast in both themes and names every control for screen readers.
> What it is built to do is written. On Linux it is built and tested; the deb, the rpm, the pacman package and the AppImage are built and read back with each format's own tools, and the plain archives and the MSIX are built and checked.
> The macOS and Windows code is checked only by CI, which builds every package from stand-in programs and reads it back on its own system; CI runs on all three systems, the release workflow has not run, and no package has been installed on a machine.

Each browser shows its own profiles in its own picker, in a fixed order, with no search and no grouping, and no picker knows about another browser's profiles. browser-launcher reads the profiles of every browser on the machine and shows them as one grid.

A browser's files are only ever read. The arrangement lives in a file of the launcher's own.

## What it is built to do

- Find the browsers installed on the machine without being told where they are, and take any it misses as an executable, a data directory and, if wanted, an icon.
- Show every profile of every browser in one grid, with the name, picture, colours and account the browser itself shows.
- Search by name or account, file profiles into folders, pin the ones used most above the rest, list the rest by name or by last use, and give a profile a name of your own, which the browser never sees; undo any delete.
- Mark the profiles an organisation manages, as a badge, before the name or not at all.
- Start a browser in the chosen profile, or in a private window of it.
- Act as the system's web browser: a link opened anywhere asks which profile it goes to, or opens at once, with no window, in the profile chosen to always open its site.
- Raise the window that is already open when it is started a second time.
- Do all of this from a command line too: `blauncher`, installed beside the launcher, lists, opens and arranges profiles, folders, site rules, browsers added by hand and the settings, and an open window shows each change at once.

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
cargo run -p browser-launcher-cli -- profile list        # run the command line
cargo test --workspace                                   # tests
cargo clippy --workspace --all-targets -- -D warnings    # lints
cargo fmt --all                                          # format
cargo deny check                                         # licences and advisories
```

`cargo deny` is [cargo-deny](https://github.com/EmbarkStudios/cargo-deny): `cargo install --locked cargo-deny`.

## Installing

Each release on GitHub carries the packages; `<version>` below is its number.

| System         | Package                                                            | Install with                                                                       |
| -------------- | ------------------------------------------------------------------ | ---------------------------------------------------------------------------------- |
| Debian, Ubuntu | `browser-launcher_<version>_amd64.deb`                             | `sudo apt install ./browser-launcher_<version>_amd64.deb`                          |
| Fedora         | `browser-launcher-<version>-1.x86_64.rpm`                          | `sudo dnf install ./browser-launcher-<version>-1.x86_64.rpm`                       |
| Arch Linux     | `browser-launcher-<version>-1-x86_64.pkg.tar.zst`                  | `sudo pacman -U browser-launcher-<version>-1-x86_64.pkg.tar.zst`                   |
| Any Linux      | `browser-launcher_<version>_x86_64.AppImage`                       | `chmod +x` it and run it                                                           |
| macOS          | `browser-launcher_<version>_<processor>.dmg`                       | Open it and drag Browser Launcher into Applications                                |
| macOS          | `browser-launcher_<version>_<processor>.pkg`                       | Open it; it installs into Applications and links `blauncher` into `/usr/local/bin` |
| macOS          | `browser-launcher_<version>_<processor>.app.zip`                   | Unzip it and move Browser Launcher into Applications                               |
| Windows        | `browser-launcher_<version>_x64-setup.exe`                         | Run it; it installs for the current user and asks for no administrator rights      |
| Any            | `browser-launcher_<version>_<system>_<processor>.tar.gz` or `.zip` | Unpack the two programs anywhere; nothing is registered                            |

An AppImage is not registered with the system by running it, so it is offered as a browser only once a tool that integrates AppImages has installed its desktop entry. The macOS app carries an ad-hoc signature only, so macOS refuses it the first time it is opened; allow it with Open Anyway under Privacy & Security in System Settings. The macOS installer package is not signed either, and macOS lets it through the same way. The Windows installer is not signed, and SmartScreen may ask before it runs. Releases carry no MSIX: the packager builds one, signed only when `--sign-command` is given, and the release workflow signs nothing, so an MSIX it built would be unsigned, and Windows installs no unsigned MSIX. Uninstall on Windows from Installed apps in Settings, which also removes the launcher's registration as a browser.

## The command line

`blauncher` reads and changes the same arrangement and settings as the window, with one shape for every command: `blauncher [--json] <noun> <verb>`, the thing acted on given by position and what it gets as a flag. `blauncher --help` and `blauncher <noun> --help` list them.

```bash
blauncher profile list work                       # the profiles matching "work"
blauncher profile open chrome/Default --url https://example.org
blauncher profile edit "Client: Tessel" --pin --folder Clients
blauncher folder add --name Clients --icon briefcase
blauncher rule set github.com --profile chrome/Work
blauncher browser list
blauncher settings --set theme=dark spacing=comfortable
```

A profile is named `browser/profile`: the browser as `blauncher browser list` shows it (`chrome`, or `chrome.flatpak` when Chrome is installed more than one way, `added.1` for a browser added by hand) and the profile by its key or a name only it has, ignoring case; a name alone works when one profile on the computer has it. `--json` prints the lists and the settings as JSON. It ends with status 0 when done, 1 when it refuses, saying why, and 2 when the command line is not understood.

The deb, the rpm and the pacman package install it as `/usr/bin/blauncher`. The macOS app holds it as `Browser Launcher.app/Contents/MacOS/blauncher`, which the installer package links as `/usr/local/bin/blauncher` and the disk image and the zipped app leave to be linked by hand. The AppImage runs it when started through a link named `blauncher`: `ln -s ~/Applications/browser-launcher_<version>_x86_64.AppImage ~/.local/bin/blauncher`. The Windows installer places `blauncher.exe` beside the launcher and offers to add that folder to the current user's `PATH`. The MSIX makes `blauncher.exe` an app execution alias, run by name from any command prompt. The plain archive holds it beside the launcher.

## Choosing it as the default browser

Installing the launcher makes it one of the browsers the system offers; nothing sets it as the default. Choose it in the system's settings:

- **Linux**: in the desktop's settings for default applications (on GNOME, Default Apps; on KDE Plasma, Default Applications), choose Browser Launcher as the web browser, or run `xdg-settings set default-web-browser browser-launcher.desktop`.
- **macOS**: in System Settings, Desktop & Dock, choose Browser Launcher as the default web browser.
- **Windows**: in Settings, Apps, Default apps, choose Browser Launcher and set it as the default, or give it the HTTP and HTTPS links.

## Building the packages

```bash
cargo build --release -p browser-launcher-app -p browser-launcher-cli
cargo run -p browser-launcher-packager -- bundle --program target/release/browser-launcher \
  --cli-program target/release/blauncher \
  --target-triple x86_64-unknown-linux-gnu --root . --out dist deb --packager "Name <name@example.org>"
```

Each run builds one format: what every format takes comes after `bundle`, then the format's name and its own flags, which `bundle <format> --help` lists. The formats are `deb`, `rpm`, `pacman` and `appimage` for Linux, `dmg`, `appzip` and `pkg` for macOS, `nsis` and `msix` for Windows, and `archive` for any of the three, and `--program` and `--cli-program` name `browser-launcher.exe` and `blauncher.exe` for Windows.

- The deb, the rpm and the pacman package need who packages them, `--packager "Name <address>"`, and write the project's address, the repository unless `--url` gives another; the rpm and the pacman package take `--revision`, 1 unless given.
- `archive` holds the two programs alone: a `.tar.gz` for a Linux or macOS program, a `.zip` for a Windows one.
- The disk image, the zipped app and the installer package name the oldest macOS the app runs on, read from the program unless `--minimum-system-version` gives it; `--sign-identity` signs the app, and the disk image, with an identity from the keychain instead of the app's ad-hoc signature, and `--installer-sign-identity` signs the installer package.
- The Windows installer writes the project's address into its uninstall entry, from `--url` too, and `--sign-command` signs it and its uninstaller with a command that takes the file as `%1`.
- The MSIX needs `--publisher`, the subject of the certificate that will sign it, such as `"CN=Name, O=Company, C=US"`; `--identity-name` and `--publisher-display-name` override its package name and the publisher's shown name, and `--sign-command` signs it with a command that takes the file as `%1`.
- No signing flag has been tried with a real identity or certificate.

The packager writes the deb, the rpm, the pacman package, the archive and the MSIX itself, so they build on any system. The other formats run tools that must be on the `PATH`, and build only on their own system: `ldd`, `patchelf` and the appimagetool and AppImage runtime named by `--appimagetool` and `--runtime` on Linux; `iconutil`, `codesign`, `otool`, which reads the oldest macOS the program runs on, `hdiutil` and `pkgbuild` on macOS; `makensis` on Windows. The release workflow, `.github/workflows/release.yml`, installs `patchelf` from Ubuntu's packages and downloads NSIS and the AppImage tools at the versions `.github/actions/packaging-tools/action.yml` pins; it takes the packager from the repository variable `PACKAGER` and the MSIX's publisher from `MSIX_PUBLISHER`.

The icon's one source is `brand/logo.svg`, and `brand/icons/` holds it rendered through librsvg at each size `ICON_SIZES` in `crates/packager/src/launcher.rs` lists. Render them all again with:

```bash
for icon in brand/icons/*.png; do
  size=$(basename "$icon" .png)
  python3 -c 'import sys, gi; gi.require_version("GdkPixbuf", "2.0"); from gi.repository import GdkPixbuf; GdkPixbuf.Pixbuf.new_from_file_at_size(sys.argv[1], int(sys.argv[2]), int(sys.argv[2])).savev(sys.argv[3], "png", [], [])' brand/logo.svg "$size" "$icon"
done
```

The Windows icon file, `brand/icons/browser-launcher.ico`, is put together from those images by `scripts/make-windows-icon.sh`, never rendered by hand, so run the script again after rendering them. A Windows build embeds the file in the program, which shows it on the window and the taskbar, and the installer places it beside the program for the shortcut and the uninstall entry.

The window's font, Noto Sans, is two TrueType files in `brand/fonts/noto-sans/` that the program embeds; `scripts/fetch-fonts.sh` fetches them again, each pinned to a commit of its source and checked against its SHA-256.

The browsers' own profile drawings, Mozilla's 28 avatars and Chromium's person-in-a-circle, and Chromium's logo for the settings' samples are in `brand/avatars/` as their projects publish them, and the program embeds them; `scripts/fetch-avatars.sh` fetches them again the same way.

## Layout

| Path              | Holds                                                         |
| ----------------- | ------------------------------------------------------------- |
| `crates/core`     | Profile models, parsers, the catalog and the launcher's files |
| `crates/platform` | What Linux, macOS and Windows each do differently             |
| `crates/app`      | The window, and the `browser-launcher` binary                 |
| `crates/cli`      | The command line, and the `blauncher` binary                  |
| `crates/packager` | The installers, and the `browser-launcher-packager` binary    |

`AGENTS.md` holds the rules every change follows: the invariants, the code rules, testing and commits, with each part's detail in `agent-docs/`.

## License

GPL-3.0-or-later, in `LICENSE`.

The Noto Sans font built into the program is under the SIL Open Font License 1.1, in `brand/fonts/noto-sans/OFL.txt`.

Mozilla's avatar drawings in `brand/avatars/firefox/` are under the Mozilla Public License 2.0, in `brand/avatars/firefox/LICENSE`. Chromium's placeholder icon, `brand/avatars/chromium/account_circle.icon`, and its logo, `brand/avatars/chromium/product_logo.svg`, are under the BSD-style licence in `brand/avatars/chromium/LICENSE`.
