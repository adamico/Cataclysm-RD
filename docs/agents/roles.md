# Agent roles

Every change to a context's rules goes through three agent sessions, each started fresh with only its own role's instructions: the **translator**, the **test-writer** and the **reviewer**. Their definitions are in [`.claude/agents/`](../../.claude/agents/), so a conductor session (the one running a ticket) launches them as subagent types `translator`, `test-writer` and `reviewer`. Keeping the oracle out of the translator's reach is decided in [ADR 0004](../adr/0004-replay-recorded-draws.md).

## The relay

1. **Translator**: changes the context's rules from the ticket, commits, and hands off the rules it touched.
2. **Test-writer**: proves the replay tests catch a break in those rules, using the mutation gate, and writes or extends replay tests from recorded cases where they don't. Commits if it changed anything.
3. **Reviewer**: checks the commits of steps 1 and 2 against the ticket, the context's ADRs and the coding standards, and reports a verdict: **approve**, **changes** (naming the role that must make them) or **escalate**.

The test-writer's gate is `cargo mutants --in-diff` on the translator's diff, and it blocks only on **new survivors**. A change that touches a line brings that line's old survivors into the diff too, so `cargo xtask new-survivors mutants.out` matches each survivor to the last full run, the survivor list in the context's committed `COVERAGE.md`, by rule and mutated expression rather than by line. A survivor with a match is a **known gap**: the test-writer lists it and moves on, and neither closes nor escalates it. One without a match is new and must be closed. The full run still shows the whole backlog.

On **changes**, the conductor starts a fresh session of the named role with the reviewer's findings, then a fresh reviewer. Each role gets two rounds. A third round is an escalation.

## What each role may change

| Role        | May change                                               | Never changes                                       |
| ----------- | -------------------------------------------------------- | --------------------------------------------------- |
| translator  | context and adapter crates (their `src/` and `tests/`)   | the oracle: a harness crate's `tests/` and `cases/` |
| test-writer | harness crates (`*-harness`): replay tests, harness code | context and adapter crates                          |
| reviewer    | nothing; it reports                                      | any file                                            |

Recorded cases come only from the Reference build. No role edits a case file by hand: the test-writer adds a case by writing a layout and recording it with the recorder.

Every commit a role makes ends with an `Agent-Role:` trailer naming it, above the `Co-Authored-By:` line:

```text
Agent-Role: translator
```

`rd-checks --roles <base>..HEAD` fails any commit whose trailer doesn't allow a file it changes, and CI runs it on every pull request. Commits without the trailer (the person's, and harness tickets) are not checked, so the reviewer also fails a role's work that lacks it.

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
