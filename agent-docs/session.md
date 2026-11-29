# Session and view

The session, the one owner of what a running launcher shows, changes and records; the view that turns its profiles into the pinned section and the list, or the matches of a query; and the selection and keys over that view. Paths are relative to the repository root.
The catalog it reads is in [catalog.md](catalog.md), the store it edits in [store.md](store.md), the window that holds it in [window.md](window.md); see also [AGENTS.md](../AGENTS.md).

## Code map

| Concern           | Where                                                                                                                                      |
| ----------------- | ------------------------------------------------------------------------------------------------------------------------------------------ |
| Session           | `crates/core/src/session.rs` → `Session`, `Session::name_profile`, `Session::edit_layout_all`, `Session::edit_settings_all`, `Session::sources`, `Session::found_folders`, `Launched`, `Shown`, `Browser`, `RefreshFailure`, `SessionError`, `browsers`, `described`, `named` |
| Reading           | `crates/core/src/session/reading.rs` → `Read`, `Answered`, `Ticket`, `Waiting`, `Shelf`; `crates/app/src/main.rs` → `answering`             |
| Adding by hand    | `crates/core/src/session/adding.rs` → `Session::check_added`, `Check`, `Checked`, `Session::add_checked`, `Adding`, `Session::check_change`, `BrowserChange`, `Changing`, `Session::change_browser`; `crates/core/src/settings/edit.rs` → `checked_browser`, `CheckedBrowser`, `Settings::with_checked` |
| View              | `crates/core/src/session/view.rs` → `view`, `View`, `Filter`                                                                               |
| Selection         | `crates/core/src/session/selection.rs` → `default_selection`, `kept`, `moved`, `Step`, `numbered`, `NUMBERED`, `arriving`, `Arriving`       |
| Arriving links    | `crates/core/src/session/arrival.rs` → `Session::receive`, `Session::deliver`, `Session::arrive`, `Opening` ([instance.md](instance.md)) |
| Capability traits | `crates/core/src/locate.rs` → `Directories`; `crates/core/src/installed.rs` → `InstalledBrowsers`; `crates/core/src/launch.rs` → `Starter`, with `crates/core/src/limits.rs` → `SystemLimits` |
| System wiring     | `crates/platform/src/lib.rs` → `directories`, `installed_browsers`, `starter`; `crates/app/src/picker.rs` → `SystemSession`                |
| Tests             | `crates/core/src/session/tests.rs`, `crates/core/src/session/view/tests.rs`, `crates/core/src/session/selection/tests.rs`                  |

## Rules

- **The session owns the store, the catalog's profiles, the browsers found, the failures of the last refresh and the folders read whole**, over the three capability traits `core` names and `platform` implements.
  - It is synchronous and generic over the traits, so its tests run on handwritten fakes and temporary folders.
- **Opening the session opens the store and reads nothing** (`Session::open`, or `Session::open_reading` for a store opened read-only until its first edit, [store.md](store.md)); starting it also refreshes, every folder read in place (`Session::start`, `Session::refresh`), which the tests and `blauncher` use.
- **The window's session reads each browser as a task of its own on the UI library's background executor, so a browser whose folder is slow or not connected holds back no frame** (`Session::reread`, `Session::reads`, `answering` in `app`).
  - `core` holds no thread, queue or waker for reading: a `Read` is plain work, and the window runs it and hands its answer back through `Session::take`.
  - Finding the browsers touches no browser's folder: it takes the system's registrations (`InstalledBrowsers::registrations`) and sorts them into browsers (`installed::found`), without the family of an unlisted one or whether a data folder is there.
  - Everything the window's session touches in one browser's folders is that browser's own read (`Wanted::read`): which of its data folders are there (`sources`, through `Directories::data_dirs`), the family of an unlisted one (`family_of`) or one added by hand (`added_source`), and its profiles.
  - `reread` asks for the browsers to be found unless they already are being (`finding`), and asks again at once for each browser found before that is not being read, so a slow listing holds back no re-read.
  - When the browsers are found, each found browser and each one added by hand is one shelf, and each shelf not already being read is asked for (`shelve`).
  - A `Read` carries its work and a `Ticket`; the window runs each as a background task, and `Session::take` accepts an answer only while its ticket is the one waited for, so an answer a later refresh replaced changes nothing.
  - A browser still being read is not asked for again: a folder on a drive that never answers holds one of the executor's threads, not one per activation.
  - The tasks hold the installed browsers and the directories through an `Arc`, so they are `Send` and `Sync`.
- **What is shown is gathered from the shelves' answers in shelf order, after every answer** (`gather`): a shelf being read again keeps its earlier answer until the new one arrives, and a shelf never answered shows nothing.
  - A folder that an earlier answer already holds, by its canonical path, counts once, as in [catalog.md](catalog.md); until the earlier browser answers, the later one shows its profiles.
  - An unlisted browser joins `browsers()` once its read finds its family.
  - `still_reading` lists the shelves waiting for an answer, with the browser, the ticket and whether an earlier answer shows; `finding` tells the browsers being found and whether they were found before; `nothing_answered` says no shelf has an answer yet.
  - `position` gives a profile's place among the profiles shown, kept with them, so the grid carries a tile's place rather than looking for it.
  - `sources` gives the source of each folder shown, each counted once, which `blauncher` names browsers and profiles from ([cli.md](cli.md)).
  - `found_folders` finds the browsers anew and gives each data folder of a browser found, counted once, opening no profile list ([cli.md](cli.md)): a listed browser's through `Directories::data_dirs`.
  - An unlisted browser's is the first of its candidate folders holding a file named as a profile list (`LOCAL_STATE_FILE`, `PROFILES_INI_FILE`), checked for being there and never opened.
- **A refresh writes nothing.** It reconciles the layout in memory after every answer and reports whether what is shown changed (`Shown`); a folder not yet answered is not read whole, so reconciling keeps its keys ([store.md](store.md)).
- **Reading the store again takes what the database holds now** (`Session::read_store_again`, `Store::read_again`), for a database another program has written: it names the profiles and reconciles as after an answer, keeps the rules that reconciling dropped once each, and writes nothing.
  - When the browsers added by hand changed, each new one is asked for as after an edit that adds one, and a removed one's profiles leave.
  - It reports `Shown::Changed` when the layout, the settings or the store's failure differ from before.
- **A data folder holding a key another program wrote for a profile the catalog lacks is not read whole until it is read again** (`unsettle_unseen`, `unsettled`), so no edit drops that key before the browser's own list has been read after it ([store.md](store.md)).
  - After every layout edit and every reading of the store, the profiles the store has not read before and the catalog lacks mark their folders with the next ticket; only an answer with that ticket or a later one, holding the folder, clears the mark (`Session::take`), so a read already under way when the profile was learned of does not.
  - Reading the store again asks for every browser not being read while any marked folder belongs to a browser that is not being read (`unsettled_idle`), whether the mark is new or an edit made it earlier; a browser already being read keeps its folder marked until a later read answers.
  - What is shown is the profiles, the browsers and the text of each failure (`described`), so a failure that keeps its wording is no change, and another icon for a browser is one.
- **Every change goes through the session, and a refused change leaves it as it was.**
  - A layout edit is checked against the current catalog and the folders read whole.
  - Several layout edits, or several settings edits, given together are one edit (`edit_layout_all`, `edit_settings_all`): all are made in one write transaction, or none when one is refused; a browser added among settings edits is checked as one added alone.
  - A settings edit that changes the browsers added by hand asks at once for each folder never read and not being read, leaving the reads for the caller to take.
  - A folder added by hand is refused when it is, by its real location, the data folder of a browser found, also while that browser's first read is out; before the browsers are first found, the check finds them itself.
- **Adding a browser by hand is two steps: a check that reads the disk, and an addition that reads nothing and writes the launcher's database** (`Session::check_added`, `Check::run`, `Session::add_checked`), so the window runs the check as a background task.
  - The check reads the program, the data folder, the icon, the real location of each folder it compares and, before the browsers are first found, the system's registrations.
  - The check holds copies of what it needs: the system's limits applied to the paths, the browsers found and the folders each answered, whether the database opened, and the browsers added by hand; its refusals come in the order `edit_settings` gives them.
  - The addition refuses what the check refused; when the browsers added by hand changed while the check ran, it adds nothing and gives a new check instead (`Adding::Again`).
  - `edit_settings` adding a browser runs the same check in place.
  - A settings edit naming a path is checked against the system's limits first, through the starter (`path_fits`, `SessionError::Path`, [launch.md](launch.md)).
- **Changing a browser added by hand is a check, then one edit** (`Session::check_change`, `Changing`, `Session::change_browser`), which `blauncher` runs in place ([cli.md](cli.md)).
  - The check makes the addition's checks on what is given, in the same order, with the browser itself left out of the folders compared, and reads the new data folder's profiles when the folder changes, for the `Move` it gives back.
  - The edit writes the browser's change, and with a move what becomes of its profiles' keys, in one write transaction ([store.md](store.md)); a browser another program removed meanwhile is refused and nothing is written.
- **Each profile the session shows carries its name of its own, set from the layout after every answer and every layout edit** (`named`, `Profile::local_name`), so everything that names a profile uses `Profile::shown_name` and `Profile::name` stays the browser's.
  - Before that, a name equal to the browser's own name for the profile is dropped (`show_names`, [store.md](store.md)), so no profile keeps a name of its own that names the same thing twice.
  - `Session::name_profile` takes the typed text for a profile the catalog holds and hands the browser's name to `Layout::naming` ([store.md](store.md)).
- **A launch names a profile by id**, and an id the catalog does not hold is refused (`SessionError::NoSuchProfile`); the profile's own command and arguments do the rest ([launch.md](launch.md)).
- **A start that succeeded is recorded; one that failed records nothing** (`Session::launch`): the caller passes the time and whether "always use this profile" was chosen, and nothing in `core` reads a clock.
  - A link opened by its site's rule is started without a record (`Session::deliver`, [instance.md](instance.md)), so the uses, the order by last use and the profile last used for a site count only what the person opened from the window or `blauncher`.
  - The record is one layout edit, `Edit::RecordLaunch`, under the store's rules ([store.md](store.md)).
  - A record that is refused or fails does not undo the start: the launch succeeds and carries the reason (`Launched::unrecorded`), which the window shows as a card ([window.md](window.md)).
  - With a database that failed to open, a launch starts the browser and records nothing, and that is no failure of the launch.
- **What is recorded is read from the layout**: the uses (`Layout::uses`), the rules (`Layout::rules`, `rule_for`) and the profile last used for a host (`last_opened_for`); with a database that failed to open they are empty.
- **The session keeps the rules each refresh's reconciling dropped**, in memory, so an arriving link for such a site finds its rule unusable rather than being asked about as if it had no rule (`Session::arriving`, [instance.md](instance.md)); removing the rule for that link forgets it (`forget_rule`).
- **Each delete through the session gives back the value that restores it, and keeping or dropping it is the caller's choice**.
  - A folder (`Session::delete_folder`, restored by `Edit::RestoreFolder`), a site rule (`Session::remove_rule`, `Edit::RestoreRule`), a browser added by hand (`Session::remove_browser`, `SettingsEdit::RestoreBrowser`) and a name of its own (`Session::name_profile`, `Edit::RestoreName`).
  - Removing or restoring a browser added by hand changes the shelves at once, so its profiles leave at once and come back when its folder answers.
  - The session remembers, in memory, the order of each kind as it stood before every removal, and each removal record carries it, so Undos taken in any order restore the original order ([store.md](store.md)).
- **`browsers()` lists every installation found and every browser added by hand, without repeats**, the latter with no family when its folder cannot be read, so the window tells "no browser found" from "no profile".
  - A repeat is a name and family listed before, and the first one's icon is kept.
- **The view is a pure function of the profiles, the layout, the query, the filter and the list's order** (`view`, `SortBy`), so the same inputs give the same view; the folder filter restricts the profiles before anything else.
  - With a blank query it is two zones (`View::Zones`): the pinned section, every pinned profile in pin order and nothing else; and the list, every profile not pinned, in the order the settings choose ([store.md](store.md)).
  - `SortBy::Name` orders the list by the names shown ([catalog.md](catalog.md)); `SortBy::RecentlyUsed` puts the profiles the launcher opened first, newest first by `Layout::uses`, ties and the profiles never opened after them in name order.
  - No profile is in both zones; with no pin there is no pinned section, and the section takes as many rows as its pins need.
  - With a query it is the matches alone, best first, each with the ranges of its name to emphasise (`View::Matches`, [catalog.md](catalog.md)).
- **The selection is a profile, never a position**, so a refresh, a pin or a new query that still shows it leaves it in place.
  - The default (`default_selection`): with a pending link, the profile last used for its host ([store.md](store.md)) when it is shown; else the first pin, else the first of the list; with a query, the first match, link or not.
  - After what is shown changes, the selection stays on its profile while that is shown and otherwise goes to the default (`kept`).
- **Arrow keys move the selection over rows** (`moved`): the pinned section, the list and the matches each fill rows of the window's column count, the list starting on a row of its own.
  - Right at the end of a row goes to the start of the next, and left at the start to the end of the previous; up and down keep the column, or land on the last item of a shorter row; a move off an edge leaves the selection where it is.
- **The numbers 1 to `NUMBERED` name the first pins, in pin order, wherever they are drawn** (`numbered`): nothing in the list and nothing among the matches is numbered, so a query numbers nothing ([window.md](window.md)).
- **Enter opens the selected profile.**

## How it works

- **The window's reads start before the window opens, again on each activation after the first, when a link arrives at the open window, and when a browser is added or removed by hand** ([window.md](window.md), [instance.md](instance.md)).
  - `awaits` says a link's rule waits for a read: the browsers are being found, the browser whose earlier answer holds the rule's folder is being read, or the rule's profile is not shown and a browser never answered is being read; `arriving` then gives `Arriving::Unusable`, since `deliver` is called once the wait is over.
  - `receive` is the wait for a start with a link: it asks for every read only when the link's site has a rule, hands the reads to the caller's function and takes each answer until the rule no longer waits or the function says the time is up, then delivers.
  - `main` takes every answer already in before the window opens, so a quick read draws in the first frame.
