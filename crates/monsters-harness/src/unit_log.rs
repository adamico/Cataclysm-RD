use std::fmt;

use dice::{Dice, ForeignCall};

/// Dice that keep the key of every replay unit begun, in order, and draw from `inner`.
pub struct UnitLog<'inner> {
    inner: &'inner mut dyn Dice,
    /// The key of every unit begun, in order.
    pub units: Vec<String>,
}

impl<'inner> UnitLog<'inner> {
    /// Wraps `inner`, with no unit begun yet.
    pub fn new(inner: &'inner mut dyn Dice) -> Self {
        Self {
            inner,
            units: Vec::new(),
        }
    }
}

impl Dice for UnitLog<'_> {
    fn rng(&mut self, low: i32, high: i32) -> i32 {
        self.inner.rng(low, high)
    }

    fn rng_float(&mut self, low: f64, high: f64) -> f64 {
        self.inner.rng_float(low, high)
    }

    fn one_in(&mut self, chance: i32) -> bool {
        self.inner.one_in(chance)
    }

    fn x_in_y(&mut self, x: f64, y: f64) -> bool {
        self.inner.x_in_y(x, y)
    }

    fn dice(&mut self, number: i32, sides: i32) -> i32 {
        self.inner.dice(number, sides)
    }

    fn roll_remainder(&mut self, value: f64) -> i32 {
        self.inner.roll_remainder(value)
    }

    fn foreign(&mut self, name: &str) -> Option<ForeignCall> {
        self.inner.foreign(name)
    }

    fn begin_unit(&mut self, unit: &dyn fmt::Display) {
        self.units.push(unit.to_string());
        self.inner.begin_unit(unit);
    }

    fn arbitrary_order(&mut self, what: &str, subject: &str, own: Vec<String>) -> Vec<String> {
        self.inner.arbitrary_order(what, subject, own)
    }
}
