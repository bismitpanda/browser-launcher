# AGENTS.md

> What every change follows. Each part's detail lives in one doc under [`agent-docs/`](agent-docs/): read the doc for the part you touch before changing it.

## Project

- **browser-launcher is a desktop picker for browser profiles on Linux, macOS and Windows, in Rust with a GPUI interface through `gpui-kit`.**
  - It reads the profiles of every installed browser from that browser's own files, shows them as one grid with search, folders and pins, and starts the chosen browser in the chosen profile.
- **It registers with the system as a web browser**, so a link opened anywhere goes to the profile the person picks ([instance.md](agent-docs/instance.md)).
- **A second program, `blauncher`, ships beside it in every package**: a command line that reads and edits the same arrangement and settings and opens profiles, through the same store and session code ([cli.md](agent-docs/cli.md)).
- **Its own arrangement and settings live in one database of its own** ([store.md](agent-docs/store.md)). **A browser's files are only ever read.**
- **Two browser families, each with one reader**: Chromium ([chromium.md](agent-docs/chromium.md)) and Firefox ([firefox.md](agent-docs/firefox.md)); how a browser is found is in [browsers.md](agent-docs/browsers.md).
- **Outside the scope**: creating, renaming, reordering or deleting a browser's profiles, which stay in the browser's own interface; syncing the arrangement between machines; a tray icon, a background process, a file watcher and starting at login. The launcher is opened, used and dismissed, and a link that arrives starts it for that one choice.
  - A name of the person's own for a profile is the launcher's, kept in its own database ([store.md](agent-docs/store.md)); the browser keeps its own name for the profile.

## Non-negotiable invariants

Breaking one of these is a defect in what the application is.

- Nothing under a browser's data directory is opened for writing, created, deleted, renamed or locked.
- A field that is missing or malformed in a browser's profile list skips the field, never the profile. Only a document with no profile list at all is refused.
- A browser is started with the leading arguments of its command, then an argument list taken whole from the browser table, from its own entry or else its family's: the profile selector, the private-window flag where the launch asks for one, and one URL where a link arrived.
- The profile key is the only value read from a browser's files that reaches the argument list.
- A URL reaches a browser only when it parses with the scheme `http` or `https`, and it is passed as one argument of its own.
- A browser is started detached, with its standard streams discarded, and is never waited on.
- A key written into the launcher's database names a profile that was in the catalog when it was written. Reconciling drops a key only when its data directory was read whole and holds no such profile.
- A database that fails to open is never recreated or written over. The failure is shown, and every edit is refused with it.

## Boundaries

- **Never** write under a browser's data directory, in any version, behind any flag, for any feature. A request to rename, reorder, re-picture or delete a profile in the browser is answered by pointing at the browser's own interface; the launcher's own name for a profile lives in its database and touches no browser file.
- **Never** widen an error type or relax an invariant above to make a test pass. Fix the test or raise the problem.
- **Never** commit a real `Local State`, `profiles.ini`, profile picture or account address, in the repository or in a fixture.
- Do not add a tray, a background process, a file watcher or a start-at-login path.
- Do not add a crate to the workspace, or an architecture layer inside one, without asking.
- Ask before deleting or rewriting a file you did not create in this session.

## Toolchain and verifying

- **One pinned nightly, `nightly-2026-10-29`, in `rust-toolchain.toml`; rustup installs it on first use, and it moves only on request** ([toolchain.md](agent-docs/toolchain.md)).
- **After a change to Rust code, run these five and fix what they report**; `cargo test -p <crate>` is the fast loop. The comment gate passes when it prints nothing.

```bash
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all
cargo deny check
! rg -n -g '*.rs' '^\s*//' crates | rg -v '//\s*(NOTE|TODO|FIXME):'
```

- **`cargo run -p browser-launcher-app` is how a person starts the program.** Every run of the launcher by a session goes through the off-screen command in [window.md](agent-docs/window.md), with its screenshots looked at, or, to measure it, through `scripts/profile.sh` in a container ([profiling.md](agent-docs/profiling.md)).
- **A green run on one machine proves that machine's backend only.** Each system's `platform` module compiles only on that system, and `.github/workflows/ci.yml` is the only place the other two are checked.

## Dependencies

- **Add with `cargo add -p <crate>`, remove with `cargo rm`; never edit a dependency block by hand.** `Cargo.lock` is committed.
- **A new dependency's licence is checked for GPL-3.0-or-later compatibility and added to `deny.toml`'s `allow` in the same change**, which allows only the licences the graph holds ([toolchain.md](agent-docs/toolchain.md)).
- **`gpui-kit` is pinned exactly, as `=<version>`, and moves alone with what the move forces** ([toolchain.md](agent-docs/toolchain.md)).
- **`serde_json` reads a Chromium browser's `Local State` and a Firefox-family profile's `signedInUser.json`, and writes `blauncher`'s `--json` output, and nothing else; `rusqlite` with `bundled` reads a Firefox-family browser's `Profile Groups` database and nothing else.**
- **Facts about a crate come from its documentation or source**, GPUI's from the pinned version ([toolchain.md](agent-docs/toolchain.md)).

## Layout

| Path              | Crate                                                | Holds                                                                                |
| ----------------- | ---------------------------------------------------- | ------------------------------------------------------------------------------------ |
| `crates/core`     | `browser-launcher-core`                              | Pure logic: models, readers, table, catalog, launch and its limits, store, session, single instance |
| `crates/platform` | `browser-launcher-platform`                          | One module per system implementing `core`'s traits, beside what they share          |
| `crates/app`      | `browser-launcher-app`, binary `browser-launcher`    | The GPUI window and the wiring between `core` and `platform`                         |
| `crates/cli`      | `browser-launcher-cli`, binary `blauncher`           | The command line: its arguments, its output and the wiring between `core` and `platform` |
| `crates/packager` | `browser-launcher-packager`, binary of the same name | The packages of a launcher already built: most written by its own code, the rest by each format's own tool |

Where new code goes, in order:

1. Pure logic goes in `core`. `core` holds no `cfg(target_os)` and no `std::os`, tests included, calls no operating system API and does not depend on `gpui-kit`, so every test in it runs headless on any machine.
2. Code that differs by operating system goes in `platform`, behind a trait `core` or `app` names. A capability one system cannot offer returns an error naming the reason; it never falls back silently or reports success.
3. Code that draws or handles input goes in `app`, which names an operating system only for the Windows program ([packaging.md](agent-docs/packaging.md)).
   Code that reads `blauncher`'s command line or prints its results goes in `cli`, which names no operating system outside its tests.
4. Code that builds a package goes in `packager`, a build tool no other crate depends on. It names an operating system where a format needs it.

## Code

- **No doc comments and no explanatory inline comments.** The only comments are decisions a reader cannot recover from the code, prefixed `NOTE:`, `TODO:` or `FIXME:`, two lines at most.
  - The prefix is not a loophole: a `NOTE:` that paraphrases the code, restates a fact visible in the code or the tests, or justifies an obvious choice is deleted, and its reasoning moves to the commit message or a test name.
  - A comment that needs a third line means the code under it changes. When in doubt, rename or restructure.
- **`clippy::pedantic` and `clippy::nursery` are denied, and `unsafe_code` is forbidden.** No line is added to the four workspace allows ([toolchain.md](agent-docs/toolchain.md)); `#[allow]` is not used, and a lint restructuring cannot satisfy takes `#[expect(lint, reason = "…")]` on the one item it concerns.
- **Imports and formatting are `cargo fmt --all`'s** ([toolchain.md](agent-docs/toolchain.md)), never done by hand.
- **Errors are values.** Each module has its own `thiserror` enum, and distinct failures get distinct variants, because the person fixes them differently. `unwrap`, `expect` and `panic!` are for tests.
- **Help text for a binary's command line is `#[doc = "…"]` on the `clap` struct and its fields.**
- **User-facing text is in sentence case and names no library, crate or file format a person never works with.**

## Testing

- **Red, then green.** A test fails for the right reason before the code makes it pass, and no test is trivial.
- **A change to a parser, the layout or the launch arguments carries a test that fails before it and passes after.**
- **Names are sentences about behaviour**: `a_profile_missing_from_the_order_list_sorts_last`, never `test_order`. One subject per test.
- **No operating system is injected.** Code for one system is `cfg(target_os)` code, its tests run on that system, and CI's three machines are where each set runs.
- **No mocking framework.** Dependencies are the traits `platform` implements, with handwritten fakes, a fixed clock and a temporary directory.
- **Tests never touch a real browser directory or the launcher's own directory, and never start a browser.** A launch is tested against a stand-in executable that records its arguments.
- **Fixtures hold invented names and addresses, and every field off its default**, so a parser reading the wrong field disagrees in every field.
- **Expected values are written out in the test**, never derived from the code under test. A pure function with an invariant (a round trip, an order, a bound) is tested as a property with `proptest`.

## Commits

- Conventional commits (`feat:`, `fix:`, `refactor:`, `test:`, `docs:`, `build:`, `chore:`), scoped where it helps: `feat(firefox):`.
- Subject in the imperative, under 72 characters; the body says why when the diff does not.
- Branch from `main` as `feat/<short-name>` or `fix/<short-name>`.
- The five checks pass before a commit is offered. Commit or push only when asked.

## Domain docs

| Doc                                     | Domain                                                                                  |
| --------------------------------------- | --------------------------------------------------------------------------------------- |
| [toolchain.md](agent-docs/toolchain.md) | the nightly, lint allows, the `gpui-kit` pin and what a move forces, `deny.toml`, CI    |
| [browsers.md](agent-docs/browsers.md)   | the table, data folders by install kind, finding browsers on each system, the gaps      |
| [chromium.md](agent-docs/chromium.md)   | `Local State`, the profile key, pictures and marks                                      |
| [firefox.md](agent-docs/firefox.md)     | `profiles.ini`, profile group databases and the copy rule                               |
| [catalog.md](agent-docs/catalog.md)     | sources, a folder read once, failures as values, the profile id, search and name order  |
| [store.md](agent-docs/store.md)         | the one database, the open rule, version and migrations, edits, records, reconciling    |
| [session.md](agent-docs/session.md)     | refresh, edits and launches through the session, the view                               |
| [launch.md](agent-docs/launch.md)       | the argument list, the link type, the system's path limits, the detached start          |
| [instance.md](agent-docs/instance.md)   | the single-instance claim, requests, closing, links arriving                            |
| [cli.md](agent-docs/cli.md)             | `blauncher`: references, what a command reads and writes and in what order, JSON, limits |
| [window.md](agent-docs/window.md)       | the app's modules, UI library traps, the views, geometry, running the launcher off-screen |
| [packaging.md](agent-docs/packaging.md) | formats, registration and identifiers, Linux dependencies, icons, the release workflow  |
| [profiling.md](agent-docs/profiling.md) | the profiling build, the Docker pass on made-up machines, the profilers, the size tools  |

### Writing AGENTS.md and agent-docs

- **AGENTS.md holds what any session may need; the docs hold what the code cannot say** (the why, flows across files, traps, limits, what is unconfirmed or checked by CI only), never a line-by-line description.
- **Point to code by exact path and symbol** (`crates/core/src/store.rs` → `open_database`), and never copy what the code lists (table entries, enum variants, package lists, registry keys).
- **Each fact has one home**; other docs link to it.
- **One rule per bullet, the rule first and in bold, mechanism in sub-bullets; every line under 350 characters.** Every doc has a title, a scope paragraph naming what it covers, what its paths are relative to and the related docs, then `## Code map`, `## Rules`, `## How it works` and `## Deliberate limits`, leaving out an empty one.
- **The voice rules apply to this file, `agent-docs/`, `README.md` and every `NOTE:`.**
  - Present state, with no changelog framing: no "now", "previously", "used to", "no longer", "moved to". History lives in git; removed material is deleted.
  - A decision and its reason are stated once, and facts positively, with no hedging of a factual claim; a negative only guards a real trap or invariant.
- **A change that makes a line of this file, a doc or the status in `README.md` wrong updates it in the same change.**
