use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::fs;
use std::path::Path;
use std::process::Command;

use cargo_metadata::{Metadata, Package};
use serde_json::Value;

use crate::moves::Moves;
use crate::ports::port_traits;
use crate::workspace::{crate_dir, layer_name, members, parse, read, rust_files};

const MUTANTS_CONFIG: &str = ".cargo/mutants.toml";
const COVERAGE_FILE: &str = "COVERAGE.md";
const CONTEXT_LAYER: &str = "context";
const OUTSIDE_ANY_FUNCTION: &str = "(outside any function)";
const LAST_FULL_RUN: &str = "Last full run";
const NOT_REPLAYED: &str = "Not replayed";
const UNVIABLE: &str = "Unviable";
const SURVIVED_LIST: &str = "surviving mutants";
const TIMED_OUT_LIST: &str = "timed-out mutants";
const UNVIABLE_LIST: &str = "unviable mutants";

const STATISTICAL_ONLY: &str = "statistical-only";
const APPROXIMATION: &str = "approximation";

struct Exclusion {
    rule: String,
    reason: String,
    mutants: Option<Vec<String>>,
}

fn exclusions(package: &Package, list: &str) -> Vec<Exclusion> {
    let entries = package
        .metadata
        .pointer(&format!("/oracle/{list}"))
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let text = |entry: &Value, key: &str| {
        entry
            .get(key)
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned()
    };
    entries
        .iter()
        .map(|entry| Exclusion {
            rule: text(entry, "rule"),
            reason: text(entry, "reason"),
            mutants: entry
                .get("mutants")
                .and_then(Value::as_array)
                .map(|patterns| {
                    patterns
                        .iter()
                        .filter_map(Value::as_str)
                        .map(str::to_owned)
                        .collect()
                }),
        })
        .collect()
}

fn contexts(metadata: &Metadata) -> Vec<&Package> {
    members(metadata)
        .into_iter()
        .filter(|package| layer_name(package) == Some(CONTEXT_LAYER))
        .collect()
}

fn gate_exclusions(workspace_root: &Path) -> Result<Vec<String>, String> {
    let path = workspace_root.join(MUTANTS_CONFIG);
    let text = fs::read_to_string(&path)
        .map_err(|error| format!("could not read {}: {error}", path.display()))?;
    let config: toml::Table = text
        .parse()
        .map_err(|error| format!("could not parse {}: {error}", path.display()))?;
    let Some(patterns) = config.get("exclude_re") else {
        return Ok(Vec::new());
    };
    let patterns = patterns
        .as_array()
        .ok_or_else(|| format!("`exclude_re` is not a list in {}", path.display()))?;
    Ok(patterns
        .iter()
        .filter_map(toml::Value::as_str)
        .map(str::to_owned)
        .collect())
}

pub(crate) fn check_oracle(metadata: &Metadata) -> Result<(), String> {
    let excluded: BTreeSet<String> = gate_exclusions(metadata.workspace_root.as_std_path())?
        .into_iter()
        .collect();
    let mut listed = BTreeSet::new();
    let mut problems = Vec::new();
    for package in contexts(metadata) {
        for list in [STATISTICAL_ONLY, APPROXIMATION] {
            for entry in exclusions(package, list) {
                if entry.rule.is_empty() || entry.reason.is_empty() {
                    problems.push(format!(
                        "{}: a {list} entry needs a `rule` and a `reason`",
                        package.name
                    ));
                }
                let Some(patterns) = entry.mutants else {
                    problems.push(format!(
                        "{}: {list} rule `{}` needs a `mutants` list",
                        package.name, entry.rule
                    ));
                    continue;
                };
                for pattern in patterns {
                    if !excluded.contains(&pattern) {
                        problems.push(format!(
                            "{}: {list} rule `{}` lists `{pattern}`, but {MUTANTS_CONFIG} doesn't exclude it",
                            package.name, entry.rule
                        ));
                    }
                    listed.insert(pattern);
                }
            }
        }
    }
    for pattern in excluded.difference(&listed) {
        problems.push(format!(
            "`{pattern}` is excluded from the mutation gate in {MUTANTS_CONFIG}, but is on no context's statistical-only or approximation list"
        ));
    }
    if problems.is_empty() {
        println!(
            "{} mutation gate exclusions, each on a statistical-only or approximation list",
            excluded.len()
        );
        Ok(())
    } else {
        Err(format!(
            "mutation gate exclusions and statistical-only or approximation lists disagree (ADR 0004):\n  {}",
            problems.join("\n  ")
        ))
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Status {
    Caught,
    Survived,
    TimedOut,
    Unviable,
}

impl Status {
    fn of_summary(summary: &str) -> Status {
        match summary {
            "CaughtMutant" => Status::Caught,
            "MissedMutant" => Status::Survived,
            "Timeout" => Status::TimedOut,
            _ => Status::Unviable,
        }
    }
}

#[derive(Default)]
struct Tally {
    caught: usize,
    survived: Vec<String>,
    timed_out: Vec<String>,
    unviable: Vec<String>,
}

struct Mutant {
    package: String,
    file: String,
    function: String,
    name: String,
    status: Status,
}

impl Mutant {
    fn of_json(mutant: &Value, status: Status) -> Mutant {
        let text =
            |value: Option<&Value>| value.and_then(Value::as_str).unwrap_or_default().to_owned();
        let function = text(mutant.pointer("/function/function_name"));
        Mutant {
            package: text(mutant.get("package")),
            file: text(mutant.get("file")),
            function: if function.is_empty() {
                OUTSIDE_ANY_FUNCTION.to_owned()
            } else {
                function
            },
            name: text(mutant.get("name")),
            status,
        }
    }
}

fn parse_json(path: &Path) -> Result<Value, String> {
    serde_json::from_str(&read(path)?)
        .map_err(|error| format!("could not parse {}: {error}", path.display()))
}

fn outcomes(mutants_out: &Path) -> Result<Vec<Mutant>, String> {
    let json = parse_json(&mutants_out.join("outcomes.json"))?;
    Ok(json
        .get("outcomes")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|outcome| {
            let summary = outcome.get("summary").and_then(Value::as_str)?;
            Some(Mutant::of_json(
                outcome.pointer("/scenario/Mutant")?,
                Status::of_summary(summary),
            ))
        })
        .collect())
}

fn mutant_list(json: &Value) -> Vec<Mutant> {
    json.as_array()
        .into_iter()
        .flatten()
        .map(|mutant| Mutant::of_json(mutant, Status::Caught))
        .collect()
}

fn run(program: &str, args: &[&str], dir: &Path) -> Result<Vec<u8>, String> {
    let command = format!("{program} {}", args.join(" "));
    let output = Command::new(program)
        .args(args)
        .current_dir(dir)
        .output()
        .map_err(|error| format!("could not run {command}: {error}"))?;
    if output.status.success() {
        Ok(output.stdout)
    } else {
        Err(format!(
            "{command} failed: {}",
            String::from_utf8_lossy(&output.stderr)
        ))
    }
}

fn cargo_mutants_list(root: &Path) -> Result<Value, String> {
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".to_owned());
    let stdout = run(&cargo, &["mutants", "--list", "--json"], root)?;
    serde_json::from_slice(&stdout)
        .map_err(|error| format!("could not parse cargo mutants --list: {error}"))
}

fn head_commit(root: &Path) -> Result<String, String> {
    let stdout = run("git", &["rev-parse", "--short", "HEAD"], root)?;
    Ok(String::from_utf8_lossy(&stdout).trim().to_owned())
}

fn moves_since_written(root: &Path, page: &Path) -> Result<Moves, String> {
    let page = page.display().to_string();
    let changed = run("git", &["status", "--porcelain", "--", &page], root)?;
    if !changed.is_empty() {
        return Ok(Moves::none());
    }
    let commit = run("git", &["log", "-1", "--format=%H", "--", &page], root)?;
    let commit = String::from_utf8_lossy(&commit).trim().to_owned();
    if commit.is_empty() {
        return Ok(Moves::none());
    }
    let diff = run(
        "git",
        &[
            "diff",
            "--no-color",
            "--no-ext-diff",
            "--src-prefix=a/",
            "--dst-prefix=b/",
            "--relative",
            "-U0",
            &commit,
        ],
        root,
    )?;
    Moves::of_diff(&String::from_utf8_lossy(&diff))
}

pub(crate) fn coverage(metadata: &Metadata, mutants_out: &Path) -> Result<(), String> {
    let all = outcomes(mutants_out)?;
    let commit = head_commit(metadata.workspace_root.as_std_path())?;
    for package in contexts(metadata) {
        let mutants: Vec<&Mutant> = all
            .iter()
            .filter(|mutant| mutant.package == package.name.as_str())
            .collect();
        write_coverage(metadata, package, &mutants, &commit)?;
    }
    Ok(())
}

pub(crate) fn update_coverage(
    metadata: &Metadata,
    mutants_out: &Path,
    list: Option<&Path>,
    diff: Option<&Path>,
) -> Result<(), String> {
    let root = metadata.workspace_root.as_std_path();
    let tested = if mutants_out.join("outcomes.json").exists() {
        outcomes(mutants_out)?
    } else {
        Vec::new()
    };
    let current = mutant_list(&match list {
        Some(path) => parse_json(path)?,
        None => cargo_mutants_list(root)?,
    });
    let unlisted: Vec<&str> = tested
        .iter()
        .filter(|mutant| current.iter().all(|listed| listed.name != mutant.name))
        .map(|mutant| mutant.name.as_str())
        .collect();
    if !unlisted.is_empty() {
        return Err(format!(
            "these tested mutants are not in the current mutant list; was the run made on other code?\n  {}",
            unlisted.join("\n  ")
        ));
    }
    let given_moves = diff.map(|path| Moves::of_diff(&read(path)?)).transpose()?;
    let mut pages = Vec::new();
    let mut stale = Vec::new();
    for package in contexts(metadata) {
        let path = crate_dir(package).join(COVERAGE_FILE);
        let page = read(&path)?;
        let last_full_run = last_full_run(&page).ok_or_else(|| {
            format!(
                "{} has no `{LAST_FULL_RUN}` line: write it from a full run first",
                path.display()
            )
        })?;
        let since_written;
        let moves = if let Some(moves) = &given_moves {
            moves
        } else {
            since_written = moves_since_written(root, &path)?;
            &since_written
        };
        let listed: Vec<(String, Status)> = listed_mutants(&page)
            .into_iter()
            .filter_map(|(name, status)| Some((moves.moved(&name)?, status)))
            .collect();
        let in_package = |mutant: &&Mutant| mutant.package == package.name.as_str();
        let tested: Vec<&Mutant> = tested.iter().filter(in_package).collect();
        let current: Vec<&Mutant> = current.iter().filter(in_package).collect();
        match updated(&current, &tested, &listed) {
            Ok(mutants) => pages.push((package, mutants, last_full_run)),
            Err(unmatched) => stale.push(format!(
                "{} no longer matches its source; rewrite it from a full run (`cargo xtask coverage mutants.out`). These listed mutants match no current mutant:\n  {}",
                path.display(),
                unmatched.join("\n  ")
            )),
        }
    }
    if !stale.is_empty() {
        return Err(stale.join("\n"));
    }
    for (package, mutants, last_full_run) in pages {
        let mutants: Vec<&Mutant> = mutants.iter().collect();
        write_coverage(metadata, package, &mutants, &last_full_run)?;
    }
    Ok(())
}

fn last_full_run(page: &str) -> Option<String> {
    page.lines()
        .find_map(|line| {
            line.strip_prefix(LAST_FULL_RUN)?
                .strip_prefix(": `")?
                .strip_suffix("`.")
        })
        .map(str::to_owned)
}

fn updated(
    current: &[&Mutant],
    tested: &[&Mutant],
    listed: &[(String, Status)],
) -> Result<Vec<Mutant>, Vec<String>> {
    let mut listed_by_name: BTreeMap<&str, Vec<Status>> = BTreeMap::new();
    for (name, status) in listed {
        listed_by_name.entry(name).or_default().push(*status);
    }
    let mutants = current
        .iter()
        .map(|mutant| {
            let tested = tested
                .iter()
                .find(|tested| tested.name == mutant.name)
                .map(|tested| tested.status);
            let listed = listed_by_name
                .get_mut(mutant.name.as_str())
                .and_then(Vec::pop);
            Mutant {
                package: mutant.package.clone(),
                file: mutant.file.clone(),
                function: mutant.function.clone(),
                name: mutant.name.clone(),
                status: tested.or(listed).unwrap_or(Status::Caught),
            }
        })
        .collect();
    let unmatched: Vec<String> = listed_by_name
        .into_iter()
        .flat_map(|(name, statuses)| statuses.into_iter().map(move |_| name.to_owned()))
        .collect();
    if unmatched.is_empty() {
        Ok(mutants)
    } else {
        Err(unmatched)
    }
}

fn write_coverage(
    metadata: &Metadata,
    package: &Package,
    mutants: &[&Mutant],
    last_full_run: &str,
) -> Result<(), String> {
    let root = metadata.workspace_root.as_std_path();
    let src = crate_dir(package).join("src");
    let src_prefix = src
        .strip_prefix(root)
        .map_or_else(|_| src.clone(), Path::to_path_buf);
    let mut rules: BTreeMap<(String, String), Tally> = BTreeMap::new();
    for mutant in mutants {
        let file = Path::new(&mutant.file)
            .strip_prefix(&src_prefix)
            .map_or_else(|_| mutant.file.clone(), |path| path.display().to_string());
        let tally = rules.entry((file, mutant.function.clone())).or_default();
        let name = mutant.name.clone();
        match mutant.status {
            Status::Caught => tally.caught += 1,
            Status::Survived => tally.survived.push(name),
            Status::TimedOut => tally.timed_out.push(name),
            Status::Unviable => tally.unviable.push(name),
        }
    }
    let ports = stubbed_ports(metadata, package)?;
    let page = render_coverage(
        package,
        &rules,
        &exclusions(package, STATISTICAL_ONLY),
        &exclusions(package, APPROXIMATION),
        &ports,
        last_full_run,
    );
    let path = crate_dir(package).join(COVERAGE_FILE);
    fs::write(&path, page)
        .map_err(|error| format!("could not write {}: {error}", path.display()))?;
    println!("wrote {}", path.display());
    Ok(())
}

fn rule_and_expression(name: &str) -> String {
    let mut parts = name.splitn(4, ':');
    match (parts.next(), parts.next(), parts.next(), parts.next()) {
        (Some(file), Some(line), Some(column), Some(description))
            if line.parse::<u32>().is_ok() && column.parse::<u32>().is_ok() =>
        {
            format!("{file}: {}", description.trim())
        }
        _ => name.to_owned(),
    }
}

fn listed_mutants(page: &str) -> Vec<(String, Status)> {
    let mut listed = Vec::new();
    let mut section = "";
    let mut list = "";
    for line in page.lines() {
        if let Some(heading) = line.strip_prefix("## ") {
            section = heading;
        } else if let Some(summary) = line
            .strip_prefix("<details><summary>")
            .and_then(|rest| rest.strip_suffix("</summary>"))
        {
            list = summary.split_once(' ').map_or(summary, |(_, kind)| kind);
        } else if let Some(name) = line
            .strip_prefix("- `")
            .and_then(|rest| rest.strip_suffix('`'))
        {
            let status = if section == UNVIABLE {
                Status::Unviable
            } else if section != NOT_REPLAYED {
                continue;
            } else if list == TIMED_OUT_LIST {
                Status::TimedOut
            } else {
                Status::Survived
            };
            listed.push((name.to_owned(), status));
        }
    }
    listed
}

fn listed_survivors(package: &Package) -> BTreeMap<String, usize> {
    let path = crate_dir(package).join(COVERAGE_FILE);
    let mut survivors = BTreeMap::new();
    let Ok(page) = fs::read_to_string(&path) else {
        return survivors;
    };
    for (name, status) in listed_mutants(&page) {
        if matches!(status, Status::Survived | Status::TimedOut) {
            *survivors.entry(rule_and_expression(&name)).or_default() += 1;
        }
    }
    survivors
}

pub(crate) fn new_survivors(metadata: &Metadata, mutants_out: &Path) -> Result<(), String> {
    let all = outcomes(mutants_out)?;
    let mut known = Vec::new();
    let mut new = Vec::new();
    for package in contexts(metadata) {
        let mut baseline = listed_survivors(package);
        for outcome in all.iter().filter(|outcome| {
            outcome.package == package.name.as_str()
                && matches!(outcome.status, Status::Survived | Status::TimedOut)
        }) {
            let remaining = baseline
                .get_mut(&rule_and_expression(&outcome.name))
                .filter(|count| **count > 0);
            if let Some(count) = remaining {
                *count -= 1;
                known.push(outcome.name.clone());
            } else {
                new.push(outcome.name.clone());
            }
        }
    }
    if !known.is_empty() {
        println!(
            "listed survivors (COVERAGE.md lists a survivor of the same rule and mutated expression; list them, don't block on them):\n  {}",
            known.join("\n  ")
        );
    }
    if new.is_empty() {
        println!("no new survivors");
        Ok(())
    } else {
        Err(format!(
            "new survivors (COVERAGE.md lists no survivor of the same rule and mutated expression):\n  {}",
            new.join("\n  ")
        ))
    }
}

struct Port {
    name: String,
    rules: Vec<String>,
    adapters: BTreeSet<String>,
}

fn stubbed_ports(metadata: &Metadata, context: &Package) -> Result<Vec<Port>, String> {
    let mut ports: Vec<Port> = port_traits(context)?
        .iter()
        .map(|port| Port {
            name: port.ident.to_string(),
            rules: port
                .items
                .iter()
                .filter_map(|member| match member {
                    syn::TraitItem::Fn(method) => Some(method.sig.ident.to_string()),
                    _ => None,
                })
                .collect(),
            adapters: BTreeSet::new(),
        })
        .collect();
    for package in members(metadata) {
        let serves_context = package
            .dependencies
            .iter()
            .any(|dependency| dependency.name == context.name.as_str());
        if !serves_context {
            continue;
        }
        let mut files = Vec::new();
        rust_files(&crate_dir(package).join("src"), &mut files);
        for file in files {
            for implemented in implemented_traits(&parse(&file)?) {
                for port in ports.iter_mut().filter(|port| port.name == implemented) {
                    port.adapters.insert(package.name.to_string());
                }
            }
        }
    }
    Ok(ports)
}

fn implemented_traits(file: &syn::File) -> Vec<String> {
    let mut found = Vec::new();
    let mut pending: Vec<&syn::Item> = file.items.iter().collect();
    while let Some(item) = pending.pop() {
        match item {
            syn::Item::Impl(block) => {
                if let Some((_, path, _)) = &block.trait_
                    && let Some(last) = path.segments.last()
                {
                    found.push(last.ident.to_string());
                }
            }
            syn::Item::Mod(module) => {
                if let Some((_, items)) = &module.content {
                    pending.extend(items);
                }
            }
            _ => {}
        }
    }
    found
}

fn code(text: &str) -> String {
    format!("`{text}`")
}

fn render_coverage(
    package: &Package,
    rules: &BTreeMap<(String, String), Tally>,
    statistical: &[Exclusion],
    approximations: &[Exclusion],
    ports: &[Port],
    last_full_run: &str,
) -> String {
    let sum = |field: fn(&Tally) -> usize| rules.values().map(field).sum::<usize>();
    let (caught, survived, timed_out, unviable) = (
        sum(|tally| tally.caught),
        sum(|tally| tally.survived.len()),
        sum(|tally| tally.timed_out.len()),
        sum(|tally| tally.unviable.len()),
    );
    let mut page = format!(
        "# `{}` coverage\n\n\
         Generated by `cargo xtask coverage` from a full `cargo mutants` run, and updated from each\n\
         ticket's in-diff run (`cargo xtask coverage --update`); do not edit.\n\
         The mutation gate (ADR 0004) changes constants and comparisons in this context and\n\
         requires some replay test to fail. A rule is **replayed** when every mutant made in it\n\
         failed a replay test, and **not replayed** when one survived or timed out.\n\
         **Statistical-only** rules and **Approximations** are excluded from the gate by the\n\
         lists in this crate's `Cargo.toml`. **Stubbed** rules belong to neighbours behind the context's Ports; the\n\
         crates named implement them.\n\n\
         Mutants: {}: {caught} caught, {survived} survived, {timed_out} timed out, {unviable} unviable.\n\
         {LAST_FULL_RUN}: `{last_full_run}`.\n",
        package.name,
        caught + survived + timed_out + unviable,
    );

    page.push_str("\n## Replayed\n\n| file | rule | caught |\n| --- | --- | --- |\n");
    for ((file, function), tally) in rules {
        if tally.survived.is_empty() && tally.timed_out.is_empty() && tally.caught > 0 {
            let _ = writeln!(
                page,
                "| {} | {} | {} |",
                code(file),
                code(function),
                tally.caught
            );
        }
    }

    let _ = write!(
        page,
        "\n## {NOT_REPLAYED}\n\n| file | rule | survived | timed out | caught |\n| --- | --- | --- | --- | --- |\n",
    );
    for ((file, function), tally) in rules {
        if !tally.survived.is_empty() || !tally.timed_out.is_empty() {
            let _ = writeln!(
                page,
                "| {} | {} | {} | {} | {} |",
                code(file),
                code(function),
                tally.survived.len(),
                tally.timed_out.len(),
                tally.caught
            );
        }
    }
    let names = |field: fn(&Tally) -> &Vec<String>| -> Vec<&String> {
        rules.values().flat_map(field).collect()
    };
    render_names(&mut page, SURVIVED_LIST, &names(|tally| &tally.survived));
    render_names(&mut page, TIMED_OUT_LIST, &names(|tally| &tally.timed_out));

    let _ = writeln!(page, "\n## {UNVIABLE}");
    let unviable = names(|tally| &tally.unviable);
    if unviable.is_empty() {
        page.push_str("\nNone.\n");
    }
    render_names(&mut page, UNVIABLE_LIST, &unviable);

    render_exclusions(&mut page, "Statistical-only", statistical);
    render_exclusions(&mut page, "Approximations", approximations);

    page.push_str("\n## Stubbed\n\n| Port | rules | implemented by |\n| --- | --- | --- |\n");
    for port in ports {
        let rules: Vec<String> = port.rules.iter().map(|rule| code(rule)).collect();
        let adapters: Vec<String> = port.adapters.iter().map(|adapter| code(adapter)).collect();
        let _ = writeln!(
            page,
            "| {} | {} | {} |",
            code(&port.name),
            rules.join(", "),
            if adapters.is_empty() {
                "nothing yet".to_owned()
            } else {
                adapters.join(", ")
            }
        );
    }
    page
}

fn source_position(name: &str) -> (&str, u32, u32, &str) {
    let mut parts = name.splitn(4, ':');
    let file = parts.next().unwrap_or_default();
    let mut number = || {
        parts
            .next()
            .and_then(|part| part.parse().ok())
            .unwrap_or_default()
    };
    let (line, column) = (number(), number());
    (file, line, column, name)
}

fn render_names(page: &mut String, kind: &str, names: &[&String]) {
    if names.is_empty() {
        return;
    }
    let mut names = names.to_vec();
    names.sort_by_key(|name| source_position(name));
    let _ = write!(
        page,
        "\n<details><summary>{} {kind}</summary>\n\n",
        names.len()
    );
    for name in names {
        let _ = writeln!(page, "- {}", code(name));
    }
    page.push_str("\n</details>\n");
}

fn render_exclusions(page: &mut String, heading: &str, entries: &[Exclusion]) {
    let _ = write!(page, "\n## {heading}\n\n");
    if entries.is_empty() {
        page.push_str("None.\n");
    }
    for entry in entries {
        let patterns: Vec<String> = entry
            .mutants
            .iter()
            .flatten()
            .map(|pattern| code(pattern))
            .collect();
        let _ = writeln!(
            page,
            "- **{}**: {} Excluded from the gate: {}",
            entry.rule,
            entry.reason,
            patterns.join(", ")
        );
    }
}
