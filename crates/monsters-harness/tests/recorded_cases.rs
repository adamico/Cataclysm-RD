//! The Monsters recorder's cases (`bn-monsters/10`, issues #36, #38, #39,
//! #41, #43, #44, #45 and #56): every draw is filed under ADR 0007's key (a
//! layout's placing under `placed`, with the layout's own settings), Hordes
//! under the Horde key, each monster type's species order is recorded, so
//! are the orders a lifecycle walks over a monster's effects and its type's
//! regeneration modifiers, the sounds each `hear` unit names are recorded,
//! and every call out of Monsters is a foreign call on one of its Ports, a
//! monster's reaction to a hit being the one call back into Monsters. Read
//! as JSON lines from `cases/recorded`, as the recorder wrote them from the
//! Reference build.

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
            assert_eq!(lines[0]["format"], "bn-monsters/10", "{}", path.display());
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

    fn first_turn(lines: &[Value]) -> usize {
        lines.iter().position(|line| label(line) == "turn").unwrap()
    }

    fn draws_in<'a>(lines: &'a [Value], unit: &Value) -> Vec<&'a Value> {
        lines
            .iter()
            .filter(|line| kind(line) == "draw" && line["d"] == 0 && line["u"] == unit["u"])
            .collect()
    }

    #[test]
    fn a_layouts_monster_is_placed_before_the_first_turn_drawing_its_cooldowns() {
        let lines = case("idle_zombie");
        let before_play = &lines[..first_turn(&lines)];
        let placed = units(before_play);
        assert_eq!(placed.len(), 1, "one unit, the zombie's placing");
        assert_eq!(placed[0]["placed"], serde_json::json!([2216, 2166, 0]));
        assert!(
            placed[0].get("turn").is_none(),
            "placing is before any turn"
        );
        // One starting cooldown per special attack, in BN's map order of
        // the attacks' names: GRAB (7), bite (5), scratch (20).
        let cooldowns: Vec<String> = draws_in(&lines, placed[0])
            .iter()
            .map(|draw| format!("{} {} {}", draw["fn"], draw["args"], draw["src"]))
            .collect();
        assert_eq!(
            cooldowns,
            vec![
                "\"rng\" [0,7] \"src/monster.cpp:387 (monster::monster)\"",
                "\"rng\" [0,5] \"src/monster.cpp:387 (monster::monster)\"",
                "\"rng\" [0,20] \"src/monster.cpp:387 (monster::monster)\"",
            ]
        );
    }

    #[test]
    fn every_layout_monster_has_a_placed_unit_and_only_placing_draws_there() {
        for (path, lines) in every_case() {
            let before_play = &lines[..first_turn(&lines)];
            let placed: Vec<&Value> = units(before_play)
                .into_iter()
                .filter(|unit| unit.get("placed_npc").is_none())
                .collect();
            for unit in &placed {
                assert!(unit.get("placed").is_some(), "{}: {unit}", path.display());
            }
            let spawned = before_play
                .iter()
                .filter(|line| label(line) == "spawned")
                .count();
            assert_eq!(placed.len(), spawned, "{}", path.display());
            for unit in placed {
                assert!(unit["placed"].is_array(), "{}: {unit}", path.display());
                for draw in draws_in(&lines, unit) {
                    let src = draw["src"].as_str().unwrap();
                    assert!(
                        src.starts_with("src/monster.cpp:"),
                        "{}: {draw}",
                        path.display()
                    );
                }
            }
            for unit in units(&lines[first_turn(&lines)..]) {
                assert!(unit.get("placed").is_none(), "{}: {unit}", path.display());
            }
        }
    }

    /// #56: a layout's NPC is placed bare, before the monsters, in its own
    /// `placed_npc` unit holding its `npc` mark and no draw.
    #[test]
    fn a_layouts_npc_is_placed_before_its_monsters_drawing_nothing() {
        let mut seen = 0;
        for (path, lines) in every_case() {
            let before_play = &lines[..first_turn(&lines)];
            let npc_units: Vec<&Value> = units(before_play)
                .into_iter()
                .filter(|unit| unit.get("placed_npc").is_some())
                .collect();
            let first_monster = before_play
                .iter()
                .position(|line| kind(line) == "unit" && line.get("placed").is_some());
            for (number, unit) in npc_units.iter().enumerate() {
                seen += 1;
                assert!(
                    draws_in(&lines, unit).is_empty(),
                    "{}: {unit}",
                    path.display()
                );
                let mark = before_play
                    .iter()
                    .find(|line| line["u"] == unit["u"] && label(line) == "npc")
                    .unwrap_or_else(|| panic!("{}: no npc mark in {unit}", path.display()));
                assert_eq!(mark["id"], number + 1, "{}: {mark}", path.display());
                assert_eq!(mark["at"], unit["placed_npc"], "{}: {mark}", path.display());
                let at = before_play.iter().position(|line| line == *unit).unwrap();
                assert!(
                    first_monster.is_none_or(|monster| at < monster),
                    "{}: an NPC placed after a monster",
                    path.display()
                );
            }
            for unit in units(&lines[first_turn(&lines)..]) {
                assert!(
                    unit.get("placed_npc").is_none(),
                    "{}: {unit}",
                    path.display()
                );
            }
        }
        assert!(seen > 0, "some layout places an NPC");
    }

    /// #56: what a monster asks of a placed NPC is recorded as BN set it:
    /// a surely hostile NPC (attitude kill) and a hallucination.
    #[test]
    fn a_placed_npcs_hostility_and_hallucination_are_recorded() {
        let mark = |layout: &str| {
            case(layout)
                .into_iter()
                .find(|line| label(line) == "npc")
                .unwrap()
        };
        let peaceful = mark("tamed_dog_and_peaceful_npc");
        assert_eq!(peaceful["guaranteed_hostile"], false);
        assert_eq!(peaceful["hallucination"], false);
        assert_eq!(peaceful["faction"], "human");
        assert_eq!(peaceful["power"], 2);
        let hostile = mark("tamed_dog_and_hostile_npc");
        assert_eq!(hostile["guaranteed_hostile"], true);
        assert_eq!(hostile["hallucination"], false);
        let hallucinated = mark("tamed_dog_and_hallucinated_npc");
        assert_eq!(hallucinated["guaranteed_hostile"], true);
        assert_eq!(hallucinated["hallucination"], true);
    }

    #[test]
    fn a_layouts_settings_are_set_in_the_monsters_placed_unit_after_placing() {
        let lines = case("dying_zombie");
        let before_play = &lines[..first_turn(&lines)];
        let placed = units(before_play);
        assert_eq!(placed.len(), 2, "two zombies, each placed in one unit");
        let in_unit = |unit: &Value, wanted: &str| {
            before_play
                .iter()
                .position(|line| line["u"] == unit["u"] && label(line) == wanted)
        };
        for (unit, settings) in placed.iter().zip([
            serde_json::json!({"hp": 1, "effects": [["bleed", 200, 3]]}),
            serde_json::json!({"hp": 3, "effects": [["onfire", 20, 3]]}),
        ]) {
            let layout = in_unit(unit, "layout").expect("the layout's settings are in the unit");
            assert!(
                in_unit(unit, "spawned").unwrap() < layout,
                "after the placing"
            );
            assert_eq!(before_play[layout]["hp"], settings["hp"]);
            assert_eq!(before_play[layout]["effects"], settings["effects"]);
        }
        // Adding the bleed processes it at once: BN's one_in(9 / 3).
        let bleeding: Vec<String> = draws_in(&lines, placed[0])
            .iter()
            .skip(3)
            .map(|draw| format!("{} {} {}", draw["fn"], draw["args"], draw["src"]))
            .collect();
        assert_eq!(
            bleeding,
            vec!["\"one_in\" [3] \"src/monster.cpp:3868 (monster::process_one_effect)\""]
        );
    }

    #[test]
    fn a_lifecycle_records_the_orders_of_a_monsters_effects_and_its_regeneration_modifiers() {
        for layout in ["burning_bleeding_zombies", "regenerating_crawlers"] {
            let lines = case(layout);
            let lifecycles: std::collections::BTreeSet<String> = units(&lines)
                .iter()
                .filter(|unit| unit["phase"] == "lifecycle")
                .map(|unit| unit["u"].to_string())
                .collect();
            let orders: Vec<&Value> = lines
                .iter()
                .filter(|line| {
                    label(line) == "order"
                        && (line["what"] == "effects" || line["what"] == "regeneration_modifiers")
                })
                .collect();
            assert_ne!(orders.len(), 0, "{layout}");
            for order in orders {
                assert!(
                    lifecycles.contains(&order["u"].to_string()),
                    "{layout}: in a lifecycle unit: {order}"
                );
                assert!(
                    order["effects"].as_array().unwrap().len() >= 2,
                    "{layout}: an order of two or more: {order}"
                );
            }
        }
        let regenerating = case("regenerating_crawlers");
        assert!(regenerating.iter().any(|line| {
            line["what"] == "regeneration_modifiers"
                && line["type"] == "mon_sludge_crawler"
                && line["effects"] == serde_json::json!(["onfire", "corroding"])
        }));
    }

    #[test]
    fn a_monster_types_species_are_recorded_in_bns_set_order() {
        let lines = case("idle_zombie");
        let orders: Vec<&Value> = lines
            .iter()
            .filter(|line| label(line) == "order" && line["what"] == "species")
            .collect();
        assert_eq!(orders.len(), 1, "one type in the case, recorded once");
        assert_eq!(orders[0]["type"], "mon_zombie");
        assert_eq!(orders[0]["species"], serde_json::json!(["HUMAN", "ZOMBIE"]));
        assert!(
            orders[0].get("u").is_none(),
            "a fact of the case, in no unit"
        );
        let first_unit = lines.iter().position(|line| kind(line) == "unit").unwrap();
        let order = lines.iter().position(|line| *line == *orders[0]).unwrap();
        assert!(order < first_unit, "before the zombie is placed");
    }

    #[test]
    fn every_type_in_a_case_has_its_species_order_before_its_monsters_move() {
        for (path, lines) in every_case() {
            let mut recorded = std::collections::BTreeSet::new();
            let mut waiting = std::collections::BTreeSet::new();
            for line in &lines {
                if label(line) == "order" && line["what"] == "species" {
                    let fresh = recorded.insert(line["type"].as_str().unwrap().to_owned());
                    assert!(fresh, "{}: recorded twice: {line}", path.display());
                    assert!(line["species"].is_array(), "{}: {line}", path.display());
                    waiting.remove(line["type"].as_str().unwrap());
                }
                if label(line) == "spawned" {
                    let monster_type = line["type"].as_str().unwrap();
                    if !recorded.contains(monster_type) {
                        waiting.insert(monster_type.to_owned());
                    }
                }
                if label(line) == "monmove" {
                    assert!(waiting.is_empty(), "{}: {waiting:?}", path.display());
                }
            }
        }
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

    /// The calls back into Monsters: a monster hit reacting, an effect a
    /// sprung trap's own code puts on a monster, and, inside a round of a
    /// monster's gun, the monster it hit processing an effect the round put
    /// on it and dying of the round.
    const MONSTERS_CALLS_BACK: [&str; 4] = [
        ON_HIT,
        TRAP_ADDS_EFFECT,
        "monster::add_effect",
        "monster::die",
    ];
    /// A monster hit reacting.
    const ON_HIT: &str = "monster::on_hit";
    /// An effect a sprung trap's own code puts on a monster.
    const TRAP_ADDS_EFFECT: &str = "Creature::add_effect";
    /// The call a gun's round's calls back into Monsters are lifted after.
    const LIFTED_AFTER: &str = "ranged::fire_gun";

    #[test]
    fn every_call_out_of_monsters_is_on_one_of_its_ports() {
        let mut seen = std::collections::BTreeSet::new();
        for (path, lines) in every_case() {
            for line in &lines {
                if label(line) == "call" {
                    let port = line["port"].as_str().unwrap();
                    if port == "Monsters" {
                        let function = line["fn"].as_str().unwrap();
                        assert!(
                            MONSTERS_CALLS_BACK.contains(&function),
                            "{}: {line}",
                            path.display()
                        );
                        if function != ON_HIT && function != TRAP_ADDS_EFFECT {
                            assert_eq!(line["after"], LIFTED_AFTER, "{}: {line}", path.display());
                        }
                        continue;
                    }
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

    /// A zombie's hit on a dog (`zombies_and_dogs` seed 1): Combat's
    /// `deal_melee_hit` holds the dog's own reaction, `monster::on_hit`,
    /// recorded as a call back into Monsters with its draws inside, after
    /// Combat's body part and damage draws.
    #[test]
    fn a_monster_hit_in_melee_reacts_inside_combats_hit_as_a_call_back() {
        let lines = case("zombies_and_dogs");
        let hit = lines
            .iter()
            .position(|line| label(line) == "call" && line["fn"] == "Creature::deal_melee_hit")
            .expect("a melee hit");
        let unit = &lines[hit]["u"];
        let ret = hit
            + lines[hit..]
                .iter()
                .position(|line| label(line) == "ret" && line["fn"] == "Creature::deal_melee_hit")
                .unwrap();
        let inside = &lines[hit..ret];
        let reaction = inside
            .iter()
            .position(|line| label(line) == "call" && line["fn"] == ON_HIT)
            .expect("the dog's reaction inside the hit");
        assert_eq!(inside[reaction]["port"], "Monsters");
        assert!(
            inside[..reaction]
                .iter()
                .any(|line| kind(line) == "draw" && line["fn"] == "rng_bits"),
            "Combat picks the body part before the reaction"
        );
        assert!(
            inside[reaction..].iter().any(|line| kind(line) == "draw"
                && line["d"] == 0
                && line["src"].as_str().unwrap().contains("monster::on_hit")),
            "the reaction draws inside its call back"
        );
        assert!(inside.iter().all(|line| line["u"] == *unit));
    }

    /// Every `hear` unit names one of its turn's sounds, recorded before the
    /// monsters hear them (`turn_sound` marks).
    #[test]
    fn every_heard_sound_is_one_of_the_turns_recorded_sounds() {
        let mut heard = 0;
        for (path, lines) in every_case() {
            let sounds: std::collections::BTreeSet<(i64, i64)> = lines
                .iter()
                .filter(|line| label(line) == "turn_sound")
                .map(|line| {
                    (
                        line["turn"].as_i64().unwrap(),
                        line["index"].as_i64().unwrap(),
                    )
                })
                .collect();
            for unit in units(&lines) {
                if unit["phase"] == "hear" {
                    heard += 1;
                    let sound = (
                        unit["turn"].as_i64().unwrap(),
                        unit["sound"].as_i64().unwrap(),
                    );
                    assert!(sounds.contains(&sound), "{}: {unit}", path.display());
                }
            }
        }
        assert!(heard > 0, "no case has a monster hear a sound");
    }

    /// A `hear` unit's `hears` mark says where the monster stood when it
    /// heard the sound (`at`), so the Reality bubble can answer how loud the
    /// sound was there.
    #[test]
    fn every_hearing_names_the_listeners_tile() {
        let mut heard = 0;
        for (path, lines) in every_case() {
            for line in lines.iter().filter(|line| label(line) == "hears") {
                heard += 1;
                let at = line["at"].as_array();
                assert!(
                    at.is_some_and(|at| at.len() == 3),
                    "{}: {line}",
                    path.display()
                );
            }
        }
        assert!(heard > 0, "no case has a monster hear a sound");
    }

    /// A melee hit's `ret` says what it dealt of each damage type
    /// (`dealt`), adding up to its `total`.
    #[test]
    fn a_melee_hit_records_what_it_dealt_of_each_damage_type() {
        let mut hits = 0;
        for (path, lines) in every_case() {
            for line in lines
                .iter()
                .filter(|line| label(line) == "ret" && line["fn"] == "Creature::deal_melee_hit")
            {
                hits += 1;
                let dealt = line["dealt"]
                    .as_object()
                    .unwrap_or_else(|| panic!("{}: no dealt in {line}", path.display()));
                let sum: i64 = dealt.values().map(|amount| amount.as_i64().unwrap()).sum();
                assert_eq!(
                    sum,
                    line["total"].as_i64().unwrap(),
                    "{}: {line}",
                    path.display()
                );
            }
        }
        assert!(hits > 0, "no case has a melee hit");
    }

    /// An effect put on a creature names its body part (`bp`, `num_bp`
    /// for the whole of it).
    #[test]
    fn every_effect_names_its_body_part() {
        for (path, lines) in every_case() {
            for line in lines
                .iter()
                .filter(|line| label(line) == "call" && line["fn"] == "Creature::add_effect")
            {
                assert!(line["bp"].is_string(), "{}: {line}", path.display());
            }
        }
    }

    fn case_of(layout: &str, seed: u64) -> Vec<Value> {
        lines(
            &recorded_dir()
                .join(layout)
                .join(format!("seed-{seed}.case.jsonl")),
        )
    }

    fn marks_in<'a>(lines: &'a [Value], unit: &Value, wanted: &str) -> Vec<&'a Value> {
        lines
            .iter()
            .filter(|line| kind(line) == "mark" && label(line) == wanted && line["u"] == unit["u"])
            .collect()
    }

    #[test]
    fn spawning_is_one_unit_per_submap_that_something_comes_into() {
        for (path, lines) in every_case() {
            for unit in units(&lines) {
                assert_ne!(unit["spawn"], true, "{}: {unit}", path.display());
                if unit["spawn"] != "submap" {
                    continue;
                }
                assert!(unit["turn"].is_i64(), "{}: {unit}", path.display());
                let submap = marks_in(&lines, unit, "submap");
                assert_eq!(submap.len(), 1, "{}: {unit}", path.display());
                assert_eq!(submap[0]["at"], unit["submap"], "{}", path.display());
                assert!(submap[0]["uniform"].is_boolean(), "{}", path.display());
                assert!(submap[0]["indoors"].is_array(), "{}", path.display());
            }
        }
        // horde_signal: on the first turn, the nearer Horde spawns where it
        // stands, or on the bubble's edge where it stepped.
        for seed in 1..=3 {
            let lines = case_of("horde_signal", seed);
            let spawning: Vec<&Value> = units(&lines)
                .into_iter()
                .filter(|unit| unit["spawn"] == "submap")
                .collect();
            assert_eq!(spawning.len(), 1, "seed {seed}");
            assert_eq!(spawning[0]["turn"], 3600, "seed {seed}");
        }
    }

    #[test]
    fn the_players_sight_is_recorded_where_bn_checks_it() {
        let lines = case("spawn_in_sight");
        let sights: Vec<&Value> = lines
            .iter()
            .filter(|line| label(line) == "spawn_sight")
            .collect();
        assert_ne!(sights.len(), 0, "BN checks the player's sight");
        let seen: Vec<usize> = sights
            .iter()
            .map(|sight| sight["seen"].as_array().unwrap().len())
            .collect();
        assert!(seen.contains(&144), "a submap seen whole: {seen:?}");
        assert!(
            seen.iter().any(|&tiles| tiles > 0 && tiles < 144),
            "a submap seen in part: {seen:?}"
        );
        // Not on the bubble's edge: spawn_filter's group at (185,178).
        let lines = case("spawn_filter");
        let edge = units(&lines)
            .into_iter()
            .find(|unit| unit["submap"] == serde_json::json!([185, 178, 0]))
            .unwrap();
        assert_eq!(
            marks_in(&lines, edge, "spawn_sight").len(),
            0,
            "no sight on the edge"
        );
    }

    #[test]
    fn monsters_taken_back_come_back_in_the_recorded_loading_order() {
        let lines = case("monster_comes_back");
        let taken_back: std::collections::BTreeSet<String> = lines
            .iter()
            .filter(|line| label(line) == "take_back")
            .map(|line| line["at"].to_string())
            .collect();
        assert!(taken_back.len() >= 5, "the player walks away from all five");
        let mut loading = std::collections::BTreeSet::new();
        for unit in units(&lines) {
            if unit["spawn"] != "submap" {
                continue;
            }
            let orders = marks_in(&lines, unit, "order");
            assert_eq!(orders.len(), 1, "{unit}");
            assert_eq!(orders[0]["what"], "loading");
            assert_eq!(orders[0]["submap"], unit["submap"]);
            for tile in orders[0]["monsters"].as_array().unwrap() {
                loading.insert(tile.to_string());
            }
        }
        assert_eq!(loading, taken_back, "each comes back on its own tile");
        let bubbles = lines.iter().filter(|line| label(line) == "bubble").count();
        assert_eq!(bubbles, 4, "two trips, a shift each way");
    }

    #[test]
    fn monsters_taken_back_join_hordes_in_their_overmaps_join_unit() {
        let lines = case("zombies_join_hordes");
        let joins: Vec<&Value> = units(&lines)
            .into_iter()
            .filter(|unit| unit["horde"] == "join")
            .collect();
        assert_ne!(joins.len(), 0, "monsters taken back join Hordes");
        for unit in &joins {
            let orders = marks_in(&lines, unit, "order");
            assert_eq!(orders.len(), 1, "{unit}");
            assert_eq!(orders[0]["what"], "joining");
            assert_eq!(orders[0]["overmap"], unit["overmap"]);
            for monster in orders[0]["monsters"].as_array().unwrap() {
                assert!(monster["outside"].is_boolean(), "{monster}");
            }
        }
        // The attraction to Hordes of the layout's eleven zombies that may
        // join (not the feral human, the crawler, the gasbag, the blood
        // sacrifice or the vortex), drawn once each, in the first join.
        let drawn: Vec<String> = draws_in(&lines, joins[0])
            .iter()
            .map(|draw| format!("{} {} {}", draw["fn"], draw["args"], draw["src"]))
            .collect();
        assert_eq!(
            drawn,
            vec!["\"rng\" [1,5] \"src/monster.cpp:4441 (monster::will_join_horde)\""; 11]
        );
    }

    #[test]
    fn the_player_and_the_cities_are_recorded_for_their_ports() {
        let lines = case("horde_moves");
        assert!(lines.iter().any(|line| label(line) == "city"));
        assert!(lines.iter().any(|line| label(line) == "character"));
    }
}
