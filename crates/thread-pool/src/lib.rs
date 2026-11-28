//! The thread-pool seam: **Machinery** that runs independent tasks, such as
//! planning every monster from one snapshot.
//!
//! A task gets a `&mut dyn Dice` for its draws, and each task starts its own
//! replay unit (ADR 0004), so a replay source serves its draws by key whatever
//! order the tasks run in. [`SingleThread`] runs them one after another on the
//! caller's thread, handing each the caller's dice: that is how the Reference
//! build plans (ADR 0007). A pool that runs tasks on several threads needs a
//! dice source per thread, and comes with the first such source.

mod pool;

pub use pool::{SingleThread, ThreadPool};
