//! A vertex blended between two entries of the node table: 2048's skinned banners.
//!
//! [`GpuVertex::xform`](super::GpuVertex) names one slot of the node table, and a vertex of a
//! skinned mesh follows two joints. Such a vertex carries [`BLEND_FLAG`] and both slots with the
//! first one's weight; the matrix it draws through is the weighted sum of the two, which is linear
//! blend skinning exactly. `mesh.wesl`'s `node_of` decodes the same word; [`matrix`] is that
//! function on the CPU.

/// Set on an `xform` word that blends two slots. Below it: the first slot in bits 0-9, the second
/// in bits 10-19, and the first's weight out of 255 in bits 20-27.
pub const BLEND_FLAG: u32 = 1 << 31;

const SLOT_BITS: u32 = 10;
const SLOT_MASK: u32 = (1 << SLOT_BITS) - 1;

/// The `xform` word for a vertex `weight` / 255 on slot `first` and the rest on slot `second`.
/// Slots are `xform` values, `0` for the identity. One slot, or the same one twice, is the plain
/// slot.
#[must_use]
pub fn word(first: u32, second: u32, weight: u8) -> u32 {
    if first == second || weight == u8::MAX {
        return first;
    }
    if weight == 0 {
        return second;
    }
    BLEND_FLAG | first | (second << SLOT_BITS) | (u32::from(weight) << (2 * SLOT_BITS))
}

/// The two slots of an `xform` word and the first's weight, `0..=1`. A plain word is one slot
/// at weight one.
#[must_use]
pub fn split(xform: u32) -> (u32, u32, f32) {
    if xform & BLEND_FLAG == 0 {
        return (xform, xform, 1.0);
    }
    (
        xform & SLOT_MASK,
        (xform >> SLOT_BITS) & SLOT_MASK,
        f32::from(((xform >> (2 * SLOT_BITS)) & 0xff) as u8) / 255.0,
    )
}

/// The slot with the larger weight, for a reader that takes one node per vertex.
#[must_use]
pub fn primary(xform: u32) -> u32 {
    let (first, second, weight) = split(xform);
    if weight >= 0.5 { first } else { second }
}

/// Moves both slots of an `xform` word along by `base` (a merge appending another model's table
/// after `base` slots); a slot of `0` stays. `0`, unmoved, where a slot passes `limit`.
#[must_use]
pub fn rebase(xform: u32, base: u32, limit: u32) -> u32 {
    let (first, second, _) = split(xform);
    let shift = |slot: u32| match slot {
        0 => Some(0),
        slot => Some(slot.saturating_add(base)).filter(|&s| s < limit && s <= SLOT_MASK),
    };
    match (shift(first), shift(second)) {
        (Some(a), Some(b)) if xform & BLEND_FLAG != 0 => {
            (xform & !(SLOT_MASK | (SLOT_MASK << SLOT_BITS))) | a | (b << SLOT_BITS)
        }
        (Some(a), Some(_)) => a,
        _ => 0,
    }
}

/// The matrix a vertex with this `xform` draws through, out of a table whose slot `0` is the
/// identity (`Model::sample_anim_nodes`' output with the identity in front).
#[must_use]
pub fn matrix(xform: u32, table: &[[f32; 16]]) -> [f32; 16] {
    let (first, second, weight) = split(xform);
    let of = |slot: u32| {
        table
            .get(slot as usize)
            .copied()
            .unwrap_or(oag_vex::vex::IDENTITY)
    };
    let (a, b) = (of(first), of(second));
    std::array::from_fn(|k| a[k] * weight + b[k] * (1.0 - weight))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_word_keeps_its_slots_and_weight() {
        let w = word(3, 384, 190);
        assert_eq!(split(w), (3, 384, 190.0 / 255.0));
        assert_eq!(primary(w), 3);
        assert_eq!(primary(word(3, 384, 65)), 384);
    }

    #[test]
    fn one_slot_stays_a_plain_word() {
        assert_eq!(word(7, 7, 128), 7);
        assert_eq!(word(7, 9, 255), 7);
        assert_eq!(word(0, 9, 0), 9);
    }

    #[test]
    fn rebasing_moves_both_slots_and_leaves_the_identity() {
        let w = rebase(word(0, 5, 128), 100, 384);
        assert_eq!(split(w), (0, 105, 128.0 / 255.0));
        assert_eq!(rebase(word(3, 5, 128), 380, 384), 0);
        assert_eq!(rebase(5, 10, 384), 15);
        assert_eq!(rebase(0, 10, 384), 0);
    }
}
