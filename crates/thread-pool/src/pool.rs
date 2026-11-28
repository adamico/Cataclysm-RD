use dice::Dice;

/// Runs a task for every item, and returns the outputs in item order.
///
/// Tasks must not depend on each other: each reads only its item and what
/// the task shares (`Sync`), so any order or any number of threads gives the
/// same outputs.
pub trait ThreadPool {
    /// Runs `task` once for every item of `tasks`, with dice for its draws.
    fn run_all<Task, Output>(
        &self,
        tasks: &[Task],
        dice: &mut dyn Dice,
        task: &(dyn Fn(&Task, &mut dyn Dice) -> Output + Sync),
    ) -> Vec<Output>
    where
        Task: Sync,
        Output: Send;
}

/// Runs every task on the caller's thread, in item order, with the caller's dice.
#[derive(Copy, Clone, Debug, Default)]
pub struct SingleThread;

impl ThreadPool for SingleThread {
    fn run_all<Task, Output>(
        &self,
        tasks: &[Task],
        dice: &mut dyn Dice,
        task: &(dyn Fn(&Task, &mut dyn Dice) -> Output + Sync),
    ) -> Vec<Output>
    where
        Task: Sync,
        Output: Send,
    {
        tasks.iter().map(|item| task(item, dice)).collect()
    }
}
