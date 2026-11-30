//! Replay tests of Monsters (ADR 0004, ADR 0007): each replays every seed
//! of a recorded layout in `cases/recorded` through Monsters' public
//! interface. The layout's monsters are placed with `Monster::of_type`, or
//! `Monster::of_type_with` when the layout sets their hit points and
//! effects, which draw their starting cooldowns and their effects taking
//! hold from the case's `placed` units, and arrive in BN's order; then each
//! recorded turn is one `Monsters::take_turn`
//! with every Port answered from the case. Per turn the test checks:
//! 1. the draws: helper, arguments and count, unit by unit, via `ReplayDice`;
//! 2. the Observables against the dump's snapshot: every monster's tile,
//!    facing, type, hit points, shown effects and attitude, the sounds they
//!    made, the deaths and the Hordes. Monsters' attitude rule is a constant
//!    `Attitude::Hostile` until #39 ports it, so a case whose recorded
//!    attitude isn't `hostile` fails until then; every replayed layout is
//!    hostile for that reason, but `dog_sees_dog_die`, whose dogs' attitude
//!    follows their anger and morale: it compares every Observable but the
//!    attitude, and its draws tell the dogs' moods apart.

#[cfg(test)]
mod replay {
    use std::fmt;
    use std::panic::{AssertUnwindSafe, catch_unwind};
    use std::path::{Path, PathBuf};
    use std::sync::OnceLock;

    use dice::{Dice, ForeignCall};
    use monsters::{Monster, MonsterTypes, Monsters};
    use monsters_harness::{
        Case, CaseNeighbours, RECORDED_MONSTER_CONTENT, ReplayDice, Snapshot, harness_dir,
        monster_types,
    };
    use thread_pool::SingleThread;

    fn types() -> &'static MonsterTypes {
        static TYPES: OnceLock<MonsterTypes> = OnceLock::new();
        TYPES.get_or_init(|| monster_types(&RECORDED_MONSTER_CONTENT).unwrap())
    }

    /// The order the layout's monsters arrive in.
    #[derive(Copy, Clone, Debug, PartialEq, Eq)]
    enum Arrival {
        /// BN's: the order the case placed them in.
        Recorded,
        /// The other way round, so every turn runs their units in another order.
        Reversed,
    }

    /// Whether the snapshots' attitudes are compared.
    #[derive(Copy, Clone, Debug, PartialEq, Eq)]
    enum Attitudes {
        /// Compared, as every other Observable.
        Compared,
        /// Left out: the layout's monsters aren't hostile, and Monsters'
        /// attitude is a constant `Attitude::Hostile` until #39 ports it.
        LeftOutUntil39,
    }

    /// A dice source that wraps the replay of a case.
    trait Replaying<'case>: Dice {
        fn replay(&mut self) -> &mut ReplayDice<'case>;
    }

    impl<'case> Replaying<'case> for ReplayDice<'case> {
        fn replay(&mut self) -> &mut ReplayDice<'case> {
            self
        }
    }

    /// Replays `case`, checking each snapshot; returns how many units ran
    /// out of BN's order.
    fn drive<'case, Replay: Replaying<'case>>(
        case: &'case Case,
        snapshots: &[Snapshot],
        arrival: Arrival,
        attitudes: Attitudes,
        dice: &mut Replay,
    ) -> u64 {
        assert!(!case.placed.is_empty(), "the case places no monster");
        assert_eq!(
            snapshots.len(),
            usize::try_from(case.turns).unwrap() + 1,
            "one snapshot per turn, and one before"
        );
        let mut placed: Vec<_> = case.placed.iter().collect();
        if arrival == Arrival::Reversed {
            placed.reverse();
        }
        let mut monsters = Monsters::default();
        for placing in placed {
            let monster_type = types()
                .get(&placing.monster_type)
                .unwrap_or_else(|| panic!("no Content for {:?}", placing.monster_type));
            let monster = match &placing.settings {
                None => Monster::of_type(monster_type, placing.tile, dice),
                Some(settings) => {
                    assert!(
                        settings.friendly.is_none() && settings.moves.is_none(),
                        "the layout sets a monster's friendliness or moves, which Monsters \
                         can't place with yet: {settings:?}"
                    );
                    Monster::of_type_with(
                        monster_type,
                        placing.tile,
                        settings.hit_points,
                        &settings.effects,
                        dice,
                    )
                }
            };
            monsters.arrive(monster);
        }
        dice.replay().end_placing();
        let mut neighbours = CaseNeighbours::of(case);
        neighbours.begin_turn(case.start_turn);
        let check = |monsters: &Monsters, neighbours: &mut CaseNeighbours, number: usize| {
            let mut rust = Snapshot::of(
                &monsters.observables(&neighbours.neighbours()),
                i32::try_from(number).unwrap(),
            );
            let mut bn = snapshots[number].clone();
            if attitudes == Attitudes::LeftOutUntil39 {
                for monster in rust.monsters.iter_mut().chain(bn.monsters.iter_mut()) {
                    monster.attitude.clear();
                }
            }
            assert_eq!(
                rust, bn,
                "Observables differ after turn {number} (left: Rust, right: BN)"
            );
        };
        check(&monsters, &mut neighbours, 0);
        for number in 1..=usize::try_from(case.turns).unwrap() {
            let turn = case.start_turn + i32::try_from(number).unwrap() - 1;
            neighbours.begin_turn(turn);
            monsters.take_turn(turn, &mut neighbours.neighbours(), &SingleThread, dice);
            dice.replay().end_turn(turn);
            neighbours.end_turn();
            check(&monsters, &mut neighbours, number);
        }
        dice.replay().finish();
        dice.replay().units_out_of_order()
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

    fn cases_of(layout: &str) -> Vec<PathBuf> {
        let dir = harness_dir().join("cases/recorded").join(layout);
        let mut cases: Vec<PathBuf> = std::fs::read_dir(&dir)
            .unwrap_or_else(|error| panic!("no recorded cases for {layout}: {error}"))
            .map(|entry| entry.unwrap().path())
            .filter(|path| path.to_string_lossy().ends_with(".case.jsonl"))
            .collect();
        cases.sort();
        assert_ne!(cases.len(), 0, "no recorded cases for {layout}");
        cases
    }

    fn load(case_path: &Path) -> (Case, Vec<Snapshot>) {
        let case = Case::load(case_path).unwrap();
        let dump = case_path
            .to_string_lossy()
            .replace(".case.jsonl", ".dump.jsonl");
        let snapshots = Snapshot::load_all(Path::new(&dump)).unwrap();
        (case, snapshots)
    }

    /// Replays every seed of `layout`; returns how many units ran out of
    /// BN's order over all seeds.
    fn replay_layout(layout: &str, arrival: Arrival) -> u64 {
        replay_seeds(layout, arrival, Attitudes::Compared)
    }

    /// Replays every seed of `layout`, comparing the attitudes or not;
    /// returns how many units ran out of BN's order over all seeds.
    fn replay_seeds(layout: &str, arrival: Arrival, attitudes: Attitudes) -> u64 {
        let cases = cases_of(layout);
        let runs: Vec<Result<u64, String>> = cases
            .iter()
            .map(|case_path| {
                let (case, snapshots) = load(case_path);
                catch_unwind(AssertUnwindSafe(|| {
                    let mut dice = ReplayDice::new(&case);
                    drive(&case, &snapshots, arrival, attitudes, &mut dice)
                }))
                .map_err(|payload| {
                    format!(
                        "{}: {}",
                        case_path.file_name().unwrap().to_string_lossy(),
                        failure_text(payload.as_ref())
                    )
                })
            })
            .collect();
        let failures: Vec<&String> = runs.iter().filter_map(|run| run.as_ref().err()).collect();
        assert!(
            failures.is_empty(),
            "{layout}: {}/{} seeds fail\n{}",
            failures.len(),
            cases.len(),
            failures
                .iter()
                .map(|failure| failure.as_str())
                .collect::<Vec<_>>()
                .join("\n\n")
        );
        runs.into_iter().map(Result::unwrap).sum()
    }

    /// A lone zombie with nothing to chase, over ten turns: it stands,
    /// tries its grab, stumbles about now and then, and its footsteps sound.
    #[test]
    fn idle_zombie() {
        replay_layout("idle_zombie", Arrival::Recorded);
    }

    /// Three lone zombies, far from the player and from each other.
    #[test]
    fn idle_zombies() {
        replay_layout("idle_zombies", Arrival::Recorded);
    }

    /// Five monsters of other kinds and sizes, from a small zombie child to
    /// a hulk: their footsteps' volume, a type whose volume is in litres and
    /// which acts twice a turn, types made from others with their hit points
    /// and speed scaled or added to, species in BN's order.
    #[test]
    fn idle_monster_kinds() {
        replay_layout("idle_monster_kinds", Arrival::Recorded);
    }

    /// A zombie walled into a cell: it plans to look at the player, the
    /// walls block its sight, and its stumbles into the walls are turned down.
    #[test]
    fn zombie_walled_in() {
        replay_layout("zombie_walled_in", Arrival::Recorded);
    }

    /// Two zombies side by side by shallow water: a stumble onto the other
    /// zombie or into the water is turned down.
    #[test]
    fn zombies_by_water() {
        replay_layout("zombies_by_water", Arrival::Recorded);
    }

    /// A zombie at 1 hit point that bleeds to death in its lifecycle and one
    /// that burns to death while it is placed: each dies at a turn's cleanup
    /// (`death` unit), its death drops rolled through Items, its corpse made
    /// inside its death effect, `mdeath::normal`, and the death an
    /// Observable.
    #[test]
    fn dying_zombie() {
        replay_layout("dying_zombie", Arrival::Recorded);
    }

    /// Zombies bleeding and burning at once: their effects take hold each
    /// turn in BN's Arbitrary order over them, the fire wears off, and some
    /// burn and bleed to death.
    #[test]
    fn burning_bleeding_zombies() {
        replay_layout("burning_bleeding_zombies", Arrival::Recorded);
    }

    /// Hurt sludge crawlers regenerating while they burn and corrode: the
    /// type's regeneration modifiers apply in BN's Arbitrary order, and a
    /// fire of intensity 3 makes the rounding follow the order.
    #[test]
    fn regenerating_crawlers() {
        replay_layout("regenerating_crawlers", Arrival::Recorded);
    }

    /// Zombies harmed by effects whose harm follows their intensity: venom,
    /// heat that never wears off, blisters, a fire set longer than a fire
    /// lasts, a bleeding made more intense.
    #[test]
    fn venom_and_heat() {
        replay_layout("venom_and_heat", Arrival::Recorded);
    }

    /// Sludge crawlers burning and corroding longer than a fire or acid
    /// lasts, as added once or twice: each effect is cut to its most, so
    /// the fire's intensity falls and the acid wears off on time.
    #[test]
    fn long_fires() {
        replay_layout("long_fires", Arrival::Recorded);
    }

    /// Zombies slowed by their effects, one decaying on the hour, one added
    /// twice and growing.
    #[test]
    fn slowed_zombies() {
        replay_layout("slowed_zombies", Arrival::Recorded);
    }

    /// Monsters of many kinds given effects as they are placed: immune to
    /// some, given some twice, a fire burning a plant hard.
    #[test]
    fn effects_on_kinds() {
        replay_layout("effects_on_kinds", Arrival::Recorded);
    }

    /// Fires set on a skeleton, which doesn't burn, and on a fireman, whose
    /// armour takes all of the burn: BN puts each fire out on a copy of the
    /// effect as it is added, so it still shows at its intensity.
    #[test]
    fn fires_that_cannot_burn() {
        replay_layout("fires_that_cannot_burn", Arrival::Recorded);
    }

    /// Burning dogs dying as they are placed, one beside a dog and one 3
    /// tiles from another, far from the player: each dog of their faction
    /// that sees one die grows angry and afraid (`mon_dog`'s `FRIEND_DIED`
    /// anger trigger, its MAMMAL species' fear trigger), so each turn after
    /// it draws its morale and anger restoring, which a dog at rest doesn't.
    /// The one beside is seen with no read, the one 3 tiles off through
    /// Perception, and the other pair is past every dog's sight. The dogs'
    /// attitude isn't compared: it follows their mood, which no Observable
    /// shows, and Monsters' is a constant until #39.
    #[test]
    fn dog_sees_dog_die() {
        replay_seeds(
            "dog_sees_dog_die",
            Arrival::Recorded,
            Attitudes::LeftOutUntil39,
        );
    }

    /// A burning dog dying as it is placed, 3 tiles from a zombie, far from
    /// the player: the zombie isn't of the dog's faction, so BN never asks
    /// whether it sees the death, and its mood doesn't change.
    #[test]
    fn zombie_sees_dog_die() {
        replay_layout("zombie_sees_dog_die", Arrival::Recorded);
    }

    /// ADR 0004: order between replay units is free. With the monsters
    /// arriving the other way round, every turn begins their units in
    /// another order than BN ran them, and the replay still matches BN draw
    /// for draw, snapshot for snapshot.
    #[test]
    fn units_replay_in_another_order_than_bns() {
        let out_of_order = replay_layout("idle_zombies", Arrival::Reversed);
        assert!(
            out_of_order > 0,
            "the reversed run kept BN's unit order: the test proves nothing"
        );
    }

    /// Asks the replay for `one_in(chance + 1)` the first time Monsters
    /// asks for `one_in(chance)`: a translation that got the chance wrong.
    struct Miscalling<'case> {
        replay: ReplayDice<'case>,
        chance: i32,
        done: bool,
    }

    impl<'case> Replaying<'case> for Miscalling<'case> {
        fn replay(&mut self) -> &mut ReplayDice<'case> {
            &mut self.replay
        }
    }

    impl Dice for Miscalling<'_> {
        fn rng(&mut self, low: i32, high: i32) -> i32 {
            self.replay.rng(low, high)
        }
        fn rng_float(&mut self, low: f64, high: f64) -> f64 {
            self.replay.rng_float(low, high)
        }
        fn one_in(&mut self, chance: i32) -> bool {
            if chance == self.chance && !self.done {
                self.done = true;
                return self.replay.one_in(chance + 1);
            }
            self.replay.one_in(chance)
        }
        fn x_in_y(&mut self, x: f64, y: f64) -> bool {
            self.replay.x_in_y(x, y)
        }
        fn dice(&mut self, number: i32, sides: i32) -> i32 {
            self.replay.dice(number, sides)
        }
        fn roll_remainder(&mut self, value: f64) -> i32 {
            self.replay.roll_remainder(value)
        }
        fn foreign(&mut self, name: &str) -> Option<ForeignCall> {
            self.replay.foreign(name)
        }
        fn begin_unit(&mut self, unit: &dyn fmt::Display) {
            self.replay.begin_unit(unit);
        }
        fn arbitrary_order(&mut self, what: &str, subject: &str, own: Vec<String>) -> Vec<String> {
            self.replay.arbitrary_order(what, subject, own)
        }
    }

    /// A wrong draw fails the replay, and the failure names the unit's key,
    /// the draw's index and BN's call site: the zombie of `idle_zombie` seed 1
    /// stumbles with `one_in(10)` (monmove.cpp:2790) as the second draw of
    /// its first act.
    #[test]
    fn a_wrong_draw_names_the_unit_the_draw_and_bns_call_site() {
        let (case, snapshots) =
            load(&harness_dir().join("cases/recorded/idle_zombie/seed-1.case.jsonl"));
        let failure = catch_unwind(AssertUnwindSafe(|| {
            let mut dice = Miscalling {
                replay: ReplayDice::new(&case),
                chance: 10,
                done: false,
            };
            drive(
                &case,
                &snapshots,
                Arrival::Recorded,
                Attitudes::Compared,
                &mut dice,
            );
        }))
        .expect_err("a wrong draw replays");
        let message = failure_text(failure.as_ref());
        for part in [
            "unit `turn 3600 tile (2216,2166,0) act iteration 0`",
            "draw 1 of the unit (case draw i=4)",
            "Rust called one_in(11), BN called one_in(10)",
            "src/monmove.cpp:2790 (monster::stumble)",
        ] {
            assert!(
                message.contains(part),
                "the failure doesn't name {part:?}:\n{message}"
            );
        }
    }
}
