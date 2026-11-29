use std::path::PathBuf;

use monsters::{LoadError, MonsterTypes};

/// The Content files that define the monster types of the recorded cases:
/// the species, the special attacks, the monster factions, the effects
/// (which of them show), and the files of the types.
pub const RECORDED_MONSTER_CONTENT: [&str; 11] = [
    "json/species.json",
    "json/monster_attacks.json",
    "json/monster_factions.json",
    "json/effects.json",
    "json/monsters/zed-classic.json",
    "json/monsters/zed_children.json",
    "json/monsters/zed-animal.json",
    "json/monsters/zed_misc.json",
    "json/monsters/mammal.json",
    "json/monsters/zed_soldiers.json",
    "json/monsters/insect_spider.json",
];

/// BN's Content directory (`data/` of the Baseline): `$RD_CONTENT_DIR`,
/// else `~/.cache/cataclysm-rd/bn/data`. `None` when it holds no species.
pub fn content_dir() -> Option<PathBuf> {
    let dir = match std::env::var_os("RD_CONTENT_DIR") {
        Some(dir) => PathBuf::from(dir),
        None => PathBuf::from(std::env::var_os("HOME")?).join(".cache/cataclysm-rd/bn/data"),
    };
    dir.join("json/species.json").exists().then_some(dir)
}

/// The monster types the Content `files` (paths under [`content_dir`])
/// define, loaded together.
///
/// # Errors
///
/// When there is no Content, a file can't be read, or the types don't load.
pub fn monster_types(files: &[&str]) -> Result<MonsterTypes, LoadError> {
    let dir = content_dir().ok_or_else(|| {
        LoadError("no BN Content: set RD_CONTENT_DIR to the Baseline's data/ directory".to_owned())
    })?;
    let documents = files
        .iter()
        .map(|file| {
            std::fs::read_to_string(dir.join(file))
                .map_err(|error| LoadError(format!("{}: {error}", dir.join(file).display())))
        })
        .collect::<Result<Vec<String>, LoadError>>()?;
    let documents: Vec<&str> = documents.iter().map(String::as_str).collect();
    MonsterTypes::load_json(&documents)
}

/// This crate's directory, which holds `cases/`.
pub fn harness_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}
