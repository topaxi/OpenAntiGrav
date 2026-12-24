//! The three laws of 2048's prototype crafts that are per-title data, on 2048's and Omega's own
//! files: the Cannon's absorb by magazine, the damage-off recovery, and the Feisar prototype's
//! pad engine (`docs/ghidra/functions/vita-2048-eu-v104/prototype-abilities.md`).
//!
//! **`#[ignore]`d**: needs the Vita 2048 and Omega extractions under `data/extracted/`.

use oag_gameplay::PlayerInputs;
use oag_gameplay::cue::Cue;
use oag_gameplay::input::{Button, Input};
use oag_tables::weapons::Weapon;

const VITA: &str = "data/extracted/vita/PCSF00007";
const OMEGA: &str = "data/extracted/ps4";
const PROTOTYPE: &str = r"Feisar2048\4";

fn load(source: &str, mode: oag_race::Mode) -> Option<oag_raceplay::Loaded> {
    load_craft(source, mode, PROTOTYPE)
}

fn load_craft(source: &str, mode: oag_race::Mode, craft: &str) -> Option<oag_raceplay::Loaded> {
    load_on(source, mode, craft, None)
}

fn load_on(
    source: &str,
    mode: oag_race::Mode,
    craft: &str,
    track: Option<&str>,
) -> Option<oag_raceplay::Loaded> {
    let source = oag_testdata::exact(source)?;
    Some(
        oag_raceplay::load(&oag_raceplay::Options {
            source: source.display().to_string(),
            class: "VENOM".to_string(),
            team: Some(craft.to_string()),
            track: track.map(str::to_string),
            mode,
            seed: Some(1),
            ..oag_raceplay::Options::default()
        })
        .expect("loading the race"),
    )
}

/// A race past its countdown.
fn started(loaded: oag_raceplay::Loaded) -> oag_raceplay::Race {
    let mut race = oag_raceplay::Race::start(loaded.setup, loaded.view, loaded.modules);
    for _ in 0..oag_race::COUNTDOWN_TICKS + 60 {
        race.tick(&PlayerInputs::none());
    }
    race
}

fn circle() -> PlayerInputs {
    let mut buttons = Input::new();
    buttons.begin_frame(0);
    buttons.begin_frame(Button::Circle.bit());
    PlayerInputs::single(oag_gameplay::InputSnapshot {
        buttons,
        ..oag_gameplay::InputSnapshot::new()
    })
}

/// What one absorb press pays for a Cannon with `rounds` left, from a pool at a third.
fn absorbed(race: &mut oag_raceplay::Race, rounds: u8) -> f32 {
    let ship = &mut race.core.sim.world.ships[0];
    ship.pickup.weapon = Some(Weapon::Cannon);
    ship.pickup.cannon_rounds = rounds;
    ship.physics.shield = 30.0;
    race.tick(&circle());
    let ship = &race.core.sim.world.ships[0];
    assert_eq!(ship.pickup.weapon, None, "the press did not absorb");
    ship.physics.shield - 30.0
}

fn check_absorb(source: &str) {
    let Some(loaded) = load(source, oag_race::Mode::SingleRace) else {
        return;
    };
    let cannon = loaded
        .setup
        .weapons
        .as_ref()
        .and_then(oag_tables::weapons::WeaponStats::cannon)
        .expect("the title authors a Cannon");
    let full = cannon.rounds as u8;
    let mut race = started(loaded);
    for rounds in [full, full / 2, 1] {
        let paid = absorbed(&mut race, rounds);
        let want = cannon.absorb * f32::from(rounds) / f32::from(full);
        assert!(
            (paid - want).abs() < 1.0e-3,
            "{source}: {rounds} of {full} rounds paid {paid}, not {want}"
        );
    }
}

/// A damage-off craft above the floor climbs `per_second`, one below is raised to 20.
fn check_recovery(source: &str, craft: &str, track: Option<&str>, per_second: f32) {
    let Some(loaded) = load_on(source, oag_race::Mode::TimeTrial, craft, track) else {
        return;
    };
    let mut race = started(loaded);
    race.core.sim.world.ships[0].physics.shield = 30.0;
    for _ in 0..60 {
        race.tick(&PlayerInputs::none());
    }
    let above = race.core.sim.world.ships[0].physics.shield;
    assert!(
        (above - 30.0 - per_second).abs() < 1.0e-2,
        "{source}, {track:?}: {above}"
    );
    race.core.sim.world.ships[0].physics.shield = 1.0;
    race.tick(&PlayerInputs::none());
    let below = race.core.sim.world.ships[0].physics.shield;
    assert!((20.0..20.2).contains(&below), "{source}: {below}");
}

/// The team's file authors a 10-pad meter and a 250 engine range, and the engine amount moves
/// by `-0.25`, `0` and `+0.25` at 0, 5 and 10 pads.
fn check_engine(source: &str) {
    let Some(loaded) = load(source, oag_race::Mode::SingleRace) else {
        return;
    };
    let mut race = started(loaded);
    let ship = &mut race.core.sim.world.ships[0];
    assert_eq!(ship.armament.pad_meter, Some(10), "{source}");
    assert_eq!(ship.armament.pad_engine_range, 250.0, "{source}");
    let stock = ship.handling.engine.amount;
    for (count, offset) in [(0, -0.25), (5, 0.0), (10, 0.25)] {
        ship.pad_meter.count = count;
        let got = ship.driven_handling().engine.amount;
        assert!(
            (got - stock - offset).abs() < 1.0e-6,
            "{source}: {count} pads: {got} against {stock}"
        );
    }
}

/// The prototype's pad post is decoded out of the title's ship bank and is not silence.
fn check_cue(source: &str) {
    let Some(loaded) = load(source, oag_race::Mode::SingleRace) else {
        return;
    };
    let sounds = &loaded.view.sounds;
    let mut rng = oag_core::Rng::new(1);
    let voices = sounds
        .voices(Cue::SpeedupPadProto, &mut rng)
        .unwrap_or_else(|| panic!("{source}: not loaded: {:#?}", loaded.report));
    assert!(!voices.is_empty(), "{source}");
    let mut mixer = oag_audio::Mixer::new(48_000);
    for voice in &voices {
        mixer.play(oag_audio::Play::once(
            voice.sound.clone(),
            oag_audio::Bus::Sfx,
        ));
    }
    let mut out = vec![0.0_f32; 2 * 48_000];
    mixer.render(&mut out);
    assert!(
        out.iter().any(|sample| sample.abs() > 0.01),
        "{source}: the post renders silence"
    );
    assert!(
        loaded
            .report
            .iter()
            .any(|line| line.contains("FeisarProtoSpeedPad") && line.contains("Ship_NGP.bnk")),
        "{source}: no load line: {:#?}",
        loaded.report
    );
}

#[test]
#[ignore = "needs the extracted Vita package under data/extracted/vita/"]
fn the_2048_cannon_absorb_pays_by_the_magazine_left() {
    check_absorb(VITA);
}

#[test]
#[ignore = "needs the extracted Omega packages under data/extracted/ps4/"]
fn the_omega_cannon_absorb_pays_by_the_magazine_left() {
    check_absorb(OMEGA);
}

#[test]
#[ignore = "needs the extracted Vita package under data/extracted/vita/"]
fn the_2048_damage_off_craft_recovers_ten_a_second() {
    check_recovery(VITA, PROTOTYPE, None, 10.0);
}

#[test]
#[ignore = "needs the extracted Omega packages under data/extracted/ps4/"]
fn the_omega_damage_off_craft_recovers_ten_a_second_on_a_2048_circuit() {
    let altima = r"Data\Environments2048\altima\track.vex";
    check_recovery(OMEGA, PROTOTYPE, Some(altima), 10.0);
}

#[test]
#[ignore = "needs the extracted Omega packages under data/extracted/ps4/"]
fn the_omega_damage_off_craft_recovers_four_a_second_on_an_hd_circuit() {
    let modesto = r"Data\environments\modesto_heights\track.vex";
    check_recovery(OMEGA, "Feisar", Some(modesto), 4.0);
}

#[test]
#[ignore = "needs the extracted Vita package under data/extracted/vita/"]
fn the_2048_feisar_prototypes_engine_follows_its_counted_pads() {
    check_engine(VITA);
}

#[test]
#[ignore = "needs the extracted Omega packages under data/extracted/ps4/"]
fn the_omega_feisar_prototypes_engine_follows_its_counted_pads() {
    check_engine(OMEGA);
}

#[test]
#[ignore = "needs the extracted Vita package under data/extracted/vita/"]
fn the_2048_prototype_pad_cue_plays_from_the_ship_bank() {
    check_cue(VITA);
}

/// Omega posts the same cue, but its bank authors the event with no action, so it is silent.
#[test]
#[ignore = "needs the extracted Omega packages under data/extracted/ps4/"]
fn the_omega_prototype_pad_event_has_no_action() {
    let Some(source) = oag_testdata::exact(OMEGA) else {
        return;
    };
    let mut archives =
        oag_assets::source::Archives::open(&source.display().to_string(), oag_omega::TITLE)
            .expect("opening Omega");
    let blob = archives
        .read_name(r"Data\audio\sound\Ship_NGP.bnk")
        .expect("the ship bank");
    let bank = oag_formats::wwise::Bank::parse(&blob).expect("a Wwise bank");
    for name in [
        "FeisarProtoSpeedPad__Ship_NGP",
        "FeisarProtoSpeedPad_PC__Ship_NGP",
    ] {
        let id = oag_formats::wwise::name_hash(name);
        let actions: Vec<&[u8]> = bank
            .objects_with_id(id)
            .filter(|object| object.kind == oag_formats::wwise::Kind::Event)
            .map(|object| &blob[object.body.clone()])
            .collect();
        assert_eq!(actions, [[0u8; 4].as_slice()], "{name}: a count of zero");
    }
    let Some(loaded) = load(OMEGA, oag_race::Mode::SingleRace) else {
        return;
    };
    assert!(
        !loaded.view.sounds.voices_available(Cue::SpeedupPadProto),
        "silent on Omega"
    );
    assert!(
        loaded
            .report
            .iter()
            .any(|line| line.starts_with("sfx: SPEEDUPPAD_PROTO not played: ")),
        "{:#?}",
        loaded.report
    );
}

/// Piranha's prototype with no button down: full thrust from the green light, which this
/// engine's launch grader calls a stall. Steering opens the airbrake on that side to 10 of 100,
/// and a craft without the attributes does neither
/// (`docs/ghidra/functions/vita-2048-eu-v104/prototype-abilities.md`, "In this engine").
fn check_person_abilities(source: &str) {
    use oag_physics::launch::Grade;
    let flown = |craft: &str| {
        let mut race = started(load_craft(source, oag_race::Mode::SingleRace, craft)?);
        let ship = &race.core.sim.world.ships[0].physics;
        let (thrust, grade) = (ship.thrust, ship.launch.grade);
        let steer = PlayerInputs::single(oag_gameplay::InputSnapshot {
            stick_x: 1.0,
            ..oag_gameplay::InputSnapshot::new()
        });
        for _ in 0..30 {
            race.tick(&steer);
        }
        let ship = &race.core.sim.world.ships[0].physics;
        Some((thrust, grade, ship.airbrake_left, ship.airbrake_right))
    };
    let Some(prototype) = flown(r"Piranha2048\4") else {
        return;
    };
    let (thrust, grade, left, right) = prototype;
    assert_eq!(
        (thrust, grade, left),
        (100.0, Grade::Stall, 0.0),
        "{source}"
    );
    assert!((right - 10.0).abs() < 1.0e-4, "{source}: {right}");
    let (thrust, grade, left, right) = flown(r"Piranha2048\1").expect("the same source");
    assert_eq!((thrust, left, right), (0.0, 0.0, 0.0), "{source}");
    assert_ne!(grade, Grade::Stall, "{source}");
}

#[test]
#[ignore = "needs the extracted Vita package under data/extracted/vita/"]
fn the_2048_piranha_prototype_thrusts_by_itself_and_airbrakes_off_the_stick() {
    check_person_abilities(VITA);
}

#[test]
#[ignore = "needs the extracted Omega packages under data/extracted/ps4/"]
fn the_omega_piranha_prototype_thrusts_by_itself_and_airbrakes_off_the_stick() {
    check_person_abilities(OMEGA);
}
