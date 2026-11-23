# Session and view

The session, the one owner of what a running launcher shows and changes, and the view that turns its profiles into the pinned band and the grid. Paths are relative to the repository root.
The catalog it reads is in [catalog.md](catalog.md), the store it edits in [store.md](store.md), the window that holds it in [window.md](window.md); see also [AGENTS.md](../AGENTS.md).

## Code map

| Concern           | Where                                                                                                                                      |
| ----------------- | ------------------------------------------------------------------------------------------------------------------------------------------ |
| Session           | `crates/core/src/session.rs` → `Session`, `Shown`, `Browser`, `RefreshFailure`, `SessionError`, `browsers`, `described`                    |
| View              | `crates/core/src/session/view.rs` → `view`, `View`, `Filter`                                                                               |
| Capability traits | `crates/core/src/locate.rs` → `Directories`; `crates/core/src/installed.rs` → `InstalledBrowsers`; `crates/core/src/launch.rs` → `Starter` |
| System wiring     | `crates/platform/src/lib.rs` → `directories`, `installed_browsers`, `starter`; `crates/app/src/picker.rs` → `SystemSession`                |
| Tests             | `crates/core/src/session/tests.rs`, `crates/core/src/session/view/tests.rs`                                                                |

## Rules

- **The session owns the store, the catalog's profiles, the browsers found, the failures of the last refresh and the folders read whole**, over the three capability traits `core` names and `platform` implements.
  - It is synchronous and generic over the traits, so its tests run on handwritten fakes and temporary folders.
- **Starting the session opens the store and refreshes** (`Session::start`).
- **A refresh writes nothing.** It lists the installations, turns them and the browsers added by hand into sources, reads the catalog, reconciles the layout in memory and reports whether what is shown changed (`Shown`).
  - What is shown is the profiles, the browsers and the text of each failure (`described`), so a failure that keeps its wording is no change, and another icon for a browser is one.
- **Every change goes through the session, and a refused change leaves it as it was.**
  - A layout edit is checked against the current catalog and the folders read whole.
  - A settings edit that changes the browsers added by hand refreshes at once.
- **A launch names a profile by id**, and an id the catalog does not hold is refused (`SessionError::NoSuchProfile`); the profile's own command and arguments do the rest ([launch.md](launch.md)).
- **`browsers()` lists every installation found and every browser added by hand, without repeats**, the latter with no family when its folder cannot be read, so the window tells "no browser found" from "no profile".
  - A repeat is a name and family listed before, and the first one's icon is kept.
- **The view is a pure function of the profiles, the layout, the query and the filter** (`view`): search, then the folder filter, then the layout's ordering, then the pinned profiles go to the band and the rest to the grid.
  - The band and the grid share the query, the filter and the ordering, and a pinned profile appears in the band only.

## How it works

- **A refresh happens at start, on the refresh button, on each activation of the window after the first, and when a browser is added or removed by hand** ([window.md](window.md)).
