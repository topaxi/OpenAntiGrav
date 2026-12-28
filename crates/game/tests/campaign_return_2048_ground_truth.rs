//! Leaving an event launched off the 2048 campaign map lands back on the map, on the raced
//! event, driven through the windowed session (`oag-game --drive`, no window)
//! (`docs/ui/endrace-2048.md`, "Back to the campaign map").
//!
//! The profile holds a medal on `2048 - Event 1`, so `Event 2` is reached and can be raced:
//! the map opens on `Event 1`, and a return that lost the cursor reads as that.
//!
//! ```sh
//! OAG_REQUIRE_GAME_DATA=1 cargo nextest run -p oag-game --run-ignored all \
//!     -E 'test(/^campaign_return_2048_ground_truth::/)'
//! ```

use crate::front_end_seed::{PIN, assert_pinned};
use std::path::Path;
use std::process::Command;

use oag_testdata::scratch::{self, TempDir};

/// From launch to the single-player map.
const TO_MAP: &str = r#"
    until frontend="Boot Intro Movie" within 600; press start
    until frontend=TitleScreen within 600; press cross
    until frontend=GameModeChoice within 600; press cross
    until frontend=newFEshell within 600
"#;

/// From launch to the mode grid.
const TO_GRID: &str = r#"
    until frontend="Boot Intro Movie" within 600; press start
    until frontend=TitleScreen within 600; press cross
    until frontend=GameModeChoice within 600
"#;

/// From the map on `Event 1` into `Event 2`'s race.
const RACE_EVENT_2: &str = r#"
    press right
    until map_event="2048 - Event 2"
    press cross; until event_card=0 within 600; press cross
    until stage=race within 6000
"#;

/// From `Event 2`'s green light to its end pages, with `--autopilot` (a time trial that
/// finishes near sim tick 8530). `ticks` runs unpaced, while `until` holds each tick to real
/// time, so all but the finish is run by `ticks`. A finish that comes earlier than the
/// count is no failure (the end pages wait for a press); a later one only costs real time.
const TO_END_PAGES: &str = "ticks 8400; until endrace=other within 30000";

const BACK_ON_EVENT_2: &str = r#"
    until stage=frontend within 600
    expect frontend=newFEshell map_event="2048 - Event 2"
"#;

/// The pause menu's row `row`, confirmed: the dialog opens with its cross selected.
fn from_pause(row: &str) -> String {
    format!(
        "ticks 120; press start; ticks 60; select {row}; press cross; ticks 60
         press left; ticks 5; press cross; ticks 60"
    )
}

/// `$OAG_OVERRIDES` holding the disc's own grid with `grid0_4_2`'s circuit renamed to one no
/// source has, so that cell's launch is refused before any load.
fn unraceable_tier_cell(source: &Path) -> TempDir {
    let mut archives = oag_assets::Archives::open(&source.display().to_string(), oag_2048::TITLE)
        .expect("the 2048 archives");
    let text = |archives: &mut oag_assets::Archives, name: &str| {
        let blob = archives.read_name(name).expect(name);
        oag_tables::fexml::text(&blob).expect(name)
    };
    let definition = text(&mut archives, r"Data\Plugins\grids\Definition.xml");
    let (name, grid) = oag_tables::race_campaign::definition_entries(&definition)
        .into_iter()
        .map(|name| {
            let grid = text(&mut archives, &name);
            (name, grid)
        })
        .find(|(_, grid)| grid.contains("grid0_4_2"))
        .expect("the grid holding grid0_4_2");
    let cell = oag_tables::race_campaign::from_blob(grid.as_bytes())
        .expect("the grid parses")
        .cells
        .into_iter()
        .find(|cell| cell.name == "grid0_4_2")
        .expect("grid0_4_2");
    let track = cell.track.expect("a circuit");
    let dir = scratch::dir("campaign-return-unraceable");
    let file = dir
        .join("wipeout-2048")
        .join(name.replace('\\', "/").trim_start_matches('/'));
    std::fs::create_dir_all(file.parent().expect("a parent")).expect("the override directory");
    std::fs::write(
        &file,
        grid.replace(&format!("\"{track}\""), "\"No_Such_Track\""),
    )
    .expect("the override");
    dir
}

/// A scratch profile, and the flags every run of it takes.
struct Profile(TempDir, &'static [&'static str]);

impl Profile {
    fn new(label: &str) -> Self {
        let dir = scratch::dir(label);
        std::fs::create_dir_all(dir.join("config/oag")).expect("the profile directory");
        std::fs::write(
            dir.join("config/oag/records.toml"),
            "[[campaign]]\ntitle = \"wipeout 2048\"\ncell = \"2048 - event 1\"\n\
             best_medal = \"gold\"\nbest_points = 3\n",
        )
        .expect("the seeded medal");
        Self(dir, &[])
    }

    /// Starts the profile at `xp`. The records file keeps its scalar before its tables.
    fn seed_xp(&self, xp: u32) {
        let path = self.0.join("config/oag/records.toml");
        let rows = std::fs::read_to_string(&path).expect("the seeded profile");
        std::fs::write(&path, format!("xp = {xp}\n\n{rows}")).expect("the seeded XP");
    }

    /// Runs `script` against `source`; the drive's own `expect`s are the assertions.
    fn drive(&self, source: &Path, autopilot: bool, script: &str) {
        self.drive_overridden(source, None, autopilot, script);
    }

    /// [`Self::drive`], answering what the run logged.
    fn drive_logged(&self, source: &Path, autopilot: bool, script: &str) -> String {
        self.run(source, None, autopilot, script)
    }

    /// [`Self::drive`] with the player's override directory at `overrides`.
    fn drive_overridden(
        &self,
        source: &Path,
        overrides: Option<&Path>,
        autopilot: bool,
        script: &str,
    ) {
        self.run(source, overrides, autopilot, script);
    }

    fn run(
        &self,
        source: &Path,
        overrides: Option<&Path>,
        autopilot: bool,
        script: &str,
    ) -> String {
        let mut command = Command::new(env!("CARGO_BIN_EXE_oag-game"));
        command
            .arg(source)
            .args([
                "--no-audio",
                "--no-soundtrack",
                "--no-effects",
                "--no-intro",
            ])
            .args(autopilot.then_some("--autopilot"))
            .args(self.1)
            .args(["--drive", script])
            .arg("--state-log")
            .arg(self.0.join("state.jsonl"))
            .env("RUST_LOG", "info,oag_game=debug,oag_raceplay=debug")
            .env("XDG_CONFIG_HOME", self.0.join("config"))
            .env("XDG_DATA_HOME", self.0.join("data"))
            .env("XDG_STATE_HOME", self.0.join("state"))
            .env("OAG_TRACKS", self.0.join("no-tracks"))
            .env("OAG_MODS", self.0.join("no-mods"))
            .env(PIN.0, PIN.1)
            .env(
                "OAG_OVERRIDES",
                overrides.map_or_else(|| self.0.join("no-overrides"), Path::to_path_buf),
            )
            .current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))
            .env_remove("WAYLAND_DISPLAY")
            .env_remove("DISPLAY");
        let output = command.output().expect("running oag-game");
        assert!(
            output.status.success(),
            "{:?}\n{}",
            output.status,
            String::from_utf8_lossy(&output.stderr)
        );
        let states: Vec<serde_json::Value> = std::fs::read_to_string(self.0.join("state.jsonl"))
            .expect("the state log")
            .lines()
            .map(|line| serde_json::from_str(line).expect("a state line is JSON"))
            .collect();
        // A test that names its own seed is not on the pinned one.
        if !self.1.contains(&"--seed") {
            assert_pinned(&states);
        }
        String::from_utf8_lossy(&output.stderr).into_owned()
    }
}

fn vita() -> Option<std::path::PathBuf> {
    oag_testdata::exact("data/extracted/vita/PCSF00007")
}

#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn the_end_pages_exit_returns_to_the_map_on_the_raced_event() {
    let Some(source) = vita() else { return };
    // Back from the returned map is the disc's own mode grid, as from the booted one.
    let log = Profile::new("campaign-return-exit").drive_logged(
        &source,
        true,
        &format!(
            "{TO_MAP}{RACE_EVENT_2}
             {TO_END_PAGES}; ticks 90; press cross
             {BACK_ON_EVENT_2}
             ticks 30; press circle; until frontend=GameModeChoice within 300"
        ),
    );
    // The end pages are heard: the summary comes up, and its tile answers.
    let ended = log
        .split_once("Touch(Summary)")
        .expect("the summary page is heard")
        .1;
    assert!(ended.contains("Touch(Confirm)"), "{log}");
}

/// The map's first event is a race, whatever the RACE page's mode is (a fresh profile's is
/// Time Trial): the state log names the mode the race runs.
#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn the_state_log_names_the_mode_of_the_event_raced() {
    let Some(source) = vita() else { return };
    Profile::new("campaign-mode-named").drive_logged(
        &source,
        false,
        &format!(
            "{TO_MAP}
             press cross; until event_card=0 within 600; press cross
             until stage=loading
             expect race.mode!=time_trial
             until stage=race within 6000
             expect race.mode=single_race"
        ),
    );
}

/// Omega's loading screen over the same event draws no mode picture: the one it has is the
/// RACE page's mode (Time Trial's stopwatch), and the event is a race.
#[test]
#[ignore = "needs data/extracted/ps4"]
fn omegas_load_of_a_2048_event_draws_no_mode_picture() {
    let Some(source) = oag_testdata::exact("data/extracted/ps4") else {
        return;
    };
    let profile = Profile::new("campaign-mode-picture");
    let shot = profile.0.join("loading.png");
    profile.drive_logged(
        &source,
        false,
        &format!(
            "boot; select campaign; press cross; until screen=campaign within 3000; ticks 60
             press cross; until frontend=newFEshell within 1200; ticks 30
             press cross; until event_card=0 within 900; press cross
             until stage=loading within 900; ticks 30; draw; screenshot {}",
            shot.display()
        ),
    );
    let bytes = std::fs::read(&shot).expect("the screenshot");
    let image = oag_texture::replacer::decode_png(&bytes).expect("a PNG");
    // The mode icon's panel, inside its brackets.
    let at = |share: f32, of: u32| (share * of as f32) as u32;
    let inked = (at(0.68, image.height)..at(0.86, image.height))
        .flat_map(|y| (at(0.80, image.width)..at(0.90, image.width)).map(move |x| (x, y)))
        .filter(|(x, y)| {
            let pixel = &image.rgba[((y * image.width + x) * 4) as usize..][..3];
            pixel[0] > 180 && pixel[1] < 80 && pixel[2] < 80
        })
        .count();
    assert_eq!(inked, 0, "the panel draws a mode picture");
}

/// An event that carries the profile over rank 1 (30,000 XP) opens a craft, so the exit lands
/// on its unlock card, and the card's tick on the map. Fails if the profile is not kept from
/// before the race or the cards are not shown.
#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn an_event_that_opens_a_craft_shows_its_card_before_the_map() {
    let Some(source) = vita() else { return };
    let profile = Profile::new("campaign-return-unlock");
    profile.seed_xp(20_000);
    let log = profile.drive_logged(
        &source,
        true,
        &format!(
            "{TO_MAP}{RACE_EVENT_2}
             {TO_END_PAGES}; ticks 90; press cross
             until frontend=Unlocks2048 within 600; ticks 30
             press cross; until frontend=newFEshell within 300
             expect map_event=\"2048 - Event 2\""
        ),
    );
    // The unlock card's tick is a button: heard after the end pages' own tile.
    let after = log
        .split_once("Touch(Confirm)")
        .and_then(|(_, launched)| launched.split_once("Touch(Summary)"))
        .and_then(|(_, ended)| ended.split_once("Touch(Confirm)"))
        .expect("the launch, the summary and its tile are heard")
        .1;
    assert!(after.contains("Touch(Select)"), "{log}");
}

/// Select Team, reached from the event card's ship button, is left by a click on its confirm
/// tick as by Cross (`docs/formats/2048-frontend.md`, the `team` row). The window is the
/// profile's default 1440 by 816, so a point of the 960 by 544 grid is 1.5 times its pixel.
#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn the_select_team_confirm_tick_leaves_for_a_click_and_for_cross() {
    let Some(source) = vita() else { return };
    Profile::new("select-team-confirm").drive(
        &source,
        false,
        &format!(
            "{TO_MAP}
             press cross; until event_card=0 within 600
             mouse 935 720; ticks 10; click; until frontend=team within 300; ticks 30
             mouse 1323 720; ticks 10; click; until frontend=newFEshell within 300; ticks 30
             mouse 935 720; ticks 10; click; until frontend=team within 300; ticks 30
             press cross; until frontend=newFEshell within 300"
        ),
    );
}

/// A craft the profile's XP opened and Select Team showed is kept as seen, so its `NEW` badge
/// does not come back. Fails if what the screen showed is not saved.
#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn a_new_craft_looked_at_in_select_team_is_saved_as_seen() {
    let Some(source) = vita() else { return };
    let profile = Profile::new("select-team-seen");
    profile.seed_xp(30_000);
    profile.drive(
        &source,
        false,
        &format!(
            "{TO_MAP}
             press cross; until event_card=0 within 600
             mouse 935 720; ticks 10; click; until frontend=team within 300; ticks 30
             press down; ticks 30
             mouse 1323 720; ticks 10; click; until frontend=newFEshell within 300; ticks 30"
        ),
    );
    let records = std::fs::read_to_string(profile.0.join("config/oag/records.toml"))
        .expect("the profile's records");
    assert!(
        records.contains("[[craft_seen]]") && records.contains("Feisar2048"),
        "{records}"
    );
}

#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn escape_on_a_finished_event_returns_to_the_map() {
    let Some(source) = vita() else { return };
    Profile::new("campaign-return-escape").drive(
        &source,
        true,
        &format!(
            "{TO_MAP}{RACE_EVENT_2}
             {TO_END_PAGES}; ticks 90; back
             {BACK_ON_EVENT_2}"
        ),
    );
}

/// Then an event launched from the returned map, which is kept by another path than the booted
/// one, and the cursor follows it.
#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn quit_after_a_restart_returns_to_the_map() {
    let Some(source) = vita() else { return };
    let restart = from_pause("pause_restart");
    let quit = from_pause("pause_quit");
    Profile::new("campaign-return-restart").drive(
        &source,
        false,
        &format!(
            "{TO_MAP}{RACE_EVENT_2}
             {restart}
             until stage=race within 6000
             {quit}
             {BACK_ON_EVENT_2}
             press left
             until map_event=\"2048 - Event 1\"
             press cross; until event_card=0 within 600; press cross
             until stage=race within 6000
             {quit}
             until stage=frontend within 600
             expect frontend=newFEshell map_event=\"2048 - Event 1\""
        ),
    );
}

/// A downloadable campaign's cell carries a campaign cell as Pulse's does: it returns to its
/// own tier map, not to a `Cell Selection` this title has none of.
#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn a_downloadable_campaigns_cell_returns_to_its_own_map() {
    let Some(source) = vita() else { return };
    let quit = from_pause("pause_quit");
    Profile::new("campaign-return-tier").drive(
        &source,
        false,
        &format!(
            "{TO_MAP}
             press circle; until frontend=GameModeChoice within 300
             press right; ticks 5; press cross; ticks 90
             press right
             until frontend=newFEshell map_event=grid0_4_2
             press cross; until event_card=0 within 600; press cross
             until stage=race within 6000
             {quit}
             until stage=frontend within 600
             expect frontend=newFEshell map_event=grid0_4_2"
        ),
    );
}

/// A launch refused before any load (here a cell whose circuit the source does not offer)
/// comes back to the tier map on that cell, not to the menus under it.
#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn a_refused_tier_cell_returns_to_its_own_map() {
    let Some(source) = vita() else { return };
    let overrides = unraceable_tier_cell(&source);
    Profile::new("campaign-return-refused").drive_overridden(
        &source,
        Some(overrides.as_ref()),
        false,
        &format!(
            "{TO_MAP}
             press circle; until frontend=GameModeChoice within 300
             press right; ticks 5; press cross; ticks 90
             press right
             until frontend=newFEshell map_event=grid0_4_2
             press cross; until event_card=0 within 600; press cross; ticks 60
             expect stage=frontend frontend=newFEshell map_event=grid0_4_2
             ticks 30; press circle; until frontend=GameModeChoice within 300"
        ),
    );
}

/// This build's own tiles on the mode grid open pages of its menus, and Back from the page, by
/// the pad or by Escape, returns to the grid with that tile still selected: Cross opens the same
/// page again. RACEBOX stands on the disc's CROSS-PLAY tile and MULTIPLAYER on its ADHOC.
/// Under `--original-menu` the same two tiles are the disc's own and open no page of ours.
#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn back_from_a_page_tile_returns_to_the_mode_grid() {
    let Some(source) = vita() else { return };
    let back_and_again = |page: &str| {
        format!(
            r#"
            until stage=menu within 600; ticks 30
            expect stage=menu page={page}
            press circle; ticks 60
            expect stage=frontend frontend=GameModeChoice
            ticks 40; press cross
            until stage=menu within 600; ticks 30
            expect stage=menu page={page}
            escape; ticks 60
            expect stage=frontend frontend=GameModeChoice"#
        )
    };
    Profile::new("campaign-return-page-tile").drive(
        &source,
        false,
        &format!(
            r#"{TO_GRID}
             ticks 20; press right right right; ticks 10; press cross
             {multiplayer}
             press right; ticks 10; press cross
             {racebox}"#,
            multiplayer = back_and_again("multiplayer"),
            racebox = back_and_again("race"),
        ),
    );
}

/// `--original-menu` leaves the disc's own tiles: the third right lands on ADHOC, which opens
/// the disc's no-ad-hoc page and no page of ours.
#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn the_original_menu_keeps_the_discs_ad_hoc_tile() {
    let Some(source) = vita() else { return };
    let mut profile = Profile::new("campaign-return-original-menu");
    profile.1 = &["--original-menu"];
    profile.drive(
        &source,
        false,
        &format!(
            r#"{TO_GRID}
             ticks 20; press right right right; ticks 10; press cross
             until frontend=communityAdhocCheck within 600"#
        ),
    );
}

/// Omega's 2048 map stands over its campaign chooser: the return puts both back, so Back
/// still goes to the chooser.
#[test]
#[ignore = "needs the decrypted PS4 package pair"]
fn omegas_2048_event_returns_to_the_map_over_its_chooser() {
    let Some(source) = oag_testdata::exact("data/extracted/ps4") else {
        return;
    };
    Profile::new("campaign-return-omega").drive(
        &source,
        false,
        "boot; until stage=menu within 6000
             select campaign; press cross; until screen=campaign within 900
             ticks 30; press cross; until stage=frontend within 600; ticks 60
             press cross; until event_card=0 within 600; press cross
             until stage=race within 12000
             ticks 120; press start; ticks 60; select pause_quit; press cross
             until stage=frontend within 600
             expect frontend=newFEshell map_event=\"2048 - Event 1\"
             ticks 30; press circle
             until stage=menu within 600
             expect screen=campaign screen.id=selection",
    );
}

/// Into `Event 1`'s card, then Change craft, AG Systems' fighter (one column right, one row
/// down from the screen's own start), the confirm tick, back on the card, Launch; stops on the
/// loading screen, where the race reports the craft it was handed.
const PICK_AG_FIGHTER_AND_LAUNCH: &str = r#"
    press cross; until event_card=0 within 600; press square
    until frontend=team
    press right; ticks 20; press down; ticks 20; press cross
    until frontend=newFEshell within 300
    ticks 30; press cross
    until stage=loading within 600
"#;

/// The same card and Launch with no visit to Select Team.
const LAUNCH_FROM_THE_CARD: &str =
    "press cross; until event_card=0 within 600; press cross; until stage=loading within 600";

/// The craft picked on Select Team is the one the next race loads, and the profile keeps it:
/// a second launch of the game, never touching Select Team, flies it too. Before, the lookup
/// that turns the stored pick into the race's craft asked a list of numbered craft for the bare
/// team name, found none and raced the source's own default.
#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn the_craft_picked_on_select_team_is_raced_and_kept_across_launches() {
    let Some(source) = vita() else { return };
    let profile = Profile::new("campaign-return-pick");
    profile.drive(
        &source,
        false,
        &format!(
            "{TO_MAP}{PICK_AG_FIGHTER_AND_LAUNCH}
             expect race.team=\"AG_Systems2048\\1\""
        ),
    );
    profile.drive(
        &source,
        false,
        &format!(
            "{TO_MAP}{LAUNCH_FROM_THE_CARD}
             expect race.team=\"AG_Systems2048\\1\""
        ),
    );
}

/// `2050 - Event 3` bars the Combat and Agility craft. A profile flying a Combat craft that
/// launches it is not refused into the map: Select Team opens, hiding what the event bars, and
/// its confirm starts the event with an allowed craft of the same team.
#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn an_event_that_bars_the_craft_opens_select_team_and_launches_with_the_pick() {
    let Some(source) = vita() else { return };
    let profile = Profile::new("campaign-return-barred");
    let mut records = String::from(
        "xp = 900000\n\n[[campaign_cursor]]\ntitle = \"wipeout 2048\"\ngrid = \"2050 - Event 3\"\n\n",
    );
    for year in [2048, 2049, 2050] {
        for event in 1..=12 {
            for name in std::iter::once(format!("{year} - event {event}"))
                .chain((1..=6).map(|branch| format!("{year} - event {event}-{branch}")))
            {
                records.push_str(&format!(
                    "[[campaign]]\ntitle = \"wipeout 2048\"\ncell = \"{name}\"\nbest_medal = \"gold\"\nbest_points = 3\n\n"
                ));
            }
        }
    }
    std::fs::write(profile.0.join("config/oag/records.toml"), records).expect("the records");
    std::fs::write(
        profile.0.join("config/oag/settings.toml"),
        "[race]\nteam = \"Feisar2048\"\nvariant = \"1\"\nteam_chosen = true\n",
    )
    .expect("the settings");
    profile.drive(
        &source,
        false,
        &format!(
            "{TO_MAP}
             expect map_event=\"2050 - Event 3\" stored_team=Feisar2048
             press cross; ticks 30; press cross
             until frontend=team
             press cross
             until stage=loading within 900
             expect race.team=\"Feisar2048\\3\""
        ),
    );
}

/// The pause screen is heard as the original's is: pausing posts the redirect's
/// `newGUI_move`, turning the event card's page `NGP_Change`, a tile its accept
/// (`docs/ghidra/functions/vita-2048-eu-v104/menu-sounds.md`).
#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn the_pause_screen_is_heard_as_the_originals() {
    let Some(source) = vita() else { return };
    let log = Profile::new("campaign-pause-sounds").drive_logged(
        &source,
        false,
        &format!(
            "{TO_MAP}{RACE_EVENT_2}
             ticks 600; press start; ticks 90; press r; ticks 30
             press cross; ticks 90; quit"
        ),
    );
    let paused = log
        .split_once("pause: ")
        .map_or("", |(_, after)| after)
        .lines()
        .filter_map(|line| line.split_once("menu sound: "))
        .map(|(_, sound)| sound.split(' ').next().unwrap_or_default())
        .collect::<Vec<_>>();
    assert_eq!(
        paused,
        ["Touch(Step)", "Touch(Change)", "MenuAccept"],
        "{log}"
    );
}

/// The Racebox's AI DRIVER and AI PROTOTYPES rows reach the race. Seed 12's draw puts a
/// prototype on the grid; the same race under the original driver has none.
#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn a_racebox_race_fields_a_prototype_only_under_our_driver() {
    let Some(source) = vita() else { return };
    let race = |driver: &str| {
        let mut profile = Profile::new("racebox-prototype");
        profile.1 = &["--seed", "12"];
        profile.drive_logged(
            &source,
            false,
            &format!(
                r#"{TO_GRID}
                 ticks 20; press right right right; ticks 10; press cross
                 until stage=menu within 600; press circle; ticks 60
                 expect frontend=GameModeChoice
                 press right; ticks 10; press cross
                 until stage=menu within 600; ticks 30; expect page=race
                 set race.mode=single_race
                 set ai.driver={driver}
                 {row}
                 select launch_race; press cross
                 until stage=race within 6000
                 {restart}
                 until stage=race within 6000; ticks 60"#,
                restart = from_pause("pause_restart"),
                // No team is set: a fresh profile's stored team is not a 2048 craft, and the
                // row has to judge the craft the launch falls back to.
                row = if driver == "openantigrav" {
                    r#"expect rows="AI PROTOTYPES""#
                } else {
                    r#"expect rows!="AI PROTOTYPES""#
                },
            ),
        )
    };
    let ours = race("openantigrav");
    assert!(ours.contains("prototype ("), "{ours}");
    // The second is the race restarted from the pause menu.
    assert_eq!(
        ours.matches("this project's driver flies").count(),
        2,
        "{ours}"
    );
    let original = race("original");
    assert!(!original.contains("prototype ("), "{original}");
    assert!(original.contains("the original driver flies"), "{original}");
}
