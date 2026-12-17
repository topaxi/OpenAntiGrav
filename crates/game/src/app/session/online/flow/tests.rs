use super::*;

const DEFAULT: &str = "default.test";
const HASH: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

fn flow(saved: Saved) -> Flow {
    Flow::new(DEFAULT.into(), "zoe".into(), saved)
}

fn saved(name: &str, address: &str, hash: &str) -> Saved {
    Saved {
        name: name.into(),
        address: address.into(),
        hash: hash.into(),
        host_port: 0,
    }
}

fn ask(field: Field, initial: &str) -> Effect {
    Effect::Ask {
        field,
        initial: initial.into(),
        why: None,
    }
}

#[test]
fn a_fresh_profile_types_only_a_name_and_dials_the_default_lobby() {
    let mut flow = flow(Saved::default());
    assert_eq!(flow.open(), [ask(Field::Name, "zoe")]);
    assert_eq!(
        flow.entered(Field::Name, "zoe"),
        [Effect::Save(saved("zoe", "", "")), Effect::Connect]
    );
    assert_eq!(flow.dial(), ("default.test:60000".into(), String::new()));
}

#[test]
fn the_name_is_not_asked_twice() {
    let mut flow = flow(saved("zoe", "", ""));
    assert_eq!(flow.open(), [Effect::Connect]);
}

#[test]
fn a_welcome_by_the_default_lobby_saves_an_empty_address() {
    let mut flow = flow(saved("zoe", "", ""));
    flow.open();
    assert_eq!(
        flow.welcomed(),
        [Effect::Save(saved("zoe", "", "")), Effect::Hub]
    );
}

#[test]
fn a_saved_address_stays_and_is_dialled_with_its_hash() {
    let mut flow = flow(saved("zoe", "lan.test:7", HASH));
    assert_eq!(flow.open(), [Effect::Connect]);
    assert_eq!(flow.dial(), ("lan.test:7".into(), HASH.into()));
    assert_eq!(
        flow.welcomed()[0],
        Effect::Save(saved("zoe", "lan.test:7", HASH))
    );
}

#[test]
fn an_unreachable_lobby_is_a_screen_and_not_a_keyboard() {
    let mut flow = flow(saved("zoe", "", ""));
    flow.open();
    let shown = flow.failed(Failure::Unreachable);
    assert_eq!(shown, [Effect::Show(Screen::Failed(Failure::Unreachable))]);
    assert_eq!(
        Screen::Failed(Failure::Unreachable).actions(),
        [Action::TryAgain, Action::ChangeLobby]
    );
}

#[test]
fn try_again_dials_the_same_lobby() {
    let mut flow = flow(saved("zoe", "lan.test", HASH));
    flow.open();
    let before = flow.dial();
    flow.failed(Failure::Unreachable);
    let screen = Screen::Failed(Failure::Unreachable);
    assert_eq!(flow.chose(&screen, Action::TryAgain), [Effect::Connect]);
    assert_eq!(flow.dial(), before);
}

#[test]
fn change_lobby_on_the_default_asks_the_address_with_no_way_back_to_offer() {
    let mut flow = flow(saved("zoe", "", ""));
    flow.open();
    flow.failed(Failure::Unreachable);
    let screen = Screen::Failed(Failure::Unreachable);
    assert_eq!(
        flow.chose(&screen, Action::ChangeLobby),
        [ask(Field::Address, "")]
    );
}

#[test]
fn another_lobby_can_be_joined_and_the_default_restored() {
    let mut flow = flow(saved("zoe", "", ""));
    flow.open();
    flow.failed(Failure::Unreachable);
    assert_eq!(
        flow.entered(Field::Address, "other.test"),
        [ask(Field::Hash, "")]
    );
    assert_eq!(flow.entered(Field::Hash, ""), [Effect::Connect]);
    assert_eq!(flow.dial(), ("other.test:60000".into(), String::new()));
    assert_eq!(
        flow.welcomed()[0],
        Effect::Save(saved("zoe", "other.test", ""))
    );
    // The ONLINE page's LOBBY row offers the way back from that lobby.
    let screen = Screen::Lobby {
        to_default: true,
        name: true,
    };
    assert_eq!(flow.open_lobby(), [Effect::Show(screen.clone())]);
    assert_eq!(
        flow.chose(&screen, Action::DefaultLobby),
        [Effect::Save(saved("zoe", "", "")), Effect::Connect]
    );
    assert_eq!(flow.dial().0, "default.test:60000");
}

#[test]
fn a_typed_lobby_that_never_welcomes_is_not_remembered() {
    let mut flow = flow(saved("zoe", "", ""));
    flow.open();
    flow.entered(Field::Address, "typo.test");
    flow.entered(Field::Hash, "");
    flow.failed(Failure::Unreachable);
    let Effect::Save(kept) = &flow.entered(Field::Name, "zed")[0] else {
        panic!("a name is saved at once");
    };
    assert_eq!(kept.address, "");
}

#[test]
fn an_empty_address_or_the_default_spelled_out_is_the_default() {
    for typed in ["", "DEFAULT.test", "default.test:60000"] {
        let mut flow = flow(saved("zoe", "other.test", HASH));
        assert_eq!(
            flow.entered(Field::Address, typed),
            [Effect::Save(saved("zoe", "", "")), Effect::Connect],
            "{typed:?}"
        );
    }
}

#[test]
fn backing_out_returns_where_the_question_came_from() {
    let mut start = flow(Saved::default());
    start.open();
    assert_eq!(start.cancelled(), [Effect::Leave]);

    let mut failed = flow(saved("zoe", "other.test", ""));
    failed.open();
    failed.failed(Failure::Unreachable);
    let screen = Screen::Failed(Failure::Unreachable);
    assert_eq!(failed.cancelled(), [Effect::Show(screen.clone())]);
    let lobby = Screen::Lobby {
        to_default: true,
        name: false,
    };
    assert_eq!(
        failed.chose(&screen, Action::ChangeLobby),
        [Effect::Show(lobby.clone())]
    );
    assert_eq!(
        failed.chose(&lobby, Action::Back),
        [Effect::Show(screen.clone())]
    );
    assert_eq!(failed.chose(&screen, Action::Back), [Effect::Leave]);

    let mut hub = flow(saved("zoe", "other.test", ""));
    hub.open();
    hub.welcomed();
    assert_eq!(hub.cancelled(), [Effect::Hub]);
    let lobby = Screen::Lobby {
        to_default: true,
        name: true,
    };
    assert_eq!(hub.chose(&lobby, Action::Back), [Effect::Hub]);
}

#[test]
fn a_refused_name_asks_for_another_with_the_reason() {
    let mut flow = flow(saved("zoe", "", ""));
    flow.open();
    let why = Failure::Name("that name is in use".into());
    assert_eq!(
        flow.failed(why.clone()),
        [Effect::Ask {
            field: Field::Name,
            initial: "zoe".into(),
            why: Some(why.clone()),
        }]
    );
    assert_eq!(flow.cancelled(), [Effect::Show(Screen::Failed(why))]);
}

#[test]
fn a_hash_that_is_none_is_asked_again_as_typed() {
    let mut flow = flow(saved("zoe", "", ""));
    flow.entered(Field::Address, "other.test");
    assert_eq!(
        flow.entered(Field::Hash, "abc"),
        [Effect::Ask {
            field: Field::Hash,
            initial: "abc".into(),
            why: None,
        }]
    );
}

#[test]
fn the_lobby_row_hides_the_default_it_is_on_and_still_asks_the_name() {
    let mut flow = flow(saved("zoe", "", ""));
    flow.open();
    flow.welcomed();
    let screen = Screen::Lobby {
        to_default: false,
        name: true,
    };
    assert_eq!(flow.open_lobby(), [Effect::Show(screen.clone())]);
    assert_eq!(screen.actions(), [Action::EnterAddress, Action::Name]);
    assert_eq!(flow.chose(&screen, Action::Name), [ask(Field::Name, "zoe")]);
}

#[test]
fn an_address_backed_out_of_at_the_certificate_is_not_taken() {
    let mut flow = flow(saved("zoe", "", ""));
    flow.open();
    flow.failed(Failure::Unreachable);
    flow.entered(Field::Address, "half.test");
    assert_eq!(
        flow.cancelled(),
        [Effect::Show(Screen::Failed(Failure::Unreachable))]
    );
    assert_eq!(flow.shown(), "default.test");
    assert_eq!(flow.dial().0, "default.test:60000");
}

#[test]
fn a_hash_left_beside_an_empty_address_does_not_pin_the_default_lobby() {
    let mut flow = flow(saved("zoe", "", HASH));
    flow.open();
    assert_eq!(flow.dial(), ("default.test:60000".into(), String::new()));
}

#[test]
fn the_failure_screens_change_lobby_restores_the_default() {
    let mut flow = flow(saved("zoe", "other.test", HASH));
    flow.open();
    flow.failed(Failure::Unreachable);
    let failed = Screen::Failed(Failure::Unreachable);
    let lobby = Screen::Lobby {
        to_default: true,
        name: false,
    };
    assert_eq!(
        flow.chose(&failed, Action::ChangeLobby),
        [Effect::Show(lobby.clone())]
    );
    assert_eq!(
        flow.chose(&lobby, Action::DefaultLobby),
        [Effect::Save(saved("zoe", "", "")), Effect::Connect]
    );
    assert_eq!(flow.dial(), ("default.test:60000".into(), String::new()));
}
