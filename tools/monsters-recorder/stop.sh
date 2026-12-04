#!/usr/bin/env bash
# Stop every recording this checkout's record_cases.sh or repeat_check.sh is
# running: each leads its own process group, so the recorder runs, xargs and
# the addr2line annotation stop with it. Recordings started from another
# worktree's copy of these scripts are left alone.
#
#   tools/monsters-recorder/stop.sh
#
# The cases a stopped recording was writing are incomplete: record them again.
set -euo pipefail
HERE=$(cd "$(dirname "$0")" && pwd)
groups=$(pgrep -f "^bash $HERE/(record_cases|repeat_check)\.sh" || true)
for group in $groups; do
    kill -TERM -- "-$group" 2>/dev/null || true
done
for _ in 1 2 3 4 5 6 7 8 9 10; do
    left=$(for group in $groups; do pgrep -g "$group" || true; done)
    [[ -z $left ]] && break
    sleep 0.5
done
for group in $groups; do kill -KILL -- "-$group" 2>/dev/null || true; done
echo "stopped $(wc -w <<<"$groups") recording group(s)"
