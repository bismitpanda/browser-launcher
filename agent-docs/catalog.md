# Catalog

The one list of every profile of every browser found: the sources it is read from, a folder read once, failures kept as values, the folders read whole, the profile id, search with its ranking and emphasis, the folding of case and accents, and the name order. Paths are relative to the repository root.
Where the sources come from is in [browsers.md](browsers.md), what each family's reader returns in [chromium.md](chromium.md) and [firefox.md](firefox.md), how the session refreshes and views it in [session.md](session.md); see also [AGENTS.md](../AGENTS.md).

## Code map

| Concern  | Where                                                                                                                  |
| -------- | ---------------------------------------------------------------------------------------------------------------------- |
| Sources  | `crates/core/src/catalog/source.rs` → `Source`, `Origin`, `sources`; `crates/core/src/settings/sources.rs` → `added_source` |
| Reading  | `crates/core/src/catalog/read.rs` → `read_folder`, `FolderRead`, `CatalogError`                                        |
| Profiles | `crates/core/src/catalog/profile.rs` → `Profile`, `Profile::shown_name`, `ProfileId`, `cut_name`, `LONGEST_NAME`; the picture each carries is `crates/core/src/picture.rs` → `Picture` |
| Search   | `crates/core/src/catalog/search.rs` → `search`, `Found`                                                                |
| Folding  | `crates/core/src/catalog/fold.rs` → `fold`                                                                             |
| Sort     | `crates/core/src/catalog/sort.rs` → `sort_by_name`                                                                     |
| Tests    | `crates/core/tests/catalog.rs`, `crates/core/tests/catalog_sources.rs`, `crates/core/tests/catalog_search_and_sort.rs` |

## Rules

- **The catalog is read from sources, and a source is a browser name, a family, launch arguments, a command, one data folder, the browser's icon and where the folder comes from** (`Source`), so a browser from anywhere joins it without a change.
  - `sources` gives each installation one source per data folder of its install kind; `added_source` gives each browser added by hand one, reading its folder for its family.
  - Where the folder comes from (`Origin`) is a table entry with its install kind and the folder's place in the table's list, an unlisted registration, or a browser added by hand with its id; it names the folder in `blauncher`'s references ([cli.md](cli.md)) and reaches no argument list.
- **A data folder is read once: the first source that names it lists its profiles, and they start with that source's command.**
  - One folder is read by `read_folder`, as a background task of its own in the window, and the session gathers the answers in source order, a folder named again counting once for the first source that names it ([session.md](session.md)).
  - A folder is identified by where it is, its canonical path (`folder_identity` in `crates/core/src/directory.rs`), so a link to it or a path through `..` names the same folder; a path that cannot be resolved stands for itself.
  - The profile id keeps the path as its source spells it.
- **A profile's id is its data folder and its selector** (`ProfileId`): the Chromium profile key, or the Firefox profile's folder.
  - It is the key the database keeps ([store.md](store.md)) and the id a launch names; a selector listed twice in one folder is listed once.
- **A profile carries everything its start needs**: the browser's name, its family, its launch arguments and its command ([launch.md](launch.md)).
- **A profile's name is cut at `LONGEST_NAME` characters as it is read** (`read_folder`, `cut_name`), the length Chrome's own name field takes, whichever family and file it came from.
  - Every cap counts Unicode code points, because one letter can carry any number of marks; the cut keeps the longest run of whole grapheme clusters that fits (`crates/core/src/limits.rs` → `characters`, `first_characters`), so it never splits a letter from its marks, and a cluster longer than the cap ends the name there.
- **A profile carries its source's icon, sharing the source's bytes rather than copying them** ([browsers.md](browsers.md)).
- **A source that cannot be read is a value, not an end**: it is kept as a `CatalogError` naming the browser and the folder, and the other sources are still read.
  - A folder that does not exist lists nothing and reports nothing.
  - A Firefox folder whose profile group cannot be read keeps its other profiles and reports the group; a profile skipped for its path is reported the same way ([firefox.md](firefox.md)).
- **`read_whole` holds each folder read without any failure, its profile groups included**; reconciling drops a key only under such a folder ([store.md](store.md)).
- **A search finds each typed word in one piece** (`search`): every white-space-separated word of the query must appear as one unbroken stretch in the name shown, the account, the account name, the browser's name or, for a profile with a name of its own, the browser's name for it.
  - `wor` and `ork` find "Work", and `wk` finds nothing: letters with a gap between them are not a match.
  - A word is found in one text at a time, never across two, by the standard library's own string search over the folded texts.
  - A word that folds to nothing, such as a lone accent, is found in every profile, at the start of its name, and changes neither the matches nor their order.
  - A query longer than `LONGEST_QUERY` code points as typed matches nothing (`words_to_match`); the bound counts the query before folding, the unit the search field stops at, so folding never refuses a query the field took.
- **Matches are listed best place first** (`search`, `Place`): each word takes the best of its places, the start of the name shown, the start of a later word of that name, anywhere else in it, and only in another text, counted 1 to 4.
  - A profile's rank is the sum over its words, the lowest first, ties in the name order; a blank query matches every profile and ranks none, which leaves the name order.
  - A word of the name starts at a character that follows one that is not a letter or a digit (`place_at`), so `lantern` starts a word in "Notes (Lanterns)" and `harbor` does not in "Bay2harbor".
- **Each match carries the byte ranges of its name to emphasise** (`Found::emphasis`): for each word found in the name, its stretch at its best place, the first where two tie, widened to whole grapheme clusters and merged where stretches touch, on the name as written, also where folding changed the text's length.
  - A word found only in another text emphasises nothing.
- **Case and accents are ignored by folding the query and every field** (`fold`): each letter is lower-cased, decomposed canonically through `unicode-normalization`, its marks from the Combining Diacritical Marks blocks dropped and a final `ς` made `σ`, so `uber` and `UBER` find `Überprüfung`, and Greek and Cyrillic accents fold the same way.
  - Every other mark is kept, because in Indic, Thai and Japanese scripts a mark is a letter: `が` does not find `かっこう`, nor `कि` find `काम`.
  - The standard library has no canonical decomposition, and a hand-kept table would cover Latin, Greek and Cyrillic only by listing hundreds of letters.
- **Profiles are ordered by the name shown, folded, ties broken by id** (`sort_by_name`), the one name ordering there is.
  - The name shown is the profile's name of its own where the person gave one ([store.md](store.md)), else the browser's; emphasis falls on the name shown.

## Deliberate limits

- **A letter with no canonical decomposition stays as it is** (`ß`, `ø`, `ł`, `æ`), so `strasse` does not find `Straße`.
- **A mark outside the diacritic blocks must be typed to match**, and a syllable that decomposes (Hangul, voiced kana) matches by its parts, so a typed part can find the syllable.
- **A profile's `last_used` is the browser's own record and orders nothing**; Firefox profiles carry none ([firefox.md](firefox.md)), and the launcher's own record of use is in [store.md](store.md).
