//! The Monsters recorder's cases (`bn-monsters/1`, issue #36): every draw is
//! filed under ADR 0007's key, Hordes under the Horde key, and every call
//! out of Monsters is a foreign call on one of its Ports. Read as JSON lines
//! from `cases/recorded`, as the recorder wrote them from the Reference
//! build.

#[cfg(test)]
mod recorded_cases {
    use std::path::{Path, PathBuf};

    use serde_json::Value;

    const PORTS: [&str; 12] = [
        "RealityBubble",
        "Characters",
        "Items",
        "Perception",
        "Light",
        "Combat",
        "NpcSociety",
        "Fields",
        "WorldGeneration",
        "Scripting",
        "HandWrittenSpecials",
        "Pathfinding",
    ];

    fn recorded_dir() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("cases/recorded")
    }

    fn lines(path: &Path) -> Vec<Value> {
        std::fs::read_to_string(path)
            .unwrap()
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect()
    }

    fn case(layout: &str) -> Vec<Value> {
        lines(&recorded_dir().join(layout).join("seed-1.case.jsonl"))
    }

    fn every_case() -> Vec<(PathBuf, Vec<Value>)> {
        let mut cases = Vec::new();
        for layout in std::fs::read_dir(recorded_dir()).unwrap() {
            for file in std::fs::read_dir(layout.unwrap().path()).unwrap() {
                let path = file.unwrap().path();
                if path.to_string_lossy().ends_with(".case.jsonl") {
                    let read = lines(&path);
                    cases.push((path, read));
                }
            }
        }
        assert!(cases.len() >= 8, "a first set of cases is recorded");
        cases
    }

    fn kind(line: &Value) -> &str {
        line["k"].as_str().unwrap()
    }

    fn label(line: &Value) -> &str {
        line["label"].as_str().unwrap_or("")
    }

    fn units(lines: &[Value]) -> Vec<&Value> {
        lines.iter().filter(|line| kind(line) == "unit").collect()
    }

    #[test]
    fn every_case_has_the_monsters_format_version() {
        for (path, lines) in every_case() {
            assert_eq!(kind(&lines[0]), "header", "{}", path.display());
            assert_eq!(lines[0]["format"], "bn-monsters/1", "{}", path.display());
            assert_eq!(lines[0]["baseline"], "e7b4976", "{}", path.display());
        }
    }

    #[test]
    fn every_draw_is_filed_under_a_replay_unit() {
        for (path, lines) in every_case() {
            for line in &lines {
                if kind(line) == "draw" {
                    assert!(line.get("u").is_some(), "{}: {line}", path.display());
                }
                assert_ne!(kind(line), "bypass", "{}: {line}", path.display());
            }
            let footer = lines.last().unwrap();
            assert_eq!(kind(footer), "footer", "{}", path.display());
            assert_eq!(footer["unrecorded"], 0, "{}", path.display());
        }
    }

    #[test]
    fn a_monsters_turn_is_keyed_by_turn_identity_phase_and_iteration() {
        let lines = case("idle_zombie");
        let first_turn: Vec<String> = units(&lines)
            .iter()
            .filter(|unit| unit["turn"] == 3600 && unit.get("monster").is_some())
            .map(|unit| {
                format!(
                    "{} {} {} {}",
                    unit["monster"], unit["phase"], unit["iteration"], unit["visit"]
                )
            })
            .collect();
        assert_eq!(
            first_turn,
            vec![
                "[2216,2166,0] \"lifecycle\" null 0",
                "[2216,2166,0] \"plan\" null 0",
                "[2216,2166,0] \"act\" 0 0",
                "[2216,2166,0] \"act\" 1 0",
            ]
        );
    }

    #[test]
    fn horde_moves_are_keyed_by_overmap_submap_and_index_at_the_submap() {
        let lines = case("horde_moves");
        let first_move: Vec<String> = units(&lines)
            .iter()
            .filter(|unit| unit["turn"] == 3600 && unit["horde"] == "move")
            .map(|unit| format!("{} {} {}", unit["overmap"], unit["submap"], unit["index"]))
            .collect();
        // The layout's Hordes from the player's submap (180,180): in BN's
        // order by position, x then y, and the two at (200,180) by index.
        assert_eq!(
            first_move,
            vec![
                "[0,0] [155,190,0] 0",
                "[0,0] [200,180,0] 0",
                "[0,0] [200,180,0] 1",
                "[0,0] [210,160,0] 0",
            ]
        );
        let moves = units(&lines)
            .iter()
            .filter(|unit| unit["horde"] == "move")
            .count();
        assert!(moves > first_move.len(), "Hordes move more than once");
    }

    #[test]
    fn a_loud_sound_signals_hordes_under_the_sounds_index() {
        let lines = case("horde_signal");
        let signalled: Vec<&Value> = units(&lines)
            .into_iter()
            .filter(|unit| unit["horde"] == "signal")
            .collect();
        assert_ne!(signalled.len(), 0, "the Hordes in range answer");
        assert!(signalled.iter().all(|unit| unit["sound"].is_u64()));
        let heard = units(&lines)
            .iter()
            .filter(|unit| unit["phase"] == "hear")
            .count();
        assert!(heard > 0, "the zombie nearby hears the sound");
    }

    #[test]
    fn a_death_outside_an_attack_is_keyed_by_cleanup_tile_and_index() {
        let lines = case("dying_zombie");
        let deaths: Vec<String> = units(&lines)
            .iter()
            .filter(|unit| unit.get("death").is_some())
            .map(|unit| format!("{} {} {}", unit["death"], unit["at"], unit["index"]))
            .collect();
        assert_eq!(
            deaths,
            vec!["\"before\" [2168,2166,0] 0", "\"after\" [2207,2167,0] 0"]
        );
        let corpses = lines
            .iter()
            .filter(|line| label(line) == "call" && line["fn"] == "item::make_corpse")
            .count();
        assert_eq!(corpses, 2, "each death leaves its corpse through Items");
    }

    #[test]
    fn every_call_out_of_monsters_is_on_one_of_its_ports() {
        let mut seen = std::collections::BTreeSet::new();
        for (path, lines) in every_case() {
            for line in &lines {
                if label(line) == "call" {
                    let port = line["port"].as_str().unwrap();
                    assert!(PORTS.contains(&port), "{}: {line}", path.display());
                    seen.insert(port.to_owned());
                }
            }
        }
        for port in [
            "Items",
            "Perception",
            "Light",
            "Combat",
            "NpcSociety",
            "Fields",
            "Scripting",
            "HandWrittenSpecials",
            "RealityBubble",
        ] {
            assert!(seen.contains(port), "no case calls {port}: {seen:?}");
        }
    }

    #[test]
    fn the_player_and_the_cities_are_recorded_for_their_ports() {
        let lines = case("horde_moves");
        assert!(lines.iter().any(|line| label(line) == "city"));
        assert!(lines.iter().any(|line| label(line) == "character"));
    }
}
