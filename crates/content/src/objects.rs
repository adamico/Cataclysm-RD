use serde::de::DeserializeOwned;
use serde_json::Value;

use crate::error::ContentError;

const TYPE_KEY: &str = "type";

/// Deserializes every object whose `"type"` is `type_name`, from each document
/// in turn and in file order: the load order that int ids follow.
///
/// A document is one JSON object or an array of them.
///
/// # Errors
///
/// When a document is not JSON, or a matching object does not deserialize into `T`.
pub fn objects_of_type<T: DeserializeOwned>(
    documents: &[&str],
    type_name: &str,
) -> Result<Vec<T>, ContentError> {
    let mut objects = Vec::new();
    for document in documents {
        let parsed: Value = serde_json::from_str(document)
            .map_err(|error| ContentError::Parse(error.to_string()))?;
        let candidates = match parsed {
            Value::Array(array) => array,
            single => vec![single],
        };
        for candidate in candidates {
            if candidate.get(TYPE_KEY).and_then(Value::as_str) != Some(type_name) {
                continue;
            }
            let object = serde_json::from_value(candidate)
                .map_err(|error| ContentError::Parse(format!("{type_name}: {error}")))?;
            objects.push(object);
        }
    }
    Ok(objects)
}
