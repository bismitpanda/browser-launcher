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
- **Search is fuzzy, through `frizbee`** (`search`): every white-space-separated word of the query must appear, its letters in order with gaps allowed, in the name shown, the account, the account name, the browser's name or, for a profile with a name of its own, the browser's name for it.
  - Typo tolerance is off (`max_typos(Some(0))`) because among thirty profiles a tolerated typo matches names that hold none of the typed letter, which reads as a wrong result; a typed letter no field holds matches nothing.
  - A word is matched against one field at a time, never across two.
  - A query longer than `LONGEST_QUERY` code points as typed, or with a word longer than every field of every profile, matches nothing and builds no matcher (`words_to_match`): `frizbee` allocates about 4 KB per byte of each word, so a pasted blob cannot freeze the window.
  - The bound counts the query before folding, the unit the search field stops at, so folding never refuses a query the field took.
- **Matches rank by quality first** (`search`): each word takes its best score among the four fields, a profile's rank is the sum over its words, more words whose best field is the name win only a tie in that sum, then the name order; a blank query matches every profile and ranks none, which leaves the name order.
  - A score is frizbee's Smith-Waterman score for the word: a run of letters, the start of the field and the start of a word score higher; letters about 18 or more apart score 0 and still match.
- **Each match carries the byte ranges of its name to emphasise** (`Found::emphasis`): the letters matched by each word whose best field is the name, each widened to its whole grapheme cluster and merged where they touch, on the name as written, also where folding changed the text's length.
  - Where `frizbee` traces fewer positions than the word has letters, none at a score of 0 or some where it loses the alignment, the emphasis is the word's letters found in order from the start of the name.
  - A word whose best field is not the name emphasises nothing.
- **Case and accents are ignored by folding the query and every field** (`fold`): each letter is lower-cased, decomposed canonically through `unicode-normalization`, its marks from the Combining Diacritical Marks blocks dropped and a final `ς` made `σ`, so `uber` and `UBER` find `Überprüfung`, and Greek and Cyrillic accents fold the same way.
  - Every other mark is kept, because in Indic, Thai and Japanese scripts a mark is a letter: `が` does not find `かっこう`, nor `कि` find `काम`.
  - The standard library has no canonical decomposition, and a hand-kept table would cover Latin, Greek and Cyrillic only by listing hundreds of letters.
- **Profiles are ordered by the name shown, folded, ties broken by id** (`sort_by_name`), the one name ordering there is.
  - The name shown is the profile's name of its own where the person gave one ([store.md](store.md)), else the browser's; emphasis falls on the name shown.

## How it works

- **`frizbee` needs nothing from the build or the system**: it is Rust with no build script, picks its vector instructions at run time on x86-64 (AVX-512, AVX2 or SSE4.1, else plain code) and uses NEON on ARM, so the five targets build it alike.
- **`frizbee` is built with `safe_read`**, so it never reads past the end of a text it matches; the speed that costs is nothing at the size of a profile list.

## Deliberate limits

- **A letter with no canonical decomposition stays as it is** (`ß`, `ø`, `ł`, `æ`), so `strasse` does not find `Straße`.
- **A mark outside the diacritic blocks must be typed to match**, and a syllable that decomposes (Hangul, voiced kana) matches by its parts, so a typed part can find the syllable.
- **A profile's `last_used` is the browser's own record and orders nothing**; Firefox profiles carry none ([firefox.md](firefox.md)), and the launcher's own record of use is in [store.md](store.md).
