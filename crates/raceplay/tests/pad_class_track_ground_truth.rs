//! A custom circuit whose author marks offensive and defensive weapon pads gets them on every
//! title: each pad hands out its own class alone, and a track file or disc circuit without marks
//! hands out what it did (`docs/formats/track-file.md`, "Pads per race mode").
//!
//! **`#[ignore]`d and never run in CI.** Needs game content. Run only this file:
//!
//! ```sh
//! OAG_REQUIRE_GAME_DATA=1 cargo nextest run -p oag-raceplay --run-ignored all \
//!     -E 'test(/^pad_class_track_ground_truth::/)'
//! ```

use std::collections::BTreeSet;

use oag_race::Mode;
use oag_raceplay as race;
use oag_tables::weapons::Weapon;
use oag_trackfile::fixture::oval;
use oag_vex::pads::{PadClass, PadSet, PadVolume};

/// Both of a title's weapon lists, as the expectation and not as the code under test reads them.
const OFFENSIVE: [Weapon; 7] = [
    Weapon::Rocket,
    Weapon::Missile,
    Weapon::Quake,
    Weapon::Cannon,
    Weapon::Plasma,
    Weapon::Shuriken,
    Weapon::Repulser,
];
const DEFENSIVE: [Weapon; 7] = [
    Weapon::Turbo,
    Weapon::Shield,
    Weapon::Autopilot,
    Weapon::Bomb,
    Weapon::Mine,
    Weapon::LeachBeam,
    Weapon::Disruptor,
];

/// Crossings per pad. Enough that every weapon a title weights comes up.
const ROLLS: usize = 400;

/// The oval with an offensive, a defensive and an unmarked weapon pad, apart from each other.
fn oval_with_classes(elimination: bool, marked: bool) -> oag_trackfile::Track {
    let mut track = oval();
    let template = track.weapon_pads[0];
    let mut high = template;
    high.to_world[13] += 60.0;
    let volumes = [template, track.speedup_pads[0], high];
    let classes = [PadClass::Offensive, PadClass::Defensive, PadClass::Other];
    track.speedup_pads.clear();
    track.weapon_pads = volumes
        .into_iter()
        .zip(classes)
        .map(|(volume, class)| PadVolume {
            set: PadSet {
                class: if marked { class } else { PadClass::Other },
                elimination: marked && elimination && class != PadClass::Other,
            },
            ..volume
        })
        .collect();
    track
}

fn written(track: &oag_trackfile::Track, label: &str) -> oag_testdata::scratch::TempDir {
    let dir = oag_testdata::scratch::dir(label);
    let manifest = dir.child("t.track.toml");
    oag_trackfile::write(track, &manifest).expect("writable");
    manifest
}

fn options(source: &str, track: Option<&std::path::Path>, mode: Mode) -> race::Options {
    race::Options {
        source: source.to_string(),
        foreign_track: track.map(std::path::Path::to_path_buf),
        class: "VENOM".to_string(),
        mode,
        no_effects: true,
        ..race::Options::default()
    }
}

/// What `ROLLS` crossings of each of the track's three pads hand the player.
fn drawn(source: &str, manifest: &std::path::Path, mode: Mode) -> [BTreeSet<Weapon>; 3] {
    let mut loaded = race::load(&options(source, Some(manifest), mode)).expect("loading the race");
    loaded.setup.weapon_pad_refresh = 0.0;
    let pads: Vec<[f32; 3]> = loaded
        .setup
        .weapon_pads
        .iter()
        .map(PadVolume::centre)
        .collect();
    assert_eq!(pads.len(), 3, "all three pads are armed");
    let mut race = race::Race::start(loaded.setup, loaded.view, loaded.modules);
    let mut out: [BTreeSet<Weapon>; 3] = Default::default();
    for roll in 0..ROLLS * pads.len() {
        let pad = roll % pads.len();
        let ship = &mut race.core.sim.world.ships[0];
        ship.physics.body.position = oag_core::math::Vec3::from_array(pads[pad]);
        ship.pickup = Default::default();
        race.tick(&oag_gameplay::PlayerInputs::none());
        out[pad].extend(race.core.ship_pickup());
    }
    out
}

/// Every weapon in its pad's class, neither class empty, and together what an unmarked pad hands
/// out, so no weapon the title weighs is left without a class.
fn check(source: &str) {
    for (mode, elimination) in [(Mode::SingleRace, false), (Mode::Eliminator, true)] {
        let marked = written(&oval_with_classes(elimination, true), "pad-classes-marked");
        let [offensive, defensive, either] = drawn(source, &marked, mode);
        let context = format!("{mode:?}: {offensive:?} | {defensive:?} | {either:?}");
        assert!(!offensive.is_empty() && !defensive.is_empty(), "{context}");
        assert!(
            offensive.iter().all(|w| OFFENSIVE.contains(w)),
            "offensive pad, {context}"
        );
        assert!(
            defensive.iter().all(|w| DEFENSIVE.contains(w)),
            "defensive pad, {context}"
        );
        let both: BTreeSet<Weapon> = offensive.union(&defensive).copied().collect();
        assert_eq!(both, either, "a weapon has no pad, {context}");
        assert!(offensive.is_disjoint(&defensive), "both pads, {context}");
    }
}

/// A track file without marks and a disc circuit carry exactly the title's own sets.
fn check_unmarked(source: &str) {
    let unmarked = written(&oval_with_classes(false, false), "pad-classes-unmarked");
    for track in [Some(&*unmarked), None] {
        let sim = race::load_sim(&options(source, track, Mode::SingleRace)).expect("loading");
        let title = oag_source::title::identify(source).expect("a title");
        assert_eq!(
            sim.setup.weapon_pad_sets,
            title.weapon_pad_sets.map(|sets| sets.value),
            "{track:?}"
        );
    }
}

macro_rules! per_title {
    ($name:ident, $finder:ident, $path:literal) => {
        #[test]
        #[ignore = "needs game content"]
        fn $name() {
            let Some(path) = oag_testdata::$finder($path) else {
                return;
            };
            let source = path.display().to_string();
            check(&source);
            check_unmarked(&source);
        }
    };
}

per_title!(
    pulse_psp_marked_pads_hand_out_their_class,
    image,
    "pulse-psp-eu.chd"
);
per_title!(
    pulse_ps2_marked_pads_hand_out_their_class,
    image,
    "pulse-ps2-eu.chd"
);
per_title!(
    pure_marked_pads_hand_out_their_class,
    image,
    "pure-psp-eu.chd"
);
per_title!(
    hd_marked_pads_hand_out_their_class,
    image,
    "hdfury-ps3-eu-dec.iso"
);
per_title!(
    vita_2048_marked_pads_hand_out_their_class,
    exact,
    "data/extracted/vita/PCSF00007"
);
per_title!(
    omega_marked_pads_hand_out_their_class,
    exact,
    "data/extracted/ps4"
);
