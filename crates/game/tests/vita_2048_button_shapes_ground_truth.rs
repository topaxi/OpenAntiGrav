//! What the campaign map draws for each event's button, against the real
//! package: the baked prisms and glyphs, and a speed lap's two cells.
//!
//! ```sh
//! just test-data
//! ```

use oag_2048::frontend::states as w2048;
use oag_game::boot;
use oag_gameplay::input::Button;
use oag_ui::frontend;

use super::vita_2048_boot_ground_truth::{drive_until, options, source};

/// The campaign map draws the disc's own hex tile art and mode icons, not
/// the flat colour square [`oag_ui::frontend::campaign_map::Frontend::placed`]
/// falls back to when the sheet has none of it.
///
/// **What this pins.** `oag_game::boot::sprites::load` bakes the canvas prism
/// (`oag_ui::frontend::canvas_prism`) off `canvasTexture.gxt` into the sheet and
/// asks for the selection ring and the four `EventIcon` names through its own
/// `extra` list, the same mechanism the menu blocks' nine-patch uses.
/// `oag-ui`'s unit tests boot with an empty sheet either way, so they cannot
/// tell a map that draws prisms from one that falls back to flat rectangles;
/// this does, against the full sheet.
#[test]
#[ignore = "needs the extracted package under data/extracted/vita/"]
fn the_campaign_map_draws_the_canvas_prism_not_flat_squares() {
    let Some(source) = source() else { return };
    let loaded = boot::load(&options(&source)).expect("the whole boot");
    let mut frontend = loaded.frontend;
    // A fresh save has Event 1 open and the rank-gated side challenges hidden;
    // a pass on Event 1 opens Event 2 beside it.
    frontend.refresh_campaign_progress(|name| {
        (name == "2048 - Event 1").then_some(frontend::EarnedTier::Pass)
    });
    assert!(drive_until(
        &mut frontend,
        &[Button::Cross],
        w2048::NEW_FE_SHELL
    ));
    let list = frontend.draw_list();
    let prism = oag_ui::frontend::canvas_prism::layout(&oag_title::canvas_shape::HEXAGON).size;
    let hex_tiles = list
        .iter()
        .filter(|draw| {
            matches!(draw, frontend::Draw::Sprite { uv, .. }
            if (uv[2], uv[3]) == (prism.0 as f32 - 2.0, prism.1 as f32 - 2.0))
        })
        .count();
    assert!(
        hex_tiles >= 2,
        "expected the baked prism once per visible tile, found {hex_tiles} \
         sprite(s) of its {}x{} size in {} draw(s): {list:#?}",
        prism.0 - 2,
        prism.1 - 2,
        list.len()
    );
    // The mode's mark is the canvas's own: the tile's cells shifted onto the
    // atlas, one picture per shape and crop.
    let camera = oag_ui::frontend::canvas_camera::Camera::scrolled((0.0, 0.0));
    let glyph = oag_ui::frontend::canvas_glyph::place(
        &camera,
        &oag_title::canvas_shape::HEXAGON,
        0,
        (56, 26),
    )
    .expect("the hexagon has a glyph")
    .1;
    let glyphs = list
        .iter()
        .filter(|draw| {
            matches!(draw, frontend::Draw::Sprite { uv, .. }
            if (uv[2], uv[3]) == (glyph.0 as f32 - 2.0, glyph.1 as f32 - 2.0))
        })
        .count();
    assert!(
        glyphs >= 2,
        "expected the glyph once per raised tile, found {glyphs} in {} draw(s): {list:#?}",
        list.len()
    );
}

/// With the 2048 season cleared the Flash speed laps open: each is drawn as the
/// two-cell button its `M_BUTTONSHAPE` 6 builds, its own picture, not a
/// hexagon (`campaign-map-projection.md`, "The button's shape").
#[test]
#[ignore = "needs the extracted package under data/extracted/vita/"]
fn an_opened_speed_lap_is_drawn_as_its_two_cells() {
    use oag_2048::campaign::shapes;
    use oag_ui::frontend::{EarnedTier, canvas_prism};

    let Some(source) = source() else { return };
    let loaded = boot::load(&options(&source)).expect("the whole boot");
    let mut frontend = loaded.frontend;
    frontend.refresh_campaign_progress(|name| {
        name.starts_with("2048 - Event").then_some(EarnedTier::Pass)
    });
    assert!(frontend.select_campaign_event("Bridge Speed Lap - Flash"));
    assert!(drive_until(
        &mut frontend,
        &[Button::Cross],
        w2048::NEW_FE_SHELL
    ));
    let drawn = |shape| {
        let size = canvas_prism::layout(shape).size;
        frontend
            .draw_list()
            .iter()
            .filter(|draw| {
                matches!(draw, frontend::Draw::Sprite { uv, .. }
                    if (uv[2], uv[3]) == (size.0 as f32 - 2.0, size.1 as f32 - 2.0))
            })
            .count()
    };
    assert!(
        drawn(&shapes::SPEED_LAP_LEFT) >= 3,
        "the Flash speed laps round the Bridge one are two-cell tiles"
    );
    assert_eq!(
        drawn(&oag_title::canvas_shape::HEXAGON),
        0,
        "no hexagon stands in that part of the map"
    );
}

/// Each event's glyph crop, tallied by shape, against the crops read off all 115
/// buttons of the running original (`campaign-map-projection.md`, "Live check").
/// A hexagon's and a trophy's crop follows the event's mode, so this holds the
/// kind-to-crop mapping too.
#[test]
#[ignore = "needs the extracted package under data/extracted/vita/"]
fn every_events_glyph_crop_is_the_one_the_original_button_holds() {
    use oag_title::canvas_shape::CanvasArt;
    use oag_ui::frontend::canvas_glyph;

    let Some(source) = source() else { return };
    let (shell, _, _) = boot::load_shell(&options(&source)).expect("the shell");
    let mut tally = std::collections::BTreeMap::new();
    for event in &shell.campaign_events {
        let art = canvas_glyph::art_of(event.shape, event.kind).expect("every button has a crop");
        let crop = match event.shape.icon.expect("an icon").art {
            CanvasArt::Fixed(crop) => crop,
            CanvasArt::ByKind(crops) => crops[art],
        };
        // Thousandths of the atlas: the crops differ by tens of them.
        let key = crop.map(|at| (at * 1000.0).round() as u32);
        *tally.entry((event.shape.name, key[0], key[1])).or_insert(0) += 1;
    }
    let live = [
        (("cup", 23, 239), 2),
        (("final-cup", 208, 239), 1),
        (("hexagon", 415, 0), 18),
        (("hexagon", 507, 0), 10),
        (("hexagon", 600, 0), 10),
        (("hexagon", 692, 0), 7),
        (("phantom-challenge", 747, 793), 10),
        (("ship-challenge", 747, 793), 5),
        (("speed-lap-left", 747, 793), 20),
        (("speed-lap-right", 747, 793), 20),
        (("triangle", 23, 75), 1),
        (("triangle", 392, 75), 2),
        (("trophy", 23, 99), 3),
        (("trophy", 208, 99), 2),
        (("trophy", 392, 99), 1),
        (("trophy", 576, 99), 3),
    ];
    assert_eq!(tally.into_iter().collect::<Vec<_>>(), live);
}
