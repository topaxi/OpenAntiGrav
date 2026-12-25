//! The loader takes the whole of the file the schema is checked against
//! (`crates/schema/tests/shipped_schema.rs`).

use oag_livery::user_skin::info;

#[test]
fn the_fixture_is_read_whole() {
    let (info, problems) = info::parse(include_str!("fixtures/skin.toml"));

    assert_eq!(problems, Vec::<String>::new());
    assert_eq!(info.name.as_deref(), Some("Night Run"));
    assert_eq!(info.author.as_deref(), Some("A N Other"));
    assert_eq!(info.team.as_deref(), Some("Feisar"));
    assert!(info.normal && info.eliminator && info.description.is_some());
}

#[test]
fn the_example_beside_a_template_is_read_whole() {
    let (info, problems) = info::parse(&info::example("Mine", "Feisar", "wipeout-pure"));

    assert_eq!(problems, Vec::<String>::new());
    assert_eq!(info.name.as_deref(), Some("Mine"));
    assert_eq!(info.author, None);
}
