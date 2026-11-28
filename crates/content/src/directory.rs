use std::path::{Path, PathBuf};

use serde::de::DeserializeOwned;

use crate::error::ContentError;
use crate::objects::objects_of_type;

/// A Content directory: the Baseline's `data/`, holding `json/` and `mods/`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ContentDirectory {
    root: PathBuf,
}

impl ContentDirectory {
    /// The Content directory at `root`.
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    /// Where it is.
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// The objects of `type_name` in one file, `file` relative to the directory.
    ///
    /// # Errors
    ///
    /// When the file can't be read, or [`objects_of_type`] fails on it.
    pub fn objects<T: DeserializeOwned>(
        &self,
        file: &str,
        type_name: &str,
    ) -> Result<Vec<T>, ContentError> {
        let path = self.root.join(file);
        let document =
            std::fs::read_to_string(&path).map_err(|error| ContentError::Read(path, error))?;
        objects_of_type(&[&document], type_name)
    }
}
