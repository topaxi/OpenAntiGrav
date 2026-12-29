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

const SOURCES: [&str; 5] = [
    "data/images/a.chd",
    "data/images/b.chd",
    "data/images/c.chd",
    "data/images/d.chd",
    "data/images/e.chd",
];

/// A chooser of two hand-made rows in `look`, settled, and the sheet its cards draw from.
fn chooser(look: Look) -> (Chooser, Sheet) {
    chooser_of(look, 2)
}

/// [`chooser`] with `count` titles.
fn chooser_of(look: Look, count: usize) -> (Chooser, Sheet) {
    let titles = [
        oag_pulse::TITLE,
        oag_pure::TITLE,
        oag_hd::TITLE,
        oag_2048::TITLE,
        oag_omega::TITLE,
    ];
    let sources = &SOURCES[..count];
    let rows = titles
        .into_iter()
        .zip(sources.iter().copied())
        .map(|(title, source)| Candidate {
            source: source.into(),
            name: source.into(),
            platform: oag_disc::Platform::Psp,
            serial: None,
            state: State::Playable(title),
        })
        .collect();
    let art: Vec<Art> = sources
        .iter()
        .map(|source| Art {
            source: (*source).into(),
            name: "pic1",
            picture: Image {
                width: 480,
                height: 272,
                rgba: vec![200; 480 * 272 * 4],
            },
            logo: None,
        })
        .collect();
    let loaded = art::build(art, count, true, 1.0);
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
            // The route's line slopes from the focused stop back to the next.
            let slopes = matches!(look, Look::Route) && layer.to != layer.depth;
            assert!(slopes || layer.to == layer.depth, "{look:?} {layer:?}");
            let front = layer.depth.max(layer.to);
            assert!((front - depth).abs() < 1e-5, "{look:?} {layer:?}");
        }
        let moved = apart(&mono, &layers, 1.0);
        assert!(moved.iter().any(|&m| m), "{look:?}");
        assert!(apart(&mono, &layers, 0.0).iter().all(|&m| !m), "{look:?}");
        // The game itself moves, not only a marker of it: its picture or bar, and its words.
        let of_the_focus: Vec<&Draw> = mono
            .iter()
            .zip(&moved)
            .filter(|&(_, &m)| m)
            .map(|(draw, _)| draw)
            .collect();
        let picture = |draw: &Draw| match look {
            Look::List => matches!(draw, Draw::Fill { .. }),
            _ => matches!(draw, Draw::Sprite { .. } | Draw::GradientSprite { .. }),
        };
        assert!(
            of_the_focus
                .iter()
                .any(|draw| picture(draw) && span(draw).1 - span(draw).0 > 60.0),
            "{look:?} picture"
        );
        assert!(
            of_the_focus
                .iter()
                .any(|draw| matches!(draw, Draw::Text { .. })),
            "{look:?} words"
        );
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
        let mut depths: Vec<f32> = layers.iter().map(|l| l.depth.max(l.to)).collect();
        depths.sort_by(f32::total_cmp);
        depths.dedup_by(|a, b| (*a - *b).abs() < 1e-4);
        assert!(depths[0] > 0.0 && depths[0] < depth, "{look:?} {depths:?}");

        ticks(&mut chooser, None, 40);
        chooser.set_hovering(true);
        ticks(&mut chooser, None, 30);
        assert!(
            chooser.draw_layered(&sheet).1.is_empty(),
            "{look:?} drop note"
        );
        chooser.set_hovering(false);
        ticks(&mut chooser, None, 30);
        assert!(!chooser.draw_layered(&sheet).1.is_empty(), "{look:?} back");
        chooser.reach_add_button();
        ticks(&mut chooser, None, 30);
        assert!(chooser.draw_layered(&sheet).1.is_empty(), "{look:?} button");
    }
}

/// Whether `draw` is a level part of the route's line.
fn purple_bar(draw: &Draw) -> bool {
    matches!(draw, Draw::Fill { rect, color }
        if rect[3] == 7.0 && color[1] < 0.2 && color[2] > 0.7)
}

/// The line is level and as near as the focused stop under it, on the screen under the others, and
/// slopes beside it. It stays one line in either eye: a piece begins before the
/// last one ends.
#[test]
fn the_route_line_follows_its_stops() {
    for (count, presses) in [(2, 0), (5, 0), (5, 1), (5, 2)] {
        let (mut chooser, sheet) = chooser_of(Look::Route, count);
        for _ in 0..presses {
            ticks(&mut chooser, Some(Button::Right), 40);
        }
        let focus = chooser.focused_card();
        let (mono, layers) = chooser.draw_layered(&sheet);
        let slopes: Vec<(f32, f32)> = layers
            .iter()
            .filter(|layer| layer.depth != layer.to)
            .map(|layer| (layer.depth, layer.to))
            .collect();
        assert_eq!(slopes, [(0.0, CARD), (CARD, 0.0)], "{count} at {focus}");
        let near = |at: usize| {
            layers
                .iter()
                .any(|l| l.range.contains(&at) && l.depth == CARD && l.to == CARD)
        };
        let level_near = (0..mono.len()).filter(|&at| purple_bar(&mono[at]) && near(at));
        assert_eq!(level_near.count(), 2, "both halves under the focused stop");
        for left in [true, false] {
            let mut eye = mono.clone();
            shift(&mut eye, &layers, 1.0, 480.0, left);
            let mut bars: Vec<(f32, f32)> = mono
                .iter()
                .zip(&eye)
                .filter(|(draw, _)| purple_bar(draw))
                .map(|(_, eye)| span(eye))
                .collect();
            bars.sort_by(|a, b| a.0.total_cmp(&b.0));
            assert!(bars.len() > count, "{bars:?}");
            // A step's sprite fills what is missing between two bars of one piece, at most 12
            // units, its rounding, and the 2.4 its ends part.
            for pair in bars.windows(2) {
                assert!(
                    pair[1].0 - pair[0].1 < 14.95,
                    "{count} at {focus}: {bars:?}"
                );
            }
            assert!(
                bars[0].0 <= 0.0 && bars[bars.len() - 1].1 >= 480.0,
                "{bars:?}"
            );
            let joints = bars
                .windows(2)
                .filter(|pair| pair[1].0 < pair[0].1 - 1.0)
                .count();
            assert_eq!(joints, count, "{count} at {focus}: {bars:?}");
        }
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

/// The leftmost and rightmost place `draw` puts anything; a text answers with its anchor.
fn span(draw: &Draw) -> (f32, f32) {
    match draw {
        Draw::Fill { rect, .. }
        | Draw::Sprite { rect, .. }
        | Draw::GradientFill { rect, .. }
        | Draw::GradientSprite { rect, .. } => (rect[0], rect[0] + rect[2]),
        // Its box at any angle.
        Draw::RotatedSprite { rect, .. } => {
            let (middle, reach) = (rect[0] + rect[2] / 2.0, rect[2].hypot(rect[3]) / 2.0);
            (middle - reach, middle + reach)
        }
        Draw::Text { x, .. } => (*x, *x),
        Draw::Triangles(triangles) => triangles
            .iter()
            .flatten()
            .fold((f32::MAX, f32::MIN), |(lo, hi), c| {
                (lo.min(c.at[0]), hi.max(c.at[0]))
            }),
        Draw::SolidTriangles { triangles, .. } => triangles
            .iter()
            .flatten()
            .fold((f32::MAX, f32::MIN), |(lo, hi), p| {
                (lo.min(p[0]), hi.max(p[0]))
            }),
        other => panic!("a draw the test cannot measure: {other:?}"),
    }
}

/// Nothing in front of the screen reaches its edges, which would pull it back.
#[test]
fn no_part_in_front_reaches_an_edge_of_the_screen() {
    for look in [Look::Route, Look::Classic, Look::List] {
        for count in [2, 5] {
            let (mut chooser, sheet) = chooser_of(look, count);
            // From the first game to the last, every tick of the way.
            for tick in 0..count * 30 {
                let press = (tick % 30 == 0 && tick / 30 < count - 1).then(|| next(look));
                ticks(&mut chooser, press, 1);
                let (mono, layers) = chooser.draw_layered(&sheet);
                for left in [true, false] {
                    let mut eye = mono.clone();
                    shift(&mut eye, &layers, 1.0, 480.0, left);
                    for layer in &layers {
                        for draw in &eye[layer.range.clone()] {
                            let (from, to) = span(draw);
                            assert!(
                                from >= 0.0 && to <= 480.0,
                                "{look:?} of {count} at tick {tick}: {from}..{to}"
                            );
                        }
                    }
                }
            }
        }
    }
}
