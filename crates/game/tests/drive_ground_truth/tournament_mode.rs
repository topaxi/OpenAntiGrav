//! The network RACE page's Tournament mode and its `RACES` row, through the real session
//! (`docs/networking/tournament.md`, "The room form").

use super::{drive, hd};

/// A LAN host's page shows `RACES` under Tournament alone, opening on four; Racebox after it,
/// with Tournament still saved, has no such row and races a Single Race.
#[test]
#[ignore = "needs an HD Fury disc image in data/images/"]
fn only_a_network_page_offers_tournament_and_its_races_row() {
    let Some(image) = hd() else {
        return;
    };
    // Before any network page has been open: nothing has filled the row yet.
    let fresh = drive(
        &image,
        "tournament-mode-racebox",
        "boot; select racebox; press cross; until page=race; ticks 30; expect rows!=RACES",
        None,
    );
    assert!(fresh.output.status.success(), "{}", fresh.why_not_success());
    let run = drive(
        &image,
        "tournament-mode",
        "boot; until stage=menu within 3000; ticks 100; press right; ticks 40; press right; \
         ticks 40; press cross; ticks 60; select multiplayer_lan; press cross; \
         until page=lan within 600; ticks 30; select lan_host; press cross; \
         until page=race within 3000; ticks 60; expect rows!=RACES; set race.mode=tournament; \
         ticks 30; expect rows=RACES; screenshot host.png; press circle; ticks 60; \
         press circle; ticks 60; press circle; ticks 60; press left; \
         ticks 40; press cross; until page=race within 600; ticks 60; expect rows!=RACES; \
         select launch_race; press cross; until screen=picker within 600; ticks 30; press cross; \
         until screen.id=ship-select within 600; ticks 30; press cross; \
         until stage=race within 6000; expect race.mode=single_race",
        None,
    );
    assert!(run.output.status.success(), "{}", run.why_not_success());
    let races_value = run
        .states
        .iter()
        .filter_map(|state| state["screen"]["rows"].as_array())
        .flatten()
        .find(|row| row["label"] == "RACES")
        .map(|row| row["value"].clone());
    assert_eq!(races_value, Some("4".into()), "the row's opening value");
}
