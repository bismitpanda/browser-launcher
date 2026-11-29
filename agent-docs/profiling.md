# Profiling

How the launcher and `blauncher` are measured for time, CPU, memory and size with development tools only: the profiling build, the Docker pass on made-up machines, what a pass times and how it reads a frame, the profilers, and the size tools. Paths are relative to the repository root.
The release settings are in [packaging.md](packaging.md), running the launcher off-screen in a session in [window.md](window.md), the commands a pass times in [cli.md](cli.md), links and the second start in [instance.md](instance.md); see also [AGENTS.md](../AGENTS.md).

## Code map

| Concern                    | Where                                                                                                                       |
| -------------------------- | --------------------------------------------------------------------------------------------------------------------------- |
| Host side of a pass        | `scripts/profile.sh` (the profiling build, the image, the run folder, the container)                                        |
| Container side of a pass   | `scripts/profile/inside.sh` → `floors`, `starts`, `ruled_alone`, `session`, `cli_all`, `profiled`                           |
| Reading the screen         | `scripts/profile/inside.sh` → `wait_drawn`, `drawn`, `wait_change`, `wait_settle`, `act`, `shoot`                           |
| Image                      | `scripts/profile/Dockerfile`                                                                                                |
| Made-up machines           | `scripts/profile/fixture.sh`                                                                                                |
| Tables                     | `scripts/profile/summary.sh`                                                                                                |
| Profiler output as text    | `scripts/profile/digest.sh`                                                                                                 |
| Size                       | `scripts/profile-size.sh`                                                                                                   |
| Release settings           | `Cargo.toml` → `[profile.release]`                                                                                          |

## Rules

- **Profiling is development tooling: build settings, scripts and a container, never code in a crate and never a dependency of the workspace.**
- **The profiling build is the release program with its symbols kept**: `CARGO_PROFILE_RELEASE_STRIP=false CARGO_PROFILE_RELEASE_DEBUG=line-tables-only`, built by `scripts/profile.sh` into `~/.cache/browser-launcher/profile/target`, never the repository's `target`.
  - Line tables keep function names and lines for perf, samply and heaptrack. With them the launcher's full-LTO link peaks near 8 GB, against under 4 GB stripped, so fuller debug info does not fit beside anything else on a 14 GB machine.
  - Aborting on a panic ([packaging.md](packaging.md)) keeps the `.eh_frame` unwind tables, which perf and samply walk; it drops the landing pads and `.gcc_except_table`.
  - Both programs are built in one command, `-p browser-launcher-app -p browser-launcher-cli`, as the release workflow builds them; `--no-build` uses what is there.
- **`scripts/profile.sh` is the one command of a pass**: `--profiler none|perf|samply|heaptrack`, `--sizes`, `--runs`, `--scenarios`, `--cpus`, `--memory` and `--no-build`, each with the default this doc gives; `scripts/profile-size.sh` takes nothing.
  - A pass's numbers hold only while the host runs nothing heavy: a build on other cores still shares the disk and the memory bus.
- **A pass runs in Docker, never on the host**: the image `browser-launcher-profile` (Ubuntu 26.04), a container capped at 4 cores and 6 GB (`--cpuset-cpus 0-3`, `--memory 6g`, `--memory-swap 6g`), `--rm --init`, `--network none`, the person's uid, and nothing installed on the host.
  - The repository and the two programs are mounted read-only, the program at `/opt/browser-launcher`; the run folder, `~/.cache/browser-launcher/profile/runs/<time>-<profiler>/`, is the one writable mount.
  - perf and samply carry `cap_perfmon,cap_ipc_lock` as file capabilities, and the container gets `--cap-add PERFMON --cap-add IPC_LOCK` and nothing wider, so they record whatever the host's `kernel.perf_event_paranoid` is; without the added capabilities the kernel refuses them.
  - samply comes from its release, pinned by version and sha256 in `scripts/profile.sh`; everything else in the image is Ubuntu's.
- **Every measurement runs on a made-up machine that `fixture.sh` writes into the run folder, and never on a real browser's folder, the person's launcher folder or a real browser.**
  - A machine has its own home, `XDG_*` folders and `PATH`; its 30, 600 or 3,000 profiles are half Chrome (`Local State`), three tenths Firefox and the rest Zen (`profiles.ini`), each in a folder of its own.
  - Names are invented from word lists in plain and accented Latin, Greek and Cyrillic letters, every eleventh long enough to wrap; every third profile has an address under `.example`, every fourth Chrome profile a picture drawn by ImageMagick, every ninth is managed.
  - Its launcher database is seeded through `blauncher`: light theme, three folders, four pins, one name of its own and a rule sending `ruled.example` to one Chrome profile.
  - Each browser is a stand-in script that appends its start time in microseconds and its arguments to `launches.log`.
- **`--profiler none`, the default, times each step bare at 30, 600 and 3,000 profiles, `--runs` times (15 by default), into `out/timings.tsv`, and `summary.sh` reports the median, the quartiles, the least and the most of each.**
  - `floors`: the stand-in's own start, one `xdotool` key and one read of the screen, the costs every other number carries.
  - `starts`: a plain start, and a start with a link that has no rule, each to its first drawn frame and to its settled screen, with the process's CPU and threads at that moment.
  - `ruled`: a link with a rule and no launcher running, to the stand-in's start and to the program's exit.
  - `session`: in one running launcher, a ruled link from a second start, an unruled link handed over by a second start, typing three letters and clearing them, opening and leaving the settings, a pin toggled with Primary+P, and the mouse wheel from the grid's top to its end.
  - `idle`: a launcher left open and untouched after its start settles, its processor time over `IDLE_SECONDS` (60) in `IDLE_ROUNDS` (3) windows, as milliseconds and as a share of one core, from `schedstat` and from the process's own counters in `/proc/<pid>/stat`.
  - `cli`: every reading and writing command of [cli.md](cli.md), in pairs, or from `browser add` to `browser remove` for a browser added by hand, that leave the database as they found it, each timed with its processor time and its peak resident memory, and `profile open` also to the stand-in's start.
  - `browser edit --data-dir` in the `cli` pass moves that browser between two made-up folders with `--stored carry`, so nothing is asked.
  - A command's processor time is the shell's own `times` for its children, before and after, so it holds `blauncher` and the `/usr/bin/time` around it, to the millisecond.
- **The screen is read from Xvfb's framebuffer file (`-fbdir`), with `cmp`, about once a millisecond while waiting for a change and every 10 ms while waiting for quiet.**
  - The first drawn frame is the first moment a band of the row at y 300 is neither the black root (`-br`) nor the black the window is mapped with, which differs from the root only in each pixel's fourth byte.
  - A step is settled once nothing below the top 60 rows changed for 600 ms, and it is timed at its last change; the top rows are left out because the search field's caret blinks there.
  - The window covers the whole 796 by 580 screen, `-nocursor` keeps the pointer out of the picture, and the pointer rests in the bottom right corner between steps.
  - A step's CPU is the sum of `/proc/<pid>/task/*/schedstat` over the launcher's threads, before and after.
- **`--profiler perf` or `--profiler samply` profiles at 3,000 profiles**: a start wrapped from exec to close, ten rounds each of the session's search, scroll, settings and pin steps and 20 idle seconds with the profiler attached by pid after the start, and `blauncher profile list` wrapped.
  - perf records at 499 Hz with DWARF stacks of 65528 bytes, the most it copies, since Rust keeps no frame pointers; samply at 499 Hz with `--unstable-presymbolicate`, which writes `.syms.json` beside the profile.
  - **Time including callees comes from samply**: perf's unwinding of this build stops a few frames above most of the launcher's own functions, so its numbers are own time, by library and by thread.
  - `digest.sh` writes each perf recording's hottest functions by own time, by library and by thread, for every thread and for the main thread (`-main-self.txt`), and its folded stacks.
  - It writes each samply profile's hottest functions by own time and including callees, read with `jq` from the profile and its `.syms.json`, over every thread (`-all.txt`) and the main thread (`-main.txt`).
  - JIT-compiled code (lavapipe's rasteriser) has no symbols: perf shows it as `[JIT]`, samply as ` ?`.
- **`--profiler heaptrack` records a start raw (`heaptrack --raw`), and `digest.sh` interprets it afterwards with a 30-minute limit**: interpreting as it records makes the launcher wait on heaptrack's pipe while it reads the line tables.
  - The start at 3,000 profiles records about 8 MB raw in two seconds and interprets in under two minutes; a longer recording grows the interpreting time with it.
- **Memory is read from `/proc`**: a pass saves the launcher's `status` and `smaps_rollup` at the end of the last start and after the session (`out/memory/`), for its resident, anonymous and file-backed memory and its peak (`VmHWM`), and the container's `memory.peak` (`out/cgroup.txt`).
  - A `-mappings.txt` beside them sums resident and anonymous memory by mapping, which separates the launcher from the software renderer (`libLLVM`, `libgallium`, `libvulkan_lvp`).
- **Size is measured on the host by `scripts/profile-size.sh`**, with the profiling build's settings in the same target folder: `cargo bloat --crates` and by function for each program, `size -A`, `cargo llvm-lines` on the dev profile for `core`, `app` and `cli`, `cargo tree -d` and `cargo machete`.
  - `cargo bloat` builds one package at a time; `blauncher` built alone comes out within a few hundred bytes of the one built beside the launcher.

## How it works

- **The host side builds the programs, copies the Dockerfile into `~/.cache/browser-launcher/profile/image` and builds the image, writes `out/pass.txt` (commit, options, image, program sizes) and runs `inside.sh` in the container, named `browser-launcher-profile-<time>`.**
- **The container side starts Xvfb, makes the machine for each size and runs the scenarios in order, then writes `out/summary.tsv`, `out/cgroup.txt` and, under a profiler, the digests.**
  - A launcher is closed with Primary+Q and ended only when it does not close, which `out/notes.txt` records with any step that drew nothing; under a profiler the pass then waits for the profiler to write its file.
  - Screenshots of the first run of each step are in `out/shots/`, and the thread names of a start in `out/threads-<size>-<step>.txt`.
- **The wheel's end to end is found per size**: batches of 50 notches until one moves nothing; each timed run then sends that many notches 4 ms apart and is timed to its last change and from its last notch.

## Deliberate limits

- **The launcher draws in software in the container, on Mesa's lavapipe**: a number that includes drawing (a frame, a settled screen, a step's CPU) is indicative only and larger than on a graphics card; the work before drawing is what `blauncher`'s timings and the profilers' split by library show.
- **An untouched launcher still draws: its window is redrawn while the search field's caret blinks, so most of the `idle` step's processor time is lavapipe drawing those frames**, and the share the launcher's own code takes there is what the profilers' 20 idle seconds show.
- **Every start finds the machine's files in the page cache**: dropping the cache needs root on the host, so no start is cold.
- **Xvfb has no window manager or compositor**, so the window draws no frame of its own and focus is set with `xdotool windowfocus`.
- **While wheel notches arrive 4 ms apart, no new frame reaches Xvfb's screen until they stop**, so the scroll step measures the work of a burst and the frame after it, not a frame rate.
- **A step's time includes starting `xdotool` and the polling's own CPU on the same four cores**; the floors say how much.
- **The stand-in's clock is late now and then**: in runs of several in a row its start reads 0.15 to 0.9 s after a launcher that exited at its usual time, so the median of `browser-started` is the figure, and `exited` is the launcher's own; the cause in the container is not found.
- **`blauncher` commands run with no launcher holding the claim**, so `tell_changed` finds no window to tell.
