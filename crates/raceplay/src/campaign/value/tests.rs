use super::*;
use crate::tests::race_with_a_grid;
use oag_physics::CraftState;
use oag_tables::race_campaign::Medal;

#[test]
fn a_centisecond_is_one_sixtieth_scaled() {
    assert_eq!(ticks_to_centiseconds(60), 100);
    assert_eq!(ticks_to_centiseconds(0), 0);
}

const PULSE: &[&str] = &["Zone", "Elimination"];
const HD: &[&str] = &["Zone", "Detonator"];

/// A Detonator cell reads the cannon's score, and only on a finished race; no score (a race
/// that is not Detonator) is no value.
#[test]
fn a_detonator_cell_is_read_by_score_once_the_race_is_finished() {
    assert_eq!(detonator_value(true, Some(48_250)), Some(48_250));
    assert_eq!(detonator_value(false, Some(48_250)), None);
    assert_eq!(detonator_value(true, None), None);
    assert_eq!(detonator_value(true, Some(0)), Some(0));
}

/// HD reads the place, and only on a finished race; Pulse and a mod campaign read kills.
#[test]
fn an_elimination_cell_is_read_by_place_on_hd_and_by_kills_on_pulse() {
    assert_eq!(elimination_value(HD, false, true, 6, 2), Some(2));
    assert_eq!(elimination_value(HD, false, false, 6, 2), None);
    assert_eq!(elimination_value(PULSE, false, false, 6, 2), Some(6));
    assert_eq!(elimination_value(HD, true, true, 6, 2), Some(6));
}

/// End to end on the real cell law: place 1, 2, 3, 4 on an HD cell is gold, silver, bronze,
/// nothing, where the same cell read by kills (6) would be nothing at all.
#[test]
fn the_hd_value_through_the_cell_law_is_gold_silver_bronze_none() {
    let grid = oag_tables::race_campaign::parse(
        r#"<PI_Grid name="grid8"><Values RequiredPoints="0" Locked="false"></Values>
<PI_Cell name="grid8_3_2"><Values track="88_Track" mode="Elimination" class="Flash" Weapons="on" damage="on" AICount="7" skillMedium="1.8" ship="None" ShipChoice="Yes"></Values>
<EasyGold Target="1"></EasyGold><EasySilver Target="2"></EasySilver><EasyBronze Target="3"></EasyBronze>
<MediumGold Target="1"></MediumGold><MediumSilver Target="2"></MediumSilver><MediumBronze Target="3"></MediumBronze>
<HardGold Target="1"></HardGold><HardSilver Target="2"></HardSilver><HardBronze Target="3"></HardBronze>
</PI_Cell></PI_Grid>"#,
    )
    .expect("parses");
    let cell = &grid.cells[0];
    let medals: Vec<_> = (1..=4u8)
        .map(|place| {
            elimination_value(HD, false, true, 6, place).and_then(|v| cell.evaluate_medal(v, HD))
        })
        .collect();
    assert_eq!(
        medals,
        [
            Some(Medal::Gold),
            Some(Medal::Silver),
            Some(Medal::Bronze),
            None
        ]
    );
    assert_eq!(
        elimination_value(HD, false, true, 6, 4).and_then(|v| cell.evaluate_medal(v, HD)),
        None
    );
}

fn facts(finished: bool) -> Facts<'static> {
    Facts {
        counting: PULSE,
        mod_targets: false,
        finished,
        best_lap_ticks: Some(600),
        tournament_rank: Some(3),
    }
}

/// Each mode reads its own figure, only when it has one; a wreck reads none.
#[test]
fn a_cell_reads_the_figure_its_mode_is_judged_on() {
    let mut race = race_with_a_grid();
    race.core.sim.world.ships[0].standing.finish_tick = Some(oag_race::COUNTDOWN_TICKS + 6_000);
    let place = i64::from(race.core.player_place());
    let core = &mut race.core;
    let value = |core: &SimRace, mode: Mode, finished| cell_value(core, &mode, &facts(finished));
    assert_eq!(value(core, Mode::Race, false), None);
    assert_eq!(value(core, Mode::Race, true), Some(place));
    assert_eq!(value(core, Mode::Head2Head, true), Some(place));
    assert_eq!(value(core, Mode::TimeTrial, false), None);
    assert_eq!(value(core, Mode::TimeTrial, true), Some(10_000));
    assert_eq!(value(core, Mode::SpeedLap, false), Some(1_000));
    assert_eq!(value(core, Mode::Tournament, false), Some(3));
    assert_eq!(value(core, Mode::Elimination, false), Some(0));
    assert_eq!(value(core, Mode::AiRace, true), None);
    // A forfeit is a wreck before the line in a Single Race.
    core.sim.world.ships[0].standing.finish_tick = None;
    core.sim.world.ships[0].physics.craft_state = CraftState::Destroyed;
    assert_eq!(value(core, Mode::SpeedLap, true), None);
}
