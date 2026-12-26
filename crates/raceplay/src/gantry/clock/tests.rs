use super::*;

/// Pulse's own edge through the inherited rule gives Pulse's measured
/// start tick: the rule and the measurement are one thing.
#[test]
fn pulses_edge_through_the_rule_is_the_measured_start() {
    let edge = GoEdge {
        frame: 181,
        settled_frame: 216,
        last_frame_before_exit: 349,
    };
    let clock = Clock::inherited(edge).expect("181 is before the release");
    assert_eq!(clock.start_tick, CLOCK_START_TICK);
    assert_eq!(clock.start_tick, 92);
    assert_eq!(clock.hold, Some((216.0 / 60.0, 349.0 / 60.0)));
}

/// Whatever the edge, it lands on the tick after the thrust gate.
#[test]
fn the_go_edge_lands_one_tick_after_the_release() {
    for frame in [181, 200, 203, 272] {
        let clock = Clock::inherited(GoEdge {
            frame,
            settled_frame: frame,
            last_frame_before_exit: 359,
        })
        .expect("before the release");
        let at_release = clock.seconds(COUNTDOWN_TICKS + 1) * 60.0;
        assert!(
            (at_release - frame as f32).abs() < 1e-3,
            "{frame}: {at_release}"
        );
        let before = clock.seconds(COUNTDOWN_TICKS) * 60.0;
        assert!(
            before < frame as f32,
            "{frame} lit on the release tick itself"
        );
    }
}

/// An edge after the release has no start tick to give.
#[test]
fn an_edge_after_the_release_is_refused() {
    let late = GoEdge {
        frame: (COUNTDOWN_TICKS + 2) as u32,
        settled_frame: (COUNTDOWN_TICKS + 2) as u32,
        last_frame_before_exit: 359,
    };
    assert_eq!(Clock::inherited(late), None);
}

/// Held, the clock never reaches the frame the asset exits on.
#[test]
fn an_inherited_clock_stays_inside_its_hold() {
    let clock = Clock::inherited(GoEdge {
        frame: 203,
        settled_frame: 222,
        last_frame_before_exit: 359,
    })
    .expect("before the release");
    for tick in (0..20_000).step_by(7) {
        let seconds = clock.seconds(tick);
        assert!(seconds < 359.0 / 60.0, "tick {tick}: {seconds}");
    }
    assert!(clock.seconds(COUNTDOWN_TICKS + 5000) >= 222.0 / 60.0);
}

/// HD's window, read from the EBOOT: on the release the clock jumps from
/// the free run's frame 203 to 3.83 s and loops every 86 ticks; the
/// capture's `GO` dark centres at +23, +61 and +109 ticks are 86 apart at
/// the first and third.
#[test]
fn hds_window_jumps_on_the_release_and_loops_86_ticks() {
    let clock = Clock::hd(GoEdge {
        frame: 203,
        settled_frame: 221,
        last_frame_before_exit: 359,
    })
    .expect("before the release");
    assert_eq!(clock.start_tick, 70);
    assert_eq!(HD_PRE_LAP_WINDOW.from, 3.83);
    assert_eq!(HD_PRE_LAP_WINDOW.to, 5.25);
    assert_eq!(HD_PRE_LAP_WINDOW.period(), 86);
    let release = COUNTDOWN_TICKS + 1;
    // Free-running until the release: the board is still red there.
    assert_eq!(clock.seconds(release - 1) * 60.0, 202.0);
    // On the release the clock is at the window's start, past the
    // digits' fade and `GO`'s alpha ramp, not at the edge.
    assert_eq!(clock.seconds(release), 3.83);
    for k in 0..2000 {
        let seconds = clock.seconds(release + k);
        assert!(HD_PRE_LAP_WINDOW.holds(seconds), "+{k}: {seconds}");
        assert_eq!(seconds, clock.seconds(release + k + 86), "+{k}");
    }
    // Frame 252.8, the first measured dip, is +23 ticks and again +109.
    let frame = |k: u64| clock.seconds(release + k) * 60.0;
    assert!((frame(23) - 252.8).abs() < 0.01, "{}", frame(23));
    assert!((frame(109) - 252.8).abs() < 0.01, "{}", frame(109));
    assert!((frame(61) - 290.8).abs() < 0.01, "{}", frame(61));
}

/// A clock already inside the window on its first tick carries on from
/// there and resets only when it leaves.
#[test]
fn a_clock_inside_the_window_is_not_reset() {
    let window = ReleaseWindow {
        from: 1.0,
        to: 2.0,
        from_tick: 0,
        extra_tick: false,
    };
    assert_eq!(window.period(), 60);
    assert_eq!(window.seconds(1.5, 0), 1.5);
    assert_eq!(window.seconds(1.5, 29), 1.5 + 29.0 / 60.0);
    assert_eq!(window.seconds(1.5, 30), 1.0);
    assert_eq!(window.seconds(1.5, 90), 1.0);
    assert_eq!(window.seconds(2.5, 0), 1.0);
    assert_eq!(window.seconds(0.5, 0), 1.0);
}

/// Pulse's clock runs free to the release, is reset to 3.2 s on the tick
/// after it - past the 181 green step, so `GO` is lit on that tick - and then
/// loops `[3.2, 5.5)` before the first crossing: frames 192..330, never the
/// `Board` teleport at 350 and never a digit.
#[test]
fn pulses_go_is_held_by_its_race_managers_window() {
    let clock = Clock::PULSE;
    assert_eq!(clock.window, Some(PULSE_PRE_LAP_WINDOW));
    assert_eq!(clock.seconds(COUNTDOWN_TICKS) * 60.0, 180.0);
    assert_eq!(clock.seconds(COUNTDOWN_TICKS + 1), 3.2);
    let period = PULSE_PRE_LAP_WINDOW.period();
    // 138 ticks inside [3.2, 5.5), plus the extra tick every reset costs:
    // 139 manager calls apart, read live (gantry-clock.md, 4b).
    assert_eq!(period, 139);
    for k in 1..3000 {
        let seconds = clock.seconds(COUNTDOWN_TICKS + k);
        assert!((3.2..5.5).contains(&seconds), "+{k}: {seconds}");
        assert!(seconds * 60.0 < 350.0, "+{k}: {seconds}");
    }
    assert_eq!(
        clock.seconds(COUNTDOWN_TICKS + 1 + period),
        clock.seconds(COUNTDOWN_TICKS + 1)
    );
}

/// Without a hold the clock is the plain timeline, as it was for every
/// title before this rule.
#[test]
fn the_race_start_clock_is_the_plain_timeline() {
    assert_eq!(Clock::FROM_RACE_START.seconds(90), 1.5);
    assert_eq!(Clock::PULSE.seconds(CLOCK_START_TICK + 60), 1.0);
}

/// The live read's loop lengths, in manager calls, for the four windows the
/// crossing count selects: 139, 181, 151 and 55 on Pulse. Each is the span in
/// ticks plus the one tick a reset costs; drop the extra tick and all four
/// come back one short, which drifts the board a frame every loop.
#[test]
fn pulses_loops_are_the_measured_lengths() {
    use super::super::PULSE_LAP_WINDOWS;
    let window = |(from, to): (f32, f32)| ReleaseWindow {
        from,
        to,
        from_tick: 0,
        extra_tick: true,
    };
    assert_eq!(PULSE_PRE_LAP_WINDOW.period(), 139);
    assert_eq!(window(PULSE_LAP_WINDOWS.between_laps).period(), 181);
    assert_eq!(window(PULSE_LAP_WINDOWS.final_lap_ahead).period(), 151);
    assert_eq!(window(PULSE_LAP_WINDOWS.chequered).period(), 55);
}

/// HD's loop was measured off a 30 fps capture and keeps no extra tick.
#[test]
fn hds_loop_keeps_no_extra_tick() {
    assert_eq!(HD_PRE_LAP_WINDOW.period(), 86);
    assert!(!std::hint::black_box(super::super::HD_LAP_WINDOWS).extra_tick);
}

#[test]
fn the_ticks_left_in_a_window_are_those_a_walk_through_it_counts() {
    for window in [
        HD_PRE_LAP_WINDOW,
        PULSE_PRE_LAP_WINDOW,
        PULSE_PS2_PRE_LAP_WINDOW,
    ] {
        let mut start = window.from;
        while window.holds(start) {
            let walked = (0u16..)
                .take_while(|&n| window.holds(start + f32::from(n) / 60.0))
                .count();
            assert_eq!(window.ticks_inside(start), walked as u64, "{start}");
            start += 0.0071;
        }
    }
}
