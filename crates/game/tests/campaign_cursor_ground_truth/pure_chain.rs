//! Wipeout Pure's SINGLE PLAYER chain keeps no position: every screen rests on its first row,
//! Back is one screen, and the race's way out is `Main Menu` (`docs/formats/pure-campaign.md`,
//! "The cursor" and "After a race"). One test per case walked on the original.
//!
//! The scripts assert as they go (`expect`), so a wrong screen or row fails the launch with the
//! line that missed.

use std::path::PathBuf;

use super::{Profile, Value};

/// SINGLE PLAYER is open on its first screen.
const OPEN: &str = "boot; until stage=menu within 3000; select campaign; press cross; \
                    until screen=pure-chain";

/// The autopilot race is over and its end-of-race pages are up. Waits on the race finishing, not
/// on a tick count, so a longer race (the field firing more) cannot leave it still running.
const FINISHED: &str = "ticks 7500; until endrace=other within 4000; ticks 700";

/// The flags that fly the player's craft to the end of a race.
const AUTOPILOT: [&str; 3] = ["--autopilot", "--autopilot-skill", "ace"];

fn pure_image() -> Option<PathBuf> {
    oag_testdata::image("pure-psp-eu.chd")
}

fn at(screen: &str, row: &str) -> String {
    format!("ticks 3; expect screen.id={screen}; expect \"focus={row}\"")
}

/// From SINGLE PLAYER: Tournament, Venom, Alpha, so `Team Selection` is open.
fn to_tournament_team() -> String {
    "press down; press cross; until screen.id=class; press down; press cross; \
     until screen.id=tournament; press cross; until screen=picker; ticks 3"
        .to_string()
}

/// `Main Menu` with no screen over it, and SINGLE PLAYER opened again from it on its first row.
fn reopens_on_the_first_row() -> String {
    format!(
        "ticks 30; expect screen=page; expect page=main; press cross; until screen=pure-chain; {}",
        at("mode", "SINGLE RACE")
    )
}

fn run(profile: &Profile, script: &str, log: &str, args: &[&str]) -> Option<Vec<Value>> {
    let image = pure_image()?;
    let mods = profile.0.join("no-mods");
    Some(profile.drive_with_args(&image, script, log, &mods, args))
}

/// Fresh boot, by pad: each Back from `Team Selection` goes one screen, and every screen it lands
/// on rests on its first row, as does the next SINGLE PLAYER.
#[test]
#[ignore = "needs data/images/pure-psp-eu.chd"]
fn each_back_goes_one_screen_and_rests_on_the_first_row() {
    let profile = Profile::fresh("pure-fresh");
    let script = format!(
        "{OPEN}; {}; {}; press triangle; until screen=pure-chain; {}; press triangle; {}; \
         press triangle; {}; press triangle; {}",
        at("mode", "SINGLE RACE"),
        to_tournament_team(),
        at("tournament", "ALPHA"),
        at("class", "VECTOR"),
        at("mode", "SINGLE RACE"),
        reopens_on_the_first_row(),
    );
    run(&profile, &script, "a.jsonl", &[]);
}

/// The same by the pointer's secondary button and a phone's system Back, through
/// `Track Selection` with a lower row chosen.
#[test]
#[ignore = "needs data/images/pure-psp-eu.chd"]
fn the_pointer_back_goes_one_screen_and_rests_on_the_first_row() {
    let profile = Profile::fresh("pure-pointer");
    let script = format!(
        "{OPEN}; press cross; until screen.id=class; press cross; until screen.id=league; \
         press cross; until screen.id=track; press down; press down; press cross; \
         until screen=picker; ticks 3; click right; until screen=pure-chain; {}; click right; {}; \
         back; {}; click right; {}; click right; {}",
        at("track", "VINETA K"),
        at("league", "ALPHA"),
        at("class", "VECTOR"),
        at("mode", "SINGLE RACE"),
        reopens_on_the_first_row(),
    );
    run(&profile, &script, "a.jsonl", &[]);
}

/// The footer's `Back` is drawn on every chain screen, and clicking or tapping it is one screen.
#[test]
#[ignore = "needs data/images/pure-psp-eu.chd"]
fn the_footers_back_hint_steps_one_screen() {
    let profile = Profile::fresh("pure-hint");
    let back = "draw; click hint triangle";
    let script = format!(
        "{OPEN}; press cross; until screen.id=class; press cross; until screen.id=league; \
         {back}; {}; {back}; {}; {back}; ticks 3; expect screen=page; expect page=main",
        at("class", "VECTOR"),
        at("mode", "SINGLE RACE"),
    );
    run(&profile, &script, "a.jsonl", &[]);
}

/// Zone has no class and no team: its Back from the circuit is the mode screen.
#[test]
#[ignore = "needs data/images/pure-psp-eu.chd"]
fn zone_backs_to_the_mode_screen_and_starts_without_a_team_screen() {
    let profile = Profile::fresh("pure-zone");
    let to_zone = "press down down down; press cross; until screen.id=zonetrack";
    let script = format!(
        "{OPEN}; {to_zone}; {}; press triangle; {}; {to_zone}; press cross; \
         until stage=race within 3000",
        at("zonetrack", "PRO TOZO"),
        at("mode", "SINGLE RACE"),
    );
    run(&profile, &script, "a.jsonl", &[]);
}

/// A tournament race quit from the pause menu lands on `Main Menu`.
#[test]
#[ignore = "needs data/images/pure-psp-eu.chd"]
fn quitting_a_tournament_race_lands_on_the_main_menu() {
    let profile = Profile::fresh("pure-quit");
    let script = format!(
        "{OPEN}; {}; press cross; until stage=race within 3000; ticks 10; escape; \
         until stage=menu; select pause_quit; press cross; {}",
        to_tournament_team(),
        reopens_on_the_first_row(),
    );
    run(&profile, &script, "a.jsonl", &[]);
}

/// A race quit from the pause menu whose profile gained a gate runs `Show Unlocks` first, as the
/// original does on every way out of a race (`ShowUnlocks_Build` against
/// `Unlocks_SnapshotBeforeRace`), and then `Main Menu`. The medal is written mid-race, as the
/// original's was (`docs/formats/pure-campaign.md`, "What the original reveals after a race"): a
/// Championship medal at Venom opens Flash.
#[test]
#[ignore = "needs data/images/pure-psp-eu.chd"]
fn quitting_a_race_shows_what_it_opened_before_the_main_menu() {
    let profile = Profile::fresh("pure-quit-reveal");
    let script = format!(
        "{OPEN}; {}; press cross; until stage=race within 3000; ticks 10; \
         medal tournament/Championship/Venom bronze; escape; until stage=menu; \
         select pause_quit; press cross; ticks 10; expect screen.id=pure-reveal; \
         expect \"title=Flash Class\"; press cross; {}",
        to_tournament_team(),
        reopens_on_the_first_row(),
    );
    run(&profile, &script, "a.jsonl", &[]);
}

/// A pack league's circuit picked in the chain races with a pack craft. On a fresh, locked
/// profile `League Selection` lists Alpha, Delta, Gamma, Omega; the last row of `Team Selection`
/// is the packs' Haironaut.
#[test]
#[ignore = "needs data/images/pure-psp-eu.chd and decrypted Pure packs under data/ (oag_testdata::decrypted_pure_dlc)"]
fn a_pack_leagues_circuit_races_with_a_pack_craft() {
    let Some(decrypted) = oag_testdata::decrypted_pure_dlc() else {
        return;
    };
    let profile = Profile::fresh("pure-pack-race");
    let config = profile.0.join("config/oag");
    std::fs::create_dir_all(&config).expect("a config directory");
    std::fs::write(
        config.join("settings.toml"),
        format!(
            "[dev]\nunlock_everything = false\n[source]\ndlc = [{:?}]\n",
            decrypted.display().to_string()
        ),
    )
    .expect("settings.toml");
    let down = |count: usize| "press down; ticks 4; ".repeat(count);
    let script = format!(
        "{OPEN}; press cross; until screen.id=class; press cross; until screen.id=league; \
         {}; press down; ticks 4; {}; press down; ticks 4; {}; press down; ticks 4; {}; \
         press cross; until screen.id=track; {}; press cross; until screen=picker; \
         ticks 3; {}expect \"focus=HAIRONAUT\"; press cross; until stage=race within 3000; \
         ticks 30",
        at("league", "ALPHA"),
        at("league", "DELTA"),
        at("league", "GAMMA"),
        at("league", "OMEGA"),
        at("track", "BURGERTOWN"),
        down(30),
    );
    run(&profile, &script, "a.jsonl", &[]);
}

/// A finished tournament race, left before the next leg, lands on `Main Menu`.
#[test]
#[ignore = "needs data/images/pure-psp-eu.chd"]
fn leaving_a_finished_tournament_race_lands_on_the_main_menu() {
    let profile = Profile::fresh("pure-finished-tournament");
    let script = format!(
        "{OPEN}; {}; press cross; until stage=race within 3000; {FINISHED}; escape; {}",
        to_tournament_team(),
        reopens_on_the_first_row(),
    );
    run(&profile, &script, "a.jsonl", &AUTOPILOT);
}

/// A finished single race, left through Pure's own pages (`Results`, `All Player Results`
/// and the `Proceed` menu's first row, `Return to Main Menu`), lands on `Main Menu`.
#[test]
#[ignore = "needs data/images/pure-psp-eu.chd"]
fn leaving_a_finished_single_race_lands_on_the_main_menu() {
    let profile = Profile::fresh("pure-finished-single");
    let script = format!(
        "{OPEN}; press cross; until screen.id=class; press cross; until screen.id=league; \
         press cross; until screen.id=track; press cross; until screen=picker; press cross; \
         until stage=race within 3000; {FINISHED}; press cross; ticks 5; press cross; ticks 5; \
         press cross; {}",
        reopens_on_the_first_row(),
    );
    run(&profile, &script, "a.jsonl", &AUTOPILOT);
}

/// `count` Cross taps a few ticks apart: one page of the end-of-race chain each.
fn pages(count: usize) -> String {
    "press cross; ticks 5; ".repeat(count)
}

/// A finished tournament leg's `Proceed` menu: `Next Race`, the first row, starts leg 2 of 4.
/// **Dropping the choice's wiring fails this**: the race would stay on its finished screens.
#[test]
#[ignore = "needs data/images/pure-psp-eu.chd"]
fn next_race_after_a_tournament_leg_starts_the_next_leg() {
    let profile = Profile::fresh("pure-next-leg");
    let script = format!(
        "{OPEN}; {}; press cross; until stage=race within 3000; {FINISHED}; expect tournament=1/4; \
         {}press cross; until tournament=2/4 within 3000; until stage=race within 3000; ticks 30",
        to_tournament_team(),
        pages(4),
    );
    run(&profile, &script, "a.jsonl", &AUTOPILOT);
}

/// The same menu's second row, `Quit Tournament`, ends the series and lands on `Main Menu`.
#[test]
#[ignore = "needs data/images/pure-psp-eu.chd"]
fn quit_tournament_after_a_leg_lands_on_the_main_menu() {
    let profile = Profile::fresh("pure-quit-tournament");
    let script = format!(
        "{OPEN}; {}; press cross; until stage=race within 3000; {FINISHED}; {}press down; \
         press cross; {}",
        to_tournament_team(),
        pages(4),
        reopens_on_the_first_row(),
    );
    run(&profile, &script, "a.jsonl", &AUTOPILOT);
}

/// A finished single race's second row, `Race again`, runs the race again from the grid.
#[test]
#[ignore = "needs data/images/pure-psp-eu.chd"]
fn race_again_after_a_single_race_runs_it_again() {
    let profile = Profile::fresh("pure-race-again");
    let script = format!(
        "{OPEN}; press cross; until screen.id=class; press cross; until screen.id=league; \
         press cross; until screen.id=track; press cross; until screen=picker; press cross; \
         until stage=race within 3000; {FINISHED}; {}press down; press cross; ticks 120",
        pages(2),
    );
    let states = run(&profile, &script, "a.jsonl", &AUTOPILOT).expect("the image is here");
    let ticks: Vec<u64> = states
        .iter()
        .filter_map(|state| state.get("sim_tick").and_then(Value::as_u64))
        .collect();
    let peak = ticks
        .iter()
        .position(|tick| *tick >= 8000)
        .expect("the race ran to its end");
    assert!(
        ticks[peak..].iter().any(|tick| *tick < 600),
        "the race started over after the menu's second row: {:?}",
        &ticks[ticks.len().saturating_sub(5)..]
    );
}

/// A relaunch opens SINGLE PLAYER on its first screen: after an event was started, and over a
/// profile that still holds a position filed for it.
#[test]
#[ignore = "needs data/images/pure-psp-eu.chd"]
fn a_relaunch_opens_single_player_on_the_mode_screen() {
    let profile = Profile::fresh("pure-relaunch");
    let script = format!(
        "{OPEN}; {}; press cross; until stage=race within 3000; ticks 10; escape; \
         until stage=menu; select pause_quit; press cross; ticks 30",
        to_tournament_team(),
    );
    if run(&profile, &script, "a.jsonl", &[]).is_none() {
        return;
    }
    let path = profile.0.join("config/oag/records.toml");
    let text = std::fs::read_to_string(&path).expect("the records file");
    assert!(
        !text.contains("grid = "),
        "starting an event files no position:\n{text}"
    );
    let mut store = oag_game::records::Store::default();
    store.set_campaign_cursor(
        "wipeout pure",
        &oag_game::records::CampaignCursor {
            grid: Some("tournament/Alpha/Venom".to_string()),
            slot: None,
        },
    );
    std::fs::write(&path, toml::to_string_pretty(&store).expect("serialises"))
        .expect("a seeded records file");
    run(
        &profile,
        &format!("{OPEN}; {}", at("mode", "SINGLE RACE")),
        "b.jsonl",
        &[],
    );
}
