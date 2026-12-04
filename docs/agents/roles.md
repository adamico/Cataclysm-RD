# Agent roles

Every change to a context's rules goes through three agent sessions, each started fresh with only its own role's instructions: the **translator**, the **test-writer** and the **reviewer**. Their definitions are in [`.claude/agents/`](../../.claude/agents/), so a conductor (subagent type `conductor`, the session running a ticket) launches them as subagent types `translator`, `test-writer` and `reviewer`. Keeping the oracle out of the translator's reach is decided in [ADR 0004](../adr/0004-replay-recorded-draws.md).

## The relay

1. **Translator**: changes the context's rules from the ticket, commits, and hands off the rules it touched.
2. **Test-writer**: proves the replay tests catch a break in those rules, using the mutation gate, and writes or extends replay tests from recorded cases where they don't. Commits if it changed anything.
3. **Reviewer**: checks the commits of steps 1 and 2 against the ticket, the context's ADRs and the coding standards, and reports a verdict: **approve**, **changes** (naming the role that must make them) or **escalate**.

The test-writer's gate is `cargo mutants --in-diff` on the translator's diff, and it blocks only on **new survivors**. A change that touches a line brings that line's old survivors into the diff too, so `cargo xtask new-survivors mutants.out` matches each survivor to the survivor list in the context's committed `COVERAGE.md`, by rule and mutated expression rather than by line. A survivor with a match is a **Listed survivor**: the test-writer lists it and moves on, and neither closes nor escalates it. One without a match is new and must be closed.

The gate keeps `COVERAGE.md` current. Whenever the translator's diff touches a context, even with no mutants in it, the test-writer runs `cargo xtask coverage --update mutants.out` on its last gate run, after closing every new survivor: each mutant the run tested takes its new result, and the diff since `COVERAGE.md` was last committed moves the other listed names to their current lines, or drops them with the lines they were on. A ticket that targets Listed survivors closes them with tests, outside its diff, so the test-writer also runs the gate on those rules alone (`--re` in place of `--in-diff`) and updates from that run as well. `COVERAGE.md` is in the context crate, so the test-writer leaves it uncommitted and names it in its report, and the conductor has a translator session commit it before the reviewer starts.

No role or conductor starts a full mutation run (`cargo mutants` without `--in-diff` or `--re`) unless the person asks. A full run is an occasional audit outside any ticket, at the end of a Stage or before a go/no-go, and it rewrites `COVERAGE.md` with `cargo xtask coverage mutants.out`. CI's nightly full run writes its page into the job summary only, where it shows how far the committed file has drifted.

On **changes**, the conductor starts a fresh session of the named role with the reviewer's findings, then a fresh reviewer. Each role gets two rounds. A third round is an escalation.

The reviewer runs `code-review` in every round, so its approving report is the ticket's code review. The session that started the relay reads that report and runs no other review of the same commits.

To stop a relay, stop the conductor, then run `tools/monsters-recorder/stop.sh` in its worktree: it stops the recordings the roles started there.

## What each role may change

| Role        | May change                                                                                        | Never changes                                       |
| ----------- | ------------------------------------------------------------------------------------------------- | --------------------------------------------------- |
| translator  | context and adapter crates (their `src/` and `tests/`)                                            | the oracle: a harness crate's `tests/` and `cases/` |
| test-writer | harness crates (`*-harness`): replay tests, harness code; the recorders under `tools/*-recorder/` | context and adapter crates                          |
| reviewer    | nothing; it reports                                                                               | any file                                            |
| conductor   | files outside the crates: the log, notes                                                          | any crate                                           |

When a translator changes a Port's signature, it may edit a harness crate's `src/` only as far as keeping it compiling, with no change to what the harness checks. Its commit message names that edit, and the next test-writer round takes it over.

Recorded cases come only from the Reference build. No role edits a case file by hand: the test-writer adds a case by writing a layout and recording it with the recorder.

Every commit a role makes ends with an `Agent-Role:` trailer naming it, above the `Co-Authored-By:` line:

```text
Agent-Role: translator
```

The conductor's own commits on the branch (the ticket's log entry, notes) carry `Agent-Role: conductor`; the conductor may change any file outside the workspace's crates.

## Relay branches

A ticket that runs the relay works on a **relay branch**: the last part of its name, after the ticket number, starts with `relay-`, as in `stage-2/40-relay-monster-turn`. Any other name (`stage-2/32-require-role-trailers`, `stage-2/monsters`) is not a relay branch.

`rd-checks --roles <base>..HEAD [--branch <name>]` fails any commit whose trailer doesn't allow a file it changes. On a relay branch it also fails every commit without a trailer. Off a relay branch (the person's commits, and harness tickets) a commit without one is not checked. `--branch` defaults to the branch checked out; CI runs the check on every pull request and passes the pull request's branch. Merge commits are not checked.

## Build directories

Each relay runs in its own git worktree with its own `target/`. Before the first build in a fresh worktree, the conductor runs `tools/seed-target.sh`: it copies the main checkout's `target/` and `tools/rd-checks/target/` as a reflink (about a second, no extra disk space on btrfs), then touches the tracked files so that cargo rebuilds the workspace's crates once and reuses every dependency. Don't point several worktrees at one `CARGO_TARGET_DIR`: cargo locks the build directory for a whole build, so concurrent relays would wait for each other, and a workspace crate has the same artifact name in every worktree, so each relay's build would overwrite the others'. The roles build in the conductor's worktree and need nothing more.

The mutation gate keeps cargo-mutants' default of building in a copy of the tree with `--jobs 2`. `--in-place` can't run more than one job, and is slower on a relay-sized diff; `--copy-target` saves only the first of the copy's builds.

## Shell in a relay

A relay runs in a worktree-isolated subagent, which refuses any Bash call it can't prove stays inside the worktree. Each call runs from the worktree root, and its form passes the first time:

- **Edit source with the Edit tool**, never with a script (`python3`, `sed -i`) that writes it.
- **Git runs alone**: one `git` command per Bash call, with literal paths and no `cd` or shell variable in the call.
- **Notes outside the repo** (`~/.cache/cataclysm-rd/`) grow by appending with `cat >> <file> <<'EOF'`. Write one with the Write tool only after reading it.
- **A long run** (recording, the mutation gate, a full `cargo xtask check`) starts with `run_in_background`. The harness reports when it exits, and its exit code is the result: `record_cases.sh` exits non-zero when any layout fails, and the gate's codes are in the test-writer's step 1. Do the next independent step meanwhile, or end the turn and wait for that report.

## Escalating to the person

A role escalates in exactly two cases. Everything else it settles itself, or hands back through the reviewer to the role whose files must change.

- **Stuck.** The same check still fails after three distinct attempts, or the work needs something no role can produce: a tool or permission it lacks, a recorded case the recorder can't make yet, a broken Reference build.
- **The cause is a decision.** The answer changes what the port promises, not just how the code says it:
  - is this BN behaviour a rule, a **Quirk** or an **Approximation**?
  - a divergence from BN, a change to an ADR, or a new ADR;
  - a new term in a glossary, or a public name the vocabulary doesn't have;
  - a mutant listed as statistical-only instead of caught;
  - a new external crate, or a change to the layer table.

To escalate, stop and end the report with an `## Escalation` section: the question in one sentence, the options with a recommendation, and the evidence in game terms (the recorded case, the draw and BN's call site, the Observable that differs). The person decides from that section and the interface pages, without reading a function body ([ADR 0005](../adr/0005-gated-go-on-monsters.md) counts every escalation that needed one). The conductor posts the section on the ticket and adds the `needs-info` label.
