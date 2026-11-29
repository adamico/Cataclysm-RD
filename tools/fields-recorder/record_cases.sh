#!/usr/bin/env bash
# Record the per-rule Fields replay cases from the Reference build.
#
#   tools/fields-recorder/record_cases.sh <fields_recorder> <bn-src-dir> [layout-name ...]
#
# For every layout in crates/fields-harness/cases/layouts (or the ones named),
# runs the recorder over seeds 1..8 for 5 turns with --record --dump-every, and
# writes crates/fields-harness/cases/recorded/<layout>/seed-<s>.{case,dump}.jsonl
# ($OUT_ROOT overrides the root; $SEEDS and $TURNS override the run). The smoke
# layout is recorded at seed 42 for 20 turns. Layouts run in parallel, $JOBS at a
# time (default 8; each process loads BN Content, about 13 s), under nice/ionice.
set -euo pipefail
HERE=$(cd "$(dirname "$0")" && pwd)
CASES=$(cd "$HERE/../../crates/fields-harness/cases" && pwd)
REC=$(realpath "$1"); BN=$(realpath "$2"); shift 2
JOBS=${JOBS:-8}
if [[ $# -eq 0 ]]; then
    set -- $(cd "$CASES/layouts" && ls *.layout | sed 's/\.layout$//')
fi
SCRATCH=${SCRATCH:-$(mktemp -d)}; mkdir -p "$SCRATCH"
run_one() {
    local name=$1 out="${OUT_ROOT:-$CASES/recorded}/$1"
    local seeds=${SEEDS:-1,2,3,4,5,6,7,8} turns=${TURNS:-5}
    if [[ $name == smoke && -z ${SEEDS:-} ]]; then seeds=42; turns=20; fi
    rm -rf "$out" "$SCRATCH/$name.recorded"; mkdir -p "$out"
    nice -n 19 ionice -c3 "$REC" run --bn "$BN" --user-dir "$SCRATCH/ud-$name" \
        --layout "$CASES/layouts/$name.layout" --seeds "$seeds" --turns "$turns" \
        --out-dir "$out" --record --dump-every --case "$name" \
        > "$SCRATCH/$name.log" 2>&1 || { echo "FAILED $name (see $SCRATCH/$name.log)"; return 1; }
    rm -rf "$SCRATCH/ud-$name"
    touch "$SCRATCH/$name.recorded"
    echo "recorded $name"
}
export -f run_one; export CASES HERE REC BN SCRATCH OUT_ROOT SEEDS TURNS
status=0
printf '%s\n' "$@" | xargs -P "$JOBS" -I{} bash -c 'run_one {}' || status=$?
# pcs are only valid for this binary: resolve them to BN source lines now, the
# cases of every layout that recorded in one addr2line run (cases share most of
# their pcs).
shopt -s nullglob
cases=()
for name in "$@"; do
    [[ -e $SCRATCH/$name.recorded ]] && cases+=("${OUT_ROOT:-$CASES/recorded}/$name"/*.case.jsonl)
done
((${#cases[@]} == 0)) || python3 -I "$HERE/annotate_case.py" "$REC" --in-place "${cases[@]}"
exit "$status"
