#!/usr/bin/env bash
# Field-processing time per turn, BN against the spike's Rust (issue #17).
#
#   bench/fields-speed/run.sh <spike-checkout> <bn-src> <bn-build> <work-dir> [layout] [turns] [seeds-file]
#
# The spike checkout is only read. Its `spike/` tree is copied to
# <work-dir>/spike and the two timing patches next to this script are applied
# to the copy. Builds run niced; the timed runs do not, and run one at a time.
# Both timed runs also write a dump every turn (outside the timed window), and
# the spike's own compare_soak.py, read from the untouched checkout, gates the
# speed number. The load average is written to <work-dir>/loadavg.txt before and
# after each timed run, since the machine may be shared (#18).
set -euo pipefail
HERE=$(cd "$(dirname "$0")" && pwd)
SPIKE=$(realpath "$1"); BN=$(realpath "$2"); BUILD=$(realpath "$3"); WORK=$(realpath -m "$4")
LAYOUT=$(realpath "${5:-$SPIKE/spike/soak/layouts/busy.layout}")
TURNS=${6:-100}
SEEDS_FILE=$(realpath "${7:-$SPIKE/spike/soak/seeds.txt}")
SEEDS=$(grep -v '^#' "$SEEDS_FILE" | tr -s ' \n' ',' | sed 's/^,//; s/,$//')
LOW="nice -n 19 ionice -c3"

rm -rf "$WORK"
mkdir -p "$WORK"
cp -r "$SPIKE/spike" "$WORK/spike"
patch -s -p1 -d "$WORK" < "$HERE/recorder-timing.patch"
patch -s -p1 -d "$WORK" < "$HERE/soak-timing.patch"

echo "[fields-speed] build the timing recorder"
$LOW "$WORK/spike/recorder/build.sh" "$BN" "$BUILD" "$WORK/recorder" > "$WORK/recorder-build.log"
REC=$WORK/recorder/fields_recorder

echo "[fields-speed] build the timing soak binary"
export CARGO_TARGET_DIR=$WORK/target BN_ROOT=$BN
(cd "$WORK/spike/rust" && $LOW cargo build --release -j 12 -p fields_harness --bin soak) \
    > "$WORK/cargo-build.log" 2>&1

echo "[fields-speed] record the layout's definitions for the Rust side (not timed)"
$LOW "$REC" run --bn "$BN" --user-dir "$WORK/.userdir" --layout "$LAYOUT" \
    --seeds 1 --turns 1 --out-dir "$WORK/defs" --record > "$WORK/defs.log"
DEFS=$WORK/defs/seed-1.case.jsonl

loadavg() { echo "$1 $(cut -d' ' -f1-3 /proc/loadavg)" >> "$WORK/loadavg.txt"; }

echo "[fields-speed] timed BN run: seeds $SEEDS, $TURNS turns"
loadavg "bn-before"
"$REC" run --bn "$BN" --user-dir "$WORK/.userdir" --layout "$LAYOUT" \
    --seeds "$SEEDS" --turns "$TURNS" --out-dir "$WORK/bn" --dump-every \
    --time "$WORK/bn-timings.tsv" > "$WORK/bn.log"
loadavg "bn-after"
rm -rf "$WORK/.userdir"

echo "[fields-speed] timed Rust run"
loadavg "rust-before"
"$CARGO_TARGET_DIR/release/soak" "$LAYOUT" "$DEFS" "$SEEDS_FILE" "$TURNS" "$WORK/rust" \
    --dump-every --time "$WORK/rust-timings.tsv" > "$WORK/rust.log"
loadavg "rust-after"

echo "[fields-speed] soak comparison (gate)"
set +e
python3 -I "$SPIKE/spike/soak/compare_soak.py" "$WORK/bn" "$WORK/rust" > "$WORK/compare.md"
SOAK=$?
set -e
echo "[fields-speed] soak comparison exit $SOAK: $(tail -n 1 "$WORK/compare.md")"

set +e
python3 -I "$HERE/fields_speed.py" "$WORK/bn-timings.tsv" "$WORK/rust-timings.tsv" \
    --soak-exit "$SOAK" | tee "$WORK/fields-speed.md"
exit "${PIPESTATUS[0]}"
