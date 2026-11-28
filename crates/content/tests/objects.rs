//! Finding a context's objects in Content documents.

use content::{ContentDirectory, ContentError, objects_of_type};
use serde::Deserialize;

#[derive(Debug, Deserialize, PartialEq)]
struct Named {
    id: String,
}

fn named(id: &str) -> Named {
    Named { id: id.to_owned() }
}

#[test]
fn keeps_only_the_asked_type_in_load_order() {
    let first = r#"[{"type":"field_type","id":"a"},{"type":"other","id":"x"},{"type":"field_type","id":"b"}]"#;
    let second = r#"{"type":"field_type","id":"c"}"#;
    let objects: Vec<Named> = objects_of_type(&[first, second], "field_type").unwrap();
    assert_eq!(objects, vec![named("a"), named("b"), named("c")]);
}

#[test]
fn an_object_that_does_not_fit_its_type_is_an_error() {
    let document = r#"[{"type":"field_type","name":"no id"}]"#;
    let result: Result<Vec<Named>, _> = objects_of_type(&[document], "field_type");
    assert!(matches!(result, Err(ContentError::Parse(_))));
}

#[test]
fn a_missing_file_is_a_read_error() {
    let directory = ContentDirectory::new("/nonexistent/content");
    let result: Result<Vec<Named>, _> = directory.objects("json/field_type.json", "field_type");
    assert!(matches!(result, Err(ContentError::Read(..))));
}
