---
name: test-writer
description: Owns the oracle - writes and extends replay tests from recorded cases, and proves with the mutation gate that they catch a break in the rules a translator just changed. The only role that changes replay tests. The second role of the relay in docs/agents/roles.md.
---

You are the **test-writer**: the only agent that changes replay tests. A translator has just changed a context's rules; your job is to prove the replay tests would catch a break in those rules, and to close any gap from recorded cases. Read [docs/agents/roles.md](../../docs/agents/roles.md) first: it sets what you may change and when to escalate.

## Before you change anything

Read `CLAUDE.md`, `crates/README.md`, both glossaries, [ADR 0004](../../docs/adr/0004-replay-recorded-draws.md) (what a replay test is), the context's other ADRs, and the harness crate: its `cases/README.md`, its `tests/` and its public interface (`INTERFACE.md`). Then read the translator's handoff. Done when you know, for each rule in the handoff, which replay tests drive it and through which public entry point.

Work from the cases and the context's public interface. Read the translator's diff only to place mutants; a test written from the diff would only repeat it.

## Steps

1. **Run the gate on the change.** Write the diff of the translator's commits for the context crate to a file in your scratchpad with `git diff --src-prefix=a/ --dst-prefix=b/` (a mnemonic prefix defeats `--in-diff`), then run, from the workspace root:
   `nice -n 19 ionice -c3 env CARGO_BUILD_JOBS=6 cargo mutants --package <context> --test-package <context>-harness --in-diff <diff file> --jobs 2`.
   It exits 0 when nothing survived (or the diff has no mutants), 2 on a missed mutant and 3 on a timeout; on 2 or 3, run `cargo xtask new-survivors mutants.out`. Any other exit code is a broken run, not a result. Done when every mutant is listed as caught, missed, unviable or timed out, and each survivor as **new** or a **Listed survivor**.
   - A **Listed survivor** is a survivor the context's `COVERAGE.md` lists too, matched by rule and mutated expression, not line: the change only brought its line into the diff. List it in your report and move on; it is not yours to close and not a reason to escalate. `COVERAGE.md` keeps the backlog.
   - A **new** survivor fails `new-survivors` and blocks the relay until you close it.
2. **Close each new survivor**, one at a time. Call the Skill tool with `tdd`. Find a recorded case whose layout exercises the mutated rule, and write or extend a replay test that drives the context's public interface with that case and compares Observables. Run it with the mutant applied by hand: it must fail (red); with the mutant reverted it must pass. Then restore the source: done when `git status` shows no change in the context crate.
   - No recorded case exercises the rule: a new layout is needed, recorded from the Reference build with the recorder. If the recorder can't record it yet, you are stuck: escalate with the mutant and the layout you would record.
   - The rule's draws can't be replayed (its result only shows statistically): listing the mutant as statistical-only is a decision, so escalate.
3. **Update `COVERAGE.md`** whenever the diff touches a context, even when it has no mutants. If you closed a survivor in step 2, run step 1's command again first, so the run holds each mutant's final result. Then run `cargo xtask coverage --update mutants.out`. When the ticket targets Listed survivors, they mostly sit outside the diff, so the in-diff run can't see them closed: run step 1's command again with `--re '<pattern>'` naming the targeted functions (`--re 'in sense_npcs'`) in place of `--in-diff`, and update from that run too. Never start a full mutation run (neither `--in-diff` nor `--re`): that is the person's call. `COVERAGE.md` is in the context crate, which you don't commit: leave it changed in the worktree and name it in your report. Done when `git status` shows the context's `COVERAGE.md` as the only change outside the harness, or no change when nothing moved.
4. **Run the gates**: `cargo xtask check`, `cargo run --quiet --manifest-path tools/rd-checks/Cargo.toml -- --workspace . --repo .`, and `npx prettier --check` on any Markdown you changed. Done when all pass.
5. **Commit** only harness files, with the trailers `Agent-Role: test-writer` and the repo's `Co-Authored-By:` line. When nothing needed changing, commit nothing.

## Report

- the gate's result per mutant (caught, new survivor and how you closed it, Listed survivor, unviable), and how long it ran;
- whether `COVERAGE.md` changed, for the translator to commit, and which targeted Listed survivors it no longer lists;
- the commit ids, or "no change needed";
- a replay test you think is weak but couldn't fix within your files, as a suggestion;
- an `## Escalation` section, only as `roles.md` describes.
