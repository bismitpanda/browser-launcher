# Catalog

The one list of every profile of every browser found: the sources it is read from, a folder read once, failures kept as values, the folders read whole, the profile id, search and the three orderings. Paths are relative to the repository root.
Where the sources come from is in [browsers.md](browsers.md), what each family's reader returns in [chromium.md](chromium.md) and [firefox.md](firefox.md), how the session refreshes and views it in [session.md](session.md); see also [AGENTS.md](../AGENTS.md).

## Code map

| Concern  | Where                                                                                                                  |
| -------- | ---------------------------------------------------------------------------------------------------------------------- |
| Sources  | `crates/core/src/catalog/source.rs` → `Source`, `sources`; `crates/core/src/settings/sources.rs` → `added_sources`     |
| Reading  | `crates/core/src/catalog/read.rs` → `read_catalog`, `Catalog`, `CatalogError`                                          |
| Profiles | `crates/core/src/catalog/profile.rs` → `Profile`, `ProfileId`, `Picture`, `FirefoxPicture`                             |
| Search   | `crates/core/src/catalog/search.rs` → `search`                                                                         |
| Sort     | `crates/core/src/catalog/sort.rs` → `Order`, `sort`                                                                    |
| Tests    | `crates/core/tests/catalog.rs`, `crates/core/tests/catalog_sources.rs`, `crates/core/tests/catalog_search_and_sort.rs` |

## Rules

- **The catalog is read from sources, and a source is a browser name, a family, launch arguments, a command, one data folder and the browser's icon** (`Source`), so a browser from anywhere joins it without a change.
  - `sources` gives each installation one source per data folder of its install kind; `added_sources` gives each browser added by hand one.
- **A data folder is read once: the first source that names it lists its profiles, and they start with that source's command.**
- **A profile's id is its data folder and its selector** (`ProfileId`): the Chromium profile key, or the Firefox profile's folder.
  - It is the key the database keeps ([store.md](store.md)) and the id a launch names; a selector listed twice in one folder is listed once.
- **A profile carries everything its start needs**: the browser's name, its family, its launch arguments and its command ([launch.md](launch.md)).
- **A profile carries its source's icon, sharing the source's bytes rather than copying them** ([browsers.md](browsers.md)).
- **A source that cannot be read is a value, not an end**: it is kept as a `CatalogError` naming the browser and the folder, and the other sources are still read.
  - A folder that does not exist lists nothing and reports nothing.
  - A Firefox folder whose profile group cannot be read keeps its other profiles and reports the group.
- **`read_whole` holds each folder read without any failure, its profile groups included**; reconciling drops a key only under such a folder ([store.md](store.md)).
- **Search is case-insensitive and folds no accents: every white-space-separated word of the query is part of the name, the account, the account name or the browser's name**; a blank query passes every profile.
- **Three orderings** (`Order`):
  - by browser, the default: the source's position, then the browser's own order;
  - by name, case-insensitive, ties broken by id;
  - by last use, newest first, profiles with none last, ties ordered by name.

## Deliberate limits

- **Firefox profiles carry no last use** ([firefox.md](firefox.md)), so the ordering by last use places them by name after every profile that has one.
