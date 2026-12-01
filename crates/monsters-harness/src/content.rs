use std::path::PathBuf;

use monsters::{LoadError, MonsterGroups, MonsterTypes};

/// The Content files that define the monster types of the recorded cases:
/// the species, the special attacks, the monster factions, the effects
/// (which of them show), and the files of the types.
pub const RECORDED_MONSTER_CONTENT: [&str; 26] = [
    "json/species.json",
    "json/monster_attacks.json",
    "json/monster_factions.json",
    "json/effects.json",
    "json/monsters/slugs.json",
    "json/monsters/zed-classic.json",
    "json/monsters/zed_children.json",
    "json/monsters/zed-animal.json",
    "json/monsters/zed_misc.json",
    "json/monsters/mammal.json",
    "json/monsters/zed_soldiers.json",
    "json/monsters/insect_spider.json",
    "json/monsters/feral_humans.json",
    "json/monsters/nether.json",
    "json/monsters/zed_burned.json",
    "json/monsters/zed_explosive.json",
    "json/monsters/zed_command.json",
    "json/monsters/zed_medical.json",
    "json/monsters/turrets.json",
    "json/monsters/zed_acid.json",
    "json/monsters/zed-winged.json",
    "json/monsters/zed_electric.json",
    "json/monsters/bird.json",
    "json/monsters/fish.json",
    "json/monsters/reptile_amphibian.json",
    "json/monsters/slimes.json",
];

/// The Content files that define the recorded cases' Horde groups and every
/// monster type in them, whose speeds make a group's average speed.
pub const RECORDED_HORDE_CONTENT: [&str; 15] = [
    "json/species.json",
    "json/monstergroups/zombies.json",
    "json/monsters/feral_humans.json",
    "json/monsters/zed-animal.json",
    "json/monsters/zed-classic.json",
    "json/monsters/zed-winged.json",
    "json/monsters/zed_acid.json",
    "json/monsters/zed_children.json",
    "json/monsters/zed_command.json",
    "json/monsters/zed_electric.json",
    "json/monsters/zed_medical.json",
    "json/monsters/zed_misc.json",
    "json/monsters/zed_skeletal.json",
    "json/monsters/zed_soldiers.json",
    "json/monsters/zed_survivor.json",
];

/// The Content files of the cases where monsters spawn into the Reality
/// bubble: the Horde groups and their types, as [`RECORDED_HORDE_CONTENT`],
/// with the monster factions that say who a monster may fight and how it
/// sees the player, the special attacks whose starting cooldowns each new
/// monster draws,
/// the effects a layout gives its monsters, the cows' group, the hens that
/// lay eggs, and the types the layouts take back (a feral human, an
/// immobile and a stationary zombie, a vortex).
pub const RECORDED_SPAWN_CONTENT: [&str; 23] = [
    "json/monster_factions.json",
    "json/species.json",
    "json/monster_attacks.json",
    "json/effects.json",
    "json/monstergroups/mammal.json",
    "json/monstergroups/zombies.json",
    "json/monsters/bird.json",
    "json/monsters/feral_humans.json",
    "json/monsters/mammal.json",
    "json/monsters/zed-animal.json",
    "json/monsters/zed-classic.json",
    "json/monsters/zed-winged.json",
    "json/monsters/zed_acid.json",
    "json/monsters/zed_children.json",
    "json/monsters/zed_command.json",
    "json/monsters/zed_electric.json",
    "json/monsters/zed_medical.json",
    "json/monsters/zed_misc.json",
    "json/monsters/zed_skeletal.json",
    "json/monsters/zed_soldiers.json",
    "json/monsters/zed_survivor.json",
    "json/monsters/zed_fusion.json",
    "json/monsters/nether.json",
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
    let documents = read_content(files)?;
    let documents: Vec<&str> = documents.iter().map(String::as_str).collect();
    MonsterTypes::load_json(&documents)
}

/// The monster groups the Content `files` define, with the monster types
/// the same files define for their average speeds.
///
/// # Errors
///
/// As [`monster_types`], and when the groups don't load.
pub fn monster_groups(files: &[&str]) -> Result<MonsterGroups, LoadError> {
    let documents = read_content(files)?;
    let documents: Vec<&str> = documents.iter().map(String::as_str).collect();
    let types = MonsterTypes::load_json(&documents)?;
    MonsterGroups::load_json(&documents, &types)
}

fn read_content(files: &[&str]) -> Result<Vec<String>, LoadError> {
    let dir = content_dir().ok_or_else(|| {
        LoadError("no BN Content: set RD_CONTENT_DIR to the Baseline's data/ directory".to_owned())
    })?;
    files
        .iter()
        .map(|file| {
            std::fs::read_to_string(dir.join(file))
                .map_err(|error| LoadError(format!("{}: {error}", dir.join(file).display())))
        })
        .collect::<Result<Vec<String>, LoadError>>()
}

/// This crate's directory, which holds `cases/`.
pub fn harness_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}
