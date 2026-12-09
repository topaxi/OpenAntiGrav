//! The embedder's pack band (`oag_ai::PackBand`) in a race nobody flies: six AI craft on
//! this project's own oval (`oag_trackfile::fixture`), no disc. With the band on the field
//! holds a tighter pack round its middle than with it off; off is the race every game mode
//! runs.

use oag_gameplay::PlayerInputs;

use crate::{ViewSetup, track_race};

/// A band with both sides on.
const BOTH_SIDES: oag_ai::PackBand = oag_ai::PackBand {
    range: 600.0,
    ease: 0.1,
    catch_up: 1.0,
};

/// The mean distance of the craft from the pack's middle along the lap, sampled once a
/// second over the second and third minutes, with the band `band`.
fn mean_gap(band: Option<oag_ai::PackBand>, seed: u64) -> f32 {
    let track = oag_trackfile::fixture::oval();
    // Slot 0 an opponent like the rest, as an embedder's background race has it.
    let mut race = track_race::start_with(
        track_race::setup(track, track_race::ship(), seed),
        ViewSetup::headless(),
        6,
        oag_title::demo::CameraCraft::Opponent,
    );
    assert!(
        (0..6).all(|slot| !race.core.sim.world.person_flown(slot)),
        "nobody flies"
    );
    let mut tuning = race.core.sim.ai_tuning();
    tuning.pack_band = band;
    race.core.sim.set_ai_tuning(tuning);
    let (mut sum, mut n) = (0.0f32, 0u32);
    for tick in 0..3 * 3600u32 {
        race.tick(&PlayerInputs::none());
        race.core.sim.drain_cues();
        race.core.sim.drain_mod_sounds();
        if tick >= 3600 && tick % 60 == 0 {
            for lead in race.core.sim.pack_leads().into_iter().flatten() {
                sum += lead.abs();
                n += 1;
            }
        }
    }
    assert!(n > 0, "no craft was ever on the ring");
    sum / n as f32
}

#[test]
fn the_pack_band_holds_a_field_nobody_flies_round_its_middle() {
    let seed = 3;
    let free = mean_gap(None, seed);
    let banded = mean_gap(Some(BOTH_SIDES), seed);
    eprintln!("mean gap from the pack's middle: {free:.1} off, {banded:.1} on");
    assert!(banded < free * 0.7, "{banded:.1} on against {free:.1} off");
}
