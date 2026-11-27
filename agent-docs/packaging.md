# Packaging

How the installers are made from a release build, what each one installs and registers, the identifiers the systems know the launcher by, the Linux dependencies and the glibc minimum, the icons, the Windows program icon, and the release workflow. Paths are relative to the repository root.
How a person installs, chooses the launcher as the default browser and renders the icons is in `README.md`; how a link reaches the launcher once registered is in [instance.md](instance.md); the launcher leaving itself out of its browser list is in [browsers.md](browsers.md); see also [AGENTS.md](../AGENTS.md).

## Code map

| Concern           | Where                                                                                                                                                                                             |
| ----------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Command line      | `crates/packager/src/main.rs` → `Args`                                                                                                                                                            |
| Formats and plan  | `crates/packager/src/formats.rs` → `package`, `plan`, `Kind`, `Kind::format`, `Format`, `PackagerError`                                                                                           |
| Systems           | `crates/packager/src/target.rs` → `Os`, `Os::running`, `Arch`, `Target`                                                                                                                           |
| Inputs and text   | `crates/packager/src/launcher.rs` → `LauncherFiles`, `ICON_SIZES`, `WINDOWS_ICON`, `SUMMARY`, `DESCRIPTION`                                                                                       |
| Identifiers       | `crates/core/src/identity.rs` → `PRODUCT`, `PROGRAM`, `APP_ID`, `BUNDLE_ID`, `WINDOWS_CLIENT`, `WINDOWS_CLASS`                                                                                    |
| Linux tree        | `crates/packager/src/linux/layout.rs` → `stage_linux`; `crates/packager/src/linux/desktop_entry.rs` → `desktop_entry`                                                                             |
| Linux formats     | `crates/packager/src/formats/deb.rs` → `control`; `crates/packager/src/formats/rpm.rs` → `spec`; `crates/packager/src/formats/pacman.rs` → `pkgbuild`                                             |
| AppImage          | `crates/packager/src/formats/appimage.rs` → `LEFT_TO_THE_SYSTEM`, `BASE_SYSTEM`                                                                                                                   |
| Dependencies      | `crates/packager/src/linux/deps.rs` → `LIBRARIES`, `glibc_needed`, `newest_glibc`                                                                                                                 |
| macOS             | `crates/packager/src/formats/app.rs` → `bundle`; `crates/packager/src/formats/dmg.rs`; `crates/packager/src/macos/plist.rs` → `info_plist`; `crates/packager/src/macos/iconset.rs` → `ICONSET`    |
| Windows installer | `crates/packager/src/formats/nsis.rs`; `crates/packager/src/windows/defines.rs` → `defines`; `crates/packager/windows/installer.nsi` → `Browser registration`                                     |
| Windows icons     | `brand/icons/browser-launcher.ico`; `scripts/make-windows-icon.sh`; `crates/app/build.rs` → `embed`                                                                                               |
| Tool runner       | `crates/packager/src/tools.rs` → `run`, `ToolError`                                                                                                                                               |
| Icon sources      | `brand/logo.svg`, `brand/icons`                                                                                                                                                                   |
| Notices           | `crates/packager/src/launcher.rs` → `NOTICES`, `Notice`, `LauncherFiles::notices`, `licences`; `brand/fonts/noto-sans/OFL.txt`, `brand/avatars/chromium/LICENSE`, `brand/avatars/firefox/LICENSE` |
| Release           | `.github/workflows/release.yml` → `package`, `draft`; `Cargo.toml` → `[profile.release]`                                                                                                          |
| Tests             | `crates/packager/tests/packages.rs`, `crates/packager/src/windows/tests.rs`                                                                                                                       |

## Rules

- **The packager runs each format's own documented tool on a launcher already built, and never compiles it.** A tool that is not on the `PATH` fails the build by name.
  - The tools each format needs, and the command that runs the packager, are in `README.md` → `Building the packages`.
  - A format builds only on its own system (`Format::os`), and naming another fails before anything is built; the disk image holds the app bundle, so naming both builds the bundle once (`plan`).
  - Every path is made absolute first, so a relative `--program`, `--root` or `--out` works with tools that change folder.
  - The program, both licences, the logo, every icon size and the Windows icon file are checked before anything is built (`LauncherFiles::check`).
- **Each format is one file under `crates/packager/src/formats/` that exports its `FORMAT`: its `Kind`, the system it builds on and its build function.**
  - `Kind::format` maps every variant with one exhaustive `match`, so a variant with no format does not compile; there is no other list of formats.
  - `clap` reads `--formats` into `Kind`s by the names `Kind` derives, and refuses any other name by listing the valid ones.
  - What only one system needs and no single format owns lives in that system's module: `linux`, `macos` or `windows`.
- **The identifiers in `crates/core/src/identity.rs` are what an installed copy is registered under.** The desktop entry's file name, the bundle identifier, the Windows client and the Windows class each format writes come from there, and each system's list of installed browsers leaves the launcher out by the same identifier.
  - Changing one leaves every copy installed under the old one registered, and listed as a browser by a newer launcher.
- **Each package registers the launcher as a web browser for `http` and `https`; none makes it the default or claims a file type**, so the person chooses it.
  - Linux: the desktop entry (`desktop_entry`) handles both schemes with `Exec=browser-launcher %u`, sits in the web browser category, and names the app id as `StartupWMClass`.
  - macOS: `info_plist` declares the two URL schemes in `CFBundleURLTypes`, and no document type.
  - Windows: the installer writes, for the current user, a URL class whose open command passes the link quoted as one argument (`"%1"`), a `StartMenuInternet` client with its capabilities, and an entry in `RegisteredApplications`, following Firefox's own per-user registration; the uninstaller removes each.
- **A Linux package's dependencies are a fixed list, not read from the program** (`LIBRARIES`): the kit opens libraries at run time that no reading of the binary shows.
  - The list names every library the launcher links or opens, with its package in each format, established from `/proc/<pid>/maps` of a running launcher and the kit's Linux crates; a kit move that opens another library adds it there.
  - The deb and the pacman package name the packages; the rpm requires the libraries by their 64-bit sonames.
- **The glibc version each package requires is the newest the program names, read with `objdump -T` when it is packaged** (`glibc_needed`), so a package built on a newer system than the release runner requires that newer glibc.
- **Every Linux package installs the same tree** (`stage_linux`): the program in `/usr/bin`, the desktop entry, the hicolor icons at each rendered size with the scalable logo, and both licences. The AppImage's AppDir holds the same tree.
  - `crates/packager/tests/packages.rs` holds that tree once and checks the deb's, the rpm's and the pacman package's files and modes against it.
- **The rpm sets its package format to 4 (`_rpmformat`)**, with a zstd payload and no automatic requirements (`spec`), so the package is the same whichever `rpmbuild` builds it.
- **The AppImage bundles each library `ldd` finds for the program except the base system's and those left to the system with all they load** (`LEFT_TO_THE_SYSTEM`), with runpaths set by `patchelf`.
  - The libraries the program opens at run time are invisible to `ldd` and come from the system.
  - `appimagetool` runs unpacked (`APPIMAGE_EXTRACT_AND_RUN`), so building needs no FUSE.
- **The macOS bundle is signed ad hoc** (`codesign --sign -`); its icon is made by `iconutil` from the sizes `ICONSET` names, and the disk image by `ditto` and `hdiutil`, with a link to `/Applications`.
- **The Windows installer installs for the current user into `%LOCALAPPDATA%\Programs\Browser Launcher` and asks for no administrator rights.**
  - `crates/packager/src/windows/tests.rs` keeps the uninstaller's removals in step with every file and registry value the installer writes, and every name the script uses defined.
- **The icon's one source is `brand/logo.svg`, and `brand/icons` holds it rendered through librsvg at each size `ICON_SIZES` lists**, because ImageMagick draws its arc in facets; `README.md` holds the command that renders them again.
  - The Windows icon file, `brand/icons/browser-launcher.ico`, is committed, and `scripts/make-windows-icon.sh` assembles it again from those PNGs when the icon changes, each stored whole, none above 256 since an icon entry stores its side in one byte.
  - A test checks that each image in the committed file is byte for byte the PNG of its size, at the sizes the script lists, and that every iconset size is a rendered one.
- **Everything the program embeds from another project travels with its licence** (`NOTICES`): every package places each notice beside the project's `LICENSE` under a name of its own ([window.md](window.md)).
  - The notices are the font's OFL, Chromium's BSD licence for the icon of its placeholder avatar and its logo, and the MPL 2.0 text for Mozilla's avatar drawings, whose files carry its header.
  - They go in the Linux licence folder, the app bundle's `Resources` and the Windows install folder, whose uninstaller removes each; the rpm's `License` and the pacman package's `license` name each licence beside the project's (`licences`).
- **`app` names an operating system in two places, both for the Windows program, and nowhere else.**
  - `crates/app/build.rs` embeds the committed icon file in a Windows program, which shows it on the window and the taskbar, and does nothing for another target; the installer places the same file beside the program for the shortcut and the uninstall entry.
  - The build script writes a resource script naming the committed file into `OUT_DIR`, and `embed-resource` compiles it with the Windows SDK's resource compiler.
  - The `windows_subsystem` attribute on `crates/app/src/main.rs` makes the release program a GUI program that opens no console; a debug build keeps its console for its output.
- **Release builds are stripped and use thin LTO** (`[profile.release]`).
- **The packaging tools are pinned in `.github/workflows/release.yml`.** NSIS, appimagetool and the AppImage runtime are downloaded by URL and checked by sha256, and a new version changes both together; the Linux tools come from Ubuntu's packages, `objdump` through binutils.
- **The upload step and the `draft` job name each package by a fixed file pattern**, so a new format adds its pattern to both, and to the Installing table and the `--formats` sentence of `README.md`; a file no pattern names is built and left out with no error.

## How it works

- **The release workflow** runs on a `vX.Y.Z` tag and by hand.
  - On a tag it first checks that the tag names the workspace's version.
  - Each runner builds the release program and runs the packager for its formats (`matrix.formats`).
  - On a tag, the `draft` job creates a draft release with generated notes and every package; a person publishes it. A run by hand builds the packages and drafts nothing.

## Deliberate limits

- **The macOS and Windows packages are built by the release workflow only.**
  - The tests read the `Info.plist`, the installer script and its registry entries as text on every system, and build and read back the deb on Linux.
  - `cargo test -p browser-launcher-packager -- --ignored` builds the rpm and the pacman package, and runs in CI's Linux job.
  - No test installs a package or builds the AppImage, the app bundle, the disk image or the NSIS installer, and the icon `crates/app/build.rs` embeds is compiled into the program only by CI's Windows jobs.
- **No program is code signed**: the macOS app carries an ad-hoc signature and the Windows installer none; `README.md` tells a person how each system lets them through.
- **Whether macOS offers the launcher as a default browser on URL schemes alone is unconfirmed.**
- **The per-user `RegisteredApplications` key is unconfirmed**: Microsoft's documentation names only the machine-wide one.
- **An AppImage registers nothing by being run**; it is offered as a browser once a tool that integrates AppImages installs its desktop entry.
- **Packages are built for x86_64 Linux and Windows and for both macOS processors**; the packager reads aarch64 Linux and Windows targets, and no runner builds them.
