# Packaging

How the packages are made from a release build, by the packager's own code or a format's tool, the command line, what each installs and registers, `blauncher` in each, the identifiers, the Linux dependencies and glibc minimum, the icons and the release workflow. Paths are relative to the repository root.
How a person installs, chooses the launcher as the default browser and renders the icons is in `README.md`; how a link reaches the launcher once registered is in [instance.md](instance.md); the launcher leaving itself out of its browser list is in [browsers.md](browsers.md); see also [AGENTS.md](../AGENTS.md).

## Code map

| Concern           | Where                                                                                                                                                                                                                                                                                   |
| ----------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Command line      | `crates/packager/src/main.rs` → `Cli`, `BundleArgs`; each format's `Options` in its file under `crates/packager/src/formats/`                                                                                                                                                           |
| Formats           | `crates/packager/src/formats.rs` → `Bundle`, `Bundle::kind`, `package`, `check_platform`, `check_target`, `Kind`, `Kind::format`, `Format`, `PackagerError`                                                                                                                              |
| Systems           | `crates/packager/src/target.rs` → `Os`, `Os::running`, `Arch`, `Target`                                                                                                                                                                                                                 |
| Inputs and text   | `crates/packager/src/launcher.rs` → `LauncherFiles`, `Packager`, `ProjectUrl`, `URL`, `ICON_SIZES`, `WINDOWS_ICON`, `SUMMARY`, `DESCRIPTION`                                                                                                                                            |
| Identifiers       | `crates/core/src/identity.rs` → `PRODUCT`, `PROGRAM`, `CLI_PROGRAM`, `APP_ID`, `BUNDLE_ID`, `WINDOWS_CLIENT`, `WINDOWS_CLASS`                                                                                                                                                                          |
| Linux tree        | `crates/packager/src/linux/layout.rs` → `linux_tree`, `walk`, `installed_size`, `stage_linux`, `program_path`, `cli_program_path`; `crates/packager/src/linux/desktop_entry.rs` → `desktop_entry`                                                                                       |
| Linux formats     | `crates/packager/src/formats/deb.rs` → `control`, `crates/packager/src/formats/deb/ar.rs` → `write_archive`; `crates/packager/src/formats/rpm.rs` → `package`; `crates/packager/src/formats/pacman.rs` → `pkginfo`, `buildinfo`, `mtree`                                               |
| Writers           | `crates/packager/src/tarball.rs` → `Tarball`, `ZSTD_LEVEL`, `RECORD`; `crates/packager/src/zipping.rs` → `zip_folder`, `zip_files`, `zip_time`; `crates/packager/src/clock.rs` → `build_time`, `SOURCE_DATE_EPOCH`                                                                       |
| Archive           | `crates/packager/src/formats/archive.rs` → `archive_name`                                                                                                                                                                                                                               |
| AppImage          | `crates/packager/src/formats/appimage.rs` → `app_run`, `LEFT_TO_THE_SYSTEM`, `BASE_SYSTEM`                                                                                                                                                                                                       |
| Dependencies      | `crates/packager/src/linux/deps.rs` → `LIBRARIES`, `glibc_needed`, `newest_glibc`; `crates/packager/src/linux/elf.rs` → `versions_needed`                                                                                                                                               |
| macOS             | `crates/packager/src/macos/bundle.rs` → `bundle`, `codesign`; `crates/packager/src/formats/dmg.rs`, `appzip.rs`, `pkg.rs` → `pkgbuild_arguments`; `crates/packager/src/macos/plist.rs` → `info_plist`, `component_plist` |
| macOS facts       | `crates/packager/src/macos/version.rs` → `minimum_needed`, `newest_minimum`; `crates/packager/src/macos/iconset.rs` → `ICONSET`                                                                                                                                                          |
| MSIX              | `crates/packager/src/formats/msix.rs` → `write_package`, `Options`; `crates/packager/src/formats/msix/manifest.rs` → `manifest`, `content_types`; `crates/packager/src/formats/msix/block_map.rs` → `block_map`, `block_hashes`; `crates/packager/src/formats/msix/identity.rs` → `Publisher`, `PackageName`, `quad_version` |
| Windows installer | `crates/packager/src/formats/nsis.rs`; `crates/packager/src/windows/defines.rs` → `defines`; `crates/packager/windows/installer.nsi` → `-Browser registration`, `AddToPath`, `un.RemoveFromPath`                                                                                                                         |
| Windows icons     | `brand/icons/browser-launcher.ico`; `scripts/make-windows-icon.sh`; `crates/app/build.rs` → `embed`                                                                                                                                                                                     |
| Tool runner       | `crates/packager/src/tools.rs` → `run`, `sign_with`, `set_mode`, `set_dir_modes`, `ToolError`                                                                                                                                                                                                                        |
| Icon sources      | `brand/logo.svg`, `brand/icons`                                                                                                                                                                                                                                                         |
| Notices           | `crates/packager/src/launcher.rs` → `NOTICES`, `Notice`, `LauncherFiles::notices`, `licences`; `brand/fonts/noto-sans/OFL.txt`, `brand/avatars/chromium/LICENSE`, `brand/avatars/firefox/LICENSE`                                                                                         |
| Release           | `.github/workflows/release.yml` → `package`, `draft`; `.github/actions/packaging-tools/action.yml`; `Cargo.toml` → `[profile.release]`                                                                                                                                                  |
| Tests             | `crates/packager/tests/packages.rs`, `macos_packages.rs`, `windows_packages.rs` and `common/mod.rs`; `crates/packager/src/windows/tests.rs`, and each module's own tests                                                                                                                  |

## Rules

- **The packager writes the deb, the rpm, the pacman package, the plain archive and the MSIX with its own code, and runs a format's own tool only for the AppImage, the disk image, the zipped app, the macOS installer package and the Windows installer.** It never compiles the launcher.
  - A format the packager writes builds on any system (`Format::builds_on` is `None`); one that runs a tool builds only on that tool's system, and naming it elsewhere fails before anything is built, naming the format, the system it builds on and the running one.
  - Each format packages a program of one system (`Format::target`), the archive of any; a target triple of another system fails before anything is built (`check_target`).
  - For a Linux target, both programs' ELF headers must name the triple's processor, or the build fails before anything is written, naming the program and both processors (`check_machine`); macOS and Windows programs are not read.
  - A tool that is not on the `PATH` fails the build by name; the tools and the command that runs the packager are in `README.md` → `Building the packages`.
  - The disk image, the zipped app and the installer package each build the app bundle in a work folder (`bundle`) and keep only their own file.
  - Every path is made absolute first, so a relative `--program`, `--root` or `--out` works with tools that change folder.
  - Both programs, both licences, the logo, every icon size and the Windows icon file are checked before anything is built (`LauncherFiles::check`).
- **Every format builds its package in a fresh work folder and moves it to the output folder only once every step has succeeded** (`build_into`), so a failed build leaves no package where a finished one would be.
  - A run refused before it builds, for another system, another target, a missing file or another processor (`package`), touches nothing, not even the output folder.
  - A run that starts building removes a package of the same name an earlier run left, then leaves none when any step fails; the work folder is removed whether the build succeeds or fails.
  - Signing is a step of the build: the disk image is signed by `codesign`, and the MSIX by `--sign-command`, before either is moved into place.
- **The command line is `bundle`, then what every format takes, then one format by name with the flags only it takes** (`BundleArgs`, `Bundle`).
  - `bundle` takes the launcher's program (`--program`), `blauncher` (`--cli-program`), their target triple, the repository root and the output folder; `bundle <format> --help` lists that format's own flags.
  - `clap` refuses a format it does not know and a flag the named format does not take.
- **Every time a package records is one build time: `SOURCE_DATE_EPOCH` when it is set, the clock otherwise** (`build_time`), so two builds from the same programs and the same epoch hold the same files, times and fields.
  - A zip entry holds that time as a UTC date and time, converted by `jiff` with its default features off and so no time zone database (`zip_time`); a time before 1980, the earliest a zip entry records, is written as 1980-01-01 00:00.
- **Each format is one file under `crates/packager/src/formats/` that exports its `FORMAT`, its `Kind` and the system it builds on, and declares its `Options` and its `build`.**
  - `Bundle` holds one variant per format, carrying its `Options`; `Bundle::kind` and `Kind::format` are exhaustive `match`es, and a test holds the subcommand names to the names `Kind` derives.
  - The disk image's and the zipped app's `Options` are the bundle's (`crates/packager/src/macos/bundle.rs` → `Options`), and the installer package's hold them beside its own installer identity.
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
- **The glibc version each package requires is the newest `GLIBC_` version the program's ELF version-needs table names, read when it is packaged** (`glibc_needed`, `versions_needed`), so a package built on a newer system than the release runner requires that newer glibc.
  - The packager reads the table itself, from a 64-bit little-endian ELF file, and refuses any other file by name; it gives the same versions `objdump -T` lists.
- **Who packages a Linux package is passed in as `--packager "Name <address>"`, never compiled in** (`Packager`), and the deb, the rpm and the pacman package each refuse to build without it.
  - It is the deb's `Maintainer`, the rpm's `Packager` and the `packager` of the pacman package's `.PKGINFO` and `.BUILDINFO`.
  - The release workflow takes it from the repository variable `PACKAGER`, and fails before building when it is unset. `PUBLISHER`, compiled in, is the rpm's `Vendor` and the Windows uninstall entry's `Publisher`.
- **The project's URL is the workspace's `repository`** (`URL`, through `CARGO_PKG_REPOSITORY`), and `--url` overrides it: the deb's `Homepage`, the rpm's `URL`, the `.PKGINFO`'s `url` and the Windows uninstall entry's `URLInfoAbout`.
  - The command line refuses a URL that is not one `http` or `https` address with no space or line break (`ProjectUrl`, read through core's `Link`); each package gets the address as `Link` writes it back, with `$` doubled for NSIS.
- **The rpm's `Release` and the pacman package's `pkgrel` are `--revision`, 1 unless given**, and each package's file name carries it.
- **Every package holds `blauncher` beside the launcher's program, built for the same target** ([cli.md](cli.md)).
  - It is `/usr/bin/blauncher` in the deb, the rpm and the pacman package and inside the AppImage, `Contents/MacOS/blauncher` in the app bundle and so in every macOS format, `blauncher.exe` in the Windows install folder and the MSIX, and the program's own name in the plain archive.
  - The macOS installer package's `postinstall` script links `/usr/local/bin/blauncher` to the installed app's own (`cli_link_target`); the MSIX declares `blauncher.exe` as an app execution alias.
- **The plain archive holds the two programs alone at its top, with no folder, entry, icon or licence** (`crates/packager/src/formats/archive.rs`): a ustar `.tar.gz` for a Linux or macOS program, both `0755` and owned by root, a `.zip` for a Windows one, named with the version, the system and the processor (`archive_name`).
- **Every file the packager writes for a package, or has a tool write, is given its mode, `0644` or `0755`, and every folder it makes `0755`, after it is written** (`set_mode`, `copy`, `set_dir_modes`), so a package is the same from any machine whatever the umask.
  - That covers the AppImage's desktop entry and `AppRun`, the bundle's `Info.plist`, `PkgInfo`, the icon file `iconutil` writes and the `_CodeSignature/CodeResources` `codesign` writes, set after signing, and every file `copy` places.
  - The folders are the AppDir's, `usr/lib` included, the app bundle's, `_CodeSignature` included, the disk image's top folder and the installer package's scripts folder; the payload top keeps `0775` (`payload_root`).
  - `set_dir_modes` never follows a link, so a link in a tree it walks leaves the folder it points to alone.
- **Every Linux package installs the same tree** (`linux_tree`): both programs in `/usr/bin`, the desktop entry, the hicolor icons at each rendered size with the scalable logo, and both licences. The AppImage's AppDir holds the same tree, written to disk by `stage_linux`.
  - `crates/packager/tests/packages.rs` holds that tree once and checks the deb's, the rpm's, the pacman package's and the unpacked AppImage's files and modes against it.
  - Every entry is owned by root, files `0644` and programs `0755`, and directories `0755`, in the order `walk` gives: each directory before what it holds, names in byte order.
- **The three Linux packages hold what `dpkg-deb`, `rpmbuild` and `makepkg` build from the same tree, entry for entry**: the same files, modes, owners, order and package fields, compressed with zstd at level 19 (`ZSTD_LEVEL`).
  - The deb is an `ar` archive of `debian-binary`, `control.tar.zst` and `data.tar.zst` (`write_archive`, the common variant taken from the `ar` crate 0.9.0); the tarballs are GNU tar, each entry named from `./` and every archive padded to whole 10 KiB records (`RECORD`), as `dpkg-deb` writes them.
  - The rpm is written by the `rpm` crate in package format 4 with a zstd payload and only the requirements `rpm_requires` computes; it owns each file and the licence folder.
  - The pacman package is a ustar archive of `.BUILDINFO`, `.MTREE` and `.PKGINFO` and then the tree; `.MTREE` is gzip text listing each entry's type, mode, size and SHA-256 under one `/set`, which `pacman` and `bsdtar` read as `makepkg`'s.
- **The AppImage bundles each library `ldd` finds for the program except the base system's and those left to the system with all they load** (`LEFT_TO_THE_SYSTEM`), with runpaths set by `patchelf`.
  - The libraries the program opens at run time are invisible to `ldd` and come from the system.
  - `appimagetool` runs unpacked (`APPIMAGE_EXTRACT_AND_RUN`), so building needs no FUSE.
  - The libraries of both programs are bundled, and both get the runpath `$ORIGIN/../lib`.
- **The AppImage runs `blauncher` when it is started through a link named `blauncher`, and the window otherwise** (`app_run`).
  - Its `AppRun` is a shell script that takes the name the image was started by from `ARGV0`, which the AppImage runtime sets to the image's own `argv[0]`, else from `$0`, and the AppDir from `APPDIR`, else from where the script lies.
  - A person makes the link (`ln -s …AppImage ~/.local/bin/blauncher`); the image makes none.
- **The macOS bundle is signed ad hoc** (`codesign --force --sign -`) **unless `--sign-identity` names a keychain identity**, which signs the bundle and, for `dmg`, the disk image too; with none, the disk image is unsigned.
  - Its icon is made by `iconutil` from the sizes `ICONSET` names, and the disk image by `hdiutil`, from a folder holding the bundle and a link to `/Applications`.
- **The zipped app is the bundle under its own name at the top of a zip, as `ditto -c -k --keepParent` gives it without the `__MACOSX` entries** (`zip_folder`): every directory, file mode and link kept, entries in byte order.
  - A link is stored with mode `0777` whatever the disk gives it (`LINK_MODE`), so a link's mode is the same from any system: macOS gives a link its mode from the umask, Linux always `0777`.
  - A file or folder keeps its mode from the disk on Linux and macOS; on a system that is not unix, `zip_folder` stores every file `0644` and every folder `0755` (`mode_of`), dropping a program's executable bit, and the zipped app is built on macOS only.
- **The macOS installer package is built by `pkgbuild` with the app bundle alone as its payload, installed at `/Applications`** (`pkgbuild_arguments`).
  - Its component property list (`component_plist`) marks the bundle not relocatable, so the installer puts it in `/Applications` and never over a copy found elsewhere.
  - Its `postinstall` script (`postinstall_script`) makes `usr/local/bin` on the target volume only when it is missing and links `blauncher` there, so the payload holds no `usr` folder to lay over an existing `/usr/local/bin`.
  - The payload's top folder stands for `/Applications` and is staged with mode `0775`, the mode macOS gives `/Applications` (`payload_root`).
  - It is unsigned unless `--installer-sign-identity` names an installer identity, handed to `pkgbuild --sign`; the app inside is signed as the bundle rule says.
  - `Contents/MacOS/blauncher` is signed with the same identity before the bundle, since `codesign` refuses a bundle holding an unsigned program beside its main one.
- **The app's `LSMinimumSystemVersion` is the newest minimum the program's load commands name, read with `otool -l` when it is packaged** (`minimum_needed`): `minos` of `LC_BUILD_VERSION`, or `version` of the older `LC_VERSION_MIN_MACOSX`.
  - `--minimum-system-version` overrides it, and a program naming none fails the build by name.
- **The Windows installer installs for the current user into `%LOCALAPPDATA%\Programs\Browser Launcher` and asks for no administrator rights.**
  - Its sections other than the `PATH` item are hidden (`-Install`, `-Browser registration`), so the components page lists one item.
  - `crates/packager/src/windows/tests.rs` keeps the uninstaller's removals in step with every file and registry value the installer writes, and every name the script uses defined.
- **The Windows installer offers "Add blauncher to PATH" on a page of its own, ticked by default, and edits the per-user `PATH` only** (`AddToPath`).
  - The value is read and written whole through the System plug-in that ships with NSIS (`RegQueryValueExW`, `RegSetValueExW`, `StrStrIW`, `lstrcatW` on buffers it allocates), because NSIS's own registry instructions hold at most 1024 characters and would cut a longer `PATH`.
  - The install folder is appended after a `;` unless the value already holds it as an entry, ignoring case; the value keeps its type, `REG_EXPAND_SZ` for a value it creates, and Windows is told the environment changed (`WM_SETTINGCHANGE`).
  - Only after the value is written does the installer record the folder it added as `PathEntry` under its own key, which the uninstaller deletes with that key.
- **The uninstaller takes the folder out of `PATH` only when `PathEntry` says the installer added it** (`un.RemoveFromPath`), removing that one entry and leaving every other as it was, before it deletes the installer's key.
- **The packager writes the MSIX in the entry order Microsoft's packaging code uses**: the payload files, then `AppxManifest.xml`, then `AppxBlockMap.xml` and `[Content_Types].xml`, which the block map leaves out (`write_package`).
  - Every entry carries a zip64 extra field and needs version 4.5, with no data descriptor; the archive ends with the classic end record alone, where Microsoft's writer always adds a zip64 end record and locator.
  - `[Content_Types].xml` gives each extension one type and `xml` the manifest's type, where Microsoft's writer gives `xml` the type `text/xml` and the manifest an override; both resolve `AppxManifest.xml` to the manifest's type.
  - A script written from the checks of Microsoft's package reader (`msix-packaging`: `src/msix/common/ZipObject.cpp`, `src/msix/unpack/ZipObjectReader.cpp`) passed on a package built here; it is not one of the tests.
  - The payload and the manifest are stored uncompressed, so their blocks in the block map carry no `Size`: the `zip` crate cannot end a deflate block at each 64 KiB as Microsoft's writer does (a full flush per block, its compressed length recorded).
  - The block map lists each stored file with its size, its local header's size, measured as it is written and checked again by reading the package back, and the SHA-256 of each 64 KiB block in base64.
  - The manifest (`manifest`) registers the launcher for `http` and `https` with the link passed quoted as one argument, declares `runFullTrust`, and names the logos from `brand/icons` at 64, 256 and 48 pixels.
- **What the MSIX cannot know is a flag**: `--publisher`, required, which must equal the signing certificate's subject; `--identity-name`, the Store's name for a listed package, `WINDOWS_CLIENT` unless given; `--publisher-display-name`, `PUBLISHER` unless given.
  - The command line refuses a publisher outside the pattern of Microsoft's manifest schema (`ST_Publisher_2010_v2` in `AppxManifestTypes.xsd`): known attribute names or `OID.` arcs without leading zeros, parts joined by exactly `, `, no whitespace at either end (`Publisher`).
  - It refuses a name outside 3 to 50 letters, digits, dots and dashes (`PackageName`); the version is the workspace's with a fourth part `0` (`quad_version`).
- **The MSIX is signed only when `--sign-command` is given**: the packager runs the command through the system's shell with the package's path where it has `%1` (`sign_with`), after the package is written.
- **The Windows installer and its uninstaller are signed only when `--sign-command` is given**: `defines` passes it as `SIGN`, and the script hands it to NSIS's `!finalize` and `!uninstfinalize`, which put the file's path where the command has `%1`.
  - Both lines end in `= 0`, so a command that exits with anything else fails `makensis`; without a comparison NSIS ignores the exit code (NSIS 3.11 source: `Source/scriptpp.cpp` → `pp_finalize`, `Source/build.cpp` → `run_postbuild_cmds`, `Source/makenssi.cpp` exits 1).
  - `!finalize` runs after the installer file is written, so `makensis` writes it into the work folder, which `build_into` moves into place only when `makensis` succeeds.
- **The icon's one source is `brand/logo.svg`, and `brand/icons` holds it rendered through librsvg at each size `ICON_SIZES` lists**, because ImageMagick draws its arc in facets; `README.md` holds the command that renders them again.
  - The Windows icon file, `brand/icons/browser-launcher.ico`, is committed, and `scripts/make-windows-icon.sh` assembles it again from those PNGs when the icon changes, each stored whole, none above 256 since an icon entry stores its side in one byte.
  - A test checks that each image in the committed file is byte for byte the PNG of its size, at the sizes the script lists, and that every iconset size is a rendered one.
- **Everything the program embeds from another project travels with its licence** (`NOTICES`): every package but the plain archive places each notice beside the project's `LICENSE` under a name of its own ([window.md](window.md)).
  - The plain archive carries no notice and no licence: it is the two programs alone, for a person who places them by hand.
  - The notices are the font's OFL, Chromium's BSD licence for the icon of its placeholder avatar and its logo, and the MPL 2.0 text for Mozilla's avatar drawings, whose files carry its header.
  - They go in the Linux licence folder, the app bundle's `Resources`, the Windows install folder, whose uninstaller removes each, and the MSIX's top; the rpm's `License` and the pacman package's `license` name each licence beside the project's (`licences`).
- **`app` names an operating system in two places, both for the Windows program, and nowhere else.**
  - `crates/app/build.rs` embeds the committed icon file in a Windows program, which shows it on the window and the taskbar, and does nothing for another target; the installer places the same file beside the program for the shortcut and the uninstall entry.
  - The build script writes a resource script naming the committed file into `OUT_DIR`, and `embed-resource` compiles it with the Windows SDK's resource compiler.
  - The `windows_subsystem` attribute on `crates/app/src/main.rs` makes the release program a GUI program that opens no console; a debug build keeps its console for its output.
- **Release builds are stripped, use full LTO with one codegen unit at optimisation level 3, and abort on a panic** (`[profile.release]`); the profiling build is the same program with its symbols kept ([profiling.md](profiling.md)).
  - A panic in any thread of a release program prints its message and ends the whole process with `SIGABRT` at once, running no destructor: what a destructor cleans up stays as it was ([store.md](store.md), [firefox.md](firefox.md)).
  - Unwinding would end only the panicking thread where nothing awaits it: a request thread of the claim (`crates/core/src/instance.rs` → `serve`), a read thread of a start with a link (`crates/app/src/main.rs` → `answered_within`), a UI library worker whose task nobody awaits; with abort each of these ends the program.
  - A panic in a task the main thread awaits, such as a profile read, ends the program either way: the kit's executor builds tasks without `propagate_panic`, so the worker thread dies and the await panics on the main thread.
  - Tests never see the abort: cargo builds them with unwinding whatever the profile says ([toolchain.md](toolchain.md)).
- **The packaging tools are pinned in `.github/actions/packaging-tools/action.yml`, which the release workflow and CI both run.** NSIS, appimagetool and the AppImage runtime are downloaded by URL and checked by sha256, and a new version changes both together; `patchelf` comes from Ubuntu's packages.
- **The upload step and the `draft` job name each package by a fixed file pattern**, so a new format adds its pattern to both, and to the Installing table and the sentence listing the formats in `README.md`; a file no pattern names is built and left out with no error.

## How it works

- **The release workflow** runs on a `vX.Y.Z` tag and by hand.
  - On a tag it first checks that the tag names the workspace's version.
  - Each runner builds both release programs, `browser-launcher` and `blauncher`, and runs the packager once for each format in `matrix.formats` with both, and with the flags that format takes.
  - `PACKAGER` gives the Linux packages their packager, failing the run before building when it is unset, and the downloaded tools build the AppImage.
  - Each system's runner builds its own system's formats and its plain archive, though the packager's own formats would build on any runner.
  - On a tag, the `draft` job creates a draft release with generated notes and every package; a person publishes it. A run by hand builds the packages and drafts nothing.
- **Releases carry no MSIX**: nothing in the release workflow signs, an MSIX built there would be unsigned, and Windows installs no unsigned MSIX, so the workflow does not build it; `bundle msix` builds it by hand, signed when `--sign-command` is given.

## Deliberate limits

- **Every format is built from stand-in programs and read back on its own system by a tool that is not the packager's code, and no package is installed or run** (`cargo test -p browser-launcher-packager -- --ignored`, run by CI's `Build each package and read it back` on all three systems).
  - Linux: `rpm`, `bsdtar` and `pacman` read the rpm and the pacman package, the AppImage unpacks itself with its runtime's `--appimage-extract`, and `unzip` unpacks the Windows archive; `dpkg-deb` and `tar` read the deb and the plain archive in the ordinary tests.
  - macOS: `ditto` unpacks the zipped app and the Windows archive, `hdiutil` verifies the disk image and attaches it read-only to list it, `codesign --verify --deep --strict` checks the app's signature in both, and `pkgutil` lists the installer package's payload.
  - The unpacked AppImage's folders cannot show their modes: its runtime makes every folder with `mkdir(…, 0755)` and sets the stored mode on files only.
  - Windows: `makeappx` from the Windows SDK unpacks the MSIX through the package reader that refuses an invalid manifest or block map, `7z` lists what the NSIS installer holds, and PowerShell's `Expand-Archive` unpacks the Windows archive.
  - The stand-ins are the system's own programs: `true` and `false`, `dash` and `patchelf` for the AppImage because they need only the base system and so bundle no library, and `whoami.exe` and `hostname.exe` on Windows.
  - The ordinary tests read the `Info.plist`, the component property list, the `pkgbuild` arguments, the installer script and its registry entries as text on every system, zip a stand-in bundle, run the `postinstall` script on a stand-in volume, and on Linux build and read back the deb, the pacman package, the plain archives and the MSIX.
  - The icon `crates/app/build.rs` embeds is compiled into the program only by CI's Windows jobs.
- **What macOS Installer does to an existing folder the payload also holds is not documented where it was read**, so the installer package's payload holds no folder outside the bundle but its top.
  - `pkgbuild(1)` documents `--root`, `--install-location`, `--scripts`, `--ownership` (root:wheel unless asked) and the component property list.
  - Apple's Software Delivery Legacy Guide documents that `postinstall` runs after the payload and that Installer can apply a package's own ownership and permissions, warning that this can render a system unusable.
  - Whether Installer gives an existing `/Applications` (`root:admin`) the payload top's owner, `root:wheel`, is unconfirmed.
  - The script takes the target volume from its third argument, as secondary sources quote the legacy guide; the guide's own page on script arguments could not be read, so the order is unconfirmed, and `ln -sfn` replaces a `blauncher` already in `/usr/local/bin`.
- **The MSIX has never been installed**: its manifest, block map and zip form follow Microsoft's documentation and its open packaging code, the tests check them on Linux, and CI's Windows job unpacks it with `makeappx`.
  - Whether a browser started by the packaged launcher has its profile folder writes redirected into the package's private storage, as Windows does for a packaged app's own writes, is unconfirmed; the manifest declares nothing about it.
  - Whether Windows offers the packaged launcher in its default web browser settings on the `http` and `https` protocols alone, and whether `blauncher.exe` run through its alias keeps the console it was started from, are unconfirmed.
  - Its logos are the rendered icon sizes nearest above Windows' sizes, scaled by Windows; the MSIX is larger than the Windows installer, since its programs are stored uncompressed.
- **The pacman package is compressed at level 19, where `makepkg` takes its level from the machine's `makepkg.conf`**, so the two differ in compressed size only.
- **What only describes the building machine is left out of the Linux packages**, since neither a spec, a PKGBUILD nor a `makepkg.conf` takes part.
  - The rpm has no `BUILDHOST`, `OPTFLAGS`, `PLATFORM`, `SIGMD5`, `ARCHIVESIZE` or `LONGARCHIVESIZE`, file classes or colours, names no source rpm, and gives `rpm-rs 0.30.2` as its `RPMVERSION`.
  - `.BUILDINFO` names no PKGBUILD digest, build folders, `buildenv` or `options`.
  - The rpm's header colour is 0, where `rpmbuild` gives 2 for a 64-bit ELF program; it matters only beside a 32-bit build of the same package, which is not built.
- **The Windows `PATH` edit has never run**: the tests read the script as text on every system, CI's Windows job builds the installer and lists it, and no machine has run it; the System calls follow the Win32 and NSIS documentation.
  - An installer run again with the item cleared leaves an entry an earlier install added, and its record, for the uninstaller to remove.
- **The AppImage's choice by name is tested by running `app_run` on a stand-in AppDir with `ARGV0` set**; that the runtime `.github/actions/packaging-tools/action.yml` pins sets `ARGV0` rests on the runtime's documentation, and CI builds and unpacks an AppImage without running it.
- **The glibc version the deb, the rpm and the pacman package require is read from the launcher's program alone**, not from `blauncher`, which is built on the same runner.
- **No program is code signed**: the release workflow gives no signing identity or command, so the macOS app carries an ad-hoc signature and the macOS installer package and the Windows installer none; `README.md` tells a person how each system lets them through.
  - `--sign-identity`, `--installer-sign-identity` and the Windows installer's `--sign-command` are built from `codesign`'s, `pkgbuild`'s and NSIS's documentation and have never been run; the MSIX's `--sign-command` is tested with a stand-in command only.
  - NSIS's manual gives `!finalize`'s syntax, `command [compare comparevalue]`, but not what a failed comparison does; that it aborts the build rests on reading NSIS 3.11's source, and no installer has been built with a failing command.
- **The minimum macOS version is read from `otool` text alone in the tests**; only the release workflow's macOS jobs read it from a program.
- **Whether macOS offers the launcher as a default browser on URL schemes alone is unconfirmed.**
- **The per-user `RegisteredApplications` key is unconfirmed**: Microsoft's documentation names only the machine-wide one.
- **An AppImage registers nothing by being run**; it is offered as a browser once a tool that integrates AppImages installs its desktop entry.
- **Packages are built for x86_64 Linux and Windows and for both macOS processors**; the packager reads aarch64 Linux and Windows targets, and no runner builds them.
