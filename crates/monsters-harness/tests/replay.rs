//! Replay tests of Monsters (ADR 0004, ADR 0007): each replays every seed
//! of a recorded layout in `cases/recorded` through Monsters' public
//! interface. The layout's monsters are placed with `Placed::monster`
//! (`Monster::of_type`, or `Monster::of_type_with` when the layout sets
//! their hit points and effects), which draw their starting cooldowns and
//! their effects taking hold from the case's `placed` units, and arrive in
//! BN's order; then, each recorded turn, the monsters hear the turn's sounds
//! (`Monsters::hear_sound_from`, in BN's order, with the monster faction
//! that made each and whether it is movement noise) and the turn is one
//! `Monsters::take_turn`, with every Port answered from the case. Per turn
//! the test checks:
//! 1. the draws: helper, arguments and count, unit by unit, via `ReplayDice`,
//!    and the Arbitrary orders it serves (species, the factions a plan walks,
//!    a monster's effects and its type's regeneration modifiers);
//! 2. the Port calls: Perception's reads with BN's sight range, Combat's
//!    hit rolls, attacks, hits and Harm, each checked against BN's, and
//!    Scripting's spawn hooks for each monster placed, against the case's
//!    (`CaseScripting`);
//! 3. the Observables against the dump's snapshot: every monster's tile,
//!    facing, type, hit points, shown effects and attitude, the sounds they
//!    made, the deaths and the Hordes.

#[cfg(test)]
mod replay {
    use std::fmt;
    use std::panic::{AssertUnwindSafe, catch_unwind};
    use std::path::{Path, PathBuf};
    use std::sync::OnceLock;

    use dice::{Dice, ForeignCall};
    use monsters::{FactionId, MonsterTypes, Monsters, Sound};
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
        let mut neighbours = CaseNeighbours::of(case);
        for placing in placed {
            let monster_type = types()
                .get(&placing.monster_type)
                .unwrap_or_else(|| panic!("no Content for {:?}", placing.monster_type));
            monsters.arrive(
                placing.monster(monster_type, dice),
                &mut neighbours.scripting,
            );
        }
        dice.replay().end_placing();
        neighbours.end_placing();
        neighbours.begin_turn(case.start_turn);
        let check = |monsters: &Monsters, neighbours: &mut CaseNeighbours, number: usize| {
            let rust = Snapshot::of(
                &monsters.observables(&neighbours.neighbours()),
                i32::try_from(number).unwrap(),
            );
            let bn = snapshots[number].clone();
            assert_eq!(
                rust, bn,
                "Observables differ after turn {number} (left: Rust, right: BN)"
            );
        };
        check(&monsters, &mut neighbours, 0);
        for number in 1..=usize::try_from(case.turns).unwrap() {
            let turn = case.recorded_turns[number - 1].turn;
            neighbours.begin_turn(turn);
            for heard in case.sounds_in_turn(turn) {
                let sound = Sound {
                    kind: heard.category.clone(),
                    source: heard.source,
                    volume: heard.volume,
                };
                let faction = (!heard.monster_faction.is_empty())
                    .then(|| FactionId(heard.monster_faction.clone()));
                monsters.hear_sound_from(&sound, faction.as_ref(), heard.movement, dice);
            }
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

    /// Every seed a layout is recorded with.
    const EVERY_SEED: [u64; 3] = [1, 2, 3];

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
        replay_seeds(layout, arrival, &EVERY_SEED)
    }

    /// Replays the seeds `seeds` of `layout`; returns how many units ran out
    /// of BN's order over them.
    fn replay_seeds(layout: &str, arrival: Arrival, seeds: &[u64]) -> u64 {
        let cases: Vec<PathBuf> = cases_of(layout)
            .into_iter()
            .filter(|path| {
                seeds
                    .iter()
                    .any(|seed| path.ends_with(format!("seed-{seed}.case.jsonl")))
            })
            .collect();
        assert_eq!(
            cases.len(),
            seeds.len(),
            "{layout} lacks a seed of {seeds:?}"
        );
        let runs: Vec<Result<u64, String>> = cases
            .iter()
            .map(|case_path| {
                let (case, snapshots) = load(case_path);
                catch_unwind(AssertUnwindSafe(|| {
                    let mut dice = ReplayDice::new(&case);
                    drive(&case, &snapshots, arrival, &mut dice)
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

    /// A zombie six tiles from the player at night walks up and attacks:
    /// its plan targets the player within the sight the night's light
    /// allows, it steps closer each turn, then bites and hits the player
    /// through Combat (hit roll, swing, body part, Harm, the player's
    /// reaction). Seeds 2 and 3: its grabs all miss. Seed 1: the grab lands
    /// on the last turn, spends the zombie's moves and puts `grabbing` on
    /// it, so it swings no more.
    #[test]
    fn zombie_attacks_player() {
        replay_layout("zombie_attacks_player", Arrival::Recorded);
    }

    /// At night a zombie ten tiles from the player is within its farthest
    /// sight but beyond the sight the light allows: it never looks at the
    /// player (BN reads the light on the player's tile and stops there).
    #[test]
    fn zombie_beyond_night_sight() {
        replay_layout("zombie_beyond_night_sight", Arrival::Recorded);
    }

    /// At noon the same zombie sees the player by daylight, at the range
    /// of its day vision, and walks toward it.
    #[test]
    fn zombie_sees_by_day() {
        replay_layout("zombie_sees_by_day", Arrival::Recorded);
    }

    /// Three zombies close in on the player from the north, the south-east
    /// and the west at night: each step picks among the squares closer to
    /// the player for its direction, and each faces where it steps.
    #[test]
    fn zombies_close_in() {
        replay_layout("zombies_close_in", Arrival::Recorded);
    }

    /// A bear and its cub, the cub next to the player: the threatened cub
    /// makes the bear angry and bold (the threat-to-young block runs twice,
    /// `DoubledCubThreat`), so the bear attacks the player in melee. A hit
    /// that deals more than 6 and some of it cut makes the player bleed on
    /// the part hit (`MF_BLEED`, through Combat); one that cuts nothing
    /// doesn't. The `hit_by_player` its swing puts on the bear isn't shown.
    #[test]
    fn bear_and_cub() {
        replay_layout("bear_and_cub", Arrival::Recorded);
    }

    /// Two zombies and two dogs: hostile factions meet, the plans walk the
    /// faction table and its members in BN's order, and the monsters fight
    /// each other, the hurt ones reacting to the hits. They hear the fight
    /// (the loudest sound each may hear, as loud as BN heard it): the
    /// zombies, angered by sound, wander toward it; the dogs, below the
    /// morale to face it, away.
    #[test]
    fn zombies_and_dogs() {
        replay_layout("zombies_and_dogs", Arrival::Recorded);
    }

    /// At dawn the light blends a zombie's day and night sight to 21
    /// tiles: the zombie 10 tiles east looks at the player with that range
    /// and walks up, the one 25 tiles north never looks.
    #[test]
    fn zombies_at_dawn() {
        replay_layout("zombies_at_dawn", Arrival::Recorded);
    }

    /// By day a zombie six tiles from an NPC surely hostile to the player,
    /// the player beyond its sight: its faction is hostile to the NPC's by
    /// mood, so its plan rates the NPC as a target and it walks toward it.
    #[test]
    fn zombie_targets_hostile_npc() {
        replay_layout("zombie_targets_hostile_npc", Arrival::Recorded);
    }

    /// A zombie halfway between two NPCs alike: both rate the same, so its
    /// plan draws which of the two it targets (`one_in` the targets tied).
    #[test]
    fn zombie_between_two_npcs() {
        replay_layout("zombie_between_two_npcs", Arrival::Recorded);
    }

    /// A zombie master running away (the `run` effect) halfway between two
    /// NPCs alike: both rate the same, so its plan draws which of the two it
    /// flees from (`one_in` the targets tied), turn after turn, and an NPC
    /// only as near as the one it flees doesn't take its place unless the
    /// draw says so.
    #[test]
    fn running_master_between_two_npcs() {
        replay_layout("running_master_between_two_npcs", Arrival::Recorded);
    }

    /// A zombie master as near to each of three NPCs alike: all three rate
    /// the same, so its plan draws for the second and the third (`one_in`
    /// the targets tied so far), and an NPC only as near as the one it
    /// targets doesn't take its place unless the draw says so.
    #[test]
    fn zombie_master_among_three_npcs() {
        replay_layout("zombie_master_among_three_npcs", Arrival::Recorded);
    }

    /// A wild dog not angry enough to attack, tracking the player three
    /// tiles away, an NPC beyond it: it keeps away from the player, and an
    /// NPC it doesn't keep away from doesn't stop it fleeing.
    #[test]
    fn dog_tracks_player_past_npc() {
        replay_layout("dog_tracks_player_past_npc", Arrival::Recorded);
    }

    /// A zombie master exactly as far from an NPC as it can see by day (50
    /// tiles): an NPC at the edge of its sight is still weighed as a target
    /// (its line of sight, the light, `map::sees`), one beyond it isn't.
    #[test]
    fn zombie_master_sees_npc_at_its_sight_edge() {
        replay_layout(
            "zombie_master_sees_npc_at_its_sight_edge",
            Arrival::Recorded,
        );
    }

    /// A hurt wild dog ten tiles from the player and three from an NPC
    /// beyond it: hurt and without anger it flees the player, and the NPC,
    /// nearer than the player, becomes what it flees from.
    #[test]
    fn hurt_dog_flees_player_and_npc() {
        replay_layout("hurt_dog_flees_player_and_npc", Arrival::Recorded);
    }

    /// A hurt dog friendly to the player, two tiles from a peaceful NPC: a
    /// tamed monster that isn't a zombie is friendly to an NPC who isn't
    /// surely hostile.
    #[test]
    fn tamed_dog_and_peaceful_npc() {
        replay_layout("tamed_dog_and_peaceful_npc", Arrival::Recorded);
    }

    /// The same hurt tamed dog two tiles from an NPC surely hostile to the
    /// player: not friendly to it, hurt and without anger, it flees from it.
    #[test]
    fn tamed_dog_and_hostile_npc() {
        replay_layout("tamed_dog_and_hostile_npc", Arrival::Recorded);
    }

    /// The same hurt tamed dog two tiles from a hallucinated NPC surely
    /// hostile to the player: it ignores the hallucination rather than flee.
    #[test]
    #[ignore = "#56 translator round: every seed, turn 43200: Rust reads the light on the hallucinated NPC's tile where BN reads nothing; BN's monster never sees a hallucination (Creature::sees, creature.cpp:377-382), so it rates it unseen"]
    fn tamed_dog_and_hallucinated_npc() {
        replay_layout("tamed_dog_and_hallucinated_npc", Arrival::Recorded);
    }

    /// A zombie friendly to the player four tiles from a peaceful NPC:
    /// zombies don't understand not attacking NPCs, so it rates the NPC by
    /// faction and mood as a wild zombie would.
    #[test]
    fn tamed_zombie_and_npc() {
        replay_layout("tamed_zombie_and_npc", Arrival::Recorded);
    }

    /// A zombie friendly to the player four tiles from a hallucinated NPC:
    /// it ignores the hallucination.
    #[test]
    #[ignore = "#56 translator round: every seed, turn 43200: Rust reads the light on the hallucinated NPC's tile where BN reads nothing; BN's monster never sees a hallucination (Creature::sees, creature.cpp:377-382), so it rates it unseen"]
    fn tamed_zombie_and_hallucinated_npc() {
        replay_layout("tamed_zombie_and_hallucinated_npc", Arrival::Recorded);
    }

    /// A zombie next to an NPC surely hostile to the player attacks it, and
    /// NPC society hears of each attack (`attacked_by_monster`, BN's
    /// `npc::on_attacked`), checked turn by turn against BN's.
    #[test]
    fn zombie_bites_npc() {
        replay_layout("zombie_bites_npc", Arrival::Recorded);
    }

    /// A thorny zombie next to the player: each hit that deals damage
    /// gives the player its attack effect (paralyzepoison), a hit dealing
    /// more than 6 with some cut makes the part hit bleed, and its grab
    /// and sting are hand-written specials. Once its grab lands, each turn
    /// it keeps its hold, `grabbing` added again, because it asks whether
    /// the player next to it is grabbed (Characters' `has_effect`, BN's
    /// answer from the case).
    #[test]
    fn thorny_zombie_attacks_player() {
        replay_layout("thorny_zombie_attacks_player", Arrival::Recorded);
    }

    /// The thorny zombie grabs the player on the first turn and keeps its
    /// hold while the player stands next to it; at turn 3603 the player
    /// stands 4 tiles off, so no grabbed creature is next to the zombie, it
    /// asks nothing and lets go in its lifecycle, before its effects take
    /// hold, so `grabbing` no longer shows after that turn; later it
    /// walks after the player.
    #[test]
    fn thorny_zombie_lets_go() {
        replay_layout("thorny_zombie_lets_go", Arrival::Recorded);
    }

    /// A dog at 1 hit point walled into a corner by three zombies, far from
    /// the player: a zombie's hit that lands kills it inside that zombie's
    /// act unit, not at the turn's cleanup: its drops, its death effect and
    /// a dog of its faction 3 tiles off seeing it die and growing angry and
    /// afraid all fall there. The dead dog takes no turn after its killer.
    /// In seed 1 a zombie whose target died earlier in the turn plans again
    /// with the dead dog still listed (`DeadListedUntilCleanup`), so it
    /// never weighs the other dog. In seed 3 the dog lives through the
    /// first turn and flees: its new goal asks Pathfinding for a route,
    /// BN's route answered from the case.
    #[test]
    fn zombie_kills_dog() {
        replay_layout("zombie_kills_dog", Arrival::Recorded);
    }

    /// By day a zombie walks up a one-tile corridor toward the player, its
    /// only step closer onto a bear trap: it fails to avoid it (its dodge
    /// against the trap's avoidance, Monsters' dice), the trap springs
    /// (Reality bubble), puts `beartrap` on it (Monsters' own effect) and
    /// deals its Harm through Combat, and is gone from the tile. Held, the
    /// zombie struggles each move, too weak ever to break free.
    #[test]
    fn zombie_beartrap() {
        replay_layout("zombie_beartrap", Arrival::Recorded);
    }

    /// A zombie brute caught in a bear trap in a corridor breaks free on
    /// `x_in_y(32, 200)` and leaves the bear trap on its tile through Items.
    #[test]
    fn brute_breaks_beartrap() {
        replay_layout("brute_breaks_beartrap", Arrival::Recorded);
    }

    /// A zombie caught in a bear trap, bleeding with a few hit points left,
    /// bleeds to death in the trap; the bear trap it carried is dropped on
    /// its tile through Items, with no draw.
    #[test]
    fn zombie_dies_in_a_bear_trap() {
        replay_layout("zombie_dies_in_a_bear_trap", Arrival::Recorded);
    }

    /// A zombie steps onto caltrops in a corridor: they cost it 80 moves
    /// and cut each foot, each cut a Harm through Combat.
    #[test]
    fn zombie_on_caltrops() {
        replay_layout("zombie_on_caltrops", Arrival::Recorded);
    }

    /// A zombie and a zombie brute walk toward the player across rubble
    /// and wreckage: each step draws the sharp (`rng(1, 10)`) and rough
    /// (`rng(1, 2)`) harm, which lands unless spared (`one_in(6)`, and the
    /// rough only on `one_in(4)`) or turned by the brute's cut armour, and
    /// puts `bouldering` on them for a turn.
    #[test]
    fn zombies_cross_rubble() {
        replay_layout("zombies_cross_rubble", Arrival::Recorded);
    }

    /// A zomballoon (`FLIES`) flies up the caltrops corridor: flying over
    /// the caltrops, it never springs them (no avoidance dice).
    #[test]
    fn zomballoon_over_caltrops() {
        replay_layout("zomballoon_over_caltrops", Arrival::Recorded);
    }

    /// A zombie steps onto a spiked board in a corridor: it costs it 80
    /// moves and cuts each foot, the board's own `rng(3, 5)` drawn inside
    /// the trap before each cut, each cut a Harm through Combat.
    #[test]
    fn zombie_on_a_nailboard() {
        replay_layout("zombie_on_a_nailboard", Arrival::Recorded);
    }

    /// A zombie falls into an open pit in a corridor: it hurts each leg,
    /// each a Harm through Combat, and is held in the pit (`in_pit`).
    #[test]
    fn zombie_falls_into_a_pit() {
        replay_layout("zombie_falls_into_a_pit", Arrival::Recorded);
    }

    /// By day dogs (`PATH_AVOID_DANGER_1`) flee zombies past a fire, open
    /// pits and barbed wire, which they won't step into (the fire and pits
    /// from the tile's dangers, the wire sharp while they aren't
    /// attacking), and a deer afraid of fire grazes beside one (its FIRE
    /// trigger reads the fire on every tile within 3). In seed 3 a dog falls
    /// into a pit: the pit's trap springs and hurts each leg through Combat.
    /// Seeds 1 and 3: in seed 2 a dog barks, a sound its hand-written
    /// special makes, which the specials' seam doesn't give.
    #[test]
    fn dogs_shy_from_danger() {
        replay_seeds("dogs_shy_from_danger", Arrival::Recorded, &[1, 3]);
    }

    /// Seed 2 of `dogs_shy_from_danger`: a dog's `PARROT_AT_DANGER` barks.
    #[test]
    #[ignore = "#54: a hand-written special's sound (mon_dog's PARROT_AT_DANGER, BARK!, monattack.cpp:5150 parrot_common) isn't in Rust's Observables: the HandWrittenSpecials seam answers no sounds"]
    fn dogs_shy_from_danger_a_dog_barks() {
        replay_seeds("dogs_shy_from_danger", Arrival::Recorded, &[2]);
    }

    /// Zombies held by a grab walk toward the player: one with its grabber
    /// next to it breaks free on `dice(6, 3)` against the grab and
    /// `one_in(4)`, and the grabber loses `grabbing`; one with no grabber
    /// next to it is let go at once.
    #[test]
    fn zombies_break_grabs() {
        replay_layout("zombies_break_grabs", Arrival::Recorded);
    }

    /// Zombies held fast walk toward the player, each struggling as it
    /// tries to move: against its bonds (`rng(0, 900)` against its
    /// strength), to stand up (`rng(0, 40)`), against a web by its
    /// intensity, against rubble (`x_in_y` against 100), and out of a pit
    /// (`rng(0, 40)` against its strength, 9: seed 2 rolls 9 and stays).
    #[test]
    fn zombies_held_fast() {
        replay_layout("zombies_held_fast", Arrival::Recorded);
    }

    /// Twelve zombie brutes tied up struggle against their bonds,
    /// `rng(0, 900)` against one and a half times their strength (48):
    /// rolls between 34 and 48, and one of exactly 48, which frees.
    #[test]
    fn zombies_tied_up() {
        replay_layout("zombies_tied_up", Arrival::Recorded);
    }

    /// Tied sewer snakes and small blobs slip their bonds on their first
    /// move with no struggle, having a snake's or a blob's body; two tied
    /// zombie brutes beside them still struggle, `rng(0, 900)` (seed 3's
    /// stay tied).
    #[test]
    fn snakes_and_blobs_tied_up() {
        replay_layout("snakes_and_blobs_tied_up", Arrival::Recorded);
    }

    /// Two zombies held hard (intensity 12), each between two grabbers
    /// (left and right, above and below), pull `dice(6, 3)` against the
    /// grab (12 holds, as BN's `<` has it) and break free on `one_in(4)`,
    /// the first grabber in BN's order letting go.
    /// In seed 1, at turn 43203, a grabber moving onto the zombie that just
    /// broke free of it doesn't push it: the zombie was held this turn.
    #[test]
    fn zombies_slip_grabs() {
        replay_layout("zombies_slip_grabs", Arrival::Recorded);
    }

    /// A beaver and a muskrat, which swim, flee the player across deep water.
    #[test]
    fn swimmers_by_deep_water() {
        replay_layout("swimmers_by_deep_water", Arrival::Recorded);
    }

    /// A giant cockroach, which shies from fire only, refuses a line of fire;
    /// an ant, which climbs, walks into a line of pits.
    #[test]
    fn insects_by_fire_and_pits() {
        replay_layout("insects_by_fire_and_pits", Arrival::Recorded);
    }

    /// Animals flee the player past dangers: a rabbit, which is tiny, over
    /// wreckage; a deer, not hostile, refusing sharp edges; a rabbit refusing
    /// electricity.
    #[test]
    fn animals_flee_past_dangers() {
        replay_layout("animals_flee_past_dangers", Arrival::Recorded);
    }

    /// A mothman, which flies, crosses acid, which can't harm it.
    #[test]
    fn mothman_flies_over_acid() {
        replay_layout("mothman_flies_over_acid", Arrival::Recorded);
    }

    /// Tough zombies and a biter cross rubble and wreckage: the sharp and
    /// rough harm lands only above their cut armour.
    #[test]
    fn tough_zombies_cross_rubble() {
        replay_layout("tough_zombies_cross_rubble", Arrival::Recorded);
    }

    /// Grabbed zombies ringed by bear traps: let go, a zombie steps into a
    /// bear trap, which cuts it, in the turn its grab let go.
    #[test]
    fn grabbed_zombies_by_bear_traps() {
        replay_layout("grabbed_zombies_by_bear_traps", Arrival::Recorded);
    }

    /// Zombies held lightly between two grabbers break free, and only the
    /// first grabber found, in BN's order, lets go.
    #[test]
    fn zombies_slip_light_grabs() {
        replay_layout("zombies_slip_light_grabs", Arrival::Recorded);
    }

    /// A feral corporate wanders on caltrops: each Harm lands against its
    /// armour, an explicit acid armour of 0 beside its cut armour.
    #[test]
    fn feral_corpo_on_caltrops() {
        replay_layout("feral_corpo_on_caltrops", Arrival::Recorded);
    }

    /// Giant worms dig toward a bang: through dirt; not onto pavement; under
    /// a chain-link fence.
    #[test]
    #[ignore = "#40 escalation (test-writer r3): every seed, unit `turn 43200 tile (2176,2156,0) act iteration 0`, the first worm steps in BN (its footsteps, rng(0,3) at mtype.cpp:261) where Rust draws one_in(10) first; and a digger's step turns diggable ground into a dirt mound on one_in(size factor) (monster::move_to, monmove.cpp:2580-2604), a Reality bubble write no Port has"]
    fn worms_dig_about() {
        replay_layout("worms_dig_about", Arrival::Recorded);
    }

    /// A mutant carp comes as near the player as its pond lets it and never
    /// leaves the water.
    #[test]
    #[ignore = "#48 (ADR 0007, known gap): every seed, the carp's stumble in deep water (t_water_dp goes down) counts the tile below (monster::stumble, monmove.cpp:2810-2813, BN draws rng(0,8) where the harness's one level gives rng(0,7)): seeds 1 and 2 at unit `turn 43201 tile (2169,2166,0) act iteration 0`, seed 3 at unit `turn 43200 tile (2171,2166,0) act iteration 2`"]
    fn carp_stays_in_its_pond() {
        replay_layout("carp_stays_in_its_pond", Arrival::Recorded);
    }

    /// A mutant carp in a shallow pond comes as near the player as the water
    /// lets it and never steps onto the dirt.
    #[test]
    fn carp_stays_in_its_shallows() {
        replay_layout("carp_stays_in_its_shallows", Arrival::Recorded);
    }

    /// A mutant carp in deep salt water, which has no way down, never leaves
    /// the water.
    #[test]
    fn carp_stays_in_salt_water() {
        replay_layout("carp_stays_in_salt_water", Arrival::Recorded);
    }

    /// A zombie in shallow water bashes a window with its whole strength.
    #[test]
    fn zombie_bashes_from_shallow_water() {
        replay_layout("zombie_bashes_from_shallow_water", Arrival::Recorded);
    }

    /// A giant wasp and a giant mosquito, which fly, cross deep water.
    #[test]
    #[ignore = "#48 (ADR 0007, known gap): every seed, a flying insect's stumble counts the tiles above and below (monster::stumble, BN draws rng(0,8) where the harness's one level gives rng(0,7)): seed 1 at turn 43202, seeds 2 and 3 at turn 43201"]
    fn insects_fly_over_deep_water() {
        replay_layout("insects_fly_over_deep_water", Arrival::Recorded);
    }

    /// A zombie master steps into fungal haze and onto bedrolls, and stops
    /// short of acid.
    #[test]
    fn master_crosses_rows_of_dangers() {
        replay_layout("master_crosses_rows_of_dangers", Arrival::Recorded);
    }

    /// A zombie walking through cardboard boxes can't see far while in one.
    #[test]
    fn zombie_walks_through_boxes() {
        replay_layout("zombie_walks_through_boxes", Arrival::Recorded);
    }

    /// Grabbed zombies with no grabber next to them choose to bash the weak
    /// thing on their way, are let go before they act, and bash only on
    /// `one_in(3)`: a flower on flat dirt only on `one_in(50)` besides,
    /// underbrush at once; a friend on the way is never bashed.
    #[test]
    fn grabbed_zombies_by_flowers() {
        replay_layout("grabbed_zombies_by_flowers", Arrival::Recorded);
    }

    /// A grabbed zombie with another zombie beside it that isn't grabbing
    /// it: with no grabber next to it, the grab lets go. In seed 2 the other
    /// zombie moves onto it in its first turn and doesn't push it: it was
    /// held that turn.
    #[test]
    fn grabbed_zombie_beside_another() {
        replay_layout("grabbed_zombie_beside_another", Arrival::Recorded);
    }

    /// A dog the player holds in a grab flees a zombie: it asks whether the
    /// player next to it holds it (Characters), breaks free, and takes the
    /// player's `grabbing` off through Combat.
    #[test]
    fn dog_breaks_players_grab() {
        replay_layout("dog_breaks_players_grab", Arrival::Recorded);
    }

    /// A feral maid (`CAN_OPEN_DOORS`) walled in hears the player's shouts,
    /// walks to the closed door and opens it, the door's tile then open
    /// ground for her to walk out. In seeds 1 and 2 she steps onto the
    /// door's tile in the turn she opens it: the door's swish and her
    /// footsteps there come from the same tile at the same volume, and she
    /// ignores only her own faction's footsteps.
    #[test]
    fn feral_opens_door() {
        replay_layout("feral_opens_door", Arrival::Recorded);
    }

    /// By day three zombies walled in see the player through a window: the
    /// one at it weighs the window with its group's bash strength and
    /// bashes it through the Reality bubble, and once it breaks they walk
    /// out through the frame.
    #[test]
    fn zombies_bash_a_window() {
        replay_layout("zombies_bash_a_window", Arrival::Recorded);
    }

    /// By day zombies lined up on a slant behind a window in a room's
    /// corner weigh the window and the walls by it with their group's
    /// strength along slanting lines (BN's Bresenham line), and bash.
    #[test]
    fn zombies_bash_on_a_slant() {
        replay_layout("zombies_bash_on_a_slant", Arrival::Recorded);
    }

    /// By day a zombie miner (`GROUP_BASH`, it can go under) standing in
    /// deep water sees the player through a window and bashes it with half
    /// its strength (BN's `map::bash` reads strength 4 of its 9).
    #[test]
    fn miner_bashes_from_deep_water() {
        replay_layout("miner_bashes_from_deep_water", Arrival::Recorded);
    }

    /// The same three in a line behind a window, a zombie child (no
    /// `GROUP_BASH`) in the middle: it breaks the line, so the zombie at
    /// the window bashes with its own strength only (BN's 9, where three
    /// zombies give 16).
    #[test]
    fn zombies_bash_past_a_child() {
        replay_layout("zombies_bash_past_a_child", Arrival::Recorded);
    }

    /// By day a scorched zombie child (`CLIMBS`) penned by a chain-link
    /// fence sees the player and doesn't climb out: the fence holds up the
    /// tile above it, so the climb is turned down.
    #[test]
    fn zombie_child_climbs_fence() {
        replay_layout("zombie_child_climbs_fence", Arrival::Recorded);
    }

    /// By day a dog fleeing a zombie won't step into deep water (it can't
    /// swim, fly or go under).
    #[test]
    fn dogs_by_deep_water() {
        replay_layout("dogs_by_deep_water", Arrival::Recorded);
    }

    /// By day a zombie master (`PATH_AVOID_DANGER_2`, `NO_BREATHE`)
    /// walks toward the player past columns of dangers across its way: it
    /// refuses acid, fire, electricity, lava and a trap it sees, and steps
    /// into the gases it is immune to (toxic gas, fungal haze, fungicidal
    /// and insecticidal gas). A refused tile is a step it doesn't weigh.
    #[test]
    fn master_weighs_dangers() {
        replay_layout("master_weighs_dangers", Arrival::Recorded);
    }

    /// A zombie (`NO_BREATHE`, it can go under) standing in deep water
    /// stumbles about. Seeds 1 and 2: in seed 3 the tile below is among its
    /// stumbles.
    #[test]
    fn zombie_stumbles_in_deep_water() {
        replay_seeds("zombie_stumbles_in_deep_water", Arrival::Recorded, &[1, 2]);
    }

    /// Seed 3 of `zombie_stumbles_in_deep_water`: BN's stumble counts the
    /// tile below among its choices. The harness lays out one level, so
    /// this and the other rules that need a second level (drowning,
    /// climbing over an obstacle, an enemy on the level above making a wall
    /// worth bashing) are known gaps (ADR 0007's Consequences).
    #[test]
    #[ignore = "#48 (ADR 0007, known gap): seed 3, turn 3600, BN's stumble in deep water counts the tile below (monmove.cpp:2811), drawing rng(0,8); the harness answers one level, so Rust draws rng(0,7)"]
    fn zombie_stumbles_down_in_deep_water() {
        replay_seeds("zombie_stumbles_in_deep_water", Arrival::Recorded, &[3]);
    }

    /// The clock jumps from night to day: a blank (`SUNDEATH`) in the open
    /// burns for 100 in its lifecycle and dies; one under a roof walks
    /// toward a shout but won't step into the sun.
    #[test]
    fn blanks_shun_the_sun() {
        replay_layout("blanks_shun_the_sun", Arrival::Recorded);
    }

    /// A zombie child next to the player scratches it: the scratch names
    /// its body parts, so the child picks the part hit by weight from one
    /// `rng_bits` draw, and Combat's Harm lands on that part.
    #[test]
    fn zombie_child_scratches() {
        replay_layout("zombie_child_scratches", Arrival::Recorded);
    }

    /// A giant wolf spider next to the player: a bite that cuts or stabs
    /// poisons the player (VENOM).
    #[test]
    fn spider_bites_player() {
        replay_layout("spider_bites_player", Arrival::Recorded);
    }

    /// A mink (`HIT_AND_RUN`) runs up to the player by day and bites it:
    /// each attack gives it `run`, and while it runs it shows as fleeing
    /// and plans away from the player, as on the turn `run` wears off;
    /// then it comes back.
    #[test]
    fn mink_hits_and_runs() {
        replay_layout("mink_hits_and_runs", Arrival::Recorded);
    }

    /// At night, zombies 3 or 4 tiles from the player: the blind one and
    /// the one with poor sight (`no_sight`, fenced in so it never moves and
    /// loses it) see nothing farther than one tile and never look at the
    /// player, while a control without either walks up.
    #[test]
    fn blind_zombies() {
        replay_layout("blind_zombies", Arrival::Recorded);
    }

    /// At night a zombie with poor sight (`no_sight`) hears the player
    /// shout and walks toward it: stepping off its tile onto terrain that
    /// doesn't limit sight takes `no_sight` away, so on its next turn it
    /// sees the player and chases. Seeds 1 and 2 only: seed 3 shows
    /// ADR 0007's divergence "The sight-range cache".
    #[test]
    fn zombie_walks_off_poor_sight() {
        replay_seeds("zombie_walks_off_poor_sight", Arrival::Recorded, &[1, 2]);
    }

    /// Seed 3 of `zombie_walks_off_poor_sight`: the zombie stumbles off
    /// its tile in the first turn and hears the shout on the next, while
    /// BN's sight range cached for that turn is still 1.
    #[test]
    #[ignore = "ADR 0007 divergence \"The sight-range cache\": seed 3, turn 3601, BN's sight range cached while hearing (creature.cpp:463-479, sounds.cpp:2267) is still 1, so BN never reads the light; the port reads it"]
    fn zombie_walks_off_poor_sight_cached_while_hearing() {
        replay_seeds("zombie_walks_off_poor_sight", Arrival::Recorded, &[3]);
    }

    /// A rabbit and a cat, scared of sound, hear a loud bang (the cat with
    /// its good hearing) and wander away from it.
    #[test]
    fn small_animals_hear_a_bang() {
        replay_layout("small_animals_hear_a_bang", Arrival::Recorded);
    }

    /// A zombie walled in behind a closed door hears the player's shouts
    /// (alert, 90 dB, no monster's: at the edge of what a horde monster
    /// heeds) through the walls, and wanders toward them.
    #[test]
    fn zombie_behind_door() {
        replay_layout("zombie_behind_door", Arrival::Recorded);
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
    /// attitude follows their mood.
    #[test]
    fn dog_sees_dog_die() {
        replay_layout("dog_sees_dog_die", Arrival::Recorded);
    }

    /// A burning dog dying as it is placed, 3 tiles from a zombie, far from
    /// the player: the zombie isn't of the dog's faction, so BN never asks
    /// whether it sees the death, and its mood doesn't change.
    #[test]
    fn zombie_sees_dog_die() {
        replay_layout("zombie_sees_dog_die", Arrival::Recorded);
    }

    /// A light turret by day, 5 tiles from the player (#42): its gun attack
    /// targets the player first (its targeting sound, `targeted` on itself,
    /// the targeting cost), then, its cooldown over, checks its ammunition
    /// and fires its AUTO mode through Combat.
    #[test]
    fn turret_targets_player() {
        replay_layout("turret_targets_player", Arrival::Recorded);
    }

    /// A riot control platform by day fires its six rounds of starting
    /// ammunition at the player, each shot taking a round off what it
    /// carries, then makes its no-ammunition sound each time it tries.
    #[test]
    fn riot_turret_runs_dry() {
        replay_layout("riot_turret_runs_dry", Arrival::Recorded);
    }

    /// A light turret by day with a zombie 6 tiles off and the player out of
    /// sight: it targets the zombie first, then fires at it. Its burst makes
    /// the zombie bleed and takes its hit points off round by round; the
    /// round that kills it kills it inside the turret's act, and the zombie
    /// still reacts to that hit.
    #[test]
    fn turret_shoots_zombie() {
        replay_layout("turret_shoots_zombie", Arrival::Recorded);
    }

    /// A light turret by day shoots a static zombie, whose defence
    /// (ZAPBACK) a hit sets off at a chance of 100: the zombie reacts to
    /// every round that hits it and rolls for its defence, but a round's
    /// hit never sets the defence off from the zombie's reaction.
    #[test]
    fn turret_shoots_static_zombie() {
        replay_layout("turret_shoots_static_zombie", Arrival::Recorded);
    }

    /// A laser turret next to the player at night: its gun needs the sun,
    /// so each try only draws for the failure message.
    #[test]
    fn laser_turret_needs_the_sun() {
        replay_layout("laser_turret_needs_the_sun", Arrival::Recorded);
    }

    /// A laser turret 3 tiles from the player by day, in the sun: it
    /// targets the player, then fires.
    #[test]
    fn laser_turret_by_day() {
        replay_layout("laser_turret_by_day", Arrival::Recorded);
    }

    /// A zougar 6 tiles from the player at night leaps to one of the tiles
    /// nearest the player it sees and can reach, picked by `random_entry`,
    /// then takes the step it had planned from its old tile.
    #[test]
    fn zougar_leaps() {
        replay_layout("zougar_leaps", Arrival::Recorded);
    }

    /// A zougar leaps with walls across the lines to some of its landing
    /// tiles: a line through a wall (the Reality bubble's clear path) rules
    /// the tile out.
    #[test]
    fn zougar_leaps_around_walls() {
        replay_layout("zougar_leaps_around_walls", Arrival::Recorded);
    }

    /// A zougar leaps with deep water around the player: a zombie doesn't
    /// breathe, so it lands in the water.
    #[test]
    fn zougar_leaps_by_deep_water() {
        replay_layout("zougar_leaps_by_deep_water", Arrival::Recorded);
    }

    /// A cougar leaps at the player across deep water: it won't land where
    /// it could drown, so it picks among the dry tiles nearest the player,
    /// then scratches.
    #[test]
    fn cougar_leaps_by_deep_water() {
        replay_layout("cougar_leaps_by_deep_water", Arrival::Recorded);
    }

    /// Ichor stalkers boxed in glass by day, 2, 3, 7 and 10 tiles from the
    /// player: only those 3 to 7 tiles off weigh their leap, looking at
    /// every landing tile, each line blocked by the glass.
    #[test]
    fn ichor_stalkers_weigh_a_leap() {
        replay_layout("ichor_stalkers_weigh_a_leap", Arrival::Recorded);
    }

    /// A winged brute at night: its leap reaches farther than it sees in
    /// the dark, so it looks only at the landing tiles within its sight.
    #[test]
    fn winged_brute_leaps_at_night() {
        replay_layout("winged_brute_leaps_at_night", Arrival::Recorded);
    }

    /// A feral human (a monster with a weapon) throws a rock at the player:
    /// a gun attack that loads the ammunition it names, as much as its gun
    /// holds.
    #[test]
    fn feral_human_throws_rocks() {
        replay_seeds("feral_human_throws_rocks", Arrival::Recorded, &[1, 2]);
    }

    /// Seed 3 of the feral human: on turn 1 its speech, a hand-written
    /// special, makes a sound (`mattack` through `parrot_common`), which the
    /// special's seam doesn't answer, so Rust's Observables lack it (#54).
    #[test]
    #[ignore = "#54: a sound made inside a hand-written special (the feral human's speech, monattack.cpp:5119 parrot_common) isn't in Rust's Observables: the seam answers no sounds"]
    fn feral_human_speaks_inside_its_special() {
        replay_seeds("feral_human_throws_rocks", Arrival::Recorded, &[3]);
    }

    /// A SWAT zombie boss throws its one tear gas grenade at the player
    /// without targeting it first, then has none left.
    #[test]
    fn swat_boss_throws_teargas() {
        replay_layout("swat_boss_throws_teargas", Arrival::Recorded);
    }

    /// Winged brutes 2 tiles from the player leap onto the tile next to
    /// them nearest the player, 1 tile away, the least a leap goes.
    #[test]
    fn winged_brutes_leap_close() {
        replay_layout("winged_brutes_leap_close", Arrival::Recorded);
    }

    /// Zombie dogs bite a downed, walled-in dog: the bite lands on a monster
    /// that isn't grabbed, so it never infects. In seed 3 the dog flees along
    /// the route Pathfinding answers (turn 3601).
    #[test]
    fn zombie_dogs_bite_dog() {
        replay_layout("zombie_dogs_bite_dog", Arrival::Recorded);
    }

    /// Zombie children next to the player, stunned, downed and webbed: their
    /// scratch does nothing until they can act.
    #[test]
    fn zombie_children_cannot_act() {
        replay_layout("zombie_children_cannot_act", Arrival::Recorded);
    }

    /// A stunned zougar can't act, so it doesn't leap while stunned.
    #[test]
    fn stunned_zougar_does_not_leap() {
        replay_layout("stunned_zougar_does_not_leap", Arrival::Recorded);
    }

    /// A giant jumping spider near the player at night: its leap needs no
    /// target.
    #[test]
    fn jumping_spider_leaps() {
        replay_layout("jumping_spider_leaps", Arrival::Recorded);
    }

    /// A SWAT zombie next to the player: its slam names Content's `slam` by
    /// id, which reloads over the definition (the multipliers back to their
    /// defaults).
    #[test]
    fn swat_zombie_slams() {
        replay_layout("swat_zombie_slams", Arrival::Recorded);
    }

    /// A zombie surgeon next to the player: its scratch makes the part it
    /// hit bleed, and its inject poisons the torso.
    #[test]
    fn surgeon_cuts_player() {
        replay_layout("surgeon_cuts_player", Arrival::Recorded);
    }

    /// A giant centipede next to the player: its bite's venom goes on the
    /// part it hit.
    #[test]
    #[ignore = "#52: every seed, the centipede's GRAB holds the player before it bites, so BN's bite draws one_in(no_infection_chance - dealt) at mattack_actors.cpp:486 (bite_actor::on_damage on a grabbed character); Rust's bite asks nothing about a character's grab. The venom on the part hit replays up to there"]
    fn centipede_bites_player() {
        replay_layout("centipede_bites_player", Arrival::Recorded);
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
        fn rng_bits(&mut self) -> u32 {
            self.replay.rng_bits()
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
            drive(&case, &snapshots, Arrival::Recorded, &mut dice);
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
