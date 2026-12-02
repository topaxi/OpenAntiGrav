use super::*;
use crate::preview::ship_model::control::CraftInput;

const FIT: oag_title::ShipFit = oag_hd::frontend::SHIP_FIT;
const BOX: [f32; 2] = [-3.8, 3.8];

/// A player turning, one 60 Hz step apart.
fn pair() -> (ShipPlayer, ShipPlayer) {
    let mut player = ShipPlayer::open(Some(&FIT), Some(oag_hd::frontend::SHIP_CONTROL));
    let held = CraftInput {
        right: (1.0, 0.0),
        ..CraftInput::default()
    };
    let mut before = player;
    for _ in 0..30 {
        before = player;
        player.tick(Some((&FIT, 16.0 / 9.0, BOX)), &held, 1.0 / 60.0);
    }
    (before, player)
}

fn blend_of(before: ShipPlayer, selection: usize, alpha: f32) -> StepBlend {
    let mut blend = StepBlend::default();
    blend.stepped(
        selection,
        1.0 / 60.0,
        (None, Turntable::default()),
        Turntable::default(),
    );
    blend.stepped(
        selection,
        1.0 / 60.0,
        (Some(before), Turntable::default()),
        Turntable::default(),
    );
    blend.alpha = alpha;
    blend
}

/// The turn a draw shows between two steps lies strictly between the two steps' turns, and is
/// the current step's at alpha 1: what the picker's draw reads.
#[test]
fn the_picker_draws_its_craft_between_the_last_two_steps() {
    let (before, now) = pair();
    let (then, here) = (before.craft().turn[1], now.craft().turn[1]);
    assert!((here - then).abs() > 1e-4);
    let (low, high) = (then.min(here), then.max(here));
    for alpha in [0.25, 0.5, 0.75] {
        let (craft, framing) = blend_of(before, 3, alpha).craft(Some(&now));
        assert!(
            craft.turn[1] > low && craft.turn[1] < high,
            "alpha {alpha}: {} outside {low}..{high}",
            craft.turn[1]
        );
        assert!(framing.is_some());
    }
    let (craft, framing) = blend_of(before, 3, 1.0).craft(Some(&now));
    assert_eq!((craft, framing), (now.craft(), now.framing()));
}

/// A step to another selection is drawn as it stands, not blended from the last model's pose.
#[test]
fn a_selection_change_snaps_the_craft_and_the_clock() {
    let (before, now) = pair();
    let mut blend = blend_of(before, 3, 0.5);
    blend.stepped(
        4,
        1.0 / 60.0,
        (Some(before), Turntable::default()),
        Turntable::default(),
    );
    blend.alpha = 0.5;
    assert_eq!(blend.craft(Some(&now)), (now.craft(), now.framing()));
    blend.alpha = 0.5;
    assert!((blend.seconds(1.0) - (1.0 - 0.5 / 60.0)).abs() < 1e-6);
}

/// A craft with no step yet, and a draw with no blend, are the player as it stands.
#[test]
fn nothing_is_blended_before_a_step() {
    let (_, now) = pair();
    let blend = StepBlend::default();
    assert_eq!(blend.craft(Some(&now)), (now.craft(), now.framing()));
    assert_eq!(blend.seconds(2.0), 2.0);
}
