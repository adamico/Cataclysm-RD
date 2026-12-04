#!/usr/bin/env bash
# Record Monsters replay cases from the Reference build.
#
#   tools/monsters-recorder/record_cases.sh <monsters_recorder> <bn-src-dir> [layout-name ...]
#
# For every layout in crates/monsters-harness/cases/layouts (or the ones
# named), runs the recorder over $SEEDS (default 1,2,3) for $TURNS turns
# (default: the layout's `turns`, else 10) and writes crates/monsters-harness/cases/recorded/<layout>/
# seed-<s>.{case,dump}.jsonl, call sites resolved (`src`). $OUT_ROOT
# overrides the root. Layouts run in parallel, $JOBS at a time (default 4),
# under nice/ionice.
#
# Every run is made repeatable the way #30 made the Benchmark save's runs
# repeat: the recorder freezes time() itself, and here it runs with address
# space randomisation off (setarch -R), an empty fixed environment, and the
# same short relative paths from a fresh work directory, since Lua's hash
# seed and BN's heap layout follow the addresses, the environment's size and
# every path string. $RAW=1 keeps the pcs unresolved (for repeat_check.sh).
set -euo pipefail
HERE=$(cd "$(dirname "$0")" && pwd)
# Lead a process group of its own, so stop.sh stops the whole recording.
[[ $(ps -o pgid= -p $$ | tr -d ' ') == "$$" ]] || exec setsid --wait "$HERE/record_cases.sh" "$@"
CASES=$(cd "$HERE/../../crates/monsters-harness/cases" && pwd)
REC=$(realpath "$1"); BN=$(realpath "$2"); shift 2
JOBS=${JOBS:-4}
if [[ $# -eq 0 ]]; then
    set -- $(cd "$CASES/layouts" && ls *.layout | sed 's/\.layout$//')
fi
run_one() {
    local name=$1 out="${OUT_ROOT:-$CASES/recorded}/$1" work
    local seeds=${SEEDS:-1,2,3} turns=()
    [[ -n ${TURNS:-} ]] && turns=(--turns "$TURNS")
    # A work directory whose path has the same length every run, whatever
    # $TMPDIR is: the heap layout follows the length of the working
    # directory too (README, "Repeatable runs").
    work=$(mktemp -d /tmp/rd-monsters.XXXXXXXX)
    ln -s "$BN" "$work/bn"
    ln -s "$REC" "$work/rec"
    cp "$CASES/layouts/$name.layout" "$work/$name.layout"
    rm -rf "$out"; mkdir -p "$out"
    (cd "$work" && nice -n 19 ionice -c3 env -i HOME=. PATH=/usr/bin:/bin MALLOC_PERTURB_=165 \
        setarch "$(uname -m)" -R ./rec run --bn bn --user-dir ud --layout "$name.layout" \
        --seeds "$seeds" "${turns[@]}" --out-dir out --record --case "$name" >log 2>&1) ||
        { echo "FAILED $name (see $work/log)"; return 1; }
    cp "$work"/out/*.case.jsonl "$work"/out/*.dump.jsonl "$out/"
    rm -rf "$work"
    echo "recorded $name"
}
export -f run_one; export CASES HERE REC BN OUT_ROOT SEEDS TURNS RAW
status=0
printf '%s\n' "$@" | xargs -P "$JOBS" -I{} bash -c 'run_one {}' || status=$?
# pcs are only valid for this binary: resolve them to BN source lines now, every
# case recorded in one addr2line run (cases share most of their pcs).
if [[ ${RAW:-0} != 1 ]]; then
    shopt -s nullglob
    cases=()
    for name in "$@"; do cases+=("${OUT_ROOT:-$CASES/recorded}/$name"/*.case.jsonl); done
    ((${#cases[@]} == 0)) || python3 -I "$HERE/../fields-recorder/annotate_case.py" "$REC" --in-place "${cases[@]}"
fi
exit "$status"
