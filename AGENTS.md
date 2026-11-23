# AGENTS.md

## Project

browser-launcher is a desktop picker for browser profiles on Linux, macOS and Windows, written in Rust with a GPUI interface through `gpui-kit`. It finds the browsers installed on the machine, reads each one's profiles from that browser's own files, shows them as one grid with search, folders and pins, and starts the chosen browser in the chosen profile. It registers with the operating system as a web browser, so a link opened anywhere arrives here and goes to the profile the person picks.

Its own arrangement and settings live in one database of its own. A browser's files are only ever read.

This file states what every change follows, and a change that makes a line here wrong updates that line in the same change. Parts of what it describes are not built yet, and the status line of `README.md` says which are.

## Scope

Two browser families, each with one reader:

| Family   | Profiles are read from                                                                                                         | Members                                |
| -------- | ------------------------------------------------------------------------------------------------------------------------------ | -------------------------------------- |
| Chromium | `profile.info_cache` in `Local State`, in the user data directory                                                              | Chrome, Chromium, Brave, Edge, Vivaldi |
| Firefox  | `profiles.ini` in the browser's directory, and the `Profiles` table of every `Profile Groups/<store id>.sqlite` beside it      | Firefox, Zen, LibreWolf, Floorp        |

Opera is in neither family. Nothing checked confirms that its profile list is in `Local State`, and the published descriptions of its folders disagree with the `Default` and `Profile N` layout the Chromium reader expects. It joins the table only with a reader written against a real installation.

A browser is found three ways, and each later way covers what the earlier one misses:

1. **The built-in table**: one entry per known browser, holding its family, its data directories and executables on each operating system, and its launch arguments. The table is Rust code in `core`.
2. **What the operating system has registered** as a handler for `http`.
3. **The data directory's own shape**: a directory holding a `Local State` with `profile.info_cache` is read by the Chromium reader, and one holding `profiles.ini` by the Firefox reader. A derivative nobody listed is read through its family.

A browser none of the three finds is added by hand from the settings screen, as an executable and a data directory, and is kept in the launcher's database.

Outside the scope: creating, renaming, reordering or deleting a browser's profiles, which stay in the browser's own interface; syncing the arrangement between machines; a tray icon, a background process, a file watcher and starting at login. The launcher is opened, used and dismissed, and a link that arrives starts it for that one choice.

## Layout

| Path              | Crate                                                | Holds                                                                                                                                                                                                    |
| ----------------- | ---------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `crates/core`     | `browser-launcher-core`                              | Profile models, both families' parsers, the browser table, the catalog, the arguments a profile is started with, the launcher's own store, the session, the identifiers the systems know the launcher by |
| `crates/platform` | `browser-launcher-platform`                          | What the three operating systems do differently: one module per OS implementing `core`'s traits, beside what they share                                                                                  |
| `crates/app`      | `browser-launcher-app`, binary `browser-launcher`    | The GPUI window and the wiring between `core` and `platform`                                                                                                                                             |
| `crates/packager` | `browser-launcher-packager`, binary of the same name | The installers: each format's own tool run on a launcher already built, with what each one installs and registers                                                                                        |

Where new code goes, in order:

1. Pure logic goes in `core`. `core` holds no `cfg(target_os)`, calls no operating system API and does not depend on `gpui-kit`, so every test in it runs headless on any machine.
2. Code that differs by operating system goes in `platform`, behind a trait `core` or `app` names. A capability one system cannot offer returns an error naming the reason; it never falls back silently or reports success.
3. Code that draws or handles input goes in `app`. It names an operating system in two places: the `windows_subsystem` attribute on the binary's root, and `crates/app/build.rs`, which embeds the icon in a Windows program and does nothing for another target.
4. Code that builds an installer goes in `packager`. It is a build tool: it names operating systems where a format needs it, and no other crate depends on it. `crates/packager/src/ico.rs` is compiled into the app's build script too, so it uses nothing but `std`.

## What breaks silently

- ⚠ **A green run on one machine proves that machine's backend only.** The macOS and Windows modules of `platform` do not compile on Linux, and the Linux one does not compile there. `.github/workflows/ci.yml` runs Clippy and the tests on all three, and it is the only place the other two are checked.
- ⚠ **`gpui-kit` is pinned exactly, as `=<version>`.** It releases weekly and pins the GPUI snapshot it was built against, so a caret requirement moves the app onto a snapshot the kit's own release did not compile with. Add it with `cargo add -p browser-launcher-app gpui-kit@=<version>`, and move it in a change that holds only the move and what the move forces: the two workflows, `README.md`, `deny.toml` and `crates/packager/src/linux_deps.rs` below.
- ⚠ **Each Linux job installs the system libraries the kit's Linux build needs**, before its first cargo step: the `check` job of `.github/workflows/ci.yml` and the `package` job of `.github/workflows/release.yml`. `README.md` lists what a build needs on each system. All three follow the kit's own `script/install-linux.sh`, tested on Ubuntu 24.04, so a kit release that needs another package adds it to all three.
- ⚠ **The identifiers in `crates/core/src/identity.rs` are what an installed copy is registered under.** The desktop entry's file name, the bundle identifier, the Windows client and the Windows class each packager format writes come from there, and each system's list of installed browsers in `platform` leaves the launcher out by the same identifier. Changing one leaves every copy installed under the old one registered, and listed as a browser by a newer launcher.
- ⚠ **A Linux package's dependencies are a fixed list, not read from the program.** The kit opens libraries at run time that no reading of the binary shows. `crates/packager/src/linux_deps.rs` names every library the launcher links or opens with its package in each format, established from `/proc/<pid>/maps` of a running launcher and the kit's Linux crates; a kit move that opens another library adds it there. The glibc version each package requires is the newest the program names, read with `objdump` when it is packaged, so a package built on a newer system than the release runner requires that newer glibc.
- ⚠ **The packaging tools are pinned in `.github/workflows/release.yml`.** NSIS, appimagetool and the AppImage runtime are downloaded by URL and checked by sha256, and a new version changes both together; the Linux tools come from Ubuntu's packages.
- ⚠ **The macOS and Windows packages are built by the release workflow only.** The tests read the `Info.plist`, the installer script and its registry entries as text on every system, and build and read back the deb on Linux; `cargo test -p browser-launcher-packager -- --ignored` builds the rpm and the pacman package and runs in CI's Linux job. No test installs a package or builds the AppImage, the app bundle, the dmg or the NSIS installer, and the icon `crates/app/build.rs` embeds in the Windows program, through the Windows SDK's resource compiler, is built only by CI's Windows jobs.
- ⚠ **The kit's dependency graph holds unmaintained crates with no upgrade.** `deny.toml` ignores each such advisory with a `reason` naming the crate that pulls it in, and a move of the kit brings that list in line with the new graph. `self_cell` is taken under Apache-2.0 of its two licences.
- ⚠ **`profiles.ini` alone undercounts a Firefox-family browser's profiles.** A profile made in the browser's own profile manager lives in the `Profiles` table (`path`, `name`, `avatar`, theme columns) of `Profile Groups/<store id>.sqlite`. Its group keeps one entry in `profiles.ini`, whose `Path` moves to whichever profile of the group was used last. The Firefox reader joins both, and a `Path` in the table is relative to the browser's directory unless it is absolute.
- ⚠ **That database is never opened where it lies.** It is in write-ahead-log mode, and opening it in place takes a lock and can create files beside it, which the first invariant forbids. The reader copies the database and its `-wal` file into a temporary directory and reads the copy.
- ⚠ **One browser has several data directories on Linux, by how it was installed.** Firefox keeps `~/.mozilla/firefox` natively, `~/snap/firefox/common/.mozilla/firefox` as a snap and `~/.var/app/org.mozilla.firefox/.mozilla/firefox` as a Flatpak; LibreWolf keeps `~/.config/librewolf/librewolf`, and `~/.librewolf` where that older folder exists. A table entry files each folder under the install kind that keeps it, and an installation reads only its own kind's folders, because a profile is started by the program that reads its folder.
- ⚠ **`deny.toml` allows only the licences the dependency graph holds.** A dependency under a licence the list lacks fails `cargo deny check`. Check that the licence is compatible with GPL-3.0-or-later, then add it to `allow` in the change that adds the dependency.

## Commands

```bash
cargo run -p browser-launcher-app
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all
cargo deny check
! rg -n -g '*.rs' '^\s*//' crates | rg -v '//\s*(NOTE|TODO|FIXME):'
```

The last line is the comment gate, and it passes when it prints nothing. Run all six after a change to Rust code and fix what they report before moving on. While iterating, `cargo test -p <crate>` is the fast loop.

**The toolchain is one pinned nightly, `nightly-2026-10-29`.** `rust-toolchain.toml` names it with `rustfmt` and `clippy`, and rustup installs it on first use. The `dtolnay/rust-toolchain` step of `.github/workflows/ci.yml` names the same date. Moving it changes both files in one change, and the pin moves only on request.

## Style

- **Comments.** No `///` or `//!` doc comments and no explanatory inline comments. The only comments are decisions a reader cannot recover from the code, prefixed `NOTE:`, `TODO:` or `FIXME:`, two lines at most. The prefix is not a loophole: a `NOTE:` that paraphrases the code, restates a fact visible in the code or the tests, or justifies an obvious choice is deleted, and its reasoning moves to the commit message or a test name. A comment that needs a third line means the code under it changes. When in doubt, rename or restructure.
- **Lints.** `clippy::pedantic` and `clippy::nursery` are denied across the workspace, and `unsafe_code` is forbidden. The workspace allows are the four in the root `Cargo.toml`, and no line is added to them. `#[allow]` is not used. A lint that restructuring cannot satisfy takes `#[expect(lint, reason = "…")]` on the one item it concerns.
- **Imports** are grouped std, external crates, then the workspace's own, one `use` per module, and struct fields use the shorthand. `rustfmt.toml` keeps them so; run `cargo fmt --all`, never format by hand.
- **Storage.** Everything the launcher keeps of its own (folders, pins, the sort, settings, window geometry, hand-added browsers) is in one `redb` database in the launcher's directory, and the only other file there is the claim file `crates/core/src/instance.rs` writes, naming the port a running launcher listens on. No TOML or JSON file holds launcher state, and no configuration file is read. `serde_json` reads a Chromium browser's `Local State` and nothing else; `rusqlite` with `bundled` reads a Firefox-family browser's `Profile Groups` database and nothing else.
- **Errors are values.** Each module has its own `thiserror` enum naming the cases that module reports, and distinct failures get distinct variants: a missing data directory and a directory that is not a browser's are told apart, because the person fixes them differently. `unwrap`, `expect` and `panic!` are for tests.
- **Dependencies** are added with `cargo add -p <crate>` and removed with `cargo rm`; a dependency block is never edited by hand. `Cargo.lock` is committed.
- **Facts about a crate come from its documentation or source.** GPUI's API moves between snapshots, so check an interface in the pinned version before using it.
- **Help text** for the binary's command line is `#[doc = "…"]` on the `clap` struct and its fields, since doc comments are banned.

## Writing

Applies to this file, `README.md` and every `NOTE:`.

- **Present state.** Describe what the system is. A reader who knows nothing of the project's history cannot tell which parts were written first or reconsidered.
- **No changelog framing.** No "now", "previously", "used to", "no longer", "moved to". Removed material is deleted, never annotated as removed.
- **State a decision and its reason once.** No hedging of a factual claim and no argument against an alternative nobody proposed.
- **Point to code by path and symbol.** Never copy what the code lists; name the file that holds it.
- **User-facing text** is in sentence case and names no library, crate or file format a person never works with.

## Non-negotiable invariants

Breaking one of these is a defect in what the application is.

- Nothing under a browser's data directory is opened for writing, created, deleted, renamed or locked.
- A field that is missing or malformed in a browser's profile list skips the field, never the profile. Only a document with no profile list at all is refused.
- A browser is started with the leading arguments of its command, then an argument list taken whole from the browser table, from its own entry or else its family's: the profile selector, the private-window flag where the launch asks for one, and one URL where a link arrived. The profile key is the only value read from a browser's files that reaches the argument list.
- A URL reaches a browser only when it parses with the scheme `http` or `https`, and it is passed as one argument of its own.
- A browser is started detached, with its standard streams discarded, and is never waited on.
- A key written into the launcher's database names a profile that was in the catalog when it was written. Reconciling drops a key only when its data directory was read whole and holds no such profile.
- A database that fails to open is never recreated or written over. The failure is shown, and every edit is refused with it.

A change to a parser, the layout or the launch arguments carries a test that fails before it and passes after.

## Testing

- **Red, then green.** A test fails for the right reason before the code makes it pass, and no test is trivial.
- **Names are sentences about behaviour**: `a_profile_missing_from_the_order_list_sorts_last`, never `test_order`. One subject per test.
- **No operating system is injected.** There is no OS identifier passed in to drive another system's branch. Code for one system is `cfg(target_os)` code, its tests run on that system, and CI's three machines are where each set runs.
- **No mocking framework.** Dependencies are the traits `platform` implements, with handwritten fakes, a fixed clock and a temporary directory.
- **Tests never touch a real browser directory or the launcher's own directory, and never start a browser.** A launch is tested against a stand-in executable that records its arguments.
- **Fixtures hold invented names and addresses, and every field off its default**, so a parser reading the wrong field disagrees in every field.
- **Expected values are written out in the test**, never derived from the code under test. A pure function with an invariant (a round trip, an order, a bound) is tested as a property with `proptest`.

## Commits

- Conventional commits: `feat:`, `fix:`, `refactor:`, `test:`, `docs:`, `build:`, `chore:`, scoped where it helps: `feat(firefox):`, `fix(layout):`.
- Subject in the imperative, under 72 characters. The body says why when the diff does not.
- Branch from `main` as `feat/<short-name>` or `fix/<short-name>`.
- The six commands above pass before a commit is offered.
- Commit or push only when asked.

## Boundaries

- **Never** write under a browser's data directory, in any version, behind any flag, for any feature. A request to rename, reorder, re-picture or delete a profile is answered by pointing at the browser's own interface.
- **Never** widen an error type or relax an invariant above to make a test pass. Fix the test or raise the problem.
- **Never** commit a real `Local State`, `profiles.ini`, profile picture or account address, in the repository or in a fixture.
- Do not add a tray, a background process, a file watcher or a start-at-login path.
- Do not add a crate to the workspace, or an architecture layer inside one, without asking.
- Ask before deleting or rewriting a file you did not create in this session.
