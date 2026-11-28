use std::fs;
use std::path::{Path, PathBuf};

use cargo_metadata::{Metadata, Package};
use serde_json::Value;

pub(crate) fn members(metadata: &Metadata) -> Vec<&Package> {
    let mut packages = metadata.workspace_packages();
    packages.sort_by(|left, right| left.name.cmp(&right.name));
    packages
}

pub(crate) fn crate_dir(package: &Package) -> PathBuf {
    package
        .manifest_path
        .parent()
        .map_or_else(PathBuf::new, |dir| dir.as_std_path().to_path_buf())
}

pub(crate) fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let mut paths: Vec<PathBuf> = entries
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .collect();
    paths.sort();
    for path in paths {
        if path.is_dir() {
            rust_files(&path, out);
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            out.push(path);
        }
    }
}

pub(crate) fn read(path: &Path) -> Result<String, String> {
    fs::read_to_string(path).map_err(|error| format!("could not read {}: {error}", path.display()))
}

pub(crate) fn parse(path: &Path) -> Result<syn::File, String> {
    syn::parse_file(&read(path)?)
        .map_err(|error| format!("could not parse {}: {error}", path.display()))
}

pub(crate) fn layer_name(package: &Package) -> Option<&str> {
    package
        .metadata
        .pointer("/layer/name")
        .and_then(Value::as_str)
}
