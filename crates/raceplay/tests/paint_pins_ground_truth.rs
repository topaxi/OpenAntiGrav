//! The paint every slot of a grid wears, pinned for the three picks a person can make
//! (`docs/gameplay/player-skins.md`): their own picture, `OPPONENT PAINT` set to `RANDOM`, and a
//! picture its info file limits to a mode. Each is flown on a plain grid, as a replay and as a
//! network race.
//!
//! A pin is one hash a slot, over every texel of the slot's hull.

use std::path::{Path, PathBuf};

use oag_display::display::OpponentPaint;
use oag_mesh::mesh::{Model, Texels};
use oag_race::Mode;
use oag_raceplay as race;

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

fn paint(hull: &Model) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    let mut mix = |bytes: &[u8]| {
        for byte in bytes {
            hash = (hash ^ u64::from(*byte)).wrapping_mul(0x0100_0000_01b3);
        }
    };
    for texture in hull.textures.iter().flatten() {
        match &texture.texels {
            Texels::Rgba8(bytes) => mix(bytes),
            Texels::Chain(levels) => levels.iter().for_each(|level| mix(level)),
            _ => {}
        }
    }
    hash
}

fn worn(image: &Path, flown: Flown, mode: Mode, opponents: OpponentPaint) -> Vec<u64> {
    let loaded = race::load(&race::Options {
        source: image.display().to_string(),
        class: "VENOM".to_string(),
        mode,
        team: Some("Assegai".to_string()),
        skin: Some("user:Mine".to_string()),
        opponent_paint: opponents,
        opponent_teams: Vec::new(),
        seed: Some(7),
        recorded_mods: matches!(flown, Flown::Replay).then(Vec::new),
        network: matches!(flown, Flown::Network),
        no_effects: true,
        ..race::Options::default()
    })
    .expect("loading the race");
    loaded
        .liveries
        .iter()
        .map(|livery| paint(&livery.hull))
        .collect()
}

fn check(info: Option<&str>, flown: Flown, mode: Mode, opponents: OpponentPaint, pinned: &[u64]) {
    let Some(fixture) = fixture(info) else {
        return;
    };
    let worn = worn(&fixture.image, flown, mode, opponents);
    assert_eq!(worn, pinned, "slot by slot: {worn:#018x?}");
}

/// A picture offered in an Eliminator only.
const ELIMINATOR_ONLY: &str = "modes = [\"eliminator\"]\n";

macro_rules! pins {
    ($($name:ident: $info:expr, $flown:ident, $mode:ident, $opponents:ident, $pinned:expr;)*) => {$(
        #[test]
        #[ignore = "needs a disc image"]
        fn $name() {
            check($info, Flown::$flown, Mode::$mode, OpponentPaint::$opponents, &$pinned);
        }
    )*};
}

pins! {
    own_picture_on_the_grid: None, Grid, SingleRace, Original, [0x62b1b7cb670aef94, 0xbde7d6f1729ace36, 0x0b6ddaf8daab4c87, 0xedf24b0a47d4569f, 0x5450ea826ffb991a, 0x30767e52e928d614, 0x3c6753ecd4f2e5d4, 0x75bbe992714742c7];
    own_picture_in_a_replay: None, Replay, SingleRace, Original, [0x62b1b7cb670aef94, 0xbde7d6f1729ace36, 0x0b6ddaf8daab4c87, 0xedf24b0a47d4569f, 0x5450ea826ffb991a, 0x30767e52e928d614, 0x3c6753ecd4f2e5d4, 0x75bbe992714742c7];
    own_picture_in_a_network_race: None, Network, SingleRace, Original, [0xc4949e76a698e67c, 0xbde7d6f1729ace36, 0x0b6ddaf8daab4c87, 0xedf24b0a47d4569f, 0x5450ea826ffb991a, 0x30767e52e928d614, 0x3c6753ecd4f2e5d4, 0x75bbe992714742c7];
    random_opponents_on_the_grid: None, Grid, SingleRace, Random, [0x62b1b7cb670aef94, 0xcb274f66d6fcb029, 0xdf1758c0be9a0e7d, 0xdc875400626b8449, 0x9b5754aa394e7e8e, 0x30767e52e928d614, 0x3982bcc111bea9e2, 0x5682a52aa463325e];
    random_opponents_in_a_replay: None, Replay, SingleRace, Random, [0x62b1b7cb670aef94, 0xcb274f66d6fcb029, 0x2482dcda8750ca2c, 0x285598c91cb51072, 0x5450ea826ffb991a, 0x30767e52e928d614, 0x3982bcc111bea9e2, 0x5682a52aa463325e];
    random_opponents_in_a_network_race: None, Network, SingleRace, Random, [0xc4949e76a698e67c, 0xbde7d6f1729ace36, 0x0b6ddaf8daab4c87, 0xedf24b0a47d4569f, 0x5450ea826ffb991a, 0x30767e52e928d614, 0x3c6753ecd4f2e5d4, 0x75bbe992714742c7];
    a_limited_picture_on_the_grid: Some(ELIMINATOR_ONLY), Grid, SingleRace, Original, [0xc4949e76a698e67c, 0xbde7d6f1729ace36, 0x0b6ddaf8daab4c87, 0xedf24b0a47d4569f, 0x5450ea826ffb991a, 0x30767e52e928d614, 0x3c6753ecd4f2e5d4, 0x75bbe992714742c7];
    a_limited_picture_in_a_replay: Some(ELIMINATOR_ONLY), Replay, SingleRace, Original, [0xc4949e76a698e67c, 0xbde7d6f1729ace36, 0x0b6ddaf8daab4c87, 0xedf24b0a47d4569f, 0x5450ea826ffb991a, 0x30767e52e928d614, 0x3c6753ecd4f2e5d4, 0x75bbe992714742c7];
    a_limited_picture_in_a_network_race: Some(ELIMINATOR_ONLY), Network, SingleRace, Original, [0xc4949e76a698e67c, 0xbde7d6f1729ace36, 0x0b6ddaf8daab4c87, 0xedf24b0a47d4569f, 0x5450ea826ffb991a, 0x30767e52e928d614, 0x3c6753ecd4f2e5d4, 0x75bbe992714742c7];
    a_limited_picture_in_its_mode_on_the_grid: Some(ELIMINATOR_ONLY), Grid, Eliminator, Original, [0x62b1b7cb670aef94, 0xefab1b44a45d5476, 0x2482dcda8750ca2c, 0xd255414464ab22e9, 0x20aeba1f321f02f3, 0xb28e7db2051aed4f, 0x3982bcc111bea9e2, 0x5682a52aa463325e];
    a_limited_picture_in_its_mode_in_a_replay: Some(ELIMINATOR_ONLY), Replay, Eliminator, Original, [0x62b1b7cb670aef94, 0xefab1b44a45d5476, 0x2482dcda8750ca2c, 0xd255414464ab22e9, 0x20aeba1f321f02f3, 0xb28e7db2051aed4f, 0x3982bcc111bea9e2, 0x5682a52aa463325e];
    a_limited_picture_in_its_mode_in_a_network_race: Some(ELIMINATOR_ONLY), Network, Eliminator, Original, [0x6f860fa4436d8de6, 0xefab1b44a45d5476, 0x2482dcda8750ca2c, 0xd255414464ab22e9, 0x20aeba1f321f02f3, 0xb28e7db2051aed4f, 0x3982bcc111bea9e2, 0x5682a52aa463325e];
}
