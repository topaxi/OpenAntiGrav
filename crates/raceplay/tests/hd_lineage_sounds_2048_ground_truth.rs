//! What a 2048 race of the HD or Fury campaign loads, row by row of
//! `docs/ghidra/functions/vita-2048-eu-v104/hd-lineage-sounds.md`, against a native race.

use oag_gameplay::cue::{Cue, PickupVoice, RaceVoice};

const SOURCE: &str = "data/extracted/vita/PCSF00007";

const SPEECH: &str = r"Data\audio\sound\speech.bnk";
const SPEECH_ZONE: &str = r"Data\audio\DLC1\speech_zone.bnk";
const SPEECH_ELIM: &str = r"Data\audio\DLC1\speech_elim.bnk";
const SPEECH_DET: &str = r"Data\audio\DLC1\speech_det.bnk";
const SPEECH_ZBATTLE: &str = r"Data\audio\DLC1\speech_zbattle.bnk";
const RESULTS: &str = r"Data\audio\sound\speech_results.bnk";
const WEAPONS: &str = r"Data\audio\sound\weapons.bnk";
const WEAPONS_DET: &str = r"Data\audio\DLC1\weapons_det.bnk";
const WEAPONS_NITRO: &str = r"Data\audio\DLC1\weapons_nitro.bnk";
const SHIP: &str = r"Data\audio\sound\shipHD.bnk";
const SHIP_ZONE: &str = r"Data\audio\sound\Ship_NGP_Zone.bnk";

/// A port cue, the bank that must give it and the name it is read under.
type Row = (Cue, &'static str, &'static str);

fn load(mode: oag_race::Mode, campaign: Option<&str>) -> Option<oag_raceplay::Loaded> {
    let source = oag_testdata::exact(SOURCE)?;
    let loaded = oag_raceplay::load(&oag_raceplay::Options {
        source: source.display().to_string(),
        class: "VENOM".to_string(),
        seed: Some(1),
        mode,
        add_on_campaign: campaign.map(str::to_string),
        // A campaign race flies HD's roster (`Session::launch_campaign_race`).
        team: campaign.map(|_| "Feisar".to_string()),
        opponent_teams: campaign
            .map(|_| ["Qirex", "Auricom", "Piranha"].map(str::to_string).to_vec())
            .unwrap_or_default(),
        ..oag_raceplay::Options::default()
    })
    .expect("loading the race");
    Some(loaded)
}

#[track_caller]
fn check(loaded: &oag_raceplay::Loaded, rows: &[Row]) {
    let mut rng = oag_core::rng::Rng::new(1);
    for &(cue, bank, name) in rows {
        let from = format!("from {bank}");
        let start = format!("sfx: {name} -> ");
        assert!(
            loaded
                .report
                .iter()
                .any(|line| line.starts_with(&start) && line.contains(&from)),
            "{cue:?}: no {name} from {bank}: {:#?}",
            loaded.report
        );
        assert!(
            loaded.view.sounds.pick(cue, &mut rng).is_some(),
            "{cue:?} did not load"
        );
    }
}

#[track_caller]
fn silent(loaded: &oag_raceplay::Loaded, cues: &[Cue]) {
    let mut rng = oag_core::rng::Rng::new(1);
    for &cue in cues {
        assert!(
            loaded.view.sounds.pick(cue, &mut rng).is_none(),
            "{cue:?} is played where the original plays nothing"
        );
    }
}

/// The announcer lines of every mode, `speech` being the mode's bank.
fn announcer(speech: &'static str, complete: &'static str) -> Vec<Row> {
    vec![
        (Cue::PerfectLap, speech, "PERFECT_LAP"),
        (Cue::NewLapRecord, speech, "NEW_LAP_REC"),
        (Cue::Ready, speech, "ready"),
        (Cue::Go, speech, "go"),
        (Cue::StartBeat, speech, "HBEAT"),
        (Cue::RaceVoice(RaceVoice::FinalLap), RESULTS, "FINAL_LAP"),
        (Cue::RaceVoice(RaceVoice::Complete), RESULTS, complete),
    ]
}

fn ship_lines() -> Vec<Row> {
    vec![
        (Cue::ShieldActive, SPEECH, "shieldactive"),
        (Cue::Engaging, SPEECH, "autopilot_eng"),
        (Cue::Disengaging, SPEECH, "disengaging"),
        (Cue::ContElim, SPEECH, "cont_elim"),
    ]
}

/// The weapons rows whose names every weapons bank of the lineage holds.
fn shared_weapons(bank: &'static str) -> Vec<Row> {
    vec![
        (Cue::Turbo, bank, "TURBO"),
        (Cue::Absorb, bank, "ABSORB"),
        (Cue::Shield, bank, "~SHIELD"),
        (Cue::WeaponPadActivate, bank, "WEAPONPICKUP"),
        (Cue::WeaponPickup, bank, "WEAPONPICKUP"),
        (Cue::SpeedupPad, bank, "SPEEDUPPAD"),
        (Cue::Message, bank, "MESSAGE"),
        (Cue::WrongWay, bank, "WRONGWAY"),
    ]
}

fn all_weapons() -> Vec<Row> {
    let own = [
        (Cue::LockOn, "~ROCKLOCK"),
        (Cue::Autopilot, "~AUTOPILOT"),
        (Cue::MineLaunch, "MINELAUNCH"),
        (Cue::Plasma, "PLASMA"),
        (Cue::PlasmaTravel, "~PLASMATVL"),
        (Cue::PlasmaHitWall, "PLASMAHITWALL"),
        (Cue::PlasmaHitShip, "PLASMAHITSHIP"),
        (Cue::Rocket, "ROCKET"),
        (Cue::RocketTravel, "~ROCKETTVL"),
        (Cue::RocketHitWall, "ROCKEXPLWALL"),
        (Cue::RocketHitShip, "ROCKEXPLSHIP"),
        (Cue::Missile, "MISSILE"),
        (Cue::MissileTravel, "~MISSILETVL"),
        (Cue::MissileHitWall, "MISSILEEXPWALL"),
        (Cue::MissileHitShip, "ROCKEXPLSHIP"),
        (Cue::MissileExpire, "ROCKEXPLWALL"),
        (Cue::Cannon, "CANNON"),
        (Cue::CannonHeavy, "CANNON"),
        (Cue::CannonHitWall, "CANNONEXPLWALL"),
        (Cue::CannonHitShip, "CANNONEXPLSHIP"),
        (Cue::QuakeLaunch, "QUAKELAUNCH"),
        (Cue::QuakeHit, "QUAKEHIT"),
        (Cue::QuakeTravel, "~QUAKETRAVEL"),
        (Cue::Leach, "LEACH"),
        (Cue::LeachFail, "LEACHFAIL"),
        (Cue::LeachAttach, "~LEACHATTACH"),
        (Cue::LeachEnergy, "LEACHENERGY"),
        (Cue::ShurikenLaunch, "SHURIKEN"),
        (Cue::ShurikenTravel, "~SHURIKENTRAVEL"),
        (Cue::Repulsor, "REPULSOR"),
        (Cue::ShipDestroyed, "~SHIP_DESTROYED"),
        (Cue::ShipOnFire, "~SHIP_ONFIRE"),
        (Cue::ShipExplosion, "EXPLBIG"),
        (Cue::ShipExplosionPlayer, "EXPLBIG_PC"),
        (Cue::BombExplosion, "BOMBEXPL"),
    ];
    let mut rows = shared_weapons(WEAPONS);
    rows.extend(own.map(|(cue, name)| (cue, WEAPONS, name)));
    rows
}

const UNPLAYED: [Cue; 10] = [
    Cue::PickupVoice(PickupVoice::Turbo),
    Cue::PickupVoice(PickupVoice::Rockets),
    Cue::PassVoice,
    Cue::ElitePassVoice,
    Cue::RaceVoice(RaceVoice::Place1),
    Cue::RaceVoice(RaceVoice::Place8),
    Cue::PadRefused,
    Cue::SpeedupPadTeam,
    Cue::WeaponPadOffensive,
    Cue::WeaponPadDefensive,
];

/// The voices and the last end, in seconds, of one post of `cue`.
fn posted(loaded: &oag_raceplay::Loaded, cue: Cue, player: bool) -> (usize, f64) {
    let mut rng = oag_core::rng::Rng::new(1);
    let voices = loaded
        .view
        .sounds
        .voices_for(cue, player, &mut rng)
        .unwrap_or_else(|| panic!("{cue:?} did not load"));
    let end = voices
        .iter()
        .map(|voice| voice.delay + f64::from(voice.sound.seconds()))
        .fold(0.0, f64::max);
    (voices.len(), end)
}

#[test]
#[ignore = "needs the extracted Vita package in data/extracted/vita/"]
fn a_campaign_turbo_is_hds_short_one_and_a_native_one_is_not() {
    let Some(campaign) = load(oag_race::Mode::SingleRace, Some("HD")) else {
        return;
    };
    let Some(native) = load(oag_race::Mode::SingleRace, None) else {
        return;
    };
    let (player, end) = posted(&campaign, Cue::Turbo, true);
    assert_eq!(player, 6);
    assert!((2.0..2.4).contains(&end), "{end}");
    assert_eq!(posted(&campaign, Cue::Turbo, false).0, 3);
    let (own, own_end) = posted(&native, Cue::Turbo, true);
    assert_eq!(own, 2);
    assert!(own_end > 4.0, "{own_end}");
}

/// Every HD engine layer resolves, the air brake and the magstrip come from the ship bank.
#[track_caller]
fn check_ship(loaded: &oag_raceplay::Loaded, bank: &str) {
    let layers: Vec<&String> = loaded
        .report
        .iter()
        .filter(|line| line.starts_with("xfade:") && line.contains("playable"))
        .collect();
    assert!(!layers.is_empty(), "{:#?}", loaded.report);
    for line in layers {
        let (playable, total) = line
            .split("-> ")
            .nth(1)
            .and_then(|rest| rest.split_once(" of "))
            .map(|(a, b)| (a, b.split(' ').next().unwrap_or_default()))
            .unwrap_or_else(|| panic!("{line}"));
        assert_eq!(playable, total, "{line}");
    }
    assert!(
        loaded
            .report
            .iter()
            .any(|line| line.starts_with("flaps:") && line.ends_with(bank)),
        "{:#?}",
        loaded.report
    );
    check(
        loaded,
        &[(
            Cue::Magstrip,
            if bank == SHIP { SHIP } else { SHIP_ZONE },
            "~magstrip01",
        )],
    );
    assert!(
        loaded
            .view
            .sounds
            .contact_voices(
                Cue::Collision,
                [0, 0, 1, 0],
                &mut oag_core::rng::Rng::new(1)
            )
            .is_some(),
        "no contact cue loaded"
    );
}

#[test]
#[ignore = "needs the extracted Vita package in data/extracted/vita/"]
fn an_hd_campaign_single_race_plays_hds_banks() {
    let Some(loaded) = load(oag_race::Mode::SingleRace, Some("HD")) else {
        return;
    };
    check(&loaded, &announcer(SPEECH, "RACE_COMPLETE"));
    check(&loaded, &ship_lines());
    check(&loaded, &all_weapons());
    silent(&loaded, &UNPLAYED);
    check_ship(&loaded, SHIP);
}

#[test]
#[ignore = "needs the extracted Vita package in data/extracted/vita/"]
fn a_fury_campaign_zone_race_plays_the_zone_banks() {
    let Some(loaded) = load(oag_race::Mode::Zone, Some("Fury")) else {
        return;
    };
    check(&loaded, &announcer(SPEECH_ZONE, "SESS_COMPLETE"));
    check(
        &loaded,
        &[
            (Cue::Turbo, WEAPONS, "TURBO"),
            (Cue::SpeedupPad, SHIP_ZONE, "ZONE_Pads"),
        ],
    );
    silent(&loaded, &UNPLAYED);
    check_ship(&loaded, SHIP_ZONE);
    let mut rng = oag_core::rng::Rng::new(1);
    for posted_at in [6, 11, 101] {
        assert!(
            loaded.view.announcer.pick(posted_at, &mut rng).is_some(),
            "zone {posted_at}: {:#?}",
            loaded.report
        );
    }
}

#[test]
#[ignore = "needs the extracted Vita package in data/extracted/vita/"]
fn campaign_combat_races_take_their_modes_banks() {
    let Some(eliminator) = load(oag_race::Mode::Eliminator, Some("Fury")) else {
        return;
    };
    check(&eliminator, &announcer(SPEECH_ELIM, "SESS_COMPLETE"));
    check(
        &eliminator,
        &[
            (Cue::ShieldActive, SPEECH_ELIM, "shieldactive"),
            (Cue::ContElim, SPEECH_ELIM, "cont_elim"),
        ],
    );
    check(&eliminator, &all_weapons());
    let Some(detonator) = load(oag_race::Mode::Detonator, Some("Fury")) else {
        return;
    };
    check(&detonator, &shared_weapons(WEAPONS_DET)[..3]);
    check(&detonator, &announcer(SPEECH_DET, "SESS_COMPLETE"));
    check(
        &detonator,
        &[
            (Cue::EmpReady, SPEECH_DET, "EMPREADY"),
            (Cue::EmpFull, SPEECH_DET, "EMPFULL"),
        ],
    );
    let Some(battle) = load(oag_race::Mode::ZoneBattle, Some("Fury")) else {
        return;
    };
    check(&battle, &shared_weapons(WEAPONS_NITRO)[..3]);
    check(&battle, &announcer(SPEECH_ZBATTLE, "SESS_COMPLETE"));
}

#[test]
#[ignore = "needs the extracted Vita package in data/extracted/vita/"]
fn a_native_2048_race_keeps_its_own_sounds() {
    let Some(loaded) = load(oag_race::Mode::SingleRace, None) else {
        return;
    };
    let ngp = r"Data\audio\sound\Weapons_NGP.bnk";
    check(
        &loaded,
        &[
            (Cue::Turbo, ngp, "NGP_Turbo"),
            (Cue::Absorb, ngp, "NGP_Absorb"),
            (Cue::LockOn, ngp, "~NGP_MissileLock"),
            (Cue::WeaponPadActivate, ngp, "ActivateWPad"),
        ],
    );
    assert!(
        loaded
            .report
            .iter()
            .any(|line| line.contains("RACE_Final_lap") && line.contains("Speech_NGP.bnk")),
        "{:#?}",
        loaded.report
    );
    assert!(loaded.view.sounds.lineage_voices.is_none());
    silent(&loaded, &[Cue::Magstrip]);
}

/// A Racebox field mixing both families: each craft's layers come from its own family's bank.
#[test]
#[ignore = "needs the extracted Vita package in data/extracted/vita/"]
fn a_racebox_field_gives_every_craft_the_engine_of_its_family() {
    let Some(source) = oag_testdata::exact(SOURCE) else {
        return;
    };
    let loaded = oag_raceplay::load(&oag_raceplay::Options {
        source: source.display().to_string(),
        class: "VENOM".to_string(),
        seed: Some(1),
        mode: oag_race::Mode::SingleRace,
        team: Some("Feisar".to_string()),
        // One craft of each family by hand: the draw alone takes the player's family.
        grid_teams: ["Qirex2048", "Auricom", "Piranha2048", "Goteki"]
            .map(|team| Some(team.to_string()))
            .to_vec(),
        ..oag_raceplay::Options::default()
    })
    .expect("loading the race");
    assert!(loaded.view.sounds.lineage_voices.is_none());
    let mut families = std::collections::BTreeSet::new();
    for line in loaded
        .report
        .iter()
        .filter(|line| line.starts_with("xfade:") && line.contains("playable"))
    {
        let (entry, counts) = line.split_once("-> ").expect("counts");
        let (playable, rest) = counts.split_once(" of ").expect("counts");
        // A 2048 table's own gap (one layer of some) is its bank's, not the field's.
        if entry.contains("2048") {
            assert_ne!(playable, "0", "{line}");
        } else {
            assert_eq!(
                playable,
                rest.split(' ').next().unwrap_or_default(),
                "{line}"
            );
        }
        families.insert(entry.contains("2048"));
    }
    assert_eq!(families.len(), 2, "{:#?}", loaded.report);
}

#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn a_campaign_race_loads_the_results_lines_and_a_zone_race_its_class_lines() {
    let medals = [
        (Cue::MedalGold, RESULTS, "gold_med"),
        (Cue::MedalSilver, RESULTS, "silver_med"),
        (Cue::MedalBronze, RESULTS, "bronze_med"),
        (
            Cue::RaceVoice(RaceVoice::TournamentComplete),
            RESULTS,
            "TOURN_COMPLETE",
        ),
    ];
    for campaign in ["HD", "Fury"] {
        let Some(loaded) = load(oag_race::Mode::Tournament, Some(campaign)) else {
            return;
        };
        check(&loaded, &medals);
        assert_eq!(loaded.view.sounds.speech_queue_ticks(), Some([90, 300]));
    }
    let Some(zone) = load(oag_race::Mode::Zone, Some("HD")) else {
        return;
    };
    let announcer = &zone.view.announcer;
    let mut rng = oag_core::rng::Rng::new(1);
    for at in [1, 2, 3, 5, 7, 12, 16, 20, 27, 35, 42, 50, 60, 75] {
        assert!(
            announcer.class_voices(at, &mut rng).is_some(),
            "no class line at zone {at}: {:#?}",
            announcer.report
        );
    }
    assert!(announcer.class_voices(4, &mut rng).is_none());
    // The step keeps its tone and posts no line of 2048's.
    let class = &zone.view.class_announcer;
    assert!(class.tone_voices(&mut rng).is_some(), "no class tone");
    for stage in 1..=17 {
        assert!(
            class.line_voices(stage, &mut rng).is_none(),
            "stage {stage}"
        );
    }
    let Some(native) = load(oag_race::Mode::Zone, None) else {
        return;
    };
    assert!(native.view.announcer.class_voices(1, &mut rng).is_none());
    assert!(
        native
            .view
            .class_announcer
            .line_voices(1, &mut rng)
            .is_some()
    );
}
