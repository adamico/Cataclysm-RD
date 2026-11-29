#!/usr/bin/env bash
# Profile the Reference build on the Benchmark save (issue #16). See bench/README.md.
#
#   bench/profile.sh [--seeds 1,2,3,4,5] [--turns 500] [--save DIR] [--out DIR] [--no-repeat]
#
# Builds (or reuses) the Reference build and turn_bench, runs the save once per
# seed under perf with drawing kept out, re-runs the first seed to check that it
# does the same work, and prints Turn throughput and the profile by context.
#
# Environment: BN (Baseline sources), BUILD (Reference build dir), BENCH_BIN (where
# turn_bench is built). Defaults are under ~/.cache/cataclysm-rd.
set -euo pipefail

HERE=$(cd "$(dirname "$0")" && pwd)
CACHE=${CATACLYSM_RD_CACHE:-$HOME/.cache/cataclysm-rd}
BN=${BN:-$CACHE/bn}
BUILD=${BUILD:-$CACHE/bn-build}
BENCH_BIN=${BENCH_BIN:-$CACHE/bench}
BASELINE=e7b497637d452928ef1a9a77f175c5fd9c3fa75e

SEEDS=1,2,3,4,5
TURNS=500
SAVE=$HERE/saves/benchmark_lab
OUT=$CACHE/bench/runs/$(date +%Y%m%d-%H%M%S)
REPEAT=1
while (($#)); do
    case $1 in
        --seeds) SEEDS=$2; shift 2 ;;
        --turns) TURNS=$2; shift 2 ;;
        --save) SAVE=$(realpath "$2"); shift 2 ;;
        --out) OUT=$(realpath -m "$2"); shift 2 ;;
        --no-repeat) REPEAT=0; shift ;;
        *) echo "unknown argument $1" >&2; exit 2 ;;
    esac
done

log() { echo "[profile] $*" >&2; }
heavy() { nice -n 19 ionice -c3 "$@"; }

# 1. Baseline sources and the Reference build (RelWithDebInfo, curses, no tiles).
if [[ ! -d $BN/src ]]; then
    log "cloning the Baseline into $BN"
    git init -q "$BN"
    git -C "$BN" remote add origin https://github.com/cataclysmbn/Cataclysm-BN.git
    git -C "$BN" fetch -q --depth 1 origin "$BASELINE"
    git -C "$BN" checkout -q FETCH_HEAD
fi
if [[ ! -f $BUILD/build.ninja ]]; then
    log "configuring the Reference build in $BUILD"
    heavy cmake -S "$BN" -B "$BUILD" -G Ninja -DCMAKE_BUILD_TYPE=RelWithDebInfo \
        -DCMAKE_C_COMPILER=clang -DCMAKE_CXX_COMPILER=clang++ \
        -DCURSES=ON -DTILES=OFF -DSOUND=OFF -DTESTS=OFF -DUSE_PREFIX_DATA_DIR=OFF \
        -DBACKTRACE=OFF -DCATA_CCACHE=OFF -DCATA_FORMAT_TARGETS=OFF \
        -DLUA_DOCS_ON_BUILD=OFF -DCMAKE_EXPORT_COMPILE_COMMANDS=ON >&2
fi
log "building the Reference build (a no-op when it is up to date)"
heavy ninja -C "$BUILD" -j12 cataclysm-bn >&2
"$HERE/turn_bench/build.sh" "$BN" "$BUILD" "$BENCH_BIN"
BIN=$BENCH_BIN/turn_bench

# 2. One run per seed under perf: user-space cycles, dwarf call graphs, perf's
# clock = CLOCK_MONOTONIC so samples can be cut at the turn loop. The run gets a
# pinned memory layout, because BN walks each faction's monsters in heap-address
# order (an Arbitrary order, ADR 0007): no ASLR, a fixed environment, and every
# path it sees fixed and relative, inside a work directory, so neither --out, the
# checkout's location nor the cache's changes the layout. See the README.
paranoid=$(cat /proc/sys/kernel/perf_event_paranoid)
((paranoid <= 2)) || { echo "perf_event_paranoid is $paranoid; user-space sampling needs <= 2" >&2; exit 1; }
WORK=$(mktemp -d "${TMPDIR:-/tmp}/turn_bench.XXXXXX")
trap 'rm -rf "$WORK"' EXIT
ln -s "$BN" "$WORK/bn"
ln -s "$BIN" "$WORK/turn_bench"
mkdir "$WORK/save"
cp -r "$SAVE" "$WORK/save/"
SAVE_NAME=$(basename "$SAVE")
run_one() { # seed dir
    local seed=$1 dir=$2
    mkdir -p "$dir"
    log "seed $seed: $TURNS turns -> $dir"
    (cd "$WORK" && perf record -q -e cycles:u --user-callchains --call-graph dwarf,16384 -F 199 -k mono \
        -o "$dir/perf.data" -- \
        setarch -R env -i HOME=. PATH=/usr/bin:/bin MALLOC_PERTURB_=165 \
        ./turn_bench run --bn bn --user-dir userdir --save "save/$SAVE_NAME" --seed "$seed" \
        --turns "$TURNS" --out result.json >/dev/null 2>"$dir/stderr.log") ||
        { echo "seed $seed failed; see $dir/stderr.log (perf fails when another perf session holds its locked memory)" >&2; exit 1; }
    mv "$WORK/result.json" "$dir/result.json"
    mv "$WORK/result.json.census.json" "$dir/result.json.census.json"
    rm -rf "$WORK/userdir"
}
mkdir -p "$OUT"
IFS=, read -r -a seed_list <<<"$SEEDS"
run_dirs=()
for seed in "${seed_list[@]}"; do
    run_one "$seed" "$OUT/seed-$seed"
    run_dirs+=("$OUT/seed-$seed")
done

# 3. Throughput and the profile by context.
python3 -I "$HERE/attribution/attribute.py" "$BIN" "$OUT/summary.json" "${run_dirs[@]}"

# 4. Same seed, same work: re-run the first seed and compare end-state fingerprints.
if ((REPEAT)); then
    first=${seed_list[0]}
    run_one "$first" "$OUT/repeat-$first"
    python3 -I - "$OUT/seed-$first/result.json" "$OUT/repeat-$first/result.json" <<'EOF'
import json, sys
a, b = (json.load(open(p)) for p in sys.argv[1:])
same = a["fingerprint"] == b["fingerprint"] and a["turns"] == b["turns"]
print(f"Re-run of seed {a['seed']}: fingerprint {a['fingerprint']} vs {b['fingerprint']} -> "
      f"{'same work' if same else 'DIFFERENT work'}; "
      f"throughput {a['turns_per_second']:.2f} vs {b['turns_per_second']:.2f} turns/s")
EOF
fi
log "results in $OUT (summary.json, one directory per run)"
