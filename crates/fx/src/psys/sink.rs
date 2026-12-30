//! Where the builder puts a particle's quad.
//!
//! The laws that shape a quad end in one [`Quad`], four corners and what they share. A [`Sink`]
//! makes of it what its renderer reads: the desktop's list six [`GpuVertex`], a port's list a
//! small vertex of its own, with a capped bar already in the pieces a GPU without a fragment
//! program needs ([`Quad::lay`]).

use oag_core::math::Vec3;
use oag_mesh::mesh::GpuVertex;

use super::between_ticks::set_shift;
use super::sprite;

/// `psys.wesl`'s `normal.x` for a class-7 bar: sample the sheet, and fold
/// the along-coordinate into the capped `v`.
pub(super) const CAPPED: f32 = 2.0;

/// One particle's quad. The corners are in strip order, so its triangles are `0 1 2` and `1 3 2`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Quad {
    pub(super) at: [Vec3; 4],
    pub(super) uv: [[f32; 2]; 4],
    /// The corners share one colour.
    pub(super) colour: [f32; 4],
    /// What `psys.wesl` shades it by: `[0, 0, 1]` its own profile, `[1, 0, 0]` the sheet,
    /// [`CAPPED`] and the cell's first and last `v` a capped bar.
    pub(super) normal: [f32; 3],
    /// A profile's or a capped bar's share of the length that is cap.
    pub(super) lit: f32,
    /// Each corner's move this tick ([`super::between_ticks`]), zero for a sink without
    /// [`Sink::MOVES`].
    pub(super) shift: [Vec3; 4],
}

/// Which of a quad's two triangles are drawn. The other is collapsed onto a corner of it, so
/// every quad keeps six vertices.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kept {
    Both,
    First,
    Second,
}

impl Kept {
    /// The corner of each of a quad's six vertices.
    pub(super) const fn corners(self) -> [usize; 6] {
        match self {
            Self::Both => [0, 1, 2, 1, 3, 2],
            Self::First => [0, 1, 2, 0, 0, 0],
            Self::Second => [1, 1, 1, 1, 3, 2],
        }
    }
}

/// A list of one blend's quads.
pub trait Sink {
    /// Whether it is drawn between ticks too, and so needs each corner's move.
    const MOVES: bool;

    /// How many quads it was given.
    fn quads(&self) -> usize;

    fn put(&mut self, quad: &Quad, kept: Kept);
}

impl Sink for Vec<GpuVertex> {
    const MOVES: bool = true;

    fn quads(&self) -> usize {
        self.len() / 6
    }

    #[inline]
    fn put(&mut self, quad: &Quad, kept: Kept) {
        self.extend_from_slice(&quad.triangles(kept));
    }
}

impl Quad {
    /// Puts its texture coordinates in `cell` of the sheet, which it then samples.
    pub(super) fn map_to_cell(&mut self, cell: [f32; 4]) {
        for uv in &mut self.uv {
            *uv = sprite::in_cell(*uv, cell);
        }
        self.normal = [1.0, 0.0, 0.0];
    }

    /// Its two triangles as the desktop's shader reads them.
    #[inline]
    pub(super) fn triangles(&self, kept: Kept) -> [GpuVertex; 6] {
        let corner = |i: usize| {
            let mut vertex = GpuVertex {
                position: self.at[i].to_array(),
                normal: self.normal,
                colour: self.colour,
                texcoord: self.uv[i],
                lit: self.lit,
                ..bytemuck::Zeroable::zeroed()
            };
            set_shift(&mut vertex, self.shift[i]);
            vertex
        };
        let [a, b, c, d] = [corner(0), corner(1), corner(2), corner(3)];
        match kept {
            Kept::Both => [a, b, c, b, d, c],
            Kept::First => [a, b, c, a, a, a],
            Kept::Second => [b, b, b, b, d, c],
        }
    }

    #[must_use]
    pub fn colour(&self) -> [f32; 4] {
        self.colour
    }

    /// Appends its triangles for a renderer with no fragment program, `vertex` making one of a
    /// position and a final texture coordinate, and says how many quads they are: a class-7 bar
    /// is cut into the three its folded `v` is linear on, one that samples no sprite into the
    /// pieces of the profile's sprite at `profile`, any other quad stays one. A quad that needs
    /// the profile where there is none is not laid: its coordinates are of no cell, and would
    /// show the whole sheet.
    pub fn lay<V: Copy>(
        &self,
        kept: Kept,
        profile: Option<[f32; 4]>,
        out: &mut Vec<V>,
        vertex: impl Fn(Vec3, [f32; 2]) -> V,
    ) -> u8 {
        if self.is_bare() {
            return profile.map_or(0, |cell| self.lay_profile(cell, kept, out, vertex));
        }
        let order = kept.corners();
        if self.normal[0] != CAPPED {
            let corner = |i: usize| vertex(self.at[i], self.uv[i]);
            let corners = [corner(0), corner(1), corner(2), corner(3)];
            out.extend_from_slice(&order.map(|i| corners[i]));
            return 1;
        }
        let [_, v0, v1] = self.normal;
        let (share, middle) = (self.lit.min(0.5), (v0 + v1) * 0.5);
        // The sides run from corner 0 to 2 and from 1 to 3, by what a dropped triangle left.
        let sides = [(order[0], order[2]), (order[1], order[4])];
        let row = |s: f32, v: f32| {
            sides.map(|(near, far)| {
                vertex(self.at[near].lerp(self.at[far], s), [self.uv[near][0], v])
            })
        };
        let rows = [
            row(0.0, v0),
            row(share, middle),
            row(1.0 - share, middle),
            row(1.0, v1),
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
