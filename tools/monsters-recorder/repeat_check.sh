#!/usr/bin/env bash
# The repeatability check (issue #36): record the same cases twice, a few
# seconds apart and from work directories of different path lengths, and
# compare the two recordings byte for byte, case and dump.
#
#   tools/monsters-recorder/repeat_check.sh <monsters_recorder> <bn-src-dir> [layout-name ...]
#
# Exit 0 when every file is identical; otherwise prints the first differing
# line of each file that differs and exits 1. $SEEDS and $TURNS as in
# record_cases.sh.
set -euo pipefail
HERE=$(cd "$(dirname "$0")" && pwd)
# Lead a process group of its own, so stop.sh stops the whole recording.
[[ $(ps -o pgid= -p $$ | tr -d ' ') == "$$" ]] || exec setsid --wait "$HERE/repeat_check.sh" "$@"
REC=$1; BN=$2; shift 2
SCRATCH=$(mktemp -d)
RAW=1 OUT_ROOT="$SCRATCH/first" "$HERE/record_cases.sh" "$REC" "$BN" "$@"
sleep 2
RAW=1 OUT_ROOT="$SCRATCH/second-recording-with-a-longer-path" TMPDIR="$SCRATCH" \
    "$HERE/record_cases.sh" "$REC" "$BN" "$@"
status=0
for a in "$SCRATCH"/first/*/*.jsonl; do
    rel=${a#"$SCRATCH/first/"}
    b="$SCRATCH/second-recording-with-a-longer-path/$rel"
    if ! cmp -s "$a" "$b"; then
        status=1
        echo "DIFFERS $rel"
        cmp "$a" "$b" | head -n 1 || true
        line=$(cmp "$a" "$b" | sed -n 's/.* line \([0-9]*\)$/\1/p')
        [[ -n $line ]] && { sed -n "${line}p" "$a" | cut -c1-400; sed -n "${line}p" "$b" | cut -c1-400; }
    fi
done
n=$(ls "$SCRATCH"/first/*/*.jsonl | wc -l)
if [[ $status == 0 ]]; then echo "repeat check: $n files identical"; fi
echo "recordings kept in $SCRATCH"
exit $status
