//! The perfect start's cue: `TURBO`, raised once on a perfect-window launch.
//! See `race::perfect_start`.

use super::*;
use oag_gameplay::PlayerInputs;
use oag_gameplay::cue::Cue;

/// A time trial with a launch window whose player first thrusts inside the
/// perfect window: what `ExhaustFlare_OnPerfectStart` (`0x08904fd4`) raises
/// `TURBO` on. The disc-backed half, with the disc's own window, is
/// `launch_boost_ground_truth::only_a_perfect_start_fires_the_flare_and_turbo`.
pub(super) fn perfect_start() -> Vec<Cue> {
    perfect_start_in(Mode::TimeTrial).0
}

/// [`perfect_start`] in `mode`, and whether the player's engine flare was armed on the press.
fn perfect_start_in(mode: Mode) -> (Vec<Cue>, bool) {
    let mut race = Race::start(
        launch_setup_in(mode),
        crate::tests::fixture_view(),
        crate::extensions::Prepared::default(),
    );
    let mut buttons = Buttons::new();
    let mut raised = Vec::new();
    let mut plume = false;
    for tick in 0..oag_race::COUNTDOWN_TICKS + 40 {
        let press = tick >= oag_race::COUNTDOWN_TICKS + 12;
        race.tick(&PlayerInputs::single(buttons.tick(if press {
            CROSS
        } else {
            0
        })));
        raised.extend(race.core.sim.drain_cues().into_iter().map(|e| e.cue));
        plume |= race.exhaust().boost_timer() > 0.7;
    }
    (raised, plume)
}

/// The launch fixture: a time trial with the window above.
pub(super) fn launch_setup() -> SimSetup {
    launch_setup_in(Mode::TimeTrial)
}

/// [`launch_setup`] in `mode`, the grader flagged the way the loader flags it for that mode.
pub(super) fn launch_setup_in(mode: Mode) -> SimSetup {
    let mut setup = setup(hulled_handling());
    setup.mode = mode;
    setup.start_boost = Some(oag_physics::launch::StartBoost {
        window_start: 0.1,
        window_end: 0.35,
        stall_end: 0.45,
        overall_duration: 1.0,
        stall_mul: 1.2,
        normal_mul: 1.4,
        boost_mul: 1.6,
        graded: mode.grades_launch(),
    });
    setup
}

#[test]
fn a_perfect_start_raises_turbo_once_and_a_held_one_does_not() {
    let raised = perfect_start();
    assert_eq!(
        raised.iter().filter(|&&c| c == Cue::Turbo).count(),
        1,
        "{raised:?}"
    );
}

/// Zone's race manager never calls the launch grader, so a press inside the perfect window
/// plays no `TURBO`, arms no plume and pays no `Boost start`; a time trial's press does all
/// three. Fails if the mode's `grades_launch` is dropped or the grader runs in Zone.
#[test]
fn a_zone_start_raises_no_turbo_and_no_plume_while_a_time_trial_does() {
    let (cues, plume) = perfect_start_in(Mode::TimeTrial);
    assert_eq!(
        cues.iter().filter(|&&c| c == Cue::Turbo).count(),
        1,
        "{cues:?}"
    );
    assert!(plume, "a time trial's perfect press arms the plume");

    for mode in [Mode::Zone, Mode::Detonator] {
        let (cues, plume) = perfect_start_in(mode);
        assert!(!cues.contains(&Cue::Turbo), "{mode:?}: {cues:?}");
        assert!(!plume, "{mode:?}: the plume was armed");
    }
}
