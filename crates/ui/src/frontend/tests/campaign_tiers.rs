//! The downloadable campaigns' maps, on the same fixture as
//! `wipeout2048.rs` with the two tiles the v1.04 patch adds to
//! `GameModeChoice`. The disc-backed twin is
//! `crates/game/tests/vita_2048_dlc_menus_ground_truth.rs`.

use super::wipeout2048::{
    XML, boot_on, launch_button_tap, press, reach_the_grid, reach_the_shell, three_events, tick,
};
use super::*;

use crate::frontend::canvas_cells::{self, Tile};
use crate::frontend::{Placed, TierLook, canvas_glyph, canvas_prism};
use crate::pointer::Pointer;
use oag_title::canvas_shape::{self, TierGlyph, TierMedal};

use oag_2048::frontend::states as w2048;

/// The fixture's grid with `FE_RC_HD` and `FE_RC_FURY` between the
/// single-player tile and the multiplayer one, at the positions the patched
/// file authors.
fn patched_xml() -> String {
    XML.replace(
        r#"<TouchButton name="multiplayer">"#,
        r#"<TouchButton name="offlinehd"><Values idstring="FE_RC_HD" x="410" y="110" width="135" height="135" toggle="true" StringWidthLimit="175" Src="Data\FE\NewImages\gamemodechoice\gm_SPHDCampaign.gtf"></Values></TouchButton>
        <TouchButton name="offlinefury"><Values idstring="FE_RC_FURY" x="592" y="110" width="135" height="135" toggle="true" StringWidthLimit="175" Src="Data\FE\NewImages\gamemodechoice\gm_SPFuryCampaign.gtf"></Values></TouchButton>
        <TouchButton name="multiplayer">"#,
    )
    .replace(
        r#"<TouchButton name="confirmButton">"#,
        r#"<TouchButton name="adhoc"><Values idstring="FE_ADHOC" x="491" y="190" width="140" height="140" toggle="true" StringWidthLimit="150" Src="Data\FE\NewImages\gamemodechoice\gm_Adhoc.gtf"></Values></TouchButton>
        <TouchButton name="confirmButton">"#,
    )
}

/// A downloadable campaign's node, `x` and `y` in its cell steps from 1: three
/// columns and two rows of the canvas a step, from the bias.
fn cell(name: &str, x: f32, y: f32) -> MapEvent {
    MapEvent {
        name: name.to_string(),
        x: 55.0 + 3.0 * (x - 1.0),
        y: 25.0 + 2.0 * (y - 1.0),
        detail: "circuit / mode".to_string(),
        requires: None,
        kind: EventIcon::Race,
        forced_craft: None,
        refused_craft: Vec::new(),
        shape: &oag_title::canvas_shape::HEXAGON,
        card: EventCard::default(),
        role: oag_title::MapRole::default(),
        rank_gated: false,
        rank_required: None,
        tier: None,
    }
}

fn hd() -> Tier {
    Tier {
        emblems: None,
        tile: "FE_RC_HD".to_string(),
        labels: Vec::new(),
        events: vec![cell("grid0_3_1", 1.0, 1.0), cell("grid0_1_2", 2.5, 2.0)],
    }
}

/// A frontend whose package for HD is mounted, on the mode grid.
fn on_the_grid(tiers: Vec<Tier>) -> (Frontend, Input) {
    let mut frontend = boot_on(&patched_xml(), 0);
    frontend.set_campaign(three_events());
    frontend.set_tiers(tiers);
    let mut input = Input::new();
    reach_the_grid(&mut frontend, &mut input);
    (frontend, input)
}

/// Chooses the tile `steps` to the right of the single-player one; the
/// press confirms it.
fn choose(frontend: &mut Frontend, input: &mut Input, steps: usize) {
    for _ in 0..steps {
        press(frontend, input, Button::Right);
    }
    press(frontend, input, Button::Cross);
}

#[test]
fn a_mounted_package_opens_its_own_map_and_a_cell_launches_by_name() {
    let (mut frontend, mut input) = on_the_grid(vec![hd()]);
    choose(&mut frontend, &mut input, 1);
    assert!(frontend.machine().is(w2048::NEW_FE_SHELL));
    assert_eq!(frontend.campaign_tile(), Some("FE_RC_HD"));
    let names: Vec<&str> = frontend
        .campaign_events()
        .iter()
        .map(|event| event.name.as_str())
        .collect();
    assert_eq!(names, ["grid0_3_1", "grid0_1_2"]);
    press(&mut frontend, &mut input, Button::Cross);
    press(&mut frontend, &mut input, Button::Cross);
    assert!(frontend.is_finished());
    assert_eq!(
        frontend.launch(),
        Some(&Launch::Cell("grid0_3_1".to_string()))
    );
}

#[test]
fn a_pointer_opens_a_tier_from_its_tile_and_launches_one_of_its_cells() {
    let (mut frontend, mut input) = on_the_grid(vec![hd()]);
    let tap = |rect: [f32; 4]| Pointer {
        at: Some((rect[0] + rect[2] * 0.5, rect[1] + rect[3] * 0.5)),
        moved: true,
        clicked: true,
        ..Pointer::default()
    };
    // One package mounted: the original puts single player at x=320 and the tile at 500, y=95.
    let tile = [500.0, 95.0, 135.0, 135.0];
    // One tap chooses and confirms, as it does on every mode tile.
    assert!(frontend.pointer(&tap(tile)));
    tick(&mut frontend, &mut input, 0);
    assert_eq!(frontend.chosen_mode(), Some("FE_RC_HD"));
    assert!(frontend.machine().is(w2048::NEW_FE_SHELL));
    assert_eq!(frontend.campaign_tile(), Some("FE_RC_HD"));
    let marker = frontend
        .draw_list()
        .iter()
        .find_map(|draw| match draw {
            Draw::Fill { rect, color } if (rect[2] - 119.4).abs() < 0.1 && color[3] == 1.0 => {
                Some(*rect)
            }
            _ => None,
        })
        .expect("a node on the map");
    assert!(frontend.pointer(&tap(marker)));
    tick(&mut frontend, &mut input, 0);
    assert!(frontend.event_card_open());
    assert!(frontend.pointer(&launch_button_tap()));
    tick(&mut frontend, &mut input, 0);
    assert_eq!(
        frontend.launch(),
        Some(&Launch::Cell("grid0_3_1".to_string()))
    );
}

#[test]
fn a_tile_whose_package_is_not_mounted_is_hidden_and_the_pad_skips_it() {
    let (mut frontend, mut input) = on_the_grid(Vec::new());
    assert!(
        !frontend.draw_list().iter().any(
            |draw| matches!(draw, Draw::Fill { rect, .. } if rect[2] == 135.0 && rect[3] == 135.0)
        ),
        "neither downloadable campaign's tile draws without its package"
    );
    // The multiplayer tile is greyed, so the pad steps over it to ADHOC.
    choose(&mut frontend, &mut input, 1);
    assert_eq!(frontend.chosen_mode(), Some("FE_ADHOC"));
    assert_eq!(frontend.campaign_tile(), None);
}

#[test]
fn a_package_that_is_mounted_opens_only_its_own_tile() {
    let (mut frontend, mut input) = on_the_grid(vec![hd()]);
    assert!(frontend.has_campaign_tier("FE_RC_HD"));
    assert!(!frontend.has_campaign_tier("FE_RC_FURY"));
    // Fury's package is absent, so its tile is hidden and the third tile is the
    // multiplayer one, greyed and stepped over to ADHOC, which opens the no-ad-hoc page.
    choose(&mut frontend, &mut input, 2);
    assert!(frontend.machine().is(w2048::COMMUNITY_ADHOC_CHECK));
    assert_eq!(frontend.chosen_mode(), Some("FE_ADHOC"));
    assert_eq!(frontend.campaign_tile(), None);
}

#[test]
fn leaving_for_the_mode_grid_and_choosing_single_player_brings_its_map_back() {
    let (mut frontend, mut input) = on_the_grid(vec![hd()]);
    choose(&mut frontend, &mut input, 1);
    assert_eq!(frontend.campaign_events().len(), 2);
    press(&mut frontend, &mut input, Button::Circle);
    assert!(frontend.machine().is(w2048::GAME_MODE_CHOICE));
    // A screen opens with the cursor on its first tile: the single-player one.
    choose(&mut frontend, &mut input, 0);
    assert!(frontend.machine().is(w2048::NEW_FE_SHELL));
    assert_eq!(frontend.campaign_tile(), None);
    assert_eq!(frontend.campaign_events().len(), 3);
    assert_eq!(
        frontend.selected_event().map(|event| event.name.as_str()),
        Some("2048 - Event 1")
    );
}

/// Back on the grid with HD's map still the one on screen, its tile is still
/// drawn and opens it again (it was hidden: only parked maps were asked).
#[test]
fn back_from_a_campaign_map_its_tile_still_shows_and_opens_it_again() {
    let hd_rect = [500.0, 95.0, 135.0, 135.0];
    let (mut frontend, mut input) = on_the_grid(vec![hd()]);
    choose(&mut frontend, &mut input, 1);
    assert_eq!(frontend.campaign_tile(), Some("FE_RC_HD"));
    press(&mut frontend, &mut input, Button::Circle);
    assert!(frontend.machine().is(w2048::GAME_MODE_CHOICE));
    assert!(frontend.has_campaign_tier("FE_RC_HD"));
    tile_fill(&frontend, hd_rect);
    choose(&mut frontend, &mut input, 1);
    assert!(frontend.machine().is(w2048::NEW_FE_SHELL));
    assert_eq!(frontend.campaign_tile(), Some("FE_RC_HD"));
}

/// The tile's own colour on the grid: the fill of its rect.
fn tile_fill(frontend: &Frontend, rect: [f32; 4]) -> [f32; 4] {
    frontend
        .draw_list()
        .iter()
        .find_map(|draw| match draw {
            Draw::Fill { rect: at, color } if *at == rect => Some(*color),
            _ => None,
        })
        .expect("the tile's box")
}

#[test]
fn the_tile_draws_as_enabled_with_its_package_and_a_network_mode_as_gated() {
    let hd_rect = [500.0, 95.0, 135.0, 135.0];
    let sp_rect = [320.0, 95.0, 140.0, 140.0];
    let mp_rect = [228.0, 320.0, 140.0, 140.0];
    let (mut with, _) = on_the_grid(vec![hd()]);
    // The plain colours: no pad focus on the first tile.
    with.set_pad_driving(false);
    assert_eq!(
        tile_fill(&with, hd_rect),
        tile_fill(&with, sp_rect),
        "with the package it is as blue as the single-player tile"
    );
    assert_ne!(
        tile_fill(&with, mp_rect),
        tile_fill(&with, sp_rect),
        "the multiplayer mode is the grey of a mode this build cannot enter"
    );
}

#[test]
fn a_save_and_a_lock_reach_a_map_that_is_not_on_screen() {
    let (mut frontend, mut input) = on_the_grid(vec![hd()]);
    frontend.refresh_campaign_progress(|name| (name == "grid0_3_1").then_some(EarnedTier::Elite));
    frontend.refresh_campaign_locks(|name| name == "grid0_1_2");
    choose(&mut frontend, &mut input, 1);
    assert_eq!(
        frontend.campaign_event_state("grid0_3_1"),
        Some(ProgressState::Elite)
    );
    assert_eq!(
        frontend.campaign_event_state("grid0_1_2"),
        Some(ProgressState::Locked)
    );
    // A locked cell refuses to launch, as a gated event does. The d-pad does
    // not land on it, so the selection is put there.
    let locked = frontend
        .campaign_events()
        .iter()
        .position(|event| event.name == "grid0_1_2")
        .unwrap();
    frontend.campaign.selected = locked;
    press(&mut frontend, &mut input, Button::Cross);
    assert!(!frontend.is_finished());
    let notes = frontend.take_notes();
    assert!(
        notes.iter().any(|note| note.contains("is locked")),
        "{notes:#?}"
    );
}

#[test]
fn a_map_opens_on_its_first_open_node_when_the_grids_list_a_closed_one_first() {
    let (mut frontend, mut input) = on_the_grid(vec![hd()]);
    frontend.refresh_campaign_locks(|name| name == "grid0_3_1");
    choose(&mut frontend, &mut input, 1);
    assert_eq!(
        frontend.selected_event().map(|event| event.name.as_str()),
        Some("grid0_1_2")
    );
}

#[test]
fn the_map_a_single_player_save_colours_keeps_its_own_events() {
    let (mut frontend, mut input) = on_the_grid(vec![hd()]);
    frontend
        .refresh_campaign_progress(|name| (name == "2048 - Event 1").then_some(EarnedTier::Pass));
    reach_the_shell_from_grid(&mut frontend, &mut input);
    assert_eq!(
        frontend.campaign_event_state("2048 - Event 1"),
        Some(ProgressState::Passed)
    );
    assert_eq!(frontend.campaign_event_state("grid0_3_1"), None);
}

fn reach_the_shell_from_grid(frontend: &mut Frontend, input: &mut Input) {
    choose(frontend, input, 0);
    assert!(frontend.machine().is(w2048::NEW_FE_SHELL));
}

#[test]
fn the_shell_helper_reaches_the_single_player_map_unchanged() {
    let mut frontend = boot_on(&patched_xml(), 0);
    frontend.set_campaign(three_events());
    let mut input = Input::new();
    reach_the_shell(&mut frontend, &mut input);
    assert_eq!(frontend.campaign_tile(), None);
}

/// The executable recolours `multiplayer` and `crossplay` only; `adhoc` keeps
/// its own blue whatever the network state (`mode_grid.rs`).
#[test]
fn adhoc_is_as_blue_as_single_player_and_multiplayer_is_grey() {
    let (mut frontend, _) = on_the_grid(vec![hd()]);
    frontend.set_pad_driving(false);
    let sp = tile_fill(&frontend, [320.0, 95.0, 140.0, 140.0]);
    assert_eq!(tile_fill(&frontend, [410.0, 320.0, 140.0, 140.0]), sp);
    assert_ne!(tile_fill(&frontend, [228.0, 320.0, 140.0, 140.0]), sp);
}

const GOLD_HARD: TierMedal = TierMedal { grade: 0, rung: 2 };

const TIER_EMBLEMS: [&str; 2] = ["hd-team.gtf", "hd-class.gtf"];

/// A frontend on the HD map with a locked first node, the sheet holding the
/// cell, prism, glyph and emblem pictures, and a standing for the badge strip.
fn on_a_locked_tier() -> (Frontend, Input) {
    let xml = patched_xml().replace(
        r#"<Screen name="Home" type="Home">"#,
        r#"<Screen name="profile">
        <TouchButton name="back"><Values redirect="PreviousScreen" x="20" y="200" width="64" height="64" Src="Data\FE\NewImages\Icon_Tick.gtf"></Values></TouchButton>
      </Screen>
      <Screen name="Home" type="Home">"#,
    );
    let mut tier = hd();
    tier.emblems = Some(TIER_EMBLEMS);
    for event in &mut tier.events {
        event.tier = Some(TierLook {
            glyph: TierGlyph::SpeedLap,
            ring: 4,
            anchor: (event.x as u16, event.y as u16),
        });
    }
    let mut frontend = boot_on(&xml, 0);
    frontend.set_campaign(three_events());
    frontend.set_tiers(vec![tier]);
    frontend.set_profile_rank(crate::frontend::ProfileRank {
        rank: 0,
        towards_next: 0.0,
        xp: 0,
        xp_to_next: 0,
    });
    frontend.refresh_campaign_locks(|name| name == "grid0_3_1");
    let mut input = Input::new();
    reach_the_grid(&mut frontend, &mut input);
    choose(&mut frontend, &mut input, 1);
    let mut names = vec![
        canvas_prism::name(&canvas_shape::HEXAGON),
        canvas_glyph::tier_name(TierGlyph::SpeedLap),
        TIER_EMBLEMS[0].to_string(),
        TIER_EMBLEMS[1].to_string(),
        canvas_glyph::medal_name(GOLD_HARD),
    ];
    names.extend(
        (0..=4_u8)
            .flat_map(|fill| [true, false].map(|up| canvas_cells::name(fill, up).to_string())),
    );
    for (at, name) in names.into_iter().enumerate() {
        frontend.placements.push((
            name,
            Placed {
                x: 1000 * u32::try_from(at + 1).expect("few pictures"),
                y: 0,
                width: 400,
                height: 300,
                quad_extent: None,
                quad_centre: None,
                blend: None,
                scale: [1.0, 1.0],
            },
        ));
    }
    for _ in 0..180 {
        tick(&mut frontend, &mut input, 0);
    }
    (frontend, input)
}

/// The sprites drawn off the picture keyed `name`.
fn drawn<'a>(frontend: &Frontend, draws: &'a [Draw], name: &str) -> Vec<&'a Draw> {
    let placed = frontend.placed(name).expect("a placed picture");
    let [u, ..] = placed.sheet_rect([1.0, 1.0, 1.0, 1.0]);
    draws
        .iter()
        .filter(|draw| matches!(draw, Draw::Sprite { uv, .. } if (uv[0] - u).abs() <= 1.5))
        .collect()
}

/// A downloadable campaign's node is a raised prism with fill 4 around it
/// whether or not its grid is open, in the locked grey.
#[test]
fn a_locked_tier_node_is_a_raised_grey_tile_with_striped_rings() {
    let (frontend, _) = on_a_locked_tier();
    let buttons = frontend.canvas_buttons();
    assert!(!buttons.is_empty());
    for button in &buttons {
        assert_eq!(button.tile, Tile::Raised, "{:?}", button.cell);
        assert_eq!(button.ring, 4, "{:?}", button.cell);
    }
    let draws = frontend.draw_list();
    let prisms = drawn(
        &frontend,
        &draws,
        &canvas_prism::name(&canvas_shape::HEXAGON),
    );
    let grey = canvas_prism::tint(canvas_prism::colours::TIER_LOCKED);
    assert!(
        prisms
            .iter()
            .any(|draw| matches!(draw, Draw::Sprite { color, .. } if *color == grey)),
        "the locked node's prism is in the locked grey"
    );
}

#[test]
fn a_tier_node_carries_its_modes_glyph() {
    let (frontend, _) = on_a_locked_tier();
    let draws = frontend.draw_list();
    let glyphs = drawn(
        &frontend,
        &draws,
        &canvas_glyph::tier_name(TierGlyph::SpeedLap),
    );
    assert_eq!(glyphs.len(), 2, "one glyph a node");
}

#[test]
fn a_tier_map_shows_the_emblems_of_the_craft_it_flies() {
    let (frontend, _) = on_a_locked_tier();
    let draws = frontend.draw_list();
    for name in TIER_EMBLEMS {
        assert_eq!(drawn(&frontend, &draws, name).len(), 1, "{name}");
    }
}

/// A medalled node is a white tile carrying its medal's hexagon in place of the mode
/// glyph, open or not (`0x810f7d68`).
#[test]
fn a_medalled_tier_node_is_white_with_its_medals_hexagon() {
    let (mut frontend, _) = on_a_locked_tier();
    frontend.set_tier_medals([("grid0_3_1".to_string(), GOLD_HARD)]);
    let draws = frontend.draw_list();
    let medals = drawn(&frontend, &draws, &canvas_glyph::medal_name(GOLD_HARD));
    assert_eq!(medals.len(), 1, "the medalled node's hexagon");
    let glyphs = drawn(
        &frontend,
        &draws,
        &canvas_glyph::tier_name(TierGlyph::SpeedLap),
    );
    assert_eq!(glyphs.len(), 1, "only the other node keeps its mode glyph");
    let white = canvas_prism::tint([1.0; 3]);
    let prisms = drawn(
        &frontend,
        &draws,
        &canvas_prism::name(&canvas_shape::HEXAGON),
    );
    assert!(
        prisms
            .iter()
            .any(|draw| matches!(draw, Draw::Sprite { color, .. } if *color == white)),
        "the medalled node's prism is white"
    );
}
