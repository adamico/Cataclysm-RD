//! Why a recorded case or a layout could not be read.

use std::fmt;
use std::path::PathBuf;

/// Why a recorded case or a layout could not be read.
#[derive(Debug)]
pub enum HarnessError {
    /// The file could not be read.
    Read(PathBuf, std::io::Error),
    /// The file's content is malformed.
    Parse(String),
}

impl fmt::Display for HarnessError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Read(path, error) => write!(formatter, "{}: {error}", path.display()),
            Self::Parse(message) => formatter.write_str(message),
        }
    }
}

impl std::error::Error for HarnessError {}
