//! Omega's own `Team Selection`.

use super::*;

/// Omega authors HD's `Team Selection` in HD's dialect with its own numbers, and the front end
/// reads it as the ship screen: the same title, Omega's own `ShipModel` origin and honeycomb
/// (nine rows at `Scale="0.8"` where HD's is seven at full size), and every team's logo found under
/// Omega's own ship directory (`hdships`, not HD's `Data\Ships`). Dropping `team_select` from
/// `oag_omega` fails the first line.
#[test]
#[ignore = "needs the decrypted PS4 package pair in data/extracted/ps4/"]
fn omega_reads_its_own_team_selection() {
    let Some(path) = oag_testdata::exact("data/extracted/ps4") else {
        return;
    };
    let shell = shell(&path);
    let ship = shell.ship_select.as_ref().expect("Team Selection reads");
    assert_eq!(ship.title, "SHIP SELECT");
    let extra = ship.hd.as_deref().expect("HD's dialect");
    let model = extra.ship_model.expect("ShipModel");
    // Omega authors origin [960, 540] and keeps it; the screen's update writes the rest pose
    // over the rest (`FrontEnd::ship_preview_pose`).
    let pose = oag_omega::TITLE
        .front_end
        .and_then(|front_end| front_end.ship_preview_pose)
        .expect("the update's rest pose");
    assert_eq!(model.origin, [960.0, 540.0]);
    assert_eq!([model.rot_x, model.rot_y], pose.rotation);
    let grid = extra.hex.expect("the honeycomb");
    assert_eq!((grid.columns, grid.rows, grid.scale), (5, 9, 0.8));
    // Its cursor ring pulses through the red its update computes inline, and its `_SetCell` writes
    // `0xff808080` over the selected column of both grids where HD's looks up `HD_Blue`
    // (`ship-select-ring.md`, "Omega").
    assert_eq!(grid.ring_peak, Some(0xffee_0707));
    assert_eq!(grid.selected_column, 0xff80_8080);
    let creation = shell
        .track_select
        .as_ref()
        .and_then(|layout| layout.hd_track.as_deref())
        .expect("Track Creation");
    let circuits = creation.hex_grid.expect("Track Creation's grid");
    assert_eq!(circuits.selected_column, 0xff80_8080);
    // Omega's white front end takes the last four frames of the direction glyph's strip.
    assert!(!creation.fury_style);
    let glyph = oag_ui_screens::picker::hd::track::DIRECTION_SRC;
    assert!(shell.sprites.get(glyph).is_some(), "{glyph}");
    // Omega ships Fury emblems, as `.gnf`: none of its circuits takes the plain look's.
    for track in &shell.tracks {
        let plain = oag_ui_screens::picker::hd::track::plain_emblem_src(&track.location);
        assert!(shell.sprites.get(&plain).is_none(), "{plain}");
    }
    // The cell art is the faded hexagon, as the 1x file this build loads has it.
    let art = shell
        .sprites
        .get(oag_ui_screens::picker::hd::hex::HEX_SRC)
        .expect("the cell art");
    let alpha = shell
        .sprites
        .alpha_at(art, 37.0 / 128.0, 0.5)
        .expect("inside the sheet");
    assert_eq!((alpha * 255.0).round(), 215.0);
    // The padlock the shared grid draws is on this sheet too, at the size its 75x64 window needs.
    let lock = shell
        .sprites
        .get(oag_ui_screens::picker::hd::hex::LOCK_SRC)
        .expect("the widget's padlock");
    assert_eq!((lock.width, lock.height), (128, 64));
    // The nineteen declared teams are all offered: the twelve HD-era, the two Tigrons and
    // the five 2048-era, whose `Logo.gtf` sits under their own `Ships\<Team>` directory.
    assert_eq!(shell.teams.len(), 19);
    for team in &shell.teams {
        let src = oag_ui_screens::picker::hd::logo_src(&team.location);
        assert!(shell.sprites.get(&src).is_some(), "{src}");
    }
    let mut era: Vec<&str> = oag_omega::race::ERA_2048_VARIANTS.teams.to_vec();
    era.sort_unstable();
    for id in &era {
        assert!(shell.teams.iter().any(|team| team.id == *id), "{id}");
    }
    // Only those five name no craft under their bare id, so only they leave the opponent pool.
    let mut craftless: Vec<&str> = shell
        .teams
        .iter()
        .map(|team| team.id.as_str())
        .filter(|id| oag_omega::TITLE.race.names_no_craft(id))
        .collect();
    craftless.sort_unstable();
    assert_eq!(craftless, era);
    assert!(
        shell.ship_select_split.is_none(),
        "Omega authors per-player screens as a sequence, not one shared page"
    );
}
