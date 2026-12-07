//! A race on a track file with nothing from a disc (`crate::track_race`): on this project's
//! own oval (`oag_trackfile::fixture`), every craft is the AI's and laps, at most grazing a
//! wall at the octagon's corners, and its speed pad (`track_race::setup` arms the track's
//! pads) boosts every craft that crosses it.

use oag_gameplay::PlayerInputs;

use crate::{Spline, ViewSetup, track_race};

#[test]
fn every_craft_laps_a_track_file_with_no_disc() {
    let track = oag_trackfile::fixture::oval();
    let spline = Spline::from_track(&track.ai);
    let mut race = track_race::start(
        track_race::setup(track, track_race::ship(), 7),
        ViewSetup::headless(),
        3,
    );
    let n = usize::from(race.core.sim.world.ship_count);
    assert_eq!(n, 3);
    let mut last_index = vec![None; n];
    let mut wraps = vec![0u32; n];
    let mut walls = vec![0u32; n];
    let mut pads = vec![0u32; n];
    // A minute and a half: the oval is about 4,300 units round, half a minute a lap at the
    // ship's pace.
    for _ in 0..5400 {
        race.tick(&PlayerInputs::none());
        for cue in race.core.sim.drain_cues() {
            if cue.cue == oag_gameplay::cue::Cue::SpeedupPad {
                pads[usize::from(cue.slot)] += 1;
            }
        }
        race.core.sim.drain_mod_sounds();
        for slot in 0..n {
            let s = &race.core.sim.world.ships[slot].physics;
            walls[slot] += u32::from(s.wall_contact_prev);
            let index = spline.nearest(s.body.position).map(|(i, _, _)| i);
            if let (Some(before), Some(now)) = (last_index[slot], index)
                && now + spline.len() / 2 < before
            {
                wraps[slot] += 1;
            }
            last_index[slot] = index;
        }
    }
    for slot in 0..n {
        assert!(wraps[slot] >= 2, "slot {slot}: {} laps", wraps[slot]);
        assert!(walls[slot] < 30, "slot {slot}: {} wall ticks", walls[slot]);
        assert!(
            pads[slot] >= 2,
            "slot {slot}: {} speed pads taken",
            pads[slot]
        );
    }
}
