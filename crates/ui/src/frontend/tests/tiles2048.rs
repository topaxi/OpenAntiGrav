//! This build's rows on 2048's mode grid: on a disc tile's place, or in the left column
//! (`crate::frontend::touch`, "Tiles the disc does not author").

use super::super::touch::Action;
use super::wipeout2048::{
    XML, boot, boot_on, pass_event_one, press, reach_the_grid, reach_the_shell, three_events,
};
use super::*;

use crate::menu::nav::Nav;
use crate::pointer::Pointer;
use oag_2048::frontend::states as w2048;
use oag_title::main_menu::TileIcon;

const ICON: TileIcon = TileIcon {
    key: "test:racebox",
    svg: b"",
};

/// The base package's row of four (no downloadable campaign mounted).
const ADHOC: [f32; 4] = [491.0, 190.0, 140.0, 140.0];
const CROSSPLAY: [f32; 4] = [653.0, 190.0, 140.0, 140.0];

fn four_tiles() -> Frontend {
    let extra_buttons = r#"<TouchButton name="adhoc"><Values idstring="FE_ADHOC" x="491" y="190" width="140" height="140" toggle="true" Src="Data\FE\adhoc.gtf"></Values></TouchButton>
        <TouchButton name="crossplay"><Values idstring="FE_CROSSPLAY" x="653" y="190" width="140" height="140" toggle="true" Src="Data\FE\crossplay.gtf"></Values></TouchButton>
        <TouchButton name="confirmButton">"#;
    let xml = XML.replacen(r#"<TouchButton name="confirmButton">"#, extra_buttons, 1);
    boot_on(&xml, 0)
}

fn tile(
    label: &str,
    page: &str,
    replaces: Option<&'static str>,
    icon: Option<TileIcon>,
) -> ExtraTile {
    ExtraTile {
        label: label.to_string(),
        launch: Launch::Page(page.to_string()),
        replaces,
        icon,
        screen: None,
    }
}

/// The rows 2048 offers with `oag.remix` on, in the menu tree's order.
fn ours() -> Vec<ExtraTile> {
    vec![
        tile("RACEBOX", "race", Some("FE_CROSSPLAY"), Some(ICON)),
        tile("REPLAYS", "replays", None, None),
        tile("REMIX", "oag.remix/remix", None, None),
        tile("MULTIPLAYER", "multiplayer", Some("FE_ADHOC"), None),
    ]
}

fn on_the_grid(extra: Vec<ExtraTile>) -> (Frontend, Input) {
    let mut frontend = four_tiles();
    frontend.set_extra_tiles(extra);
    let mut input = Input::new();
    reach_the_grid(&mut frontend, &mut input);
    (frontend, input)
}

/// `(rect, label, enabled, page)` of every tile on the grid, in the pad's order.
fn grid(frontend: &Frontend) -> Vec<([f32; 4], String, bool, Option<String>)> {
    frontend
        .tiles(w2048::GAME_MODE_CHOICE)
        .into_iter()
        .map(|tile| {
            let page = match tile.action {
                Action::Launch(Launch::Page(page)) => Some(page),
                _ => None,
            };
            (tile.rect, tile.name, !tile.disabled, page)
        })
        .collect()
}

fn selected(frontend: &Frontend) -> String {
    let at = frontend.touch.selected;
    frontend.tiles(w2048::GAME_MODE_CHOICE)[at].name.clone()
}

#[test]
fn a_row_takes_its_disc_tiles_place_and_the_column_closes_up() {
    let (frontend, _) = on_the_grid(ours());
    let tiles = grid(&frontend);
    let at = |name: &str| tiles.iter().find(|tile| tile.1 == name).expect(name);
    assert_eq!(at("MULTIPLAYER").0, ADHOC);
    assert_eq!(at("RACEBOX").0, CROSSPLAY);
    for name in ["MULTIPLAYER", "RACEBOX"] {
        assert!(at(name).2, "{name} is enabled");
    }
    assert_eq!(at("MULTIPLAYER").3.as_deref(), Some("multiplayer"));
    assert_eq!(at("RACEBOX").3.as_deref(), Some("race"));
    assert_eq!(at("REPLAYS").0, EXTRA_TILES[0]);
    assert_eq!(at("REMIX").0, EXTRA_TILES[1]);
    assert_eq!(tiles.len(), 6, "{tiles:?}");
    assert!(
        !at("FE_MP_CAMPAIGN").2,
        "ONLINE CAMPAIGN stays greyed: {tiles:?}"
    );
}

#[test]
fn a_row_whose_tile_the_disc_lacks_stands_in_the_column() {
    let mut frontend = boot_on(XML, 0);
    frontend.set_extra_tiles(ours());
    let mut input = Input::new();
    reach_the_grid(&mut frontend, &mut input);
    let tiles = grid(&frontend);
    let column: Vec<_> = tiles
        .iter()
        .filter(|tile| tile.3.is_some())
        .map(|tile| (tile.1.as_str(), tile.0))
        .collect();
    assert_eq!(
        column,
        [
            ("RACEBOX", EXTRA_TILES[0]),
            ("REPLAYS", EXTRA_TILES[1]),
            ("REMIX", EXTRA_TILES[2]),
            ("MULTIPLAYER", EXTRA_TILES[3]),
        ]
    );
}

#[test]
fn with_no_row_of_ours_the_disc_tiles_stand_as_authored() {
    let (frontend, _) = on_the_grid(Vec::new());
    let tiles = grid(&frontend);
    let names: Vec<_> = tiles.iter().map(|tile| (tile.1.as_str(), tile.2)).collect();
    assert_eq!(
        names,
        [
            ("FE_SP_CAMPAIGN", true),
            ("FE_MP_CAMPAIGN", false),
            ("FE_ADHOC", true),
            ("FE_CROSSPLAY", false),
        ]
    );
}

#[test]
fn the_pad_walks_the_picture_and_down_stays_in_its_half() {
    let (mut frontend, mut input) = on_the_grid(ours());
    let mut step = |button: Button| {
        press(&mut frontend, &mut input, button);
        selected(&frontend)
    };
    assert_eq!(step(Button::Right), "MULTIPLAYER");
    assert_eq!(step(Button::Right), "RACEBOX");
    assert_eq!(
        step(Button::Right),
        "REPLAYS",
        "the walk wraps to the column"
    );
    assert_eq!(step(Button::Right), "FE_SP_CAMPAIGN", "the tile beside it");
    assert_eq!(
        step(Button::Left),
        "REMIX",
        "the box level with the row's first tile"
    );
    assert_eq!(step(Button::Up), "REPLAYS");
    assert_eq!(step(Button::Down), "REMIX");
    assert_eq!(step(Button::Right), "FE_SP_CAMPAIGN");
    assert_eq!(
        step(Button::Down),
        "FE_SP_CAMPAIGN",
        "the column is not below"
    );
    assert_eq!(step(Button::Left), "REMIX");
    assert_eq!(step(Button::Left), "RACEBOX", "round to the far side");
}

#[test]
fn a_press_and_a_click_on_a_replaced_tile_open_its_page() {
    let (mut frontend, mut input) = on_the_grid(ours());
    press(&mut frontend, &mut input, Button::Right);
    let _ = frontend.take_nav();
    press(&mut frontend, &mut input, Button::Cross);
    assert_eq!(
        frontend
            .take_nav()
            .into_iter()
            .filter(|nav| matches!(nav, Nav::Touch(_)))
            .count(),
        1,
        "one press, one select sound"
    );
    assert_eq!(
        frontend.launch(),
        Some(&Launch::Page("multiplayer".to_string()))
    );

    let (mut frontend, _) = on_the_grid(ours());
    let [x, y, w, h] = CROSSPLAY;
    let click = Pointer {
        at: Some((x + w * 0.5, y + h * 0.5)),
        moved: true,
        clicked: true,
        ..Pointer::default()
    };
    assert!(frontend.pointer(&click));
    assert_eq!(frontend.launch(), Some(&Launch::Page("race".to_string())));
}

#[test]
fn a_tile_with_a_drawing_of_ours_draws_the_raster_for_the_window() {
    let (mut frontend, _) = on_the_grid(ours());
    frontend.placements = (0..ICON_DENSITIES.len())
        .map(|step| {
            let side = (140.0 * ICON_DENSITIES[step]).round() as u32;
            let placed = Placed {
                x: 0,
                y: step as u32 * 1000,
                width: side,
                height: side,
                quad_extent: None,
                quad_centre: None,
                blend: None,
                scale: [1.0, 1.0],
            };
            (icon_key(ICON.key, step), placed)
        })
        .collect();
    let drawn_row = |frontend: &Frontend| {
        frontend
            .draw_list()
            .into_iter()
            .find_map(|draw| match draw {
                Draw::Sprite { rect, uv, .. } if rect == CROSSPLAY => Some(uv[1]),
                _ => None,
            })
            .expect("the drawing covers the tile")
    };
    frontend.set_pixels_per_unit(1.5);
    let at_816 = drawn_row(&frontend);
    frontend.set_pixels_per_unit(4.0);
    assert!(
        drawn_row(&frontend) > at_816,
        "a larger window takes a larger raster"
    );
}

#[test]
fn a_tile_is_the_baked_prism_in_its_states_colour_and_a_flat_face_without_one() {
    use crate::frontend::canvas_prism;
    let tinted = |frontend: &Frontend, colour: [f32; 3]| {
        let size = canvas_prism::layout(&oag_title::canvas_shape::HEXAGON).size;
        frontend
            .draw_list()
            .iter()
            .filter(|draw| {
                matches!(draw, Draw::Sprite { uv, color, .. }
                    if (uv[2], uv[3]) == (size.0 as f32 - 2.0, size.1 as f32 - 2.0)
                        && *color == canvas_prism::tint(colour))
            })
            .count()
    };
    let mut frontend = boot(0);
    frontend.set_campaign(three_events());
    pass_event_one(&mut frontend);
    let mut input = Input::new();
    reach_the_shell(&mut frontend, &mut input);
    assert_eq!(
        tinted(&frontend, canvas_prism::colours::PASSED),
        0,
        "no baked prism in the sheet: nothing draws it"
    );
    let size = canvas_prism::layout(&oag_title::canvas_shape::HEXAGON).size;
    frontend.placements.push((
        canvas_prism::name(&oag_title::canvas_shape::HEXAGON),
        Placed {
            x: 0,
            y: 0,
            width: size.0,
            height: size.1,
            quad_extent: None,
            quad_centre: None,
            blend: None,
            scale: [1.0, 1.0],
        },
    ));
    assert_eq!(
        tinted(&frontend, canvas_prism::colours::PASSED),
        1,
        "the passed event is one green prism"
    );
    assert!(
        tinted(&frontend, canvas_prism::colours::OPEN) >= 1,
        "an open event is a grey one"
    );
}

/// A page of ours on a disc screen stands after that screen's own tiles, at their pitch
/// (`oag_title::ScreenTile`), and on no other screen.
#[test]
fn a_screen_tile_follows_the_screens_own_row_at_its_pitch() {
    let mods = |screen| ExtraTile {
        screen: Some(screen),
        ..tile("MODS", "mods", None, Some(ICON))
    };
    let (frontend, _) = on_the_grid(vec![mods(w2048::GAME_MODE_CHOICE)]);
    let tiles = grid(&frontend);
    let at = tiles.iter().position(|tile| tile.1 == "MODS").unwrap();
    assert_eq!(tiles[at - 1].0, CROSSPLAY);
    assert_eq!(tiles[at].0, [815.0, 190.0, 140.0, 140.0]);
    assert_eq!(tiles[at].3.as_deref(), Some("mods"));

    let (frontend, _) = on_the_grid(vec![mods(w2048::EXTRAS)]);
    assert!(grid(&frontend).iter().all(|tile| tile.1 != "MODS"));
}
