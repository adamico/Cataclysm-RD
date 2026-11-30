use dice::Dice;
use thread_pool::ThreadPool;

use crate::content::FactionId;
use crate::creature::Creature;
use crate::hearing::{HeardSound, Hearing, SoundMaker};
use crate::horde::Horde;
use crate::horde_rules::{self, HordeStore, HordeWorld, TakenBack};
use crate::monster::Monster;
use crate::monster_group::MonsterGroups;
use crate::monster_type::MonsterTypes;
use crate::observables::{
    Death, EffectIntensity, HordeObservable, MonsterMessage, MonsterObservable, Observables, Sound,
};
use crate::phases::{self, TurnOutput};
use crate::ports::{Neighbours, RealityBubble, Scripting, WorldGeneration};
use crate::position::{SubmapPosition, Tile, Turns};
use crate::quirks;
use crate::reproduction::SpawnPoints;
use crate::rules;
use crate::spawning::{self, MonsterStore, SpawnContent};

/// **Monsters**: every monster in the Reality bubble, in **Arrival order**,
/// the monsters taken back out of it, and every **Horde**, by overmap position.
///
/// This is what the **Turn loop** drives. Each call that draws takes the dice
/// and starts a replay unit before each unit's draws.
#[derive(Clone, Debug, Default)]
pub struct Monsters {
    in_bubble: Vec<Monster>,
    taken_back: TakenBack,
    hordes: HordeStore,
    spawn_points: SpawnPoints,
    rejoining: bool,
    deaths: Vec<Death>,
    messages: Vec<MonsterMessage>,
    sounds: Vec<Sound>,
    sound_makers: Vec<FactionId>,
    heard: Vec<HeardSound>,
}

impl Monsters {
    /// Monsters with BN's `WANDER_SPAWNS` world option on: as the Hordes
    /// move, zombies taken back out of the Reality bubble join them.
    #[must_use]
    pub fn rejoining_hordes(mut self) -> Self {
        self.rejoining = true;
        self
    }

    /// A monster is placed in the Reality bubble, last in Arrival order,
    /// and Scripting's spawn hooks run for it.
    pub fn arrive(&mut self, monster: Monster, scripting: &mut dyn Scripting) {
        scripting.monster_spawned(monster.tile);
        self.in_bubble.push(monster);
    }

    /// World generation hands over a new Horde, or a group that is not one;
    /// it comes after the groups already at its position.
    pub fn add_horde(&mut self, horde: Horde) {
        self.hordes.entry(horde.position).or_default().push(horde);
    }

    /// One turn over the Reality bubble (ADR 0007): first every monster, in
    /// Arrival order, hears the sounds pushed in since the last turn, each
    /// hearing a replay unit `turn T tile (x,y,z) hear sound N` of its tile
    /// when the last turn began and the sound's place among them; then the
    /// monsters left dead from before die for good, then the lifecycle of
    /// every monster (its effects, regenerating, the fields on its tile and,
    /// on the turn a day begins, the daily step: a monster that breeds draws
    /// whether it is a female, and each time it was due to breed since, in
    /// its mating season, a female has a litter, surely the first time, then
    /// one in three, one in five, and so on; a litter of newborns waits on
    /// her tile for the next spawn into her submap, and an egg layer lays her
    /// clutch on her tile through Items), then the **Plan** of every living
    /// monster from one snapshot, run on `pool`, then each living monster in
    /// Arrival order applies its plan, decides and acts until it has no
    /// moves left or is dead; then the monsters that died in the turn die
    /// for good. Dying drops a monster's death drops, sets off its death
    /// effects and runs Scripting's death hook.
    pub fn take_turn<Pool: ThreadPool>(
        &mut self,
        turn: Turns,
        neighbours: &mut Neighbours<'_>,
        pool: &Pool,
        dice: &mut dyn Dice,
    ) {
        Hearing {
            turn,
            heard: &self.heard,
            made: &self.sounds,
            makers: &self.sound_makers,
        }
        .hear(&mut self.in_bubble, neighbours.reality_bubble, dice);
        self.heard.clear();
        self.deaths.clear();
        self.messages.clear();
        self.sounds.clear();
        self.sound_makers.clear();
        phases::take_turn(
            &mut self.in_bubble,
            turn,
            neighbours,
            pool,
            TurnOutput {
                sounds: &mut self.sounds,
                makers: &mut self.sound_makers,
                deaths: &mut self.deaths,
                spawn_points: &mut self.spawn_points,
            },
            dice,
        );
    }

    /// Moves the Hordes near the `player`, as every 2.5 minutes of game time
    /// (ADR 0007): overmap by overmap, the nearest first, and on each by
    /// position and then in the order they came. Each Horde's move is one
    /// replay unit. A Horde loses a little interest each move; once it
    /// reaches its target or loses interest, its behaviour script may choose
    /// another, or else it wanders: toward the nearest city for a `city`
    /// Horde, or anywhere close. It then steps a submap toward its target
    /// when a roll on its interest and its group's average speed passes,
    /// less often on a forest or a river. A Horde whose roll passes comes
    /// last at its position, after the whole overmap has moved. Groups that
    /// are not Hordes, and nemesis Hordes, stay. A Horde that has spawned
    /// all its monsters is gone after the move.
    ///
    /// With [`Monsters::rejoining_hordes`], after each overmap's Hordes move,
    /// the zombies taken back out of the Reality bubble on its ground level,
    /// in an Arbitrary order, join the largest zombie Horde holding monsters
    /// at their submap, or start one there, if they will: each monster is
    /// drawn, once, how much it is drawn to Hordes (always, large ones,
    /// outdoors, large ones outdoors, or never), outdoors as the Reality
    /// bubble answers for its tile. That is one replay unit per overmap.
    #[expect(
        clippy::too_many_arguments,
        reason = "moving the Hordes reaches World generation, the Reality bubble and Scripting, as BN's does"
    )]
    pub fn move_hordes(
        &mut self,
        turn: Turns,
        player: SubmapPosition,
        groups: &MonsterGroups,
        world_generation: &dyn WorldGeneration,
        reality_bubble: &dyn RealityBubble,
        scripting: &mut dyn Scripting,
        dice: &mut dyn Dice,
    ) {
        let mut world = HordeWorld {
            groups,
            world_generation,
            reality_bubble,
            scripting,
            rejoining: self.rejoining,
        };
        horde_rules::move_hordes(
            &mut self.hordes,
            &mut self.taken_back,
            turn,
            player,
            &mut world,
            dice,
        );
    }

    /// The Reality bubble loads `submap` on `turn`, as BN spawns into a
    /// submap: one replay unit, when anything comes in.
    ///
    /// First the monsters taken back out of it come back, in an Arbitrary
    /// order, each onto its own tile if no creature stands there and it
    /// would step there; one that can't is lost.
    ///
    /// Then each group standing there that holds monsters, in order, spawns
    /// onto the submap's free tiles: no creature on them, passable with a
    /// floor and outdoors (a uniform submap is checked by its north-west
    /// tile alone, and fails whole), out of the player's spawning sight
    /// (unless the submap is on the edge of the Reality bubble or on
    /// another level than the player's), and, for a Horde, with no vehicle
    /// the player owns. With no free tile, a group that is not a Horde is
    /// emptied, and a Horde waits. Otherwise the group's population is
    /// drawn from its monster group, entry by frequency, valid by the time
    /// since the cataclysm, each costing its entry's share of the
    /// population; the monsters come after those that joined it. Each
    /// tries up to ten free tiles, drawn and used up, to find one it would
    /// step onto; a Horde's monster wanders toward a tile drawn near the
    /// Horde's target, as long as it is far and the Horde keen. Then the
    /// group is empty, and lingers until the Hordes next move.
    ///
    /// Last, each litter of newborns waiting on the submap comes in, in the
    /// order they were born, one newborn at a time: onto its mother's tile
    /// if it is free (no creature on it, and the newborn would step
    /// there), or else onto a free tile within 3 of it on the Reality
    /// bubble, up to ten drawn, then one drawn from all the free ones; a
    /// newborn with nowhere to go is lost. Scripting's spawn hooks run for
    /// each, after its loading hooks, and a pet's newborns are pets.
    ///
    /// Every monster that comes in catches up on the time it was away (a
    /// new one, since the cataclysm): its upgrade time is drawn, its
    /// special attacks cool down, it tries to reproduce (its litters wait
    /// on its tile, and those on this submap come in last; an egg layer
    /// lays her clutches through Items), its anger
    /// calms, it regenerates, and it starts with no moves. Then
    /// Scripting's loading hooks run for it.
    pub fn spawn_into_submap(
        &mut self,
        turn: Turns,
        submap: SubmapPosition,
        types: &MonsterTypes,
        groups: &MonsterGroups,
        neighbours: &mut Neighbours<'_>,
        dice: &mut dyn Dice,
    ) {
        let mut bubble = MonsterStore {
            in_bubble: &mut self.in_bubble,
            taken_back: &mut self.taken_back,
            hordes: &mut self.hordes,
            spawn_points: &mut self.spawn_points,
        };
        let content = SpawnContent { types, groups };
        spawning::spawn_into_submap(&mut bubble, turn, submap, &content, neighbours, dice);
    }

    /// The monster on `tile` leaves the Reality bubble, and Monsters keeps
    /// it by its submap, last there, until the submap loads again or it
    /// joins a Horde. False when no living monster stands there.
    ///
    /// The monster kept is BN's copy, which forgets when it was last
    /// updated: when it comes back, it catches up on the time since the
    /// cataclysm, not since it left.
    pub fn take_back(&mut self, tile: Tile) -> bool {
        let Some(index) = self
            .in_bubble
            .iter()
            .position(|monster| monster.tile == tile && !monster.is_dead())
        else {
            return false;
        };
        let mut monster = self.in_bubble.remove(index);
        quirks::copy_forgets_last_update(&mut monster);
        self.taken_back
            .entry(tile.submap())
            .or_default()
            .push(monster);
        true
    }

    /// A sound made since the last turn, by its kind (BN's sound category,
    /// such as `movement` or `alarm`), source and volume, pushed in in the
    /// order it was made. The monsters hear the sounds at the start of the
    /// next turn ([`Monsters::take_turn`]): each hears the loudest that
    /// reaches it, as the Reality bubble says how loud it is there. A sound
    /// a monster made in the last turn is known as its, by its source and
    /// volume: footsteps its own faction ignores. Where another sound has the
    /// same source and volume, such as a door's swish on the tile a monster
    /// then steps onto, this may take the one for the other; a caller that
    /// knows who made each sound pushes it in with
    /// [`Monsters::hear_sound_from`] instead.
    pub fn hear_sound(&mut self, sound: &Sound, _dice: &mut dyn Dice) {
        self.heard.push(HeardSound {
            sound: sound.clone(),
            maker: None,
        });
    }

    /// A sound made since the last turn, as [`Monsters::hear_sound`], with
    /// what the sound itself says of who made it, as BN's does: the faction
    /// of the monster that made it, none when no monster did, and whether it
    /// is the noise of something moving (`movement`), such as footsteps or
    /// a door swinging open. A monster ignores its own faction's movement
    /// noise, and nothing else of it.
    pub fn hear_sound_from(
        &mut self,
        sound: &Sound,
        monster_faction: Option<&FactionId>,
        movement: bool,
        _dice: &mut dyn Dice,
    ) {
        self.heard.push(HeardSound {
            sound: sound.clone(),
            maker: Some(SoundMaker {
                movement,
                faction: monster_faction.cloned().unwrap_or_default(),
            }),
        });
    }

    /// A loud sound, the turn's `sound`-th, reaches the Hordes within `power`
    /// submaps of the submap `at`, in the order they move. Each Horde it
    /// reaches is one replay unit, and may take up the sound: it heads for
    /// it, or, already heading close to it, heads between the two and grows
    /// keener.
    pub fn signal_hordes(
        &mut self,
        turn: Turns,
        sound: usize,
        at: SubmapPosition,
        power: i32,
        dice: &mut dyn Dice,
    ) {
        horde_rules::signal_hordes(&mut self.hordes, turn, sound, at, power, dice);
    }

    /// The Hordes' part of the step taken once a day, before the Hordes
    /// move: on every overmap near the `player`, each dying group keeps four
    /// fifths of its population, rounded down, and every group left holding
    /// no monsters is gone. It draws nothing.
    ///
    /// The monsters' part is in their lifecycle, on the turn a day begins
    /// ([`Monsters::take_turn`]).
    pub fn daily_step(&mut self, player: SubmapPosition) {
        horde_rules::shrink_dying_groups(&mut self.hordes, player);
    }

    /// Monsters' Observables, now. Each monster's attitude to the player is
    /// worked out from its neighbours as it is read.
    pub fn observables(&self, neighbours: &Neighbours<'_>) -> Observables {
        Observables {
            monsters: self
                .in_bubble
                .iter()
                .filter(|monster| !monster.is_dead())
                .map(|monster| observable_of(monster, neighbours))
                .collect(),
            hordes: self
                .hordes
                .values()
                .flatten()
                .map(|horde| HordeObservable {
                    position: horde.position,
                    population: horde.population,
                })
                .collect(),
            deaths: self.deaths.clone(),
            messages: self.messages.clone(),
            sounds: self.sounds.clone(),
        }
    }
}

fn observable_of(monster: &Monster, neighbours: &Neighbours<'_>) -> MonsterObservable {
    MonsterObservable {
        monster_type: monster.kind.clone(),
        tile: monster.tile,
        facing: monster.facing,
        hit_points: monster.hit_points,
        effects: monster
            .effects
            .iter()
            .chain(&monster.removed_effects)
            .filter(|effect| monster.shows(effect))
            .map(|effect| EffectIntensity {
                effect: effect.effect.clone(),
                intensity: effect.intensity,
            })
            .collect(),
        attitude: neighbours
            .scripting
            .attitude(
                monster.tile,
                Some(Creature::Character(neighbours.characters.player())),
            )
            .unwrap_or_else(|| rules::attitude_to_the_player(monster)),
    }
}
