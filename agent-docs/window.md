# Window

The `app` crate: its modules, how the one view reads the session, the UI library facts that cost time, the dialogs, focus, geometry and activation, the picture cache, the theme, the text a person reads, and how the window is checked. Paths are relative to the repository root.
The session it holds is in [session.md](session.md), links and the single instance in [instance.md](instance.md), the kit's pin in [toolchain.md](toolchain.md); see also [AGENTS.md](../AGENTS.md).

## Code map

| Concern                 | Where                                                                                                                                                                     |
| ----------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Start                   | `crates/app/src/main.rs` → `main`, `open`                                                                                                                                 |
| Root view               | `crates/app/src/picker.rs` → `Picker`, `shown`, `cards`, `portrait`, `staying_open`, `record_pending`                                                                     |
| Top row and filter row  | `crates/app/src/toolbar.rs` → `top_row`, `filter_row`, `search_field`; `crates/app/src/filter_row.rs` → `entries`, `surviving`                                            |
| Cards                   | `crates/app/src/card.rs` → `card`; `crates/app/src/action.rs` → `CardAction`, `menu`, `pin_toggle`; `crates/app/src/face.rs` → `face`                                       |
| Empty states            | `crates/app/src/empty.rs` → `empty_state`, `Remedy`                                                                                                                       |
| Folders dialog          | `crates/app/src/folders_view.rs` → `folders_dialog`; `crates/app/src/folders.rs` → `folder_refusal`, `delete_label`                                                       |
| Settings dialog         | `crates/app/src/settings_view.rs` → `settings_dialog`; `crates/app/src/preferences.rs` → `browser_to_add`, `browser_refusal`, `data_folder_line`                          |
| Failure text            | `crates/app/src/notice.rs` → `explained`, `store_line`, `edit_line`, `start_line`, `unrecorded_line`, `unclaimed_line`, `refused_link_line`                               |
| Geometry and activation | `crates/core/src/window.rs` → `fit`, `settle`, `Activations`, `SETTLING`; `crates/app/src/placement.rs` → `opening`, `frame`, `framing`, `DEFAULT_SIZE`, `MIN_SIZE`       |
| Theme and icon          | `crates/app/src/theme.rs` → `apply`, `mode`, `THEMES`; `crates/app/src/icon.rs` → `window_icon`                                                                           |
| Tests                   | `crates/core/src/window/tests.rs`, and a `tests.rs` beside each pure module of `crates/app/src`                                                                           |

## Rules

- **Decisions are pure functions with tests; drawing code holds none.**
  - What a card shows, the card's menu, the filter row, the empty-state sentence, each refusal's wording and the command line are decided in modules with a `tests.rs` beside them.
  - Geometry and activation are decided in `core` (`crates/core/src/window.rs`), so they are tested headless.
  - `picker.rs`, `card.rs`, `toolbar.rs`, `folders_view.rs`, `settings_view.rs` and `placement.rs` draw, and are checked by looking at the window.
- **The window is one view, `Picker`, holding the session, and every render reads what it draws from the session.** Both dialogs are rebuilt from the session on each draw, so neither holds a copy that can go stale.
- **On Linux the system's appearance arrives after the window opens**: the window-opening closure runs before the event loop, and the desktop portal reports the appearance later, so anything read from the window at open can be a placeholder.
  - The theme is applied at open, again on every appearance change while "Same as the system" is chosen, and at once when the person picks one.
- **`.occlude()` blocks the mouse wheel**, so the pin drawn over a card uses `.block_mouse_except_scroll()`: a click reaches the pin alone, and the grid still scrolls under it.
- **Enter in a single-line field also confirms the dialog around it, which would close it**: both dialogs refuse their confirm (`staying_open`), and Enter in a field adds or saves through that field's own subscription.
- **Escape while renaming a folder ends the rename and keeps the folders dialog open** (`cancel_or_close`); ending a rename, by any path, gives the focus back to the new-folder field, never to a field that is not drawn.
- **The search field has the focus at open**: Escape clears it, and Enter starts the default selection (`default_selection`, [session.md](session.md)); no arrow key or digit is bound.
- **The quick row is drawn under "Pinned and recent" above the rest, and while a query is typed its matches are drawn in the rest's place** ([session.md](session.md)); a card's pin shows whether its own profile is pinned.
- **The grid returns to its top when the query or the filter changes.**
- **The filter row is drawn only while a folder exists**, and a filter on a folder since deleted falls back to every profile (`surviving`).
- **A picture is decoded once per profile id and cached** (`Picker::images`); the cache is dropped when a refresh changes what is shown and when a browser is added or removed, since a picture can change under the same id.
- **The window opens at the recorded size and position, fitted onto the display that holds that position or else the primary one** (`fit`), and the display the fit chose is passed to the window, so fitting and opening agree; with nothing recorded it opens centred at `DEFAULT_SIZE`.
- **A change of size or position is recorded `SETTLING` after the last one, or at close while one is pending, and never while the window is maximised or full screen** (`settle`); nothing is recorded while the database is unavailable (`record_pending`).
- **Each activation after the first reads the profiles again** (`Activations`), and the window redraws only when what is shown changed.
- **A window that cannot open ends the program with status 1 through `process::exit`**, after the claim is released, because `cx.quit` ends with status 0 on macOS.
- **Every failure reaches the person as one line of text**: a failed start, a refused change, each folder the refresh could not read, a database that could not open, a claim that could not be made, a refused link (`notice.rs`).
  - An error and its sources are written as sentences, one after another (`explained`); a refusal the person can act on says what to do (`folders.rs`, `preferences.rs`).
  - A start whose use was not kept says the profile started and why its use was not kept (`unrecorded_line`).
  - Where the grid is empty, one sentence says why, with at most one action: no browser found, no profile, or nothing passing the search or the folder (`empty_state`).
- **The window carries the launcher's app id and icon**: its `app_id` is the one the desktop entry names as `StartupWMClass`, so the desktop ties the window to its entry ([packaging.md](packaging.md)); the icon is `brand/icons/128.png`, compiled into the program.
- **Every run of the launcher by a session, whatever the change, is off the person's screen with a data home of its own, and its screenshots are looked at.**
  - The run's own data home keeps it from the person's `instance.port`, which would raise their open window instead, and from their database, which it would write geometry into.
  - Link the person's `~/.local/share/applications`, `~/.local/share/icons` and `~/.local/share/flatpak` into `<scratch>/data/applications`, `<scratch>/data/icons` and `<scratch>/data/flatpak` first: `share_dirs` finds browsers installed for one user through the first and last, and their icons through the last two.
  - Reading the machine's browser folders is fine.
  - Run `env -u WAYLAND_DISPLAY XDG_DATA_HOME=<scratch>/data xvfb-run -a -s "-screen 0 1280x800x24" <command>`, then take the screen with `import -window root <file>.png` and read the picture.
  - GPUI draws under Xvfb with software rendering; its DRI3 warning is harmless. A window that starts and stays up proves nothing about what it draws.

## Deliberate limits

- **Positions are what each system reports**: Wayland reports no change of position and no primary display, X11 treats all monitors as one, and on macOS, where a position is counted from the corner of its own display, a window left on a display other than the primary may open on a different one.
- **A Firefox profile's mark takes its theme colours only when both parse as hex or `rgb()`/`rgba()` text** (`face`), and what Firefox stores in those columns is unconfirmed; otherwise the mark uses the theme's own colours.
- **The interactions the kit handles (focus, the context menu, the submenu, the file chooser) have no automated test**; they are checked by looking at the window.
