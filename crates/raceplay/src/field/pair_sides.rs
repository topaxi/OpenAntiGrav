//! One pair of the world's craft through the pair resolver, each with its own hull and its file's
//! `immovability`.

use oag_gameplay::Ship;
use oag_physics::laws::Laws;
use oag_physics::pair::{PairContact, Side, resolve_by};

/// Resolves slots `a < b` against each other under `laws`.
pub(super) fn resolve(laws: &Laws, ships: &mut [Ship], a: usize, b: usize) -> Option<PairContact> {
    let (first, second) = ships.split_at_mut(b);
    let (ship_a, ship_b) = (&mut first[a], &mut second[0]);
    let (size_a, size_b) = (ship_a.handling.dimensions, ship_b.handling.dimensions);
    resolve_by(
        laws,
        Side {
            ship: &mut ship_a.physics,
            size: &size_a,
            immovability: ship_a.handling.immovability,
        },
        Side {
            ship: &mut ship_b.physics,
            size: &size_b,
            immovability: ship_b.handling.immovability,
        },
    )
}
