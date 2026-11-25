# Session and view

The session, the one owner of what a running launcher shows, changes and records; the view that turns its profiles into the quick row and the rest, or the matches of a query; and the selection and keys over that view. Paths are relative to the repository root.
The catalog it reads is in [catalog.md](catalog.md), the store it edits in [store.md](store.md), the window that holds it in [window.md](window.md); see also [AGENTS.md](../AGENTS.md).

## Code map

| Concern           | Where                                                                                                                                      |
| ----------------- | ------------------------------------------------------------------------------------------------------------------------------------------ |
| Session           | `crates/core/src/session.rs` → `Session`, `Launched`, `Shown`, `Browser`, `RefreshFailure`, `SessionError`, `browsers`, `described`        |
| View              | `crates/core/src/session/view.rs` → `view`, `View`, `Filter`, `QUICK_ROW`                                                                  |
| Selection         | `crates/core/src/session/selection.rs` → `default_selection`, `kept`, `moved`, `Step`, `by_digit`, `arriving`, `Arriving`                  |
| Arriving links    | `crates/core/src/session/arrival.rs` → `Session::deliver`, `Session::arrive`, `Session::start_unasked`, `Opening` ([instance.md](instance.md)) |
| Capability traits | `crates/core/src/locate.rs` → `Directories`; `crates/core/src/installed.rs` → `InstalledBrowsers`; `crates/core/src/launch.rs` → `Starter`, with `crates/core/src/limits.rs` → `SystemLimits` |
| System wiring     | `crates/platform/src/lib.rs` → `directories`, `installed_browsers`, `starter`; `crates/app/src/picker.rs` → `SystemSession`                |
| Tests             | `crates/core/src/session/tests.rs`, `crates/core/src/session/view/tests.rs`, `crates/core/src/session/selection/tests.rs`                  |

## Rules

- **The session owns the store, the catalog's profiles, the browsers found, the failures of the last refresh and the folders read whole**, over the three capability traits `core` names and `platform` implements.
  - It is synchronous and generic over the traits, so its tests run on handwritten fakes and temporary folders.
- **Starting the session opens the store and refreshes** (`Session::start`).
- **A refresh writes nothing.** It lists the installations, turns them and the browsers added by hand into sources, reads the catalog, reconciles the layout in memory and reports whether what is shown changed (`Shown`).
  - What is shown is the profiles, the browsers and the text of each failure (`described`), so a failure that keeps its wording is no change, and another icon for a browser is one.
- **Every change goes through the session, and a refused change leaves it as it was.**
  - A layout edit is checked against the current catalog and the folders read whole.
  - A settings edit that changes the browsers added by hand refreshes at once.
  - A settings edit naming a path is checked against the system's limits first, through the starter (`path_fits`, `SessionError::Path`, [launch.md](launch.md)).
- **A launch names a profile by id**, and an id the catalog does not hold is refused (`SessionError::NoSuchProfile`); the profile's own command and arguments do the rest ([launch.md](launch.md)).
- **A start that succeeded is recorded; one that failed records nothing** (`Session::launch`): the caller passes the time and whether "always use this profile" was chosen, and nothing in `core` reads a clock.
  - The record is one layout edit, `Edit::RecordLaunch`, under the store's rules ([store.md](store.md)).
  - A record that is refused or fails does not undo the start: the launch succeeds and carries the reason (`Launched::unrecorded`), which the window shows as a card ([window.md](window.md)).
  - With a database that failed to open, a launch starts the browser and records nothing, and that is no failure of the launch.
- **What is recorded is read from the layout**: the uses (`Layout::uses`), the rules (`Layout::rules`, `rule_for`) and the profile last used for a host (`last_opened_for`); with a database that failed to open they are empty.
- **The session keeps the rules each refresh's reconciling dropped**, in memory, so an arriving link for such a site is told its profile is gone rather than asked as if it had no rule (`Session::arriving`, [instance.md](instance.md)).
- **Each delete through the session gives back the value that restores it, and keeping or dropping it is the caller's choice**: a folder (`Session::delete_folder`, restored by `Edit::RestoreFolder`), a site rule (`Session::remove_rule`, `Edit::RestoreRule`) and a browser added by hand (`Session::remove_browser`, `SettingsEdit::RestoreBrowser`).
  - Removing or restoring a browser added by hand refreshes at once, so its profiles leave and come back with it.
  - The session remembers, in memory, the order of each kind as it stood before every removal, and each removal record carries it, so Undos taken in any order restore the original order ([store.md](store.md)).
- **`browsers()` lists every installation found and every browser added by hand, without repeats**, the latter with no family when its folder cannot be read, so the window tells "no browser found" from "no profile".
  - A repeat is a name and family listed before, and the first one's icon is kept.
- **The view is a pure function of the profiles, the layout, the query and the filter** (`view`), so the same inputs give the same view; the folder filter restricts the profiles before anything else.
  - With a blank query it is two zones (`View::Zones`): the quick row, the pinned profiles in pin order and then the profiles the launcher opened most recently (`Layout::uses`, newest first, ties in name order), `QUICK_ROW` in all; and the rest, every other profile in name order ([catalog.md](catalog.md)).
  - No profile is in both zones; with no pin and no use there is no quick row, and a pin past `QUICK_ROW` is in the rest.
  - With a query it is the matches alone, best first, each with the ranges of its name to emphasise (`View::Matches`, [catalog.md](catalog.md)).
- **The selection is a profile, never a position**, so a refresh, a pin or a new query that still shows it leaves it in place.
  - The default (`default_selection`): with a pending link, the profile last used for its host ([store.md](store.md)) when it is shown; else the first of the quick row, else the first of the rest; with a query, the first match, link or not.
  - After what is shown changes, the selection stays on its profile while that is shown and otherwise goes to the default (`kept`).
- **Arrow keys move the selection over rows** (`moved`): the quick row is one row however wide, and the rest and the matches fill rows of the window's column count.
  - Right at the end of a row goes to the start of the next, and left at the start to the end of the previous; up and down keep the column, or land on the last item of a shorter row; a move off an edge leaves the selection where it is.
- **Digits 1 to `QUICK_ROW` name the quick row's profiles by position, and only while the query is blank** (`by_digit`); a digit past the row names nothing.
- **Enter opens the selected profile.**

## How it works

- **A refresh happens at start, on each activation of the window after the first, and when a browser is added or removed by hand** ([window.md](window.md)).
