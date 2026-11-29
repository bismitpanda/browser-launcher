#!/usr/bin/env bash
# usage: inside.sh <run folder> <profiler> <sizes> <runs> <scenarios>
# The container side of a profiling pass, run by scripts/profile.sh: starts Xvfb, makes the made-up
# machines, then times or profiles the launcher and blauncher on them, writing into <run folder>/out.
set -uo pipefail

run="$1"
profiler="$2"
read -ra sizes <<<"$3"
runs="$4"
read -ra scenarios <<<"$5"

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
app=/opt/browser-launcher/browser-launcher
cli_bin=/opt/browser-launcher/blauncher
out="$run/out"
mkdir -p "$out"
enable -f /usr/lib/bash/sleep sleep

export DISPLAY=:99
width=796
height=580
body_top=60
fb_dir=/tmp/fb
mkdir -p "$fb_dir"
fb="$fb_dir/Xvfb_screen0"
snap="$fb_dir/snapshot"
quiet_us=600000
limit_us=60000000
ruled_link="https://ruled.example/inbox"
unruled_link="https://unruled.example/page"

Xvfb :99 -screen 0 "${width}x${height}x24" -nolisten tcp -nocursor -br -fbdir "$fb_dir" >"$out/xvfb.log" 2>&1 &
for _ in $(seq 100); do xdpyinfo >/dev/null 2>&1 && break; sleep 0.05; done
header=$(($(stat -c %s "$fb") - width * height * 4))
body_skip=$((header + body_top * width * 4))
blank="$fb_dir/blank"
xdotool mousemove $((width - 1)) $((height - 1))
cp "$fb" "$blank"
row=$((width * 4))
probe_row=$((header + 300 * row + 200 * 4))
probe_bytes=1024
head -c "$row" /dev/zero >"$fb_dir/zeros"
printf '\0\0\0\377' >"$fb_dir/mapped"
for _ in $(seq 10); do cat "$fb_dir/mapped" "$fb_dir/mapped" >"$fb_dir/twice" && mv "$fb_dir/twice" "$fb_dir/mapped"; done
truncate -s "$row" "$fb_dir/mapped"

timings="$out/timings.tsv"
[[ -f "$timings" ]] || printf 'size\tscenario\tmeasure\trun\tvalue\n' >"$timings"
record() { printf '%s\t%s\t%s\t%s\t%s\n' "$size" "$1" "$2" "$3" "$4" >>"$timings"; }
ms() { printf '%d.%03d' $(($1 / 1000)) $(($1 % 1000)); }
now() { NOW=${EPOCHREALTIME/./}; }

differs() { ! cmp -s -i "$1" "$fb" "$2"; }

drawn() {
  ! cmp -s -n "$probe_bytes" -i "$probe_row:0" "$fb" "$fb_dir/zeros" &&
    ! cmp -s -n "$probe_bytes" -i "$probe_row:0" "$fb" "$fb_dir/mapped"
}

wait_drawn() {
  local start
  now
  start=$NOW
  until drawn; do
    now
    ((NOW - start > limit_us)) && return 1
    sleep 0.001
  done
  now
  CHANGED_AT=$NOW
}

wait_change() {
  local skip="$1" against="$2" start
  now
  start=$NOW
  until differs "$skip" "$against"; do
    now
    ((NOW - start > limit_us)) && return 1
    sleep 0.001
  done
  now
  CHANGED_AT=$NOW
}

wait_settle() {
  local skip="$1" start last
  cp "$fb" "$snap"
  now
  start=$NOW
  last=$CHANGED_AT
  while :; do
    sleep 0.01
    if differs "$skip" "$snap"; then
      now
      last=$NOW
      cp "$fb" "$snap"
    else
      now
    fi
    ((NOW - last >= quiet_us)) && break
    ((NOW - start > limit_us)) && return 1
  done
  SETTLED_AT=$last
}

cpu_ns() {
  local total=0 task value rest
  for task in /proc/"$1"/task/*/schedstat; do
    read -r value rest <"$task" 2>/dev/null && total=$((total + value))
  done
  CPU=$total
}

process_ticks() {
  local stat
  read -ra stat <"/proc/$1/stat"
  TICKS=$((stat[13] + stat[14]))
}

duration_us() {
  local text="${1%s}" whole fraction
  whole=${text#*m}
  fraction=${whole#*.}000000
  DURATION=$(((10#${text%%m*} * 60 + 10#${whole%%.*}) * 1000000 + 10#${fraction:0:6}))
}

children_us() {
  local user system
  times >"$out/times"
  { read -r _ _ && read -r user system; } <"$out/times"
  duration_us "$user"
  CHILDREN=$DURATION
  duration_us "$system"
  CHILDREN=$((CHILDREN + DURATION))
}

app_pid() {
  local found
  for _ in $(seq 200); do
    found=$(pgrep -n -x browser-launche) && {
      PID=$found
      return 0
    }
    sleep 0.01
  done
  return 1
}

save_memory() {
  local name="$1"
  mkdir -p "$out/memory"
  cat "/proc/$PID/status" >"$out/memory/$size-$name-status.txt"
  cat "/proc/$PID/smaps_rollup" >"$out/memory/$size-$name-smaps_rollup.txt"
  awk '/^[0-9a-f]+-[0-9a-f]+ / { mapping = NF >= 6 ? $6 : "[anonymous]" }
    /^(Rss|Anonymous):/ { kb[mapping, $1] += $2; seen[mapping] = 1 }
    END { for (m in seen) printf "%8d %8d  %s\n", kb[m, "Rss:"], kb[m, "Anonymous:"], m }' \
    "/proc/$PID/smaps" | sort -rn >"$out/memory/$size-$name-mappings.txt"
}

focus() {
  local id
  id=$(xdotool search --sync --onlyvisible --name 'Browser Launcher' | head -1)
  xdotool windowfocus "$id" 2>/dev/null
  xdotool mousemove $((width - 1)) $((height - 1))
  sleep 0.2
}

close_launcher() {
  local launcher="${PID:-$LAUNCHED}"
  xdotool key --clearmodifiers ctrl+q
  for _ in $(seq 500); do
    kill -0 "$launcher" 2>/dev/null || break
    sleep 0.01
  done
  if kill -0 "$launcher" 2>/dev/null; then
    echo "the launcher did not close on Ctrl+Q; ending it" >>"$out/notes.txt"
    kill "$launcher"
  fi
  wait "$LAUNCHED" 2>/dev/null
  for _ in $(seq 200); do differs 0 "$blank" || break; sleep 0.01; done
}

profiler_prefix() {
  local name="$1"
  case "$profiler" in
    perf) PREFIX=(perf record -F 499 --call-graph dwarf,65528 -o "$out/perf-$size-$name.data" --) ;;
    samply) PREFIX=(samply record --save-only --unstable-presymbolicate -r 499 -o "$out/samply-$size-$name.json.gz" --) ;;
    heaptrack) PREFIX=(heaptrack --raw -o "$out/heaptrack-$size-$name") ;;
    *) PREFIX=() ;;
  esac
}

attach_profiler() {
  local name="$1"
  case "$profiler" in
    perf) perf record -F 499 --call-graph dwarf,65528 -p "$PID" -o "$out/perf-$size-$name.data" >"$out/perf-$size-$name.log" 2>&1 & ;;
    samply) samply record --save-only --unstable-presymbolicate -r 499 -p "$PID" -o "$out/samply-$size-$name.json.gz" >"$out/samply-$size-$name.log" 2>&1 & ;;
    *) return 0 ;;
  esac
  ATTACHED=$!
  sleep 1
}

detach_profiler() {
  [[ -n "${ATTACHED:-}" ]] || return 0
  kill -INT "$ATTACHED"
  wait "$ATTACHED" 2>/dev/null
  ATTACHED=
}

launch() {
  local name="$1"
  shift
  profiler_prefix "$name"
  PID=
  rm -f "$machine/launches.log"
  cp "$blank" "$snap"
  now
  T0=$NOW
  "${run_env[@]}" "${PREFIX[@]}" "$app" "$@" >>"$out/app-$size.log" 2>&1 &
  LAUNCHED=$!
}

start_window() {
  local name="$1" i="$2"
  shift 2
  launch "$name" "$@"
  if ! wait_drawn; then
    echo "$name $i: no frame within the limit" >>"$out/notes.txt"
    return 1
  fi
  record "$name" first-frame "$i" "$(ms $((CHANGED_AT - T0)))"
  cp "$fb" "$fb_dir/first"
  wait_settle "$body_skip"
  record "$name" settled "$i" "$(ms $((SETTLED_AT - T0)))"
  app_pid
  cpu_ns "$PID"
  record "$name" cpu "$i" "$(ms $((CPU / 1000)))"
  read -ra stat <"/proc/$PID/stat"
  record "$name" threads "$i" "${stat[19]}"
  if ((i == 1)); then
    shoot "$name-first-frame" "$fb_dir/first"
    cat /proc/"$PID"/task/*/comm | sort | uniq -c >"$out/threads-$size-$name.txt"
  fi
  focus
}

shoot() {
  mkdir -p "$out/shots"
  magick "xwd:${2:-$fb}" "$out/shots/$size-$1.png" 2>/dev/null
}

browser_started() {
  local log="$machine/launches.log" line
  for _ in $(seq 1000); do
    [[ -s "$log" ]] && break
    sleep 0.005
  done
  [[ -s "$log" ]] || return 1
  read -r line _ <"$log"
  STARTED_AT=$line
}

act() {
  local name="$1" i="$2"
  shift 2
  cp "$fb" "$snap"
  cpu_ns "$PID"
  local before=$CPU
  now
  T0=$NOW
  "$@"
  if ! wait_change "$body_skip" "$snap"; then
    echo "$name $i: nothing changed on screen" >>"$out/notes.txt"
    return 1
  fi
  record "$name" changed "$i" "$(ms $((CHANGED_AT - T0)))"
  wait_settle "$body_skip"
  record "$name" settled "$i" "$(ms $((SETTLED_AT - T0)))"
  cpu_ns "$PID"
  record "$name" cpu "$i" "$(ms $(((CPU - before) / 1000)))"
}

key() { xdotool key --clearmodifiers --delay 0 "$@"; }

scroll_steps() {
  local steps=0
  key x Escape
  wait_settle "$body_skip"
  xdotool mousemove 10 320
  sleep 0.8
  while ((steps < 20000)); do
    cp "$fb" "$snap"
    xdotool click --repeat 50 --delay 2 5
    sleep 0.3
    differs "$body_skip" "$snap" || break
    steps=$((steps + 50))
  done
  xdotool mousemove $((width - 1)) $((height - 1))
  STEPS=$((steps + 50))
}

scroll_through() {
  xdotool mousemove 10 320 click --repeat "$STEPS" --delay 4 5 mousemove $((width - 1)) $((height - 1))
  now
  SENT_AT=$NOW
}

floors() {
  local i
  for ((i = 1; i <= runs; i++)); do
    rm -f "$machine/launches.log"
    now
    T0=$NOW
    "$machine/bin/chrome-standin" "$ruled_link"
    browser_started && record floor stand-in-start "$i" "$(ms $((STARTED_AT - T0)))"
    now
    T0=$NOW
    xdotool key --clearmodifiers --delay 0 shift
    now
    record floor xdotool-key "$i" "$(ms $((NOW - T0)))"
    now
    T0=$NOW
    differs "$body_skip" "$snap"
    now
    record floor screen-poll "$i" "$(ms $((NOW - T0)))"
  done
}

starts() {
  local i
  for ((i = 1; i <= runs; i++)); do
    start_window start "$i" || continue
    ((i == 1)) && shoot start
    ((i == runs)) && save_memory start
    close_launcher
  done
  for ((i = 1; i <= runs; i++)); do
    start_window unruled-alone "$i" "$unruled_link" || continue
    ((i == 1)) && shoot unruled-alone
    close_launcher
  done
}

ruled_alone() {
  local i
  for ((i = 1; i <= runs; i++)); do
    rm -f "$machine/launches.log"
    now
    T0=$NOW
    "${run_env[@]}" "$app" "$ruled_link" >>"$out/app-$size.log" 2>&1
    now
    record ruled-alone exited "$i" "$(ms $((NOW - T0)))"
    browser_started && record ruled-alone browser-started "$i" "$(ms $((STARTED_AT - T0)))"
  done
}

session() {
  local i
  start_window session 1 || return 1
  for ((i = 1; i <= runs; i++)); do
    rm -f "$machine/launches.log"
    now
    T0=$NOW
    "${run_env[@]}" "$app" "$ruled_link" >>"$out/app-$size.log" 2>&1
    now
    record ruled-beside exited "$i" "$(ms $((NOW - T0)))"
    browser_started && record ruled-beside browser-started "$i" "$(ms $((STARTED_AT - T0)))"
  done
  for ((i = 1; i <= runs; i++)); do
    act unruled-beside "$i" "${run_env[@]}" "$app" "$unruled_link/$i"
  done
  shoot unruled-beside
  close_launcher
  start_window session 2 || return 1
  for ((i = 1; i <= runs; i++)); do
    act search-1st-key "$i" key s
    act search-2nd-key "$i" key t
    act search-3rd-key "$i" key a
    ((i == 1)) && shoot search
    act search-clear "$i" key Escape
  done
  for ((i = 1; i <= runs; i++)); do
    act settings-open "$i" key ctrl+comma
    ((i == 1)) && shoot settings
    act settings-back "$i" key Escape
  done
  for ((i = 1; i <= runs; i++)); do
    act pin-toggle $((2 * i - 1)) key ctrl+p
    ((i == 1)) && shoot pin
    act pin-toggle $((2 * i)) key ctrl+p
  done
  scroll_steps
  record scroll wheel-steps 0 "$STEPS"
  for ((i = 1; i <= runs; i++)); do
    key x Escape
    wait_settle "$body_skip"
    act scroll "$i" scroll_through && record scroll after-last-step "$i" "$(ms $((SETTLED_AT - SENT_AT)))"
    ((i == 1)) && shoot scroll
  done
  save_memory after-session
  close_launcher
}

idle() {
  local i seconds="${IDLE_SECONDS:-60}" rounds="${IDLE_ROUNDS:-3}" ticks before t0
  start_window idle-session 1 || return 1
  sleep 2
  for ((i = 1; i <= rounds; i++)); do
    process_ticks "$PID"
    ticks=$TICKS
    cpu_ns "$PID"
    before=$CPU
    now
    t0=$NOW
    sleep "$seconds"
    cpu_ns "$PID"
    now
    process_ticks "$PID"
    record idle seconds "$i" "$(ms $(((NOW - t0) / 1000)))"
    record idle cpu "$i" "$(ms $(((CPU - before) / 1000)))"
    record idle cpu-from-ticks "$i" "$(((TICKS - ticks) * 10))"
    record idle percent-of-one-core "$i" "$(ms $(((CPU - before) * 100 / (NOW - t0))))"
  done
  save_memory idle
  close_launcher
}

cli_once() {
  local name="$1" i="$2"
  shift 2
  local times="$out/cli-time"
  rm -f "$machine/launches.log"
  children_us
  local before=$CHILDREN
  now
  T0=$NOW
  /usr/bin/time -f '%M %U %S' -o "$times" "${run_env[@]}" "${PREFIX[@]}" "$cli_bin" "$@" >"$out/cli-out" 2>>"$out/cli-$size.err"
  local status=$?
  now
  children_us
  record "cli $name" wall "$i" "$(ms $((NOW - T0)))"
  record "cli $name" cpu "$i" "$(ms $((CHILDREN - before)))"
  local rss user system
  read -r rss user system <"$times"
  record "cli $name" max-rss-kb "$i" "$rss"
  ((status == 0)) || echo "cli $name $i: status $status" >>"$out/notes.txt"
}

cli_all() {
  local i reference p="chrome/Profile 10"
  PREFIX=()
  for ((i = 1; i <= runs; i++)); do
    cli_once "profile list" "$i" profile list
    cli_once "profile list --json" "$i" --json profile list
    cli_once "profile list <search>" "$i" profile list sta
    cli_once "profile list --pinned" "$i" profile list --pinned
    cli_once "folder list" "$i" folder list
    cli_once "rule list" "$i" rule list
    cli_once "browser list" "$i" browser list
    cli_once "settings --get" "$i" settings --get
    cli_once "profile edit --pin" "$i" profile edit "$p" --pin
    cli_once "profile edit --unpin" "$i" profile edit "$p" --unpin
    cli_once "profile edit --name" "$i" profile edit "$p" --name "Desk twin"
    cli_once "profile edit --no-name" "$i" profile edit "$p" --no-name
    cli_once "profile edit --folder" "$i" profile edit "$p" --folder Clients
    cli_once "profile edit --no-folder" "$i" profile edit "$p" --no-folder
    cli_once "folder add" "$i" folder add --name Scratch --icon star
    cli_once "folder edit" "$i" folder edit Scratch --name "Scratch two"
    cli_once "folder remove" "$i" folder remove "Scratch two"
    cli_once "rule set" "$i" rule set other.example --profile "$p"
    cli_once "rule remove" "$i" rule remove other.example
    cli_once "settings --set" "$i" settings --set spacing=compact
    "${run_env[@]}" "$cli_bin" settings --set spacing=comfortable >/dev/null
    cli_once "browser add" "$i" browser add --program "$machine/hand/Thornbury" --data-dir "$machine/hand/data"
    read -r reference _ <"$out/cli-out"
    cli_once "browser edit --program" "$i" browser edit "$reference" --program "$machine/hand/Wrenfold"
    cli_once "browser edit --data-dir" "$i" browser edit "$reference" --data-dir "$machine/hand/moved" --stored carry
    cli_once "browser icon set" "$i" browser icon set "$reference" --path "$machine/icons/zen.png"
    cli_once "browser icon remove" "$i" browser icon remove "$reference"
    cli_once "browser edit --icon" "$i" browser edit "$reference" --icon "$machine/icons/zen.png"
    cli_once "browser remove" "$i" browser remove "$reference"
    cli_once "profile open --url" "$i" profile open "$p" --url "$ruled_link"
    browser_started && record "cli profile open --url" browser-started "$i" "$(ms $((STARTED_AT - T0)))"
  done
}

profiled() {
  local name
  for name in "${scenarios[@]}"; do
    case "$name" in
      start)
        start_window start 1 && shoot "start-$profiler"
        save_memory "start-$profiler"
        close_launcher
        ;;
      search | scroll | settings | pin)
        local wrapping="$profiler"
        profiler=none
        start_window "session-$name" 1
        profiler="$wrapping"
        [[ "$name" == scroll ]] && scroll_steps && key x Escape && wait_settle "$body_skip"
        attach_profiler "$name"
        local i
        for ((i = 1; i <= 10; i++)); do
          case "$name" in
            search) act search-1st-key "$i" key s && act search-2nd-key "$i" key t && act search-clear "$i" key Escape ;;
            scroll) act scroll "$i" scroll_through && key x Escape && wait_settle "$body_skip" ;;
            settings) act settings-open "$i" key ctrl+comma && act settings-back "$i" key Escape ;;
            pin) act pin-toggle "$i" key ctrl+p && act pin-toggle "$i" key ctrl+p ;;
          esac
        done
        detach_profiler
        close_launcher
        ;;
      idle)
        local wrapping="$profiler"
        profiler=none
        start_window idle-session 1
        profiler="$wrapping"
        sleep 2
        attach_profiler idle
        sleep "${IDLE_SECONDS:-20}"
        detach_profiler
        close_launcher
        ;;
      cli-list)
        profiler_prefix cli-list
        cli_once "profile list" 1 profile list
        ;;
    esac
  done
}

for size in "${sizes[@]}"; do
  machine="$run/machines/$size"
  echo "size $size: making the machine"
  "$here/fixture.sh" "$machine" "$size" "$cli_bin" >>"$out/fixture.log" 2>&1 || {
    echo "the machine for $size profiles was not made; see $out/fixture.log"
    exit 1
  }
  # shellcheck source=/dev/null
  . "$machine/env.sh"
  run_env=("${launcher_env[@]}" DISPLAY=:99 VK_ICD_FILENAMES=/usr/share/vulkan/icd.d/lvp_icd.json)
  if [[ "$profiler" != none ]]; then
    profiled
    continue
  fi
  for name in "${scenarios[@]}"; do
    echo "size $size: $name"
    case "$name" in
      floors) floors ;;
      starts) starts ;;
      ruled) ruled_alone ;;
      session) session ;;
      idle) idle ;;
      cli) cli_all ;;
    esac
  done
done

for file in memory.peak memory.events cpu.stat; do
  [[ -f "/sys/fs/cgroup/$file" ]] && { echo "== $file"; cat "/sys/fs/cgroup/$file"; }
done >"$out/cgroup.txt"
"$here/summary.sh" "$timings" >"$out/summary.tsv"
if [[ "$profiler" != none ]]; then
  "$here/digest.sh" "$out"
fi
