use std::fmt;
use std::path::PathBuf;

/// Why Content could not be loaded.
#[derive(Debug)]
pub enum ContentError {
    /// A Content file could not be read.
    Read(PathBuf, std::io::Error),
    /// A document is not JSON, or an object does not match its Content type.
    Parse(String),
    /// A string id is defined twice.
    DuplicateId(String),
    /// The null id is missing, or not the first in load order.
    NullIdNotFirst(String),
    /// A string id names nothing that was loaded.
    UnknownId(String),
    /// There are more objects than int ids.
    TooManyIds,
}

impl fmt::Display for ContentError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Read(path, error) => write!(formatter, "{}: {error}", path.display()),
            Self::Parse(message) => formatter.write_str(message),
            Self::DuplicateId(id) => write!(formatter, "{id} is defined twice"),
            Self::NullIdNotFirst(id) => write!(formatter, "{id} must come first (int id 0)"),
            Self::UnknownId(id) => write!(formatter, "unknown id {id}"),
            Self::TooManyIds => formatter.write_str("more objects than int ids"),
        }
    }
}

impl std::error::Error for ContentError {}
