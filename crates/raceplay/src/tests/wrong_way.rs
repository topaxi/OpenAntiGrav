//! The `WrongWay` warning over a running race: its threshold, delay, blink and cue
//! (`docs/gameplay/wrong-way.md`).

use super::*;
use oag_core::math::Quat;
use oag_gameplay::PlayerInputs;
use oag_gameplay::cue::Cue;
use oag_title::hud::WrongWayArt;

fn race(mode: Mode) -> Race {
    let mut setup = setup(hulled_handling());
    setup.mode = mode;
    Race::start(
        setup,
        crate::tests::fixture_view(),
        crate::extensions::Prepared::default(),
    )
}

/// Holds the player's craft where it stands, turned `degrees` off the road, for `seconds`: the
/// ticks its warning showed on, and those its cue sounded on.
fn held(race: &mut Race, degrees: f32, seconds: f32) -> (Vec<usize>, Vec<usize>) {
    let mut body = race.core.sim.world.ships[0].physics.body;
    let along = race
        .core
        .sim
        .spline
        .nearest(body.position)
        .map(|(_, sample, _)| Vec3::from_array(sample.tangent))
        .expect("a road");
    let ahead = Quat::from_rotation_arc(body.forward(), along.normalize_or_zero());
    body.orientation = Quat::from_rotation_y(degrees.to_radians()) * ahead * body.orientation;
    let (mut shown, mut sounded) = (Vec::new(), Vec::new());
    for tick in 0..(seconds * 60.0) as usize {
        race.core.sim.world.ships[0].physics.body = body;
        race.core.sim.drain_cues();
        race.tick(&PlayerInputs::none());
        if race.readout().wrong_way_lit {
            shown.push(tick);
        }
        let cues = race.core.sim.pending_cues().iter();
        if cues.filter(|e| e.cue == Cue::WrongWay).count() > 0 {
            sounded.push(tick);
        }
    }
    (shown, sounded)
}

/// Puts the player's warning up and in a lit half of its blink, as a turned craft would have.
pub(super) fn light_the_warning(race: &mut Race) {
    for _ in 0..600 {
        race.wrong_way[0].advance(true, oag_race::wrong_way::DELAY, 1.0 / 60.0);
        if race.wrong_way_lit(0) {
            return;
        }
    }
    panic!("the warning never lit");
}

/// What a craft that stays turned round raises.
pub(super) fn turned_round() -> Option<Cue> {
    let (_, sounded) = held(&mut race(Mode::SingleRace), 180.0, 1.5);
    (!sounded.is_empty()).then_some(Cue::WrongWay)
}

#[test]
fn a_craft_turned_round_is_warned_after_the_delay_with_its_cue() {
    let mut race = race(Mode::SingleRace);
    let (shown, sounded) = held(&mut race, 180.0, 3.0);
    // Half a second of delay and two thirds of a second dark, then lit for as long.
    assert!((67..=70).contains(&shown[0]), "{shown:?}");
    assert_eq!(sounded.len(), 2, "{sounded:?}");
    assert_eq!(sounded[0], shown[0]);
    assert!(
        (79..=81).contains(&(sounded[1] - sounded[0])),
        "{sounded:?}"
    );
}

#[test]
fn a_craft_across_the_road_is_not_facing_back() {
    // cos 100 is -0.17 and cos 110 is -0.34, inside the threshold of -0.4; cos 120 is -0.5.
    for degrees in [0.0, 80.0, 100.0, 110.0] {
        let mut race = race(Mode::SingleRace);
        let (shown, sounded) = held(&mut race, degrees, 3.0);
        assert!(shown.is_empty() && sounded.is_empty(), "{degrees} degrees");
    }
    assert!(!held(&mut race(Mode::SingleRace), 120.0, 3.0).0.is_empty());
}

#[test]
fn a_craft_turned_for_less_than_the_delay_is_never_warned() {
    let mut race = race(Mode::SingleRace);
    for _ in 0..4 {
        assert_eq!(held(&mut race, 180.0, 0.45), (vec![], vec![]));
        assert_eq!(held(&mut race, 0.0, 0.1), (vec![], vec![]));
    }
}

#[test]
fn a_title_that_waits_longer_in_zone_waits_two_seconds_there_alone() {
    for (mode, art, first) in [
        (Mode::Zone, WrongWayArt::VITA, 157..=161),
        (Mode::Zone, WrongWayArt::LINEAGE, 67..=70),
        (Mode::SingleRace, WrongWayArt::VITA, 67..=70),
    ] {
        let mut race = race(mode);
        race.wrong_way_art = art;
        let (shown, _) = held(&mut race, 180.0, 4.0);
        assert!(first.contains(&shown[0]), "{mode:?} {art:?}: {}", shown[0]);
    }
}

#[test]
fn an_eliminator_of_2048s_own_shows_the_warning_without_its_cue() {
    for (art, cues) in [(WrongWayArt::VITA, 0), (WrongWayArt::LINEAGE, 2)] {
        let mut race = race(Mode::Eliminator);
        race.wrong_way_art = art;
        let (shown, sounded) = held(&mut race, 180.0, 3.0);
        assert!(!shown.is_empty(), "{art:?}");
        assert_eq!(sounded.len(), cues, "{art:?}");
    }
}
