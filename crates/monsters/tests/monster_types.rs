//! Loading monster types from **Content**: the loader's contract for the
//! abstract types and copy-from chains the Baseline never gets wrong.

use monsters::{MonsterTypeId, MonsterTypes};

#[test]
fn an_abstract_type_is_not_a_monster_type() {
    let document = r#"[ { "type": "MONSTER", "abstract": "base" } ]"#;
    let types = MonsterTypes::load_json(&[document]).unwrap();

    assert!(types.get(&MonsterTypeId("base".to_owned())).is_none());
}

#[test]
fn copying_from_an_undefined_type_fails_to_load() {
    let document = r#"[ { "type": "MONSTER", "id": "orphan", "copy-from": "nobody" } ]"#;

    assert!(MonsterTypes::load_json(&[document]).is_err());
}

#[test]
fn a_type_that_copies_from_itself_fails_to_load() {
    let document = r#"[
        { "type": "MONSTER", "id": "first", "copy-from": "second" },
        { "type": "MONSTER", "abstract": "second", "copy-from": "first" }
    ]"#;

    assert!(MonsterTypes::load_json(&[document]).is_err());
}

#[test]
fn a_long_copy_from_chain_loads() {
    let links: Vec<String> = (1..100)
        .map(|link| {
            format!(
                r#"{{ "type": "MONSTER", "abstract": "link{link}", "copy-from": "link{}" }}"#,
                link - 1
            )
        })
        .collect();
    let document = format!(
        r#"[ {{ "type": "MONSTER", "abstract": "link0" }}, {}, {{ "type": "MONSTER", "id": "end", "copy-from": "link99" }} ]"#,
        links.join(", ")
    );

    assert!(MonsterTypes::load_json(&[&document]).is_ok());
}
