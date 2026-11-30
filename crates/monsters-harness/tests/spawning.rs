//! Replay tests of monsters entering and leaving the Reality bubble (ADR
//! 0004, ADR 0007, #44): each replays every seed of a recorded layout in
//! `cases/recorded` through Monsters' public interface, step by step as BN
//! made them in each recorded turn (`Case::steps`): on a day start the
//! groups' daily step (#45); the Hordes moving, and with
//! `WANDER_SPAWNS` monsters taken back joining them; a loud sound
//! signalling them; a submap loading (`Monsters::spawn_into_submap`, for
//! each recorded spawn unit); a monster leaving the bubble
//! (`Monsters::take_back`, for each `take_back` mark); the player moving,
//! which shifts the bubble; and, for a layout whose monsters' turns
//! replay, the monsters' turn. Per turn the test checks:
//! 1. the draws of every replayed unit: the spawn units (the monsters
//!    taken back in BN's loading order, the groups' populations, the tiles
//!    drawn, the starting cooldowns and the catch-up of every monster that
//!    comes in), the join units (each monster's attraction to Hordes, in
//!    BN's joining order) and the Hordes', via `ReplayDice`;
//! 2. what each submap's load brought in: the monsters' tiles and types,
//!    against the unit's `spawned` marks;
//! 3. Scripting's spawn hooks for each monster placed and its loading
//!    hooks for each one that comes in (`CaseScripting`);
//! 4. the Hordes' Observables against the dump's snapshot, and, where the
//!    monsters' turns replay, every Observable.

#[cfg(test)]
mod replay {
    use std::panic::{AssertUnwindSafe, catch_unwind};
    use std::path::{Path, PathBuf};
    use std::sync::OnceLock;

    use monsters::{MonsterGroups, MonsterTypeId, MonsterTypes, Monsters, Tile};
    use monsters_harness::{
        Case, CaseNeighbours, CaseWorldGeneration, RECORDED_SPAWN_CONTENT, ReplayDice, Snapshot,
        TurnStep, harness_dir, layout_hordes, monster_groups, monster_types,
    };
    use thread_pool::SingleThread;

    fn types() -> &'static MonsterTypes {
        static TYPES: OnceLock<MonsterTypes> = OnceLock::new();
        TYPES.get_or_init(|| monster_types(&RECORDED_SPAWN_CONTENT).unwrap())
    }

    fn groups() -> &'static MonsterGroups {
        static GROUPS: OnceLock<MonsterGroups> = OnceLock::new();
        GROUPS.get_or_init(|| monster_groups(&RECORDED_SPAWN_CONTENT).unwrap())
    }

    /// How much of a case replays.
    #[derive(Copy, Clone, Debug, PartialEq, Eq)]
    enum Turns {
        /// Every unit: the monsters take their turns, and every Observable
        /// is compared.
        Monsters,
        /// The monsters' turns are left out (their units aren't served):
        /// the monsters that come in chase or wander, which Monsters
        /// doesn't replay yet. The layout walls its own monsters in, so
        /// they stand where they were placed until taken back. The Hordes'
        /// Observables are compared.
        Left,
        /// Every unit, as `Monsters`, and every Observable but the
        /// attitudes: the layout's monsters aren't hostile, and Monsters'
        /// attitude is a constant `Attitude::Hostile` until #39 ports it.
        MonstersButAttitudes,
    }

    fn without_monster_turns(case: &Case) -> Case {
        let mut kept = case.clone();
        kept.units.retain(|unit| {
            unit.key.as_deref().is_some_and(|key| {
                key.starts_with("placed ") || key.contains(" horde ") || key.contains(" spawn ")
            })
        });
        kept.steps
            .retain(|step| !matches!(step, TurnStep::MonsterTurn(_)));
        kept
    }

    fn hordes_of(snapshot: &Snapshot) -> Snapshot {
        Snapshot {
            turn: snapshot.turn,
            hordes: snapshot.hordes.clone(),
            ..Snapshot::default()
        }
    }

    fn rejoins(case: &Case) -> bool {
        let path = harness_dir().join("cases/layouts").join(&case.layout);
        std::fs::read_to_string(&path)
            .unwrap_or_else(|error| panic!("{}: {error}", path.display()))
            .lines()
            .any(|line| line.split('#').next().unwrap_or_default().trim() == "wander_spawns")
    }

    fn in_bubble(monsters: &Monsters, neighbours: &mut CaseNeighbours) -> Vec<(Tile, String)> {
        monsters
            .observables(&neighbours.neighbours())
            .monsters
            .iter()
            .map(|monster| (monster.tile, monster.monster_type.0.clone()))
            .collect()
    }

    /// What came in: the monsters in `after` beyond those in `before`.
    fn came_in(before: &[(Tile, String)], after: &[(Tile, String)]) -> Vec<(Tile, String)> {
        let mut left = before.to_vec();
        let mut new = Vec::new();
        for monster in after {
            if let Some(index) = left.iter().position(|old| old == monster) {
                left.remove(index);
            } else {
                new.push(monster.clone());
            }
        }
        new.sort();
        new
    }

    fn spawned_in(case: &Case, turn: i32, key: &str, visit: usize) -> Vec<(Tile, String)> {
        let mut spawned: Vec<(Tile, String)> = case
            .units
            .iter()
            .filter(|unit| unit.turn == Some(turn) && unit.key.as_deref() == Some(key))
            .nth(visit)
            .map_or_default(|unit| {
                unit.spawned
                    .iter()
                    .map(|(tile, kind)| (*tile, kind.0.clone()))
                    .collect()
            });
        spawned.sort();
        spawned
    }

    #[expect(
        clippy::too_many_lines,
        reason = "one turn's steps, each a call of Monsters' interface, read best in one place"
    )]
    fn drive(case: &Case, snapshots: &[Snapshot], turns: Turns) {
        assert_eq!(
            snapshots.len(),
            usize::try_from(case.turns).unwrap() + 1,
            "one snapshot per turn, and one before"
        );
        let mut dice = ReplayDice::new(case);
        let mut monsters = Monsters::default();
        if rejoins(case) {
            monsters = monsters.rejoining_hordes();
        }
        let mut neighbours = CaseNeighbours::of(case);
        for placing in &case.placed {
            let monster_type = types()
                .get(&placing.monster_type)
                .unwrap_or_else(|| panic!("no Content for {:?}", placing.monster_type));
            monsters.arrive(
                placing.monster(monster_type, &mut dice),
                &mut neighbours.scripting,
            );
        }
        dice.end_placing();
        neighbours.end_placing();
        for horde in layout_hordes(case).unwrap() {
            monsters.add_horde(horde);
        }
        let world = CaseWorldGeneration::of(case);
        let check = |monsters: &Monsters, neighbours: &mut CaseNeighbours, number: usize| {
            let rust = Snapshot::of(
                &monsters.observables(&neighbours.neighbours()),
                i32::try_from(number).unwrap(),
            );
            if turns == Turns::Monsters {
                assert_eq!(
                    rust, snapshots[number],
                    "Observables differ after turn {number} (left: Rust, right: BN)"
                );
            } else if turns == Turns::MonstersButAttitudes {
                let mut rust = rust;
                let mut bn = snapshots[number].clone();
                for monster in rust.monsters.iter_mut().chain(bn.monsters.iter_mut()) {
                    monster.attitude.clear();
                }
                assert_eq!(
                    rust, bn,
                    "Observables differ after turn {number} (left: Rust, right: BN)"
                );
            } else {
                assert_eq!(
                    hordes_of(&rust),
                    hordes_of(&snapshots[number]),
                    "Hordes differ after turn {number} (left: Rust, right: BN)"
                );
            }
        };
        neighbours.begin_turn(case.start_turn);
        check(&monsters, &mut neighbours, 0);
        for number in 1..=usize::try_from(case.turns).unwrap() {
            let turn = case.recorded_turns[number - 1].turn;
            neighbours.begin_turn(turn);
            let player = case
                .player_at(turn)
                .unwrap_or_else(|| panic!("no player on turn {turn}"))
                .submap();
            let mut loads = std::collections::HashMap::<String, usize>::new();
            for step in &case.steps {
                match *step {
                    TurnStep::DailyStep(at) if at == turn => monsters.daily_step(player),
                    TurnStep::HordesMove(at) if at == turn => monsters.move_hordes(
                        turn,
                        player,
                        groups(),
                        &world,
                        &neighbours.reality_bubble,
                        &mut neighbours.scripting,
                        &mut dice,
                    ),
                    TurnStep::Signal(signal) if signal.turn == turn => {
                        let sound = signal.sound.unwrap_or_else(|| {
                            panic!("turn {turn}: a signal from outside the turn's sounds")
                        });
                        monsters.signal_hordes(turn, sound, signal.at, signal.power, &mut dice);
                    }
                    TurnStep::Spawn(at, submap) if at == turn => {
                        let before = in_bubble(&monsters, &mut neighbours);
                        monsters.spawn_into_submap(
                            turn,
                            submap,
                            types(),
                            groups(),
                            &mut neighbours.neighbours(),
                            &mut dice,
                        );
                        let after = in_bubble(&monsters, &mut neighbours);
                        let key = format!(
                            "turn {turn} spawn submap ({},{},{})",
                            submap.x, submap.y, submap.z
                        );
                        let visit = loads.entry(key.clone()).or_insert(0);
                        assert_eq!(
                            came_in(&before, &after),
                            spawned_in(case, turn, &key, *visit),
                            "`{key}` brought in other monsters (left: Rust, right: BN)"
                        );
                        *visit += 1;
                    }
                    TurnStep::TakeBack(at, tile) if at == turn => assert!(
                        monsters.take_back(tile),
                        "turn {turn}: BN took back the monster on ({},{},{}), which Rust doesn't hold",
                        tile.x,
                        tile.y,
                        tile.z
                    ),
                    TurnStep::BubbleShift(at, corners) if at == turn => {
                        neighbours.reality_bubble.shift(corners);
                    }
                    TurnStep::MonsterTurn(at) if at == turn => {
                        monsters.take_turn(
                            turn,
                            &mut neighbours.neighbours(),
                            &SingleThread,
                            &mut dice,
                        );
                    }
                    _ => {}
                }
            }
            dice.end_turn(turn);
            neighbours.end_turn();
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

    fn load(case_path: &Path, turns: Turns) -> (Case, Vec<Snapshot>) {
        let case = Case::load(case_path).unwrap();
        let dump = case_path
            .to_string_lossy()
            .replace(".case.jsonl", ".dump.jsonl");
        let snapshots = Snapshot::load_all(Path::new(&dump)).unwrap();
        let case = match turns {
            Turns::Monsters | Turns::MonstersButAttitudes => case,
            Turns::Left => without_monster_turns(&case),
        };
        (case, snapshots)
    }

    /// Replays `layout`'s `seeds`.
    fn replay_seeds(layout: &str, seeds: &[u64], turns: Turns) {
        let failures: Vec<String> = seeds
            .iter()
            .filter_map(|&seed| {
                let (case, snapshots) = load(&case_path(layout, seed), turns);
                catch_unwind(AssertUnwindSafe(|| drive(&case, &snapshots, turns)))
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

    /// Hordes near the player spawn into the bubble on the first turn:
    /// each group's population drawn by frequency from its monster group,
    /// the starting cooldowns of each monster, the tiles drawn for them,
    /// the tile near the Horde's target each heads for, and each one's
    /// catch-up since the cataclysm and its loading hooks.
    #[test]
    fn hordes_spawn_into_the_bubble() {
        replay_seeds("horde_signal", &EVERY_SEED, Turns::Left);
    }

    /// A Horde spawning at night far from the player: its monsters each come
    /// in standing where they land, so they wander, and head for a tile
    /// drawn near the Horde's target, as long as it is far and the Horde
    /// keen, and wander there over the next turns. On turn 3600 BN plans
    /// each without asking whether it sees the player 40 tiles off (its
    /// sight at night is 4 tiles); Rust's plan asks Perception
    /// (`map::sees`) for the monster heading for its goal. In seeds 2 and 3
    /// a zombie stepping into another pushes it aside and knocks it down,
    /// and the one knocked down spends its next turn standing up, still
    /// shown `downed` until its effects next take hold.
    #[test]
    fn a_hordes_monsters_wander_toward_its_target() {
        replay_seeds("horde_spawns_and_wanders", &EVERY_SEED, Turns::Monsters);
    }

    /// Groups spawning at night through the spawn filter's terrain checks:
    /// a group that is not a Horde and a Horde after it on open ground (the
    /// Horde taking index 1 when the Hordes move); a group emptied and a
    /// Horde waiting on a submap of walls; a group spawning onto the one
    /// tile of dirt of a submap of walls; a Horde waiting on a uniform
    /// submap whose north-west tile is a wall; a group spawning onto a
    /// uniform submap of grass; and a group on the bubble's edge, where the
    /// player's sight isn't checked.
    #[test]
    fn the_spawn_filter() {
        replay_seeds("spawn_filter", &EVERY_SEED, Turns::Left);
    }

    /// Groups spawning by day, out of the player's sight: a group that is
    /// not a Horde emptied, and the Horde after it waiting, on a submap the
    /// player sees all of; a group spawning onto the tiles out of sight of
    /// a submap the player sees part of.
    #[test]
    fn spawning_keeps_out_of_the_players_sight() {
        replay_seeds("spawn_in_sight", &EVERY_SEED, Turns::Left);
    }

    /// Monsters on the bubble's west edge and further in, left behind when
    /// the player walks six submaps east: BN takes them back at the end of
    /// the monsters' turn, and they come back, in BN's loading order, when
    /// their submaps next spawn, each catching up on the time since the
    /// cataclysm (a feral human regenerating slower than zombies). On a
    /// second trip they come back again, their upgrade time already drawn,
    /// and one whose tile the player stands on is lost.
    #[test]
    fn monsters_leave_the_bubble_and_come_back() {
        replay_seeds("monster_comes_back", &[1, 3], Turns::Monsters);
    }

    /// Hurt monsters taken back and coming back, a feral human of them well
    /// fed (a layout effect): a well fed monster heals twice as fast while
    /// away, so its catch-up's `roll_remainder` is twice the other's.
    #[test]
    fn a_well_fed_monster_heals_twice_as_fast_while_away() {
        replay_seeds("well_fed_come_back", &EVERY_SEED, Turns::Monsters);
    }

    /// A hurt, well fed zombie taken back and coming back. Well fed, it
    /// matures faster, and in seeds 1 and 3 its upgrade comes due while it
    /// catches up: BN draws its new type from its upgrade group
    /// (`rng(1,1000)` at mongroup.cpp:485, `GetRandomMonsterFromGroup`, from
    /// `monster::try_upgrade`), which is Monsters' named stub
    /// `loading::upgraded`.
    #[test]
    #[ignore = "named stub: an upgrade coming due while away (loading::upgraded, BN's monster::try_upgrade, mongroup.cpp:485)"]
    fn a_well_fed_zombie_upgrades_while_away() {
        replay_seeds("well_fed_zombie_comes_back", &EVERY_SEED, Turns::Monsters);
    }

    /// The player walks away from two zombies but not from a third, placed
    /// before them: each monster is taken back by its own tile, and the one
    /// the bubble keeps stays in it.
    #[test]
    fn a_monster_the_bubble_keeps_is_not_taken_back() {
        replay_seeds("monster_stays_in_the_bubble", &EVERY_SEED, Turns::Monsters);
    }

    /// Seed 2 of `monster_comes_back`: on turn 3760 the player has walked
    /// away again, and the feral human, off the map, stumbles (its
    /// `one_in(10)` at monmove.cpp:2790 comes up). A monster stumbles only
    /// onto the map's tiles (BN's `map::points_in_radius`,
    /// map.cpp:9182-9194), so it has nowhere to stumble to and draws
    /// nothing more.
    #[test]
    fn a_monster_off_the_map_has_nowhere_to_stumble() {
        replay_seeds("monster_comes_back", &[2], Turns::Monsters);
    }

    /// Walled-in monsters taken back when the player walks away join Hordes
    /// as the Hordes move (`WANDER_SPAWNS`), each zombie drawing once how
    /// much it is drawn to Hordes, in BN's joining order: the first on a
    /// submap starts a Horde, the next may join the largest; one indoors
    /// may not; a feral human, a crawling zombie, an immobile and a
    /// stationary one never join. When the player walks back, those that
    /// stayed come back, and the Hordes they joined spawn them.
    #[test]
    fn monsters_taken_back_join_hordes() {
        replay_seeds("zombies_join_hordes", &EVERY_SEED, Turns::Left);
    }

    /// Cows, groups that are not Hordes, spawning ten days after the
    /// cataclysm: the group's first entry, which ends after a week (two
    /// weeks at BN's upgrade factor), is the one drawn. Each cow then
    /// catches up on ten days, and tries to reproduce on its first load
    /// (`monster::try_reproduce`, monster.cpp:701): its baby timer is set
    /// and `one_in(2)` draws whether it is female, its first draw after its
    /// cooldowns.
    #[test]
    fn a_group_entry_is_drawn_before_it_ends() {
        replay_seeds("cows_before_two_weeks", &EVERY_SEED, Turns::Left);
    }

    /// The same cows fifteen days after the cataclysm: the first entry has
    /// ended, and the second, which starts after a week (two), is drawn.
    #[test]
    fn a_group_entry_is_drawn_once_it_starts() {
        replay_seeds("cows_after_two_weeks", &EVERY_SEED, Turns::Left);
    }

    /// Cows, hens and a duck, walled in, breeding on a day start. On the
    /// first they only set their baby timers and draw whether they are
    /// female (`one_in(2)`, monster.cpp:701). 1470 days on, on the next day
    /// start, a female breeds for every interval due since (an animal's
    /// interval scaled by the season length), at a falling chance
    /// (`one_in(1)`, `one_in(3)`, ...), and only in her mating seasons: a
    /// cow's second due day is in winter, a duck breeds in spring. A well
    /// fed one may have one more young (`x_in_y(30, 100)`), and the
    /// litter's size is drawn (`rng(1, n)`). A hen or a duck lays each
    /// clutch on her tile through Items, dated the day it was due.
    #[test]
    fn monsters_breed_on_a_day_start() {
        replay_seeds(
            "breeding_on_a_day_start",
            &EVERY_SEED,
            Turns::MonstersButAttitudes,
        );
    }

    /// The cows of `breeding_on_a_day_start`: a cow's calves wait as spawn
    /// points on her submap until the next spawn into it, 150 turns later.
    /// Each draws its cooldowns, then goes on her tile if free, else on a
    /// tile drawn near it (BN's `random_point`, map.cpp:8005), catches up,
    /// and is spawned.
    #[test]
    fn newborns_come_in_at_the_next_spawn() {
        replay_seeds("newborns_come_in", &EVERY_SEED, Turns::MonstersButAttitudes);
    }

    /// Hens and a duck taken back once their baby timers are set come back
    /// 1470 days later and catch up on their breeding while away, in their
    /// spawn unit: each clutch through Items, on her tile, dated the day it
    /// was due.
    #[test]
    fn eggs_are_laid_while_away() {
        replay_seeds(
            "eggs_laid_while_away",
            &EVERY_SEED,
            Turns::MonstersButAttitudes,
        );
    }

    /// Cows taken back once their baby timers are set come back 1470 days
    /// later and catch up on their breeding while away: each cow's calves
    /// come in in the same spawn unit right after her, on tiles drawn near
    /// hers, which she stands on.
    #[test]
    #[ignore = "#39's: every seed, turn 132624150, a cow that came back draws x_in_y(anger,100) to calm its character aggro (monster::process_triggers, monster.cpp:2150; aggro_character comes with #39), after the calves are placed"]
    fn calves_are_born_while_away() {
        replay_seeds(
            "calves_born_while_away",
            &EVERY_SEED,
            Turns::MonstersButAttitudes,
        );
    }

    #[test]
    fn the_content_holds_every_spawned_type() {
        for layout in [
            "horde_signal",
            "spawn_filter",
            "spawn_in_sight",
            "zombies_join_hordes",
            "cows_before_two_weeks",
            "cows_after_two_weeks",
        ] {
            for seed in EVERY_SEED {
                let (case, _) = load(&case_path(layout, seed), Turns::Left);
                for unit in &case.units {
                    for (_, kind) in &unit.spawned {
                        if *kind != MonsterTypeId::default() {
                            assert!(types().get(kind).is_some(), "no Content for {kind:?}");
                        }
                    }
                }
            }
        }
    }
}
