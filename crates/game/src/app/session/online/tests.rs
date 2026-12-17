use super::suggested_name;

#[test]
fn a_login_name_is_suggested_as_a_player_name() {
    assert_eq!(suggested_name("Zoe.B"), "zoeb");
    assert_eq!(suggested_name("zoë"), "zoe");
}
