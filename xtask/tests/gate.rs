//! The in-diff mutation gate blocks only on new survivors (#33). A survivor
//! of an in-diff run is a **Listed survivor** when its context's committed
//! `COVERAGE.md` lists a survivor or timed-out mutant of the same rule and
//! mutated expression; the line and column may differ.

mod support;

#[cfg(test)]
mod gate {
    use crate::support::run::{fixture, stderr, xtask};

    fn stdout(output: &std::process::Output) -> String {
        String::from_utf8_lossy(&output.stdout).into_owned()
    }

    #[test]
    fn a_rename_that_moves_a_listed_survivor_passes_and_lists_it() {
        let output = xtask(&["new-survivors", "rename.out"], &fixture("new-survivors"));
        assert!(output.status.success(), "{}", stderr(&output));
        assert!(
            stdout(&output).contains("crates/fields/src/spread.rs:8:25: replace - with + in decay"),
            "{}",
            stdout(&output)
        );
    }

    #[test]
    fn a_survivor_coverage_does_not_list_fails_and_is_named() {
        let output = xtask(&["new-survivors", "new.out"], &fixture("new-survivors"));
        assert!(!output.status.success(), "{}", stdout(&output));
        let errors = stderr(&output);
        assert!(
            errors.contains("crates/fields/src/spread.rs:2:15: replace > with >= in spread_fire"),
            "{errors}"
        );
        assert!(!errors.contains("in decay"), "{errors}");
    }

    #[test]
    fn each_listed_survivor_answers_for_one_survivor_in_the_diff() {
        let output = xtask(&["new-survivors", "twice.out"], &fixture("new-survivors"));
        assert!(!output.status.success(), "{}", stdout(&output));
        assert!(
            stderr(&output).contains("crates/fields/src/spread.rs:9:25: replace - with + in decay"),
            "{}",
            stderr(&output)
        );
    }

    #[test]
    fn a_listed_timed_out_mutant_is_a_listed_survivor() {
        let output = xtask(&["new-survivors", "timeout.out"], &fixture("new-survivors"));
        assert!(output.status.success(), "{}", stderr(&output));
        assert!(
            stdout(&output).contains("crates/fields/src/spread.rs:8:25: replace - with / in decay"),
            "{}",
            stdout(&output)
        );
    }
}
