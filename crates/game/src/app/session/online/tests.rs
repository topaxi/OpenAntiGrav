use super::suggested_name;

#[test]
fn a_login_name_is_suggested_as_a_player_name() {
    assert_eq!(suggested_name("Zoe.B"), "zoeb");
}

#[test]
fn a_login_name_with_other_letters_suggests_nothing() {
    assert_eq!(suggested_name("zo\u{eb}"), "");
}
