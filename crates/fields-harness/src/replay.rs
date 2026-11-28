//! [`ReplayDice`]: a dice source that answers from a recorded case.
//!
//! It reads only top-level draws, in file order. Every call the Rust code
//! makes must be the next recorded draw with the same helper and the same
//! arguments (exact `f64` equality); the recorded result is returned. Any
//! difference in helper, arguments or count panics with the turn, the draw
//! index and BN's call site. Calls out of Fields are answered by
//! [`Dice::foreign`], which also consumes the draws the real call made on the
//! other side.

use dice::{Dice, ForeignCall};

use crate::case::{Case, Draw, Event, foreign_call};

const RECENT_DRAWS_KEPT: usize = 4;
const FIELDS_CALL_SITES: [&str; 3] = ["src/map/map_field.cpp", "src/rng.h", "src/calendar.cpp"];

/// A [`Dice`] that replays one recorded case and fails on the first mismatch.
pub struct ReplayDice<'case> {
    case: &'case Case,
    position: usize,
    turn: i32,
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
    /// A replay of `case` from its first event.
    pub fn new(case: &'case Case) -> Self {
        Self {
            case,
            position: 0,
            turn: 0,
            matched: 0,
            recent: vec![],
        }
    }

    fn context(&self) -> String {
        format!(
            "case {} seed {} turn {} (after {} matched draws; last: [{}])",
            self.case.name,
            self.case.seed,
            self.turn,
            self.matched,
            self.recent.join("; ")
        )
    }

    fn fail(&self, what: &str) -> ! {
        panic!("replay mismatch: {what}\n  at {}", self.context());
    }

    fn peek(&self) -> Option<&'case Event> {
        self.case.events.get(self.position)
    }

    /// The harness starts turn `turn`.
    pub fn begin_turn(&mut self, turn: i32) {
        match self.peek() {
            Some(Event::Turn(recorded)) if *recorded == turn => {
                self.position += 1;
                self.turn = turn;
            }
            other => self.fail(&format!(
                "expected start of turn {turn}, case has {other:?}"
            )),
        }
    }

    /// The harness ends turn `turn`: every recorded draw of the turn must be used.
    pub fn end_turn(&mut self, turn: i32) {
        match self.peek() {
            Some(Event::EndTurn(recorded)) if *recorded == turn => self.position += 1,
            Some(Event::Draw(draw)) => self.fail(&format!(
                "Rust made too few draws in turn {turn}: BN's next draw is {}({}) = {} at {}",
                draw.func,
                format_args(&draw.args),
                draw.result,
                draw.src
            )),
            other => self.fail(&format!("expected end of turn {turn}, case has {other:?}")),
        }
    }

    /// Consumes what a call that the recorder could not bracket did on the
    /// other side: the run of draws and recorded calls whose BN call site is
    /// not Fields code. Returns how many it consumed.
    pub fn skip_foreign_draws(&mut self) -> usize {
        let mut skipped = 0;
        loop {
            match self.peek() {
                Some(Event::Draw(draw)) if !is_fields_call_site(&draw.src) => self.position += 1,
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
                        self.position += 1;
                        return;
                    }
                }
                None => self.fail("unbalanced call/ret"),
                _ => {}
            }
            self.position += 1;
        }
    }

    /// Whether every event of the case has been replayed.
    pub fn finished(&self) -> bool {
        self.position == self.case.events.len()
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
                        "Rust called {got}, BN called {}({}) at {} (draw i={})",
                        draw.func,
                        format_args(&draw.args),
                        draw.src,
                        draw.index
                    ));
                }
                self.position += 1;
                self.matched += 1;
                self.recent.push(format!("{got}={}", draw.result));
                if self.recent.len() > RECENT_DRAWS_KEPT {
                    self.recent.remove(0);
                }
                draw
            }
            Some(Event::EndTurn(_)) => self.fail(&format!(
                "Rust made an extra draw {got}: BN drew nothing more this turn"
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
    fn foreign(&mut self, name: &str) -> Option<ForeignCall> {
        let (args, string_arguments) = match self.peek() {
            Some(Event::Call(called, args, string_arguments)) if called == name => {
                (args.clone(), string_arguments.clone())
            }
            Some(Event::Draw(draw)) => self.fail(&format!(
                "Rust called out of Fields to {name}, BN drew first: {}({}) at {}",
                draw.func,
                format_args(&draw.args),
                draw.src
            )),
            other => self.fail(&format!(
                "Rust called out of Fields to {name}, case has {other:?}"
            )),
        };
        self.position += 1;
        let mut depth = 0;
        loop {
            match self.peek() {
                Some(Event::Call(..)) => depth += 1,
                Some(Event::Ret(returned, results, list)) if depth == 0 => {
                    assert_eq!(returned, name, "unbalanced call/ret in case");
                    let (results, list) = (results.clone(), list.clone());
                    self.position += 1;
                    self.recent.push(format!("{name}(..)"));
                    return Some(foreign_call(name, args, string_arguments, results, list));
                }
                Some(Event::Ret(..)) => depth -= 1,
                Some(Event::Draw(_)) => {}
                other => self.fail(&format!("call to {name} has no ret before {other:?}")),
            }
            self.position += 1;
        }
    }
}
