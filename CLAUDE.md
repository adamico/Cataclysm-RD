## Rust workspace

Crates are deep modules: read [crates/README.md](crates/README.md) before adding a crate, a dependency between crates, a test, or a `pub` item. Tests that read BN's Content find it at `$RD_CONTENT_DIR` (the Baseline's `data/`), else `~/.cache/cataclysm-rd/bn/data`.

## Agent skills

### Issue tracker

Issues live in GitHub Issues on `adamico/Cataclysm-RD`; always pass `-R adamico/Cataclysm-RD` to `gh`. See `docs/agents/issue-tracker.md`.

### Triage labels

Default vocabulary: `needs-triage`, `needs-info`, `ready-for-agent`, `ready-for-human`, `wontfix`. See `docs/agents/triage-labels.md`.

### Domain docs

Single-context: `GLOSSARY.md` + `docs/adr/` at the repo root. See `docs/agents/domain.md`.
