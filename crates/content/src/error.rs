use std::fmt;
use std::path::PathBuf;

/// Why Content could not be loaded.
#[derive(Debug)]
pub enum ContentError {
    /// A Content file could not be read.
    Read(PathBuf, std::io::Error),
    /// A document is not JSON, or an object does not match its Content type.
    Parse(String),
}

impl fmt::Display for ContentError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Read(path, error) => write!(formatter, "{}: {error}", path.display()),
            Self::Parse(message) => formatter.write_str(message),
        }
    }
}

impl std::error::Error for ContentError {}
