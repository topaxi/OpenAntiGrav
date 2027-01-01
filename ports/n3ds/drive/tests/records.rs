//! A finished race goes into the port's records as the desktop's end screen banks it.

use n3ds_drive::field::{Choice, Field};
use n3ds_drive::records::Records;

/// Red if [`Records::file`] stops banking Pulse's loyalty or filing the run.
#[test]
#[ignore = "needs the Pulse PSP disc image"]
fn a_finished_race_files_its_record_and_banks_the_team() {
    let Some(image) = oag_testdata::image("pulse-psp-eu.chd") else {
        return;
    };
    let choice = Choice {
        mode: oag_race::Mode::TimeTrial,
        ..Choice::default()
    };
    let mut field = Field::load(image.to_str().expect("a path"), &choice).expect("the race");
    let laps = field.race.core.sim.world.laps_target().expect("a lap race");
    let standing = &mut field.race.core.sim.world.ships[0].standing;
    standing.lap = laps + 1;
    standing.finish_tick = Some(oag_race::COUNTDOWN_TICKS + 5_000);
    field.race.core.sim.world.primary_race_mut().finished = true;

    let text = Records::default().file(&mut field).expect("a file");
    let (store, _) = oag_records::parse(&text).expect("parses");
    assert_eq!(
        store.loyalty_total(field.title, &choice.team),
        laps * 30,
        "a lap of Time Trial pays thirty"
    );
}
