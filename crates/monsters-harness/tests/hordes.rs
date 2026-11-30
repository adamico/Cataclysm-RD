//! Replay tests of Hordes (ADR 0004, ADR 0007): each replays every seed of
//! a recorded Horde layout in `cases/recorded` through Monsters' public
//! interface, the Hordes alone. The layout's Hordes are added in its order,
//! which is BN's insertion order; then on each recorded turn the groups
//! take their daily step on a day start (#45), the Hordes
//! move when BN moved them (every 2.5 minutes) and a loud sound signals
//! them when BN signalled them, with World generation's cities from the
//! case. Per turn the test checks:
//! 1. the draws of every Horde unit: which Hordes BN visited, in which
//!    order (the unit's index at its position), and each one's helpers,
//!    arguments and count, via `ReplayDice`;
//! 2. the Hordes' Observables against the dump's snapshot: where each one
//!    stands and how many it holds.
//!
//! A Horde BN spawns into the Reality bubble spawns in Rust too, in the
//! turn's spawn units (`Monsters::spawn_into_submap`), so its population
//! shows it; the monsters' turns, and what the monsters that came in do,
//! are not replayed here: their units are left out of the replay.

#[cfg(test)]
mod replay {
    use std::panic::{AssertUnwindSafe, catch_unwind};
    use std::path::{Path, PathBuf};
    use std::sync::OnceLock;

    use monsters::{MonsterGroups, MonsterTypes, Monsters};
    use monsters_harness::{
        Case, CaseNeighbours, CaseRealityBubble, CaseWorldGeneration, RECORDED_SPAWN_CONTENT,
        ReplayDice, Snapshot, TurnStep, harness_dir, layout_hordes, monster_groups, monster_types,
    };
    use monsters_scripting_stub::StubScripting;

    fn groups() -> &'static MonsterGroups {
        static GROUPS: OnceLock<MonsterGroups> = OnceLock::new();
        GROUPS.get_or_init(|| monster_groups(&RECORDED_SPAWN_CONTENT).unwrap())
    }

    fn types() -> &'static MonsterTypes {
        static TYPES: OnceLock<MonsterTypes> = OnceLock::new();
        TYPES.get_or_init(|| monster_types(&RECORDED_SPAWN_CONTENT).unwrap())
    }

    /// `case` with only its Horde units and the spawn units of Hordes
    /// spawning into the Reality bubble: the units the replay serves and
    /// checks are served.
    fn hordes_only(case: &Case) -> Case {
        let mut hordes = case.clone();
        hordes.units.retain(|unit| {
            unit.key
                .as_deref()
                .is_some_and(|key| key.contains(" horde ") || key.contains(" spawn "))
        });
        hordes
    }

    fn hordes_of(snapshot: &Snapshot) -> Snapshot {
        Snapshot {
            turn: snapshot.turn,
            hordes: snapshot.hordes.clone(),
            ..Snapshot::default()
        }
    }

    /// Replays the Hordes of `case`, checking each snapshot's Hordes.
    fn drive(case: &Case, snapshots: &[Snapshot]) {
        assert_eq!(
            snapshots.len(),
            usize::try_from(case.turns).unwrap() + 1,
            "one snapshot per turn, and one before"
        );
        assert!(
            !case.horde_passes.is_empty(),
            "the case never moves or signals a Horde"
        );
        let mut dice = ReplayDice::new(case);
        let mut monsters = Monsters::default();
        for horde in layout_hordes(case).unwrap() {
            monsters.add_horde(horde);
        }
        let world = CaseWorldGeneration::of(case);
        let bubble = CaseRealityBubble::of(case);
        let mut scripting = StubScripting::default();
        let mut neighbours = CaseNeighbours::of(case);
        let check = |monsters: &Monsters, neighbours: &mut CaseNeighbours, number: usize| {
            let rust = Snapshot::of(
                &monsters.observables(&neighbours.neighbours()),
                i32::try_from(number).unwrap(),
            );
            assert_eq!(
                hordes_of(&rust),
                hordes_of(&snapshots[number]),
                "Hordes differ after turn {number} (left: Rust, right: BN)"
            );
        };
        check(&monsters, &mut neighbours, 0);
        for number in 1..=usize::try_from(case.turns).unwrap() {
            let turn = case.recorded_turns[number - 1].turn;
            let player = case
                .player_at(turn)
                .unwrap_or_else(|| panic!("no player on turn {turn}"))
                .submap();
            neighbours.begin_turn(turn);
            for step in &case.steps {
                match *step {
                    TurnStep::DailyStep(at) if at == turn => monsters.daily_step(player),
                    TurnStep::HordesMove(at) if at == turn => monsters.move_hordes(
                        turn,
                        player,
                        groups(),
                        &world,
                        &bubble,
                        &mut scripting,
                        &mut dice,
                    ),
                    TurnStep::Signal(signal) if signal.turn == turn => {
                        let sound = signal.sound.unwrap_or_else(|| {
                            panic!("turn {turn}: a signal from outside the turn's sounds")
                        });
                        monsters.signal_hordes(turn, sound, signal.at, signal.power, &mut dice);
                    }
                    TurnStep::Spawn(at, submap) if at == turn => monsters.spawn_into_submap(
                        turn,
                        submap,
                        types(),
                        groups(),
                        &mut neighbours.neighbours(),
                        &mut dice,
                    ),
                    _ => {}
                }
            }
            dice.end_turn(turn);
            check(&monsters, &mut neighbours, number);
        }
        dice.finish();
    }

    fn failure_text(payload: &(dyn std::any::Any + Send)) -> String {
        payload
            .downcast_ref::<String>()
            .cloned()
            .or_else(|| {
                payload
                    .downcast_ref::<&str>()
                    .map(|text| (*text).to_owned())
            })
            .unwrap_or_default()
    }

    fn case_path(layout: &str, seed: u64) -> PathBuf {
        harness_dir()
            .join("cases/recorded")
            .join(layout)
            .join(format!("seed-{seed}.case.jsonl"))
    }

    fn load(case_path: &Path) -> (Case, Vec<Snapshot>) {
        let case = Case::load(case_path).unwrap();
        let dump = case_path
            .to_string_lossy()
            .replace(".case.jsonl", ".dump.jsonl");
        let snapshots = Snapshot::load_all(Path::new(&dump)).unwrap();
        (hordes_only(&case), snapshots)
    }

    /// Replays the Hordes of `layout`'s `seeds`.
    fn replay_seeds(layout: &str, seeds: &[u64]) {
        let failures: Vec<String> = seeds
            .iter()
            .filter_map(|&seed| {
                let path = case_path(layout, seed);
                let (case, snapshots) = load(&path);
                catch_unwind(AssertUnwindSafe(|| drive(&case, &snapshots)))
                    .err()
                    .map(|payload| format!("seed {seed}: {}", failure_text(payload.as_ref())))
            })
            .collect();
        assert!(
            failures.is_empty(),
            "{layout}: {}/{} seeds fail\n{}",
            failures.len(),
            seeds.len(),
            failures.join("\n\n")
        );
    }

    const EVERY_SEED: [u64; 3] = [1, 2, 3];

    /// Four Hordes over three moves: two at one submap (the index), one
    /// with no behaviour yet (it picks one), a roaming one with no interest
    /// left (it wanders, and steps once), and an empty Horde (it moves once,
    /// then is gone).
    #[test]
    fn horde_moves() {
        replay_seeds("horde_moves", &EVERY_SEED);
    }

    /// A loud sound signals two Hordes on the turn it is heard: each rolls
    /// on its interest, and heads for the sound. Before it, on the first
    /// turn, the nearer Horde spawns into the Reality bubble where it
    /// stands or has stepped (on the bubble's edge, in seeds 1 and 2), and
    /// is empty after.
    #[test]
    fn horde_signal() {
        replay_seeds("horde_signal", &EVERY_SEED);
    }

    /// Hordes stepping onto a submap where other groups stand, over seven
    /// moves: each one that arrives comes after the groups already there,
    /// a nemesis Horde (which never moves) or a slow one, so the next move
    /// visits it later; a slow Horde ahead of a nemesis one keeps its place
    /// while its roll fails.
    #[test]
    fn horde_reinserted() {
        replay_seeds("horde_reinserted", &EVERY_SEED);
    }

    /// Hordes that reach their target or lose interest, over seven moves:
    /// a city Horde inside a city wanders about it, one that loses interest
    /// heads for the nearest city, roaming ones wander close by, one with
    /// no behaviour picks one, and Hordes on a forest, a thick forest and a
    /// river move less often.
    #[test]
    fn horde_wander() {
        replay_seeds("horde_wander", &EVERY_SEED);
    }

    /// A loud sound west of the player, and the Hordes moving after it over
    /// three moves: one heads for it, one already heading close to it heads
    /// between the two and grows keener, far ones with much interest may
    /// ignore it, one at the very edge of its reach is signalled, one just
    /// out of reach diagonally is not, and a nemesis Horde is skipped.
    #[test]
    fn horde_signal_moves() {
        replay_seeds("horde_signal_moves", &EVERY_SEED);
    }

    /// Loud sounds off the ground level and Hordes on it, by distance in
    /// three dimensions: a Horde sent after a sound on the first floor
    /// takes its level as its target's, a later sound close to that target
    /// only on the same level sends it between the two (the midpoint keeps
    /// the level, which the next sound shows), and a sound on the second
    /// floor at its power from a Horde on the flat map doesn't reach it.
    #[test]
    fn horde_signal_upstairs() {
        replay_seeds("horde_signal_upstairs", &EVERY_SEED);
    }

    /// The player near the corner of four overmaps, over seven moves: the
    /// Hordes on each move overmap by overmap, the nearest first; a Horde
    /// crossing onto the overmap to the west comes after the groups there
    /// once every overmap has moved; and a loud sound late on signals the
    /// Hordes on all four.
    #[test]
    fn horde_overmaps() {
        replay_seeds("horde_overmaps", &EVERY_SEED);
    }

    /// The player near the north-west corner of another overmap than the
    /// first, over seven moves: the four overmaps around move nearest first
    /// from the player's own, and a Horde crossing west comes after the
    /// groups on the overmap it reaches.
    #[test]
    fn horde_overmaps_beyond() {
        replay_seeds("horde_overmaps_beyond", &EVERY_SEED);
    }

    /// The day begins, and before the Hordes move the groups near the
    /// player take their daily step: a dying Horde and a dying group keep
    /// four fifths of their population, a dying group of one is emptied
    /// and gone, an empty group and an empty Horde are gone, and a Horde
    /// that isn't dying is left as it is. A group emptied by spawning 150
    /// turns before is gone too, so the Horde after it on its submap takes
    /// index 0 when the Hordes move.
    #[test]
    fn dying_groups_shrink_and_empty_groups_go_each_day() {
        replay_seeds("dying_groups", &EVERY_SEED);
    }
}
