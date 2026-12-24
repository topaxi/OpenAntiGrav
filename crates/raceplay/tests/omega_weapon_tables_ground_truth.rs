//! Which weapon table an Omega race reads, off its own files: HD's circuits the unsuffixed pair and
//! 2048's the `_2048` one (`docs/ghidra/functions/ps4-omega-eu/weapon-tables.md`).
//!
//! **`#[ignore]`d**: needs the Omega packages under `data/extracted/ps4/`.

use oag_race::Mode;
use oag_tables::weapons::Weapon;

const MODESTO: &str = r"Data\environments\modesto_heights\track.vex";
const ALTIMA: &str = r"Data\Environments2048\altima\track.vex";

fn load(track: &str, mode: Mode) -> Option<oag_raceplay::SimLoad> {
    let source = oag_testdata::exact("data/extracted/ps4")?;
    let options = oag_raceplay::Options {
        source: source.display().to_string(),
        class: "VENOM".to_string(),
        track: Some(track.to_string()),
        mode,
        seed: Some(1),
        ribbon: true,
        ..oag_raceplay::Options::default()
    };
    Some(oag_raceplay::load_sim(&options).expect("loading the race"))
}

/// What a race loaded: the slowdowns of a Rocket, a Missile, a Quake, a Plasma, a Bomb, a Mine and a
/// Cannon round, then a Rocket's damage and what a LeachBeam repays.
fn figures(track: &str, mode: Mode, entry: &str) -> Option<[f32; 9]> {
    let loaded = load(track, mode)?;
    assert!(
        loaded.report.iter().any(|line| line.starts_with(entry)),
        "{track} {mode:?} did not read {entry}: {:#?}",
        loaded.report
    );
    let weapons = loaded.setup.weapons.as_ref().expect("a weapon table");
    // `(amount, seconds)`: 2048's circuits author a hit's camera shake, HD's leave it to the program.
    let shake = |weapon| weapons.hit_shake(weapon).map(|s| (s.amount, s.seconds));
    let authored = track == ALTIMA;
    for weapon in [
        Weapon::Rocket,
        Weapon::Missile,
        Weapon::Quake,
        Weapon::Plasma,
        Weapon::Mine,
        Weapon::Bomb,
    ] {
        assert_eq!(shake(weapon), authored.then_some((0.3, 0.6)), "{weapon:?}");
    }
    assert_eq!(shake(Weapon::Cannon), authored.then_some((0.2, 0.3)));
    assert_eq!(shake(Weapon::LeachBeam), None);
    let rocket = weapons.rocket().expect("a Rocket");
    Some([
        rocket.slowdown_time,
        weapons.missile().expect("a Missile").slowdown_time,
        weapons.quake().expect("a Quake").slowdown_time,
        weapons.plasma().expect("a Plasma").slowdown_time,
        weapons.bomb().expect("a Bomb").slowdown_time,
        weapons.mine().expect("a Mine").slowdown_time,
        weapons.cannon().expect("a Cannon").slowdown_time,
        rocket.damage,
        weapons.leach_beam().expect("a LeachBeam").repair,
    ])
}

#[test]
#[ignore = "needs the extracted Omega packages under data/extracted/ps4/"]
fn an_omega_race_reads_its_circuits_own_weapon_table() {
    let race = r"Data\XML\WeaponStats_Race";
    let Some(hd) = figures(MODESTO, Mode::SingleRace, &format!("{race}.xml:")) else {
        return;
    };
    assert_eq!(hd, [0.8, 1.0, 1.3, 1.3, 1.0, 0.1, 0.1, 10.0, 2.0]);
    let altima = figures(ALTIMA, Mode::SingleRace, &format!("{race}_2048.xml:")).expect("Omega");
    assert_eq!(altima, [0.4, 0.5, 0.7, 0.7, 0.5, 0.05, 0.05, 10.0, 30.0]);
}

#[test]
#[ignore = "needs the extracted Omega packages under data/extracted/ps4/"]
fn an_omega_eliminator_reads_its_circuits_own_weapon_table() {
    let elimination = r"Data\XML\WeaponStats_Elimination";
    let Some(hd) = figures(MODESTO, Mode::Eliminator, &format!("{elimination}.xml:")) else {
        return;
    };
    let altima = figures(
        ALTIMA,
        Mode::Eliminator,
        &format!("{elimination}_2048.xml:"),
    )
    .expect("Omega");
    assert_eq!((hd[7], altima[7]), (30.0, 20.0), "a Rocket's damage");
}
