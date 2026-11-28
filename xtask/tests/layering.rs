//! The layering gates, run on small fixture workspaces under `tests/fixtures/`
//! (ADR 0006): one that obeys the layer table, and deliberate violations that
//! must fail.

mod support;

#[cfg(test)]
mod layering {
    use crate::support::run::{fixture, stderr, xtask};

    #[test]
    fn a_context_behind_its_adapter_passes() {
        let output = xtask(&["check-layers"], &fixture("layered"));
        assert!(output.status.success(), "{}", stderr(&output));
    }

    #[test]
    fn a_context_depending_on_another_context_fails() {
        let output = xtask(&["check-layers"], &fixture("context-reaches-context"));
        assert!(!output.status.success());
        assert!(
            stderr(&output).contains("fields (context) depends on combat (context)"),
            "{}",
            stderr(&output)
        );
    }

    #[test]
    fn a_module_cycle_fails() {
        let output = xtask(&["check-modules"], &fixture("module-cycle"));
        assert!(!output.status.success());
        assert!(
            stderr(&output)
                .contains("module cycle: looped::ground -> looped::sky -> looped::ground"),
            "{}",
            stderr(&output)
        );
    }
}
