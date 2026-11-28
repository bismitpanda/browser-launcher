# Single instance and links

How one launcher holds the window while a second start hands its request over: the claim file, the request lines and the reply, telling the window its database changed, how requests reach the window, what closes it, and how a link arrives and is opened by its site's rule or asked about. Paths are relative to the repository root.
What a link may be is in [launch.md](launch.md), the window that shows it in [window.md](window.md), how each system hands a link to the launcher in [packaging.md](packaging.md); see also [AGENTS.md](../AGENTS.md).

## Code map

| Concern            | Where                                                                                                                                                                               |
| ------------------ | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Claim and requests | `crates/core/src/instance.rs` → `claim`, `tell_changed`, `keep_launcher_dir_private`, `close`, `Claim`, `ClaimError`, `Holder`, `Token`, `Request`, `Refusal`, `Requests`, `CLAIM_FILE`, `REPLY`, `LONGEST_REQUEST`, `LONGEST_LINE`, `REPLY_WAIT` |
| Private folder     | `crates/core/src/locate.rs` → `Privacy`; `crates/platform/src/unix.rs` → `UnixPrivacy`; `crates/platform/src/windows.rs` → `WindowsPrivacy`                                     |
| Command line       | `crates/app/src/link.rs` → `Arguments`, `arrival`, `Arrival`, `handed_over`, `reached`, `Reached`, `closes_after_start`; `crates/app/src/notice.rs` → `refused_link`, `handed_refusal` |
| Arriving link      | `crates/core/src/session/selection.rs` → `arriving`, `Arriving`; `crates/core/src/session/arrival.rs` → `receive`, `deliver`, `arrive`, `Delivered`, `Asking`, `Opening`; `crates/core/src/store.rs` → `Store::open_reading`, `Store::forget_rule` |
| Wiring             | `crates/app/src/main.rs` → `main`, `answered_within`, `told_aside`, `Starting::held_open`, `answer_within`, `answer`, `act`; `crates/app/src/link.rs` → `Opened`, `BARE_START_GRACE`; `crates/app/src/picker.rs` → `answer`, `deliver`, `show_link`, `overdue`, `Answer`, `close`, `release` |
| Tests              | `crates/core/src/instance/tests.rs`, `crates/core/src/session/tests.rs`, `crates/platform/src/unix.rs`, `crates/app/src/link/tests.rs`                                            |

## Rules

- **A start without a link claims before the session exists**, so a plain second start ends before it opens the launcher's database or reads any profile (`main`).
  - A start with a link opens the database first, for reading only, since its site's rule decides whether the port is used at all; it keeps the launcher's folder private before that open, as a claim does.
- **The claim is a file in the launcher's folder, `instance.port`, of one line: the port on the loopback address the running launcher listens on, a space and a token** (`CLAIM_FILE`).
  - It is plain `std::net`, the same on every system, so it lives in `core`.
- **A request counts only when its line starts with the claim's token**, so another user of the machine, who can reach the loopback port but not read the claim, cannot make the launcher start, show or raise anything.
  - The token is 16 bytes from the operating system's secure random source through the `getrandom` crate (`Token::new`); it is compared without branching on its bytes and never written into a message, an error or a log.
  - When no randomness can be had, no token can be made, and the launcher runs unclaimed with that reason (`ClaimError::NoRandomness`).
  - A line with another token, none, or the old format of a port alone is ignored like any line that is no request: no reply, nothing reached.
  - A claim file naming no token is stale, as one naming no port is, and the claimant takes it over.
  - A process running as the same person can read the claim and so can always hand the launcher a link; that is how links arrive, and it is no boundary.
- **The launcher's folder, which holds the claim and the database, is readable by this person alone** (`Privacy`, which `platform` provides).
  - On Linux and macOS the folder is set to mode 0700 at every claim, narrowing one that already exists, and the claim file to 0600 before it holds the token; a failure is its own case (`LauncherDirUnprotected`) and leaves the launcher unclaimed.
  - `blauncher` keeps the folder private the same way at each run, without a claim (`keep_launcher_dir_private`), and a failure refuses its command ([cli.md](cli.md)).
  - On Windows the folder sits under the per-user local application data folder, whose access control already admits only this person, the system and administrators; that is what is relied on there.
- **A second start sends one request line and must read the launcher's fixed reply** (`REPLY`) within `REPLY_WAIT`; only then does it exit, with status 0.
  - Anything else (no file, a number that is no port, nothing listening, a program that is not the launcher on a reused port, no reply) and it takes the claim over and opens its own window.
- **The holder serves each connection on a thread of its own**, so one idle connection cannot make a live holder look stale.
- **A request is `show`, `open <link>`, `unruled <link>`, `refused <case>` or `changed`** (`Request`); a refused one carries a fixed case (`Refusal`) and no text from the command line or the connection.
  - `open` is a link for the window to ask about with "Always use this profile" clear; `unruled` is a link whose rule the sender removed, asked about with it ticked, and carries no reason.
  - No request starts a browser: a link its rule opens never reaches the port.
  - `changed` carries no data: it tells the holder that another program committed to the launcher's database ([store.md](store.md)). It is token-checked and answered with `REPLY` like the others.
  - `tell_changed` is the sending side, for a program that edits the database, `blauncher` ([cli.md](cli.md)): it sends `changed` to the holder the claim names, and does nothing, creating no file or folder, when there is no claim or no holder answers. It reports whether a holder answered.
  - The holder parses an `open` or `unruled` line through `Link` again; a line it does not read gets no reply.
  - `LONGEST_REQUEST` is the word `unruled` and the longest link, so every request a second start makes fits; the holder reads a line up to `LONGEST_LINE` and drops a longer one unanswered, and a reply is read up to `LONGEST_REPLY`.
- **Requests reach the window through `Requests`**, a queue under a `Mutex` with the waker of the app's `answer` loop, holding each request from the port and each link the system hands over by callback (`Reached`); a request the window must show raises and activates it (`Picker::answer` says which).
  - On `changed` the window reads the arrangement and the settings again and redraws, without coming forward or taking focus (`Picker::store_changed`, [window.md](window.md)); before any window opens, the session reads them again and no window opens for it (`Session::arrive`).
  - The kit's own channel is `#[doc(hidden)]`, so the queue is plain `std` and polled with `future::poll_fn`.
- **Closing always closes, and opens nothing** (`instance::close`, through `Picker::close`): whether the person closes the window, a start closes it or the application quits, the holder stops answering, every request waiting is dropped, and the claim is released before the window is removed.
  - No waiting request of any kind holds the window open: a link from the port or the system, `show`, a refusal or `changed`; the link the window shows goes with it.
  - `Holder::release` deletes the file only while it still names this launcher's port.
- **A link whose site has a rule is opened by the program that receives it, which then ends** (`Session::receive`, `main`): a start with a link opens the database for reading and, when the site has a rule, reads the browsers for at most `SHOWN_AFTER` and starts the rule's profile with the link, whether a launcher runs or not.
  - The reads run on threads of their own, since no UI library runs yet (`answered_within`); a read still out when the start goes on to a window is abandoned (`Session::abandon_reads`) and the window asks for it again.
  - Where the system hands a link to the running launcher by callback (macOS), the launcher opens it by its rule the same way: a link whose rule's browser is still read is held unseen until it answers or `SHOWN_AFTER` passes (`Picker::holding`, `Answer::Held`, `Picker::overdue`).
- **Opening a link by its rule records nothing**: no use, no profile last used for the site and no word to an open window (`Session::deliver`); only a profile opened from the window is recorded ([session.md](session.md)).
  - The database file is left byte for byte as it was, its modification time included: the start opens it read-only (`Session::open_reading`, [store.md](store.md)), and a read-only handle writes nothing at its open or its close.
- **What a rule does with a link is decided by one pure function, `arriving`**: start by the rule when its profile is in the catalog, ask when the site has none, and otherwise the rule cannot be used (`Arriving::Unusable`).
  - A rule cannot be used when a refresh dropped it, its folder read whole without that profile; when its profile is missing because its browser's profiles could not be read this time; and, through `Session::arriving`, when its browser is still read once the time is up (`Session::awaits`).
- **Every rule that cannot open its link is removed, and the link goes to the window with "Always use this profile" ticked**, so the profile the person picks opens the link and becomes the site's rule; this is the only way a link that had a rule reaches the window.
  - A rule whose profile fails to start is one of them: its start's error is dropped (`Session::deliver`).
  - The window shows the link with the box ticked and no card saying why.
  - The removal opens the database for writing, after a checked copy, and takes the rule out of the file even when reconciling had already dropped it in memory (`Store::forget_rule`); the session forgets it was dropped, so a later link for the site is asked about with the box clear.
  - A second start hands the link over as `unruled`, and the open window reads the database again; a start that holds the claim opens its own window with the link.
  - A removal that could not be written shows "Not kept", or goes to standard error from a second start (`told_aside`).
- **A link whose site has no rule is asked about with the box clear**: a second start hands it over as `open`, and a start that holds the claim shows it in its own window; a new link leaves earlier cards as they are.
- **At start, what arrived and every request already waiting are folded into one `Opening`** (`Session::arrive`, `Opening::delivered`); a window opens only when one of them needs it, and when none does the holder stops answering, takes what slipped in, and the program ends with no window.
  - A link the system hands over by callback is decided inside the application's run, before any window opens, after waiting for its rule's browser for at most `SHOWN_AFTER` (`answer_within`); such a link still starts the library's connection to the display.
  - A start with no argument opens its window and keeps it (`Opening::started_plainly`), except where the system delivers links by callback (`links_by_callback`, which `platform` states: macOS alone).
- **A launcher that cannot make the claim opens its window and says why** (`Claim::Unclaimed`); a second start then opens a second window.
- **The command line takes one optional link** (`Arguments`, through `clap`): a link that parses arrives as above; text that does not, or more than one argument, opens the window with a card saying why, and reaches no browser (`arrival`).
  - A second start hands its link over as `open`, a link too long as the too-long case, any other refused argument as the not-a-link case and more than one argument as the several-links case, which the open window shows as a fixed card (`handed_over`, `handed_refusal`).
- **A pending link is shown in its card ([window.md](window.md)), carried by every way of starting a profile, replaced by a newer one and dropped by dismissing its card**; after the start that delivered it, the window closes whatever the setting says (`closes_after_start`).
- **A link the system hands over by callback is decided by its rule in the launcher it reaches**: `on_open_urls` pushes each URL that parses as a link into `Requests`, and a link too long as its refusal (`reached`). In the pinned GPUI only macOS calls it; it is registered on every system, and Linux and Windows pass a link on the command line.
  - On a system that delivers links by callback, a start with no argument may be the system starting the launcher for a link. The pinned macOS platform calls the launch closure from `applicationDidFinishLaunching:` and the callback from `application:openURLs:`, and AppKit orders the two, so that start decides both ways.
  - A link already waiting when the launch closure runs is folded in before any window opens (`main`); when its rule started it, the session is dropped, the claim released and the process ends through `process::exit`.
  - A window opened with nothing to show that, within `BARE_START_GRACE` and before any key or press in it, receives a link its rule starts, closes (`Answer::Close`); it was opened only for that link.

## Deliberate limits

- **Two first starts at the same moment can both hold**; the later file wins, and the other launcher keeps its window without a claim.
- **A launcher killed without closing leaves `instance.port` naming a dead port**, and the next start takes it over.
- **A URL the system's callback hands over that is not a link is dropped without a line.**
- **An argument that is not UTF-8 is refused by the command-line parser**, which ends with status 2 and opens no window.
- **The callback, at a cold start and into a running launcher, and the quit path are driven by the system on macOS only**, and only CI's macOS job runs that build; neither is confirmed on a machine.
- **On macOS a launcher started from the Dock and left untouched closes when, within `BARE_START_GRACE`, a link its rule starts arrives**, since it cannot be told from one the system started for that link.
- **A request that arrives while the window closes or the application quits is lost**, as is the link the window shows; the person opens it again.
- **A rule whose profile does not start says nothing of why**: its link comes back ticked, and the start's error reaches neither the window nor standard error.
- **A database left unclean by a crash with no launcher running is repaired by the first start that reads it**, link or not, since a read-only open refuses such a file.
- **A second start with a link opens the database before it can hand anything over**, and with a rule reads the browsers too, so it ends later than a plain one.
- **Whether a minimised window comes back when a second start raises it is unconfirmed on Linux and macOS.**
