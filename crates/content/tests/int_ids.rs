//! Assigning int ids to a context's objects in load order.

use content::{ContentError, IntIds};

#[test]
fn int_ids_follow_load_order_from_the_null_id() {
    let ids = IntIds::assign(["none", "fire", "smoke"], "none").unwrap();
    assert_eq!(ids.get("none"), Some(0));
    assert_eq!(ids.get("fire"), Some(1));
    assert_eq!(ids.get("smoke"), Some(2));
    assert_eq!(ids.get("acid"), None);
}

#[test]
fn a_string_id_defined_twice_is_an_error() {
    let result = IntIds::assign(["none", "fire", "fire"], "none");
    assert!(matches!(result, Err(ContentError::DuplicateId(id)) if id == "fire"));
}

#[test]
fn the_null_id_must_come_first() {
    let result = IntIds::assign(["fire", "none"], "none");
    assert!(matches!(result, Err(ContentError::NullIdNotFirst(id)) if id == "none"));
    let missing = IntIds::assign(["fire"], "none");
    assert!(matches!(missing, Err(ContentError::NullIdNotFirst(_))));
}

#[test]
fn resolving_an_unknown_string_id_is_an_error() {
    let ids = IntIds::assign(["none", "fire"], "none").unwrap();
    assert_eq!(ids.resolve("fire").unwrap(), 1);
    assert!(matches!(ids.resolve("acid"), Err(ContentError::UnknownId(id)) if id == "acid"));
}
