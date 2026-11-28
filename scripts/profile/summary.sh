#!/usr/bin/env bash
# usage: summary.sh <timings.tsv>
# Prints one line per size, scenario and measure: the number of runs, the median, the quartiles,
# the least and the most, in the order the measures were first recorded.
set -euo pipefail

awk -F '\t' '
  NR == 1 { next }
  {
    key = $1 "\t" $2 "\t" $3
    if (!(key in count)) order[++keys] = key
    values[key, ++count[key]] = $5 + 0
  }
  function at(key, p,   n, r, lo) {
    n = count[key]
    r = 1 + (n - 1) * p
    lo = int(r)
    if (lo >= n) return sorted[n]
    return sorted[lo] + (r - lo) * (sorted[lo + 1] - sorted[lo])
  }
  END {
    print "size\tscenario\tmeasure\truns\tmedian\tq1\tq3\tleast\tmost"
    for (k = 1; k <= keys; k++) {
      key = order[k]
      n = count[key]
      for (i = 1; i <= n; i++) sorted[i] = values[key, i]
      for (i = 2; i <= n; i++) {
        v = sorted[i]
        for (j = i - 1; j >= 1 && sorted[j] > v; j--) sorted[j + 1] = sorted[j]
        sorted[j + 1] = v
      }
      printf "%s\t%d\t%.1f\t%.1f\t%.1f\t%.1f\t%.1f\n", key, n, at(key, 0.5), at(key, 0.25), at(key, 0.75), sorted[1], sorted[n]
    }
  }
' "$1"
