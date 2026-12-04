//! The pages the person reads instead of code, and their bookkeeping, run on
//! the fixture workspaces under `tests/fixtures/`. The mutation gate's
//! exclusions must be a context's statistical-only rules or Approximations
//! (ADR 0004), the coverage report sorts a context's rules into replayed, not
//! replayed, statistical-only, Approximations and stubbed, an update from an
//! in-diff run gives the page a full run would, and the interface page shows
//! a context's Port traits (ADR 0006).

mod support;

#[cfg(test)]
mod reports {
    use std::fs;
    use std::path::{Path, PathBuf};

    use crate::support::run::{fixture, stderr, xtask};

    /// A fresh copy of the fixture workspace `name`, for tasks that write files.
    fn copy_of(name: &str, test: &str) -> PathBuf {
        let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(test);
        if dir.exists() {
            fs::remove_dir_all(&dir).expect("clear the copy");
        }
        copy_dir(&fixture(name), &dir);
        dir
    }

    fn copy_dir(from: &Path, to: &Path) {
        fs::create_dir_all(to).expect("create dir");
        for entry in fs::read_dir(from).expect("read dir") {
            let entry = entry.expect("entry");
            let target = to.join(entry.file_name());
            if entry.file_type().expect("file type").is_dir() {
                copy_dir(&entry.path(), &target);
            } else {
                fs::copy(entry.path(), target).expect("copy file");
            }
        }
    }

    fn coverage_page(test: &str) -> String {
        let dir = copy_of("oracle", test);
        let output = xtask(&["coverage", "mutants.out"], &dir);
        assert!(output.status.success(), "{}", stderr(&output));
        fs::read_to_string(dir.join("crates/fields/COVERAGE.md")).expect("COVERAGE.md")
    }

    fn section<'page>(page: &'page str, heading: &str) -> &'page str {
        let start = page.find(heading).expect(heading);
        let rest = &page[start + heading.len()..];
        rest.find("\n## ").map_or(rest, |end| &rest[..end])
    }

    #[test]
    fn exclusions_on_the_statistical_only_or_approximation_lists_pass() {
        let output = xtask(&["check-oracle"], &fixture("oracle"));
        assert!(output.status.success(), "{}", stderr(&output));
    }

    #[test]
    fn an_exclusion_on_no_statistical_only_list_fails() {
        let output = xtask(&["check-oracle"], &fixture("oracle-unlisted-exclusion"));
        assert!(!output.status.success());
        assert!(
            stderr(&output).contains(r"crates/fields/src/spread\.rs:"),
            "{}",
            stderr(&output)
        );
    }

    #[test]
    fn a_missing_gate_config_fails() {
        let dir = copy_of("oracle", "a_missing_gate_config_fails");
        fs::remove_file(dir.join(".cargo/mutants.toml")).expect("remove mutants.toml");
        let output = xtask(&["check-oracle"], &dir);
        assert!(!output.status.success());
        assert!(
            stderr(&output).contains("could not read") && stderr(&output).contains("mutants.toml"),
            "{}",
            stderr(&output)
        );
    }

    #[test]
    fn exclusions_that_are_not_a_list_fail() {
        let dir = copy_of("oracle", "exclusions_that_are_not_a_list_fail");
        fs::write(
            dir.join(".cargo/mutants.toml"),
            "exclude_re = 'crates/fields/src/batch\\.rs:'\n",
        )
        .expect("write mutants.toml");
        let output = xtask(&["check-oracle"], &dir);
        assert!(!output.status.success());
        assert!(
            stderr(&output).contains("`exclude_re` is not a list"),
            "{}",
            stderr(&output)
        );
    }

    #[test]
    fn a_listed_rule_whose_mutants_are_not_a_list_fails() {
        let dir = copy_of("oracle", "a_listed_rule_whose_mutants_are_not_a_list_fails");
        let manifest = dir.join("crates/fields/Cargo.toml");
        let text = fs::read_to_string(&manifest).expect("read Cargo.toml");
        let text = text.replace(
            "mutants = ['crates/fields/src/spread\\.rs:9:']",
            "mutants = 'crates/fields/src/spread\\.rs:9:'",
        );
        fs::write(&manifest, text).expect("write Cargo.toml");
        let output = xtask(&["check-oracle"], &dir);
        assert!(!output.status.success());
        assert!(
            stderr(&output).contains("rule `Spread ties` needs a `mutants` list"),
            "{}",
            stderr(&output)
        );
    }

    #[test]
    fn a_rule_whose_mutants_all_fail_a_replay_test_is_replayed() {
        let page = coverage_page("a_rule_whose_mutants_all_fail_a_replay_test_is_replayed");
        let replayed = section(&page, "## Replayed");
        assert!(
            replayed.contains("| `spread.rs` | `spread_fire` | 2 |"),
            "{page}"
        );
        assert!(!replayed.contains("`decay`"), "{page}");
    }

    #[test]
    fn a_rule_with_a_surviving_mutant_is_not_replayed() {
        let page = coverage_page("a_rule_with_a_surviving_mutant_is_not_replayed");
        let gaps = section(&page, "## Not replayed");
        assert!(
            gaps.contains("| `spread.rs` | `decay` | 1 | 1 | 1 |"),
            "{page}"
        );
        assert!(
            gaps.contains("`crates/fields/src/spread.rs:6:15: replace - with + in decay`"),
            "{page}"
        );
    }

    /// The names in the `<details>` list whose summary ends in `kind`.
    fn listed<'page>(page: &'page str, kind: &str) -> &'page str {
        let summary = format!(" {kind}</summary>");
        let start = page.find(&summary).expect(kind);
        let rest = &page[start..];
        &rest[..rest.find("</details>").expect("</details>")]
    }

    /// `COVERAGE.md` of the `coverage-update` fixture after each xtask run in `runs`.
    fn page_after(test: &str, runs: &[&[&str]]) -> String {
        let dir = copy_of("coverage-update", test);
        for args in runs {
            let output = xtask(args, &dir);
            assert!(output.status.success(), "{}", stderr(&output));
        }
        fs::read_to_string(dir.join("crates/fields/COVERAGE.md")).expect("COVERAGE.md")
    }

    #[test]
    fn an_update_with_no_mutants_moves_listed_names_to_their_new_lines() {
        let updated = page_after(
            "an_update_with_no_mutants_moves_listed_names_to_their_new_lines",
            &[
                &["coverage", "before-full.out"],
                &[
                    "coverage",
                    "--update",
                    "none.out",
                    "--list",
                    "shifted.list.json",
                    "--diff",
                    "shifted.diff",
                ],
            ],
        );
        let full = page_after(
            "an_update_with_no_mutants_moves_listed_names_to_their_new_lines-full",
            &[&["coverage", "shifted-full.out"]],
        );
        assert_eq!(updated, full);
    }

    #[test]
    fn an_update_gives_the_page_a_full_run_would() {
        let updated = page_after(
            "an_update_gives_the_page_a_full_run_would",
            &[
                &["coverage", "before-full.out"],
                &[
                    "coverage",
                    "--update",
                    "in-diff.out",
                    "--list",
                    "after.list.json",
                    "--diff",
                    "after.diff",
                ],
            ],
        );
        let full = page_after(
            "an_update_gives_the_page_a_full_run_would-full",
            &[&["coverage", "after-full.out"]],
        );
        assert_eq!(updated, full);
    }

    #[test]
    fn an_update_reads_the_older_page_whose_survivors_and_timeouts_share_one_list() {
        let dir = copy_of(
            "coverage-update",
            "an_update_reads_the_older_page_whose_survivors_and_timeouts_share_one_list",
        );
        let page = dir.join("crates/fields/COVERAGE.md");
        let output = xtask(&["coverage", "before-full.out"], &dir);
        assert!(output.status.success(), "{}", stderr(&output));
        let text = fs::read_to_string(&page).expect("COVERAGE.md");
        let older = text
            .replace(
                "<details><summary>6 surviving mutants</summary>",
                "<details><summary>7 surviving or timed-out mutants</summary>",
            )
            .replace(
                "\n</details>\n\n<details><summary>1 timed-out mutants</summary>\n\n",
                "",
            );
        assert_ne!(older, text, "the fixture's page changed shape:\n{text}");
        fs::write(&page, older).expect("write");
        let output = xtask(
            &[
                "coverage",
                "--update",
                "none.out",
                "--list",
                "before.list.json",
                "--diff",
                "none.diff",
            ],
            &dir,
        );
        assert!(output.status.success(), "{}", stderr(&output));
        let updated = fs::read_to_string(&page).expect("COVERAGE.md");
        assert!(
            section(&updated, "## Not replayed").contains("| `spread.rs` | `decay` | 2 | 0 | 2 |"),
            "{updated}"
        );
    }

    #[test]
    fn an_update_whose_listed_name_matches_no_mutant_fails_and_leaves_the_page() {
        let dir = copy_of(
            "coverage-update",
            "an_update_whose_listed_name_matches_no_mutant_fails_and_leaves_the_page",
        );
        let page = dir.join("crates/fields/COVERAGE.md");
        let output = xtask(&["coverage", "before-full.out"], &dir);
        assert!(output.status.success(), "{}", stderr(&output));
        let text = fs::read_to_string(&page).expect("COVERAGE.md");
        let name = listed(&text, "surviving mutants")
            .lines()
            .find_map(|line| line.strip_prefix("- `")?.strip_suffix('`'))
            .expect("a listed survivor")
            .to_owned();
        let (file, rest) = name.split_once(':').expect("file:line:column");
        let (_, rest) = rest.split_once(':').expect("line:column");
        let stale = format!("{file}:99999:{rest}");
        let stale_page = text.replace(&name, &stale);
        fs::write(&page, &stale_page).expect("write");
        let output = xtask(
            &[
                "coverage",
                "--update",
                "none.out",
                "--list",
                "before.list.json",
                "--diff",
                "none.diff",
            ],
            &dir,
        );
        assert!(!output.status.success(), "the update passed");
        assert!(
            stderr(&output).contains(&stale) && stderr(&output).contains("full run"),
            "{}",
            stderr(&output)
        );
        assert_eq!(fs::read_to_string(&page).expect("COVERAGE.md"), stale_page);
    }

    fn git(args: &[&str], dir: &Path) {
        let output = std::process::Command::new("git")
            .args(args)
            .current_dir(dir)
            .output()
            .expect("run git");
        assert!(output.status.success(), "git {args:?}: {}", stderr(&output));
    }

    fn commit(dir: &Path, message: &str) {
        git(&["add", "."], dir);
        git(
            &[
                "-c",
                "user.name=fixture",
                "-c",
                "user.email=fixture@example.invalid",
                "commit",
                "--quiet",
                "-m",
                message,
            ],
            dir,
        );
    }

    fn without_last_full_run(page: &str) -> String {
        page.lines()
            .filter(|line| !line.starts_with("Last full run: "))
            .collect::<Vec<_>>()
            .join("\n")
    }

    #[test]
    fn an_update_moves_listed_names_by_the_diff_since_the_page_was_committed() {
        let dir = copy_of(
            "coverage-update",
            "an_update_moves_listed_names_by_the_diff_since_the_page_was_committed",
        );
        let source = dir.join("crates/fields/src/spread.rs");
        let after = fs::read_to_string(&source).expect("spread.rs");
        fs::copy(dir.join("before-spread.rs"), &source).expect("before spread.rs");
        git(&["init", "--quiet"], &dir);
        commit(&dir, "the sources");
        let output = xtask(&["coverage", "before-full.out"], &dir);
        assert!(output.status.success(), "{}", stderr(&output));
        commit(&dir, "the page");
        fs::write(&source, after).expect("after spread.rs");
        let output = xtask(
            &[
                "coverage",
                "--update",
                "in-diff.out",
                "--list",
                "after.list.json",
            ],
            &dir,
        );
        assert!(output.status.success(), "{}", stderr(&output));
        let updated = fs::read_to_string(dir.join("crates/fields/COVERAGE.md")).expect("page");
        let full = page_after(
            "an_update_moves_listed_names_by_the_diff_since_the_page_was_committed-full",
            &[&["coverage", "after-full.out"]],
        );
        assert_eq!(
            without_last_full_run(&updated),
            without_last_full_run(&full)
        );
    }

    #[test]
    fn an_update_keeps_the_last_full_runs_commit() {
        let dir = copy_of(
            "coverage-update",
            "an_update_keeps_the_last_full_runs_commit",
        );
        let page = dir.join("crates/fields/COVERAGE.md");
        let output = xtask(&["coverage", "before-full.out"], &dir);
        assert!(output.status.success(), "{}", stderr(&output));
        let text = fs::read_to_string(&page).expect("COVERAGE.md");
        let line = text
            .lines()
            .find(|line| line.starts_with("Last full run: "))
            .expect("Last full run line")
            .to_owned();
        fs::write(&page, text.replace(&line, "Last full run: `abc1234`.")).expect("write");
        let output = xtask(
            &[
                "coverage",
                "--update",
                "in-diff.out",
                "--list",
                "after.list.json",
                "--diff",
                "after.diff",
            ],
            &dir,
        );
        assert!(output.status.success(), "{}", stderr(&output));
        let updated = fs::read_to_string(&page).expect("COVERAGE.md");
        assert!(
            updated.contains("\nLast full run: `abc1234`.\n"),
            "{updated}"
        );
    }

    #[test]
    fn a_full_run_names_the_commit_it_ran_on() {
        let page = coverage_page("a_full_run_names_the_commit_it_ran_on");
        let commit = page
            .lines()
            .find_map(|line| line.strip_prefix("Last full run: `"))
            .and_then(|rest| rest.strip_suffix("`."))
            .unwrap_or_else(|| panic!("no `Last full run` line:\n{page}"));
        assert!(
            commit.len() >= 7 && commit.chars().all(|digit| digit.is_ascii_hexdigit()),
            "{page}"
        );
    }

    #[test]
    fn timed_out_mutants_are_listed_apart_from_survivors() {
        let page = coverage_page("timed_out_mutants_are_listed_apart_from_survivors");
        let survived = listed(&page, "surviving mutants");
        let timed_out = listed(&page, "timed-out mutants");
        assert!(
            survived.contains("- `crates/fields/src/spread.rs:6:15: replace - with + in decay`")
                && !survived.contains("replace - with / in decay"),
            "{page}"
        );
        assert!(
            timed_out.contains("- `crates/fields/src/spread.rs:6:15: replace - with / in decay`"),
            "{page}"
        );
    }

    #[test]
    fn unviable_mutants_are_listed_by_name() {
        let page = coverage_page("unviable_mutants_are_listed_by_name");
        let unviable = section(&page, "## Unviable");
        assert!(
            unviable.contains(
                "- `crates/fields/src/spread.rs:2:5: replace spread_fire -> bool with false`"
            ),
            "{page}"
        );
    }

    #[test]
    fn the_statistical_only_list_is_reported_with_its_reasons() {
        let page = coverage_page("the_statistical_only_list_is_reported_with_its_reasons");
        let statistical = section(&page, "## Statistical-only");
        assert!(
            statistical.contains(
                "- **Spread ties**: The Baseline breaks ties in hash order. Excluded from the gate: `crates/fields/src/spread\\.rs:9:`"
            ),
            "{page}"
        );
        assert!(!statistical.contains("Batch decay"), "{page}");
    }

    #[test]
    fn approximations_are_reported_apart_from_the_statistical_only_list() {
        let page =
            coverage_page("approximations_are_reported_apart_from_the_statistical_only_list");
        let approximations = section(&page, "## Approximations");
        assert!(
            approximations.contains(
                "- **Batch decay**: Off in the Reference build, so no case reaches it. Excluded from the gate: `crates/fields/src/batch\\.rs:`"
            ),
            "{page}"
        );
    }

    #[test]
    fn port_methods_are_stubbed_and_name_their_adapters() {
        let page = coverage_page("port_methods_are_stubbed_and_name_their_adapters");
        let stubbed = section(&page, "## Stubbed");
        assert!(
            stubbed.contains("| `Combat` | `deal_damage`, `is_alive` | `combat-stub` |"),
            "{page}"
        );
    }

    #[test]
    fn the_interface_page_shows_each_port_trait_with_its_signatures() {
        let dir = copy_of("oracle", "interface-ports");
        let output = xtask(&["interface"], &dir);
        assert!(output.status.success(), "{}", stderr(&output));
        let page =
            fs::read_to_string(dir.join("crates/fields/INTERFACE.md")).expect("INTERFACE.md");
        let ports = section(&page, "## Ports");
        assert!(
            ports.contains(
                "pub trait Combat {\n    fn deal_damage(&mut self, amount: i32) -> i32;\n    fn is_alive(&self) -> bool;\n}\n"
            ),
            "{page}"
        );
    }
}
