//! 2048's weapon cues play from its own `Weapons_NGP.bnk` by its own names, the gift Cannon's
//! included (`docs/formats/2048-audio.md`, "Weapon cues").
//!
//! **`#[ignore]`d and never run in CI**: it needs the extracted Vita package. Pointing the
//! table's bank back at `weapons.bnk` (HD's, a stand-in) turns the first test red.

use oag_gameplay::PlayerInputs;
use oag_gameplay::cue::Cue;
use oag_gameplay::input::{Button, Input};
use oag_sound::sfx::{BankName, CueTables};
use oag_title::HashedCue;

const SOURCE: &str = "data/extracted/vita/PCSF00007";
const NGP: &str = r"Data\audio\sound\Weapons_NGP.bnk";

/// Cues of the weapons bank this lane leaves alone: the craft-death and explosion cues (their
/// triggers are another lane's), Detonator's mine and bomb blasts and the pad pickup.
const NOT_THIS_LANE: [Cue; 9] = [
    Cue::MineExplosion,
    Cue::BombExplosion,
    Cue::WeaponPickup,
    Cue::ShipExplosionPlayer,
    Cue::ShipExplosion,
    Cue::ShipDestroyed,
    Cue::ShipDestroyedStop,
    Cue::ShipOnFire,
    Cue::ShipOnFireStop,
];

fn load(team: Option<&str>) -> Option<oag_raceplay::Loaded> {
    let source = oag_testdata::exact(SOURCE)?;
    Some(
        oag_raceplay::load(&oag_raceplay::Options {
            source: source.display().to_string(),
            class: "VENOM".to_string(),
            team: team.map(str::to_string),
            seed: Some(1),
            mode: oag_race::Mode::SingleRace,
            ..oag_raceplay::Options::default()
        })
        .expect("loading the race"),
    )
}

/// Every weapon cue of this port, as the weapons bank holds it plus the lock-on in the HUD bank.
fn weapon_cues() -> Vec<Cue> {
    let mut cues: Vec<Cue> = Cue::ALL
        .into_iter()
        .filter(|cue| cue.bank() == BankName::Weapons || *cue == Cue::LockOn)
        .chain([Cue::PadRefused, Cue::CannonHeavy])
        .filter(|cue| !NOT_THIS_LANE.contains(cue))
        .collect();
    cues.dedup();
    cues
}

#[test]
#[ignore = "needs the extracted Vita package in data/extracted/vita/"]
fn every_weapon_cue_plays_from_the_ngp_bank_or_is_named_silent() {
    let Some(loaded) = load(None) else {
        return;
    };
    let table = oag_2048::race::SOUND_BANKS
        .hashed_cues
        .expect("2048 names its weapon cue table");
    assert_eq!(table.bank, NGP);
    let (mut plays, mut silent) = (0, 0);
    for cue in weapon_cues() {
        let row = table.get(cue.name());
        let loaded_cue = loaded.view.sounds.voices_available(cue);
        let wave = "sfx: ";
        match row {
            Some(HashedCue::Plays(name)) => {
                plays += 1;
                assert!(loaded_cue, "{} ({name}) did not load", cue.name());
                let line = loaded
                    .report
                    .iter()
                    .find(|l| l.starts_with(&format!("{wave}{name} -> ")))
                    .unwrap_or_else(|| panic!("no load line for {name}"));
                assert!(line.contains(&format!("from {NGP}")), "{line}");
            }
            Some(HashedCue::Unplayed { .. }) => {
                silent += 1;
                assert!(!loaded_cue, "{} is listed silent but plays", cue.name());
                assert!(
                    loaded
                        .report
                        .iter()
                        .any(|l| l.starts_with(&format!("sfx: {} not played: ", cue.name()))),
                    "{} is silent without a report line",
                    cue.name()
                );
            }
            None => panic!("{} is a weapon cue the table does not list", cue.name()),
        }
    }
    // Before: none of these loaded (every cue read HD's `weapons.bnk` by spelled name).
    assert_eq!((plays, silent), (29, 6), "the table moved");
    assert!(
        !loaded.report.iter().any(|l| l.contains("is a row of")),
        "a row names no cue"
    );
    assert!(
        !loaded
            .report
            .iter()
            .any(|l| l.contains("weapons.bnk") && l.contains("->")),
        "a cue still loads from HD's weapons.bnk"
    );
}

#[test]
#[ignore = "needs the extracted Vita package in data/extracted/vita/"]
fn the_gift_cannon_fires_the_heavy_shot() {
    let Some(loaded) = load(Some(r"Qirex2048\4")) else {
        return;
    };
    assert!(loaded.view.sounds.voices_available(Cue::CannonHeavy));
    let mut race = oag_raceplay::Race::start(loaded.setup, loaded.view, loaded.modules);
    let mut pad = Input::new();
    let mut raised = Vec::new();
    for tick in 0..oag_race::COUNTDOWN_TICKS + 60 * 12 {
        let mask = if tick > oag_race::COUNTDOWN_TICKS + 60 * 7 {
            Button::Square.bit()
        } else {
            0
        };
        pad.begin_frame(mask);
        race.tick(&PlayerInputs::single(oag_gameplay::InputSnapshot {
            buttons: pad,
            ..oag_gameplay::InputSnapshot::new()
        }));
        raised.extend(
            race.core
                .sim
                .drain_cues()
                .into_iter()
                .filter(|e| e.slot == 0),
        );
    }
    let heavy = raised.iter().filter(|e| e.cue == Cue::CannonHeavy).count();
    let plain = raised.iter().filter(|e| e.cue == Cue::Cannon).count();
    assert!(heavy > 0, "the gift Cannon never fired");
    assert_eq!(plain, 0, "a gifted round played the plain shot");
}
