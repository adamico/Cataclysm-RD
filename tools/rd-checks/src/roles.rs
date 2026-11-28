use std::path::{Path, PathBuf};
use std::process::Command;

use crate::error::Error;
use crate::finding::{Check, Finding};
use crate::workspace::Workspace;

const ABBREVIATED_ID: usize = 10;
const HARNESS_SUFFIX: &str = "-harness";
const ORACLE_DIRS: [&str; 2] = ["tests", "cases"];
const TRANSLATED_LAYERS: [&str; 2] = ["context", "adapter"];

/// One commit, as the role check sees it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Commit {
    /// The commit's id, abbreviated or not.
    pub id: String,
    /// Its `Agent-Role` trailer, if it has one.
    pub role: Option<String>,
    /// The files it changes, relative to the repository root.
    pub paths: Vec<PathBuf>,
}

/// Finds commits whose `Agent-Role` trailer forbids a file they change: a translator changing the oracle (a harness crate's `tests/` or `cases/`), or a test-writer changing a context or adapter crate. Commits without the trailer are not checked.
#[must_use]
pub fn check_roles(commits: &[Commit], workspace: &Workspace, repo: &Path) -> Vec<Finding> {
    let boundaries = Boundaries::of(workspace, repo);
    let mut findings = Vec::new();
    for commit in commits {
        let Some(role) = commit.role.as_deref() else {
            continue;
        };
        for path in &commit.paths {
            if let Some(reason) = boundaries.forbids(role, path) {
                findings.push(Finding {
                    path: path.clone(),
                    line: 0,
                    check: Check::Role,
                    message: format!("commit {} ({role}) {reason}", commit.id),
                });
            }
        }
    }
    findings
}

struct Boundaries {
    oracle: Vec<PathBuf>,
    translated: Vec<PathBuf>,
}

impl Boundaries {
    fn of(workspace: &Workspace, repo: &Path) -> Self {
        let oracle = workspace
            .crates
            .iter()
            .filter(|member| member.name.ends_with(HARNESS_SUFFIX))
            .flat_map(|member| {
                let root = relative_root(&member.root, repo);
                ORACLE_DIRS.map(|dir| root.join(dir))
            })
            .collect();
        let translated = workspace
            .crates
            .iter()
            .filter(|member| {
                member
                    .layer
                    .as_deref()
                    .is_some_and(|layer| TRANSLATED_LAYERS.contains(&layer))
            })
            .map(|member| relative_root(&member.root, repo))
            .collect();
        Self { oracle, translated }
    }

    fn forbids(&self, role: &str, path: &Path) -> Option<&'static str> {
        let under = |dirs: &[PathBuf]| dirs.iter().any(|dir| path.starts_with(dir));
        match role {
            "translator" if under(&self.oracle) => {
                Some("changes the oracle, which only the test-writer may change")
            }
            "test-writer" if under(&self.translated) => {
                Some("changes a context or adapter crate, which only the translator may change")
            }
            "reviewer" => Some("changes a file, and the reviewer only reports"),
            "translator" | "test-writer" => None,
            _ => Some("names no known role (translator, test-writer, reviewer)"),
        }
    }
}

/// The non-merge commits of `range` in the repository at `repo`, newest first, each with its `Agent-Role` trailer and the files it changes.
///
/// # Errors
///
/// When git can't be run, or fails on the range.
pub fn commits_in(repo: &Path, range: &str) -> Result<Vec<Commit>, Error> {
    git_output(repo, &["rev-list", "--no-merges", range])?
        .lines()
        .map(|id| {
            let role = git_output(
                repo,
                &[
                    "show",
                    "--no-patch",
                    "--format=%(trailers:key=Agent-Role,valueonly,separator=%x2C)",
                    id,
                ],
            )?;
            let role = role.trim();
            let paths = git_output(
                repo,
                &[
                    "diff-tree",
                    "--no-commit-id",
                    "--name-only",
                    "-r",
                    "--root",
                    id,
                ],
            )?;
            Ok(Commit {
                id: id.chars().take(ABBREVIATED_ID).collect(),
                role: (!role.is_empty()).then(|| role.to_owned()),
                paths: paths.lines().map(PathBuf::from).collect(),
            })
        })
        .collect()
}

fn git_output(repo: &Path, args: &[&str]) -> Result<String, Error> {
    let output = Command::new("git")
        .arg("-C")
        .arg(repo)
        .args(args)
        .output()
        .map_err(|error| Error::Git(args.join(" "), error.to_string()))?;
    if !output.status.success() {
        return Err(Error::Git(
            args.join(" "),
            String::from_utf8_lossy(&output.stderr).trim().to_owned(),
        ));
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

fn relative_root(root: &Path, repo: &Path) -> PathBuf {
    let repo = repo.canonicalize().unwrap_or_else(|_| repo.to_path_buf());
    let root = root.canonicalize().unwrap_or_else(|_| root.to_path_buf());
    root.strip_prefix(&repo)
        .map_or_else(|_| root.clone(), Path::to_path_buf)
}
