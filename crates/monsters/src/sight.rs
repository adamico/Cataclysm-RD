use crate::creature::Creature;
use crate::distance::distance;
use crate::monster::Monster;
use crate::ports::{Light, Perception};
use crate::position::Tile;

const SEES: &str = "SEES";
const NO_SIGHT: &str = "no_sight";
const DIGS: &str = "DIGS";
const DAYLIGHT: i32 = 100;
const DARKNESS: i32 = 0;
const SIGHT_WITHOUT_EYES: i32 = 1;
const ALWAYS_SEEN_WITHIN: i32 = 1;
const LIT_VIEW_DISTANCE: i32 = 60;
const NO_EFFECT_SIGHT: i32 = 1;

pub(crate) const TERRAIN_ONLY: i32 = -1;

pub(crate) fn sight_range(monster: &Monster, light_level: i32) -> i32 {
    if !monster.has_flag(SEES) {
        return SIGHT_WITHOUT_EYES;
    }
    let day = monster.facts.vision_day;
    let night = monster.facts.vision_night;
    if light_level == DARKNESS {
        return night;
    }
    if light_level == DAYLIGHT {
        return day;
    }
    (light_level * day + (DAYLIGHT - light_level) * night) / DAYLIGHT
}

pub(crate) fn farthest_sight(monster: &Monster) -> i32 {
    sight_range(monster, DAYLIGHT).max(sight_range(monster, DARKNESS))
}

pub(crate) struct Senses<'world> {
    pub(crate) perception: &'world dyn Perception,
    pub(crate) light: &'world dyn Light,
}

pub(crate) struct Seen {
    pub(crate) creature: Creature,
    pub(crate) tile: Tile,
    pub(crate) digging: bool,
}

impl Seen {
    pub(crate) fn monster(monster: &Monster) -> Self {
        Self {
            creature: Creature::Monster(monster.tile),
            tile: monster.tile,
            digging: monster.has_flag(DIGS),
        }
    }

    pub(crate) fn character(creature: Creature, tile: Tile) -> Self {
        Self {
            creature,
            tile,
            digging: false,
        }
    }
}

impl Senses<'_> {
    pub(crate) fn terrain_blocks_sight(&self, viewer: Tile, target: &Seen) -> bool {
        !self.perception.sees(viewer, TERRAIN_ONLY, target.creature)
    }

    #[expect(
        clippy::cast_possible_truncation,
        reason = "BN passes the float light level to an int parameter"
    )]
    pub(crate) fn sees(&self, viewer: &Monster, target: &Seen) -> bool {
        let wanted = distance(viewer.tile, target.tile);
        if wanted <= ALWAYS_SEEN_WITHIN && viewer.tile.z == target.tile.z {
            return true;
        }
        if wanted > ALWAYS_SEEN_WITHIN && target.digging {
            return false;
        }
        let range_most = farthest_sight(viewer);
        if wanted > range_most {
            return false;
        }
        let ambient = self.light.level(target.tile);
        let range_least = sight_range(viewer, ambient as i32).min(range_most);
        let lit = self.light.is_lit(target.tile);
        if wanted > range_least && !lit {
            return false;
        }
        let mut range = if lit { LIT_VIEW_DISTANCE } else { range_least };
        if viewer.has_effect(NO_SIGHT) {
            range = NO_EFFECT_SIGHT;
        }
        self.perception.sees(viewer.tile, range, target.creature)
    }
}
