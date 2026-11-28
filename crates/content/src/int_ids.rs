use std::collections::HashMap;

use crate::error::ContentError;

/// The int ids of one Content type: each string id's place in load order,
/// with the type's null id first, at int id 0.
#[derive(Clone, Debug, Default)]
pub struct IntIds {
    by_string_id: HashMap<String, u16>,
}

impl IntIds {
    /// Gives each string id, in load order, the next int id from 0.
    ///
    /// # Errors
    ///
    /// When a string id comes twice, when `null_id` is not the first, or when
    /// there are more string ids than int ids.
    pub fn assign<'id>(
        string_ids: impl IntoIterator<Item = &'id str>,
        null_id: &str,
    ) -> Result<Self, ContentError> {
        let mut by_string_id = HashMap::new();
        for (index, string_id) in string_ids.into_iter().enumerate() {
            let int_id = u16::try_from(index).map_err(|_| ContentError::TooManyIds)?;
            if by_string_id.insert(string_id.to_owned(), int_id).is_some() {
                return Err(ContentError::DuplicateId(string_id.to_owned()));
            }
        }
        if by_string_id.get(null_id) != Some(&0) {
            return Err(ContentError::NullIdNotFirst(null_id.to_owned()));
        }
        Ok(Self { by_string_id })
    }

    /// The int id of `string_id`, if it was assigned one.
    pub fn get(&self, string_id: &str) -> Option<u16> {
        self.by_string_id.get(string_id).copied()
    }

    /// The int id of `string_id`.
    ///
    /// # Errors
    ///
    /// When `string_id` was not assigned one.
    pub fn resolve(&self, string_id: &str) -> Result<u16, ContentError> {
        self.get(string_id)
            .ok_or_else(|| ContentError::UnknownId(string_id.to_owned()))
    }
}
