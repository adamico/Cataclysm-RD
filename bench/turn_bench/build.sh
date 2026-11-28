#!/usr/bin/env bash
# Build turn_bench against an existing Reference build.
#
#   bench/turn_bench/build.sh <bn-src-dir> <bn-build-dir> <out-dir>
#
# turn_bench.cpp is compiled with the compile command of BN's src/main.cpp, and
# the link command of the `cataclysm-bn` target is replayed with main.cpp.o
# swapped for turn_bench.o. No BN source or object is modified.
set -euo pipefail

BN_SRC=$(realpath "$1")
BN_BUILD=$(realpath "$2")
OUT=$(realpath -m "$3")
HERE=$(cd "$(dirname "$0")" && pwd)
mkdir -p "$OUT"

if [[ -x $OUT/turn_bench && $OUT/turn_bench -nt $HERE/turn_bench.cpp && $OUT/turn_bench -nt $BN_BUILD/src/cataclysm-bn ]]; then
    echo "[turn_bench] up to date: $OUT/turn_bench" >&2
    exit 0
fi

MAIN_CMD=$(python3 -I -c '
import json, sys
for e in json.load(open(sys.argv[1])):
    if e["file"] == sys.argv[2]:
        print(e["command"]); break
else:
    sys.exit("no compile command for " + sys.argv[2])
' "$BN_BUILD/compile_commands.json" "$BN_SRC/src/main.cpp")
OLD_OBJ="src/CMakeFiles/cataclysm-bn.dir/main.cpp.o"
MAIN_CMD=${MAIN_CMD/"-o $OLD_OBJ"/"-o $OUT/turn_bench.o"}
MAIN_CMD=${MAIN_CMD/"-c $BN_SRC/src/main.cpp"/"-c $HERE/turn_bench.cpp"}

cd "$BN_BUILD"
echo "[turn_bench] compile turn_bench.cpp" >&2
nice -n 19 ionice -c3 bash -c "$MAIN_CMD"

LINK_CMD=$(ninja -t commands cataclysm-bn | tail -n 1)
for need in "$OLD_OBJ" "-o src/cataclysm-bn"; do
    [[ $LINK_CMD == *"$need"* ]] || { echo "link command lacks '$need'" >&2; exit 1; }
done
LINK_CMD=${LINK_CMD/"$OLD_OBJ"/"$OUT/turn_bench.o"}
LINK_CMD=${LINK_CMD/"-o src/cataclysm-bn"/"-o $OUT/turn_bench"}
LINK_CMD=${LINK_CMD/"-Xlinker --dependency-file=src/CMakeFiles/cataclysm-bn.dir/link.d"/}
echo "[turn_bench] link turn_bench" >&2
nice -n 19 ionice -c3 bash -c "$LINK_CMD"
echo "[turn_bench] built $OUT/turn_bench" >&2
