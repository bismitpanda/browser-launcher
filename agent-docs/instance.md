# Single instance and links

How one launcher holds the window while a second start hands its request over: the claim file, the request lines and the fixed reply, telling the window its database changed, how requests reach the window, what closes it, and how a link arrives from the command line or from the system. Paths are relative to the repository root.
What a link may be is in [launch.md](launch.md), the window that shows it in [window.md](window.md), how each system hands a link to the launcher in [packaging.md](packaging.md); see also [AGENTS.md](../AGENTS.md).

## Code map

| Concern            | Where                                                                                                                                                                               |
| ------------------ | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Claim and requests | `crates/core/src/instance.rs` → `claim`, `tell_changed`, `keep_launcher_dir_private`, `Claim`, `ClaimError`, `Holder`, `Token`, `Request`, `Refusal`, `Requests`, `CLAIM_FILE`, `REPLY`, `LONGEST_REQUEST`, `LONGEST_LINE`, `REPLY_WAIT` |
| Private folder     | `crates/core/src/locate.rs` → `Privacy`; `crates/platform/src/unix.rs` → `UnixPrivacy`; `crates/platform/src/windows.rs` → `WindowsPrivacy`                                     |
| Command line       | `crates/app/src/link.rs` → `Arguments`, `arrival`, `Arrival`, `handed_over`, `closes_after_start`; `crates/app/src/notice.rs` → `refused_link`, `handed_refusal`                    |
| Arriving link      | `crates/core/src/session/selection.rs` → `arriving`, `Arriving`; `crates/core/src/session/arrival.rs` → `deliver`, `arrive`, `start_unasked`, `Delivered`, `Asking`, `Unruled`, `Opening` |
| Wiring             | `crates/app/src/main.rs` → `main`, `Starting::held_open`, `answer_within`, `answer`, `settle_held`, `act`; `crates/app/src/link.rs` → `Opened`, `BARE_START_GRACE`; `crates/app/src/picker.rs` → `answer`, `Answer`, `may_close`, `quit`, `release` |
| Tests              | `crates/core/src/instance/tests.rs`, `crates/core/src/session/tests.rs`, `crates/platform/src/unix.rs`, `crates/app/src/link/tests.rs`                                            |

## Rules

- **The claim is made before the session exists**, so a second start ends before it opens the launcher's database or reads any profile (`main`).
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
- **A request is `show`, `open <link>`, `refused <case>` or `changed`** (`Request`); a refused one carries a fixed case (`Refusal`) and no text from the command line or the connection.
  - `changed` carries no data: it tells the holder that another program committed to the launcher's database ([store.md](store.md)). It is token-checked and answered with `REPLY` like the others.
  - `tell_changed` is the sending side, for a program that edits the database, `blauncher` ([cli.md](cli.md)): it sends `changed` to the holder the claim names, and does nothing, creating no file or folder, when there is no claim or no holder answers. It reports whether a holder answered.
  - The holder parses an `open` line through `Link` again; a line it does not read gets no reply.
  - `LONGEST_REQUEST` is the word `open` and the longest link, so every request a second start makes fits; the holder reads a line up to `LONGEST_LINE` and drops a longer one unanswered, and a reply is read up to `LONGEST_REPLY`.
- **Requests reach the window through `Requests`**, a queue under a `Mutex` with the waker of the app's `answer` loop; a request the window must show raises and activates it (`Picker::answer` says which).
  - On `changed` the window reads the arrangement and the settings again and redraws, without coming forward or taking focus (`Picker::store_changed`, [window.md](window.md)); before any window opens, the session reads them again and no window opens for it (`Session::arrive`), and a `changed` waiting when the application quits is dropped.
  - The kit's own channel is `#[doc(hidden)]`, so the queue is plain `std` and polled with `future::poll_fn`.
- **Closing the window drops no accepted link.** Before the window closes, whether the person closes it or a start closes it, the holder stops answering and answers each request already waiting (`may_close`); one the window must show keeps it open, and otherwise the claim is released before the window is removed.
  - `Holder::release` deletes the file only while it still names this launcher's port.
- **Quitting the application drops no accepted link either** (`Picker::quit`, through `on_app_quit`): the holder stops answering, then each waiting link is started and the claim is released.
  - A link whose site has a rule starts in that profile; any other starts in the profile the window would have selected for it, the profile last used for its site, else the first pin, else the first of the list in the order the settings choose (`Session::start_unasked`), because no window is left to ask and a link the person clicked should open.
  - A start that fails there, or a link with no profile to open in, is written to standard error; a waiting `show` or refusal ends with the application.
- **What to do with an arriving link is decided by one pure function, `arriving`**: start it by its site's rule when the rule's profile is in the catalog, ask when the site has none, and ask with the reason when the rule names a profile the catalog lacks (`Session::arriving`).
  - A rule a refresh dropped, its folder read whole without that profile, counts as one naming a profile the catalog lacks.
  - A rule whose profile is missing because its browser's profiles could not be read this time is a case of its own (`Arriving::RuleUnread`), told apart from a profile no longer there.
  - All three entrances go through `Session::deliver`, which starts the profile with the link through `Session::launch` as an ordinary open does, so the use and the site's last profile are recorded; a rule is never removed by a failed start.
  - **At start** the link given and every request already waiting are folded into one `Opening` (`Session::arrive`); a window opens only when one of them needs it, and when none does the holder stops answering, takes what slipped in, and the program ends with no window.
  - That decision is made inside the application's run, before any window opens, since the reads are the UI library's tasks and exist only there; a link that needs no window still starts the library's connection to the display.
  - A link whose site has a rule waits, before it is decided, for the browsers to be found and the folder of the rule's profile to answer, for at most `SHOWN_AFTER` (`Session::awaits`, `answer_within` in `main`); a link without a rule is decided at once.
  - A ruled link still waiting after that opens the window with its link card and the reading card (`Asking::held`), and any profile the person opens takes the link.
  - When the folder answers, the link is decided as it would have been had the folder answered when it arrived (`Picker::settle_held`); a rule whose profile is gone or unread shows its card.
  - A start by the rule then leaves a window the person opened or used as it is, and closes a window that exists for that link alone and was not touched (`HeldIn`, `Opened::for_link`).
  - A start with no argument opens its window and keeps it (`Opening::started_plainly`), except where the system delivers links by callback (`links_by_callback`, which `platform` states: macOS alone).
  - **From a second start or the system's callback** the open window reads again and decides, and on a start by the rule stays as it is and does not come forward.
  - A link whose rule waits is held (`Picker::holding`) and decided when its folder answers (`Picker::take`); one still waiting after `SHOWN_AFTER` brings the window forward with its link card, as at start (`Answer::Held`, `Picker::overdue`). Closing or quitting decides every held link at once on what was read.
  - When the rule's profile is gone, unread or fails to start, the window opens or comes forward with the link pending and a card saying why (`Unruled`); a new link without a rule leaves earlier cards as they are.
- **A launcher that cannot make the claim opens its window and says why** (`Claim::Unclaimed`); a second start then opens a second window.
- **The command line takes one optional link** (`Arguments`, through `clap`): a link that parses arrives as above; text that does not, or more than one argument, opens the window with a card saying why, and reaches no browser (`arrival`).
  - A second start hands its link over as `open`, a link too long as the too-long case, any other refused argument as the not-a-link case and more than one argument as the several-links case, which the open window shows as a fixed card (`handed_over`, `handed_refusal`).
- **A pending link is shown in its card ([window.md](window.md)), carried by every way of starting a profile, replaced by a newer one and dropped by dismissing its card**; after the start that delivered it, the window closes whatever the setting says (`closes_after_start`).
- **A link the system hands over by callback takes the same path**: `on_open_urls` pushes each URL that parses as a link into `Requests`, and a link too long as its refusal (`Request::for_link`). In the pinned GPUI only macOS calls it; it is registered on every system, and Linux and Windows pass a link on the command line.
  - On a system that delivers links by callback, a start with no argument may be the system starting the launcher for a link. The pinned macOS platform calls the launch closure from `applicationDidFinishLaunching:` and the callback from `application:openURLs:`, and AppKit orders the two, so that start decides both ways.
  - A link already waiting when the launch closure runs is folded in before any window opens (`main`); when its rule started it, the session is dropped, the claim released and the process ends through `process::exit`.
  - A window opened with nothing to show that, within `BARE_START_GRACE` and before any key or press in it, receives a link its rule starts, closes (`Answer::Close`); it was opened only for that link.

## Deliberate limits

- **Two first starts at the same moment can both hold**; the later file wins, and the other launcher keeps its window without a claim.
- **A launcher killed without closing leaves `instance.port` naming a dead port**, and the next start takes it over.
- **A URL the system's callback hands over that is not a link is dropped without a line.**
- **An argument that is not UTF-8 is refused by the command-line parser**, which ends with status 2 and opens no window.
- **The callback at a cold start and the quit path are driven by the system on macOS only**, and only CI's macOS job runs that build; neither is confirmed on a machine.
- **On macOS a launcher started from the Dock and left untouched closes when, within `BARE_START_GRACE`, a link its rule starts arrives**, since it cannot be told from one the system started for that link.
- **A start by a rule at start that succeeded but whose use was not kept says so on standard error only**, since no window opens.
- **Whether a minimised window comes back when a second start raises it is unconfirmed on Linux and macOS.**
