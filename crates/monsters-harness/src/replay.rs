use std::collections::HashMap;
use std::fmt;

use dice::{Dice, ForeignCall};
use monsters::Turns;
use serde_json::Value;

use crate::case::{Case, Draw, Event, RecordedCall};

const RECENT_DRAWS_KEPT: usize = 4;
const SPECIES: &str = "species";
const FACTION_ORDERS: [&str; 2] = ["plan_factions", "live_factions"];

const ANSWERED_WITH_THE_DICE: [&str; 19] = [
    "map::creature_in_field",
    "map::emit_field",
    "map::bash",
    "trap::trigger",
    "item::make_corpse",
    "item_group::items_from",
    "map::add_item_or_charges",
    "map::spawn_item",
    "melee::melee_hit_range",
    "Creature::deal_melee_attack",
    "Creature::deal_melee_hit",
    "Creature::select_body_part",
    "Creature::deal_damage",
    "Character::on_hit",
    "Creature::remove_effect",
    "item::ammo_sufficient",
    "ranged::fire_gun",
    "Pathfinding::route",
    "map::route",
];
const SPECIALS_ANSWERED_WITH_THE_DICE: [&str; 3] = ["mattack::", "mdeath::", "mdefense::"];
const ADD_EFFECT: &str = "Creature::add_effect";
const DROPPED_BY: &str = "by";
const DYING: &str = "monster::die";

/// Whether Monsters' Ports answer BN's recorded `call` through
/// [`Dice::foreign`]: the calls of the Port methods that take the dice
/// (the fields acting on a monster and emitting, bashing and springing a
/// trap, a corpse, item groups, an item left and a clutch of eggs,
/// Combat's hit roll, attacks, hits, body parts, Harm and a character's
/// reaction to a hit, an effect a hit gives a character, a character's grab
/// taken off, routes, and the hand-written specials). Calls it doesn't
/// (reads such as the scent on a tile or how hard a tile is to bash, a door
/// opened, the scripting hooks, the attitude between factions) are answered
/// without the dice, and a replay steps over them. So is an effect put on
/// a monster: that is Monsters' own rule, and BN draws nothing for it; and
/// so is a dying monster's item dropped on its tile (`map::add_item_or_charges`
/// from `monster::die`), which Items answers without the dice.
pub fn answered_with_the_dice(call: &RecordedCall) -> bool {
    if call.inputs.get(DROPPED_BY).and_then(Value::as_str) == Some(DYING) {
        return false;
    }
    if call.function == ADD_EFFECT {
        return call
            .inputs
            .get("creature")
            .is_some_and(|creature| creature.get("monster").is_none());
    }
    ANSWERED_WITH_THE_DICE.contains(&call.function.as_str())
        || SPECIALS_ANSWERED_WITH_THE_DICE
            .iter()
            .any(|prefix| call.function.starts_with(prefix))
}

fn format_args(args: &[f64]) -> String {
    args.iter()
        .map(|value| format!("{value}"))
        .collect::<Vec<_>>()
        .join(",")
}

fn flatten(prefix: &str, value: &Value, call: &mut ForeignCall, into_ret: bool) {
    match value {
        Value::Object(members) => {
            for (name, member) in members {
                let path = if prefix.is_empty() {
                    name.clone()
                } else {
                    format!("{prefix}.{name}")
                };
                flatten(&path, member, call, into_ret);
            }
        }
        Value::Array(items) if items.iter().all(Value::is_object) && !items.is_empty() => {
            for item in items {
                let mut record = ForeignCall::default();
                flatten("", item, &mut record, true);
                call.list.push(record.ret);
            }
        }
        Value::Array(items) => {
            for (index, item) in items.iter().enumerate() {
                flatten(&format!("{prefix}.{index}"), item, call, into_ret);
            }
        }
        Value::String(text) => call
            .string_arguments
            .push((prefix.to_owned(), text.clone())),
        Value::Bool(truth) => {
            let number = f64::from(u8::from(*truth));
            if into_ret {
                call.ret.push((prefix.to_owned(), number));
            } else {
                call.args.push((prefix.to_owned(), number));
            }
        }
        Value::Number(number) => {
            let number = number.as_f64().unwrap_or(f64::NAN);
            if into_ret {
                call.ret.push((prefix.to_owned(), number));
            } else {
                call.args.push((prefix.to_owned(), number));
            }
        }
        Value::Null => {}
    }
}

/// The recorded call as [`Dice::foreign`] hands it to a Port's adapter.
/// Members are flattened to dotted names (`creature.monster.0` is the x of
/// the creature's tile): numbers and booleans of the `call` mark into
/// `args`, of the `ret` mark into `ret`, strings into `string_arguments`, a
/// list of objects into `list`. The calls BN made inside it are there too,
/// the `n`th as `inside.n.`: its function as the string `inside.n.fn`, its
/// `call` mark's members into `args` and `string_arguments`, its `ret`
/// mark's into `ret` (a special attack's effects on the monster, say).
/// `string_arguments` also holds `port`, `src` (BN's call site) and `unit`
/// (the unit's key), for the adapter's own mismatch messages.
pub fn foreign_call(call: &RecordedCall, unit: &str) -> ForeignCall {
    let mut foreign = ForeignCall {
        name: call.function.clone(),
        ..ForeignCall::default()
    };
    let mut inputs = call.inputs.clone();
    let mut outputs = call.outputs.clone().unwrap_or_default();
    if let Some(read) = inputs.remove("r") {
        outputs.insert("r".to_owned(), read);
    }
    flatten("", &Value::Object(inputs), &mut foreign, false);
    flatten("", &Value::Object(outputs), &mut foreign, true);
    let inside = call.inside.iter().filter_map(|event| match event {
        Event::Call(inner) => Some(inner),
        Event::Draw(_) => None,
    });
    for (index, inner) in inside.enumerate() {
        let prefix = format!("inside.{index}");
        foreign
            .string_arguments
            .push((format!("{prefix}.fn"), inner.function.clone()));
        flatten(
            &prefix,
            &Value::Object(inner.inputs.clone()),
            &mut foreign,
            false,
        );
        if let Some(outputs) = &inner.outputs {
            flatten(&prefix, &Value::Object(outputs.clone()), &mut foreign, true);
        }
    }
    foreign
        .string_arguments
        .push(("port".to_owned(), call.port.clone()));
    foreign
        .string_arguments
        .push(("src".to_owned(), call.src.clone()));
    foreign
        .string_arguments
        .push(("unit".to_owned(), unit.to_owned()));
    foreign
}

/// A [`Dice`] that replays one recorded case by key (ADR 0004, ADR 0007),
/// and panics on the first mismatch.
///
/// - [`Dice::begin_unit`] opens the recorded unit with the same key text
///   (its next visit, when Rust begins the same key again), whatever order
///   Rust begins units in. A key the case has no unit for is a mismatch.
/// - Each draw must be the open unit's next recorded draw, with the same
///   helper and the same arguments (exact `f64` equality); it returns the
///   recorded result. A draw past the unit's last, or with no unit open, is
///   a mismatch.
/// - [`Dice::foreign`] answers a call Monsters' Port makes with the dice
///   (see [`answered_with_the_dice`]): it must be the unit's next such call,
///   and it consumes every draw BN made inside it. Recorded calls answered
///   without the dice are stepped over, if BN drew nothing inside them.
/// - [`Dice::arbitrary_order`] serves a monster type's `species` from the
///   case's `order` marks; the open unit's faction orders (`plan_factions`,
///   `live_factions`) by subject (see
///   [`RecordedUnit::faction_orders`](crate::RecordedUnit)); and the orders
///   a unit walks (a monster's `effects`, its type's
///   `regeneration_modifiers`, a submap's `loading`, an overmap's
///   `joining`) from the open unit's, each once, whatever its place among
///   the unit's draws. BN's order must be a permutation of Rust's own; an
///   order the unit didn't walk is a mismatch.
/// - [`ReplayDice::end_placing`], [`ReplayDice::end_turn`] and
///   [`ReplayDice::finish`] fail on a draw, a call or a unit's order left
///   unserved.
///
/// Every mismatch names the case, the unit's key, the draw's index in the
/// unit and in the case (`i`), and BN's call site (`src`).
pub struct ReplayDice<'case> {
    case: &'case Case,
    units_by_key: HashMap<&'case str, Vec<usize>>,
    visits: HashMap<String, usize>,
    positions: Vec<usize>,
    orders_served: Vec<Vec<bool>>,
    draws_served: Vec<usize>,
    begun: Vec<bool>,
    open: Option<usize>,
    last_begun_with_events: Option<usize>,
    out_of_order: u64,
    matched: u64,
    recent: Vec<String>,
}

impl<'case> ReplayDice<'case> {
    /// A replay of `case`, no unit open.
    pub fn new(case: &'case Case) -> Self {
        let mut units_by_key: HashMap<&'case str, Vec<usize>> = HashMap::new();
        let mut indices: Vec<usize> = (0..case.units.len()).collect();
        indices.sort_by_key(|&index| case.units.get(index).map_or(0, |unit| unit.visit));
        for index in indices {
            if let Some(key) = case.units.get(index).and_then(|unit| unit.key.as_deref()) {
                units_by_key.entry(key).or_default().push(index);
            }
        }
        Self {
            case,
            units_by_key,
            visits: HashMap::new(),
            positions: vec![0; case.units.len()],
            orders_served: case
                .units
                .iter()
                .map(|unit| vec![false; unit.orders.len()])
                .collect(),
            draws_served: vec![0; case.units.len()],
            begun: vec![false; case.units.len()],
            open: None,
            last_begun_with_events: None,
            out_of_order: 0,
            matched: 0,
            recent: Vec::new(),
        }
    }

    /// How many times Rust began a unit with recorded events after one BN
    /// ran later: 0 when Rust kept BN's order.
    pub fn units_out_of_order(&self) -> u64 {
        self.out_of_order
    }

    fn key_of(&self, unit: usize) -> &'case str {
        self.case
            .units
            .get(unit)
            .and_then(|recorded| recorded.key.as_deref())
            .unwrap_or("(no key)")
    }

    fn events_of(&self, unit: usize) -> &'case [Event] {
        self.case
            .units
            .get(unit)
            .map_or(&[], |recorded| recorded.events.as_slice())
    }

    fn fail(&self, what: &str) -> ! {
        let unit = self.open.map_or_else(
            || "no unit open".to_owned(),
            |unit| format!("unit `{}`", self.key_of(unit)),
        );
        panic!(
            "replay mismatch in {unit}: {what}\n  case {} seed {} (after {} matched draws; last: [{}])",
            self.case.name,
            self.case.seed,
            self.matched,
            self.recent.join("; ")
        );
    }

    fn remember(&mut self, what: String) {
        self.recent.push(what);
        if self.recent.len() > RECENT_DRAWS_KEPT {
            self.recent.remove(0);
        }
    }

    fn open_unit(&self, what: &str) -> usize {
        self.open
            .unwrap_or_else(|| self.fail(&format!("Rust {what} with no unit begun")))
    }

    fn peek(&self, unit: usize) -> Option<&'case Event> {
        self.events_of(unit)
            .get(self.positions.get(unit).copied().unwrap_or(0))
    }

    fn advance(&mut self, unit: usize) {
        if let Some(position) = self.positions.get_mut(unit) {
            *position += 1;
        }
    }

    fn last_draw_src(&self, unit: usize) -> String {
        self.events_of(unit)
            .iter()
            .rev()
            .find_map(|event| match event {
                Event::Draw(draw) => Some(format!("{} (i={})", draw.src, draw.index)),
                Event::Call(_) => None,
            })
            .unwrap_or_else(|| "none: BN drew nothing in this unit".to_owned())
    }

    fn step_over_calls_without_the_dice(&mut self, unit: usize) {
        while let Some(Event::Call(call)) = self.peek(unit) {
            if answered_with_the_dice(call) {
                return;
            }
            if call.draws_inside() {
                self.fail(&format!(
                    "BN drew inside {} ({}, at {}), which Monsters answers without the dice",
                    call.function, call.port, call.src
                ));
            }
            self.advance(unit);
        }
    }

    #[expect(
        clippy::float_cmp,
        reason = "a replay needs the very arguments BN passed"
    )]
    fn next_draw(&mut self, function: &str, args: &[f64]) -> &'case Draw {
        let got = format!("{function}({})", format_args(args));
        let unit = self.open_unit(&format!("drew {got}"));
        self.step_over_calls_without_the_dice(unit);
        let served = self.draws_served.get(unit).copied().unwrap_or(0);
        match self.peek(unit) {
            Some(Event::Draw(draw)) => {
                let same_args = draw.args.len() == args.len()
                    && draw.args.iter().zip(args).all(|(recorded, called)| {
                        recorded == called || (recorded.is_nan() && called.is_nan())
                    });
                if draw.function != function || !same_args {
                    self.fail(&format!(
                        "draw {served} of the unit (case draw i={}): Rust called {got}, \
                         BN called {}({}) at {}",
                        draw.index,
                        draw.function,
                        format_args(&draw.args),
                        draw.src
                    ));
                }
                self.advance(unit);
                if let Some(count) = self.draws_served.get_mut(unit) {
                    *count += 1;
                }
                self.matched += 1;
                self.remember(format!("{got}={}", draw.result));
                draw
            }
            Some(Event::Call(call)) => self.fail(&format!(
                "draw {served} of the unit: Rust called {got}, BN called {} ({}) at {} first",
                call.function, call.port, call.src
            )),
            None => self.fail(&format!(
                "draw {served} of the unit: Rust made an extra draw {got}, BN made {served} \
                 draws here, the last at {}",
                self.last_draw_src(unit)
            )),
        }
    }

    #[expect(
        clippy::cast_possible_truncation,
        reason = "the recorder writes integer results as exact numbers"
    )]
    fn next_integer(&mut self, function: &str, args: &[f64]) -> i32 {
        self.next_draw(function, args).result as i32
    }

    fn check_served(&mut self, which: impl Fn(Option<Turns>) -> bool, when: &str) {
        for unit in 0..self.case.units.len() {
            let Some(recorded) = self.case.units.get(unit) else {
                continue;
            };
            if recorded.key.is_none() || !which(recorded.turn) {
                continue;
            }
            self.step_over_calls_without_the_dice(unit);
            let begun = if self.begun.get(unit).copied().unwrap_or(false) {
                "Rust began it"
            } else {
                "Rust never began it"
            };
            let unasked = recorded.orders.iter().enumerate().find(|(index, _)| {
                !self
                    .orders_served
                    .get(unit)
                    .and_then(|served| served.get(*index))
                    .copied()
                    .unwrap_or(false)
            });
            if let Some((_, order)) = unasked {
                self.open = Some(unit);
                self.fail(&format!(
                    "{when}: BN walked the {} of {} in BN's order {:?}, which Rust never asked \
                     ({begun})",
                    order.what, order.subject, order.order
                ));
            }
            let Some(left) = self.peek(unit) else {
                continue;
            };
            self.open = Some(unit);
            let served = self.draws_served.get(unit).copied().unwrap_or(0);
            match left {
                Event::Draw(draw) => self.fail(&format!(
                    "{when}: draw {served} of the unit (case draw i={}) left unserved \
                     ({begun}): BN's next draw is {}({}) = {} at {}",
                    draw.index,
                    draw.function,
                    format_args(&draw.args),
                    draw.result,
                    draw.src
                )),
                Event::Call(call) => self.fail(&format!(
                    "{when}: a call left unanswered ({begun}): BN called {} ({}) at {}",
                    call.function, call.port, call.src
                )),
            }
        }
    }

    fn unit_order(&mut self, what: &str, subject: &str) -> &'case Vec<String> {
        let unit = self.open_unit(&format!("asked for the {what} order of {subject}"));
        let orders = self
            .case
            .units
            .get(unit)
            .map_or(&[][..], |recorded| recorded.orders.as_slice());
        let served = self.orders_served.get(unit).cloned().unwrap_or_default();
        let next = orders.iter().enumerate().find(|(index, order)| {
            order.what == what
                && order.subject == subject
                && !served.get(*index).copied().unwrap_or(false)
        });
        let Some((index, order)) = next else {
            self.fail(&format!(
                "Rust asked for the {what} order of {subject}; BN walked no such order here \
                 (it walked {:?})",
                orders
                    .iter()
                    .map(|order| format!("{} of {}", order.what, order.subject))
                    .collect::<Vec<_>>()
            ));
        };
        if let Some(flag) = self
            .orders_served
            .get_mut(unit)
            .and_then(|served| served.get_mut(index))
        {
            *flag = true;
        }
        self.remember(format!("{what} order of {subject}"));
        &order.order
    }

    /// The layout's monsters are placed: every `placed` unit is served.
    pub fn end_placing(&mut self) {
        self.open = None;
        self.check_served(|turn| turn.is_none(), "after placing");
    }

    /// Turn `turn` is over: every unit of it is served.
    pub fn end_turn(&mut self, turn: Turns) {
        self.open = None;
        self.check_served(
            |recorded| recorded == Some(turn),
            &format!("after turn {turn}"),
        );
        self.open = None;
    }

    /// The replay is over: every unit of the case is served.
    pub fn finish(&mut self) {
        self.open = None;
        self.check_served(|_| true, "at the end of the case");
        self.open = None;
    }
}

impl Dice for ReplayDice<'_> {
    fn rng(&mut self, low: i32, high: i32) -> i32 {
        self.next_integer("rng", &[f64::from(low), f64::from(high)])
    }

    fn rng_float(&mut self, low: f64, high: f64) -> f64 {
        self.next_draw("rng_float", &[low, high]).result
    }

    fn one_in(&mut self, chance: i32) -> bool {
        self.next_draw("one_in", &[f64::from(chance)]).result != 0.0
    }

    fn x_in_y(&mut self, chances: f64, out_of: f64) -> bool {
        self.next_draw("x_in_y", &[chances, out_of]).result != 0.0
    }

    fn dice(&mut self, number: i32, sides: i32) -> i32 {
        self.next_integer("dice", &[f64::from(number), f64::from(sides)])
    }

    fn roll_remainder(&mut self, value: f64) -> i32 {
        self.next_integer("roll_remainder", &[value])
    }

    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "the recorder writes the engine's 32 bits as an exact number"
    )]
    fn rng_bits(&mut self) -> u32 {
        self.next_draw("rng_bits", &[]).result as u32
    }

    fn foreign(&mut self, name: &str) -> Option<ForeignCall> {
        let unit = self.open_unit(&format!("called {name}"));
        self.step_over_calls_without_the_dice(unit);
        let served = self.draws_served.get(unit).copied().unwrap_or(0);
        match self.peek(unit) {
            Some(Event::Call(call)) if call.function == name => {
                self.advance(unit);
                self.remember(format!("{name}(..)"));
                Some(foreign_call(call, self.key_of(unit)))
            }
            Some(Event::Call(call)) => self.fail(&format!(
                "Rust called {name}, BN called {} ({}) at {}",
                call.function, call.port, call.src
            )),
            Some(Event::Draw(draw)) => self.fail(&format!(
                "Rust called {name}, BN drew first: draw {served} of the unit (case draw i={}) \
                 {}({}) at {}",
                draw.index,
                draw.function,
                format_args(&draw.args),
                draw.src
            )),
            None => self.fail(&format!(
                "Rust called {name}, BN called nothing more here (last draw at {})",
                self.last_draw_src(unit)
            )),
        }
    }

    fn begin_unit(&mut self, unit: &dyn fmt::Display) {
        let key = unit.to_string();
        let visit = {
            let count = self.visits.entry(key.clone()).or_insert(0);
            *count += 1;
            *count - 1
        };
        let found = self
            .units_by_key
            .get(key.as_str())
            .and_then(|units| units.get(visit))
            .copied();
        let Some(index) = found else {
            self.open = None;
            self.fail(&format!(
                "Rust began unit `{key}` (visit {visit}), which the case doesn't hold"
            ));
        };
        self.open = Some(index);
        if let Some(begun) = self.begun.get_mut(index) {
            *begun = true;
        }
        if !self.events_of(index).is_empty() {
            if self.last_begun_with_events.is_some_and(|last| index < last) {
                self.out_of_order += 1;
            }
            self.last_begun_with_events = Some(index);
        }
    }

    fn arbitrary_order(&mut self, what: &str, subject: &str, own: Vec<String>) -> Vec<String> {
        let recorded = if what == SPECIES {
            let Some(recorded) = self.case.species_orders.get(subject) else {
                self.fail(&format!("the case records no species order for {subject}"));
            };
            recorded
        } else if FACTION_ORDERS.contains(&what) {
            let unit = self.open_unit(&format!("asked for the {what} order of {subject}"));
            let Some(orders) = self
                .case
                .units
                .get(unit)
                .and_then(|recorded| recorded.faction_orders.get(what))
            else {
                self.fail(&format!(
                    "Rust asked for the {what} order of {subject} (its own: {own:?}); BN walked \
                     no {what} in this unit"
                ));
            };
            let Some(recorded) = orders.get(subject) else {
                self.fail(&format!(
                    "Rust asked for the {what} order of {subject} (its own: {own:?}); BN's \
                     {what} holds only {:?}",
                    orders.keys().collect::<Vec<_>>()
                ));
            };
            recorded
        } else {
            self.unit_order(what, subject)
        };
        let mut mine = own.clone();
        let mut theirs = recorded.clone();
        mine.sort();
        theirs.sort();
        if mine != theirs {
            let order = if what == SPECIES {
                format!("{subject}'s species")
            } else if FACTION_ORDERS.contains(&what) {
                format!("the {what} order of {subject}")
            } else {
                format!("{subject}'s {what}")
            };
            self.fail(&format!(
                "{order}: Rust has {own:?}, BN's order is {recorded:?}"
            ));
        }
        self.remember(format!("{what} {subject}"));
        recorded.clone()
    }
}
