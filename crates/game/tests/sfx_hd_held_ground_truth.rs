//! HD's `~AUTOPILOT`, travel loops, `~SHIELD` (every craft's) and `~LEACHATTACH`, and 2048's
//! last two, through
//! `Audio::race_tick`: each runs its list while its condition holds and stops
//! with it
//! (`docs/ghidra/functions/ps3-hdfury-eu/cue-variables.md`, "Held cues the game
//! starts and stops").
//!
//! **`#[ignore]`d and never run in CI**: it needs game content. Run with
//! `just test-data`.

use oag_core::math::Vec3;
use oag_gameplay::PlayerInputs;
use oag_raceplay as race;
use oag_weapons::projectile::Projectile;

const HD: &str = "hdfury-ps3-eu-dec.iso";
const VITA: &str = "data/extracted/vita/PCSF00007";

/// An HD race and a silent audio rig that has run a second, so the engine and
/// ambience voices are already open. `opponents` fields the whole grid.
fn settled(opponents: bool) -> Option<(race::Race, oag_sound::Audio)> {
    Some(settled_on(&oag_testdata::image(HD)?, opponents))
}

/// [`settled`] on any source.
fn settled_on(path: &std::path::Path, opponents: bool) -> (race::Race, oag_sound::Audio) {
    let mut loaded = race::load(&race::Options {
        source: path.display().to_string(),
        opponents,
        ..race::Options::default()
    })
    .expect("loading the race");
    // `ready` and `go` open voices partway through the counts below.
    loaded.setup.countdown_voice = false;
    let mut race = race::Race::start(loaded.setup, loaded.view, loaded.modules);
    let mut audio = oag_sound::Audio::open(
        &oag_sound::settings::Settings::default(),
        Some(std::path::PathBuf::from("/dev/null")),
        None,
        oag_audio::MIN_BUFFER,
        false,
    );
    for _ in 0..60 {
        race.tick(&PlayerInputs::none());
        oag_game::sound::race_tick(&mut audio, &mut race);
        audio.tick();
    }
    (race, audio)
}

fn voices(audio: &oag_sound::Audio) -> usize {
    audio.output().with_mixer(|mixer| mixer.active_voices())
}

/// Ticks the audio alone, so the world stays as the test left it.
fn listen(audio: &mut oag_sound::Audio, race: &mut race::Race, ticks: usize) {
    for _ in 0..ticks {
        oag_game::sound::race_tick(audio, race);
        audio.tick();
    }
}

/// One HD race load for all the claims, each re-measuring what is idle before it.
#[test]
#[ignore = "needs a disc image in data/images/"]
fn hd_s_held_lists_run_while_held_and_stop_with_their_condition() {
    let Some((mut race, mut audio)) = settled(false) else {
        return;
    };
    autopilot_runs_its_list_and_releases_into_two_closing_voices(&mut race, &mut audio);
    travel_loops_run_their_lists_while_flying(&mut race, &mut audio);
    shield_runs_its_list_while_it_is_up(&mut race, &mut audio);
    leach_attach_runs_its_list_while_its_beam_is_locked(&mut race, &mut audio);
}

fn autopilot_runs_its_list_and_releases_into_two_closing_voices(
    race: &mut race::Race,
    audio: &mut oag_sound::Audio,
) {
    let idle = voices(audio);
    race.core.sim.world.ships[0].autopilot_timer = 100.0;
    listen(audio, race, 1);
    // Three one-shots and the 90-degree loop, and `autopilot_eng`'s two voices.
    assert_eq!(voices(audio), idle + 4 + 2, "the opening voices");

    // Ten seconds on the intro and the line are over; the two loops play on,
    // with a blip some of the time.
    listen(audio, race, 600);
    let held = voices(audio);
    assert!(
        (idle + 2..=idle + 3).contains(&held),
        "{held} against {idle} idle"
    );

    race.core.sim.world.ships[0].autopilot_timer = 0.0;
    listen(audio, race, 1);
    assert_eq!(voices(audio), idle + 2, "the two voices after the `0x2b`");
    listen(audio, race, 600);
    assert_eq!(voices(audio), idle, "nothing outlived the release");
}

fn travel_loops_run_their_lists_while_flying(race: &mut race::Race, audio: &mut oag_sound::Audio) {
    use oag_tables::weapons::Weapon;
    // The Autopilot's timer is spent and its voices closed.
    let idle = voices(audio);
    let origin = race.core.sim.world.ships[0].physics.body.position;
    let flying = |kind| Projectile {
        kind: Some(kind),
        position: origin,
        owner: 0,
        lifetime: 5.0,
        ..Default::default()
    };
    race.core.sim.world.projectiles.slots[0] = flying(Weapon::Rocket);
    race.core.sim.world.projectiles.slots[1] = flying(Weapon::Plasma);
    race.core.sim.world.projectiles.slots[2] = flying(Weapon::Shuriken);
    race.core.sim.world.projectiles.slots[3] = flying(Weapon::Missile);
    listen(audio, race, 1);
    // `~ROCKETTVL` one loop; `~PLASMATVL`, `~SHURIKENTRAVEL` and `~MISSILETVL` a
    // loop and the first pair each.
    assert_eq!(voices(audio), idle + 1 + 3 + 3 + 3, "the four lists opened");
    // A second on, the pairs have been re-keyed and the loops are held.
    listen(audio, race, 60);
    assert!(voices(audio) >= idle + 3, "the loops are still held");

    for slot in 0..4 {
        race.core.sim.world.projectiles.slots[slot] = Projectile::default();
    }
    listen(audio, race, 1);
    assert_eq!(voices(audio), idle, "a held voice outlived its bolt");

    let stats = race.core.sim.quake_stats().expect("HD authors a Quake");
    // Launched at the player's own place on the road: `~QUAKETRAVEL` is not held out of its
    // range.
    let at = race.core.sim.world.ships[0]
        .standing
        .progress
        .expect("standing");
    listen(audio, race, 1);
    let idle = voices(audio);
    race.core.sim.world.quake = Some(oag_weapons::projectile::quake::Wave::launch(
        0, at, 1.0, &stats,
    ));
    race.tick(&PlayerInputs::none());
    // The 90-degree loop keys 15 master ticks (62 ms) after the 270-degree one.
    listen(audio, race, 5);
    assert!(race.quake_point().is_some(), "the wave has no road point");
    assert_eq!(voices(audio), idle + 2, "~QUAKETRAVEL's 270 and 90 loops");
    race.core.sim.world.quake = None;
    race.tick(&PlayerInputs::none());
    listen(audio, race, 1);
    assert_eq!(voices(audio), idle, "~QUAKETRAVEL outlived the wave");
}

fn shield_runs_its_list_while_it_is_up(race: &mut race::Race, audio: &mut oag_sound::Audio) {
    let idle = voices(audio);
    race.core.sim.world.ships[0].physics.shield_pickup_timer = 100.0;
    listen(audio, race, 1);
    // The player's block: the loops at 0, 300 and 60 degrees.
    assert_eq!(voices(audio), idle + 3, "~SHIELD's three loops");
    listen(audio, race, 600);
    assert_eq!(voices(audio), idle + 3, "the loops are held");
    race.core.sim.world.ships[0].physics.shield_pickup_timer = 0.0;
    listen(audio, race, 1);
    assert_eq!(voices(audio), idle, "~SHIELD outlived the shield");
}

/// A locked LeachBeam of `owner`'s, on the player's craft.
fn locked_beam(owner: u8) -> oag_weapons::projectile::leach_beam::Beam {
    use oag_weapons::projectile::leach_beam::{Beam, Kind};
    Beam {
        owner,
        target: 0,
        kind: Kind::Locked,
        age: 0.0,
        disconnected_at: None,
        first_drain: true,
        first_repair: true,
        damage: 0.0,
        repair: 0.0,
        range: 1_000.0,
        active_time: 100.0,
        energy_multiplier: 1.0,
        slow_ship_factor: 1.0,
        trip: None,
    }
}

fn leach_attach_runs_its_list_while_its_beam_is_locked(
    race: &mut race::Race,
    audio: &mut oag_sound::Audio,
) {
    // Past the shield's release, so nothing earlier is still ending.
    listen(audio, race, 600);
    let idle = voices(audio);
    race.core.sim.world.leach_beams[0] = Some(locked_beam(0));
    // A voice at once, two 62 ms on and one more at 125 ms.
    listen(audio, race, 1);
    assert_eq!(voices(audio), idle + 1, "~LEACHATTACH's first voice");
    listen(audio, race, 10);
    assert_eq!(voices(audio), idle + 4, "the list's four voices");
    assert_eq!(audio.leach_attach_voices(), 1);
    race.core.sim.world.leach_beams[0] = None;
    listen(audio, race, 1);
    assert_eq!(voices(audio), idle, "~LEACHATTACH outlived its beam");
}

/// `Craft_ActivateShield` and `0x00154558` put `~SHIELD` and `~LEACHATTACH` on
/// the shielded and the firing craft's own emitter
/// (`docs/ghidra/functions/ps3-hdfury-eu/cue-variables.md`).
#[test]
#[ignore = "needs a disc image in data/images/"]
fn hd_s_held_cues_ride_the_emitter_of_the_craft_they_belong_to() {
    let Some((mut race, mut audio)) = settled(true) else {
        return;
    };
    assert_eq!(race.core.sim.ship_count(), 8, "the whole grid");
    // Past the opening one-shots.
    listen(&mut audio, &mut race, 1200);
    opponents_shields_play_on_their_own_emitters(&mut race, &mut audio);
    leach_attach_is_heard_from_the_firing_craft(&mut race, &mut audio);
    rivals_holding_the_limit_leave_the_players_own_loops(&mut race, &mut audio);
}

/// `~SHIELD` and `~LEACHATTACH` allow three copies and cut the oldest. The player's own is opened
/// first and four rivals' after it, which would cut it; it is left out of the count
/// (`docs/ghidra/functions/vita-2048-eu-v104/cue-instance-limit.md`, "In the port, older
/// titles").
fn rivals_holding_the_limit_leave_the_players_own_loops(
    race: &mut race::Race,
    audio: &mut oag_sound::Audio,
) {
    let shields = |race: &mut race::Race, slots: std::ops::RangeInclusive<usize>, up: bool| {
        for slot in slots {
            race.core.sim.world.ships[slot].physics.shield_pickup_timer =
                if up { 100.0 } else { 0.0 };
        }
    };
    for slot in 1..=4 {
        put(race, slot, 8.0 + slot as f32, 0.0);
    }
    race.core.sim.world.leach_beams = Default::default();
    shields(race, 0..=7, false);
    listen(audio, race, 600);
    let idle = voices(audio);

    shields(race, 1..=4, true);
    listen(audio, race, 60);
    let rivals = voices(audio) - idle;
    shields(race, 1..=4, false);
    listen(audio, race, 600);
    assert_eq!(voices(audio), idle);

    shields(race, 0..=0, true);
    listen(audio, race, 1);
    shields(race, 1..=4, true);
    listen(audio, race, 60);
    assert_eq!(voices(audio), idle + rivals + 3, "the player's three loops");
    shields(race, 0..=4, false);
    listen(audio, race, 600);

    race.core.sim.world.leach_beams[0] = Some(locked_beam(0));
    listen(audio, race, 10);
    for owner in 1..=3 {
        race.core.sim.world.leach_beams[usize::from(owner)] = Some(locked_beam(owner));
    }
    listen(audio, race, 10);
    assert_eq!(audio.leach_attach_voices(), 4, "the player's beside three");
    race.core.sim.world.leach_beams = Default::default();
    listen(audio, race, 1);
}

/// Puts `slot`'s craft `ahead` units in front of the ears and `side` to one side.
fn put(race: &mut race::Race, slot: usize, ahead: f32, side: f32) {
    let listener = oag_game::sound::listener_of(race);
    let at = Vec3::from_array(listener.position)
        + Vec3::from_array(listener.forward) * ahead
        + Vec3::from_array(listener.right) * side;
    race.core.sim.world.ships[slot].physics.body.position = at;
}

fn craft_gain(race: &race::Race, slot: usize) -> f32 {
    let position = race.core.sim.world.ships[slot].physics.body.position;
    oag_audio::Emitter::craft(position.to_array())
        .place(&oag_game::sound::listener_of(race), 1.0)
        .map_or(0.0, |placed| placed.gain)
}

fn opponents_shields_play_on_their_own_emitters(
    race: &mut race::Race,
    audio: &mut oag_sound::Audio,
) {
    let shield = |race: &mut race::Race, slot: usize, seconds: f32| {
        race.core.sim.world.ships[slot].physics.shield_pickup_timer = seconds;
    };
    let held = |audio: &oag_sound::Audio, slot: usize| audio.opponent_shield_at(slot);
    put(race, 1, 20.0, 15.0);
    put(race, 2, 20_000.0, 0.0);
    shield(race, 1, 100.0);
    shield(race, 2, 100.0);
    listen(audio, race, 1);
    // Another craft's block: two loops, no modulator, still held ten seconds on.
    assert_eq!(held(audio, 1).expect("slot 1 holds its list").2, 2);
    listen(audio, race, 600);

    let near = held(audio, 1).expect("slot 1 holds its list");
    assert_eq!(near.0, craft_gain(race, 1), "heard from its own craft");
    assert!(
        near.0 > 0.0 && near.1.is_some_and(|pan| pan > 0.0),
        "{near:?}"
    );
    assert_eq!(near.2, 2, "the loops are held");
    assert_eq!(held(audio, 2), None, "out of the emitter's range: not held");

    // The voices ride the craft.
    put(race, 1, 20.0, -15.0);
    listen(audio, race, 1);
    let moved = held(audio, 1).expect("held");
    assert!(moved.1.is_some_and(|pan| pan < 0.0), "{moved:?}");

    shield(race, 1, 0.0);
    listen(audio, race, 1);
    assert_eq!(held(audio, 1), None, "a shield outlived its pickup");
    put(race, 2, 30.0, 0.0);
    listen(audio, race, 1);
    assert!(held(audio, 2).is_some(), "back in range: opened over");
    shield(race, 2, 0.0);
    listen(audio, race, 1);
    assert_eq!(held(audio, 2), None);

    // A full field: the player's three loops dry, and of the other seven's two each only
    // as many as the three copies `~SHIELD` allows.
    let before = voices(audio);
    let starved = audio.output().with_mixer(|mixer| mixer.starved());
    for slot in 0..8 {
        put(race, slot, 8.0 + slot as f32, 0.0);
        shield(race, slot, 100.0);
    }
    listen(audio, race, 60);
    assert_eq!(held(audio, 0), None, "the player's stays dry");
    let opponents: usize = (1..8).map(|slot| held(audio, slot).expect("held").2).sum();
    assert_eq!(opponents, 3 * 2, "three copies, the newest");
    assert_eq!(
        audio.output().with_mixer(|mixer| mixer.starved()),
        starved,
        "a voice was refused"
    );
    println!(
        "full field of shields: {} voices, {before} before",
        voices(audio)
    );
    for slot in 0..8 {
        shield(race, slot, 0.0);
    }
    listen(audio, race, 1);
    assert!((1..8).all(|slot| held(audio, slot).is_none()));
}

fn leach_attach_is_heard_from_the_firing_craft(
    race: &mut race::Race,
    audio: &mut oag_sound::Audio,
) {
    use oag_weapons::projectile::leach_beam::{Beam, Kind};
    put(race, 1, 20.0, 15.0);
    put(race, 2, 20_000.0, 0.0);
    race.core.sim.world.leach_beams[0] = Some(Beam {
        owner: 1,
        target: 2,
        kind: Kind::Locked,
        age: 0.0,
        disconnected_at: None,
        first_drain: true,
        first_repair: true,
        damage: 0.0,
        repair: 0.0,
        range: 100_000.0,
        active_time: 100.0,
        energy_multiplier: 1.0,
        slow_ship_factor: 1.0,
        trip: None,
    });
    listen(audio, race, 1);
    let heard = audio.leach_attach_at(0).expect("the list runs");
    // The midpoint is far out of range, so only the owner's emitter is heard.
    assert_eq!(heard.0, craft_gain(race, 1), "{heard:?}");
    assert!(heard.0 > 0.0, "{heard:?}");
    race.core.sim.world.leach_beams[0] = None;
    listen(audio, race, 1);
}

/// How many modulators the mixer runs.
fn modulators(audio: &oag_sound::Audio) -> usize {
    audio.output().with_mixer(|mixer| mixer.active_modulators())
}

/// 2048's `~SHIELD` and `~NGP_LEACHATTACH` hold the loops their lists key, under the modulators
/// they start, for as long as the shield or the beam is up, and leave neither behind
/// (`docs/ghidra/functions/vita-2048-eu-v104/handler-modulators.md`).
#[test]
#[ignore = "needs the extracted Vita package in data/extracted/vita/"]
fn the_held_cues_of_2048_start_hold_and_release_with_their_modulators() {
    let Some(path) = oag_testdata::exact(VITA) else {
        return;
    };
    let (mut race, mut audio) = settled_on(&path, true);
    let (race, audio) = (&mut race, &mut audio);
    // Out of everything's range, and past the opening one-shots.
    for slot in 1..usize::from(race.core.sim.ship_count()) {
        put(race, slot, 20_000.0, 0.0);
    }
    listen(audio, race, 1200);
    let idle = voices(audio);
    assert_eq!(modulators(audio), 0, "nothing idle asks for one");
    let shield = |race: &mut race::Race, slot: usize, seconds: f32| {
        race.core.sim.world.ships[slot].physics.shield_pickup_timer = seconds;
    };
    for _ in 0..3 {
        shield(race, 0, 100.0);
        listen(audio, race, 1);
        assert_eq!((voices(audio), modulators(audio)), (idle + 3, 1));
        listen(audio, race, 600);
        assert_eq!((voices(audio), modulators(audio)), (idle + 3, 1), "held");
        shield(race, 0, 0.0);
        listen(audio, race, 1);
        assert_eq!((voices(audio), modulators(audio)), (idle, 0), "released");
    }

    // Another craft's block: two loops and no modulator, on its own emitter.
    put(race, 1, 20.0, 15.0);
    listen(audio, race, 120);
    let idle = voices(audio);
    shield(race, 1, 100.0);
    listen(audio, race, 600);
    let held = audio.opponent_shield_at(1).expect("slot 1 holds its list");
    assert!(
        held.0 > 0.0 && held.1.is_some_and(|pan| pan > 0.0),
        "{held:?}"
    );
    assert_eq!((held.2, modulators(audio)), (2, 0));
    shield(race, 1, 0.0);
    listen(audio, race, 1);
    assert_eq!(audio.opponent_shield_at(1), None);
    assert_eq!(voices(audio), idle);

    use oag_weapons::projectile::leach_beam::{Beam, Kind};
    put(race, 2, 30.0, -15.0);
    listen(audio, race, 120);
    let idle = voices(audio);
    race.core.sim.world.leach_beams[0] = Some(Beam {
        owner: 1,
        target: 2,
        kind: Kind::Locked,
        age: 0.0,
        disconnected_at: None,
        first_drain: true,
        first_repair: true,
        damage: 0.0,
        repair: 0.0,
        range: 100_000.0,
        active_time: 100.0,
        energy_multiplier: 1.0,
        slow_ship_factor: 1.0,
        trip: None,
    });
    listen(audio, race, 1);
    let heard = audio.leach_attach_at(0).expect("the list runs");
    assert!(heard.0 > 0.0, "{heard:?}");
    // Past the two one-shots: the pair at 30 and 330 degrees and the pair at 90 and 270.
    listen(audio, race, 300);
    assert_eq!((voices(audio), modulators(audio)), (idle + 4, 1));
    race.core.sim.world.leach_beams[0] = None;
    listen(audio, race, 1);
    assert_eq!((voices(audio), modulators(audio)), (idle, 0));
}
