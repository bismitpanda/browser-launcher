#!/usr/bin/env bash
# usage: digest.sh <out folder>
# Turns what the profilers recorded in <out folder> into text: for each perf.data the hottest
# functions by own time, by time including callees, by library and by thread, the same for the
# launcher's main thread, and folded stacks; for each samply profile the hottest functions by own
# time and including callees, over every thread of the profiled program (-all.txt) and over its
# main thread (-main.txt); for each heaptrack recording its interpreted summary when interpreting
# finishes within the time allowed.
set -uo pipefail

out="$1"
cd "$out" || exit 1

samply_digest='
  ($syms[0]) as $s
  | ($s.data | map({key: .debug_name, value: {rvas: [.symbol_table[].rva], table: .symbol_table}}) | from_entries) as $tables
  | .libs as $libs
  | [.threads[]
      | select(.processName != "samply" and ($main == false or .isMainThread == true))
      | . as $t
      | $t.frameTable as $ft
      | $t.funcTable as $fn
      | $t.resourceTable as $rt
      | [range(0; $ft.length) as $i
          | $fn.resource[$ft.func[$i]] as $r
          | (if $r == null or $r < 0 then null else $libs[$rt.lib[$r]].debugName end) as $lib
          | $ft.address[$i] as $a
          | if $lib == null or $a == null or $a < 0 then $t.stringArray[$fn.name[$ft.func[$i]]]
            else $tables[$lib] as $tb
              | if $tb == null then "\($lib) ?"
                else (($tb.rvas | bsearch($a)) as $k | if $k >= 0 then $k else -2 - $k end) as $j
                  | if $j < 0 or $a >= $tb.table[$j].rva + $tb.table[$j].size then "\($lib) ?"
                    else $s.string_table[$tb.table[$j].symbol] end
                end
            end] as $names
      | $t.stackTable as $stt
      | range(0; $t.samples.length) as $n
      | $t.samples.stack[$n]
      | select(. != null)
      | . as $leaf
      | {own: $names[$stt.frame[$leaf]],
         within: ([$leaf | recurse(if $stt.prefix[.] == null then empty else $stt.prefix[.] end) | $names[$stt.frame[.]]] | unique)}]
  | length as $total
  | (map(.own) | group_by(.) | map({name: .[0], count: length}) | sort_by(-.count) | .[:40]) as $own
  | ([.[].within[]] | group_by(.) | map({name: .[0], count: length}) | sort_by(-.count) | .[:80]) as $within
  | "samples \($total)",
    "own time",
    ($own[] | "\(.count * 1000 / $total | floor / 10)%\t\(.name)"),
    "time including callees",
    ($within[] | "\(.count * 1000 / $total | floor / 10)%\t\(.name)")
'

for data in perf-*.data; do
  [[ -f "$data" ]] || continue
  name="${data%.data}"
  report=(perf report -i "$data" --stdio --no-inline -g none --percent-limit 0.4)
  "${report[@]}" --no-children --sort dso,sym >"$name-self.txt" 2>/dev/null
  "${report[@]}" --children --sort dso,sym >"$name-children.txt" 2>/dev/null
  "${report[@]}" --no-children --sort dso >"$name-dso.txt" 2>/dev/null
  "${report[@]}" --no-children --sort comm >"$name-threads.txt" 2>/dev/null
  main=("${report[@]}" --comm browser-launche --percentage relative)
  "${main[@]}" --no-children --sort dso,sym >"$name-main-self.txt" 2>/dev/null
  "${main[@]}" --children --sort dso,sym >"$name-main-children.txt" 2>/dev/null
  perf script -i "$data" --no-inline -F comm,ip,sym 2>/dev/null | awk '
    /^[^ \t]/ { thread = $1; n = 0; next }
    /^[ \t]+[0-9a-f]+ / {
      sub(/^[ \t]+[0-9a-f]+ /, "")
      gsub(/;/, ":")
      frame[++n] = $0
      next
    }
    /^$/ {
      if (n == 0) next
      stack = thread
      for (i = n; i >= 1; i--) stack = stack ";" frame[i]
      count[stack]++
      n = 0
    }
    END { for (s in count) print s, count[s] }
  ' >"$name.folded"
done

for profile in samply-*.json.gz; do
  [[ -f "$profile" ]] || continue
  name="${profile%.json.gz}"
  syms="$name.json.syms.json"
  [[ -f "$syms" ]] || continue
  for threads in all main; do
    zcat "$profile" | jq -r --slurpfile syms "$syms" --argjson main "$([[ $threads == main ]] && echo true || echo false)" "$samply_digest" \
      >"$name-$threads.txt" 2>"$name-digest.err"
  done
done

for raw in heaptrack-*.raw.gz heaptrack-*.raw.zst; do
  [[ -f "$raw" ]] || continue
  name="${raw%.raw.*}"
  case "$raw" in
    *.gz) unpack=(zcat "$raw") ;;
    *) unpack=(zstdcat "$raw") ;;
  esac
  if timeout 1800 bash -c '"$@" | /usr/lib/heaptrack/libexec/heaptrack_interpret | gzip >"'"$name"'.gz"' _ "${unpack[@]}"; then
    heaptrack_print -f "$name.gz" >"$name.txt" 2>&1
  else
    echo "interpreting $raw did not finish within 30 minutes" >"$name.txt"
  fi
done
