//! [`ReplayDice`]: a dice source that answers from a recorded case.
//!
//! It reads only top-level draws. A case files each turn's draws by replay
//! unit (ADR 0004): when the code under test starts a unit
//! ([`Dice::begin_unit`]), the draws that follow are served from that unit's
//! recorded draws, whatever order the units run in. Draws made outside any
//! unit (all of a creature case's) are served in BN's order. Every call the
//! Rust code makes must be the unit's next recorded draw with the same helper
//! and the same arguments (exact `f64` equality); the recorded result is
//! returned. Any difference in helper, arguments or count panics with the
//! unit's key, the draw's index and BN's call site. Calls out of Fields are
//! answered by [`Dice::foreign`], which also consumes the draws the real call
//! made on the other side.

use std::collections::HashMap;
use std::fmt;

use dice::{Dice, ForeignCall};

use crate::case::{Case, Draw, Event, RecordedTurn, foreign_call};

const RECENT_DRAWS_KEPT: usize = 4;
const FIELDS_CALL_SITES: [&str; 3] = ["src/map/map_field.cpp", "src/rng.h", "src/calendar.cpp"];

#[derive(Clone, Copy, PartialEq, Eq)]
enum Stream {
    Outside,
    Unit(usize),
    UnitBnNeverRan,
}

/// A [`Dice`] that replays one recorded case and fails on the first mismatch.
pub struct ReplayDice<'case> {
    case: &'case Case,
    open_turn_index: Option<usize>,
    next_turn_index: usize,
    turn: i32,
    stream: Stream,
    unit_text: String,
    outside_position: usize,
    unit_positions: Vec<usize>,
    visits: HashMap<String, u32>,
    recorded_index_of_last_unit_with_draws: Option<usize>,
    out_of_order: u64,
    matched: u64,
    recent: Vec<String>,
}

fn is_fields_call_site(src: &str) -> bool {
    FIELDS_CALL_SITES.iter().any(|site| src.starts_with(site))
}

fn format_args(args: &[f64]) -> String {
    args.iter()
        .map(|value| format!("{value}"))
        .collect::<Vec<_>>()
        .join(",")
}

impl<'case> ReplayDice<'case> {
    /// A replay of `case` from its first turn.
    pub fn new(case: &'case Case) -> Self {
        Self {
            case,
            open_turn_index: None,
            next_turn_index: 0,
            turn: 0,
            stream: Stream::Outside,
            unit_text: String::new(),
            outside_position: 0,
            unit_positions: vec![],
            visits: HashMap::new(),
            recorded_index_of_last_unit_with_draws: None,
            out_of_order: 0,
            matched: 0,
            recent: vec![],
        }
    }

    /// How many units with recorded draws Rust started before a unit BN ran
    /// ahead of them in the same turn: 0 when Rust kept BN's order.
    pub fn units_out_of_order(&self) -> u64 {
        self.out_of_order
    }

    fn recorded_turn(&self) -> Option<&'case RecordedTurn> {
        self.open_turn_index
            .and_then(|index| self.case.recorded_turns.get(index))
    }

    fn stream_name(&self) -> String {
        match self.stream {
            Stream::Outside => "outside any unit".to_owned(),
            Stream::Unit(index) => {
                let visit = self
                    .recorded_turn()
                    .and_then(|turn| turn.units.get(index))
                    .map_or(0, |unit| unit.visit);
                format!("unit {} (visit {visit})", self.unit_text)
            }
            Stream::UnitBnNeverRan => format!("unit {} (not in the case)", self.unit_text),
        }
    }

    fn context(&self) -> String {
        format!(
            "case {} seed {} turn {} {} (after {} matched draws; last: [{}])",
            self.case.name,
            self.case.seed,
            self.turn,
            self.stream_name(),
            self.matched,
            self.recent.join("; ")
        )
    }

    fn fail(&self, what: &str) -> ! {
        panic!("replay mismatch: {what}\n  at {}", self.context());
    }

    fn events_of(&self, stream: Stream) -> &'case [Event] {
        let turn = self.recorded_turn();
        match stream {
            Stream::Outside => turn.map_or(&[], |turn| turn.outside.as_slice()),
            Stream::Unit(index) => turn
                .and_then(|turn| turn.units.get(index))
                .map_or(&[], |unit| unit.events.as_slice()),
            Stream::UnitBnNeverRan => &[],
        }
    }

    fn position_of(&self, stream: Stream) -> usize {
        match stream {
            Stream::Outside => self.outside_position,
            Stream::Unit(index) => self.unit_positions.get(index).copied().unwrap_or(0),
            Stream::UnitBnNeverRan => 0,
        }
    }

    fn position(&self) -> usize {
        self.position_of(self.stream)
    }

    fn advance(&mut self) {
        match self.stream {
            Stream::Outside => self.outside_position += 1,
            Stream::Unit(index) => {
                if let Some(position) = self.unit_positions.get_mut(index) {
                    *position += 1;
                }
            }
            Stream::UnitBnNeverRan => {}
        }
    }

    fn peek(&self) -> Option<&'case Event> {
        self.events_of(self.stream).get(self.position())
    }

    /// The harness starts turn `turn`.
    pub fn begin_turn(&mut self, turn: i32) {
        self.turn = turn;
        match self.case.recorded_turns.get(self.next_turn_index) {
            Some(recorded) if recorded.turn == turn => {
                self.open_turn_index = Some(self.next_turn_index);
                self.next_turn_index += 1;
                self.stream = Stream::Outside;
                self.outside_position = 0;
                self.unit_positions = vec![0; recorded.units.len()];
                self.visits.clear();
                self.recorded_index_of_last_unit_with_draws = None;
            }
            other => self.fail(&format!(
                "expected start of turn {turn}, case has {:?}",
                other.map(|recorded| recorded.turn)
            )),
        }
    }

    /// The harness ends turn `turn`: every recorded draw of the turn, in
    /// every unit, must be used.
    pub fn end_turn(&mut self, turn: i32) {
        let Some(recorded) = self.recorded_turn() else {
            self.fail(&format!("end of turn {turn} without its start"));
        };
        let units = (0..recorded.units.len()).map(Stream::Unit);
        for stream in std::iter::once(Stream::Outside).chain(units) {
            let left = self.events_of(stream).get(self.position_of(stream));
            if let Some(event) = left {
                self.stream = stream;
                if let Stream::Unit(index) = stream {
                    self.unit_text = recorded
                        .units
                        .get(index)
                        .map_or_else(String::new, |unit| unit.key.clone());
                }
                match event {
                    Event::Draw(draw) => self.fail(&format!(
                        "Rust made too few draws in turn {turn}: BN's next draw is {}({}) = {} \
                         at {} (draw i={}, draw {} of the unit)",
                        draw.func,
                        format_args(&draw.args),
                        draw.result,
                        draw.src,
                        draw.index,
                        self.position(),
                    )),
                    other => self.fail(&format!(
                        "Rust made too few calls in turn {turn}: BN's next is {other:?}"
                    )),
                }
            }
        }
        self.open_turn_index = None;
        self.stream = Stream::Outside;
    }

    /// Consumes what a call that the recorder could not bracket did on the
    /// other side: the run of draws and recorded calls whose BN call site is
    /// not Fields code. Returns how many it consumed.
    pub fn skip_foreign_draws(&mut self) -> usize {
        let mut skipped = 0;
        loop {
            match self.peek() {
                Some(Event::Draw(draw)) if !is_fields_call_site(&draw.src) => self.advance(),
                Some(Event::Call(_, _, string_arguments))
                    if string_arguments
                        .iter()
                        .any(|(key, value)| key == "src" && !is_fields_call_site(value)) =>
                {
                    self.skip_call();
                }
                _ => break,
            }
            skipped += 1;
        }
        skipped
    }

    fn skip_call(&mut self) {
        let mut depth = 0;
        loop {
            match self.peek() {
                Some(Event::Call(..)) => depth += 1,
                Some(Event::Ret(..)) => {
                    depth -= 1;
                    if depth == 0 {
                        self.advance();
                        return;
                    }
                }
                None => self.fail("unbalanced call/ret"),
                _ => {}
            }
            self.advance();
        }
    }

    /// Whether every turn of the case has been replayed.
    pub fn finished(&self) -> bool {
        self.open_turn_index.is_none() && self.next_turn_index == self.case.recorded_turns.len()
    }

    #[expect(
        clippy::float_cmp,
        reason = "a replay needs the very arguments BN passed"
    )]
    fn next_draw(&mut self, func: &str, args: &[f64]) -> &'case Draw {
        let got = format!("{func}({})", format_args(args));
        match self.peek() {
            Some(Event::Draw(draw)) => {
                let same_args = draw.args.len() == args.len()
                    && draw.args.iter().zip(args).all(|(recorded, called)| {
                        recorded == called || (recorded.is_nan() && called.is_nan())
                    });
                if draw.func != func || !same_args {
                    self.fail(&format!(
                        "Rust called {got}, BN called {}({}) at {} (draw i={}, draw {} of the unit)",
                        draw.func,
                        format_args(&draw.args),
                        draw.src,
                        draw.index,
                        self.position()
                    ));
                }
                self.advance();
                self.matched += 1;
                self.recent.push(format!("{got}={}", draw.result));
                if self.recent.len() > RECENT_DRAWS_KEPT {
                    self.recent.remove(0);
                }
                draw
            }
            None => self.fail(&format!(
                "Rust made an extra draw {got}: BN drew nothing more here this turn"
            )),
            Some(Event::Call(name, ..)) => self.fail(&format!(
                "Rust called {got}, BN called out of Fields to {name} first"
            )),
            other => self.fail(&format!("Rust called {got}, case has {other:?}")),
        }
    }

    #[expect(
        clippy::cast_possible_truncation,
        reason = "the recorder writes integer results as exact numbers"
    )]
    fn next_integer(&mut self, func: &str, args: &[f64]) -> i32 {
        self.next_draw(func, args).result as i32
    }
}

impl Dice for ReplayDice<'_> {
    fn rng(&mut self, lo: i32, hi: i32) -> i32 {
        self.next_integer("rng", &[f64::from(lo), f64::from(hi)])
    }
    fn rng_float(&mut self, lo: f64, hi: f64) -> f64 {
        self.next_draw("rng_float", &[lo, hi]).result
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
    fn begin_unit(&mut self, unit: &dyn fmt::Display) {
        let key = unit.to_string();
        let visit = {
            let count = self.visits.entry(key.clone()).or_insert(0);
            *count += 1;
            *count - 1
        };
        let found = self.recorded_turn().and_then(|turn| {
            turn.units
                .iter()
                .position(|recorded| recorded.key == key && recorded.visit == visit)
        });
        self.stream = found.map_or(Stream::UnitBnNeverRan, Stream::Unit);
        self.unit_text = key;
        if let Some(index) = found
            && !self.events_of(Stream::Unit(index)).is_empty()
        {
            if self
                .recorded_index_of_last_unit_with_draws
                .is_some_and(|last| index < last)
            {
                self.out_of_order += 1;
            }
            self.recorded_index_of_last_unit_with_draws = Some(index);
        }
    }
    fn foreign(&mut self, name: &str) -> Option<ForeignCall> {
        let (args, string_arguments) = match self.peek() {
            Some(Event::Call(called, args, string_arguments)) if called == name => {
                (args.clone(), string_arguments.clone())
            }
            Some(Event::Draw(draw)) => self.fail(&format!(
                "Rust called out of Fields to {name}, BN drew first: {}({}) at {} (draw i={})",
                draw.func,
                format_args(&draw.args),
                draw.src,
                draw.index
            )),
            other => self.fail(&format!(
                "Rust called out of Fields to {name}, case has {other:?}"
            )),
        };
        self.advance();
        let mut depth = 0;
        loop {
            match self.peek() {
                Some(Event::Call(..)) => depth += 1,
                Some(Event::Ret(returned, results, list)) if depth == 0 => {
                    assert_eq!(returned, name, "unbalanced call/ret in case");
                    let (results, list) = (results.clone(), list.clone());
                    self.advance();
                    self.recent.push(format!("{name}(..)"));
                    return Some(foreign_call(name, args, string_arguments, results, list));
                }
                Some(Event::Ret(..)) => depth -= 1,
                Some(Event::Draw(_)) => {}
                other => self.fail(&format!("call to {name} has no ret before {other:?}")),
            }
            self.advance();
        }
    }
}
