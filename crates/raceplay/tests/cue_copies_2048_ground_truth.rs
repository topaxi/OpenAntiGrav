//! 2048's cues obey the instance limits their own bank records author
//! (`docs/ghidra/functions/vita-2048-eu-v104/cue-instance-limit.md`).
//!
//! **`#[ignore]`d and never run in CI**: it needs the extracted Vita package.

use oag_audio::{Bus, Mixer, VoiceId};
use oag_core::Rng;
use oag_formats::sblk::Bank;
use oag_gameplay::cue::Cue;
use oag_sound::sfx::{Banks, Playing, VoicePlace, start_voices};

const SOURCE: &str = "data/extracted/vita/PCSF00007";

fn source() -> Option<String> {
    Some(oag_testdata::exact(SOURCE)?.display().to_string())
}

/// The weapon and contact cues alone, off the two banks: no race is loaded.
fn sounds() -> Option<Banks> {
    let mut archives = oag_2048::open(&source()?).expect("open");
    let banks = oag_2048::race::SOUND_BANKS;
    let mut sounds = Banks::default();
    sounds.load_hashed_contact_cues(&mut archives, banks.hashed_contact_cues.expect("a table"));
    sounds.load_hashed_cues(&mut archives, banks.hashed_cues.expect("a table"));
    Some(sounds)
}

/// The copies a cue may have, and whether the quietest or the oldest is cut for one more.
type Authored = (i8, bool, bool);
const OLDEST: (bool, bool) = (false, true);
const QUIETEST: (bool, bool) = (true, false);
const REFUSE: (bool, bool) = (false, false);

const fn at_most(copies: i8, cut: (bool, bool)) -> Option<Authored> {
    Some((copies, cut.0, cut.1))
}

#[test]
#[ignore = "needs the extracted Vita package in data/extracted/vita/"]
fn every_weapon_cue_carries_the_limit_its_record_authors() {
    let Some(sounds) = sounds() else {
        return;
    };
    let want = [
        (Cue::Cannon, at_most(2, OLDEST)),
        (Cue::CannonHeavy, at_most(2, OLDEST)),
        (Cue::CannonHitWall, at_most(2, OLDEST)),
        (Cue::CannonHitShip, at_most(2, OLDEST)),
        (Cue::Rocket, at_most(2, QUIETEST)),
        (Cue::RocketTravel, at_most(3, OLDEST)),
        (Cue::RocketHitShip, at_most(1, OLDEST)),
        (Cue::RocketHitWall, at_most(1, OLDEST)),
        (Cue::Missile, at_most(2, OLDEST)),
        (Cue::MissileTravel, at_most(2, OLDEST)),
        (Cue::LockOn, at_most(1, REFUSE)),
        (Cue::Plasma, at_most(3, OLDEST)),
        (Cue::PlasmaTravel, at_most(3, OLDEST)),
        (Cue::PlasmaHitShip, at_most(3, OLDEST)),
        (Cue::QuakeLaunch, at_most(2, OLDEST)),
        (Cue::QuakeHit, at_most(3, OLDEST)),
        (Cue::Turbo, at_most(3, OLDEST)),
        (Cue::MineLaunch, at_most(3, OLDEST)),
        (Cue::LeachAttach, at_most(3, OLDEST)),
        (Cue::LeachEnergy, at_most(3, OLDEST)),
        (Cue::Repulsor, at_most(3, OLDEST)),
    ];
    for (cue, want) in want {
        let limits = sounds.limits(cue);
        let got = limits.first().map(|own| {
            let limit = own.limit();
            (limit.copies, limit.cut_quietest, limit.cut_oldest)
        });
        assert_eq!(got, want, "{cue:?}");
    }
}

/// The weapons bank and the ship bank both carry no name, and their cues share indices.
#[test]
#[ignore = "needs the extracted Vita package in data/extracted/vita/"]
fn the_banks_a_race_plays_from_do_not_share_a_count() {
    let Some(source) = source() else {
        return;
    };
    let mut archives = oag_2048::open(&source).expect("open");
    let mut hashes = std::collections::BTreeSet::new();
    for name in [
        "Weapons_NGP",
        "Ship_NGP",
        "Ship_NGP_Zone",
        "shipHD",
        "speech",
    ] {
        let blob = archives
            .read_name(&format!(r"Data\audio\sound\{name}.bnk"))
            .expect("the bank reads");
        let bank = Bank::parse(&blob).expect("the bank parses");
        assert!(hashes.insert(bank.cue_table_hash()), "{name}");
    }
}

/// One play every 0.1 s for 2 s, as a burst fires: the most copies of the cue sounding at once,
/// and the most that would with nothing cut, off how long each play is.
fn burst(sounds: &Banks, cue: Cue) -> (usize, usize) {
    let mut mixer = Mixer::new(48_000);
    mixer.grow_pool(oag_audio::mixer::HD_VOICES);
    let mut rng = Rng::new(7);
    let mut plays: Vec<(u32, f64, Vec<VoiceId>)> = Vec::new();
    let (mut most, mut uncut) = (0, 0);
    for step in 0..20_u32 {
        let voices = sounds.voices_for(cue, true, &mut rng).expect("loaded");
        let length = voices
            .iter()
            .map(|v| v.delay + f64::from(v.sound.seconds() / v.pitch))
            .fold(0.0, f64::max);
        let ids = start_voices(&mut mixer, &voices, Bus::Sfx, VoicePlace::DRY);
        assert!(!ids.is_empty(), "{cue:?} play {step} is silent");
        plays.push((step, length, ids));
        let now = f64::from(step) * 0.1;
        let sounding = |ids: &[VoiceId]| ids.iter().any(|&id| mixer.is_playing(id));
        most = most.max(plays.iter().filter(|(.., ids)| sounding(ids)).count());
        uncut = uncut.max(
            plays
                .iter()
                .filter(|(at, length, _)| f64::from(*at) * 0.1 + length > now)
                .count(),
        );
        for _ in 0..6 {
            mixer.render_tick(60, &mut Vec::new());
        }
    }
    (most, uncut)
}

#[test]
#[ignore = "needs the extracted Vita package in data/extracted/vita/"]
fn a_burst_of_one_weapon_never_piles_up_past_its_limit() {
    let Some(sounds) = sounds() else {
        return;
    };
    for (cue, limit) in [
        (Cue::Cannon, 2),
        (Cue::Rocket, 2),
        (Cue::RocketHitWall, 1),
        (Cue::RocketHitShip, 1),
        (Cue::Missile, 2),
        (Cue::Plasma, 3),
        (Cue::QuakeLaunch, 2),
        (Cue::Turbo, 3),
    ] {
        let (most, uncut) = burst(&sounds, cue);
        assert_eq!(most, limit, "{cue:?}");
        assert!(uncut > 2 * limit, "{cue:?}: only {uncut} would overlap");
    }
}

/// `.COLLISIONS_1` has no limit of its own: the takes its children play allow one copy each.
#[test]
#[ignore = "needs the extracted Vita package in data/extracted/vita/"]
fn a_second_hit_of_one_severity_cuts_the_first() {
    let Some(sounds) = sounds() else {
        return;
    };
    assert!(sounds.limits(Cue::Collision).is_empty());
    let mut mixer = Mixer::new(48_000);
    let mut rng = Rng::new(3);
    let mut hit = |mixer: &mut Mixer, severity: i8| {
        let voices = sounds
            .contact_voices(Cue::Collision, [severity, 1, 1, 0], &mut rng)
            .expect("a timeline");
        start_voices(mixer, &voices, Bus::Sfx, VoicePlace::DRY)
    };
    let first = hit(&mut mixer, 2);
    let light = hit(&mut mixer, 0);
    let second = hit(&mut mixer, 2);
    let sounds_on = |ids: &[VoiceId]| ids.iter().all(|&id| mixer.is_playing(id));
    assert!(!first.is_empty() && !sounds_on(&first), "the first is cut");
    assert!(sounds_on(&second));
    assert!(sounds_on(&light), "another severity is another cue");
}

/// The looping layers of the five ordinary engines allow a copy per craft of a full grid, so
/// the crossfade never reaches its cues' limit and does not ask for it.
#[test]
#[ignore = "needs the extracted Vita package in data/extracted/vita/"]
fn an_engine_layer_allows_a_copy_for_every_craft_of_the_grid() {
    let Some(source) = source() else {
        return;
    };
    let mut archives = oag_2048::open(&source).expect("open");
    let blob = archives
        .read_name(r"Data\audio\sound\Ship_NGP.bnk")
        .expect("the bank reads");
    let bank = Bank::parse(&blob).expect("the bank parses");
    let mut layers = 0;
    for team in ["feisar", "qirex", "piranha", "auricom", "ag_systems"] {
        let name = format!(r"Data\audio\sound\xfShip_{team}2048.xfx");
        let blob = archives.read_name(&name).expect("the table reads");
        let table = oag_formats::xfx::Xfx::parse(&blob).expect("the table parses");
        for layer in table.layers().iter().filter(|layer| layer.kind() == 0) {
            let cue = bank.cue(layer.cue_index()).expect("the layer's cue");
            layers += 1;
            if let Some(limit) = cue.instance_limit() {
                assert!(
                    usize::from(limit.copies.unsigned_abs()) >= oag_gameplay::MAX_SHIPS,
                    "{team} cue {}: {limit:?}",
                    cue.index
                );
            }
        }
    }
    assert_eq!(layers, 15);
}

/// A cue that runs as its list is one copy, whatever it keys: the lock tone refuses a second, and
/// a fourth shuriken's blade ends the first for good.
#[test]
#[ignore = "needs the extracted Vita package in data/extracted/vita/"]
fn a_running_list_counts_as_one_copy_and_stays_cut() {
    let Some(sounds) = sounds() else {
        return;
    };
    let mut mixer = Mixer::new(48_000);
    let mut rng = Rng::new(1);
    let at = VoicePlace::DRY;
    let lock = sounds.program(Cue::LockOn).expect("the lock list runs");
    let first = Playing::open(lock, &mut mixer, Bus::Sfx, at, &mut rng);
    let second = Playing::open(lock, &mut mixer, Bus::Sfx, at, &mut rng);
    assert_eq!((first.is_cut(), second.is_cut()), (false, true));
    assert_eq!(second.keyed(), 0);
    second.stop(&mut mixer);
    first.stop(&mut mixer);
    let third = Playing::open(lock, &mut mixer, Bus::Sfx, at, &mut rng);
    assert!(!third.is_cut(), "a stopped lock still counts");
    third.stop(&mut mixer);

    let blade = sounds
        .program(Cue::ShurikenTravel)
        .expect("the blade list runs");
    let mut blades: Vec<Playing> = (0..4)
        .map(|_| Playing::open(blade, &mut mixer, Bus::Sfx, at, &mut rng))
        .collect();
    for _ in 0..120 {
        for blade in &mut blades {
            blade.advance(1.0 / 60.0, &mut mixer, Bus::Sfx, at, &mut rng);
        }
        mixer.render_tick(60, &mut Vec::new());
    }
    let cut: Vec<bool> = blades.iter().map(Playing::is_cut).collect();
    assert_eq!(cut, [true, false, false, false]);
}
