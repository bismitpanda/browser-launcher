# Toolchain and CI

The pinned nightly and how it moves, the workspace lints and their allows, formatting and the comment gate, the UI library's exact pin and what a move of it forces, each system's build packages, `deny.toml`, and the CI workflow. Paths are relative to the repository root.
The everyday commands and the dependency rules are in [AGENTS.md](../AGENTS.md); the release workflow and the packaging tools it pins are in [packaging.md](packaging.md); the UI library facts that cost time are in [window.md](window.md).

## Code map

| Concern                 | Where                                                                                                                                                                       |
| ----------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Nightly pin             | `rust-toolchain.toml` → `channel`; `.github/workflows/ci.yml` and `.github/workflows/release.yml` → `dtolnay/rust-toolchain`                                                |
| Workspace lints         | `Cargo.toml` → `[workspace.lints.rust]`, `[workspace.lints.clippy]`; `crates/core/Cargo.toml` and every other crate's manifest → `[lints]`                                  |
| Formatting              | `rustfmt.toml` → `group_imports`, `imports_granularity`, `use_field_init_shorthand`                                                                                         |
| Comment gate in CI      | `.github/workflows/ci.yml` → `Check the comment policy`                                                                                                                     |
| UI library pin          | `crates/app/Cargo.toml` → `gpui-kit`                                                                                                                                        |
| Build packages          | `.github/workflows/ci.yml` and `.github/workflows/release.yml` → `Install the system libraries of the window and the packaging tools`; `.github/actions/packaging-tools/action.yml`; `README.md` → `Building and running` |
| Licences and advisories | `deny.toml` → `[graph]`, `[advisories]`, `[licenses]`                                                                                                                       |
| CI                      | `.github/workflows/ci.yml` → `check`                                                                                                                                        |

## Rules

- **A move of the nightly changes three files in one change**: the `channel` of `rust-toolchain.toml` and the `toolchain` of the `dtolnay/rust-toolchain` step in `ci.yml` and in `release.yml`. When it moves is in [AGENTS.md](../AGENTS.md).
  - The release workflow installs the toolchain without `rustfmt` and `clippy`, since it only builds.
- **The four workspace allows are permanent, and no line is added to them.** Each exists because:
  - `missing_errors_doc` and `missing_panics_doc` ask for doc comments, which the comment rule bans.
  - `too_many_lines` caps a function's length, and a view's `render` builds its whole element tree in one function.
  - `module_name_repetitions` flags an item that repeats its module's name, which is how each module names its error enum (`StoreError` in `store`).
- **`rustfmt.toml` keeps the import grouping and granularity, and two of its options are unstable**: only the pinned nightly applies `group_imports` and `imports_granularity`, so `cargo fmt --all` runs on that toolchain.
- **The comment gate has two spellings**: the `rg` line in AGENTS.md and the `grep -E` line of CI's `Check the comment policy` step. A change to the allowed prefixes changes both.
- **`gpui-kit` is pinned exactly, as `=<version>`, and only `crates/app` depends on it.**
  - The kit releases weekly and pins the GPUI snapshot it was built against (`gpui-pre`, exactly), so a caret requirement moves the app onto a snapshot the kit's own release did not compile with.
  - Add or move it with `cargo add -p browser-launcher-app gpui-kit@=<version>`, in a change that holds only the move and what the move forces: the build packages below, `deny.toml`, and `crates/packager/src/linux/deps.rs` ([packaging.md](packaging.md)).
  - GPUI's API moves between snapshots, so an interface is checked in the pinned source under `~/.cargo/registry/src` before it is used.
  - A move also rechecks the two private sizes of the kit's window frame that `WINDOW_SHADOW` in `crates/app/src/metrics.rs` and the 1 px edge in `crates/app/src/frame.rs` repeat (`window_border.rs` → `SHADOW_SIZE`, `BORDER_SIZE`), on GNOME under Wayland ([window.md](window.md)).
- **Each Linux job installs the system libraries the kit's Linux build needs, before its first cargo step**: the `check` job of `ci.yml` and the `package` job of `release.yml`; `README.md` lists what a build needs on each system for a person.
  - All three follow the kit's own `script/install-linux.sh`, tested on Ubuntu 24.04, so a kit release that needs another package adds it to all three.
  - A Windows build needs the Windows SDK too, because `crates/app/build.rs` embeds the icon through its resource compiler ([packaging.md](packaging.md)).
  - The packager compiles the zstd C library it binds (`zstd-sys`, through `zstd` and `rpm`) with the C compiler each system's build tools already hold.
- **`deny.toml` works the licences out for the five shipped targets in `[graph]`**, so a licence only another platform pulls in never counts; the rule for adding one is in [AGENTS.md](../AGENTS.md). Yanked crates are denied.
  - `self_cell` is taken under Apache-2.0 of its two licences; its other one, GPL-2.0-only, is not compatible.
- **The kit's dependency graph holds unmaintained crates with no upgrade, and each such advisory is an `ignore` entry whose `reason` names the crates that pull it in.** A move of the kit brings that list in line with the new graph.

## How it works

- **CI's `check` job runs on Linux, macOS and Windows** (`ci.yml`), on a push to `main`, on a pull request and by hand.
  - Clippy and the tests run on all three, because each system compiles only its own `cfg(target_os)` modules.
  - Clippy's size lints differ by system too: a path or an `OsString` takes 32 bytes on Windows and 24 elsewhere, so `large_enum_variant` can fire on Windows alone.
  - Formatting, the comment gate and `cargo deny` run on Linux only, since their result is the same on every system.
  - Every step after setup runs even when one before it fails (`!cancelled()`), and the tests run with `--no-fail-fast`, so one run shows every failure.
  - The ignored packager tests run on all three, each building its own system's packages and reading them back with its own tools (`cargo test -p browser-launcher-packager -- --ignored`, [packaging.md](packaging.md)).
  - For them the Linux job also installs `rpm`, `bsdtar`, `pacman`, `patchelf` and `unzip`, each job runs `.github/actions/packaging-tools`, which downloads NSIS on Windows and the AppImage tools on Linux, and the Windows job puts the newest Windows SDK's `makeappx` on the `PATH`.
  - The Linux job runs on Ubuntu 26.04, whose rpm is 6.0.1: the rpm test reads the header's `RPMFORMAT`, a tag rpm 4.18 does not know, and an unknown tag leaves the whole query empty.
  - Every file is checked out with LF line ends on every system (`.gitattributes`), because the tests read the Windows installer script, which `include_str!` takes as it lies on disk, line by line.
  - `cargo-deny` is installed at a pinned version, every action is pinned by commit, and the Rust cache is shared per system and processor and saved on failure.

## Deliberate limits

- **The macOS and Windows code is compiled only on CI's own runners**; whether the workflows have run is in the status of `README.md`.
- **No test runs with the release's panic strategy**: cargo builds tests, build scripts and proc macros with unwinding whatever `panic` says, and the checks run on the dev profile, so what a panic leaves behind in a release program is checked by reading, not by a test ([packaging.md](packaging.md)).
