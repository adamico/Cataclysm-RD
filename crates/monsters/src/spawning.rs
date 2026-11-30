use dice::{Dice, random_entry_removed, random_index};

use crate::content::{MonsterGroupId, MonsterTypeId};
use crate::creature::CharacterId;
use crate::horde::Horde;
use crate::horde_rules::{HordeStore, TakenBack, exact_distance, round_distance};
use crate::loading::{self, UPGRADE_FACTOR};
use crate::monster::{HordeAttraction, Monster, START_OF_CATACLYSM};
use crate::monster_group::{GroupEntry, MonsterGroup, MonsterGroups};
use crate::monster_type::MonsterTypes;
use crate::ports::{Characters, Neighbours, RealityBubble};
use crate::position::{SUBMAP_WIDTH, SubmapPosition, Tile, Turns};
use crate::replay_unit::SpawnUnit;
use crate::reproduction::{Nursery, SpawnPoint, SpawnPoints, make_pet};
use crate::rules::{can_move_to, chooses_to_step};

const LOADING_ORDER: &str = "loading";
const PLACING_TRIES: usize = 10;
const PLACING_RADIUS: i32 = 3;
const EVOLVE_ROLL: i32 = 100;

pub(crate) struct SpawnContent<'content> {
    pub(crate) types: &'content MonsterTypes,
    pub(crate) groups: &'content MonsterGroups,
}

pub(crate) struct MonsterStore<'bubble> {
    pub(crate) in_bubble: &'bubble mut Vec<Monster>,
    pub(crate) taken_back: &'bubble mut TakenBack,
    pub(crate) hordes: &'bubble mut HordeStore,
    pub(crate) spawn_points: &'bubble mut SpawnPoints,
}

pub(crate) fn spawn_into_submap(
    bubble: &mut MonsterStore<'_>,
    turn: Turns,
    submap: SubmapPosition,
    content: &SpawnContent<'_>,
    neighbours: &mut Neighbours<'_>,
    dice: &mut dyn Dice,
) {
    let returning = bubble.taken_back.remove(&submap).unwrap_or_default();
    let has_groups = bubble
        .hordes
        .get(&submap)
        .is_some_and(|groups| groups.iter().any(|group| !group.is_empty()));
    if returning.is_empty() && !has_groups && !bubble.spawn_points.contains_key(&submap) {
        return;
    }
    dice.begin_unit(&SpawnUnit { turn, submap });
    load_taken_back(bubble, returning, submap, turn, neighbours, dice);
    let mut groups = bubble.hordes.remove(&submap).unwrap_or_default();
    for group in groups.iter_mut().filter(|group| !group.is_empty()) {
        spawn_group(bubble, group, submap, turn, content, neighbours, dice);
    }
    if !groups.is_empty() {
        bubble.hordes.insert(submap, groups);
    }
    let points = bubble.spawn_points.remove(&submap).unwrap_or_default();
    for point in points {
        place_spawn_point(bubble, &point, turn, content, neighbours, dice);
    }
    bubble.spawn_points.remove(&submap);
}

fn place_spawn_point(
    bubble: &mut MonsterStore<'_>,
    point: &SpawnPoint,
    turn: Turns,
    content: &SpawnContent<'_>,
    neighbours: &mut Neighbours<'_>,
    dice: &mut dyn Dice,
) {
    let Some(facts) = content.types.get(&point.monster_type) else {
        return;
    };
    for _ in 0..point.count {
        let mut baby = Monster::placed(facts, Tile::default(), dice);
        let in_bubble: &[Monster] = bubble.in_bubble;
        let view: &Neighbours<'_> = neighbours;
        let free = |tile: Tile| {
            !is_occupied(tile, in_bubble, view.characters) && can_move_to(&baby, tile, view)
        };
        let tile = if free(point.tile) {
            Some(point.tile)
        } else {
            random_point_near(point.tile, view.reality_bubble, &free, dice)
        };
        let Some(tile) = tile else {
            continue;
        };
        baby.spawn_at(tile);
        loading::load(
            &mut baby,
            turn,
            neighbours.scripting,
            &mut Nursery {
                spawn_points: bubble.spawn_points,
                items: neighbours.items,
            },
            dice,
        );
        neighbours.scripting.monster_spawned(tile);
        if point.pet {
            make_pet(&mut baby, dice);
        }
        bubble.in_bubble.push(baby);
    }
}

fn random_point_near(
    centre: Tile,
    reality_bubble: &dyn RealityBubble,
    free: &dyn Fn(Tile) -> bool,
    dice: &mut dyn Dice,
) -> Option<Tile> {
    let inside = |x: i32, y: i32| reality_bubble.is_inside(Tile { x, y, z: centre.z });
    let reach = PLACING_RADIUS;
    let west = (centre.x - reach..=centre.x).find(|&x| inside(x, centre.y))?;
    let east = (centre.x..=centre.x + reach)
        .rev()
        .find(|&x| inside(x, centre.y))?;
    let north = (centre.y - reach..=centre.y).find(|&y| inside(centre.x, y))?;
    let south = (centre.y..=centre.y + reach)
        .rev()
        .find(|&y| inside(centre.x, y))?;
    for _ in 0..PLACING_TRIES {
        let tile = Tile {
            x: dice.rng(west, east),
            y: dice.rng(north, south),
            z: dice.rng(centre.z, centre.z),
        };
        if free(tile) {
            return Some(tile);
        }
    }
    let suitable: Vec<Tile> = (north..=south)
        .flat_map(|y| (west..=east).map(move |x| Tile { x, y, z: centre.z }))
        .filter(|tile| free(*tile))
        .collect();
    if suitable.is_empty() {
        return None;
    }
    suitable.get(random_index(dice, suitable.len())).copied()
}

fn load_taken_back(
    bubble: &mut MonsterStore<'_>,
    mut returning: Vec<Monster>,
    submap: SubmapPosition,
    turn: Turns,
    neighbours: &mut Neighbours<'_>,
    dice: &mut dyn Dice,
) {
    if returning.is_empty() {
        return;
    }
    let own: Vec<String> = returning
        .iter()
        .map(|monster| tile_text(monster.tile))
        .collect();
    let order = dice.arbitrary_order(LOADING_ORDER, &submap_text(submap), own);
    for text in order {
        let Some(index) = returning
            .iter()
            .position(|monster| tile_text(monster.tile) == text)
        else {
            continue;
        };
        let mut monster = returning.remove(index);
        let tile = monster.tile;
        if is_occupied(tile, bubble.in_bubble, neighbours.characters)
            || !chooses_to_step(&monster, tile, tile, neighbours)
        {
            continue;
        }
        loading::load(
            &mut monster,
            turn,
            neighbours.scripting,
            &mut Nursery {
                spawn_points: bubble.spawn_points,
                items: neighbours.items,
            },
            dice,
        );
        bubble.in_bubble.push(monster);
    }
}

fn spawn_group(
    bubble: &mut MonsterStore<'_>,
    group: &mut Horde,
    submap: SubmapPosition,
    turn: Turns,
    content: &SpawnContent<'_>,
    neighbours: &mut Neighbours<'_>,
    dice: &mut dyn Dice,
) {
    let Some(mut locations) = spawn_locations(bubble.in_bubble, group, submap, neighbours) else {
        return;
    };
    if locations.is_empty() {
        if !group.roams {
            group.clear();
        }
        return;
    }
    populate(group, turn, content, dice);
    let members = std::mem::take(&mut group.members);
    for mut member in members {
        for _ in 0..PLACING_TRIES {
            if locations.is_empty() {
                break;
            }
            let tile = random_entry_removed(dice, &mut locations);
            if !can_move_to(&member, tile, neighbours) {
                continue;
            }
            if group.roams {
                head_near_target(&mut member, group, tile, dice);
            }
            member.tile = tile;
            loading::load(
                &mut member,
                turn,
                neighbours.scripting,
                &mut Nursery {
                    spawn_points: bubble.spawn_points,
                    items: neighbours.items,
                },
                dice,
            );
            bubble.in_bubble.push(member);
            break;
        }
    }
    group.clear();
}

fn spawn_locations(
    in_bubble: &[Monster],
    group: &Horde,
    submap: SubmapPosition,
    neighbours: &Neighbours<'_>,
) -> Option<Vec<Tile>> {
    let reality_bubble = &*neighbours.reality_bubble;
    let player = player_tile(neighbours.characters);
    let ignores_sight =
        is_outermost(submap, reality_bubble) || player.is_none_or(|tile| tile.z != submap.z);
    let mut checks_terrain = true;
    if reality_bubble.is_uniform(submap) {
        let corner = tile_of(submap, 0, 0);
        if !allows_spawning_on(corner, reality_bubble) || !reality_bubble.is_outside(corner) {
            return None;
        }
        checks_terrain = false;
    }
    let mut locations = Vec::new();
    for south in 0..SUBMAP_WIDTH {
        for east in 0..SUBMAP_WIDTH {
            let tile = tile_of(submap, east, south);
            if !is_occupied(tile, in_bubble, neighbours.characters)
                && (!checks_terrain || allows_spawning_on(tile, reality_bubble))
                && (ignores_sight || !neighbours.characters.player_sees_for_spawning(tile))
                && (!checks_terrain || reality_bubble.is_outside(tile))
                && !(group.roams && reality_bubble.has_player_owned_vehicle(tile))
            {
                locations.push(tile);
            }
        }
    }
    Some(locations)
}

fn allows_spawning_on(tile: Tile, reality_bubble: &dyn RealityBubble) -> bool {
    reality_bubble.move_cost(tile) != 0 && reality_bubble.has_floor(tile)
}

fn is_outermost(submap: SubmapPosition, reality_bubble: &dyn RealityBubble) -> bool {
    [(-1, 0), (1, 0), (0, -1), (0, 1)]
        .into_iter()
        .any(|(east, south)| {
            let next = SubmapPosition {
                x: submap.x + east,
                y: submap.y + south,
                z: submap.z,
            };
            !reality_bubble.is_inside(tile_of(next, 0, 0))
        })
}

fn populate(group: &mut Horde, turn: Turns, content: &SpawnContent<'_>, dice: &mut dyn Dice) {
    let mut population = i32::try_from(group.population).unwrap_or(i32::MAX);
    let mut drawn = 0;
    while drawn < population {
        drawn += 1;
        let Some((monster_type, pack)) =
            result_from_group(&group.group, &mut population, turn, content, dice)
        else {
            continue;
        };
        let Some(facts) = content.types.get(&monster_type) else {
            continue;
        };
        let mut monster = Monster::placed(facts, Tile::default(), dice);
        if group.roams {
            monster.horde_attraction = Some(HordeAttraction::Always);
        }
        for _ in 0..pack {
            group.members.push(monster.clone());
        }
    }
}

fn result_from_group(
    group_id: &MonsterGroupId,
    quantity: &mut i32,
    turn: Turns,
    content: &SpawnContent<'_>,
    dice: &mut dyn Dice,
) -> Option<(MonsterTypeId, i32)> {
    let SpawnContent { types, groups } = *content;
    let group = upgraded_group(group_id, turn, groups)?;
    let mut spawn_chance = dice.rng(1, group.frequency_total);
    let mut result = evolved(&group.default_type, group, types, dice);
    let mut pack = 1;
    let mut found = false;
    for entry in &group.entries {
        if !is_valid_now(entry, turn) {
            continue;
        }
        if entry.frequency >= spawn_chance {
            if entry.largest_pack > 1 {
                pack = dice.rng(entry.smallest_pack, entry.largest_pack);
            }
            result = evolved(&entry.monster_type, group, types, dice);
            *quantity -= (entry.cost * pack).max(1);
            found = true;
            break;
        }
        spawn_chance -= entry.frequency;
    }
    if !found {
        *quantity -= 1;
    }
    (!result.0.is_empty()).then_some((result, pack))
}

fn upgraded_group<'groups>(
    group_id: &MonsterGroupId,
    turn: Turns,
    groups: &'groups MonsterGroups,
) -> Option<&'groups MonsterGroup> {
    let mut group = groups.get(group_id)?;
    if UPGRADE_FACTOR > 0.0 {
        let since_cataclysm = i64::from(turn - START_OF_CATACLYSM);
        while let Some(replacement) = &group.replaced {
            if since_cataclysm <= replacement.after_turns(UPGRADE_FACTOR) {
                break;
            }
            group = groups.get(&replacement.by)?;
        }
    }
    Some(group)
}

fn evolved(
    monster_type: &MonsterTypeId,
    group: &MonsterGroup,
    types: &MonsterTypes,
    dice: &mut dyn Dice,
) -> MonsterTypeId {
    let mut evolved = monster_type.clone();
    if evolved.0.is_empty() {
        return evolved;
    }
    for _ in 0..group.evolve_repeat {
        if dice.rng(0, EVOLVE_ROLL) < group.evolve_chance {
            evolved = upgraded_type(&evolved, types);
        }
    }
    evolved
}

fn upgraded_type(monster_type: &MonsterTypeId, types: &MonsterTypes) -> MonsterTypeId {
    types
        .get(monster_type)
        .and_then(|facts| facts.upgrade.as_ref())
        .and_then(|upgrade| upgrade.into.clone())
        .unwrap_or_else(|| monster_type.clone())
}

fn is_valid_now(entry: &GroupEntry, turn: Turns) -> bool {
    let since_cataclysm = i64::from(turn - START_OF_CATACLYSM);
    entry.starts_turns(UPGRADE_FACTOR) < since_cataclysm
        && (entry.lasts_forever() || entry.ends_turns(UPGRADE_FACTOR) > since_cataclysm)
}

fn head_near_target(member: &mut Monster, group: &Horde, from: Tile, dice: &mut dyn Dice) {
    let target = tile_of(group.target, 0, 0);
    let east = dice.rng(0, SUBMAP_WIDTH);
    let south = dice.rng(0, SUBMAP_WIDTH);
    let destination = Tile {
        x: target.x + east,
        y: target.y + south,
        z: target.z,
    };
    let distance = round_distance(exact_distance(&[
        from.x - destination.x,
        from.y - destination.y,
        from.z - destination.z,
    ]));
    member.wander_to(destination, distance + group.interest);
}

fn is_occupied(tile: Tile, in_bubble: &[Monster], characters: &dyn Characters) -> bool {
    in_bubble
        .iter()
        .any(|monster| monster.tile == tile && !monster.is_dead())
        || characters
            .characters()
            .iter()
            .any(|(_, standing)| *standing == tile)
}

fn player_tile(characters: &dyn Characters) -> Option<Tile> {
    let player: CharacterId = characters.player();
    characters
        .characters()
        .into_iter()
        .find(|(character, _)| *character == player)
        .map(|(_, tile)| tile)
}

const fn tile_of(submap: SubmapPosition, east: i32, south: i32) -> Tile {
    Tile {
        x: submap.x * SUBMAP_WIDTH + east,
        y: submap.y * SUBMAP_WIDTH + south,
        z: submap.z,
    }
}

fn tile_text(tile: Tile) -> String {
    format!("({},{},{})", tile.x, tile.y, tile.z)
}

fn submap_text(submap: SubmapPosition) -> String {
    format!("({},{},{})", submap.x, submap.y, submap.z)
}
