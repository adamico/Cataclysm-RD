//! Runs xtask on the fixture workspaces under `tests/fixtures/`.

#[cfg(test)]
pub(crate) mod run {
    use std::path::{Path, PathBuf};
    use std::process::{Command, Output};

    /// The fixture workspace `name`, in place. Tasks run on it must not write.
    pub(crate) fn fixture(name: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures")
            .join(name)
    }

    /// Runs `cargo xtask <args>` in `dir`.
    pub(crate) fn xtask(args: &[&str], dir: &Path) -> Output {
        Command::new(env!("CARGO_BIN_EXE_xtask"))
            .args(args)
            .current_dir(dir)
            .output()
            .expect("run xtask")
    }

    /// What the task printed to stderr.
    pub(crate) fn stderr(output: &Output) -> String {
        String::from_utf8_lossy(&output.stderr).into_owned()
    }
}
