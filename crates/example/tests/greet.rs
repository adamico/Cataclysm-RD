//! `greet` through the public API.

use example::greet;

#[test]
fn greets_by_name() {
    assert_eq!(greet("Ada").text(), "Hello, Ada!");
}

#[test]
fn greets_the_world_when_name_is_blank() {
    assert_eq!(greet("  ").text(), "Hello, world!");
}
