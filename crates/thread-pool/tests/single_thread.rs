//! `SingleThread` through the `ThreadPool` seam.

use dice::{BaselineDice, Dice, SplitMix64};
use thread_pool::{SingleThread, ThreadPool};

#[test]
fn runs_every_task_once_and_returns_the_outputs_in_task_order() {
    let mut dice = BaselineDice::new(SplitMix64(7));
    let outputs = SingleThread.run_all(&[3, 1, 2], &mut dice, &|task: &i32, _: &mut dyn Dice| {
        task * 10
    });
    assert_eq!(outputs, vec![30, 10, 20]);
}

#[test]
fn hands_the_tasks_the_dice_one_after_another_in_task_order() {
    let mut dice = BaselineDice::new(SplitMix64(7));
    let drawn = SingleThread.run_all(&[(), (), ()], &mut dice, &|(): &(), dice: &mut dyn Dice| {
        dice.rng(0, 1_000_000)
    });
    let mut replayed = BaselineDice::new(SplitMix64(7));
    let expected: Vec<i32> = (0..3).map(|_| replayed.rng(0, 1_000_000)).collect();
    assert_eq!(drawn, expected);
}
