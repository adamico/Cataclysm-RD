//! Runs Rusted Dawn's own checks on a workspace and prints each finding.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use rd_checks::{
    BnSymbols, Error, Finding, Vocabulary, Workspace, check_bn_provenance, check_quirks,
    check_roles, check_vocabulary, commits_in, current_branch,
};

const USAGE: &str =
    "usage: rd-checks [--workspace DIR] [--repo DIR] [--roles REVISION-RANGE [--branch NAME]]";

struct Paths {
    workspace: PathBuf,
    repo: PathBuf,
    roles: Option<String>,
    branch: Option<String>,
}

impl Paths {
    fn from_args(mut args: impl Iterator<Item = String>) -> Option<Self> {
        let mut paths = Self {
            workspace: PathBuf::from("."),
            repo: PathBuf::from("."),
            roles: None,
            branch: None,
        };
        while let Some(flag) = args.next() {
            let value = args.next()?;
            match flag.as_str() {
                "--workspace" => paths.workspace = PathBuf::from(value),
                "--repo" => paths.repo = PathBuf::from(value),
                "--roles" => paths.roles = Some(value),
                "--branch" => paths.branch = Some(value),
                _ => return None,
            }
        }
        Some(paths)
    }
}

fn main() -> ExitCode {
    let Some(paths) = Paths::from_args(std::env::args().skip(1)) else {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    };
    match run(&paths) {
        Ok(findings) if findings.is_empty() => ExitCode::SUCCESS,
        Ok(findings) => {
            for finding in &findings {
                println!("{finding}");
            }
            ExitCode::FAILURE
        }
        Err(error) => {
            eprintln!("rd-checks: {error}");
            ExitCode::from(2)
        }
    }
}

fn run(paths: &Paths) -> Result<Vec<Finding>, Error> {
    let workspace = Workspace::load(&paths.workspace)?;
    let repo = &paths.repo;
    let symbols = BnSymbols::parse(&read(&repo.join("tools/rd-checks/bn-symbols.txt"))?);
    let glossaries = [
        read(&repo.join("GLOSSARY.md"))?,
        read(&repo.join("docs/game/GLOSSARY.md"))?,
    ];
    let vocabulary =
        Vocabulary::from_sources(&glossaries, &read(&repo.join("tools/vocabulary.txt"))?);
    let mut findings = check_bn_provenance(&workspace, &symbols)?;
    findings.extend(check_quirks(&workspace, &repo.join("docs/adr"))?);
    findings.extend(check_vocabulary(&workspace, &vocabulary)?);
    if let Some(range) = &paths.roles {
        let branch = match &paths.branch {
            Some(branch) => branch.clone(),
            None => current_branch(repo)?,
        };
        findings.extend(check_roles(
            &commits_in(repo, range)?,
            &workspace,
            repo,
            &branch,
        ));
    }
    Ok(findings)
}

fn read(path: &Path) -> Result<String, Error> {
    fs::read_to_string(path).map_err(|error| Error::Read(path.to_path_buf(), error))
}
