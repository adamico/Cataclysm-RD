use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::fs;
use std::path::Path;

use cargo_metadata::{Metadata, Package};
use serde_json::Value;

use crate::ports::port_traits;
use crate::workspace::{crate_dir, layer_name, members, parse, read, rust_files};

const MUTANTS_CONFIG: &str = ".cargo/mutants.toml";
const COVERAGE_FILE: &str = "COVERAGE.md";
const CONTEXT_LAYER: &str = "context";
const OUTSIDE_ANY_FUNCTION: &str = "(outside any function)";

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

#[derive(Default)]
struct Tally {
    caught: usize,
    missed: usize,
    timeout: usize,
    unviable: usize,
    survivors: Vec<String>,
}

struct Outcome {
    package: String,
    file: String,
    function: String,
    name: String,
    summary: String,
}

fn outcomes(mutants_out: &Path) -> Result<Vec<Outcome>, String> {
    let path = mutants_out.join("outcomes.json");
    let json: Value = serde_json::from_str(&read(&path)?)
        .map_err(|error| format!("could not parse {}: {error}", path.display()))?;
    let text = |value: Option<&Value>| value.and_then(Value::as_str).unwrap_or_default().to_owned();
    Ok(json
        .get("outcomes")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|outcome| {
            let mutant = outcome.pointer("/scenario/Mutant")?;
            let function = text(mutant.pointer("/function/function_name"));
            Some(Outcome {
                package: text(mutant.get("package")),
                file: text(mutant.get("file")),
                function: if function.is_empty() {
                    OUTSIDE_ANY_FUNCTION.to_owned()
                } else {
                    function
                },
                name: text(mutant.get("name")),
                summary: text(outcome.get("summary")),
            })
        })
        .collect())
}

pub(crate) fn coverage(metadata: &Metadata, mutants_out: &Path) -> Result<(), String> {
    let all = outcomes(mutants_out)?;
    let root = metadata.workspace_root.as_std_path();
    for package in contexts(metadata) {
        let src = crate_dir(package).join("src");
        let src_prefix = src
            .strip_prefix(root)
            .map_or_else(|_| src.clone(), Path::to_path_buf);
        let mut rules: BTreeMap<(String, String), Tally> = BTreeMap::new();
        for outcome in all
            .iter()
            .filter(|outcome| outcome.package == package.name.as_str())
        {
            let file = Path::new(&outcome.file)
                .strip_prefix(&src_prefix)
                .map_or_else(|_| outcome.file.clone(), |path| path.display().to_string());
            let tally = rules.entry((file, outcome.function.clone())).or_default();
            match outcome.summary.as_str() {
                "CaughtMutant" => tally.caught += 1,
                "MissedMutant" => {
                    tally.missed += 1;
                    tally.survivors.push(outcome.name.clone());
                }
                "Timeout" => {
                    tally.timeout += 1;
                    tally.survivors.push(outcome.name.clone());
                }
                _ => tally.unviable += 1,
            }
        }
        let ports = stubbed_ports(metadata, package)?;
        let page = render_coverage(
            package,
            &rules,
            &exclusions(package, STATISTICAL_ONLY),
            &exclusions(package, APPROXIMATION),
            &ports,
        );
        let path = crate_dir(package).join(COVERAGE_FILE);
        fs::write(&path, page)
            .map_err(|error| format!("could not write {}: {error}", path.display()))?;
        println!("wrote {}", path.display());
    }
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

fn last_full_run_survivors(package: &Package) -> BTreeMap<String, usize> {
    let path = crate_dir(package).join(COVERAGE_FILE);
    let mut survivors = BTreeMap::new();
    let Ok(page) = fs::read_to_string(&path) else {
        return survivors;
    };
    let not_replayed = page
        .split("\n## ")
        .find(|section| section.starts_with("Not replayed"))
        .unwrap_or_default();
    for line in not_replayed.lines() {
        if let Some(name) = line
            .strip_prefix("- `")
            .and_then(|rest| rest.strip_suffix('`'))
        {
            *survivors.entry(rule_and_expression(name)).or_default() += 1;
        }
    }
    survivors
}

pub(crate) fn new_survivors(metadata: &Metadata, mutants_out: &Path) -> Result<(), String> {
    let all = outcomes(mutants_out)?;
    let mut known = Vec::new();
    let mut new = Vec::new();
    for package in contexts(metadata) {
        let mut baseline = last_full_run_survivors(package);
        for outcome in all.iter().filter(|outcome| {
            outcome.package == package.name.as_str()
                && matches!(outcome.summary.as_str(), "MissedMutant" | "Timeout")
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
            "known gaps (the last full run had these survivors too; list them, don't block on them):\n  {}",
            known.join("\n  ")
        );
    }
    if new.is_empty() {
        println!("no new survivors");
        Ok(())
    } else {
        Err(format!(
            "new survivors (no survivor of the same rule and mutated expression in the last full run's COVERAGE.md):\n  {}",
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
) -> String {
    let sum = |field: fn(&Tally) -> usize| rules.values().map(field).sum::<usize>();
    let (caught, missed, timeout, unviable) = (
        sum(|tally| tally.caught),
        sum(|tally| tally.missed),
        sum(|tally| tally.timeout),
        sum(|tally| tally.unviable),
    );
    let mut page = format!(
        "# `{}` coverage\n\n\
         Generated by `cargo xtask coverage` from a full `cargo mutants` run; do not edit.\n\
         The mutation gate (ADR 0004) changes constants and comparisons in this context and\n\
         requires some replay test to fail. A rule is **replayed** when every mutant made in it\n\
         failed a replay test, and **not replayed** when one survived or timed out.\n\
         **Statistical-only** rules and **Approximations** are excluded from the gate by the\n\
         lists in this crate's `Cargo.toml`. **Stubbed** rules belong to neighbours behind the context's Ports; the\n\
         crates named implement them.\n\n\
         Mutants: {} tested: {caught} caught, {missed} survived, {timeout} timed out, {unviable} unviable.\n",
        package.name,
        caught + missed + timeout + unviable,
    );

    page.push_str("\n## Replayed\n\n| file | rule | caught |\n| --- | --- | --- |\n");
    for ((file, function), tally) in rules {
        if tally.survivors.is_empty() && tally.caught > 0 {
            let _ = writeln!(
                page,
                "| {} | {} | {} |",
                code(file),
                code(function),
                tally.caught
            );
        }
    }

    page.push_str(
        "\n## Not replayed\n\n| file | rule | survived | timed out | caught |\n| --- | --- | --- | --- | --- |\n",
    );
    let mut survivors = Vec::new();
    for ((file, function), tally) in rules {
        if !tally.survivors.is_empty() {
            let _ = writeln!(
                page,
                "| {} | {} | {} | {} | {} |",
                code(file),
                code(function),
                tally.missed,
                tally.timeout,
                tally.caught
            );
            survivors.extend(tally.survivors.iter());
        }
    }
    if !survivors.is_empty() {
        let _ = write!(
            page,
            "\n<details><summary>{} surviving or timed-out mutants</summary>\n\n",
            survivors.len()
        );
        for survivor in survivors {
            let _ = writeln!(page, "- {}", code(survivor));
        }
        page.push_str("\n</details>\n");
    }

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
