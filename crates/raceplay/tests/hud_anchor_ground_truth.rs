//! Which screen edge each title's authored HUD hangs from on a screen taller than its grid, off
//! the real discs.
//!
//! **`#[ignore]`d and never run in CI.** It needs game content, which this
//! project does not ship. See
//! `docs/architecture/adr/0006-no-copyrighted-content.md`.
//!
//! What this fails on: a race loaded with no anchors read, a group split across two edges, or an
//! indicator that rings the craft pulled off it (`docs/ui/hud.md`, "The HUD on a screen taller
//! than its grid").

use oag_hud::anchor::Edge::{self, Bottom, Middle, Top};
use oag_hud::anchor::Side;
use oag_raceplay as race;

/// The widgets named in `expected` hang where it says, in the race `source` loads.
fn check(source: &str, expected: &[(&str, Edge)]) {
    check_mode(source, oag_race::Mode::SingleRace, expected);
}

fn check_mode(source: &str, mode: oag_race::Mode, expected: &[(&str, Edge)]) {
    let Some(image) = oag_testdata::image(source) else {
        return;
    };
    let loaded = race::load(&race::Options {
        source: image.display().to_string(),
        mode,
        no_effects: true,
        ..race::Options::default()
    })
    .expect("loading the race");
    let hud = &loaded.hud;
    let layout = hud.layout.as_ref().expect("the race's layout");
    let area = [0.0, 0.0, hud.space.size.0, hud.space.size.1];
    for &(name, edge) in expected {
        let rect = layout
            .sprites
            .iter()
            .find(|sprite| sprite.name == name)
            .map(|sprite| sprite.rect)
            .or_else(|| {
                layout
                    .labels
                    .iter()
                    .find(|label| label.name == name)
                    .map(|label| [label.x, label.y, 0.0, 0.0])
            })
            .unwrap_or_else(|| panic!("{source}: no widget {name}"));
        assert_eq!(
            hud.anchors.edge(name, rect, area),
            edge,
            "{source}: {name} at {rect:?}"
        );
    }
}

const PULSE: &[(&str, Edge)] = &[
    ("LapTxt", Top),
    ("Lap", Top),
    ("PositionTxt", Top),
    ("PickupBackground", Top),
    ("TimeIcon", Bottom),
    ("CurrentTime", Bottom),
    ("BestTime", Bottom),
    ("SpeedBar", Bottom),
    ("ShieldBar", Bottom),
    ("WrongWay", Middle),
];

#[test]
#[ignore = "needs a disc image"]
fn pulse_psp_groups_hang_from_their_edges() {
    check("data/images/pulse-psp-eu.chd", PULSE);
}

#[test]
#[ignore = "needs a disc image"]
fn pulse_ps2_groups_hang_from_their_edges() {
    check(
        "data/images/pulse-ps2-eu.chd",
        &[
            ("LapTxt", Top),
            ("BestTime", Bottom),
            ("SpeedBar", Bottom),
            ("TimeIcon", Bottom),
        ],
    );
}

#[test]
#[ignore = "needs a disc image"]
fn pure_groups_hang_from_their_edges() {
    check(
        "data/images/pure-psp-eu.chd",
        &[
            // Authored a unit above the grid: on the screen all the same.
            ("CurrentTimeTxt", Top),
            ("CurrentTime", Top),
            ("PositionTxt", Top),
            ("Position", Top),
            ("LapTxt", Bottom),
            ("Lap", Bottom),
        ],
    );
}

const HD: &[(&str, Edge)] = &[
    ("Lap", Top),
    ("LapTxt", Top),
    ("Position", Top),
    ("BestTime", Bottom),
    ("CurrentTime", Bottom),
    ("SpeedBar", Bottom),
    ("ThrustBar", Bottom),
    ("ProximityBar", Middle),
    ("ProxBackground", Middle),
    ("Prox0", Middle),
    ("AssistIndicatorBG", Middle),
    ("WrongWay", Middle),
];

#[test]
#[ignore = "needs a disc image"]
fn hd_groups_hang_from_their_edges_and_the_craft_keeps_its_ring() {
    check("data/images/hdfury-ps3-eu-dec.iso", HD);
}

/// The Zone ladder runs the height of the screen and stays whole.
#[test]
#[ignore = "needs a disc image"]
fn hd_zone_ladder_stays_whole() {
    check_mode(
        "data/images/hdfury-ps3-eu-dec.iso",
        oag_race::Mode::Zone,
        &[
            ("ZonePlusLight0", Middle),
            ("ZonePlusLight5", Middle),
            ("ZonePlusLight10", Middle),
        ],
    );
}

#[test]
#[ignore = "needs a disc image"]
fn omega_groups_hang_as_hds_do() {
    check("data/images/omega-ps4-eu.pkg", HD);
}

#[test]
#[ignore = "needs a disc image"]
fn vita_2048_groups_hang_from_their_edges_and_the_radar_stays() {
    check(
        "data/extracted/vita/PCSA00015",
        &[
            ("LapTxt", Top),
            ("PositionTxt", Top),
            ("EnergyBg", Bottom),
            ("EnergyText", Bottom),
            ("ThrustBar", Bottom),
            ("SpeedBar0", Bottom),
            ("Radar", Middle),
            ("PlayerDot", Middle),
            ("RadarDot0", Middle),
        ],
    );
}

/// A player's half-height split layout keeps each widget on its whole-screen edge, so the weapon
/// box and the position panel stay with the lap counter.
#[test]
#[ignore = "needs a disc image"]
fn hd_split_layouts_hang_as_the_whole_screen_does() {
    let Some(image) = oag_testdata::image("data/images/hdfury-ps3-eu-dec.iso") else {
        return;
    };
    let loaded = race::load(&race::Options {
        source: image.display().to_string(),
        mode: oag_race::Mode::SingleRace,
        views: 2,
        no_effects: true,
        ..race::Options::default()
    })
    .expect("loading the race");
    let split = loaded
        .hud
        .split
        .as_ref()
        .expect("the authored split layouts");
    for (slot, layout) in split.layouts.iter().enumerate() {
        for name in ["PickupBackground", "DamageBar", "PositionPanel", "LapPanel"] {
            let sprite = layout.sprite(name).unwrap_or_else(|| panic!("no {name}"));
            assert_eq!(
                split.anchors[slot].edge(name, sprite.rect, split.region(slot)),
                Top,
                "slot {slot}: {name}"
            );
        }
        // The weapon box sits by the position panel in a split layout, and goes sideways with it.
        for name in ["PickupBackground", "PositionPanel"] {
            let sprite = layout.sprite(name).unwrap_or_else(|| panic!("no {name}"));
            assert_eq!(
                split.anchors[slot]
                    .hang(name, sprite.rect, split.region(slot))
                    .side,
                Side::Right,
                "slot {slot}: {name}"
            );
        }
    }
}

/// HD's and Omega's lap-line time gap box stops at 94 of HUD WIDTH while the lap counter on the
/// same side goes on to 76.
fn check_time_gap_box_holds(source: &str) {
    let Some(image) = oag_testdata::image(source) else {
        return;
    };
    let loaded = race::load(&race::Options {
        source: image.display().to_string(),
        mode: oag_race::Mode::SingleRace,
        no_effects: true,
        ..race::Options::default()
    })
    .expect("loading the race");
    let hud = &loaded.hud;
    let layout = hud.layout.as_ref().expect("the race's layout");
    let area = [0.0, 0.0, hud.space.size.0, hud.space.size.1];
    let moved = |width: f32| {
        let margin = -(100.0 - width) / 200.0 * area[2];
        let out = hud.anchors.reflow(layout, area, [margin, 0.0], false);
        ["TimeDiffText", "Lap"].map(|name| {
            let at = |layout: &oag_hud::Layout| {
                let label = layout.labels.iter().find(|label| label.name == name);
                label.unwrap_or_else(|| panic!("{source}: no {name}")).x
            };
            at(&out) - at(layout)
        })
    };
    let same = |a: f32, b: f32| (a - b).abs() < 1.0e-3;
    let [held, lap] = moved(94.0);
    assert!(
        same(held, lap),
        "{source}: down to 94 the box goes with its side, {held} {lap}"
    );
    let [box_at_76, lap_at_76] = moved(76.0);
    assert!(
        same(box_at_76, held),
        "{source}: the box moved to {box_at_76}"
    );
    assert!(lap_at_76 > lap + 1.0, "{source}: the lap counter stayed");
}

#[test]
#[ignore = "needs a disc image"]
fn hd_time_gap_box_stops_short_of_the_weapon_box() {
    check_time_gap_box_holds("data/images/hdfury-ps3-eu-dec.iso");
}

#[test]
#[ignore = "needs a disc image"]
fn omega_time_gap_box_stops_short_of_the_weapon_box() {
    check_time_gap_box_holds("data/images/omega-ps4-eu.pkg");
}
