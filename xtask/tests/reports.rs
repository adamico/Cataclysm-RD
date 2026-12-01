//! The pages the person reads instead of code, and their bookkeeping, run on
//! the fixture workspaces under `tests/fixtures/`. The mutation gate's
//! exclusions must be a context's statistical-only rules or Approximations
//! (ADR 0004), the coverage report sorts a context's rules into replayed, not
//! replayed, statistical-only, Approximations and stubbed, and the interface
//! page shows a context's Port traits (ADR 0006).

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
