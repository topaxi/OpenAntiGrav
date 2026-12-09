//! The two squares the original draws over the campaign map's mode tap region.

use super::wipeout2048::{XML, boot, pass_event_one, reach_the_shell, three_events};
use super::*;
use crate::frontend::MODE_ICONS;
use oag_2048::frontend::states as w2048;

fn fills_at(frontend: &Frontend, rect: [f32; 4]) -> Vec<[f32; 4]> {
    frontend
        .draw_list()
        .iter()
        .filter_map(|draw| match draw {
            Draw::Fill { rect: at, color } if *at == rect => Some(*color),
            _ => None,
        })
        .collect()
}

#[test]
fn the_map_draws_the_two_mode_squares_in_the_skins_colours() {
    let mut frontend = boot(0);
    frontend.set_campaign(three_events());
    pass_event_one(&mut frontend);
    let mut input = Input::new();
    reach_the_shell(&mut frontend, &mut input);
    assert!(frontend.machine().is(w2048::NEW_FE_SHELL));
    let orange = fills_at(&frontend, MODE_ICONS[0].rect);
    let blue = fills_at(&frontend, MODE_ICONS[1].rect);
    assert_eq!(orange.len(), 1, "the single-player square");
    assert_eq!(blue.len(), 1, "the multiplayer square");
    assert_eq!(orange[0], frontend.global_colour("Orange2048"));
    assert_eq!(blue[0], frontend.global_colour("Blue2048"));
    assert_ne!(orange[0], blue[0]);
}

#[test]
fn a_hosted_map_draws_no_mode_squares() {
    let mut frontend = Frontend::hosted_map(
        Screens::from_xml(XML),
        StringTable::default(),
        Vec::new(),
        Vec::new(),
        "newFEshell",
    );
    let mut input = Input::new();
    super::wipeout2048::tick(&mut frontend, &mut input, 0);
    for icon in &MODE_ICONS {
        assert!(fills_at(&frontend, icon.rect).is_empty());
    }
}
