use std::fmt;

use dice::Dice;

use crate::content::FactionId;
use crate::faction::FactionAttitude;
use crate::monster::Monster;
use crate::observables::Sound;
use crate::ports::RealityBubble;
use crate::position::{Tile, Turns};

const HEARS: &str = "HEARS";
const GOOD_HEARING: &str = "GOODHEARING";
const DEAF: &str = "deaf";
const SOUND: &str = "SOUND";
const PLAYER_CLOSE: &str = "PLAYER_CLOSE";
const CATEGORIES: [&str; 12] = [
    "background",
    "weather",
    "music",
    "movement",
    "speech",
    "electronic_speech",
    "activity",
    "destructive_activity",
    "alarm",
    "combat",
    "alert",
    "order",
];
const MOVEMENT: usize = 3;
const IGNORED_UP_TO: usize = 1;
const DESTRUCTIVE_ACTIVITY: usize = 7;
const ALARM: usize = 8;
const COMBAT: usize = 9;
const LOUD_FROM_ITS_OWN: i32 = 90;
const LEAST_THRESHOLD: i32 = 1000;
const THRESHOLD_BELOW_AMBIENT: i32 = 1000;
const GOOD_THRESHOLD_BELOW_AMBIENT: i32 = 2000;
const UNHEARD_BELOW_AMBIENT: i32 = -3000;
const PER_HUNDREDTH_DECIBEL: f64 = 0.001;
const FOLLOWED_TURNS: f64 = 4.0;
const GOOD_FOLLOWED_TURNS: f64 = 16.0;
const REINFORCED_TURNS: i32 = 30;
const FOLLOWING_ANGER: i32 = 10;

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) struct HearUnit {
    pub(crate) turn: Turns,
    pub(crate) tile: Tile,
    pub(crate) sound: usize,
}

impl fmt::Display for HearUnit {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "turn {} tile ({},{},{}) hear sound {}",
            self.turn, self.tile.x, self.tile.y, self.tile.z, self.sound
        )
    }
}

#[derive(Clone, Debug)]
pub(crate) struct SoundMaker {
    pub(crate) movement: bool,
    pub(crate) faction: FactionId,
}

#[derive(Clone, Debug)]
pub(crate) struct HeardSound {
    pub(crate) sound: Sound,
    pub(crate) maker: Option<SoundMaker>,
}

struct TurnSound<'turn> {
    sound: &'turn Sound,
    category: usize,
    movement: bool,
    faction: FactionId,
}

fn category_of(sound: &Sound) -> usize {
    CATEGORIES
        .iter()
        .position(|name| *name == sound.kind)
        .unwrap_or(0)
}

fn turn_sounds<'turn>(
    heard: &'turn [HeardSound],
    made: &[Sound],
    makers: &[FactionId],
) -> Vec<TurnSound<'turn>> {
    let mut unclaimed: Vec<(&Sound, &FactionId)> = made.iter().zip(makers).collect();
    heard
        .iter()
        .map(|HeardSound { sound, maker }| {
            if let Some(maker) = maker {
                return TurnSound {
                    sound,
                    category: category_of(sound),
                    movement: maker.movement,
                    faction: maker.faction.clone(),
                };
            }
            let maker = unclaimed
                .iter()
                .position(|(made, _)| made.source == sound.source && made.volume == sound.volume)
                .map(|found| unclaimed.remove(found).1.clone());
            match maker {
                Some(faction) => TurnSound {
                    sound,
                    category: MOVEMENT,
                    movement: true,
                    faction,
                },
                None => TurnSound {
                    sound,
                    category: category_of(sound),
                    movement: false,
                    faction: FactionId::default(),
                },
            }
        })
        .collect()
}

#[expect(
    clippy::struct_excessive_bools,
    reason = "BN's sound filter: what a listener fears, what angers it, whose side it is on"
)]
struct Listener {
    faction: FactionId,
    fears_sounds: bool,
    angered_by_sounds: bool,
    fears_enemy_sounds: bool,
    player_ally: bool,
    horde: bool,
    good_hearing: bool,
}

impl Listener {
    fn of(monster: &Monster) -> Self {
        let fears_sounds = monster.facts.has_fear_trigger(SOUND);
        let angered_by_sounds = monster.facts.has_anger_trigger(SOUND);
        let fears_enemy_sounds = fears_sounds && monster.facts.has_fear_trigger(PLAYER_CLOSE);
        let player_ally = monster.friendly != 0;
        Self {
            faction: monster.facts.faction.clone(),
            fears_sounds,
            angered_by_sounds,
            fears_enemy_sounds,
            player_ally,
            horde: !player_ally && !fears_enemy_sounds && angered_by_sounds,
            good_hearing: monster.has_flag(GOOD_HEARING),
        }
    }

    fn attends_to(&self, monster: &Monster, sound: &TurnSound<'_>) -> bool {
        if sound.category <= IGNORED_UP_TO || (self.faction == sound.faction && sound.movement) {
            return false;
        }
        let own = self.faction == sound.faction;
        let attitude = monster
            .facts
            .factions
            .attitude(&self.faction, &sound.faction);
        if self.horde {
            let friends = own
                || matches!(
                    attitude,
                    FactionAttitude::Friendly | FactionAttitude::Neutral
                );
            return !(friends && sound.category < ALARM && sound.sound.volume < LOUD_FROM_ITS_OWN);
        }
        let friends = own || attitude == FactionAttitude::Friendly;
        !((self.angered_by_sounds || self.fears_sounds)
            && friends
            && sound.category < DESTRUCTIVE_ACTIVITY)
    }

    fn threshold(&self, ambient: i32) -> i32 {
        let below = if self.good_hearing {
            GOOD_THRESHOLD_BELOW_AMBIENT
        } else {
            THRESHOLD_BELOW_AMBIENT
        };
        (ambient - below).max(LEAST_THRESHOLD)
    }
}

enum Answer {
    Ignore,
    Hear { reinforce: bool, afraid: bool },
    Weigh,
}

fn answer_of(listener: &Listener, monster: &Monster, sound: &TurnSound<'_>) -> Answer {
    if !listener.player_ally && !listener.fears_enemy_sounds {
        return Answer::Weigh;
    }
    let own = sound.faction == listener.faction;
    if listener.player_ally && own && sound.category < ALARM {
        return Answer::Ignore;
    }
    if listener.fears_enemy_sounds && own {
        return Answer::Ignore;
    }
    if listener.fears_enemy_sounds {
        let toward_me = monster
            .facts
            .factions
            .attitude(&sound.faction, &listener.faction);
        if toward_me.is_hostile() {
            return Answer::Hear {
                reinforce: false,
                afraid: true,
            };
        }
    }
    if listener.player_ally {
        let source_ally = monster
            .facts
            .factions
            .attitude(&listener.faction, &sound.faction)
            == FactionAttitude::Friendly;
        let alarming = sound.category == COMBAT || sound.category == ALARM;
        if !listener.fears_enemy_sounds && alarming {
            if source_ally {
                return Answer::Hear {
                    reinforce: true,
                    afraid: false,
                };
            }
        } else if listener.fears_sounds && source_ally {
            return Answer::Ignore;
        }
    }
    Answer::Weigh
}

pub(crate) struct Hearing<'turn> {
    pub(crate) turn: Turns,
    pub(crate) heard: &'turn [HeardSound],
    pub(crate) made: &'turn [Sound],
    pub(crate) makers: &'turn [FactionId],
}

impl Hearing<'_> {
    pub(crate) fn hear(
        &self,
        monsters: &mut [Monster],
        reality_bubble: &dyn RealityBubble,
        dice: &mut dyn Dice,
    ) {
        let sounds = turn_sounds(self.heard, self.made, self.makers);
        for monster in monsters.iter_mut() {
            let can_hear = monster.has_flag(HEARS) && !monster.has_effect(DEAF);
            if monster.is_dead() || !can_hear || !reality_bubble.is_inside(monster.tile) {
                continue;
            }
            self.listen(monster, &sounds, reality_bubble, dice);
        }
    }

    fn listen(
        &self,
        monster: &mut Monster,
        sounds: &[TurnSound<'_>],
        reality_bubble: &dyn RealityBubble,
        dice: &mut dyn Dice,
    ) {
        let listener = Listener::of(monster);
        let mut loudest: Option<(usize, i32, i32)> = None;
        for (index, sound) in sounds.iter().enumerate() {
            if !listener.attends_to(monster, sound) {
                continue;
            }
            let (heard, ambient) = reality_bubble.sound_at(sound.sound, monster.tile);
            if heard < listener.threshold(ambient) {
                continue;
            }
            match answer_of(&listener, monster, sound) {
                Answer::Ignore => {}
                Answer::Hear { reinforce, afraid } => {
                    let level = Level { heard, ambient };
                    self.hear_one(
                        monster,
                        index,
                        sound.sound,
                        level,
                        (reinforce, afraid),
                        dice,
                    );
                }
                Answer::Weigh => {
                    if loudest.is_none_or(|(_, most, _)| heard > most) {
                        loudest = Some((index, heard, ambient));
                    }
                }
            }
        }
        let Some((index, heard, ambient)) = loudest else {
            return;
        };
        if let Some(sound) = sounds.get(index) {
            let level = Level { heard, ambient };
            let afraid = listener.fears_sounds;
            self.hear_one(monster, index, sound.sound, level, (false, afraid), dice);
        }
    }

    fn hear_one(
        &self,
        monster: &mut Monster,
        index: usize,
        sound: &Sound,
        level: Level,
        (reinforce, afraid): (bool, bool),
        dice: &mut dyn Dice,
    ) {
        dice.begin_unit(&HearUnit {
            turn: self.turn,
            tile: monster.turn_start.unwrap_or(monster.tile),
            sound: index,
        });
        hear_sound(monster, sound, level, (reinforce, afraid), dice);
    }
}

#[derive(Copy, Clone)]
struct Level {
    heard: i32,
    ambient: i32,
}

fn max_error(volume: i32, good_hearing: bool) -> i32 {
    let (good, plain) = match volume {
        ..-1000 => (8, 0),
        -1000..0 => (6, 0),
        0..1000 => (5, 12),
        1000..2000 => (4, 10),
        2000..4000 => (3, 8),
        4000..8000 => (1, 4),
        _ => (0, 2),
    };
    if good_hearing { good } else { plain }
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "BN keeps the int part of a heard volume scaled to decibels"
)]
fn hear_sound(
    monster: &mut Monster,
    sound: &Sound,
    level: Level,
    (reinforce, afraid): (bool, bool),
    dice: &mut dyn Dice,
) {
    let volume = level.heard - level.ambient;
    if volume < UNHEARD_BELOW_AMBIENT {
        return;
    }
    let good_hearing = monster.has_flag(GOOD_HEARING);
    let error = max_error(volume, good_hearing);
    let target_x = sound.source.x + dice.rng(-error, error);
    let target_y = sound.source.y + dice.rng(-error, error);
    let scaled = f64::from(level.heard) * PER_HUNDREDTH_DECIBEL;
    let followed = if good_hearing {
        GOOD_FOLLOWED_TURNS
    } else {
        FOLLOWED_TURNS
    };
    let wander_turns =
        (scaled + followed).ceil() as i32 + if reinforce { REINFORCED_TURNS } else { 0 };
    let amount = scaled as i32;
    if monster.facts.has_anger_trigger(SOUND) {
        monster.anger += amount;
    }
    if monster.facts.has_fear_trigger(SOUND) {
        monster.morale -= amount;
    }
    if monster.facts.has_placate_trigger(SOUND) {
        monster.anger -= amount;
    }
    let here = monster.tile;
    if monster.morale >= 0 && monster.anger >= FOLLOWING_ANGER && !afraid {
        let to = Tile {
            x: target_x,
            y: target_y,
            z: sound.source.z,
        };
        monster.wander_to(to, wander_turns);
    } else if monster.morale < 0 || afraid {
        let away = Tile {
            x: 2 * here.x - target_x,
            y: 2 * here.y - target_y,
            z: 2 * here.z - sound.source.z,
        };
        monster.wander_to(away, wander_turns);
    }
}
