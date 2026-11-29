# Command line

`blauncher`, the second program: how it reaches the launcher's database, the reference that names a browser and a profile on every system, what a writing command does and in what order, the shape of its output and its JSON, its exit status, and what it leaves out. Paths are relative to the repository root.
The database it shares with the window is in [store.md](store.md), the session it edits through in [session.md](session.md), telling the window of a change in [instance.md](instance.md), the sources a reference comes from in [catalog.md](catalog.md), each package's copy in [packaging.md](packaging.md); see also [AGENTS.md](../AGENTS.md).

## Code map

| Concern           | Where                                                                                                                                                   |
| ----------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Command line      | `crates/cli/src/arguments.rs` → `Arguments`, `Noun`, `ProfileEdit`, `BrowserEdit`, `StoredChoice`, `IconVerb`, `SettingsArgs`, `Key`, `choice`, `ChoiceError` |
| Running a command | `crates/cli/src/run.rs` → `run`, `System`, `Refusal`, `Done`, `reads_profiles`, `added_id`, `edit_browser`; `crates/cli/src/main.rs` → `main`             |
| Asking            | `crates/cli/src/ask.rs` → `Terminal`, `question`, `answer`, `asked`; `crates/core/src/layout/moving.rs` → `Move`, `Count`, `Item`, `Stored`               |
| Changing a browser | `crates/core/src/session/adding.rs` → `Session::check_change`, `Session::change_browser`; `crates/core/src/settings/edit.rs` → `checked_change`, `Settings::with_change`; `crates/core/src/store.rs` → `Store::move_browser` |
| Output            | `crates/cli/src/show.rs` → `Shown`, `Table`, `profile_rows`, `folder_rows`, `rule_rows`, `browser_rows`, `settings_shown`                               |
| References        | `crates/core/src/reference.rs` → `named`, `Named`, `BrowserFolder`, `browser_named`, `profile_named`, `profile_reference`, `profile_key`, `added_reference`, `added_browser`, `ReferenceError` |
| Where a folder is from | `crates/core/src/catalog/source.rs` → `Origin`, `sandbox_of`, `place_of`; `crates/core/src/session.rs` → `Session::sources`, `Session::found_folders` |
| Edits made whole  | `crates/core/src/session.rs` → `Session::edit_layout_all`, `Session::edit_settings_all`; `crates/core/src/layout/edit.rs` → `Edit::Name`                |
| Sites and folders | `crates/core/src/launch/link.rs` → `Host::from_str`, `HostError`; `crates/core/src/layout/model.rs` → `Layout::folder_named`                           |
| Tests             | `crates/core/src/reference/tests.rs`, `crates/cli/src/run/tests.rs`, `crates/cli/src/arguments/tests.rs`, `crates/cli/src/show/tests.rs`, `crates/cli/src/ask/tests.rs`, `crates/core/src/layout/moving/tests.rs`, `crates/cli/tests/blauncher.rs` |

## Rules

- **`blauncher` always works on the database itself, through the same `Session` and `Store` the window uses, in the same sharing mode** ([store.md](store.md)).
  - It never looks for a running launcher to decide what to do, never takes the single-instance claim and never opens a window.
  - It first keeps the launcher's folder private as a claim would (`keep_launcher_dir_private`), so a first run of `blauncher` leaves the folder and the database as private as the window leaves them.
- **A database the store refuses is refused with that failure, status 1, by every command** (`Refusal::Database`): one a newer launcher wrote, one that fails its check, one held by a program that does not share it.
  - The file is left as it was, as the store's open rule keeps it ([store.md](store.md)).
- **A browser's reference names exactly one data folder, never a family, and is formed from the folder's `Origin`, which each source carries** (`named`).
  - A folder of the table: the table's id (`chrome`) when that browser has one data folder on the machine; the id and the install kind (`chrome.native`, `chrome.flatpak`, `chrome.snap`) when it has several; with the folder's place in the table's list for that kind (`librewolf.native.2`) when one kind has several.
  - The longer forms are always taken, so a script can name `chrome.native.1` whatever else is installed; the shortest one that is unique is printed.
  - A short form standing for several folders is refused naming the reference of each (`ReferenceError::SeveralBrowsers`): `chrome` with native and Flatpak Chrome present names `chrome.native` and `chrome.flatpak`.
  - A browser added by hand is `added.<id>`, its id in the database written without leading zeros, which never changes while it is kept; it is the one form taken everywhere a browser is named.
  - An unlisted browser is its name in lower case, every run of other characters a dash (`thornbury-browser`); one sharing that word with another unlisted browser, a table id or `added` is numbered (`osprey-2`, `osprey-3`) in the order the browsers are found, each number skipping a word another browser already holds.
- **Every reference printed is unique on the machine and finds what it was printed for in every command that reads the browsers** (`named`), which a property test holds over made-up sets of browsers and profiles (`crates/core/src/reference/tests.rs`).
  - `browser edit`, `browser icon` and `browser remove` name browsers from `Session::found_folders`, which opens no profile list: an unlisted browser counts as found where its profile list file is there, unread ([session.md](session.md)).
  - So an unlisted browser whose profile list `browser list` cannot read is refused there as found, and unlisted browsers sharing a word can be numbered there otherwise than `browser list` numbers them, so `osprey` that `browser list` prints can name no browser there.
  - A data folder two installations read counts once, as in the catalog ([catalog.md](catalog.md)), so it has one reference.
  - Case is ignored.
- **The kind and the place come from the table, not from what exists**, so a reference stays the same when another kind or folder appears or goes.
  - The kind is the sandbox of the Linux package whose desktop id found the installation, else native (`sandbox_of`); macOS and Windows installations are native.
  - The place is the position, in the table's Linux list for that kind, of the location whose relative path ends the folder (`place_of`), else the folder's position among those found.
- **A profile's reference is `browser/profile`; the profile part is the browser's own key, or a name unique in that browser** (`profile_named`).
  - The key is the Chromium profile key, or the Firefox profile's folder relative to the data folder when it lies inside it (`profile_key`), its full path otherwise; the full path is also taken.
  - Within the browser, a key typed exactly wins; else the keys equal ignoring case; else the profiles whose name of their own or whose browser's name equals the text ignoring case.
  - The text splits at its first `/`; when the part before names no browser, the whole text is a bare name, so a name holding a slash still matches.
  - A bare name, with no browser part, is taken only when exactly one profile on the whole machine has it as its key or one of its names.
  - No match is refused (`ReferenceError::NoProfile`); several are refused naming the reference of each (`SeveralProfiles`). Both end with status 1.
- **`<folder>` is a folder's name, ignoring case and the spaces around it** (`Layout::folder_named`).
- **`<site>` is a host alone, and a site written with anything else is refused by the command line** (`Host::from_str`): a scheme, a path, a user, a space, or any port, the default one included.
  - A rule holds for every port of its host, as a link's host carries no port ([launch.md](launch.md)), so a port written would read as a rule for that port alone, which does not exist.
  - An address in brackets (`[2001:db8::7]`) is a host; a site in another script is kept as its link would carry it.
- **A command that writes or names a profile, prints profiles or what was read from each browser, or gives a browser a data folder reads every browser first; the others read no profile** (`reads_profiles`).
  - Reading first is `Session::start`, every folder read in place, because a key is written only for a profile in the catalog ([AGENTS.md](../AGENTS.md) invariants): `profile list`, `open` and `edit`, `rule set`, `rule list`, `folder list`, `browser list`, `browser add` and `browser edit --data-dir`.
  - `browser add` and `browser edit --data-dir` check the folder against every browser's, and `browser edit --data-dir` also reads the new folder's profiles for what it carries over.
  - `settings`, `folder add`, `edit` and `remove`, `rule remove`, `browser icon`, `browser remove` and `browser edit` without `--data-dir` open the session without reading (`Session::open`), so they write no profile key and reconciling drops none.
  - Of these, only the browser commands given a name other than `added.<id>` touch a browser's folders, and open no profile list: they list the browsers found and which data folders are there (`Session::found_folders`), so a found browser is refused by its own reference.
- **Every writing command makes its change as one edit, and then calls `tell_changed`** (`run`).
  - A command naming several changes makes them as one edit, in one write transaction (`Session::edit_layout_all`, `Session::edit_settings_all`, `Store::edit_layout_all`), so `profile edit --name … --pin --folder …` or `settings --set` with several keys takes effect whole or not at all.
  - A name of one's own is `Edit::Name`, which carries the browser's own name for the profile so a name equal to it is dropped as the window drops it ([store.md](store.md)).
  - `tell_changed` runs after every writing command that succeeded, also one whose change was no change, and does nothing when no window holds the claim ([instance.md](instance.md)).
  - A read command writes nothing to the database and tells nobody.
- **`profile open` starts the browser through `Session::launch`, the window's own path** ([launch.md](launch.md)): the profile's arguments, a private window with `--private`, the link of `--url`, the use recorded with the time of the run.
  - `--url` takes only what parses as a `Link`, and the command line refuses anything else; "always use this profile" is never set from here.
  - A start that succeeded and whose use was not kept ends with status 0 and the reason on standard error, as the window shows it as a card.
- **`browser edit`, `browser icon set`, `browser icon remove` and `browser remove` take only a browser added by hand**, by `added.<id>` or by the reference `browser list` prints; a browser the launcher finds is refused (`Refusal::FoundBrowser`).
  - `browser icon set` gives the browser the picture at `--path`, made absolute against the current folder; `browser icon remove` shows it without a picture of its own.
- **`browser edit` changes only what it is given of `--program`, `--data-dir` and `--icon`, with the checks `browser add` makes, and keeps the browser's id, so its reference, and its place** (`Session::check_change`).
  - Each path is made absolute first; the browser's name follows its program, as `browser add` names it; the browser itself is left out of the folders a new data folder is compared with.
- **When `--data-dir` moves a browser whose profiles have things kept, `--stored carry` moves each item to the profile with the same key in the new folder and drops the rest, and `--stored drop` drops them all** (`Move::applied`).
  - The items are every pin, name of one's own, filing, site rule, count of uses and profile last used for a site keyed by the old folder; a new profile that already has an item of that kind keeps it, and the one carried to it is dropped.
  - A carried key names a profile of the new folder's read, which is the catalog the move is checked against ([AGENTS.md](../AGENTS.md) invariants).
  - The browser's change and the items' fate are one write transaction (`Store::move_browser`, [store.md](store.md)), so the command takes effect whole or not at all.
- **Without `--stored`, the command asks before it writes when standard input is a terminal (`IsTerminal`), and is refused naming `--stored` when it is not** (`Refusal::StoredUnsaid`, status 1, nothing changed).
  - The question, on standard error, gives each kind kept with how many have the same profile in the new folder, then how many can be carried over and how many are lost either way (`question`, `Move::counts`).
  - `yes` or `y` carries them over and `no` or `n` drops them all, in any case; another answer asks again; the end of input changes nothing and ends with status 1 (`Refusal::Unanswered`).
  - Nothing is asked, and `--stored` decides nothing, when the data folder given is the one the browser has or nothing is kept for its profiles.
  - `browser add` makes each path absolute against the current folder first, prints the new browser's reference, and goes through the same check as the window's form ([session.md](session.md)).
- **Output goes to standard output and refusals to standard error.**
  - The lists and `settings --get` print aligned columns, each as wide as its widest cell in characters, with a header for the lists, nothing for an empty list, and the value alone for `settings --get <key>`.
  - `profile list` and `browser list` print each browser whose profiles could not be read on standard error, and still list the rest.
  - A refusal prints its message and then each cause on a line of its own, the chain the window shows ([session.md](session.md) → `described`).
- **`--json` prints the lists and `settings --get` as one JSON value, indented; its keys are a promise, and a key is only ever added.**
  - `profile list`: an array of objects with `reference`, `browser` (the browser's reference), `key`, `name` (the name shown), `own_name` and `browsers_name`, `account`, `folder` (its name), `pinned`, `managed` and `uses`, the launcher's count of starts.
  - `folder list`: `name`, `icon` (the icon's name) and `profiles`, the references of the catalog's profiles filed in it.
  - `rule list`: `site`, as its letters read, `profile` (a reference, or `null` when the catalog lacks the profile), and the kept `data_dir` and `key`.
  - `browser list`: `reference`, `name`, `family` (`chromium`, `firefox`, or `null` for a browser added by hand whose folder cannot be read), `data_dir`, `program`, `added` and `icon`, the path of a hand-added browser's picture.
  - `settings --get`: an object from each setting's key (`theme`, `spacing`, `sort-by`, `close-after-open`, `work-mark`) to its value as the command line takes it.
- **The exit status is 0 for done, 1 for a refusal, with the message the error carries, and 2 for a command line `clap` rejects**, which covers an unknown setting or value, a link that is not a web address, a site that is not a host, an unknown folder icon and an edit naming no change.
- **On Windows `blauncher.exe` is a console program**: `crates/cli/src/main.rs` carries no `windows_subsystem` attribute.

## How it works

- **One command is one session**: `run` keeps the folder private, opens or starts the session, refuses a failed store, runs the command against the session's catalog and layout, and tells the window when the command wrote.
  - The references are formed from `Session::sources`, the data folders shown, each counted once, with the source that named it first; a hand-added browser whose folder cannot be read has no source and `browser list` lists it from the settings.
  - `browser edit`, `browser icon` and `browser remove` form them from `Session::found_folders` instead, with the difference for an unlisted browser given under the rule on references printed.
- **The tests run the commands in process against handwritten fakes of the three traits and folders made in a temporary directory** (`crates/cli/src/run/tests.rs`), and the built program against a home made for the test with a stand-in browser that records its arguments (`crates/cli/tests/blauncher.rs`, Linux only).

## Deliberate limits

- **Left out on purpose: undo, the window's geometry, and opening a link by its site rule.** A removal through `blauncher` is final; the record a removal gives back is dropped.
- **A read command opens the database as the window does, which creates it when it is missing**; it writes no edit.
- **A command that reads no profile reconciles nothing**: a key of a profile gone from its browser stays in the database until a command that reads writes, and `rule remove` removes a rule whose profile is gone rather than finding it already dropped.
- **`browser add --icon`, `browser edit --icon` and `browser icon set` check a picture's signature only**; the window also decodes it ([browsers.md](browsers.md)).
- **A reference can change when the browsers on the machine change**: the short form `chrome` becomes `chrome.native` once a second kind of Chrome is installed, and an unlisted browser's number follows the order browsers are found; the longest forms of a table browser and `added.<id>` do not change.
- **The macOS and Windows builds of `blauncher` are compiled and tested only by CI**, and the end-to-end test of the built program runs on Linux only, since the other systems' folders are not set by the environment.
