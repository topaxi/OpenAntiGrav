//! The site's race (`crate::site`) on the generated figure-eight: every craft is held
//! through the vertical loop by the mag-floor lock and laps, with no disc.

use oag_core::math::Vec3;
use oag_gameplay::PlayerInputs;

use crate::{Spline, ViewSetup, site};

/// What one craft did over a run, sampled every tick.
#[derive(Default, Debug)]
struct Ladder {
    /// Highest point reached while the lock was full.
    top_locked: f32,
    /// Lowest speed while the lock was full.
    slowest_locked: f32,
    /// Ticks spent with the lock full.
    locked: u32,
    /// Times the lock released after holding.
    released: u32,
    /// Times the craft's spline index wrapped from the end of the lap to its start.
    wraps: u32,
    /// Ticks touching a wall.
    walls: u32,
}

#[test]
fn every_site_craft_is_held_through_the_loop_and_laps() {
    let track = oag_trackfile::infinity::track();
    let spline = Spline::from_track(&track.ai);
    // The loop's top: the highest point on the track's centre line.
    let top = track.ai.paths[0]
        .points
        .iter()
        .map(|p| p.pos[1])
        .fold(f32::MIN, f32::max);
    let mut race = site::start(
        site::setup(track, site::handling(), 7),
        ViewSetup::headless(),
    );
    let n = usize::from(race.core.sim.world.ship_count);
    assert_eq!(n, usize::from(site::CRAFT));
    let mut ladders: Vec<Ladder> = (0..n)
        .map(|_| Ladder {
            top_locked: f32::MIN,
            slowest_locked: f32::MAX,
            ..Ladder::default()
        })
        .collect();
    let mut last_index = vec![None; n];
    let mut was_locked = vec![false; n];
    // Two minutes: two laps for every craft at the speeds this ship reaches.
    for _ in 0..7200 {
        race.tick(&PlayerInputs::none());
        race.core.sim.drain_cues();
        race.core.sim.drain_mod_sounds();
        for (slot, ladder) in ladders.iter_mut().enumerate() {
            let s = &race.core.sim.world.ships[slot].physics;
            let pos: Vec3 = s.body.position;
            let locked = s.mag_lock_blend >= 1.0;
            if locked {
                ladder.locked += 1;
                ladder.top_locked = ladder.top_locked.max(pos.y);
                ladder.slowest_locked = ladder.slowest_locked.min(s.body.linear_velocity.length());
            } else if was_locked[slot] {
                ladder.released += 1;
            }
            was_locked[slot] = locked;
            ladder.walls += u32::from(s.wall_contact_prev);
            let index = spline.nearest(pos).map(|(i, _, _)| i);
            if let (Some(before), Some(now)) = (last_index[slot], index)
                && now + spline.len() / 2 < before
            {
                ladder.wraps += 1;
            }
            last_index[slot] = index;
        }
    }
    for (slot, ladder) in ladders.iter().enumerate() {
        // Held through the top: the craft rides about a ride height under the centre line.
        assert!(ladder.top_locked > top - 20.0, "slot {slot}: top {top}, {ladder:?}");
        assert!(ladder.slowest_locked > 100.0, "slot {slot}: {ladder:?}");
        assert!(ladder.released >= 2, "slot {slot}: {ladder:?}");
        assert!(ladder.wraps >= 2, "slot {slot}: {ladder:?}");
        assert_eq!(ladder.walls, 0, "slot {slot}: {ladder:?}");
    }
}
