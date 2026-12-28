# Window

The `app` crate: modules, the view and its pages, the window's own controls and frame, palette and theme, the tile, its menu and tooltips, the icon button, keys, focus, contrast, targets, names for assistive technology, the settings and folders views and the empty window, geometry, activation, caches, the text a person reads, the library's traps.
Paths are relative to the repository root.
The session it holds is in [session.md](session.md), links and the single instance in [instance.md](instance.md), the kit's pin in [toolchain.md](toolchain.md); see also [AGENTS.md](../AGENTS.md).

## Code map

| Concern                 | Where                                                                                                                                                                                                          |
| ----------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Start                   | `crates/app/src/main.rs` → `main`, `open`, `Starting`, `answering`, `answered_within`, `answer_within`, `act`                                                                                                       |
| Reading                 | `crates/app/src/picker.rs` → `Picker::read`, `store_changed`, `read_store_again`, `keep_what_remains`, `ask`, `await_answer`, `watch`, `take`, `overdue`, `waited`, `progress`, `first_reading`, `alone`; `crates/app/src/progress.rs` → `progress`, `dismissed`, `chosen`, `Pending`, `SHOWN_AFTER`, `SLOW` |
| Root view               | `crates/app/src/picker.rs` → `Picker`, `Page`, `place`, `refocus`, `clicked`, `lines`, `Grid`, `Line`, `grid_lines`, `tile_element`; `crates/app/src/picker/commands.rs` → `key`, `run`, `menu_event`, `hover_tip`                                     |
| View handlers           | `crates/app/src/picker/views.rs` → `open_settings`, `open_folders`, `show_grid`, `cancel`, `delete_folder`, `remove_rule`, `remove_browser`, `add_browser`, `restore`, `Restore`, `set_browser_icon`, `choose_icon`, `open_data_folder` |
| Keys                    | `crates/app/src/keys.rs` → `route`, `Press`, `State`, `Place`, `Command`, `Routing`, `press`, `numbering`, `cap`, `primary_cap`, `MENU`, `PIN`, `MOVE`, `RENAME`, `SETTINGS`, `FOLDERS`, `QUIT`                                                              |
| Palette and theme       | `crates/app/src/palette.rs` → `Palette`, `light`, `dark`, `current`, `SWATCHES`; `crates/app/src/palette/tests.rs` (the contrast floors); `crates/app/src/theme.rs` → `apply`, `paint`, `mode`, `THEMES` |
| Font                    | `crates/app/src/fonts.rs` → `FILES`, `FAMILY`, `install`, `FontError`; `brand/fonts/noto-sans`; `scripts/fetch-fonts.sh`                                                                                       |
| Sizes                   | `crates/app/src/metrics.rs` → the spacing and radius scales, every named size, `Tiles`, `tiles`, `columns`, `cell`; `crates/app/src/placement.rs` → `default_size`, `min_size`, `least_size`, `draw_frame_around`, `content`, `opening`, `frame`; `crates/app/src/frame.rs` → `insets`, `content`, `around`, `least` |
| Window controls         | `crates/app/src/window_buttons.rs` → `window_buttons`, `drag_area`, `over_drag`, `Chrome`, `Presses`; `crates/app/src/top_row.rs` → `top_row`, `bar_line`; `crates/core/src/window.rs` → `Controls`; `crates/platform/src/lib.rs` → `controls`; `crates/app/src/main.rs` → `open` |
| Controls by system      | `crates/app/src/frame.rs` → `buttons`, `leading`, `double_press`, `marked`, `room_for_content`, `within` |
| Top row and filter      | `crates/app/src/top_row.rs` → `top_row`, `search_field`, `filter_segments`, `Filters`, `More`, `segment_width`; `crates/app/src/more_menu.rs` → `more_layer`, `MoreMenu` |
| Label line              | `crates/app/src/filter_row.rs` → `entries`, `surviving`, `kept`, `room`, `line_top`, `label_line`, `filter_lift`, `edge_band`, `edge_shown`, `pinned_away`, `filter_room_at`, `filter_left`, `label_shows`, `line_label`, `line_place`; `crates/app/src/picker.rs` → `zone_label`, `on_the_line`, `under_the_line` |
| Tile                    | `crates/app/src/tile.rs` → `tile`, `Look`, `TileSize`, `avatar`, `name_room`, `name_lines`; `crates/app/src/name.rs` → `lay_out`, `NameLines`, `Fit`; `crates/app/src/picker.rs` → `Names` |
| Tile's disc and mark    | `crates/app/src/images.rs` → `Images`, `shrunk`; `crates/app/src/avatar.rs` → `avatar`, `Colours`, `initials`, `swatch`; `crates/app/src/mark.rs` → `on_tile`, `in_footer` |
| Drawings                | `crates/app/src/drawing.rs` → `svg`, `icon_path`, `FIREFOX_AVATARS`; `crates/app/src/images.rs` → `Images::drawing`; `brand/avatars`; `scripts/fetch-avatars.sh` |
| Shown text              | `crates/app/src/text.rs` → `shown`, `drawable`, `label`, `clipped`; `crates/app/src/address.rs` → `fitted_middle`, `fitted_keeping_end`, `fitted_halves`, `fitted_path`; `crates/app/src/preferences.rs` → `Refusal`, `refusal_lines`, `edit_refusal` |
| Toasts                  | `crates/app/src/toast.rs` → `show`, `Toast`, `Tone`; `crates/app/src/notice.rs` → `deleted_folder`, `removed_rule`, `removed_browser`, `added_browser`, `named_again`, `not_undone`                                            |
| Tile menu               | `crates/app/src/action.rs` → `menu`, `browsers_name_back`, `Line`, `TileAction`, `Choice`, `Cursor`, `stepped`, `opened`, `hovered`, `action_at`; `crates/app/src/tile_menu.rs` → `TileMenu`, `menu_layer`                           |
| Numbers                 | `crates/app/src/numbers.rs` → `Primary`, `SHOWN_AFTER`; `crates/app/src/picker.rs` → `Grid`, `hold`; `crates/app/src/footer.rs` → `Hints` |
| Footer, caps, tooltips  | `crates/app/src/footer.rs` → `footer`; `crates/app/src/caps.rs` → `face`, `boxed`, `bare`; `crates/app/src/tip.rs` → `Tip`, `tip_layer`, `DELAY`; `crates/app/src/measure.rs` → `width`, `breaks_inside`       |
| Controls                | `crates/app/src/controls.rs` → `IconButton`, `Look`, `TextButton`, `Tone`, `field`, `ring`, `tab_stop`, `press_keeps_focus`, `Shown`; `crates/app/src/top_row.rs` → `Segment`; `crates/app/src/sections.rs` → `view`, `group`, `boxed`, `row` |
| Bounded fields          | `crates/app/src/bounded.rs` → `Bound`, `bounded`, `pasting`, `name_count`                                                                                                                                  |
| Focus                   | `crates/app/src/focus.rs` → `after_removal`, `revealing`; `crates/app/src/picker/views.rs` → `reveal`; `crates/app/src/picker.rs` → `refocus`, `clicked`, `rehover`, `field_focus`, `Picker::claim`; `crates/app/src/picker/views.rs` → `claim_by_keyboard` |
| Icons                   | `crates/app/src/assets.rs` → `AppAssets`, `folder_icon`; `crates/app/src/icon.rs` → `window_icon`                                                                                                              |
| Messages                | `crates/app/src/message.rs` → `Message`, `Slot`, `Held`, `Events`, `stacked`, `card_lines`, `card_tip`; `crates/app/src/message_view.rs` → `card`, `fitted_address`, `text_lines`, `ALWAYS_USE`; `crates/app/src/measure.rs` → `lines`; `crates/app/src/address.rs` → `fitted`, `Address`        |
| Empty states            | `crates/app/src/empty.rs` → `alone`, `Alone`, `balanced`, `empty_state`, `Remedy`; `crates/app/src/first_run.rs` → `first_run`, `ReasonRow`; `crates/app/src/picker.rs` → `Picker::first_run_page`           |
| Folders view            | `crates/app/src/folders_view.rs` → `folders_view`, `chooser_layer`, `FolderForm`; `crates/app/src/folders.rs` → `folder_refusal`, `stepped_icon`, `chooser_top`                                               |
| Names of their own      | `crates/app/src/picker/naming.rs` → `start_naming`, `naming_presses`, `press_while_naming`; `crates/app/src/window_buttons.rs` → `ControlPress`; `crates/app/src/picker.rs` → `name_field`; `crates/app/src/focus.rs` → `wholly_inside`; `crates/app/src/settings_view.rs` → `names` |
| Settings view           | `crates/app/src/settings_view.rs` → `settings_view`, `SettingsForm`, `Group`, `marks`, `form`, `icon_menu`; `crates/app/src/preferences.rs` → `browser_to_add`, `browser_refusal`, `data_folder_line`          |
| Message text            | `crates/app/src/notice.rs` → `explained`, `unreadable`, `unread`, `not_started`, `not_kept`, `refused_link`, `handed_refusal`, `told`, `unopened_line`; `crates/app/src/reading.rs` → `unread`, `Unread`, `Reach` |
| Geometry and activation | `crates/core/src/window.rs` → `fit`, `settle`, `Activations`, `SETTLING`                                                                                                                                       |
| Tests                   | `crates/core/src/window/tests.rs`, and a `tests.rs` beside each pure module of `crates/app/src`                                                                                                                |

## Rules

- **Decisions are pure functions with tests; drawing code holds none.**
  - What a key does on each page, the tile menu's entries and moves, how a name, a path or an address is cut, the text drawn for a name, the messages' order, a tile's disc and its colours, the drawing a browser's avatar becomes, and the mark on a managed profile are decided in modules with a `tests.rs`.
  - So are each spacing's sizes, the cells a row holds and their width, and when the pinned section has scrolled away (`pinned_away`).
  - So are the filter entries and how many stay beside "N more", the empty-state sentence, the reading card's words and when it shows (`progress`), and the empty window's state and the balanced width of its sentence (`alone`, `balanced`).
  - So are the words for a browser not read (`reading::unread`), the icon chooser's cursor and place, each refusal's words and the command line.
  - Which control takes the focus after a row is removed (`after_removal`) and how far a view scrolls to show the focused control (`revealing`) are decided the same way.
  - So is what a bounded field keeps of a paste (`Bound::kept`).
  - `picker.rs`, `images.rs`, `tile.rs`, `tile_menu.rs`, `more_menu.rs`, `top_row.rs`, `footer.rs`, `caps.rs`, `tip.rs`, `toast.rs`, `controls.rs`, `sections.rs`, `message_view.rs`, `folders_view.rs`, `settings_view.rs`, `first_run.rs`, `measure.rs` and `placement.rs` draw, and are checked by looking at the window.
  - Nothing in `app` re-implements what `core` decides: the zones, the matches and their emphasis, the selection, the arrow moves, the numbered profiles and whether the query is blank come from `view`, `kept`, `moved` and `numbered` ([session.md](session.md)).
- **The window is one view, `Picker`, holding the session, and every render reads what it draws from the session.**
  - It draws one page at a time (`Page`): the grid, or the settings or the folders view in its place, each headed by the back control "Profiles Esc"; where no profile is found, the grid's page is the empty window (`first_run`).
  - A view holds no copy of what it lists, so nothing it shows can go stale; leaving a view drops its open chooser, menu, rename, form and refusals, and leaves the toasts showing.
- **Each colour is stated once, in `palette.rs`, and reaches the library through its theme** (`theme::apply`): `Theme::change` loads the mode, then `Theme::update` writes the palette onto the library's colours and radii, so stock components (the search field, the switch, scrollbars) follow it.
  - Views read the palette through `palette::current`, which follows the theme's mode; there is no second copy of a colour in a view.
- **Text holds at least 4.5:1 against its own surface, and the focus ring at least 3:1 against every surface it touches, in both themes.**
  - `palette/tests.rs` computes every pair from the palette with the WCAG formula, so a colour change that breaks a floor fails a test; the off-screen run measures the pixels.
- **Every pointer target is at least 24 by 24 px, and no two targets overlap.**
  - The switch's whole row is its target, since the kit's track is 20 px tall.
  - Every length the new look draws is stated once, in `metrics.rs`: a spacing scale and a radius scale for gaps, paddings and corners, and a named size for each drawn part; the grid's empty states keep the library's spacing helpers until their redesign.
  - A path is drawn at 12 px in the theme's monospace family (`mono_font_family`), which the kit resolves to a face the machine has.
- **A path too long for its room drops whole folder names from its middle** (`fitted_path`): it keeps as many names from its end as fit, then as many from its start, always its first folder, with one `…` between, split at every separator the system accepts (`is_separator`).
  - A separator at the path's end stays with its last name, which is never empty.
  - Letters are cut in three cases only, each keeping 60 % of the room for the end: the last name alone longer than the room (cut after the head, `/home/…/`), under `PATH_NAME_LEAST` left beside the head, and a path with no name between its first folder and its last (both cut whole).
  - It applies to the added browsers' programs, the data folder row, the add form's three fields while not focused (the cut text is drawn over the field, whose own text shows whole, scrolled to the caret, once focused) and the path in the form's refusal.
  - A cut path shows whole in a monospace tooltip `TIP_PATH` wide over the path, above it where there is room, on hover; a press on the cut text hides it, as the focused field draws no cut text to end the hover.
  - A row's own button with keyboard focus shows its label and then the row's paths in that one tooltip (`IconButton::with`), so the full path is reachable by keyboard without a Tab stop of its own; the added browser's icon button shows the paths alone.
  - The window opens at `default_size` (796 by 580, whatever the spacing) where no geometry is recorded; that size, the minimum and the recorded geometry are the content's, inside any frame the window draws (below).
- **The launcher embeds its font, Noto Sans, because the library draws a variable font at one weight**: on Linux its `.SystemUIFont` falls back to fonts such as Ubuntu's `Ubuntu[wdth,wght].ttf`, and its text system loads every face at normal weight, so medium would draw as regular.
  - Two full fixed-weight TrueType files, `NotoSans-Regular.ttf` and `NotoSans-Medium.ttf` (Latin, Latin Extended, Greek and Cyrillic), are in `brand/fonts/noto-sans/` beside their licence, `OFL.txt`; `scripts/fetch-fonts.sh` is their source, pinning each to a commit and checking its SHA-256.
  - They are compiled into the program (`fonts::FILES`) and handed as they are to the text system's `add_fonts` at start (`fonts::install`); `theme::apply` names the family once, on every system, and the monospace text keeps the system's font.
  - Fonts the text system refuses leave the system's font in place and show a card in the launcher's words, the cause kept as the error's source (`FontError`, `unfonted`); the window opens either way.

- **Every delete has an Undo and asks nothing: it shows a toast, the library's notification, at the bottom centre, for five seconds that pause while the pointer is over it** (`toast::show`).
  - A folder, a site rule and a browser added by hand come back through the value their delete gave (`Restore`, [session.md](session.md)); an added browser's toast is green and its Undo removes it again.
  - An Undo the session refuses shows a red toast with one sentence of what happened and what to change (`not_undone`).
  - It carries "Try again" where a retry can succeed: after a failed write, or once the person clears a clash (a folder of that name, a rule for that site, a browser on that data folder) or brings back the profile a rule names.
  - A red toast with "Try again" stays until it is pressed or dismissed; one without hides after the 5 seconds like the others.
  - Escape with the keyboard focus on a toast's button dismisses that toast and does nothing else (`toast::dismiss_focused`, from `Picker`'s keystroke interceptor): the library's close button shows only under the pointer, so Tab never reaches it.
  - On the stack's own Tab stop, Escape dismisses no toast and goes one level back, as it does elsewhere on the page.
  - A rule whose profile is no longer found is removed with a toast saying so and no Undo. Two deletes stack, each with its own Undo, and Undos taken in any order put each thing back in its place ([store.md](store.md)).
  - The toast is the delete's colour as a tint with a border of that colour, its button filled in that colour through the kit's primary, success and danger buttons, whose colours `theme::paint` sets from `Palette::toasts`.
  - The stack and then its button are Tab stops after the page's last control; the stack's stop draws nothing and the library offers no way to take it out of the Tab order; the button's keyboard ring is two box shadows, accent outside the tint, since the kit's button keeps its own children inside its padding.
- **On Linux the system's appearance arrives after the window opens**: the window-opening closure runs before the event loop, and the desktop portal reports the appearance later, so anything read from the window at open can be a placeholder.
  - The theme is applied at open, again on every appearance change while "Same as the system" is chosen, and at once when the person picks one.
- **What a key does is decided by one pure function, `keys::route`, from the key and the state (the place the focus is in, blank query or not, tile menu open or not, how many tiles are numbered, a link pending or not)**, so no key is handled in two places.
  - A keystroke interceptor (`intercept_keystrokes`) hands every key pressed while the focus is inside the view's key context to `Picker::key`; a routed key stops propagation, so the search field never sees it and its caret stays at the end of the text.
  - The place (`Place`, from `Picker::place`) is the search field, another control of the grid, the empty window, a view, a view with a rename or the add-browser form open or the grid with a profile's name field open (`Place::Editing`), or the icon chooser; Primary+Q, Primary+comma and Primary+Shift+F act in every place.
  - In a view, Escape ends what is open (a browser's icon menu, the chooser, then a rename or the form), else returns to the grid, and every other key reaches the focused control; with the chooser open, arrows, Enter and Escape act on it and other keys are dropped.
  - Enter reaches a focused control of the grid instead of opening the selected profile, so a button the person tabbed to is pressed.
  - A key routed to the field is typed, a bare digit among them; with the tile menu open, every key it does not use is dropped.
  - "Primary" is `Modifiers::secondary`: Control on Linux and Windows, Command on macOS; a key cap's text comes from `keys::cap`, which formats through the kit's `Kbd::format`.
- **On the grid the search field holds the focus, and every field draws its placeholder a gap after the caret while focused** (the field's own placeholder would sit under the caret); the tile menu, the icon chooser and the tooltips are drawn by the view, never focused, so arrows, Enter and Escape reach them through `route`.
  - Whenever the page drawn changes, at open included, one deferred call after that draw (`refocus`) puts the focus on the page's own: the search field on the grid, else the window's own handle unless the focus is already inside the page.
  - A view opened by keyboard (its key, or Enter on the footer's button or the empty window's gear) hands the focus to its back control "Profiles Esc", ringed at once.
  - Leaving a view by keyboard for the empty window where no browser is found hands the focus to "Add a browser by hand…" (`claim_by_keyboard`). Opened by the pointer or at start, neither shows a ring.
  - The window's handle is a focus target only on a view and the empty window, so a click on the grid never takes the focus from the search field.
- **Exactly one tile is selected whenever anything is shown**, the profile `kept` gives; a changed query clears the choice so the first match is selected.
  - An arrow move scrolls the row that holds the selection into view; onto the first row it scrolls to the top, so the label and its padding show again.
  - A row above the view or under the soft edge comes to rest just below the edge (`revealed_at`, `edge_depth`); one below the view is left to `VirtualListScrollHandle::scroll_to_item`.
  - The tile menu opened by its keys while the selected tile is scrolled out of view first scrolls it in, and opens two frames later beside it (`open_menu_by_key`).
- **The grid builds only the lines in view, however many profiles there are** (`v_virtual_list` from the kit, `grid_lines`): each render turns the view into owned lines, a zone label, a row of tiles or the separator, each of a fixed height (`Line::height`), and the list asks for the ones its viewport crosses.
  - A line names its profiles by their place in the session's profiles (`Spot`), and the list draws it in the same frame the render built it, so the place cannot go stale.
  - A grid with nothing to list draws its empty state in a plain scrolling column instead.
- **One setting, the spacing, sets how many cells a row holds at the default width: compact 7, comfortable 6, spacious 5** (`tiles`), and the profile scales with it; there is no separate size.
  - The disc, the browser badge, the work mark in both forms, the initials and the person icon are each step's own sizes, the cell's height is twice the disc, and the name keeps its 13 px text under the disc (`Tiles::name_top`).
  - At 796 the cells reach both 20 px margins exactly, and a width within 1 px of a cell's edge counts as reaching it, since X11 at a fractional scale reads 796 back as 795.84; at any other width a row takes as many cells as fit at the step's own width and they flex to fill it (`columns`, `cell`); the disc does not flex.
  - The pinned section and the list each fill rows of that count, as `moved` counts them; `default_size` and `min_size` are 796 wide whatever the step.
  - The work-mark samples in the settings are drawn at the compact step.
- **Numbers are not drawn at rest: once the primary modifier alone has been held `SHOWN_AFTER` with no other key (`numbering`, `Primary`), the first `NUMBERED` pins carry 1 to 9 in pin order** (`numbered`, [session.md](session.md)).
  - Nothing tracks what is on screen: a pin has its number in full view, partly under the fixed line, where its digit is hidden with the rest of the tile, or scrolled out of sight.
  - The wait is 300 ms (`numbers::SHOWN_AFTER`), as long as the reading card's, so a shortcut that uses the modifier never flashes them; they go the moment it is released or another key is pressed with it.
  - The primary modifier with a digit opens that pin at once, in sight or not, carrying a pending link as any open does; with a query typed or no such pin it opens nothing; a bare digit is typed into the search; nothing is numbered while the tile menu or the "N more" menu is open.
  - While the numbers show, with the section in sight or not, the footer's hints give way to the caps of the modifier, 1 and the last number, with "Open the numbered profile" (`Hints::Numbers`); with no pin or a query typed they stay.
  - A numbered pin's tooltip names it and its key ("Personal" with "Ctrl 2"), 6 px above the tile, whether the modifier is held or not; a cut name keeps its tooltip over the tile's top.
  - The held modifier is read from the window's modifier events on the root element, and is dropped when the window loses activation, since its release then goes to another window.
- **A profile's disc shows what its browser gives, and the launcher fills in only what the browser does not give** (`avatar`): the picture the browser keeps, the browser's own drawing on the browser's colours, or the initials on the browser's colours ([chromium.md](chromium.md), [firefox.md](firefox.md)).
  - Every place a profile is drawn takes its disc from `avatar`: the grid's tiles and the site rules' rows; the work-mark samples are a fixed made-up profile with Chromium's logo as its badge, the same on every machine.
  - A drawing or initials the browser gives no colours for take the launcher's own fill picked by a hash of the id (`swatch`), so a profile keeps its colour; that initial's colour is paired with its fill in the palette and holds at least 4.5:1 on it.
  - A browser's colours are drawn as given, alpha included, with no correction of any kind (`Colours::Browser`).
  - A name with no letter or digit for initials shows the kit's person icon in the initials' colour; a name with nothing drawable is labelled with its profile key in the secondary colour (`label`).
- **A browser's drawing is an SVG the library renders at the size drawn** (`drawing::svg`, `Images::drawing`), from files the browsers' projects publish, kept verbatim with their licence notices in `brand/avatars` and embedded in the program.
  - Mozilla's avatar is its own SVG with `context-fill` and `context-stroke` replaced by the profile's colours, as the browser fills them; of its 20 and 48 px drawings, the one nearest the size drawn is used.
  - Chrome's placeholder is `chrome/app/vector_icons/account_circle.icon`, the `kAccountCircleIcon` its `GetPlaceholderAvatarIconWithColors` draws, its commands written as SVG path commands one for one (`icon_path`) and laid out as that function lays it: the icon at half the disc, centred, on the fill colour.
  - A command the launcher does not know makes no drawing, and the profile shows its initials on the launcher's own colour.
- **Every name and path drawn or measured passes through `text::shown` first**: a line break, carriage return or tab is one space, and control characters, zero-width spaces and direction marks and overrides are dropped, so a single-line text system never receives a line break (`measure::width` cleans too).
  - A profile's name lines are kept per name and font between renders (`Names`), so a render shapes a name only when it first shows.
- **A profile an organisation manages carries the mark the person chose in the settings** (`on_tile`, [chromium.md](chromium.md)): a building badge at the avatar's top right on the tile's ring, or a building before the name in a line narrower by the building and its 4 px gap, or nothing.
  - The footer shows the building alone, with the tooltip "Managed by an organisation", for either mark (`in_footer`).
  - The settings draw the three choices as sample tiles of a fixed profile "Work" that are the radio group: the chosen one has the selected fill, a filled dot and a medium caption, and the arrows move between them.
  - The samples' badge is Chromium's logo, shipped in `brand/avatars/chromium/product_logo.svg` (`Images::chromium_logo`), so nothing in them comes from the machine.
  - The browser's icon sits at the avatar's lower right on a ring of the tile's own fill, also under hover and selection; a browser without an icon gets the kit's globe.
  - A name breaks at the space that makes the longer line shortest; one that cannot fit two lines is cut at a word with an ellipsis and shows the full name in a tooltip (`name::lay_out`, measured by `tile::name_lines`).
  - A word too wide for the tile is never broken across lines, and the full name is in the tooltip: first in the name, it takes the one line and ends in an ellipsis, the second line unused (`Fit::CutOnOneLine`); later in the name, the words before it keep the first line and it is cut with an ellipsis on the second (`Fit::Cut`).
  - A word is a run with no line break inside it as the text system offers them (`measure::breaks_inside`, from the wrapper's own break opportunities), so a name in a script written without spaces wraps over two lines.
- **Every folder icon names a file of the kit's icon set that the window's asset source holds** (`folder_icon`, `AppAssets`): the kit's default bundle lacks most of them, so `AppAssets` embeds the icons the window draws through `icon_assets!` before the default bundle.
- **The tile menu is a layer the view draws over a full-window catcher**: a press outside it closes it without reaching the tile beneath, and the catcher lets the wheel through (`block_mouse_except_scroll`).
  - The move submenu is `SUBMENU_WIDTH` wide, widened to its longest entry's measured width up to `SUBMENU_WIDEST` (`submenu_width`, `widest_row`); it is at most the window's height less `SPACE_M` at each side and scrolls; a keyboard move scrolls its highlighted row into view, and its names are cut at their end.
  - It opens at the pointer on a secondary click, and from its keys beside the selected tile, on its left when the right has no room; both panels are kept 8 px inside the window, and the submenu opens beside its row on the side the menu opened toward, as far as the window allows.
- **Every control carries a role, a name and its state for assistive technology through the library's AccessKit tree** (`role`, `aria_label`, `aria_toggled`, `aria_selected`, `aria_description`).
  - Icon buttons and text buttons are named by their tooltip or label; the filter's segments and the appearance, spacing and order segments are radio buttons in a named radio group; the checkbox, the switch (the kit's) and the chosen segments carry their toggled state.
  - A tile is a button named "<profile> in <browser>", selected when it is, described "Pinned" when it is, with its key after it for the first nine ("Pinned, Ctrl 2"); the tile menu is a menu of items, the move submenu of radio items; the icon chooser is a list box of options.
  - A message card is an alert, the link card a status, each named by its sentence; the work-mark samples are radio buttons in a radio group; the browser icon menu and the folded folders are menus.
- **One icon-button component, `IconButton`, draws every icon-only control that is a Tab stop: the footer's, the views' and the card's dismiss**; the window's own buttons, which are not, are `WindowButton` in `window_buttons.rs`.
  - It is 28 by 28 px with a 16 px icon, a tab stop with an accessible name, its look plain (the window's or the popover's hover fill), boxed (the folder icon) or a segment of a radio group (the appearance, the spacing and the list's order); the trash turns the error colour on hover and keyboard focus only.
  - Its focus handle and its last bounds live in the window's keyed state, so a button in a list keeps them across draws.
- **Keyboard focus draws a 2 px accent ring outside the control and outside its own edge, which stays as it is inside the ring, as a child (`ring`), because a shadow fills under a control that has no fill of its own.**
  - On the switch, the checkbox's box and a control filled with the accent, the ring stands 2 px off, with a gap in the surface's colour, so it neither merges with the fill nor thickens a small box.
  - The search field shows its caret alone, never a ring, since it holds the focus whenever the grid shows.
  - A text field is ringed when the focus reaches it by keyboard, Tab or a keyboard action, and stays ringed while it holds the focus; clicked into, it keeps its edge and shows its caret (`field_focus`, the input's focus event).
  - The kit's switch and the empty state's outline button draw no ring of their own: a wrapper tracks a handle around each and draws ours (`SettingsForm::switch`, `Picker::remedy_focus`).
- **Tab reaches every control in reading order, Enter or Space presses the focused one, and Escape always goes one level back** (`route`); the tiles are reached by the arrows, not by Tab.
  - On the grid: the search field, the cards' checkbox and dismiss, the filter's segments, the empty state's button, then the footer's buttons.
  - In the empty window: the cards' controls, "Add a browser by hand…" or the reason rows, then the gear.
  - The search field's clear cross is the one control Tab passes over, as the kit makes it; Escape clears the query from the keyboard.
  - A pointer press on a grid control keeps the focus in the search field (`press_keeps_focus`); Tab still reaches it.
- **A removed row hands the focus to the same control on the row that takes its place, else the row above, else the group's next control** (`after_removal`, `Picker::claim`); leaving a rename or the add form returns it to the pencil or the plus, and an Undo to the restored row's trash.
  - The claimed button focuses itself one deferred call after its draw; whenever the focused element is no longer drawn, `refocus` puts the focus on the page's own (`on_focus_lost`).
- **A view scrolls the keyboard-focused control into its viewport, once per change of focus** (`reveal`, `revealing`): every control of a view's column reports its bounds while focused (`Shown`), and the back control, which never scrolls, does not.
- **A pointer click that moves rows sends a pointer move where the pointer already is** (`rehover`), because an element drawn under a still pointer takes its hover style only from a move.
- **A tooltip shows after `DELAY` on hover, and at once on keyboard focus, above its control, or below it where the window has no room above, at least 12 px inside the window and never over a view's header** (`tip_layer`, `tip_place::placed`, `TipFloor`).
  - A key, a click on a control, opening a profile, the tile menu or a change of query or filter hides the hover one.
  - It wraps at `TIP_MOST`, inside a word that has no break; a tooltip of paths wraps at `TIP_PATH` in the monospace family (`Tip::mono`).
  - Its size is estimated by measuring its words, and the estimate only chooses the side: above or below, centred or held at a margin; the anchor then follows the drawn size. The library's own snapping acts only when a tooltip overflows the window.
  - A hover that ends hides only its own tooltip, its owner being the whole profile id, the button or the card's place in the stack (`TipOwner`).
  - A card's cause shows in a tooltip of fixed width that wraps (`Tip::wide`).
- **A render borrows the profiles it draws from the session's view; a picture is kept per profile id and a browser icon per data folder, each at its drawn size and scale factor** (`Images`, below).
  - A folder's pictures and icon are dropped when its answer changes what is shown (`Images::forget`), and both caches whole when a browser is added or removed, since a picture can change under the same id.
  - A picture is read and decoded only for a tile the grid draws, so only the tiles in view load one.
- **Enter in a field adds or saves through that field's own subscription**: the new-folder field adds, the rename field saves, and either path field of the add-browser form adds.
- **Every field the person types into holds a bounded text, and stops taking characters at its bound** (`Bound`, `bounded`): the search at `LONGEST_QUERY` characters, a folder name at `LONGEST_FOLDER_NAME`, a path of the add form at the system's bound on a path ([launch.md](launch.md)).
  - A character is a code point, as every cap counts it (`characters`), and a cut keeps whole grapheme clusters ([catalog.md](catalog.md)); a path counts in the system's own unit.
  - The kit's validator refuses an edit past the bound whole, so a paste goes through the field's paste hook (`pasting`, the kit's `Input::on_paste`), which keeps the start of the clipboard's text that fits the room the rest of the field leaves.
  - A paste holding a line break goes through that hook too, which drops the break: the kit's own paste puts a space there, which the count of what fits would miss.
  - The search stops silently. A folder name and a profile's name of its own show a counter, `52/64` in the secondary colour at the field's right, from 48 characters on (`name_count`); a stored name longer than the bound enters the rename field cut to it.
  - A path field stops silently too, its bound being the system's ([launch.md](launch.md)).
  - The search field carries the kit's clear cross while it holds text (`Input::cleanable`): a click empties the query, which restores the grid, and leaves the focus in the field; the cross is not a Tab stop.
  - A query that matches nothing draws "No profile matches" where the count of matches stands (`matches_label`), and no empty state; while a browser has not answered for the first time, it draws neither.
- **A profile's name of its own is edited in place over its tile's name, the way a folder's name is** (`start_naming`, [store.md](store.md)): "Rename…" in the tile menu or F2 on the selected tile opens a `NAME_FIELD`-wide field holding the name shown, selected.
  - The field is the last child of its tile's row, so it paints over the row's other tiles and inside the list's clip, never over the bar, the fixed line or the footer; its top is 1 px above the name, centred on the tile and kept `NAME_FIELD_MARGIN` inside the content (`name_field_left`), on the raised fill with the ring always drawn.
  - The tile's own name is hidden under it. Once the field is not wholly inside the list below its soft edge (`wholly_inside`), the edit ends unchanged, so no name is kept that was typed where it could not be seen.
  - Its hint is the browser's name with "(the browser’s name)"; Enter keeps the text, Escape ends it unchanged, and text left as it opened changes nothing.
  - The first press outside the field on the launcher's content (a tile, a picture, a label, empty space, the filter, a card, a toast, the footer and its buttons) ends the edit unchanged and does nothing else (`press_while_naming`).
  - That press is caught by a window-level listener in the capture phase (`naming_presses`), because an element's own capture runs only while nothing occludes it.
  - The window's own controls keep acting on the first press and the edit ends unchanged: the launcher's buttons and drag areas mark a press as theirs (`ControlPress`), so it goes on to close, minimise, maximise or restore, drag, or zoom on a double press.
  - Controls the system acts on (Windows' marked areas, macOS's buttons) send the launcher no press; a change of the window's frame or maximised state since the edit opened, or the window becoming hidden, ends the edit instead.
  - An emptied field, the menu's "Use the browser’s name, “…”" and the settings row's trash drop the name with the Undo toast "“…” is called “…” again."; the browser's own name typed drops it with no toast.
  - The tile, its tooltip and accessible name, the cards, toasts and site rules name the profile by `Profile::shown_name`; the footer shows the browser's own name for it after the browser's, cut at `FOOTER_PROFILE` with the whole name above the tooltip saying what it is (`own_name_tip`).
- **Settings and folders are views in place of the grid, each a column of boxed groups.**
  - Settings: appearance as three icon segments and closing after a start; the grid's spacing and the list's order as icon segments; the managed profiles' mark; the browsers added by hand with a plus beside the label; the site rules (a rule whose profile is gone still shows and can be removed).
  - Then the profiles with a name of their own, and the data folder with a button that opens it ([launch.md](launch.md)).
  - Each icon segment names its choice by its word, in its tooltip and for assistive technology (`label`, `SPACING_CHOICES`, `SORT_CHOICES`).
  - The add form opens in a box of its own at the top of its group, under the plus, with Program, Data folder and an optional Icon (a preview, the path, a clear button and the chooser); after Add it closes and the Added toast shows.
  - The check of what Add names runs as a background task (`add_browser`, `await_check`, `checked`, [session.md](session.md)): while it runs the form stays as typed and further presses of Add do nothing; closing the form or leaving the view drops it.
  - A refusal in the form is one line under the fields, or two where it fits two; a longer one is cut in its longest word keeping its end (`fitted_longest_word`), with the whole in a tooltip, and any change to a field clears it.
  - A refusal naming a path knows where the path is in its line (`Refusal`), one explained from an error included (`edit_refusal`); too long for one line, the sentences before the path's own go above it, those after it below, and the path drops folder names to fit its sentence's line (`refusal_lines`), its whole in a monospace tooltip.
  - Every refusal in the settings is drawn this way, under the form or under its group.
  - Each added browser's icon is a boxed button whose menu offers "Choose an icon…" and "Use the default icon"; its program path drops folder names to fit, and a tooltip shows the program and the data folder whole.
  - A rule's domain is shown in its own letters (`Host::unicode`), cut in the middle keeping its end, with the domain whole and its ASCII form in a tooltip.
  - Profiles with a name of their own, in the order named: the profile's disc with its browser's 12 px badge, the name in a `LOCAL_NAME` column, an arrow, the browser's name for the profile and a trash; no browser name is text in the row, only in the tooltips of the disc, the profile name and the trash.
  - Folders: one row per folder with its icon, name, count, pencil and trash in one right-hand column, then the new-folder row; a refusal shows under the row it concerns.
  - The pencil turns the name into a field holding it, selected; Enter saves, Escape keeps the old name.
  - A folder name cut at its end shows whole in a tooltip; the icon chooser's heading is one line, cut at its end.
  - The icon chooser opens below the list, else above its row, else over what follows, so it covers neither its own row nor the new-folder row when the window has room (`chooser_top`).
- **The empty window shows where no profile is found, and says which of three things happened** (`alone`), with no search and no footer, the buttons alone in the corner.
  - No browser found: one sentence and "Add a browser by hand…", which opens the settings with the form open and the program field focused.
  - Browsers found and none has a profile: the browsers named, and that a profile made in one appears the next time the launcher opens.
  - Browsers found whose profiles could not be read: those browsers named, then a boxed row per failure with the browser's icon, its name and one short reason (`ReasonRow`); these failures draw no card of their own there.
  - A row's whole sentence of what to do shows below the row on hover and on keyboard focus (`Side::Below`) and is the row's description for assistive technology.
  - The two windows with browsers found show the footer's gear alone where it sits in the grid's footer, 12 px from the right edge and 8 px from the bottom, with no bar, hairline or folder button; its tooltip, ring and press are the footer's own (`Alone::gear`, `Picker::first_run_page`).
  - A sentence wider than `SENTENCE_MOST` wraps at the narrowest width that keeps its number of lines (`balanced`), since the text system has no balanced wrap.
- **The grid returns to its top when the query or the filter changes, and the filter is drawn only while a folder exists**; a filter on a folder since deleted falls back to every profile (`surviving`).
  - The filter is the small segmented control (28 px, 12 px labels, 14 px icons) at the right end of the grid's label line, centred on its label; with nothing pinned the line holds the filter alone, and an empty state draws it at the same place.
  - A line holding the filter does not scroll: it is drawn between the cards and the list, which starts under it, so the filter is always drawn and Tab always reaches it, after the cards; tiles pass under the line and never over it.
  - A line holding only a label, with no folder, is the list's first line and scrolls away with the tiles, so no empty line stays above them (`line_place`); the same scroll offset leaves every tile in place when the line changes between the two.
  - Scrolled tiles end in a soft edge: plain window colour 4 px under the fixed line's filter, or, where no line is fixed, 4 px under the top bar or under the cards while they show, then a 12 px fade from the window colour to transparent (`Under`, `edge_band`, `EDGE_GAP`, `EDGE_FADE`, `under_the_line`).
  - That edge comes in with the first 16 px scrolled (`edge_shown`), and a row the keyboard reaches rests below it, so the edge never covers the selected row or its ring.
  - Once the pinned section's last row has scrolled wholly under the line (`pinned_away`), "Pinned" goes and the filter slides to the line's start, its room opening to the whole line so folded folders come out of "N more" (`filter_room_at`, `filter_left`); back at the top it slides home.
  - Whatever the line's label and whatever starts the slide, the label shows only while the filter rests at the right end (`line_label`), so the two never overlap.
  - The slide is the kit's `transition` (220 ms), which adopts its end at once where the system asks for less motion; any other label, such as "3 profiles match", stays.
  - Beside a label it takes at most `FILTER_ON_LINE_MOST` and what the label leaves, else the line's whole width (`filter_row::room`); the segments that do not fit fold into "N more" (`kept`), which opens a scrolling menu of them ending above the footer and is drawn chosen while its folders hold the chosen one.
  - The filter starts 12 px under the top bar and the first tile row at y 86 (`line_top`); in the compact spacing the label line grows by 2 px, so the filter overlaps no tile (`label_line`).
  - Its rows' names take the label rule below at the row's room (`more_menu::label_room`), with the tooltip on hover and on the row the arrows reach.
  - A label wider than `FILTER_LABEL` is cut in its middle keeping half its room at each end (`fitted_halves`), so two folders with the same long start stay told apart; its full name shows in a tooltip on hover and at once on keyboard focus.
  - With that menu open, the arrows, Enter and Escape act on it through the tile menu's commands.
- **The window has no title bar from the system on any system: on Linux and Windows it draws its own minimise, maximise (restore while maximised) and close at its top right, and on macOS the system's own buttons sit inside it at the top left** (`Controls`).
  - `platform::controls` names the system's kind, and `frame::buttons`, `leading` and `double_press` decide what each kind gets.
  - The grid's top and a view's header are one bar, `BAR` tall from edge to edge, whose only margin is a hairline drawn over its last row (`bar_line`), so a button's fill stops above it.
  - In the grid the bar holds the search with no box of its own, `SEARCH_BAR` wide with 16 px inside, then a drag area, then the buttons; in a view, "Profiles Esc" at the left, the title centred and the buttons.
  - The launcher's own buttons are `BAR`-wide squares side by side, flush with the top and right edges: in the bar, and alone in the corner of the empty windows, where a card starts 12 px under them.
  - Hover fills the whole square with the hover fill and the primary glyph, close with the error fill and its on-colour; close's outer corner follows the kit's window corner (`window_corner_radii`), square while the launcher sets no window radius.
  - The tooltip ("Minimise", "Maximise" or "Restore", "Close" with its key, Primary+Q) opens below; they are not Tab stops and draw no focus, since the system's keys do the same.
  - On Linux the launcher asks for its own decorations and acts on a press itself (`minimize_window`, `zoom_window`, and close through `Picker::close`, as Alt+F4); on Windows it marks each button and the drag areas with the library's `window_control_area`, and the system acts, which gives Windows its own maximise behaviour and Snap.
  - On macOS the title bar is transparent and the window owns its drag (`app_owns_titlebar_drag`); the buttons are at the kit's x of 9 px, centred in the bar.
  - There the grid's bar and a view's header start at the 80 px the kit's own title bar keeps for them; an empty window's card starts below them.
  - A press and drag moves the window on the drag areas (`drag_area`); a double press maximises or restores on Linux, does what the person chose for a title bar on macOS (`titlebar_double_click`), and is the system's on Windows.
  - The drag areas: the grid's whole bar, where the list never scrolls; a view's whole header; and an empty window's whole background.
  - Every control, text, row and card over a drag area occludes it (`over_drag`, `occlude`), each card on its own, so the gutters beside the cards stay draggable.
  - While a menu or the icon chooser is open, Windows' marks are dropped (`marked`), since the library's hit test for them looks through a menu's catcher, so a press there only closes the menu, as on Linux.
- **Where the library draws the window's frame (Linux with its own decorations: a 20 px shadow and a 1 px edge on every side not against the screen's edge), the content keeps its size** (`frame.rs`).
  - The window opens at the content's size and grows by its frame before its first draw (`draw_frame_around`), so the default content is 796 by 580; the recorded geometry is the content's size (`frame`), so a size recorded either way opens as the content it held.
  - On Wayland, where the frame is certain, a recorded geometry is fitted into each display less the frame (`room_for_content`); everywhere the size the window grows to with its frame is capped at its display's size (`within`); its position is not moved.
  - The minimum is set before the window exists, so it is counted as each system counts it (`least_size`): Wayland over the visible frame, X11 over the whole window with its shadow.
  - Every width, room and layer edge is taken from the content's bounds (`placement::content`), not the window's: the columns, the filter's room, a card's text, the menus, the icon chooser and the tooltips.
- **The window opens at the recorded size and position, fitted onto the display that holds that position or else the primary one** (`fit`), and the display the fit chose is passed to the window, so fitting and opening agree.
- **A change of size or position is recorded `SETTLING` after the last one, or at close while one is pending, and never while the window is maximised or full screen** (`settle`); nothing is recorded while the database is unavailable (`record_pending`).
- **Each activation after the first reads the profiles and the database again** (`Activations`), and the window redraws only when what is shown changed.
- **A `changed` request reads the database again without bringing the window forward** ([instance.md](instance.md)): `Picker::store_changed` reaches the window through its handle, since the theme needs it, and `read_store_again` applies a changed theme at once and redraws; spacing, the list's order, folders, pins, rules and names follow from the session.
  - What the person is in the middle of stays: the search, the selection, a profile's name being typed, an open tile menu, the folders view's rename and icon chooser and a browser's icon menu (`keep_what_remains`).
  - A rename or an icon chooser whose folder is gone and an icon menu whose browser is gone close, and the keyboard goes to the same control on the row that takes the removed row's place, else the row above, else the new-folder icon or the add-browser button, as after a delete in the window; an open tile menu takes the new layout's lines; a folder filter whose folder is gone shows every profile (`surviving`).
  - The reads the session asks for are started whether or not what is shown changed, since a new profile's browser can need reading when the store itself holds nothing new.
  - `read_store_again` calls `Window::refresh` as well as `notify`: from a task reaching the window through its handle, `notify` alone left the X11 window undrawn until the next input.
- **The window opens at once and every read runs in the background** ([session.md](session.md)): profiles appear as each folder answers, typing filters what has arrived, and the selection stays on its profile; a selection the person has not moved follows the default after every answer that changes what is shown (`chosen`, `following`).
  - While the browsers are first being found or a folder never answered is being read, the grid's page shows in place of the empty window, with no empty-state sentence; the empty window shows only once every folder answered with no profile (`alone`).
- **While the browsers are first found, or a browser with nothing on screen yet is read, a neutral card in the message slot says so once that has taken `SHOWN_AFTER`, so a quick read draws no card** (`progress`, `Slot::Reading`).
  - Its icon is the kit's loader turning once a second, held still at 30 degrees where the system asks for less motion (the library's `with_animation`).
  - It says "Looking for the browsers on this computer…" while they are first found, then "Reading …" with their names while no browser has answered, then "Still reading …" with the browsers left and that their profiles appear when they answer.
  - Its sentences take the card rule below, so a long browser name wraps the card to two lines.
  - A read of a browser whose earlier profiles are on screen, and finding the browsers again, show no card and move nothing until `SLOW` passes.
  - Once any read has gone `SLOW` without an answer, counted from when it was handed to the executor, the card names those reads alone: they have not answered for 30 seconds and their folders may be on a drive that is slow or not connected, with the clock icon and a dismiss (`Slot::Slow`).
  - Finding the browsers that long says "Looking for browsers has taken over 30 seconds. A folder may be on a drive that is slow or not connected."
  - Dismissing it hides it for those reads and keeps waiting (`dismissed`).
  - The card goes when the reads answer, and the grid moves up by the card's room in one step, with no slide.
  - Timers wake the window at `SHOWN_AFTER` and `SLOW` after a read is asked for (`watch`), and each answer redraws it.
- **A window that cannot open ends the program with status 1 through `process::exit`**, after the claim is released, because `cx.quit` ends with status 0 on macOS.
- **Everything the window tells the person is a card under the top bar** (`message_view::card`).
  - The cards: a database that could not open or that this launcher stopped following, asking the person to close and reopen it (`notice::unreadable`), a start that failed, a refused link, a change not kept, browsers still being read, each folder not read, each Firefox-family profile skipped, a claim not made, the font not loaded, a pending link.
  - A browser not read is told in the launcher's own words (`reading::unread`): one short reason per kind of failure and a sentence naming the browser, its folder and what the person can do; no text of a library or the system reaches the window.
  - A skipped profile's card is neutral, as the link card is, and dismissible; a dismissed one stays hidden while the same profile stays skipped (`Picker::dismissed`).
  - Cards stack in that fixed order (`stacked`); a card about a moment (a start, a refused link, a change, the link) has a dismiss button, and one about a state that still holds has none.
  - A text card is in the launcher's words, a lead in the error colour and a sentence with typographic quotes and apostrophes (`notice.rs`); the error's cause, its sources written as sentences (`explained`), shows in a wrapping tooltip on hover.
  - A text card too long for one line wraps to two (`text_lines`, counted by the text system's own wrapping, `card_lines`): 52 px tall instead of 40, its icon and dismiss at the first line; past two lines it ends in `…` and its tooltip shows the whole text and the cause (`card_tip`).
  - Cards stack `SPACE_M` apart, and the grid moves down by their total height, scrolling its last rows where they no longer fit.
  - A card that quotes refused text cuts the quotation in its middle to the room the rest of the sentence leaves, so what a link must start with always shows (`fitted_message`, `address::fitted_middle`).
  - The room a card's text or address gets is computed from the same named sizes the card is drawn with (`body_room` beside `card`, `CARD_INSET`, `CARD_GAP`, `CHECK_INSET`, `CHECK_GAP`).
  - While any card shows, the space above the label line, the zone label and the separator take their compact spacing, so with one card every profile of the default window still fits.
  - A refusal inside a view shows in place and says what to do (`folders.rs`, `preferences.rs`); where the grid is empty under a blank query, one sentence says why, with at most one action (`empty_state`); a folder it names is cut to its first `LONGEST_FOLDER_NAME` code points of whole letters.
- **The link card shows the address on one line: the scheme, the domain in full-strength text at medium weight, then the port and path in the secondary colour** (`address::fitted`); any user name and password are left out of what is shown, and the browser still receives the link whole.
  - A long address is cut in its path with an ellipsis, measured with the text system, and never in its port; the domain is the link's host as the parser gives it, an internationalised one in its ASCII form, the form a site rule is kept by.
  - A domain longer than the room is cut at its left with an ellipsis, so its end, the part that names the site, stays readable.
  - The checkbox "Always use this profile" and Alt+A tick it; opening a profile by any way carries the link and, ticked, saves the site's rule through `Session::launch`. A start that failed keeps the link and the checkbox.
  - A newer link replaces it, with the checkbox ticked when the link's rule was removed and clear otherwise ([instance.md](instance.md)).
- **A picture or browser icon is resized in the program to the size it is drawn at, times the window's scale factor** (`Images`), because the graphics card shrinking a 128 or 960 px icon to 18 px skips most of its pixels.
  - A profile's picture is read from its file and decoded here, once per size, and nowhere else (`read_picture`, [chromium.md](chromium.md)); one that does not decode shows the initials, with no card, on the colours the browser gives behind it, else on the launcher's own.
  - A drawing is kept per drawing, colours, size and scale factor, so the launcher's own colours follow the theme.
  - A raster is shrunk with Lanczos3 on premultiplied colour and never enlarged; an SVG icon is rasterised by the library at that size; each result is kept per image, size and scale factor, and dropped with the catalog's pictures or when the scale factor changes.
- **The window carries the launcher's app id and icon**: its `app_id` is the one the desktop entry names as `StartupWMClass` ([packaging.md](packaging.md)); the icon is `brand/icons/128.png`, compiled into the program.

## How it works

- **The keys**: arrows move the selection; Enter opens it and Shift+Enter opens it in a private window; Alt+A ticks "Always use this profile" while a link is pending; Primary with 1 to 9 opens the numbered pin; Escape clears the query and does nothing on a blank one.
  - Primary+K, the Menu key and Shift+F10 open and close the tile menu; in it, arrows, Enter and Escape act on the menu; Primary+P pins or unpins, Primary+M opens the move submenu and F2 renames, with the menu open or not.
  - Primary+comma opens the settings and Primary+Shift+F the folders, from any page; Escape in a view returns to the grid.
  - Primary+Q closes the window from any page, through the path the close button and the system's close take (`Command::Close`, `Picker::close`, [instance.md](instance.md)); Escape closes nothing, in the empty window included.
- **Every run of the launcher by a session, whatever the change, is off the person's screen with a data home of its own, and its screenshots are looked at.**
  - The run's own data home keeps it from the person's `instance.port`, which would raise their open window instead, and from their database, which it would write geometry into.
  - Link the person's `~/.local/share/applications`, `~/.local/share/icons` and `~/.local/share/flatpak` into `<scratch>/data/applications`, `<scratch>/data/icons` and `<scratch>/data/flatpak` first: `share_dirs` finds browsers installed for one user through the first and last, and their icons through the last two.
  - Reading the machine's browser folders is fine.
  - Run `env -u WAYLAND_DISPLAY XDG_DATA_HOME=<scratch>/data xvfb-run -a -s "-screen 0 1280x800x24" <command>`, then take the screen with `import -window root <file>.png` and read the picture.
  - GPUI draws under Xvfb with software rendering; its DRI3 warning is harmless. A window that starts and stays up proves nothing about what it draws.
  - `xdotool key` sends function keys with Alt held on Xvfb's keymap, so F2 is sent by its keycode through XTest instead.

## Deliberate limits

- **Where the machine has Noto Sans installed at normal width, the text system draws the installed face**, which may be another version of the same design; otherwise it draws the embedded one.
- **A browser's colours carry no contrast floor**: initials or a glyph on them read as well as the browser made them, and a pale disc can sit close to the window's own fill.

- **On macOS the system's buttons have one place on every page**, set when the window opens: centred in the bar, which the grid and a view's header share; the kit moves them only through a call that names macOS.
- **On X11 without a compositor the library falls back to the system's decorations**, so a window manager there draws its title bar beside the launcher's buttons, and the minimum keeps room for a frame that is not drawn.
- **Positions are what each system reports**: Wayland reports no change of position and no primary display, X11 treats all monitors as one, and on macOS, where a position is counted from the corner of its own display, a window left on a display other than the primary may open on a different one.
- **The interactions the view draws (the tile menu, the icon chooser, tooltips, the keys) and those the kit handles (focus, Tab, the file chooser) have no automated test**; they are checked by driving the window off-screen.
- **The selected tile, the tile menu's highlighted row and the icon chooser's cursor are not announced as the focus**: the library reports an active descendant only under a focused ancestor, and the search field, which holds the focus, is not theirs. Their selected state is exposed, and the cursor moves without a focus event.
- **The approved edges of the fields, the switch when off and the scrollbar thumb, and the chosen segment's fill and soft edge, stand under 3:1 against their surroundings by the project owner's decision**; these controls are known by their text, icon and place.
- **The library's scrollbar is 16 px wide** (`gpui-base`'s fixed constants); it meets the 24 px rule by its spacing alone, as no other target lies within reach of it.
- **The library's toast keeps its own type**: a 14 px message and a 24 px button, under the 28 px target the launcher's own buttons keep, and an invisible first Tab stop on the stack.
- **Two links on the command line are refused together**, with one card saying to open them one at a time.
- **The link card shows an internationalised domain in its ASCII form, and its path as the parser gives it**: the card is where a person chooses the profile a site opens in and whether to always use it, and look-alike letters in a Unicode domain would mislead exactly there.
