//! The paint every slot of a grid wears, pinned for the three picks a person can make
//! (`docs/gameplay/player-skins.md`): their own picture, `OPPONENT PAINT` set to `RANDOM`, and a
//! picture its info file limits to a mode. Each is flown on a plain grid, as a replay and as a
//! network race. Further pins cover a grid of one team, a second seat on the player's team and
//! the Concept hull, which names every craft's shield shell and boost plume.
//!
//! A pin is one hash a slot, over the hull, shield shell and boost plume it wears.

use std::path::{Path, PathBuf};

use oag_display::display::OpponentPaint;
use oag_mesh::mesh::{Model, Texels};
use oag_race::Mode;
use oag_raceplay as race;
use oag_raceplay::SeatPick;

/// The teams that get a picture of their own.
const TEAMS: [&str; 12] = [
    "Assegai",
    "Feisar",
    "Piranha",
    "Qirex",
    "AG-Systems",
    "Auricom",
    "Goteki45",
    "Harimau",
    "Mirage",
    "Triakis",
    "EG-X",
    "Icaras",
];

#[derive(Clone, Copy)]
enum Flown {
    Grid,
    Replay,
    Network,
}

/// A disc and a skin folder of the test's own, which the race reads as `data/skins`.
struct Fixture {
    image: PathBuf,
    _scratch: oag_testdata::scratch::TempDir,
}

fn fixture(info: Option<&str>) -> Option<Fixture> {
    let image = oag_testdata::image("data/images/pulse-psp-usa.chd")?;
    let image = std::fs::canonicalize(image).expect("the disc's full path");
    let own = &oag_livery::user_skin::roots()[1];
    assert!(
        !own.exists(),
        "{} holds skins of this machine's, which these pins cannot account for",
        own.display()
    );
    let scratch = oag_testdata::scratch::dir("paint-pins");
    for (at, team) in TEAMS.iter().enumerate() {
        let folder = scratch.join("data/skins/wipeout-pulse").join(team);
        std::fs::create_dir_all(&folder).expect("the team's folder");
        let shade = 20 * at as u8;
        let picture: Vec<u8> = [shade, 255 - shade, 128, 255].repeat(256 * 256);
        let png = oag_texture::png::encode_rgba(256, 256, &picture);
        std::fs::write(folder.join("Mine.png"), png).expect("the picture");
        if let Some(info) = info {
            std::fs::write(folder.join("Mine.toml"), info).expect("the info file");
        }
    }
    std::env::set_current_dir(&*scratch).expect("the folder the skins are read from");
    Some(Fixture {
        image,
        _scratch: scratch,
    })
}

/// Every triangle corner and texel of the models one slot is drawn with.
fn look(livery: &oag_livery::Livery) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    let mut mix = |bytes: &[u8]| {
        for byte in bytes {
            hash = (hash ^ u64::from(*byte)).wrapping_mul(0x0100_0000_01b3);
        }
    };
    let models: [Option<&Model>; 3] = [
        Some(&livery.hull),
        livery.shield.as_ref(),
        livery.boost.as_ref(),
    ];
    for model in models {
        let Some(model) = model else {
            mix(b"none");
            continue;
        };
        mix(&(model.indices.len() as u64).to_le_bytes());
        for texture in model.textures.iter().flatten() {
            match &texture.texels {
                Texels::Rgba8(bytes) => mix(bytes),
                Texels::Chain(levels) => levels.iter().for_each(|level| mix(level)),
                _ => {}
            }
        }
    }
    hash
}

/// What a grid has besides the player's pick.
#[derive(Clone, Copy)]
enum Field {
    /// The disc's own roster.
    Declared,
    /// Every craft the player's team.
    OneTeam,
    /// One team, and a second person in slot 1 with a picture of their own.
    Seated,
    /// The Concept hull picked.
    Concept,
    /// One team, and a paint of the disc's own picked.
    OneTeamInADiscPaint,
}

fn worn(
    image: &Path,
    field: Field,
    flown: Flown,
    mode: Mode,
    opponents: OpponentPaint,
) -> Vec<u64> {
    let seat = SeatPick {
        team: "Assegai".to_string(),
        hull_variant: None,
        skin: Some("user:Mine".to_string()),
        livery: None,
    };
    let loaded = race::load(&race::Options {
        source: image.display().to_string(),
        class: "VENOM".to_string(),
        mode,
        team: Some("Assegai".to_string()),
        skin: Some(match field {
            Field::OneTeamInADiscPaint => "Alternative".to_string(),
            _ => "user:Mine".to_string(),
        }),
        opponent_paint: opponents,
        opponent_teams: match field {
            Field::OneTeam | Field::OneTeamInADiscPaint | Field::Seated => {
                vec!["Assegai".to_string()]
            }
            Field::Declared | Field::Concept => Vec::new(),
        },
        seat_picks: match field {
            Field::Seated => vec![seat],
            _ => Vec::new(),
        },
        hull_variant: matches!(field, Field::Concept).then(|| "extra".to_string()),
        seed: Some(7),
        recorded_mods: matches!(flown, Flown::Replay).then(Vec::new),
        network: matches!(flown, Flown::Network),
        no_effects: true,
        ..race::Options::default()
    })
    .expect("loading the race");
    loaded.liveries.iter().map(look).collect()
}

fn check(
    info: Option<&str>,
    field: Field,
    flown: Flown,
    mode: Mode,
    opponents: OpponentPaint,
    pinned: &[u64],
) {
    let Some(fixture) = fixture(info) else {
        return;
    };
    let worn = worn(&fixture.image, field, flown, mode, opponents);
    assert_eq!(worn, pinned, "slot by slot: {worn:#018x?}");
}

/// A picture offered in an Eliminator only.
const ELIMINATOR_ONLY: &str = "modes = [\"eliminator\"]\n";

macro_rules! pins {
    ($($name:ident: $info:expr, $field:ident, $flown:ident, $mode:ident, $opponents:ident, $pinned:expr;)*) => {$(
        #[test]
        #[ignore = "needs a disc image"]
        fn $name() {
            check($info, Field::$field, Flown::$flown, Mode::$mode, OpponentPaint::$opponents, &$pinned);
        }
    )*};
}

pins! {
    own_picture_on_the_grid: None, Declared, Grid, SingleRace, Original, [0x464365f5f385aa12, 0x5d0475e196e08d93, 0x51432a2d98ea6672, 0x2bf5dc769aa6e28b, 0x09164a5ad3524ec5, 0x6ffa2eb9a57b65f0, 0x50944871e0d5b71c, 0xa76e581c3fec67fd];
    own_picture_in_a_replay: None, Declared, Replay, SingleRace, Original, [0x464365f5f385aa12, 0x5d0475e196e08d93, 0x51432a2d98ea6672, 0x2bf5dc769aa6e28b, 0x09164a5ad3524ec5, 0x6ffa2eb9a57b65f0, 0x50944871e0d5b71c, 0xa76e581c3fec67fd];
    own_picture_in_a_network_race: None, Declared, Network, SingleRace, Original, [0xea5cda98c09dd476, 0x5d0475e196e08d93, 0x51432a2d98ea6672, 0x2bf5dc769aa6e28b, 0x09164a5ad3524ec5, 0x6ffa2eb9a57b65f0, 0x50944871e0d5b71c, 0xa76e581c3fec67fd];
    random_opponents_on_the_grid: None, Declared, Grid, SingleRace, Random, [0x464365f5f385aa12, 0xd919eb7042bdeb50, 0x50b2b155488e5d5c, 0x30774df613962b79, 0x445a35badc619739, 0x6ffa2eb9a57b65f0, 0x10d2ce28bf4a3592, 0xe2ccbbe5efd1b244];
    random_opponents_in_a_replay: None, Declared, Replay, SingleRace, Random, [0x464365f5f385aa12, 0xd919eb7042bdeb50, 0x545eda2c94524185, 0x91b2988e9e0996d2, 0x09164a5ad3524ec5, 0x6ffa2eb9a57b65f0, 0x10d2ce28bf4a3592, 0xe2ccbbe5efd1b244];
    random_opponents_in_a_network_race: None, Declared, Network, SingleRace, Random, [0xea5cda98c09dd476, 0x5d0475e196e08d93, 0x51432a2d98ea6672, 0x2bf5dc769aa6e28b, 0x09164a5ad3524ec5, 0x6ffa2eb9a57b65f0, 0x50944871e0d5b71c, 0xa76e581c3fec67fd];
    a_limited_picture_on_the_grid: Some(ELIMINATOR_ONLY), Declared, Grid, SingleRace, Original, [0xea5cda98c09dd476, 0x5d0475e196e08d93, 0x51432a2d98ea6672, 0x2bf5dc769aa6e28b, 0x09164a5ad3524ec5, 0x6ffa2eb9a57b65f0, 0x50944871e0d5b71c, 0xa76e581c3fec67fd];
    a_limited_picture_in_a_replay: Some(ELIMINATOR_ONLY), Declared, Replay, SingleRace, Original, [0xea5cda98c09dd476, 0x5d0475e196e08d93, 0x51432a2d98ea6672, 0x2bf5dc769aa6e28b, 0x09164a5ad3524ec5, 0x6ffa2eb9a57b65f0, 0x50944871e0d5b71c, 0xa76e581c3fec67fd];
    a_limited_picture_in_a_network_race: Some(ELIMINATOR_ONLY), Declared, Network, SingleRace, Original, [0xea5cda98c09dd476, 0x5d0475e196e08d93, 0x51432a2d98ea6672, 0x2bf5dc769aa6e28b, 0x09164a5ad3524ec5, 0x6ffa2eb9a57b65f0, 0x50944871e0d5b71c, 0xa76e581c3fec67fd];
    a_limited_picture_in_its_mode_on_the_grid: Some(ELIMINATOR_ONLY), Declared, Grid, Eliminator, Original, [0x464365f5f385aa12, 0x8c43316bd61a4753, 0x545eda2c94524185, 0xd2d345862e6754b5, 0x796cd15bbc919e6c, 0x15487426f7ca46e7, 0x10d2ce28bf4a3592, 0xe2ccbbe5efd1b244];
    a_limited_picture_in_its_mode_in_a_replay: Some(ELIMINATOR_ONLY), Declared, Replay, Eliminator, Original, [0x464365f5f385aa12, 0x8c43316bd61a4753, 0x545eda2c94524185, 0xd2d345862e6754b5, 0x796cd15bbc919e6c, 0x15487426f7ca46e7, 0x10d2ce28bf4a3592, 0xe2ccbbe5efd1b244];
    a_limited_picture_in_its_mode_in_a_network_race: Some(ELIMINATOR_ONLY), Declared, Network, Eliminator, Original, [0x80c21932fd282fd8, 0x8c43316bd61a4753, 0x545eda2c94524185, 0xd2d345862e6754b5, 0x796cd15bbc919e6c, 0x15487426f7ca46e7, 0x10d2ce28bf4a3592, 0xe2ccbbe5efd1b244];
    a_grid_of_one_team: None, OneTeam, Grid, SingleRace, Original, [0x464365f5f385aa12, 0xea5cda98c09dd476, 0xea5cda98c09dd476, 0xea5cda98c09dd476, 0xea5cda98c09dd476, 0xea5cda98c09dd476, 0xea5cda98c09dd476, 0xea5cda98c09dd476];
    a_grid_of_one_team_with_random_paint: None, OneTeam, Grid, SingleRace, Random, [0x464365f5f385aa12, 0x2cbecc1548aa143c, 0x464365f5f385aa12, 0x464365f5f385aa12, 0x464365f5f385aa12, 0xea5cda98c09dd476, 0x80c21932fd282fd8, 0x80c21932fd282fd8];
    a_grid_of_one_team_in_a_network_race: None, OneTeam, Network, SingleRace, Original, [0xea5cda98c09dd476, 0xea5cda98c09dd476, 0xea5cda98c09dd476, 0xea5cda98c09dd476, 0xea5cda98c09dd476, 0xea5cda98c09dd476, 0xea5cda98c09dd476, 0xea5cda98c09dd476];
    a_second_seat_on_the_grid: None, Seated, Grid, SingleRace, Original, [0x464365f5f385aa12, 0x464365f5f385aa12, 0xea5cda98c09dd476, 0xea5cda98c09dd476, 0xea5cda98c09dd476, 0xea5cda98c09dd476, 0xea5cda98c09dd476, 0xea5cda98c09dd476];
    a_second_seat_with_random_paint: None, Seated, Grid, SingleRace, Random, [0x464365f5f385aa12, 0x464365f5f385aa12, 0x464365f5f385aa12, 0x464365f5f385aa12, 0x464365f5f385aa12, 0xea5cda98c09dd476, 0x80c21932fd282fd8, 0x80c21932fd282fd8];
    a_second_seat_in_a_network_race: None, Seated, Network, SingleRace, Original, [0xea5cda98c09dd476, 0xea5cda98c09dd476, 0xea5cda98c09dd476, 0xea5cda98c09dd476, 0xea5cda98c09dd476, 0xea5cda98c09dd476, 0xea5cda98c09dd476, 0xea5cda98c09dd476];
    the_concept_hull_on_the_grid: None, Concept, Grid, SingleRace, Original, [0xdd1feef1c62f28b0, 0xf82378ce8c399fd1, 0x57303696f476aa2d, 0xd07adc52d5a48733, 0xa8cd124c02f5a5b9, 0xa16c9d40fb3af62c, 0xed6d547b3f3539f6, 0x52d81031433bf5d0];
    the_concept_hull_in_an_eliminator: None, Concept, Grid, Eliminator, Original, [0x80c21932fd282fd8, 0x8c43316bd61a4753, 0x545eda2c94524185, 0xd2d345862e6754b5, 0x796cd15bbc919e6c, 0x15487426f7ca46e7, 0x10d2ce28bf4a3592, 0xe2ccbbe5efd1b244];
    the_concept_hull_in_a_network_eliminator: None, Concept, Network, Eliminator, Original, [0x80c21932fd282fd8, 0x8c43316bd61a4753, 0x545eda2c94524185, 0xd2d345862e6754b5, 0x796cd15bbc919e6c, 0x15487426f7ca46e7, 0x10d2ce28bf4a3592, 0xe2ccbbe5efd1b244];
    a_grid_of_one_team_in_a_disc_paint_over_the_network: None, OneTeamInADiscPaint, Network, SingleRace, Original, [0x2cbecc1548aa143c, 0x2cbecc1548aa143c, 0x2cbecc1548aa143c, 0x2cbecc1548aa143c, 0x2cbecc1548aa143c, 0x2cbecc1548aa143c, 0x2cbecc1548aa143c, 0x2cbecc1548aa143c];
}

#[test]
#[ignore = "needs data/images/"]
fn an_eliminators_simulation_load_names_each_slots_skin_and_a_load_says_so_once() {
    let Some(fixture) = fixture(None) else {
        return;
    };
    let options = |mode| race::Options {
        source: fixture.image.display().to_string(),
        class: "VENOM".to_string(),
        mode,
        team: Some("Assegai".to_string()),
        seed: Some(7),
        no_effects: true,
        ..race::Options::default()
    };
    let sim = race::load_sim(&options(Mode::Eliminator)).expect("the simulation half");
    for worn in &sim.slot_hulls {
        let skin = worn.skin.as_deref().expect("the mode paints every craft");
        assert!(skin.to_lowercase().contains("eliminator"), "{skin}");
    }
    let plain = race::load_sim(&options(Mode::SingleRace)).expect("the simulation half");
    assert!(plain.slot_hulls.iter().all(|worn| worn.skin.is_none()));
    let loaded = race::load(&options(Mode::Eliminator)).expect("loading the race");
    let said = loaded
        .report
        .iter()
        .filter(|line| line.starts_with("Eliminator: every craft flies"))
        .count();
    assert_eq!(said, 1, "{:#?}", loaded.report);
}

#[test]
#[ignore = "needs data/images/"]
fn a_simulation_load_names_the_paint_the_grid_wears() {
    let Some(fixture) = fixture(None) else {
        return;
    };
    let options = |mode, skin: Option<&str>| race::Options {
        source: fixture.image.display().to_string(),
        class: "VENOM".to_string(),
        mode,
        team: Some("Assegai".to_string()),
        skin: skin.map(str::to_string),
        seed: Some(7),
        no_effects: true,
        ..race::Options::default()
    };
    let paints = |mode, skin| -> Vec<Option<String>> {
        let sim = race::load_sim(&options(mode, skin)).expect("the simulation half");
        sim.slot_hulls
            .into_iter()
            .map(|worn| worn.skin.map(|skin| skin.to_lowercase()))
            .collect()
    };
    for (skin, file) in [
        ("Alternative", r"\ship_alt.dat"),
        ("Eliminator", r"\ship_eliminator.dat"),
    ] {
        let worn = paints(Mode::SingleRace, Some(skin));
        assert_eq!(worn.len(), 8);
        let mut teams: Vec<String> = worn
            .into_iter()
            .map(|entry| entry.expect("the field takes the player's paint"))
            .inspect(|entry| assert!(entry.ends_with(file), "{entry}"))
            .collect();
        teams.sort();
        teams.dedup();
        assert_eq!(teams.len(), 8, "each team wears its own file");
    }
    assert!(paints(Mode::SingleRace, None).iter().all(Option::is_none));
    assert!(
        paints(Mode::Eliminator, Some("Alternative"))
            .iter()
            .all(|entry| entry
                .as_deref()
                .is_some_and(|e| e.ends_with(r"\ship_eliminator.dat")))
    );
    assert!(
        paints(Mode::Zone, Some("Alternative"))
            .iter()
            .all(Option::is_none)
    );
}
