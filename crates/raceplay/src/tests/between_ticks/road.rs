//! The Quake's bump of the road and the shield shell's colour, drawn between ticks
//! (`between_ticks::road`): each reader lies between the previous tick's value and this
//! tick's, is this tick's exactly at alpha 1, and draws this tick as it is where a blend would
//! sweep something that is not motion.

use super::*;
use crate::quake_ripple::height;
use oag_mesh_render::mesh_render::QuakeWave;
use oag_weapons::projectile::quake::Wave as SimWave;

const STEP: f32 = 4.5;

fn wave(progress: f32, age: f32) -> SimWave {
    SimWave {
        owner: 1,
        progress,
        direction: 1.0,
        damage: 0.0,
        slowdown_time: 0.0,
        hit: [false; MAX_SHIPS],
        age,
        fronts: None,
    }
}

/// The road's bump as the Pulse ripple draws it: how far a vertex `along` the course from the
/// start line rises under the wave the race draws now.
fn lift_at(race: &Race, along: f32) -> f32 {
    let wave = race
        .view
        .ripple_wave(&race.core)
        .expect("a wave is in flight");
    height(along - wave.centre, wave.amplitude, wave.half_width)
}

/// A race with a wave in flight at `before`, ticked once, and then left with `after` as the
/// wave the tick moved it to (set by hand: a disc-free race has no course to advance it on).
fn ticked_with(before: Option<SimWave>, after: Option<SimWave>) -> Race {
    let mut race = gliding_race();
    race.core.sim.world.quake = before;
    race.tick(&PlayerInputs::none());
    race.core.sim.world.quake = after;
    race
}

fn surface(x: f32, amplitude: f32) -> QuakeWave {
    QuakeWave {
        point_b: [x + 20.0, 1.0, 5.0, amplitude],
        point_a: [x - 20.0, 1.0, 5.0, 60.0],
        offset: [40.0, 0.0, 0.0, 40.0],
        up: [0.0, 1.0, 0.0, 0.0],
    }
}

/// A vertex on the wave's leading flank, where the bump only rises as the crest comes on: at
/// the crest itself the height passes through its peak inside a tick and is not between the
/// two ticks' values.
#[test]
fn a_ripple_vertex_rises_smoothly_as_the_crest_comes_on() {
    let (before, after) = (wave(100.0, 1.0), wave(100.0 + STEP, 1.0 + 1.0 / 60.0));
    let mut race = ticked_with(Some(before), Some(after));
    let vertex = 100.0
        + crate::quake_ripple::Wave::at(0.0, 1.0, 1.0).half_width * 0.5
        + oag_weapons::projectile::quake::LAUNCH_LEAD;

    race.set_draw_alpha(0.0);
    let first = lift_at(&race, vertex);
    race.set_draw_alpha(1.0);
    let last = lift_at(&race, vertex);
    assert!(first > 0.0 && last > first, "{first} then {last}");
    let mut held = first;
    for alpha in [0.25f32, 0.5, 0.75] {
        race.set_draw_alpha(alpha);
        let lift = lift_at(&race, vertex);
        assert!(
            lift > held && lift < last,
            "at {alpha}: {lift} is not between {held} and {last}"
        );
        held = lift;
    }
    // The tick's own wave, untouched.
    race.set_draw_alpha(1.0);
    assert_eq!(
        race.view.ripple_wave(&race.core),
        Some(crate::quake_ripple::Wave::at(
            after.progress,
            1.0,
            after.age
        ))
    );
}

#[test]
fn the_ripple_snaps_on_a_waves_first_and_last_tick_and_on_a_replaced_wave() {
    let drawn_at = |race: &mut Race| {
        race.set_draw_alpha(0.5);
        race.view.ripple_wave(&race.core)
    };
    let at = |w: SimWave| {
        Some(crate::quake_ripple::Wave::at(
            w.progress,
            w.direction,
            w.age,
        ))
    };

    // The tick it was fired on: no wave a tick ago.
    let fired = wave(100.0, 0.0);
    assert_eq!(drawn_at(&mut ticked_with(None, Some(fired))), at(fired));
    // The tick it went: nothing is drawn, not a fading bump.
    assert_eq!(
        drawn_at(&mut ticked_with(Some(wave(100.0, 4.99)), None)),
        None
    );
    // A re-press that replaced a travelling wave with a fresh one far away: the bump does not
    // sweep across the track in one frame.
    let replaced = wave(900.0, 0.0);
    assert_eq!(
        drawn_at(&mut ticked_with(Some(wave(100.0, 3.0)), Some(replaced))),
        at(replaced)
    );
}

#[test]
fn a_wave_crossing_the_start_line_does_not_run_backwards() {
    use crate::between_ticks::road::along;
    assert_eq!(along(1999.0, 3.5, 0.5, 2000.0), 2001.25);
    assert_eq!(along(3.5, 1999.0, 0.5, 2000.0), 1.25);
    assert_eq!(along(100.0, 104.5, 0.5, 2000.0), 102.25);
    assert_eq!(along(100.0, 104.5, 0.5, 0.0), 102.25);
}

#[test]
fn the_hd_road_uniform_lies_between_two_ticks_and_is_the_ticks_at_alpha_one() {
    let (before, after) = (wave(100.0, 1.0), wave(100.0 + STEP, 1.0 + 1.0 / 60.0));
    let (from, to) = (surface(100.0, 11.0), surface(104.5, 10.9));
    let mut race = gliding_race();
    race.core.sim.world.quake = Some(before);
    race.view.quake_surface = [Some(from), None];
    race.tick(&PlayerInputs::none());
    race.core.sim.world.quake = Some(after);
    race.view.quake_surface = [Some(to), None];

    assert_eq!(race.quake_waves()[0], to);
    for alpha in [0.25f32, 0.5, 0.75] {
        race.set_draw_alpha(alpha);
        let drawn = race.quake_waves()[0];
        // `point_a.w` is the constant radius of influence, `point_b.w` the amplitude.
        for (name, a, b, d, axes) in [
            ("point_a", from.point_a, to.point_a, drawn.point_a, [0, 0]),
            ("point_b", from.point_b, to.point_b, drawn.point_b, [0, 3]),
        ] {
            for axis in axes {
                let (low, high) = (a[axis].min(b[axis]), a[axis].max(b[axis]));
                assert!(
                    d[axis] > low && d[axis] < high,
                    "{name}[{axis}] at {alpha}: {} not in {low}..{high}",
                    d[axis]
                );
            }
        }
        for axis in 0..3 {
            let across = drawn.point_b[axis] - drawn.point_a[axis];
            assert!((drawn.offset[axis] - across).abs() < 1e-4, "offset {axis}");
        }
        assert_ne!(drawn, to, "alpha {alpha} drew the tick");
    }
    race.set_draw_alpha(1.0);
    assert_eq!(race.quake_waves()[0], to);
}

#[test]
fn the_hd_road_uniform_snaps_where_the_wave_does() {
    let to = surface(104.5, 10.9);
    let mut race = ticked_with(None, Some(wave(104.5, 1.0)));
    race.view.quake_surface = [Some(to), None];
    race.set_draw_alpha(0.5);
    assert_eq!(race.quake_waves()[0], to, "the tick it was fired on");

    let mut race = ticked_with(Some(wave(100.0, 4.99)), None);
    race.view.quake_surface = [None; 2];
    race.set_draw_alpha(0.5);
    assert_eq!(race.quake_waves()[0], QuakeWave::off(), "the tick it went");

    let mut race = ticked_with(Some(wave(100.0, 3.0)), Some(wave(900.0, 0.0)));
    race.view.quake_surface = [Some(to), None];
    race.set_draw_alpha(0.5);
    assert_eq!(race.quake_waves()[0], to, "a replaced wave");
}

/// A shell that fades from tick to tick: its colour moves between the two ticks' values, with
/// this tick's flicker on it, and at alpha 1 is the tick's.
#[test]
fn the_shield_shell_colour_fades_between_ticks() {
    let mut race = gliding_race();
    // A running pickup, so the tick keeps the shell up and fades it toward its steady colour.
    race.core.sim.world.ships[0].physics.shield_pickup_timer = 5.0;
    race.view.shield[0].activate();
    let from = race.view.shield[0].fade();
    race.tick(&PlayerInputs::none());
    let state = race.view.shield[0];
    let to = state.fade();
    assert!(state.visible() && from != to, "{from:?} to {to:?}");
    let tints = state.shell_colour_from([0.5; 4]) != [1.0; 4];
    assert!(
        tints,
        "this palette draws the shell untinted: nothing to blend"
    );

    assert_eq!(
        race.view.shell_colour_of(&race.core, 0),
        state.shell_colour()
    );
    let flicker = state.shell_colour_from([1.0; 4])[3];
    let mut held = None;
    for alpha in [0.25f32, 0.5, 0.75] {
        race.set_draw_alpha(alpha);
        let drawn = race.view.shell_colour_of(&race.core, 0);
        for channel in 0..3 {
            let (low, high) = (
                from[channel].min(to[channel]),
                from[channel].max(to[channel]),
            );
            if low != high {
                assert!(
                    drawn[channel] > low && drawn[channel] < high,
                    "{alpha}[{channel}]: {} not in {low}..{high}",
                    drawn[channel]
                );
            }
        }
        let (low, high) = (from[3].min(to[3]) * flicker, from[3].max(to[3]) * flicker);
        assert!(
            drawn[3] > low && drawn[3] < high,
            "{alpha}: alpha {} not in {low}..{high}",
            drawn[3]
        );
        assert_ne!(Some(drawn), held, "the colour did not move on {alpha}");
        held = Some(drawn);
    }
    race.set_draw_alpha(1.0);
    assert_eq!(
        race.view.shell_colour_of(&race.core, 0).map(f32::to_bits),
        state.shell_colour().map(f32::to_bits)
    );
}

/// An activation jumps the colour, and a shell that is gone has nothing to fade: both draw the
/// tick as it is.
#[test]
fn the_shell_colour_snaps_on_and_off() {
    let mut race = gliding_race();
    race.tick(&PlayerInputs::none());
    race.view.shield[0].activate();
    race.set_draw_alpha(0.5);
    let state = race.view.shield[0];
    assert_eq!(
        race.view.shell_colour_of(&race.core, 0),
        state.shell_colour()
    );

    let mut race = gliding_race();
    race.view.shield[0].activate();
    race.tick(&PlayerInputs::none());
    race.view.shield[0].deactivate();
    for _ in 0..600 {
        race.view.shield[0].advance(1.0 / 60.0);
    }
    assert!(!race.view.shield[0].visible(), "the shell never went");
    race.set_draw_alpha(0.5);
    assert_eq!(
        race.view.shell_colour_of(&race.core, 0),
        race.view.shield[0].shell_colour()
    );
}
