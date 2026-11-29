//! Rusted Dawn's own checks on the Engine's code: no BN provenance in docs, every Quirk recorded in an ADR, public names drawn from the glossaries, and each agent role kept to its files.

mod bn_provenance;
mod error;
mod finding;
mod quirks;
mod roles;
mod source;
mod vocabulary;
mod words;
mod workspace;

pub use bn_provenance::{BnSymbols, check_bn_provenance};
pub use error::Error;
pub use finding::{Check, Finding};
pub use quirks::check_quirks;
pub use roles::{Commit, check_roles, commits_in, current_branch, is_relay_branch};
pub use vocabulary::{Vocabulary, check_vocabulary};
pub use workspace::{Crate, Workspace};
