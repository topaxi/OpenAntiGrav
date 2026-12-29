//! Hardware-free tests for the cue layer: [`Banks`] is built by hand so
//! [`Engine`]'s law and [`Banks::pick`] are checked without game content (the
//! disc-backed half is `crates/game/tests/sfx_ground_truth.rs`).

use std::sync::Arc;

use oag_audio::Sound;

use super::*;

fn loaded(count: usize, looping: bool) -> Loaded {
    Loaded {
        waveforms: (0..count)
            .map(|i| {
                (
                    Arc::new(Sound::new(vec![i as i16 + 1], 1, 44_100).expect("sound")),
                    looping,
                )
            })
            .collect(),
        limits: Default::default(),
    }
}

fn banks(entries: &[(Cue, usize, bool)]) -> Banks {
    Banks {
        sounds: entries
            .iter()
            .map(|&(cue, count, looping)| (cue, loaded(count, looping)))
            .collect(),
        report: Vec::new(),
        ..Default::default()
    }
}

#[test]
fn a_cue_with_one_waveform_never_consults_the_generator() {
    let banks = banks(&[(Cue::SpeedupPad, 1, false)]);
    let mut rng = Rng::new(1);
    let before = rng.snapshot();
    let (sound, looping) = banks.pick(Cue::SpeedupPad, &mut rng).expect("loaded");
    assert_eq!(sound.frames(), 1);
    assert!(!looping);
    // Drawing for a choice of one would make every other cue's stream depend on
    // how many alternates this one has.
    assert_eq!(rng.snapshot(), before);
}

#[test]
fn a_cue_with_alternates_reaches_all_of_them() {
    let banks = banks(&[(Cue::Collision, 15, false)]);
    // Every alternate is one frame long, so told apart by identity.
    let mut rng = Rng::new(7);
    let mut pointers = std::collections::BTreeSet::new();
    for _ in 0..600 {
        let (sound, _) = banks.pick(Cue::Collision, &mut rng).expect("loaded");
        pointers.insert(Arc::as_ptr(&sound) as usize);
    }
    assert_eq!(pointers.len(), 15, "some alternate is never chosen");
}

#[test]
fn a_cue_with_alternates_never_repeats_the_previous_pick() {
    // `0x19`'s decoded handler re-rolls once, advancing to the next alternate and
    // wrapping, when the draw matches the cue's last play (`sound.md`'s `0x19`
    // section); `Scream_DoGrain` never plays the same alternate twice running.
    let banks = banks(&[(Cue::Collision, 15, false)]);
    let mut rng = Rng::new(7);
    let mut previous = None;
    for _ in 0..600 {
        let (sound, _) = banks.pick(Cue::Collision, &mut rng).expect("loaded");
        let identity = Arc::as_ptr(&sound) as usize;
        if let Some(previous) = previous {
            assert_ne!(
                identity, previous,
                "the same alternate played twice in a row"
            );
        }
        previous = Some(identity);
    }
}

#[test]
fn a_two_alternate_cue_strictly_alternates() {
    // The narrowest case for the `(draw + 1) % len` wrap: with two alternates,
    // "never repeat" leaves no choice past the first play, so a wrap bug repeats
    // almost at once.
    let banks = banks(&[(Cue::Collision, 2, false)]);
    let mut rng = Rng::new(11);
    let mut previous = None;
    for _ in 0..50 {
        let (sound, _) = banks.pick(Cue::Collision, &mut rng).expect("loaded");
        let identity = Arc::as_ptr(&sound) as usize;
        if let Some(previous) = previous {
            assert_ne!(identity, previous, "a two-alternate cue repeated itself");
        }
        previous = Some(identity);
    }
}

#[test]
fn an_unloaded_cue_is_silent_rather_than_substituted() {
    let banks = banks(&[(Cue::SpeedupPad, 1, false)]);
    let mut rng = Rng::new(1);
    assert!(banks.pick(Cue::Collision, &mut rng).is_none());
    assert!(banks.pick(Cue::Engine, &mut rng).is_none());
}

#[test]
fn every_cue_names_a_bank_and_a_string() {
    for cue in Cue::ALL {
        assert!(!cue.name().is_empty());
        for banks in [oag_pulse::race::SOUND_BANKS, oag_hd::race::SOUND_BANKS] {
            // One spelling reaches a WAD and a PSARC alike (`oag_assets::psarc`
            // folds case and separators).
            assert!(cue.bank().entry(banks, false).starts_with(r"Data\Sound\"));
            assert!(cue.bank().entry(banks, true).starts_with(r"Data\Sound\"));
        }
    }
    // Zone moves the ship bank only: `SHIP_ZM` is the only bank with a Zone
    // counterpart on either Pulse disc.
    let pulse = oag_pulse::race::SOUND_BANKS;
    assert_eq!(BankName::Ship.entry(pulse, false), r"Data\Sound\ship.bnk");
    assert_eq!(
        BankName::Ship.entry(pulse, true),
        r"Data\Sound\ship_zone.bnk"
    );
    assert_eq!(
        BankName::Hud.entry(pulse, true),
        BankName::Hud.entry(pulse, false)
    );
    assert_eq!(
        BankName::Weapons.entry(pulse, true),
        BankName::Weapons.entry(pulse, false)
    );

    // HD moves two, and repeats for Zone (no separate Zone ship bank): the whole
    // per-title difference.
    let hd = oag_hd::race::SOUND_BANKS;
    assert_eq!(BankName::Hud.entry(hd, false), r"Data\Sound\weapons.bnk");
    assert_eq!(BankName::Ship.entry(hd, false), r"Data\Sound\shiphd.bnk");
    assert_eq!(
        BankName::Ship.entry(hd, true),
        BankName::Ship.entry(hd, false)
    );
    // Pure spells them exactly as Pulse does: the finding, not the assumption.
    // Bar the results and name-voice banks, Pulse's (`results`, `voices`).
    let mut pulse_without_results = *pulse;
    if let Some(front) = pulse_without_results.frontend.as_mut() {
        front.results = None;
        front.voices = None;
    }
    // The VR pair is Pure's alone: Pulse has no Classic league.
    let mut pure = *oag_pure::race::SOUND_BANKS;
    let vr = pure.vr.take().expect("Pure names its VR bank pair");
    assert_eq!(
        (vr.ship, vr.weapons),
        (
            r"Data\Sound\ship_classic.bnk",
            r"Data\Sound\weapons_classic.bnk"
        )
    );
    // The level law is Pulse's, carried to Pure as inherited.
    assert_eq!(
        pure.cue_level_law.value,
        pulse_without_results.cue_level_law.value
    );
    pure.cue_level_law = pulse_without_results.cue_level_law;
    // The limit rules differ by build: Pure counts a stopping copy and asks a child's limit.
    pure.weapon_copies = pulse_without_results.weapon_copies;
    // Each title's call sites and cues set its own emitter ranges.
    assert_ne!(pure.emitter_ranges, pulse_without_results.emitter_ranges);
    pure.emitter_ranges = pulse_without_results.emitter_ranges;
    // Only Pure's tick is read, so only its Autopilot runs a list off the HUD bank.
    assert_eq!(pulse_without_results.autopilot_list_tick, None);
    pure.autopilot_list_tick = None;
    assert_eq!(pure, pulse_without_results);
    // The cues this port holds a handle to, and only those: a held cue must not
    // also fire as a one-shot from the drain loop. The original keeps `~ENGINE`
    // at `flare+0x7c`, `~SHIELD` at `entity+0x54`, `~BLOWUP` at `craft+0xcac`.
    // `PlasmaTravel`, `RocketTravel`, `MissileTravel` and `ShurikenTravel` are
    // per projectile slot (`TravelVoices`); `LeachAttach` per beam pool entry
    // (`LeachVoices`); `Autopilot` level-driven at
    // `SfxVoices::autopilot`; `Magstrip` per grid slot, started and ended by the
    // `Magstrip` and `MagstripStop` events (`sfx::slot_held`).
    let held: Vec<Cue> = Cue::ALL.into_iter().filter(|c| c.held()).collect();
    assert_eq!(
        held,
        vec![
            Cue::Engine,
            Cue::Shield,
            Cue::Autopilot,
            Cue::Blowup,
            Cue::LockOn,
            Cue::PlasmaTravel,
            Cue::RocketTravel,
            Cue::MissileTravel,
            Cue::QuakeTravel,
            Cue::LeachAttach,
            Cue::ShurikenTravel,
            Cue::Magstrip,
        ]
    );
}

#[test]
fn a_bank_that_mixes_looping_and_one_shot_waveforms_keeps_them_apart() {
    // `hud.bnk`'s `~BLOWUP` is one looping waveform of two and `~AIRBRAKE_MONO`
    // one of three, so the flag cannot collapse to the cue. Nothing wired is
    // mixed, hence a test rather than something a reader would notice.
    let mixed = Loaded {
        waveforms: vec![
            (
                Arc::new(Sound::new(vec![1], 1, 44_100).expect("sound")),
                false,
            ),
            (
                Arc::new(Sound::new(vec![2], 1, 44_100).expect("sound")),
                true,
            ),
        ],
        limits: Default::default(),
    };
    let banks = Banks {
        sounds: [(Cue::Collision, mixed)].into_iter().collect(),
        report: Vec::new(),
        ..Default::default()
    };

    let mut rng = Rng::new(23);
    let mut seen = std::collections::BTreeSet::new();
    for _ in 0..200 {
        let (_, looping) = banks.pick(Cue::Collision, &mut rng).expect("loaded");
        seen.insert(looping);
    }
    assert_eq!(seen.len(), 2, "the per-waveform flag was collapsed");
}

/// The listener used by the placement tests: at the origin, `+X` to its right.
fn ears() -> oag_audio::Listener {
    oag_audio::Listener::at_origin()
}

/// A grid where slot 0 is on the listener and slot 1 is `x` units to the right.
fn grid(x: f32) -> [Option<(Vec3, f32)>; oag_gameplay::MAX_SHIPS] {
    let mut craft = [None; oag_gameplay::MAX_SHIPS];
    craft[0] = Some((Vec3::ZERO, 0.0));
    craft[1] = Some((Vec3::new(x, 0.0, 0.0), 0.0));
    craft
}

#[test]
fn every_cue_states_where_it_is_heard_from() {
    // No cue may be *unstated*: `Unplaced` means "call site not read" and must
    // be reached deliberately, not by an unrevisited match arm. These are
    // `Unplaced`: `ShieldActive` (recorded as a full-volume pan-zero play) and
    // `Disengaging` (read as the no-emitter path), both announcer lines;
    // `Blowup` (the player's craft, same path); `LockOn` (a HUD sound at
    // `0x400`, no emitter argument); `Autopilot` and `Engaging` (the same path's
    // callers in `Ship_FireHeldWeapon`'s held-id-6 case).
    const DRY: [Cue; 8] = [
        Cue::Message,
        Cue::WrongWay,
        Cue::ShieldActive,
        Cue::Autopilot,
        Cue::Engaging,
        Cue::Disengaging,
        Cue::Blowup,
        Cue::LockOn,
    ];
    for cue in Cue::ALL {
        let placement = cue.placement();
        if DRY.contains(&cue) {
            assert_eq!(placement, Placement::Unplaced);
        } else {
            assert_ne!(
                placement,
                Placement::Unplaced,
                "{} has a read call site and should be placed",
                cue.name()
            );
        }
    }
}

#[test]
fn an_opponents_collision_arrives_from_the_side_it_happened_on() {
    let placed = place(CueEvent::new(Cue::Collision, 1), &ears(), &grid(60.0), 0).unwrap();
    assert_eq!(
        placed.pan,
        Some(1.0),
        "a rival on the right sounded centred"
    );
    assert!(placed.gain < 1.0, "60 units away and still at full volume");
}

#[test]
fn the_players_own_collision_is_placed_too() {
    // `ShipCollisionFx_Trigger` passes `craft+0x50` unbranched, so the player's
    // hull is positional too (always close).
    let placed = place(CueEvent::new(Cue::Collision, 0), &ears(), &grid(60.0), 0).unwrap();
    assert_eq!(placed.pan, Some(0.0));
    assert_eq!(placed.gain, 1.0);
}

#[test]
fn a_rival_beyond_the_craft_radius_is_refused_rather_than_played_quietly() {
    let far = grid(oag_audio::Emitter::CRAFT_RADIUS + 1.0);
    assert!(place(CueEvent::new(Cue::Collision, 1), &ears(), &far, 0).is_none());
}

#[test]
fn the_pad_cue_splits_the_player_off_from_the_field() {
    // The `racer+0x368` split: the player dry at full volume, a rival through its
    // emitter (`Placement::CraftUnlessPlayer`).
    let craft = grid(60.0);
    let player = place(CueEvent::new(Cue::SpeedupPad, 0), &ears(), &craft, 0).unwrap();
    assert_eq!(player.pan, None);
    assert_eq!(player.gain, 1.0);

    let rival = place(CueEvent::new(Cue::SpeedupPad, 1), &ears(), &craft, 0).unwrap();
    assert_eq!(rival.pan, Some(1.0));
    assert!(rival.gain < 1.0);
}

/// A client seated at slot 1: its own pad cue is the dry one, slot 0's is a rival's.
#[test]
fn the_dry_branch_follows_the_listening_seat() {
    let craft = grid(60.0);
    let own = place(CueEvent::new(Cue::SpeedupPad, 1), &ears(), &craft, 1).unwrap();
    assert_eq!((own.pan, own.gain), (None, 1.0));
    let other = place(CueEvent::new(Cue::SpeedupPad, 0), &ears(), &craft, 1).unwrap();
    assert!(other.pan.is_some());
}

#[test]
fn the_announcer_is_left_dry() {
    let placed = place(CueEvent::new(Cue::ShieldActive, 0), &ears(), &grid(0.0), 0).unwrap();
    assert_eq!(placed.pan, None);
    assert_eq!(placed.gain, 1.0);
}

#[test]
fn a_cue_from_a_slot_with_no_craft_is_dropped() {
    // Not played dry: a rival's collision at full volume the moment its slot
    // empties is louder and more wrong than silence.
    assert!(place(CueEvent::new(Cue::Collision, 5), &ears(), &grid(10.0), 0).is_none());
    assert!(place(CueEvent::new(Cue::Collision, 200), &ears(), &grid(10.0), 0).is_none());
}

#[test]
fn an_unplaced_cue_survives_a_slot_that_has_no_craft() {
    // The announcer has no emitter at all, so it must not be gated by one.
    let empty = [None; oag_gameplay::MAX_SHIPS];
    assert!(place(CueEvent::new(Cue::ShieldActive, 0), &ears(), &empty, 0).is_some());
}

#[test]
fn the_results_lines_live_in_their_own_bank_which_only_a_naming_title_has() {
    use oag_audio::Bus;
    for cue in Cue::RESULTS {
        assert_eq!(cue.bank(), BankName::SpeechResults, "{cue:?}");
        assert_eq!(cue.bus(), Bus::Speech, "{cue:?}");
        assert!(!Cue::ALL.contains(&cue) && !Cue::FRONT_END.contains(&cue));
    }
    assert_eq!(
        BankName::SpeechResults.entry(oag_pulse::race::SOUND_BANKS, false),
        r"Data\Sound\speech_results.bnk"
    );
    assert_eq!(
        BankName::SpeechResults.entry(oag_hd::race::SOUND_BANKS, false),
        r"Data\Sound\speech_results.bnk"
    );
    assert_eq!(
        BankName::SpeechResults.entry(oag_pure::race::SOUND_BANKS, false),
        ""
    );
}

/// One timeline of one layer `marker` frames long, so the cue it stands for is told by length.
fn marked(marker: usize) -> Vec<layers::Timeline> {
    vec![layers::Timeline {
        layers: vec![layers::Layer {
            sound: Arc::new(Sound::new(vec![1; marker], 1, 44_100).expect("sound")),
            looping: false,
            delay: 0.0,
            angle: 0,
            rear: layers::RearPan::Front,
            bend: None,
            limits: Default::default(),
            handler: 0,
        }],
        bends: Vec::new(),
        modulated: Vec::new(),
    }]
}

/// A title's player version of a cue plays from the player's emitter alone; a cue with none
/// plays the same for everyone; an authored player version that did not load is silence for the
/// player, never the other event (`docs/ghidra/functions/ps4-omega-eu/wwise-cues.md`).
#[test]
fn the_player_hears_its_own_version_of_a_cue_or_nothing() {
    let mut banks = Banks {
        timelines: [
            (Cue::Missile, marked(1)),
            (Cue::Rocket, marked(3)),
            (Cue::LeachEnergy, marked(4)),
        ]
        .into_iter()
        .collect(),
        player_timelines: [(Cue::Missile, marked(2))].into_iter().collect(),
        ..Default::default()
    };
    banks.player_silent.insert(Cue::LeachEnergy);
    let mut rng = Rng::new(1);
    let mut sample = |cue: Cue, player: bool| {
        banks
            .voices_for(cue, player, &mut rng)
            .map(|v| v[0].sound.frames())
    };
    assert_eq!(sample(Cue::Missile, false), Some(1));
    assert_eq!(sample(Cue::Missile, true), Some(2));
    assert_eq!(sample(Cue::Rocket, false), Some(3));
    assert_eq!(sample(Cue::Rocket, true), Some(3));
    assert_eq!(sample(Cue::LeachEnergy, false), Some(4));
    assert_eq!(sample(Cue::LeachEnergy, true), None);
}

/// The gifted Cannon's heavy shot stands where the title loads it, for the player alone where
/// only its player version does, and is the Cannon's own shot otherwise.
#[test]
fn the_heavy_shot_falls_back_to_the_plain_one_only_where_it_did_not_load() {
    let player_only = Banks {
        player_timelines: [(Cue::CannonHeavy, marked(1))].into_iter().collect(),
        ..Default::default()
    };
    assert_eq!(
        player_only.heard_shot(Cue::CannonHeavy, true),
        Cue::CannonHeavy
    );
    assert_eq!(player_only.heard_shot(Cue::CannonHeavy, false), Cue::Cannon);
    let none = Banks::default();
    assert_eq!(none.heard_shot(Cue::CannonHeavy, true), Cue::Cannon);
    assert_eq!(none.heard_shot(Cue::Missile, true), Cue::Missile);
}

#[test]
fn hd_s_cue_variables_carry_the_perspective_the_originals_caller_sets() {
    // Measured live (`docs/ghidra/functions/ps3-hdfury-eu/cue-variables.md`).
    assert_eq!(Cue::SpeedupPad.variables(true), [0, 0, 0, 0]);
    assert_eq!(Cue::SpeedupPad.variables(false), [0, 0, 2, 0]);
    assert_eq!(Cue::Turbo.variables(true), [0, 0, 0, 0]);
    assert_eq!(Cue::MineLaunch.variables(true), [0, 0, 1, 0]);
    assert_eq!(Cue::Cannon.variables(false), [0, 0, 2, 0]);
    for cue in [
        Cue::Rocket,
        Cue::Missile,
        Cue::Plasma,
        Cue::RocketHitShip,
        Cue::PlasmaHitWall,
    ] {
        assert_eq!(cue.variables(true), [0; 4], "{}", cue.name());
        assert_eq!(cue.variables(false), [0; 4], "{}", cue.name());
    }
}

#[test]
fn only_one_shot_ship_hud_and_weapon_cues_are_walked_with_variables() {
    assert!(Cue::SpeedupPad.walks_variables() && Cue::RocketHitShip.walks_variables());
    // Held cues loop and re-key; the engine is one voice; speech has its own walk.
    for cue in [
        Cue::Shield,
        Cue::Blowup,
        Cue::LockOn,
        Cue::Engine,
        Cue::Ready,
    ] {
        assert!(!cue.walks_variables(), "{}", cue.name());
    }
}

#[test]
fn a_looping_lock_tone_without_a_list_never_holds_more_than_one_voice() {
    use oag_race::sight::State;
    let banks = banks(&[(Cue::LockOn, 2, true)]);
    let mut mixer = oag_audio::Mixer::new(48_000);
    let mut held = repeating::Held::default();
    let mut rng = Rng::new(1);
    // Three locks gained and lost, each with a seek, a lock and a slide back.
    for _ in 0..3 {
        for state in [State::Seeking, State::Locked, State::Seeking, State::Locked] {
            held.drive_sight(state, &banks, &mut mixer, &mut rng);
            assert_eq!(mixer.active_voices(), 1, "{state:?}");
        }
        held.drive_sight(State::Absent, &banks, &mut mixer, &mut rng);
        assert_eq!(mixer.active_voices(), 0, "the target went");
    }
    held.drive_sight(State::Seeking, &banks, &mut mixer, &mut rng);
    held.stop_all(&mut mixer);
    assert_eq!(mixer.active_voices(), 0, "leaving the race");
}
