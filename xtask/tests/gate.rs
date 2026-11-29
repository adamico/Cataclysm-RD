//! The in-diff mutation gate blocks only on new survivors (#33). A survivor
//! of an in-diff run is old when the last full run, as its context's committed
//! `COVERAGE.md` lists it, had a survivor of the same rule and mutated
//! expression; the line and column may differ. Old survivors are known gaps.

mod support;

#[cfg(test)]
mod gate {
    use crate::support::run::{fixture, stderr, xtask};

    fn stdout(output: &std::process::Output) -> String {
        String::from_utf8_lossy(&output.stdout).into_owned()
    }

    #[test]
    fn a_rename_that_moves_an_old_survivor_passes_and_lists_it_as_a_known_gap() {
        let output = xtask(&["new-survivors", "rename.out"], &fixture("new-survivors"));
        assert!(output.status.success(), "{}", stderr(&output));
        assert!(
            stdout(&output).contains("crates/fields/src/spread.rs:8:25: replace - with + in decay"),
            "{}",
            stdout(&output)
        );
    }

    #[test]
    fn a_survivor_the_last_full_run_lacks_fails_and_is_named() {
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
    fn each_old_survivor_answers_for_one_survivor_in_the_diff() {
        let output = xtask(&["new-survivors", "twice.out"], &fixture("new-survivors"));
        assert!(!output.status.success(), "{}", stdout(&output));
        assert!(
            stderr(&output).contains("crates/fields/src/spread.rs:9:25: replace - with + in decay"),
            "{}",
            stderr(&output)
        );
    }
}
