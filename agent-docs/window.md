# Window

The `app` crate: its modules, the one view and what it draws, the palette and theme, the tile, its menu and tooltips, how keys are routed while the search field holds the focus, the dialogs, geometry and activation, the caches, the text a person reads, the library's traps and checks. Paths are relative to the repository root.
The session it holds is in [session.md](session.md), links and the single instance in [instance.md](instance.md), the kit's pin in [toolchain.md](toolchain.md); see also [AGENTS.md](../AGENTS.md).

## Code map

| Concern                 | Where                                                                                                                                                                                                          |
| ----------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Start                   | `crates/app/src/main.rs` → `main`, `open`                                                                                                                                                                      |
| Root view               | `crates/app/src/picker.rs` → `Picker`, `blocks`, `tile_element`; `crates/app/src/picker/commands.rs` → `key`, `run`, `menu_event`, `hover_tip`                                                                 |
| Dialog handlers         | `crates/app/src/picker/dialogs.rs` → `open_folders`, `open_settings`, `staying_open`                                                                                                                           |
| Keys                    | `crates/app/src/keys.rs` → `route`, `Press`, `State`, `Command`, `Routing`, `press`, `cap`, `MENU`, `PIN`, `MOVE`, `SETTINGS`, `FOLDERS`                                                                       |
| Palette and theme       | `crates/app/src/palette.rs` → `Palette`, `light`, `dark`, `current`, `SWATCHES`; `crates/app/src/theme.rs` → `apply`, `paint`, `mode`, `THEMES`                                                                |
| Font                    | `crates/app/src/fonts.rs` → `FILES`, `FAMILY`, `install`, `FontError`; `brand/fonts/noto-sans`; `scripts/fetch-fonts.sh`                                                                                       |
| Sizes                   | `crates/app/src/metrics.rs` → the spacing and radius scales, every named size, `columns`, `width_for`; `crates/app/src/placement.rs` → `default_size`, `min_size`, `opening`, `frame`                          |
| Top row                 | `crates/app/src/top_row.rs` → `top_row`, `search_field`; `crates/app/src/filter_row.rs` → `entries`, `surviving`                                                                                               |
| Tile                    | `crates/app/src/tile.rs` → `tile`, `Look`, `name_lines`; `crates/app/src/name.rs` → `lay_out`, `NameLines`; `crates/app/src/images.rs` → `Images`, `shrunk`; `crates/app/src/avatar.rs` → `avatar`, `initials`, `swatch` |
| Tile menu               | `crates/app/src/action.rs` → `menu`, `Line`, `TileAction`, `Choice`, `Cursor`, `stepped`, `opened`, `hovered`, `action_at`; `crates/app/src/tile_menu.rs` → `TileMenu`, `menu_layer`                           |
| Footer, caps, tooltips  | `crates/app/src/footer.rs` → `footer`, `icon_button`; `crates/app/src/caps.rs` → `face`, `boxed`, `bare`; `crates/app/src/tip.rs` → `Tip`, `tip_layer`, `DELAY`                                                |
| Icons                   | `crates/app/src/assets.rs` → `AppAssets`, `folder_icon`; `crates/app/src/icon.rs` → `window_icon`                                                                                                              |
| Messages                | `crates/app/src/message.rs` → `Message`, `Slot`, `Held`, `Events`, `stacked`; `crates/app/src/message_view.rs` → `card`, `fitted_address`, `ALWAYS_USE`; `crates/app/src/address.rs` → `fitted`, `Address`        |
| Empty states            | `crates/app/src/empty.rs` → `empty_state`, `Remedy`                                                                                                                                                            |
| Folders dialog          | `crates/app/src/folders_view.rs` → `folders_dialog`; `crates/app/src/folders.rs` → `folder_refusal`, `delete_label`                                                                                            |
| Settings dialog         | `crates/app/src/settings_view.rs` → `settings_dialog`; `crates/app/src/preferences.rs` → `browser_to_add`, `browser_refusal`, `data_folder_line`                                                               |
| Message text            | `crates/app/src/notice.rs` → `explained`, `unreadable`, `unread`, `not_started`, `unruled`, `not_kept`, `refused_link`, `handed_refusal`, `told`                                                               |
| Geometry and activation | `crates/core/src/window.rs` → `fit`, `settle`, `Activations`, `SETTLING`                                                                                                                                       |
| Tests                   | `crates/core/src/window/tests.rs`, and a `tests.rs` beside each pure module of `crates/app/src`                                                                                                                |

## Rules

- **Decisions are pure functions with tests; drawing code holds none.**
  - What a key does, the tile menu's entries and how its keys move through them, how a name or an address is cut, the order of the messages, the initials and fill of a tile, the columns for a width, the filter entries, the empty-state sentence, each refusal's wording and the command line are decided in modules with a `tests.rs` beside them.
  - `picker.rs`, `images.rs`, `tile.rs`, `tile_menu.rs`, `top_row.rs`, `footer.rs`, `caps.rs`, `tip.rs`, `message_view.rs`, `folders_view.rs`, `settings_view.rs` and `placement.rs` draw, and are checked by looking at the window.
  - Nothing in `app` re-implements what `core` decides: the zones, the matches and their emphasis, the selection, the arrow moves, the digits and whether the query is blank come from `view`, `kept`, `moved` and `by_digit` ([session.md](session.md)).
- **The window is one view, `Picker`, holding the session, and every render reads what it draws from the session.** Both dialogs are rebuilt from the session on each draw, so neither holds a copy that can go stale.
- **Each colour is stated once, in `palette.rs`, and reaches the library through its theme** (`theme::apply`): `Theme::change` loads the mode, then `Theme::update` writes the palette onto the library's colours and radii, so stock components (the search field, dialogs, switches, scrollbars) follow it.
  - Views read the palette through `palette::current`, which follows the theme's mode; there is no second copy of a colour in a view.
  - Every length the new look draws is stated once, in `metrics.rs`: a spacing scale and a radius scale for gaps, paddings and corners, and a named size for each drawn part; the empty state and both dialogs keep the library's spacing helpers until their redesign.
  - The window opens at `default_size` (seven tile columns, 796 by 580) where no geometry is recorded.
- **The launcher embeds its font, Noto Sans, because the library draws a variable font at one weight**: on Linux its `.SystemUIFont` falls back to fonts such as Ubuntu's `Ubuntu[wdth,wght].ttf`, and its text system loads every face at normal weight, so medium would draw as regular.
  - Two full fixed-weight TrueType files, `NotoSans-Regular.ttf` and `NotoSans-Medium.ttf` (Latin, Latin Extended, Greek and Cyrillic), are in `brand/fonts/noto-sans/` beside their licence, `OFL.txt`; `scripts/fetch-fonts.sh` is their source, pinning each to a commit and checking its SHA-256.
  - They are compiled into the program (`fonts::FILES`) and handed as they are to the text system's `add_fonts` at start (`fonts::install`); `theme::apply` names the family once, on every system, and the monospace text keeps the system's font.
  - Fonts the text system refuses leave the system's font in place and show a card in the launcher's words, the cause kept as the error's source (`FontError`, `unfonted`); the window opens either way.

- **On Linux the system's appearance arrives after the window opens**: the window-opening closure runs before the event loop, and the desktop portal reports the appearance later, so anything read from the window at open can be a placeholder.
  - The theme is applied at open, again on every appearance change while "Same as the system" is chosen, and at once when the person picks one.
- **What a key does is decided by one pure function, `keys::route`, from the key and the state (blank query or not, tile menu open or not, how long the quick row is, a link pending or not)**, so no key is handled in two places.
  - A keystroke interceptor (`intercept_keystrokes`) hands every key pressed while the focus is inside the view's key context, and no dialog is open, to `Picker::key`; a routed key stops propagation, so the search field never sees it and its caret stays at the end of the text.
  - A key routed to the field is typed, a digit that names no quick-row item among them; with the tile menu open, every key it does not use is dropped.
  - "Primary" is `Modifiers::secondary`: Control on Linux and Windows, Command on macOS; a key cap's text comes from `keys::cap`, which formats through the kit's `Kbd::format`.
- **The search field keeps the focus throughout, and the view draws its placeholder a gap after the caret** (the field's own placeholder would sit under the caret); the tile menu and the tooltips are drawn by the view, never focused, so arrows, Enter and Escape reach the menu through `route`.
- **Exactly one tile is selected whenever anything is shown**, the profile `kept` gives; a changed query clears the choice so the first match is selected.
  - An arrow move scrolls the row that holds the selection into view (`ScrollHandle::scroll_to_item` on the rows, which are the scroll container's direct children); onto the first row it scrolls to the top, so the label and its padding show again.
- **The columns follow the width and never drop below the quick row's length** (`columns`), and `min_size` is the width of those columns, so the quick row is always one drawn row, as `moved` counts it.
- **A tile shows the profile's picture where the catalog has one, otherwise its initials on a fill picked by a hash of its id** (`avatar`, `swatch`), so a profile keeps its colour; the initial's colour is paired with its fill in the palette and holds at least 4.5:1 on it.
  - The browser's icon sits at the avatar's lower right on a ring of the tile's own fill, also under hover and selection; a browser without an icon gets the kit's globe.
  - A name breaks at the space that makes the longer line shortest; one that cannot fit two lines is cut at a word with an ellipsis and shows the full name in a tooltip (`name::lay_out`, measured by `tile::name_lines`).
- **Every folder icon names a file of the kit's icon set that the window's asset source holds** (`folder_icon`, `AppAssets`): the kit's default bundle lacks most of them, so `AppAssets` embeds the icons the window draws through `icon_assets!` before the default bundle.
- **The tile menu is a layer the view draws over a full-window catcher**: a press outside it closes it without reaching the tile beneath, and the catcher lets the wheel through (`block_mouse_except_scroll`).
  - It opens at the pointer on a secondary click, and from its keys beside the selected tile, on its left when the right has no room; both panels are kept 8 px inside the window, and the submenu opens beside its row on the side the menu opened toward, as far as the window allows.
- **A tooltip shows after `DELAY` on hover, above its control and kept 12 px inside the window** (`tip_layer`); a routed key, opening a profile, a footer button, the tile menu or a change of query or filter hides it.
  - A hover that ends hides only its own tooltip, its owner being the whole profile id, the button or the card's place in the stack (`TipOwner`).
  - A card's cause shows in a tooltip of fixed width that wraps (`Tip::wide`).
- **A render borrows the profiles it draws from the session's view; a picture is kept per profile id and a browser icon per data folder, each at its drawn size and scale factor** (`Images`, below); both caches are dropped when a refresh changes what is shown and when a browser is added or removed, since a picture can change under the same id.
- **Enter in a single-line field also confirms the dialog around it, which would close it**: both dialogs refuse their confirm (`staying_open`), and Enter in a field adds or saves through that field's own subscription.
- **Escape while renaming a folder ends the rename and keeps the folders dialog open** (`cancel_or_close`); ending a rename, by any path, gives the focus back to the new-folder field, never to a field that is not drawn.
- **The grid returns to its top when the query or the filter changes, and the filter is drawn only while a folder exists**; a filter on a folder since deleted falls back to every profile (`surviving`).
- **The window opens at the recorded size and position, fitted onto the display that holds that position or else the primary one** (`fit`), and the display the fit chose is passed to the window, so fitting and opening agree.
- **A change of size or position is recorded `SETTLING` after the last one, or at close while one is pending, and never while the window is maximised or full screen** (`settle`); nothing is recorded while the database is unavailable (`record_pending`).
- **Each activation after the first reads the profiles again** (`Activations`), and the window redraws only when what is shown changed.
- **A window that cannot open ends the program with status 1 through `process::exit`**, after the claim is released, because `cx.quit` ends with status 0 on macOS.
- **Everything the window tells the person is a card under the search row** (`message_view::card`): a database that could not open, a start that failed or a site's own profile not used, a refused link, a change not kept, each folder not read, a claim not made, the font not loaded, a pending link.
  - Cards stack in that fixed order (`stacked`); a card about a moment (a start, a refused link, a change, the link) has a dismiss button, and one about a state that still holds has none.
  - A text card is one line in the launcher's words, a lead in the error colour and a sentence with typographic quotes and apostrophes (`notice.rs`); the error's cause, its sources written as sentences (`explained`), shows in a wrapping tooltip on hover.
  - A card that quotes refused text cuts the quotation in its middle to the room the rest of the sentence leaves, so what a link must start with always shows (`fitted_message`, `address::fitted_middle`).
  - The room a card's text or address gets is computed from the same named sizes the card is drawn with (`body_room` beside `card`, `CARD_INSET`, `CARD_GAP`, `CHECK_INSET`, `CHECK_GAP`).
  - While any card shows, the top row, the zone label and the separator take their compact spacing, so with one card every profile of the default window still fits.
  - A refusal inside a dialog says what to do (`folders.rs`, `preferences.rs`); where the grid is empty, one sentence says why, with at most one action (`empty_state`).
- **The link card shows the address on one line: the scheme, the domain in full-strength text at medium weight, then the port and path in the secondary colour** (`address::fitted`); any user name and password are left out of what is shown, and the browser still receives the link whole.
  - A long address is cut in its path with an ellipsis, measured with the text system, and never in its port; the domain is the link's host as the parser gives it, an internationalised one in its ASCII form, the form a site rule is kept by.
  - A domain longer than the room is cut at its left with an ellipsis, so its end, the part that names the site, stays readable.
  - The checkbox "Always use this profile" and Alt+A tick it; opening a profile by any way carries the link and, ticked, saves the site's rule through `Session::launch`. A start that failed keeps the link and the checkbox; a newer link replaces it with the checkbox clear.
- **A picture or browser icon is resized in the program to the size it is drawn at, times the window's scale factor** (`Images`), because the graphics card shrinking a 128 or 960 px icon to 18 px skips most of its pixels.
  - A raster is shrunk with Lanczos3 on premultiplied colour and never enlarged; an SVG icon is rasterised by the library at that size; each result is kept per image, size and scale factor, and dropped with the catalog's pictures or when the scale factor changes.
- **The window carries the launcher's app id and icon**: its `app_id` is the one the desktop entry names as `StartupWMClass` ([packaging.md](packaging.md)); the icon is `brand/icons/128.png`, compiled into the program.

## How it works

- **The keys**: arrows move the selection; Enter opens it and Shift+Enter opens it in a private window; Alt+A ticks "Always use this profile" while a link is pending; digits 1 to 7 open the quick row while the query is blank; Escape clears the query, then closes the window.
  - Primary+K, the Menu key and Shift+F10 open and close the tile menu; in it, arrows, Enter and Escape act on the menu; Primary+P pins or unpins and Primary+M opens the move submenu, with the menu open or not.
  - Primary+comma opens the settings and Primary+Shift+F the folders.
- **Every run of the launcher by a session, whatever the change, is off the person's screen with a data home of its own, and its screenshots are looked at.**
  - The run's own data home keeps it from the person's `instance.port`, which would raise their open window instead, and from their database, which it would write geometry into.
  - Link the person's `~/.local/share/applications`, `~/.local/share/icons` and `~/.local/share/flatpak` into `<scratch>/data/applications`, `<scratch>/data/icons` and `<scratch>/data/flatpak` first: `share_dirs` finds browsers installed for one user through the first and last, and their icons through the last two.
  - Reading the machine's browser folders is fine.
  - Run `env -u WAYLAND_DISPLAY XDG_DATA_HOME=<scratch>/data xvfb-run -a -s "-screen 0 1280x800x24" <command>`, then take the screen with `import -window root <file>.png` and read the picture.
  - GPUI draws under Xvfb with software rendering; its DRI3 warning is harmless. A window that starts and stays up proves nothing about what it draws.

## Deliberate limits

- **Where the machine has Noto Sans installed at normal width, the text system draws the installed face**, which may be another version of the same design; otherwise it draws the embedded one.

- **Positions are what each system reports**: Wayland reports no change of position and no primary display, X11 treats all monitors as one, and on macOS, where a position is counted from the corner of its own display, a window left on a display other than the primary may open on a different one.
- **The interactions the view draws (the tile menu, tooltips, the keys) and those the kit handles (focus, the file chooser) have no automated test**; they are checked by driving the window off-screen.
