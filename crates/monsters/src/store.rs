use std::collections::BTreeMap;

use dice::Dice;
use thread_pool::ThreadPool;

use crate::content::FactionId;
use crate::creature::Creature;
use crate::hearing::Hearing;
use crate::horde::Horde;
use crate::monster::Monster;
use crate::observables::{
    Death, EffectIntensity, HordeObservable, MonsterMessage, MonsterObservable, Observables, Sound,
};
use crate::phases;
use crate::ports::{Neighbours, RealityBubble, WorldGeneration};
use crate::position::{SubmapPosition, Tile, Turns};
use crate::replay_unit::HordeUnit;
use crate::rules;

/// **Monsters**: every monster in the Reality bubble, in **Arrival order**,
/// the monsters taken back out of it, and every **Horde**, by overmap position.
///
/// This is what the **Turn loop** drives. Each call that draws takes the dice
/// and starts a replay unit before each unit's draws.
#[derive(Clone, Debug, Default)]
pub struct Monsters {
    in_bubble: Vec<Monster>,
    taken_back: BTreeMap<SubmapPosition, Vec<Monster>>,
    hordes: BTreeMap<SubmapPosition, Vec<Horde>>,
    deaths: Vec<Death>,
    messages: Vec<MonsterMessage>,
    sounds: Vec<Sound>,
    sound_makers: Vec<FactionId>,
    heard: Vec<Sound>,
}

impl Monsters {
    /// A monster enters the Reality bubble, last in Arrival order.
    pub fn arrive(&mut self, monster: Monster) {
        self.in_bubble.push(monster);
    }

    /// World generation hands over a new Horde.
    pub fn add_horde(&mut self, horde: Horde) {
        self.hordes.entry(horde.position).or_default().push(horde);
    }

    /// One turn over the Reality bubble (ADR 0007): first every monster, in
    /// Arrival order, hears the sounds pushed in since the last turn, each
    /// hearing a replay unit `turn T tile (x,y,z) hear sound N` of its tile
    /// when the last turn began and the sound's place among them; then the
    /// lifecycle of every monster, then the **Plan** of every monster from
    /// one snapshot, run on `pool`, then each monster in Arrival order
    /// applies its plan, decides and acts.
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
            (&mut self.sounds, &mut self.sound_makers),
            dice,
        );
    }

    /// Moves every Horde, as every 2.5 minutes of game time. Each Horde's
    /// move is one replay unit.
    pub fn move_hordes(
        &mut self,
        turn: Turns,
        world_generation: &dyn WorldGeneration,
        dice: &mut dyn Dice,
    ) {
        for (&position, hordes) in &mut self.hordes {
            for (index, horde) in hordes.iter_mut().enumerate() {
                dice.begin_unit(&HordeUnit {
                    turn,
                    position,
                    index,
                });
                rules::move_horde(horde, world_generation, dice);
            }
        }
    }

    /// The Reality bubble loads `submap`: monsters taken back out of it, and
    /// Hordes standing on it, come in, onto tiles no creature stands on and
    /// the player doesn't see.
    pub fn spawn_into_submap(
        &mut self,
        submap: SubmapPosition,
        neighbours: &mut Neighbours<'_>,
        dice: &mut dyn Dice,
    ) {
        rules::spawn_into_submap(
            &mut self.in_bubble,
            &mut self.taken_back,
            &mut self.hordes,
            submap,
            neighbours,
            dice,
        );
    }

    /// The monster on `tile` leaves the Reality bubble, and Monsters keeps it
    /// by its submap. False when no monster stands there.
    pub fn take_back(&mut self, tile: Tile) -> bool {
        let Some(index) = self
            .in_bubble
            .iter()
            .position(|monster| monster.tile == tile)
        else {
            return false;
        };
        let monster = self.in_bubble.remove(index);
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
    /// a monster made in the last turn is known as its: footsteps its own
    /// faction ignores.
    pub fn hear_sound(&mut self, sound: &Sound, _dice: &mut dyn Dice) {
        self.heard.push(sound.clone());
    }

    /// A loud `sound` reaches the Hordes.
    pub fn signal_hordes(&mut self, sound: &Sound, dice: &mut dyn Dice) {
        rules::signal_hordes(&mut self.hordes, sound, dice);
    }

    /// The step taken once a day: refilling, reproduction, and dying Hordes shrinking.
    pub fn daily_step(
        &mut self,
        turn: Turns,
        reality_bubble: &mut dyn RealityBubble,
        dice: &mut dyn Dice,
    ) {
        rules::daily_step(
            &mut self.in_bubble,
            &mut self.hordes,
            turn,
            reality_bubble,
            dice,
        );
    }

    /// Monsters' Observables, now. Each monster's attitude to the player is
    /// worked out from its neighbours as it is read.
    pub fn observables(&self, neighbours: &Neighbours<'_>) -> Observables {
        Observables {
            monsters: self
                .in_bubble
                .iter()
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
            .filter(|effect| monster.facts.shows_effect(&effect.effect))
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
