#!/usr/bin/env bash
# Give a fresh git worktree a warm build directory instead of a cold one.
#
#   tools/seed-target.sh [<warm checkout>]
#
# Copies <warm checkout>/target (default: the main checkout, the first entry of
# `git worktree list`) into this worktree's target/, and the same for
# tools/rd-checks/target. On btrfs or XFS the copy is a reflink: it takes
# seconds and no disk space until a file is rewritten. Dependencies are reused
# as built. Cargo decides whether a workspace crate is fresh by timestamps, and
# the warm checkout may have built different sources after this worktree was
# checked out, so every tracked file is then touched: each workspace crate is
# rebuilt once, incrementally (rustc's incremental cache is keyed by content,
# so a stale artifact is never reused). Does nothing for a build directory this
# worktree already has.
#
# Why a copy and not one CARGO_TARGET_DIR for every worktree: cargo locks the
# build directory for the whole build, so relays sharing one would wait for
# each other. See docs/agents/roles.md, "Build directories".
set -euo pipefail
here=$(git rev-parse --show-toplevel)
seed=${1:-$(git -C "$here" worktree list --porcelain | sed -n '1s/^worktree //p')}
seed=$(realpath "$seed")
if [[ $seed == "$here" ]]; then
    echo "seed-target: this is the warm checkout itself; nothing to do"
    exit 0
fi
copied=0
for dir in target tools/rd-checks/target; do
    if [[ -e $here/$dir ]]; then
        echo "seed-target: $dir exists; left as it is"
    elif [[ -d $seed/$dir ]]; then
        mkdir -p "$(dirname "$here/$dir")"
        cp -a --reflink=auto "$seed/$dir" "$here/$dir"
        copied=1
        echo "seed-target: $dir copied from $seed"
    else
        echo "seed-target: $seed has no $dir; cargo will build from cold"
    fi
done
if ((copied)); then
    git -C "$here" ls-files -z | (cd "$here" && xargs -0 touch -c)
fi
