use std::collections::BTreeMap;

use dice::Dice;
use thread_pool::ThreadPool;

use crate::horde::Horde;
use crate::monster::Monster;
use crate::observables::{
    Death, EffectIntensity, HordeObservable, MonsterMessage, MonsterObservable, Observables, Sound,
};
use crate::phases::{self, TurnOutput};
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

    /// One turn over the Reality bubble (ADR 0007): the monsters left dead
    /// from before die for good, then the lifecycle of every monster (its
    /// effects, regenerating, the fields on its tile), then the **Plan** of
    /// every living monster from one snapshot, run on `pool`, then each
    /// living monster in Arrival order applies its plan, decides and acts
    /// until it has no moves left or is dead; then the monsters that died
    /// in the turn die for good. Dying drops a monster's death drops, sets
    /// off its death effects and runs Scripting's death hook.
    pub fn take_turn<Pool: ThreadPool>(
        &mut self,
        turn: Turns,
        neighbours: &mut Neighbours<'_>,
        pool: &Pool,
        dice: &mut dyn Dice,
    ) {
        self.deaths.clear();
        self.messages.clear();
        self.sounds.clear();
        phases::take_turn(
            &mut self.in_bubble,
            turn,
            neighbours,
            pool,
            TurnOutput {
                sounds: &mut self.sounds,
                deaths: &mut self.deaths,
            },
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

    /// The monsters hear `sound`, before the turn.
    pub fn hear_sound(&mut self, sound: &Sound, dice: &mut dyn Dice) {
        rules::hear_sound(&mut self.in_bubble, sound, dice);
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
            .filter(|effect| monster.shows(effect))
            .map(|effect| EffectIntensity {
                effect: effect.effect.clone(),
                intensity: effect.intensity,
            })
            .collect(),
        attitude: rules::attitude(monster, neighbours),
    }
}
