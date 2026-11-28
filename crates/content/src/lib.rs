//! Loading **Content**: finding BN's JSON files and handing each context the
//! objects of one `"type"`, deserialized into that context's own Content types.
//!
//! A context never walks raw JSON. It derives `serde::Deserialize` on its
//! Content types and asks this crate for the objects of its type, and for the
//! int ids those objects get in load order ([`IntIds`]).

mod directory;
mod error;
mod int_ids;
mod objects;

pub use directory::ContentDirectory;
pub use error::ContentError;
pub use int_ids::IntIds;
pub use objects::objects_of_type;
