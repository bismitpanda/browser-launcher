# browser-launcher

A picker for browser profiles, for Linux, macOS and Windows.

> **Status: early.** The launcher opens one window, shows in it every profile it finds as a grid of cards with the pinned ones in a band above, narrows them by a search and by a folder, orders them in the way chosen, pins and unpins a profile from its card, files it into a folder or out of one from the card's menu, makes, renames and deletes folders in a dialog, changes the settings and adds and removes a browser by hand in a settings dialog, reads the profiles again on request, and starts the browser of the card chosen in that profile, or in a private window of it from the card's menu; started with a web link, it shows that link above the grid and opens it in the profile chosen, and a link it refuses is named in one line and given to no browser; where no card is shown it says why in one sentence. Everything under "What it is built to do" is the design, and the only parts of it written are these: reading the profiles of a Chromium-family browser and choosing the picture each one shows; reading every profile of a Firefox-family browser, the ones made in its own profile manager included; the table of the browsers it knows, with where each keeps its data, how its installation is recognised and how it is started; finding, on Linux, macOS and Windows, which of those data folders exist on the machine and where the launcher keeps its own files; listing, on Linux, macOS and Windows, each installation of a web browser the system registers, with the command that starts it, matched to that table through an identifier the table holds for that system, and an installation the table does not match read through the family whose shape a folder named after it has; and the catalog, which reads every profile of every installation found from the data folders of that installation's own kind into one list, each profile with the command and the arguments that start it, and searches and sorts that list; starting the browser of a profile in that profile on Linux, macOS and Windows, in a private window of it or opening a web link, apart from the launcher and without waiting for it; and what the launcher keeps of its own: the arrangement of folders, the folder each profile is filed in, pins and the chosen ordering, and the settings `crates/core/src/settings/model.rs` holds, among them the browsers added by hand, each read through the family its data folder has. Both change one checked edit at a time and are kept in one database in the launcher's folder, checked on a copy before it is opened, so a database that cannot be opened is left as it is. A browser is matched on a system where `crates/core/src/table/known.rs` holds an identifier for it on that system, and its profiles are read where that file ties a data folder to the identifier. The catalog's search and its orderings are in `crates/core/src/catalog/search.rs` and `crates/core/src/catalog/sort.rs`. The arguments a profile is started with are put together in `crates/core/src/launch.rs` from those `crates/core/src/table/known.rs` gives each browser and `crates/core/src/table/entry.rs` gives each family, the reasons a start fails are in that first file, and the links a browser is given are those `crates/core/src/launch/link.rs` accepts. The edits and the reasons the arrangement refuses one are in `crates/core/src/layout/edit.rs`, and those of the settings in `crates/core/src/settings/edit.rs`; the reasons the database refuses one, and the reasons it cannot be opened, are in `crates/core/src/store.rs`. The session in `crates/core/src/session.rs` holds what a window shows: the profiles, the browsers found, what could not be read, the arrangement, the settings and the folder the launcher keeps its data in. It reads them again on request without writing anything, drops the folder and the pin of a profile only when its data folder was read whole and no longer holds it, and takes each change and each start through the database and the browser's program; what a window draws of the profiles, under a search and within a folder, is put together in `crates/core/src/session/view.rs`. The window is drawn in `crates/app/src`; what a card shows for a profile's picture is chosen in `crates/app/src/face.rs`, the names of the orderings in `crates/app/src/ordering.rs`, the entries of the folder row in `crates/app/src/filter_row.rs`, the entries of a card's menu in `crates/app/src/action.rs`, the profile Enter starts in `crates/app/src/grid.rs`, what the command line's link becomes, the wording of the line above the grid naming a pending link and whether the window closes after a start in `crates/app/src/link.rs`, the sentence and the action shown when no card is in `crates/app/src/empty.rs`, the wording of a refused folder change and the count a folder's delete names in `crates/app/src/folders.rs`, the wording of a refused browser added by hand in `crates/app/src/preferences.rs`, and the names of the themes in `crates/app/src/theme.rs`; the folders dialog is drawn in `crates/app/src/folders_view.rs` and the settings dialog in `crates/app/src/settings_view.rs`. The window applies the theme setting as it opens and as it is chosen, closes after a start when the setting asks it to or the start opened a link, and shows each start that failed, each change refused, each browser folder it could not read and a database it could not open as a line of text. The window opens at the size and position it was left at, on the display holding that position or else the primary one, fitted onto that display; on macOS, where a position is counted from the corner of its own display, a window left on another display than the primary may open on a different one. It records a change of size or position half a second after the last one, or as it closes, while it is neither maximised nor full screen, and reads the profiles again each time it becomes active after the first; `crates/core/src/window.rs` holds those three decisions. A second start brings the open window forward and ends before it opens the launcher's data or reads any profile, through the claim in `crates/core/src/instance.rs`: a file in the launcher's folder naming a port on this computer that the running launcher listens on and answers from until its window closes. A second start given a link hands it over the same way, and the open window holds it as the link a profile is chosen for; one given text that is no web link, or a link longer than that file sets as the longest it hands over, tells the open window so, and the window says it in a line; a link the system hands the launcher directly, as macOS does, takes that path too; a launcher that cannot make the claim opens its window and says why.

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

| System  | Needs                                                                                                                                                                                                                         |
| ------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Linux   | `gcc g++ clang libfontconfig-dev libwayland-dev libwebkit2gtk-4.1-dev libxkbcommon-x11-dev libx11-xcb-dev libssl-dev libzstd-dev libasound2-dev vulkan-validationlayers libvulkan1`, as Ubuntu 24.04 names them in `apt-get` |
| macOS   | macOS 15 and the Xcode command line tools                                                                                                                                                                                     |
| Windows | The Visual Studio C++ build tools, the MSVC Rust toolchain and CMake on the `PATH`                                                                                                                                            |

A window opens on Wayland without `vulkan-validationlayers`.

```bash
cargo run -p browser-launcher-app                        # run it
cargo test --workspace                                   # tests
cargo clippy --workspace --all-targets -- -D warnings    # lints
cargo fmt --all                                          # format
cargo deny check                                         # licences and advisories
```

`cargo deny` is [cargo-deny](https://github.com/EmbarkStudios/cargo-deny): `cargo install --locked cargo-deny`.

## Layout

| Path              | Holds                                                         |
| ----------------- | ------------------------------------------------------------- |
| `crates/core`     | Profile models, parsers, the catalog and the launcher's files |
| `crates/platform` | What Linux, macOS and Windows each do differently             |
| `crates/app`      | The window, and the `browser-launcher` binary                 |

`AGENTS.md` holds the rules every change follows: the invariants, the style, testing and commits.

## License

GPL-3.0-or-later, in `LICENSE`.
