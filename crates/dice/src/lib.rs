//! Dice sources at the level of the Baseline's dice helpers.
//!
//! ADR 0004: no rule reads a global RNG. Each rule takes a `&mut dyn Dice` and
//! calls the same helper the Baseline calls, with the same arguments, in the
//! same order. Every method here is one **top-level** helper call (`d == 0` in
//! a `bn-draws/1` case), so a replay source can answer each call from a
//! recorded case without knowing how the Baseline composes helpers internally.
//!
//! [`BaselineDice`] composes the helpers the way the Baseline does (`one_in`
//! and `dice` call `rng`, `x_in_y` calls `rng_float`, `roll_remainder` calls
//! `x_in_y`) over a pluggable [`Engine`]. It is for running the code, not for
//! matching the Baseline's stream: its engine is not the Baseline's.

const HALF_BITS: u32 = 16;
const HALF_BITS_MOST: i32 = 0xFFFF;

/// One dice helper of the Baseline per method. Arguments are exactly what the caller passes.
pub trait Dice {
    /// `rng(low, high)`: a uniform int in `[low, high]`, the bounds swapped when `low > high`.
    fn rng(&mut self, low: i32, high: i32) -> i32;
    /// `rng_float(low, high)`.
    fn rng_float(&mut self, low: f64, high: f64) -> f64;
    /// `one_in(chance)`: true if `chance <= 1` (no draw inside), else `rng(0, chance - 1) == 0`.
    fn one_in(&mut self, chance: i32) -> bool;
    /// `x_in_y(x, y)`: `rng_float(0, 1) <= x / y`.
    fn x_in_y(&mut self, x: f64, y: f64) -> bool;
    /// `dice(number, sides)`: the sum of `number` draws of `rng(1, sides)`.
    fn dice(&mut self, number: i32, sides: i32) -> i32;
    /// `roll_remainder(value)`: probabilistic rounding.
    fn roll_remainder(&mut self, value: f64) -> i32;

    /// `rng_bits()`: 32 random bits, the draw a pick by weight from a list makes.
    /// A source that has no raw bits of its own makes them from two
    /// `rng(0, 0xFFFF)` draws, high half first, so a replay source must
    /// answer it itself.
    #[expect(clippy::cast_sign_loss, reason = "each half is drawn in [0, 0xFFFF]")]
    fn rng_bits(&mut self) -> u32 {
        let high = self.rng(0, HALF_BITS_MOST) as u32;
        let low = self.rng(0, HALF_BITS_MOST) as u32;
        (high << HALF_BITS) | low
    }

    /// A call out of Fields into another context (an item burning, say) that
    /// may draw on the other side. A replay source returns the recorded call:
    /// its inputs (`args`) for the stub to check, its outputs (`ret`) for the
    /// stub to apply, and it consumes every draw the real call made. Live
    /// sources return `None` and the stub simulates (ADR 0004).
    fn foreign(&mut self, _name: &str) -> Option<ForeignCall> {
        None
    }

    /// The caller starts one replay unit (ADR 0004): the smallest piece of
    /// its work with a fixed draw sequence. Every draw and call until the next
    /// `begin_unit` belongs to `unit`, whose text is its key. A replay source
    /// serves each unit's recorded draws by key, whatever order the units run
    /// in; live sources ignore it.
    fn begin_unit(&mut self, _unit: &dyn std::fmt::Display) {}

    /// An **Arbitrary order** the caller's rule walks (ADR 0007): the order
    /// of the things `what` names (such as `"species"`) that belong to
    /// `subject` (such as a monster type's id). `own` is the order Rust's
    /// own store yields them in. A replay source returns the order the
    /// recorded case holds for (`what`, `subject`); live sources return
    /// `own`, fixed, not shuffled.
    fn arbitrary_order(&mut self, _what: &str, _subject: &str, own: Vec<String>) -> Vec<String> {
        own
    }
}

/// A recorded call out of Fields (`call` / `ret` marks of a `bn-draws/1` case).
/// Numbers in `args` / `ret` (booleans are 0.0 / 1.0), strings in
/// `string_arguments` (from the `call` mark), and the objects of a list member
/// of the `ret` mark (the products of a burn, say) in `list`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ForeignCall {
    /// The called function, as the case names it.
    pub name: String,
    /// Numeric arguments, by name.
    pub args: Vec<(String, f64)>,
    /// Numeric results, by name.
    pub ret: Vec<(String, f64)>,
    /// String arguments, by name.
    pub string_arguments: Vec<(String, String)>,
    /// The records of the result's list member.
    pub list: Vec<Vec<(String, f64)>>,
}

impl ForeignCall {
    /// The numeric argument `key`.
    ///
    /// # Panics
    ///
    /// When the call has no such argument: the recorded case does not match the rule.
    #[expect(
        clippy::panic,
        reason = "a recorded call without the asked member is a replay failure"
    )]
    pub fn arg(&self, key: &str) -> f64 {
        self.args
            .iter()
            .find(|(name, _)| name == key)
            .unwrap_or_else(|| panic!("{}: no arg {key}", self.name))
            .1
    }

    /// The string argument `key`.
    ///
    /// # Panics
    ///
    /// When the call has no such argument: the recorded case does not match the rule.
    #[expect(
        clippy::panic,
        reason = "a recorded call without the asked member is a replay failure"
    )]
    pub fn string_argument(&self, key: &str) -> &str {
        &self
            .string_arguments
            .iter()
            .find(|(name, _)| name == key)
            .unwrap_or_else(|| panic!("{}: no string arg {key}", self.name))
            .1
    }

    /// The numeric result `key`.
    ///
    /// # Panics
    ///
    /// When the call has no such result: the recorded case does not match the rule.
    #[expect(
        clippy::panic,
        reason = "a recorded call without the asked member is a replay failure"
    )]
    pub fn ret(&self, key: &str) -> f64 {
        self.ret
            .iter()
            .find(|(name, _)| name == key)
            .unwrap_or_else(|| panic!("{}: no ret {key}", self.name))
            .1
    }
}

/// The index a random pick from a container of `len` draws: `rng(0, len - 1)`.
/// Shared so every caller makes the same draw.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    clippy::cast_sign_loss,
    reason = "the Baseline draws container indices as int"
)]
pub fn random_index(dice: &mut dyn Dice, len: usize) -> usize {
    dice.rng(0, len as i32 - 1) as usize
}

/// Draws an index, removes and returns that element, keeping the order of the rest.
pub fn random_entry_removed<T>(dice: &mut dyn Dice, entries: &mut Vec<T>) -> T {
    let index = random_index(dice, entries.len());
    entries.remove(index)
}

/// A random element: the default value if `entries` is empty (no draw), else one draw.
///
/// # Panics
///
/// When the dice return an index outside `entries`.
#[expect(
    clippy::indexing_slicing,
    reason = "a dice source returns an index inside the range it was asked for"
)]
pub fn random_entry<T: Clone + Default>(dice: &mut dyn Dice, entries: &[T]) -> T {
    if entries.is_empty() {
        return T::default();
    }
    entries[random_index(dice, entries.len())].clone()
}

/// A raw 32-bit engine.
pub trait Engine {
    /// The next 32 random bits.
    fn next_u32(&mut self) -> u32;
}

/// `SplitMix64`, truncated to 32 bits. Good enough to exercise the code.
#[derive(Clone, Debug)]
pub struct SplitMix64(pub u64);

impl Engine for SplitMix64 {
    fn next_u32(&mut self) -> u32 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut mixed = self.0;
        mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((mixed ^ (mixed >> 31)) >> 32) as u32
    }
}

/// The Baseline's composition of its dice helpers, over an [`Engine`].
/// Ints are drawn by rejection sampling over 32-bit draws: unbiased, but not
/// the Baseline's algorithm.
pub struct BaselineDice<E: Engine> {
    /// The engine every helper draws from.
    pub engine: E,
}

impl<E: Engine> BaselineDice<E> {
    /// Dice over `engine`.
    pub fn new(engine: E) -> Self {
        Self { engine }
    }

    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_possible_wrap,
        clippy::cast_sign_loss,
        reason = "the result lies in [low, high], an i32 range"
    )]
    fn raw_rng(&mut self, mut low: i32, mut high: i32) -> i32 {
        if low > high {
            std::mem::swap(&mut low, &mut high);
        }
        let span = (i64::from(high) - i64::from(low) + 1) as u64;
        let zone = (u64::from(u32::MAX) + 1) / span * span;
        loop {
            let draw = u64::from(self.engine.next_u32());
            if draw < zone {
                return (i64::from(low) + (draw % span) as i64) as i32;
            }
        }
    }

    fn raw_float(&mut self, mut low: f64, mut high: f64) -> f64 {
        if low > high {
            std::mem::swap(&mut low, &mut high);
        }
        let unit = f64::from(self.engine.next_u32()) / (f64::from(u32::MAX) + 1.0);
        low + unit * (high - low)
    }

    fn raw_x_in_y(&mut self, x: f64, y: f64) -> bool {
        self.raw_float(0.0, 1.0) <= x / y
    }
}

impl<E: Engine> Dice for BaselineDice<E> {
    fn rng(&mut self, low: i32, high: i32) -> i32 {
        self.raw_rng(low, high)
    }
    fn rng_float(&mut self, low: f64, high: f64) -> f64 {
        self.raw_float(low, high)
    }
    fn one_in(&mut self, chance: i32) -> bool {
        chance <= 1 || self.raw_rng(0, chance - 1) == 0
    }
    fn x_in_y(&mut self, x: f64, y: f64) -> bool {
        self.raw_x_in_y(x, y)
    }
    fn dice(&mut self, number: i32, sides: i32) -> i32 {
        let mut total = 0;
        for _ in 0..number {
            total += self.raw_rng(1, sides);
        }
        total
    }
    #[expect(
        clippy::cast_possible_truncation,
        reason = "the Baseline rounds to int"
    )]
    fn roll_remainder(&mut self, value: f64) -> i32 {
        let whole = value.trunc();
        let fraction_with_sign_of_value = value - whole;
        let mut out = whole;
        if value > 0.0 && value > whole && self.raw_x_in_y(fraction_with_sign_of_value, 1.0) {
            out += 1.0;
        } else if value < 0.0 && value < whole && self.raw_x_in_y(-fraction_with_sign_of_value, 1.0)
        {
            out -= 1.0;
        }
        out as i32
    }
    fn rng_bits(&mut self) -> u32 {
        self.engine.next_u32()
    }
}

/// A dice source that logs every top-level call; wraps another source.
/// Handy in tests to assert the draw sequence a rule makes.
pub struct LoggingDice<'a> {
    /// The source that answers.
    pub inner: &'a mut dyn Dice,
    /// One line per call: helper, arguments and result.
    pub log: Vec<String>,
}

impl<'a> LoggingDice<'a> {
    /// Logs the calls answered by `inner`.
    pub fn new(inner: &'a mut dyn Dice) -> Self {
        Self {
            inner,
            log: Vec::new(),
        }
    }
}

impl Dice for LoggingDice<'_> {
    fn rng(&mut self, low: i32, high: i32) -> i32 {
        let result = self.inner.rng(low, high);
        self.log.push(format!("rng({low},{high})={result}"));
        result
    }
    fn rng_float(&mut self, low: f64, high: f64) -> f64 {
        let result = self.inner.rng_float(low, high);
        self.log.push(format!("rng_float({low},{high})={result}"));
        result
    }
    fn one_in(&mut self, chance: i32) -> bool {
        let result = self.inner.one_in(chance);
        self.log.push(format!("one_in({chance})={result}"));
        result
    }
    fn x_in_y(&mut self, x: f64, y: f64) -> bool {
        let result = self.inner.x_in_y(x, y);
        self.log.push(format!("x_in_y({x},{y})={result}"));
        result
    }
    fn dice(&mut self, number: i32, sides: i32) -> i32 {
        let result = self.inner.dice(number, sides);
        self.log.push(format!("dice({number},{sides})={result}"));
        result
    }
    fn roll_remainder(&mut self, value: f64) -> i32 {
        let result = self.inner.roll_remainder(value);
        self.log.push(format!("roll_remainder({value})={result}"));
        result
    }
    fn rng_bits(&mut self) -> u32 {
        let result = self.inner.rng_bits();
        self.log.push(format!("rng_bits()={result}"));
        result
    }
    fn foreign(&mut self, name: &str) -> Option<ForeignCall> {
        let result = self.inner.foreign(name);
        self.log
            .push(format!("foreign({name})={}", result.is_some()));
        result
    }
    fn begin_unit(&mut self, unit: &dyn std::fmt::Display) {
        self.inner.begin_unit(unit);
    }
    fn arbitrary_order(&mut self, what: &str, subject: &str, own: Vec<String>) -> Vec<String> {
        let result = self.inner.arbitrary_order(what, subject, own);
        self.log.push(format!(
            "arbitrary_order({what},{subject})=[{}]",
            result.join(",")
        ));
        result
    }
}
