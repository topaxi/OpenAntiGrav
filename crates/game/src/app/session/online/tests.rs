use super::suggested_name;
use crate::settings::Player;

fn player(name: &str) -> Player {
    Player {
        name: name.into(),
        tag: String::new(),
    }
}

#[test]
fn the_lobby_name_question_opens_on_the_stored_player_name() {
    assert_eq!(suggested_name(&player("Zoe-7"), "login"), "zoe-7");
}

#[test]
fn with_no_player_name_the_login_name_is_the_default() {
    assert_eq!(suggested_name(&player(""), "zoe.b"), "zoe.b");
}

#[test]
fn a_login_name_the_lobby_would_refuse_is_not_suggested() {
    assert_eq!(suggested_name(&player(""), "zo\u{eb}"), "");
}
