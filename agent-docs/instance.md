# Single instance and links

How one launcher holds the window while a second start hands its request over: the claim file, the request lines and the fixed reply, how requests reach the window, what closes it, and how a link arrives from the command line or from the system. Paths are relative to the repository root.
What a link may be is in [launch.md](launch.md), the window that shows it in [window.md](window.md), how each system hands a link to the launcher in [packaging.md](packaging.md); see also [AGENTS.md](../AGENTS.md).

## Code map

| Concern            | Where                                                                                                                                                                               |
| ------------------ | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Claim and requests | `crates/core/src/instance.rs` → `claim`, `Claim`, `ClaimError`, `Holder`, `Request`, `Refusal`, `Requests`, `CLAIM_FILE`, `REPLY`, `LONGEST_REQUEST`, `LONGEST_REPLY`, `REPLY_WAIT` |
| Command line       | `crates/app/src/link.rs` → `Arguments`, `arrival`, `Arrival`, `handed_over`, `closing`, `closes_after_start`, `banner_line`, `handed_refusal_line`                                  |
| Wiring             | `crates/app/src/main.rs` → `main`, `answer`; `crates/app/src/picker.rs` → `may_close`, `release`                                                                                    |
| Tests              | `crates/core/src/instance/tests.rs`, `crates/app/src/link/tests.rs`                                                                                                                 |

## Rules

- **The claim is made before the session exists**, so a second start ends before it opens the launcher's database or reads any profile (`main`).
- **The claim is a file in the launcher's folder, `instance.port`, naming a port on the loopback address that the running launcher listens on** (`CLAIM_FILE`).
  - It is plain `std::net`, the same on every system, so it lives in `core`.
- **A second start sends one request line and must read the launcher's fixed reply** (`REPLY`) within `REPLY_WAIT`; only then does it exit, with status 0.
  - Anything else (no file, a number that is no port, nothing listening, a program that is not the launcher on a reused port, no reply) and it takes the claim over and opens its own window.
- **The holder serves each connection on a thread of its own**, so one idle connection cannot make a live holder look stale.
- **A request is `show`, `open <link>` or `refused <case>`** (`Request`); a refused one carries a fixed case (`Refusal`) and no text from the command line or the connection.
  - The holder parses an `open` line through `Link` again; a line it does not read gets no reply.
  - A request line longer than `LONGEST_REQUEST` is replaced by the too-long refusal before it is sent; a reply is read up to `LONGEST_REPLY`.
- **Requests reach the window through `Requests`**, a queue under a `Mutex` with the waker of the app's `answer` loop; each request is shown, and the window is raised and activated.
  - The kit's own channel is `#[doc(hidden)]`, so the queue is plain `std` and polled with `future::poll_fn`.
- **Closing the window drops no accepted link.** Before the window closes, whether the person closes it or a start closes it, the holder stops answering, and a request already waiting is shown instead of closing (`closing`, `may_close`); otherwise the claim is released before the window is removed.
  - `Holder::release` deletes the file only while it still names this launcher's port.
- **A launcher that cannot make the claim opens its window and says why** (`Claim::Unclaimed`); a second start then opens a second window.
- **The command line takes one optional link** (`Arguments`, through `clap`): a link that parses becomes the pending link; text that does not, or more than one argument, opens the window with a line saying why, and reaches no browser (`arrival`).
  - A second start hands its link over as `open`, and a refused argument as the not-a-link case, which the open window shows as a fixed line (`handed_over`, `handed_refusal_line`).
- **A pending link is named in a banner above the grid, carried by every way of starting a profile, replaced by a newer one and dismissible**; after the start that delivered it, the window closes whatever the setting says (`closes_after_start`).
- **A link the system hands over by callback takes the same path**: `on_open_urls` pushes each URL that parses as a link into `Requests`. In the pinned GPUI only macOS calls it; it is registered on every system, and Linux and Windows pass a link on the command line.

## Deliberate limits

- **Two first starts at the same moment can both hold**; the later file wins, and the other launcher keeps its window without a claim.
- **A launcher killed without closing leaves `instance.port` naming a dead port**, and the next start takes it over.
- **A URL the system's callback hands over that is not a link is dropped without a line.**
- **An argument that is not UTF-8 is refused by the command-line parser**, which ends with status 2 and opens no window.
- **Quitting the application without closing the window first (`on_app_quit` in `crates/app/src/main.rs`) releases the claim without showing the requests still waiting**, so a link handed over at that moment is accepted and dropped.
- **Whether a minimised window comes back when a second start raises it is unconfirmed on Linux and macOS.**
