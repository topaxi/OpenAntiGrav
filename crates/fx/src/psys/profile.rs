//! `psys.wesl`'s procedural profile for a renderer with no fragment program: the glow a quad
//! that samples no sprite is shaded with, as a sprite of the sheet
//! ([`Library::place_profile`](super::Library::place_profile)) and the pieces of the quad it is
//! laid on ([`Quad::lay`]). `oag-fx-render`'s `profile_sprite` test holds [`shaded`] against
//! what the shader draws.

use oag_core::math::Vec3;

use super::sprite::{Sprite, in_cell};
use super::{Kept, Quad};

/// The sprite's sides: odd, so that one texel is the bright middle.
const TEXELS: u16 = 31;

/// What the shader multiplies a quad's colour and its alpha by at `[u, v]` of it, `cap` being
/// the share of its length each end takes.
#[must_use]
pub fn shaded([u, v]: [f32; 2], cap: f32) -> [f32; 2] {
    let tip = u.min(1.0 - u);
    let along = ((cap - tip) / cap.max(1e-4)).clamp(0.0, 1.0);
    let across = (v * 2.0 - 1.0).abs();
    let shape = (1.0 - along.hypot(across)).clamp(0.0, 1.0);
    [shape, shape.powf(1.2)]
}

/// The profile whose two ends meet in the middle. Its values are whole steps of four bits,
/// which is what a console's sheet keeps of them.
pub(super) fn sprite() -> Sprite {
    let last = f32::from(TEXELS - 1);
    let rgba: Vec<u8> = (0..TEXELS)
        .flat_map(|y| (0..TEXELS).map(move |x| [x, y].map(|at| f32::from(at) / last)))
        .flat_map(|at| {
            let [colour, alpha] = shaded(at, 0.5).map(|c| (c * 15.0).round() as u8 * 17);
            [colour, colour, colour, alpha]
        })
        .collect();
    Sprite {
        width: TEXELS,
        height: TEXELS,
        rgba: rgba.into(),
        chain: None,
    }
}

/// `rect` from the middle of its first texel to the middle of its last, on a sheet of `side`:
/// where [`sprite`] is 0 at its edge and nothing beside it is filtered in.
pub(super) fn texel_middles([u0, v0, u1, v1]: [f32; 4], side: u32) -> [f32; 4] {
    let half = 0.5 / side as f32;
    [u0 + half, v0 + half, u1 - half, v1 - half]
}

impl Quad {
    /// Whether it samples no sprite, and so is shaded with the profile.
    pub(super) fn is_bare(&self) -> bool {
        self.normal[0] == 0.0
    }

    /// [`Quad::lay`] of a bare quad: the profile's sprite at `cell`, its middle column drawn out
    /// over the body between the two ends.
    #[inline(never)]
    pub(super) fn lay_profile<V: Copy>(
        &self,
        cell: [f32; 4],
        kept: Kept,
        out: &mut Vec<V>,
        vertex: impl Fn(Vec3, [f32; 2]) -> V,
    ) -> u8 {
        if self.lit >= 0.5 {
            let corners: [V; 4] =
                std::array::from_fn(|i| vertex(self.at[i], in_cell(self.uv[i], cell)));
            out.extend_from_slice(&kept.corners().map(|i| corners[i]));
            return 1;
        }
        // `u` runs from corner 0 to 1 and from 2 to 3. A lone triangle's second side is the one
        // that closes it.
        let sides = match kept {
            Kept::Both => [(0, 1), (2, 3)],
            Kept::First => [(0, 1), (2, 1)],
            Kept::Second => [(2, 1), (2, 3)],
        };
        let row = |s: f32, u: f32| {
            sides.map(|(near, far)| {
                let v = self.uv[near][1] + (self.uv[far][1] - self.uv[near][1]) * s;
                vertex(self.at[near].lerp(self.at[far], s), in_cell([u, v], cell))
            })
        };
        let rows = [
            row(0.0, 0.0),
            row(self.lit, 0.5),
            row(1.0 - self.lit, 0.5),
            row(1.0, 1.0),
        ];
        for span in rows.windows(2) {
            let ([p0, p1], [q0, q1]) = (span[0], span[1]);
            out.extend_from_slice(&[p0, p1, q0, p1, q1, q0]);
        }
        3
    }
}

#[cfg(test)]
mod tests;
