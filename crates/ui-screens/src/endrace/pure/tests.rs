use super::*;

const SINGLE: Plan = Plan {
    zone: false,
    field: true,
    tournament: None,
};
const LEG: Plan = Plan {
    zone: false,
    field: true,
    tournament: Some(Leg::HasNext),
};
const LAST: Plan = Plan {
    zone: false,
    field: true,
    tournament: Some(Leg::Last),
};

fn walk(plan: &Plan) -> Vec<Page> {
    let mut flow = Flow::new(plan);
    let mut seen = vec![flow.page()];
    while !flow.on_menu() {
        assert_eq!(flow.press(Press::Confirm), None);
        seen.push(flow.page());
    }
    seen
}

#[test]
fn a_single_race_ends_on_the_proceed_menu_with_three_rows() {
    assert_eq!(
        walk(&SINGLE),
        [Page::Results, Page::AllPlayers, Page::Save, Page::Proceed]
    );
    assert_eq!(
        SINGLE.choices(),
        [
            Choice::ReturnToMainMenu,
            Choice::RaceAgain,
            Choice::NextRace
        ]
    );
}

#[test]
fn a_leg_with_a_leg_to_go_offers_next_race_and_quit_on_its_standings() {
    assert_eq!(
        walk(&LEG),
        [
            Page::Results,
            Page::AllPlayers,
            Page::RaceStanding,
            Page::TournamentStanding
        ]
    );
    assert_eq!(LEG.menu_page(), Page::TournamentStanding);
    let mut flow = Flow::new(&LEG);
    while !flow.on_menu() {
        flow.press(Press::Confirm);
    }
    assert_eq!(flow.press(Press::Confirm), Some(Choice::NextRace));
    flow.press(Press::Down);
    assert_eq!(flow.press(Press::Confirm), Some(Choice::QuitTournament));
}

#[test]
fn the_last_leg_goes_on_to_the_medal_and_the_save() {
    assert_eq!(
        walk(&LAST),
        [
            Page::Results,
            Page::AllPlayers,
            Page::RaceStanding,
            Page::TournamentStanding,
            Page::EndTournament,
            Page::Save,
            Page::Proceed
        ]
    );
    assert_eq!(LAST.choices(), [Choice::ReturnToMainMenu]);
}

#[test]
fn a_zone_run_opens_on_its_own_table() {
    let zone = Plan {
        zone: true,
        field: false,
        tournament: None,
    };
    assert_eq!(walk(&zone), [Page::ZoneResults, Page::Save, Page::Proceed]);
}

#[test]
fn the_cursor_wraps_and_only_moves_on_the_menu() {
    let mut flow = Flow::new(&SINGLE);
    flow.press(Press::Down);
    assert_eq!(flow.cursor(), 0, "no menu on the first page");
    while !flow.on_menu() {
        flow.press(Press::Confirm);
    }
    flow.press(Press::Up);
    assert_eq!(flow.cursor(), 2);
    flow.press(Press::Down);
    assert_eq!(flow.cursor(), 0);
}
