use oag_records::{Counted, Key, Medal, Store};
use oag_tables::race_campaign::{self, Difficulty};

use super::*;
use crate::tests::race_with_a_grid;

const PULSE: &[&str] = &["Zone", "Elimination"];

/// Pulse's own shape of a cell: the rungs carry their own targets.
fn grid() -> race_campaign::Grid {
    race_campaign::parse(
        r#"<PI_Grid name="grid0"><Values RequiredPoints="0" Locked="false"></Values>
<PI_Cell name="grid0_0_0"><Values track="09_Track" mode="Race" class="Venom" Weapons="on" damage="on" AICount="7" skillMedium="1.8" ship="None" ShipChoice="Yes"></Values>
<EasyGold Target="0"></EasyGold><EasySilver Target="0"></EasySilver><EasyBronze Target="2"></EasyBronze>
<MediumGold Target="1"></MediumGold><MediumSilver Target="2"></MediumSilver><MediumBronze Target="3"></MediumBronze>
<HardGold Target="1"></HardGold><HardSilver Target="1"></HardSilver><HardBronze Target="1"></HardBronze>
</PI_Cell></PI_Grid>"#,
    )
    .expect("parses")
}

/// A race just finished in first place, `ticks` after the countdown.
fn won(ticks: u64) -> crate::Race {
    let mut race = race_with_a_grid();
    let laps = race.core.sim.world.laps_target().expect("a lap race");
    let standing = &mut race.core.sim.world.ships[0].standing;
    standing.lap = laps + 1;
    standing.finish_tick = Some(oag_race::COUNTDOWN_TICKS + ticks);
    standing.best_lap_ticks = Some(1_500);
    race.core.sim.world.primary_race_mut().finished = true;
    race
}

/// What a finished cell stores, the desktop's finish site composing the observation and
/// writing it with [`file_run`]. The file is pinned here.
#[test]
fn a_finished_cell_files_its_row_and_its_record() {
    let grid = grid();
    let cell = &grid.cells[0];
    let race = won(5_000);
    let observed = race.core.observation();
    let medal = cell_tier(
        &race.core,
        cell,
        Difficulty::Medium,
        &Facts {
            counting: PULSE,
            mod_targets: false,
            finished: observed.finished,
            best_lap_ticks: Some(1_500),
            tournament_rank: None,
        },
    )
    .map(oag_records::to_records_medal);
    assert_eq!(medal, Some(Medal::Gold));

    let mut store = Store::default();
    file_run(
        &mut store,
        Key::new("pulse", Some("t.vex"), "single_race", "venom"),
        Observation {
            campaign_medal: medal,
            campaign_difficulty: Some(oag_records::Difficulty::Medium),
            ..observed
        },
        &mut Counted::default(),
        Some(Row {
            title: "pulse",
            cell: &cell.name,
        }),
    );
    let text = store.to_text().unwrap();
    assert_eq!(
        text.split_once("loyalty = []").expect("the header ends").1,
        PINNED
    );
}

/// The rung picks the targets: the same win is gold on Medium and only bronze on a rung that
/// asks for less.
#[test]
fn the_rung_picks_the_targets() {
    let grid = grid();
    let cell = &grid.cells[0];
    let race = won(5_000);
    let tier = |difficulty| {
        cell_tier(
            &race.core,
            cell,
            difficulty,
            &Facts {
                counting: PULSE,
                mod_targets: false,
                finished: true,
                best_lap_ticks: None,
                tournament_rank: None,
            },
        )
    };
    assert_eq!(tier(Difficulty::Medium), Some(race_campaign::Medal::Gold));
    assert_eq!(tier(Difficulty::Easy), Some(race_campaign::Medal::Bronze));
}

/// Everything after the file's comment header and `xp`.
const PINNED: &str = "
campaign_difficulty = []
campaign_cursor = []
campaign_found = []
craft_seen = []

[[records]]
title = \"pulse\"
track = \"t.vex\"
mode = \"single_race\"
class = \"venom\"
best_lap_ticks = 1500
best_total_ticks = 5000
last_finished = true
last_place = 1
last_laps_completed = 3
last_tick = 5000
last_best_lap_ticks = 1500
best_medal = \"gold\"
best_points = 3
last_medal = \"gold\"

[[campaign]]
title = \"pulse\"
cell = \"grid0_0_0\"
best_medal = \"gold\"
best_points = 3
best_difficulty = \"medium\"
last_medal = \"gold\"
last_difficulty = \"medium\"

[[lifetime]]
title = \"pulse\"
laps = 3
menu_seconds = 0.0

[lifetime.race_ticks]
single_race = 5000

[lifetime.songs]
";

/// The desktop's finish site: the stage's observation's medal and rung, then the shared
/// writes. A port calls [`SimRace::file_record`]. One finished race stores the same file
/// from both, and the file is pinned here.
#[test]
fn the_desktop_and_a_port_store_the_same_file_for_one_finished_race() {
    let grid = grid();
    let cell = &grid.cells[0];
    let title = "pulse";
    let race = won(5_000);
    let key = || Key::new("pulse", Some("t.vex"), "single_race", "venom");

    let mut desktop = Store::default();
    let mut counted = Counted::default();
    let observed = race.core.observation();
    let medal = cell_tier(
        &race.core,
        cell,
        Difficulty::Medium,
        &Facts {
            counting: PULSE,
            mod_targets: false,
            finished: observed.finished,
            best_lap_ticks: Some(1_500),
            tournament_rank: None,
        },
    )
    .map(oag_records::to_records_medal);
    file_run(
        &mut desktop,
        key(),
        Observation {
            campaign_medal: medal,
            campaign_difficulty: Some(oag_records::Difficulty::Medium),
            ..observed
        },
        &mut counted,
        Some(Row {
            title,
            cell: &cell.name,
        }),
    );

    let mut port = Store::default();
    let mut counted = Counted::default();
    race.core.file_record(
        &mut port,
        key(),
        &mut counted,
        Some(&CellRun {
            cell,
            difficulty: Difficulty::Medium,
            title,
            counting: PULSE,
            tournament_rank: None,
        }),
    );

    assert_eq!(desktop.to_text().unwrap(), port.to_text().unwrap());
    let row = port.campaign_medal(title, &cell.name).expect("a cell row");
    assert_eq!(row.best_medal, Some(Medal::Gold));
    assert_eq!(row.best_difficulty, Some(oag_records::Difficulty::Medium));
}

/// A port keeps a row only where the desktop would: the rung picks the targets, and a wreck
/// out of the race or a Free Play event leaves none.
#[test]
fn a_port_keeps_a_row_only_where_the_desktop_would() {
    let grid = grid();
    let cell = &grid.cells[0];
    let file = |race: &crate::Race, difficulty, cell: &race_campaign::Cell| {
        let mut store = Store::default();
        race.core.file_record(
            &mut store,
            Key::new("pulse", Some("t.vex"), "single_race", "venom"),
            &mut Counted::default(),
            Some(&CellRun {
                cell,
                difficulty,
                title: "pulse",
                counting: PULSE,
                tournament_rank: None,
            }),
        );
        store
            .campaign_medal("pulse", &cell.name)
            .map(|row| row.best_medal)
    };
    assert_eq!(
        file(&won(5_000), Difficulty::Easy, cell),
        Some(Some(Medal::Bronze))
    );
    let mut wreck = won(5_000);
    wreck.core.sim.world.ships[0].standing.finish_tick = None;
    wreck.core.sim.world.ships[0].physics.craft_state = oag_physics::CraftState::Destroyed;
    assert_eq!(file(&wreck, Difficulty::Medium, cell), None);
    let free = race_campaign::Cell {
        name: oag_tables::pure_campaign::free_play_event(
            "09_Track",
            oag_tables::pure_ai_stats::PureClass::ALL[0],
        )
        .name,
        ..cell.clone()
    };
    assert_eq!(file(&won(5_000), Difficulty::Medium, &free), None);
}
