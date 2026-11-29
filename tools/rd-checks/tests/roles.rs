//! The agent-role check, against a small workspace with a context, an adapter and a harness.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use rd_checks::{Commit, Workspace, check_roles, commits_in, current_branch, is_relay_branch};

struct Fixture {
    root: PathBuf,
}

impl Fixture {
    fn new(name: &str) -> Self {
        let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("roles_{name}"));
        if root.exists() {
            fs::remove_dir_all(&root).unwrap();
        }
        fs::create_dir_all(root.join("crates")).unwrap();
        fs::write(
            root.join("Cargo.toml"),
            "[workspace]\nresolver = \"3\"\nmembers = [\"crates/*\"]\n",
        )
        .unwrap();
        let fixture = Self { root };
        fixture.add_crate("fields", "context");
        fixture.add_crate("combat-stub", "adapter");
        fixture.add_crate("fields-harness", "app");
        fixture
    }

    fn add_crate(&self, name: &str, layer: &str) {
        let dir = self.root.join("crates").join(name);
        fs::create_dir_all(dir.join("src")).unwrap();
        fs::write(
            dir.join("Cargo.toml"),
            format!(
                "[package]\nname = \"{name}\"\nversion = \"0.0.0\"\nedition = \"2024\"\n\n[package.metadata.layer]\nname = \"{layer}\"\n"
            ),
        )
        .unwrap();
        fs::write(dir.join("src/lib.rs"), "").unwrap();
    }

    fn check(&self, commits: &[Commit]) -> Vec<String> {
        self.check_on("stage-2/31-benchmark", commits)
    }

    fn check_on(&self, branch: &str, commits: &[Commit]) -> Vec<String> {
        let workspace = Workspace::load(&self.root).unwrap();
        check_roles(commits, &workspace, &self.root, branch)
            .iter()
            .map(|finding| format!("{}: {}", finding.path.display(), finding.message))
            .collect()
    }
}

fn commit(role: Option<&str>, paths: &[&str]) -> Commit {
    Commit {
        id: "abc1234".to_owned(),
        role: role.map(str::to_owned),
        paths: paths.iter().map(PathBuf::from).collect(),
    }
}

#[test]
fn translator_may_not_change_replay_tests_or_cases() {
    let fixture = Fixture::new("translator_oracle");
    let findings = fixture.check(&[commit(
        Some("translator"),
        &[
            "crates/fields/src/lib.rs",
            "crates/fields-harness/tests/replay.rs",
            "crates/fields-harness/cases/recorded/bees/seed-1.case.jsonl",
        ],
    )]);
    assert_eq!(
        findings,
        [
            "crates/fields-harness/tests/replay.rs: commit abc1234 (translator) changes the oracle, which only the test-writer may change",
            "crates/fields-harness/cases/recorded/bees/seed-1.case.jsonl: commit abc1234 (translator) changes the oracle, which only the test-writer may change",
        ]
    );
}

#[test]
fn test_writer_may_change_the_harness_but_not_contexts_or_adapters() {
    let fixture = Fixture::new("test_writer");
    let findings = fixture.check(&[commit(
        Some("test-writer"),
        &[
            "crates/fields-harness/tests/replay.rs",
            "crates/fields-harness/src/lib.rs",
            "crates/fields/src/lib.rs",
            "crates/combat-stub/src/lib.rs",
        ],
    )]);
    assert_eq!(
        findings,
        [
            "crates/fields/src/lib.rs: commit abc1234 (test-writer) changes a context or adapter crate, which only the translator may change",
            "crates/combat-stub/src/lib.rs: commit abc1234 (test-writer) changes a context or adapter crate, which only the translator may change",
        ]
    );
}

#[test]
fn reviewer_changes_nothing_and_unknown_roles_are_flagged() {
    let fixture = Fixture::new("reviewer");
    let findings = fixture.check(&[
        commit(Some("reviewer"), &["docs/notes.md"]),
        commit(Some("refactorer"), &["crates/fields/src/lib.rs"]),
    ]);
    assert_eq!(
        findings,
        [
            "docs/notes.md: commit abc1234 (reviewer) changes a file, and the reviewer only reports",
            "crates/fields/src/lib.rs: commit abc1234 (refactorer) names no known role (translator, test-writer, reviewer, conductor)",
        ]
    );
}

#[test]
fn conductor_may_change_docs_but_no_crate_or_oracle() {
    let fixture = Fixture::new("conductor");
    let findings = fixture.check(&[commit(
        Some("conductor"),
        &[
            "docs/stage-2/log.md",
            "crates/fields/src/lib.rs",
            "crates/combat-stub/tests/stub.rs",
            "crates/fields-harness/cases/recorded/bees/seed-1.case.jsonl",
        ],
    )]);
    assert_eq!(
        findings,
        [
            "crates/fields/src/lib.rs: commit abc1234 (conductor) changes a crate, which only the translator and the test-writer may change",
            "crates/combat-stub/tests/stub.rs: commit abc1234 (conductor) changes a crate, which only the translator and the test-writer may change",
            "crates/fields-harness/cases/recorded/bees/seed-1.case.jsonl: commit abc1234 (conductor) changes a crate, which only the translator and the test-writer may change",
        ]
    );
}

#[test]
fn a_relay_branch_fails_every_commit_without_a_role() {
    let fixture = Fixture::new("relay_no_role");
    let findings = fixture.check_on(
        "stage-2/40-relay-monster-turn",
        &[
            commit(Some("translator"), &["crates/fields/src/lib.rs"]),
            commit(None, &["crates/fields/src/lib.rs", "README.md"]),
        ],
    );
    assert_eq!(
        findings,
        [
            "crates/fields/src/lib.rs: commit abc1234 has no Agent-Role trailer, which every commit of relay branch stage-2/40-relay-monster-turn needs",
        ]
    );
}

#[test]
fn a_relay_branch_names_relay_after_its_ticket_number() {
    let relay = [
        "stage-2/40-relay-monster-turn",
        "relay-monster-turn",
        "month-1/19-relay-fire-spread",
    ];
    let not_relay = [
        "stage-2/32-require-role-trailers",
        "stage-2/40-monster-turn-relay",
        "stage-2/40-relayed-fix",
        "relay/40-monster-turn",
        "stage-2/monsters",
        "main",
        "HEAD",
        "",
    ];
    assert_eq!(relay.map(is_relay_branch), [true; 3]);
    assert_eq!(not_relay.map(is_relay_branch), [false; 8]);
}

#[test]
fn commits_without_a_role_are_not_checked_off_a_relay_branch() {
    let fixture = Fixture::new("no_role");
    let findings = fixture.check(&[commit(
        None,
        &[
            "crates/fields/src/lib.rs",
            "crates/fields-harness/tests/replay.rs",
        ],
    )]);
    assert_eq!(findings, Vec::<String>::new());
}

fn git(repo: &Path, args: &[&str]) {
    let status = Command::new("git")
        .arg("-C")
        .arg(repo)
        .args(["-c", "user.name=Test", "-c", "user.email=test@example.com"])
        .args(args)
        .status()
        .unwrap();
    assert!(status.success(), "git {args:?}");
}

#[test]
fn commits_in_reads_each_commit_role_and_changed_files() {
    let repo = Path::new(env!("CARGO_TARGET_TMPDIR")).join("roles_git");
    if repo.exists() {
        fs::remove_dir_all(&repo).unwrap();
    }
    fs::create_dir_all(repo.join("crates/fields/src")).unwrap();
    git(&repo, &["init", "--quiet", "--initial-branch=main"]);
    fs::write(repo.join("README.md"), "start\n").unwrap();
    git(&repo, &["add", "."]);
    git(&repo, &["commit", "--quiet", "-m", "Start"]);
    fs::write(repo.join("crates/fields/src/lib.rs"), "\n").unwrap();
    fs::write(repo.join("README.md"), "changed\n").unwrap();
    git(&repo, &["add", "."]);
    git(
        &repo,
        &[
            "commit",
            "--quiet",
            "-m",
            "Name the fire rule\n\nAgent-Role: translator\nCo-Authored-By: Someone <someone@example.com>",
        ],
    );
    fs::write(repo.join("README.md"), "again\n").unwrap();
    git(&repo, &["commit", "--quiet", "-am", "Change by hand"]);

    let commits = commits_in(&repo, "HEAD~2..HEAD").unwrap();
    let seen: Vec<(Option<&str>, Vec<&Path>)> = commits
        .iter()
        .map(|commit| {
            (
                commit.role.as_deref(),
                commit.paths.iter().map(PathBuf::as_path).collect(),
            )
        })
        .collect();
    assert_eq!(
        seen,
        [
            (None, vec![Path::new("README.md")]),
            (
                Some("translator"),
                vec![
                    Path::new("README.md"),
                    Path::new("crates/fields/src/lib.rs")
                ]
            ),
        ]
    );
}

#[test]
fn current_branch_names_the_checked_out_branch_or_head_when_detached() {
    let repo = Path::new(env!("CARGO_TARGET_TMPDIR")).join("roles_branch");
    if repo.exists() {
        fs::remove_dir_all(&repo).unwrap();
    }
    fs::create_dir_all(&repo).unwrap();
    git(&repo, &["init", "--quiet", "--initial-branch=main"]);
    fs::write(repo.join("README.md"), "start\n").unwrap();
    git(&repo, &["add", "."]);
    git(&repo, &["commit", "--quiet", "-m", "Start"]);
    git(
        &repo,
        &["switch", "--quiet", "-c", "stage-2/40-relay-monster-turn"],
    );
    assert_eq!(
        current_branch(&repo).unwrap(),
        "stage-2/40-relay-monster-turn"
    );
    git(&repo, &["switch", "--quiet", "--detach"]);
    assert_eq!(current_branch(&repo).unwrap(), "HEAD");
}
