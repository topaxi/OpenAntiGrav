use super::super::art::{self, Art};
use super::super::{Candidate, Chooser, State, cards};
use super::*;
use oag_gameplay::input::{Button, Input};
use oag_hud::sprite::Sheet;
use oag_texture::replacer::Image;

#[test]
fn a_moved_focus_passes_its_depth_on_without_a_jump() {
    let mut track = Track::default();
    track.step(Some(0), 3);
    assert_eq!(track.item(0, Some(0)), 1.0);
    let mut last = [1.0, 0.0];
    for _ in 0..EASE_TICKS as usize + 1 {
        track.step(Some(1), 3);
        let now = [track.item(0, Some(1)), track.item(1, Some(1))];
        assert!(now[0] <= last[0] && now[1] >= last[1]);
        assert!((last[0] - now[0]).abs() < 0.2, "{now:?}");
        last = now;
    }
    assert_eq!(last, [0.0, 1.0]);
}

#[test]
fn the_left_eye_moves_right_and_the_right_eye_left() {
    assert!((offset(1.0, 1.0, 480.0, true) - 2.4).abs() < 1e-5);
    assert!((offset(1.0, 1.0, 480.0, false) + 2.4).abs() < 1e-5);
    assert_eq!(offset(1.0, 0.0, 480.0, true), 0.0);
}

#[derive(Debug, Clone, Copy)]
enum Look {
    Route,
    Classic,
    List,
}

/// A chooser of two hand-made rows in `look`, settled, and the sheet its cards draw from.
fn chooser(look: Look) -> (Chooser, Sheet) {
    let sources = ["data/images/a.chd", "data/images/b.chd"];
    let rows = [oag_pulse::TITLE, oag_pure::TITLE]
        .into_iter()
        .zip(sources)
        .map(|(title, source)| Candidate {
            source: source.into(),
            name: source.into(),
            platform: oag_disc::Platform::Psp,
            serial: None,
            state: State::Playable(title),
        })
        .collect();
    let art = sources.map(|source| Art {
        source: source.into(),
        name: "pic1",
        picture: Image {
            width: 480,
            height: 272,
            rgba: vec![200; 480 * 272 * 4],
        },
        logo: None,
    });
    let loaded = art::build(art, sources.len(), true, 1.0);
    let words = cards::Words::from_table(&oag_ui::strings::project_table(None));
    let mut chooser = Chooser::new(rows)
        .with_add_button("OAG_ADD_BUTTON")
        .with_art_pixels(1.0);
    if !matches!(look, Look::List) {
        chooser = chooser
            .with_cards(words, Default::default())
            .with_route(matches!(look, Look::Route));
    }
    for (source, name) in &loaded.pictures {
        chooser.set_picture(source, name);
    }
    ticks(&mut chooser, None, 1);
    chooser.set_stage(0.0, 0.0, true);
    ticks(&mut chooser, None, 60);
    (chooser, loaded.sheet)
}

fn ticks(chooser: &mut Chooser, press: Option<Button>, count: usize) {
    let mut input = Input::new();
    if let Some(button) = press {
        input.inject_press(button);
    }
    for _ in 0..count {
        chooser.update(&mut input, Button::Circle);
        input = Input::new();
    }
}

fn texts(draws: &[Draw]) -> Vec<&str> {
    draws
        .iter()
        .filter_map(|draw| match draw {
            Draw::Text { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect()
}

/// How far each draw moves between the eyes.
fn apart(mono: &[Draw], layers: &[Layer], share: f32) -> Vec<bool> {
    let eye = |left| {
        let mut draws = mono.to_vec();
        shift(&mut draws, layers, share, 480.0, left);
        draws
    };
    eye(true)
        .iter()
        .zip(&eye(false))
        .map(|(left, right)| left != right)
        .collect()
}

fn next(look: Look) -> Button {
    match look {
        Look::List => Button::Down,
        Look::Route | Look::Classic => Button::Right,
    }
}

#[test]
fn each_look_stands_its_focused_game_in_front_and_nothing_else() {
    for (look, depth) in [
        (Look::Route, CARD),
        (Look::Classic, CARD),
        (Look::List, ROW),
    ] {
        let (mut chooser, sheet) = chooser(look);
        let (mono, layers) = chooser.draw_layered(&sheet);
        assert_eq!(mono, chooser.draw(&sheet), "{look:?}");
        assert!(!layers.is_empty(), "{look:?}");
        for layer in &layers {
            assert!((layer.depth - depth).abs() < 1e-5, "{look:?} {layer:?}");
        }
        let moved = apart(&mono, &layers, 1.0);
        assert!(moved.iter().any(|&m| m), "{look:?}");
        assert!(apart(&mono, &layers, 0.0).iter().all(|&m| !m), "{look:?}");
        let flat: Vec<Draw> = mono
            .iter()
            .zip(&moved)
            .filter(|&(_, &m)| !m)
            .map(|(draw, _)| draw.clone())
            .collect();
        for heading in ["OPENANTIGRAV", "ESCAPE QUIT"] {
            assert!(
                texts(&flat).iter().any(|t| t.contains(heading)),
                "{look:?} {heading} moved"
            );
        }

        // Mid-way both games have part of the depth, between them as much as one.
        ticks(&mut chooser, Some(next(look)), 7);
        let (_, layers) = chooser.draw_layered(&sheet);
        let mut depths: Vec<f32> = layers.iter().map(|layer| layer.depth).collect();
        depths.sort_by(f32::total_cmp);
        depths.dedup_by(|a, b| (*a - *b).abs() < 1e-4);
        assert!(depths[0] > 0.0 && depths[0] < depth, "{look:?} {depths:?}");

        ticks(&mut chooser, None, 40);
        chooser.reach_add_button();
        ticks(&mut chooser, None, 30);
        assert!(chooser.draw_layered(&sheet).1.is_empty(), "{look:?} button");
    }
}

#[test]
fn a_picked_picture_loses_its_depth_as_it_fills_the_screen() {
    let (mut chooser, sheet) = chooser(Look::Route);
    assert!(chooser.leave());
    let depth = |chooser: &Chooser| {
        chooser
            .draw_layered(&sheet)
            .1
            .iter()
            .map(|layer| layer.depth)
            .fold(0.0, f32::max)
    };
    let mut last = depth(&chooser);
    assert!((last - CARD).abs() < 1e-5);
    while !chooser.step_leaving() {
        let now = depth(&chooser);
        assert!(now <= last, "{now} after {last}");
        last = now;
    }
    assert!(chooser.draw_layered(&sheet).1.is_empty());
}
