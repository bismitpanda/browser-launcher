# Launch

How a browser is started in a profile: the argument list, the link type that guards what reaches it, the system's limits on what a path may hold, and the detached start on each system, which also opens the launcher's data folder in the system's file manager. Paths are relative to the repository root.
Where a profile's command and arguments come from is in [browsers.md](browsers.md) and [catalog.md](catalog.md), how a link arrives in [instance.md](instance.md); the invariants these follow are in [AGENTS.md](../AGENTS.md).

## Code map

| Concern          | Where                                                                                                                                                         |
| ---------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Argument list    | `crates/core/src/launch.rs` → `arguments`, `launch`, `LaunchRequest`, `Starter`, `StartError`                                                                 |
| Launch arguments | `crates/core/src/table/entry.rs` → `launch_arguments`, `LaunchArguments`, `ProfileSelector`; each entry's `launch` in `crates/core/src/table/known.rs`        |
| Link             | `crates/core/src/launch/link.rs` → `Link`, `LinkParts`, `LinkError`, `LONGEST_LINK`, `shortened`, `printable`, `HostError`; `crates/core/src/launch.rs` → `Host`                                        |
| System limits    | `crates/core/src/limits.rs` → `SystemLimits`, `Limits`, `path_fits`, `PathError`, `fitting`; each system's bounds beside its starter in `crates/platform/src/linux.rs`, `crates/platform/src/macos.rs` and `crates/platform/src/windows.rs` |
| Detached start   | `crates/platform/src/start.rs` → `start_detached`; `crates/platform/src/unix.rs` → `UnixStarter`; `crates/platform/src/windows/starter.rs` → `WindowsStarter` |
| Opening a folder | `crates/core/src/launch.rs` → `FolderOpener`, `OpenFolderError`; `crates/platform/src/linux.rs` → `LinuxOpener`; `crates/platform/src/macos.rs` → `MacosOpener`; `crates/platform/src/windows/starter.rs` → `WindowsOpener` |
| Tests            | `crates/core/tests/launch.rs`, `crates/core/src/limits/tests.rs`, the stand-in tests in `crates/platform/src/unix.rs` and `crates/platform/src/windows/starter.rs`, and each system's limit tests in its own file |

## Rules

- **The argument list is the command's leading arguments, then the profile selector, then the private-window flag when the launch asks for one, then the link as one last argument** (`arguments`).
  - The selector is joined into one argument (`--profile-directory=<key>`) or given as a flag and a value (`--profile`, then the folder), as the entry's `ProfileSelector` says.
  - A table entry's arguments are its own, so a browser with another private flag says so in its entry; an unlisted browser or one added by hand takes its family's defaults (`launch_arguments`).
  - The arguments are handed to the system as a list; no shell splits or expands them.
- **A `Link` is built only by parsing, and parses only as an `http` or `https` URL**; the argument is the parsed URL's own text, normalised by the `url` crate, never the text as given.
  - A refusal names the text quoted, escaped and shortened to 80 characters around an ellipsis (`LinkError`, `shortened`).
- **A link is at most `LONGEST_LINK` characters, counted on the parsed text the browser receives**, which is ASCII with every other letter escaped, so a character is a byte; a longer one is refused as `LinkError::TooLong` at every entrance ([instance.md](instance.md)), with a card that names no number.
- **A starter is also its system's `SystemLimits`: the bounds on a whole path and on each name in it, counted in the system's own unit** (`SystemLimits::length`): bytes on Linux and macOS, UTF-16 units on Windows.
  - What a browser or the system bounds is never shown to the person; only the launcher's own bound, the folder name, is ([window.md](window.md)).
- **A path the person gives for a browser added by hand fits the system's bound on a whole path and on each name in it** (`path_fits`, `PathError`), checked when the edit is made ([browsers.md](browsers.md)).
- **A link splits into its scheme, its host, its port and the rest, leaving out any user name and password** (`Link::parts`), which the window draws apart ([window.md](window.md)); the browser receives the whole link.
- **A refused text is escaped for showing, whole, by `printable`**, and the window quotes and cuts it to the room it has.
- **A link's site is its exact host as the parser gives it** (`Link::host`): lower case, international names in their ASCII form, an IPv6 address in brackets, and no scheme, user, port or path, so `mail.google.com` and `docs.google.com` are two sites.
  - A `Host` is built only from a link, from a site typed into `blauncher` and read as the host of a link to it (`Host::from_str`, [cli.md](cli.md)), or read back from the launcher's database, where site rules and the last profile for a site are kept by it ([store.md](store.md)).
- **`start_detached` carries the detach invariant of [AGENTS.md](../AGENTS.md) on each system**: on Linux and macOS the browser leads a process group of its own (`process_group(0)`); on Windows it gets `DETACHED_PROCESS` and `CREATE_NEW_PROCESS_GROUP`, so it opens no console.
- **A folder is opened by starting the system's own opener detached, with the folder as its one argument** (`FolderOpener`): `xdg-open` found on `PATH` on Linux, `/usr/bin/open` on macOS, `explorer.exe` in the Windows folder on Windows.
  - A Linux with no `xdg-open` on `PATH` is refused as `NoOpener`, naming the program, and the window shows the reason in place.
- **A missing program and a refused start are told apart** (`StartError`): no file, or a folder where the program should be, is `NoProgram`; anything the system refuses, a folder that cannot be searched included, is `Refused` with the system's reason.
- **Tests start a stand-in that records its arguments, never a browser**: `/bin/sh -c` on Linux and macOS; on Windows the test program itself, started again with `--exact` and the name of the test that started it, which then acts as the stand-in (`started_as_stand_in`).
  - PowerShell is no stand-in on Windows: started without a console, as every program the starter starts is, it fails to open the console and quits with code 0 before it runs anything.
  - The console check opens `\\.\CONOUT$`, which opens only in a program that has a console; a test starting the stand-in with a hidden console shows the check finds one.

## Deliberate limits

- **A started browser is never reaped**: on Linux and macOS one that exits stays a zombie until the launcher exits, which the launcher's short life bounds.
- **Opening a folder has no automated test**, because what it proves is a window of the system's file manager; it is checked by driving the launcher off-screen with a stand-in `xdg-open` ([window.md](window.md)).
- **The Windows starter and the macOS check of discarded streams are run by CI only** ([toolchain.md](toolchain.md)).
