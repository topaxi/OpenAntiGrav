//! What a weapon's hit does to the struck person's view, per title and mode, off each disc's own
//! weapon tables (`docs/ghidra/functions/vita-2048-eu-v104/camera-shake.md`,
//! `docs/ghidra/functions/ps4-omega-eu/weapon-tables.md`, "The screen shake").
//!
//! **`#[ignore]`d**: needs the images under `data/`.

use oag_race::Mode;
use oag_tables::weapons::Weapon;

const VITA: &str = "data/extracted/vita/PCSF00007";
const OMEGA: &str = "data/extracted/ps4";
const HD: &str = "data/images/hdfury-ps3-eu-dec.iso";

const ALTIMA_2048: &str = r"Data\art\published\environments\altima\track.vex";
const VINETA_PACK: &str = r"Data\art\published\DLC1\environments\Vineta_K\track.vex";
const MODESTO: &str = r"Data\environments\modesto_heights\track.vex";
const ALTIMA_OMEGA: &str = r"Data\Environments2048\altima\track.vex";

const WEAPONS: [Weapon; 8] = [
    Weapon::Rocket,
    Weapon::Missile,
    Weapon::Plasma,
    Weapon::Cannon,
    Weapon::Mine,
    Weapon::Quake,
    Weapon::Bomb,
    Weapon::LeachBeam,
];

/// Each of [`WEAPONS`]' `(size, seconds)`.
type Shakes = [Option<(f32, f32)>; 8];

/// Every weapon but the LeachBeam at the program's literal.
const LITERAL: Shakes = {
    let hit = Some((0.6, 0.6));
    [hit, hit, hit, hit, hit, hit, hit, None]
};

/// The `_2048` tables' own pairs.
const TABLE_2048: Shakes = {
    let hit = Some((0.3, 0.6));
    [hit, hit, hit, Some((0.2, 0.3)), hit, hit, hit, None]
};

struct Event {
    source: &'static str,
    track: &'static str,
    mode: Mode,
    campaign: Option<&'static str>,
    team: Option<&'static str>,
}

fn event(source: &'static str, track: &'static str, mode: Mode) -> Event {
    Event {
        source,
        track,
        mode,
        campaign: None,
        team: None,
    }
}

fn load(event: &Event) -> Option<oag_raceplay::SimLoad> {
    let source = oag_testdata::exact(event.source)?;
    let options = oag_raceplay::Options {
        source: source.display().to_string(),
        class: "VENOM".to_string(),
        track: Some(event.track.to_string()),
        mode: event.mode,
        add_on_campaign: event.campaign.map(str::to_string),
        team: event.team.map(str::to_string),
        seed: Some(1),
        ribbon: true,
        ..oag_raceplay::Options::default()
    };
    Some(oag_raceplay::load_sim(&options).expect("loading the race"))
}

/// Loads `event`, checks it read `table` and returns what its player's hits shake by.
#[track_caller]
fn shakes(event: &Event, table: &str) -> Option<Shakes> {
    let loaded = load(event)?;
    assert!(
        loaded.report.iter().any(|line| line
            .to_ascii_lowercase()
            .starts_with(&table.to_ascii_lowercase())),
        "{} {:?} did not read {table}: {:#?}",
        event.track,
        event.mode,
        loaded.report
    );
    let scale = loaded.setup.hit_shake.craft_scale[0];
    Some(WEAPONS.map(|weapon| {
        loaded
            .setup
            .hit_shake
            .shake(loaded.setup.weapons.as_ref(), Some(weapon))
            .map(|shake| (shake.amount * scale, shake.seconds))
    }))
}

#[test]
#[ignore = "needs the extracted Vita package in data/extracted/vita/"]
fn a_2048_race_shakes_by_its_modes_own_table() {
    for (mode, table) in [
        (Mode::SingleRace, r"Data\XML\weaponstats_Race_2048.xml:"),
        (
            Mode::Eliminator,
            r"Data\XML\weaponstats_Elimination_2048.xml:",
        ),
    ] {
        let Some(got) = shakes(&event(VITA, ALTIMA_2048, mode), table) else {
            return;
        };
        assert_eq!(got, TABLE_2048, "{mode:?}");
    }
}

#[test]
#[ignore = "needs the extracted Vita package in data/extracted/vita/"]
fn an_hd_or_fury_event_on_2048_shakes_by_hds_table_and_the_literal() {
    for (campaign, mode, table) in [
        ("HD", Mode::SingleRace, r"Data\XML\weaponstats_Race.xml:"),
        (
            "Fury",
            Mode::Eliminator,
            r"Data\XML\weaponstats_Elimination.xml:",
        ),
    ] {
        let event = Event {
            campaign: Some(campaign),
            team: Some("Feisar"),
            ..event(VITA, VINETA_PACK, mode)
        };
        let Some(got) = shakes(&event, table) else {
            return;
        };
        assert_eq!(got, LITERAL, "{campaign} {mode:?}");
    }
}

/// `(rocket slowdown, missile slowdown, LeachBeam repair, rocket damage)` and the Flash class's
/// human Turbo weight, which tell HD's tables from the `_2048` pair.
fn numbers(event: &Event) -> Option<([f32; 4], f32)> {
    use oag_tables::weapons::Weapon;
    let weapons = load(event)?.setup.weapons.expect("a weapon table");
    let rocket = weapons.rocket().expect("a Rocket");
    let flash = weapons.pickups_for("Flash").expect("Flash pickup odds");
    let turbo = flash
        .odds
        .iter()
        .find(|(weapon, _)| *weapon == Weapon::Turbo)
        .expect("a Turbo weight");
    Some((
        [
            rocket.slowdown_time,
            weapons.missile().expect("a Missile").slowdown_time,
            weapons.leach_beam().expect("a LeachBeam").repair,
            rocket.damage,
        ],
        turbo.1.human,
    ))
}

#[test]
#[ignore = "needs the extracted Vita package in data/extracted/vita/"]
fn an_hd_or_fury_event_on_2048_races_on_hds_weapon_numbers() {
    let event = |mode, campaign| Event {
        source: VITA,
        track: ALTIMA_2048,
        mode,
        campaign,
        team: None,
    };
    for (mode, campaign, expected) in [
        (Mode::SingleRace, Some("HD"), ([0.8, 1.0, 2.0, 10.0], 16.0)),
        (Mode::Eliminator, Some("Fury"), ([0.8, 1.0, 6.0, 30.0], 0.0)),
        (Mode::SingleRace, None, ([0.4, 0.5, 30.0, 10.0], 8.0)),
        (Mode::Eliminator, None, ([0.8, 1.0, 6.0, 20.0], 0.0)),
    ] {
        let Some(got) = numbers(&event(mode, campaign)) else {
            return;
        };
        assert_eq!(got, expected, "{mode:?} {campaign:?}");
    }
}

/// Auricom's fourth 2048 craft authors `camera_shake_multiplier="0.2"`, which the original
/// applies to the size and not the length.
#[test]
#[ignore = "needs the extracted Vita package in data/extracted/vita/"]
fn auricoms_fourth_2048_craft_shakes_a_fifth_as_hard() {
    let event = Event {
        team: Some("Auricom2048\\4"),
        ..event(VITA, ALTIMA_2048, Mode::SingleRace)
    };
    let Some(got) = shakes(&event, r"Data\XML\weaponstats_Race_2048.xml:") else {
        return;
    };
    let scaled = TABLE_2048.map(|shake| shake.map(|(amount, seconds)| (amount * 0.2, seconds)));
    assert_eq!(got, scaled);
}

#[test]
#[ignore = "needs the extracted Omega packages under data/extracted/ps4/"]
fn auricoms_fourth_2048_craft_shakes_a_fifth_as_hard_on_omega_too() {
    let event = Event {
        team: Some("Auricom2048\\4"),
        ..event(OMEGA, ALTIMA_OMEGA, Mode::SingleRace)
    };
    let Some(got) = shakes(&event, r"Data\XML\WeaponStats_Race_2048.xml:") else {
        return;
    };
    let scaled = TABLE_2048.map(|shake| shake.map(|(amount, seconds)| (amount * 0.2, seconds)));
    assert_eq!(got, scaled);
}

#[test]
#[ignore = "needs data/images/hdfury-ps3-eu-dec.iso"]
fn an_hd_race_shakes_by_the_literal_and_a_leach_beam_by_nothing() {
    for (mode, table) in [
        (Mode::SingleRace, r"Data\XML\weaponstats_Race.xml:"),
        (Mode::Eliminator, r"Data\XML\weaponstats_Elimination.xml:"),
    ] {
        let Some(got) = shakes(&event(HD, MODESTO, mode), table) else {
            return;
        };
        assert_eq!(got, LITERAL, "{mode:?}");
    }
}

#[test]
#[ignore = "needs the extracted Omega packages under data/extracted/ps4/"]
fn an_omega_race_shakes_by_its_circuits_table() {
    for (track, mode, table, expected) in [
        (
            MODESTO,
            Mode::SingleRace,
            r"Data\XML\WeaponStats_Race.xml:",
            LITERAL,
        ),
        (
            MODESTO,
            Mode::Eliminator,
            r"Data\XML\WeaponStats_Elimination.xml:",
            LITERAL,
        ),
        (
            ALTIMA_OMEGA,
            Mode::SingleRace,
            r"Data\XML\WeaponStats_Race_2048.xml:",
            TABLE_2048,
        ),
        (
            ALTIMA_OMEGA,
            Mode::Eliminator,
            r"Data\XML\WeaponStats_Elimination_2048.xml:",
            TABLE_2048,
        ),
    ] {
        let Some(got) = shakes(&event(OMEGA, track, mode), table) else {
            return;
        };
        assert_eq!(got, expected, "{track} {mode:?}");
    }
}
