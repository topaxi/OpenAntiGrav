//! Where Omega's three `Campaign Selection` cards stand (2048, HD, Fury).
//!
//! The screen's setup writes these over the widgets' own `x y z` and `RotY`
//! (`docs/ghidra/functions/ps4-omega-eu/campaign-selection.md`).

use oag_title::campaign::{CardPlace, SelectionCards};

const fn place(x: f32, z: f32, yaw: f32) -> CardPlace {
    CardPlace {
        position: [x, -0.675, z],
        yaw,
    }
}

/// The zoom is chosen, not measured: 1 over the 90 % safe area puts the chosen card's height
/// where the original's frame has it (717 of 1080 rows), and a further 1.0327 across puts all six
/// upright edges of its three cards there.
///
/// The counters' moves are **ours**. The screen authors the medal counters for cards standing
/// elsewhere: Fury's 57 units left of the marks printed on its card, both of them on the marks'
/// top line. They sit in the marks here as HD/Fury's do.
pub const SELECTION_CARDS: SelectionCards = SelectionCards {
    places: &[
        &[
            place(-0.6, -2.0, 0.0),
            place(0.55, -3.15, -1.3),
            place(0.95, -2.5, -1.3),
        ],
        &[
            place(-1.0, -2.5, 1.3),
            place(0.0, -2.0, 0.0),
            place(0.95, -2.5, -1.3),
        ],
        &[
            place(-1.0, -2.5, 1.3),
            place(-0.55, -3.15, 1.3),
            place(0.65, -2.0, 0.0),
        ],
    ],
    zoom: [1.0327 / 0.9, 1.0 / 0.9],
    counters: &[[0.0, 0.0], [7.0, -12.0], [57.0, -12.0]],
};
