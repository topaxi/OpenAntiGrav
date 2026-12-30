//! What a port's picture is built from, seen by a camera of its own: the race's particles
//! as quads. A port gives the lists its own blends and hands them to its GPU.

pub mod models;

use std::fmt::Debug;

use oag_core::math::{Mat4, Vec3};
use oag_fx::psys::guard::GuardBand;
use oag_fx::psys::{self, Cull, Kept, NearEye, Quad, Sink, ViewCone};

use crate::Race;

/// The camera a picture's quads are built for.
#[derive(Debug, Clone, Copy)]
pub struct Camera {
    pub view: Mat4,
    pub eye: Vec3,
    /// The tangent of half the field of view, across and down.
    pub tan: [f32; 2],
}

impl Camera {
    #[must_use]
    pub fn right(&self) -> Vec3 {
        Vec3::new(self.view.x_axis.x, self.view.y_axis.x, self.view.z_axis.x)
    }

    #[must_use]
    pub fn up(&self) -> Vec3 {
        Vec3::new(self.view.x_axis.y, self.view.y_axis.y, self.view.z_axis.y)
    }

    #[must_use]
    pub fn forward(&self) -> Vec3 {
        -Vec3::new(self.view.x_axis.z, self.view.y_axis.z, self.view.z_axis.z)
    }

    /// What the camera can see.
    #[must_use]
    pub fn cone(&self) -> ViewCone {
        ViewCone::new(self.eye, self.right(), self.up(), self.forward(), self.tan)
    }
}

/// How a port's GPU reads a particle's corner. A particle's vertex on the desktop is a hundred
/// bytes, most of them for its shaders; four of a port's fit where one of those does, in a data
/// cache of 16 KB.
pub trait Corner: Debug {
    type Vertex: Copy + Debug;
    /// A colour as the vertex holds it: one a quad.
    type Paint: Copy;

    fn paint(&self, colour: [f32; 4]) -> Self::Paint;

    fn vertex(&self, at: Vec3, uv: [f32; 2], paint: Self::Paint) -> Self::Vertex;
}

/// One blend's quads as a port draws them, six vertices each.
#[derive(Debug)]
struct Layer<C: Corner> {
    corner: C,
    profile: Option<[f32; 4]>,
    vertices: Vec<C::Vertex>,
    /// How many quads each particle's one became, a bar with two ends three.
    parts: Vec<u8>,
}

impl<C: Corner> Layer<C> {
    fn with_room(corner: C, profile: Option<[f32; 4]>, most: usize) -> Self {
        Self {
            corner,
            profile,
            // Were each a capped bar, so that no race grows it.
            vertices: Vec::with_capacity(most * 18),
            parts: Vec::with_capacity(most),
        }
    }

    fn clear(&mut self) {
        self.vertices.clear();
        self.parts.clear();
    }

    fn list(&self, added: bool) -> List<'_, C::Vertex> {
        List {
            vertices: &self.vertices,
            parts: &self.parts,
            added,
        }
    }
}

impl<C: Corner> Sink for Layer<C> {
    /// A port draws at the tick.
    const MOVES: bool = false;

    fn quads(&self) -> usize {
        self.parts.len()
    }

    fn put(&mut self, quad: &Quad, kept: Kept) {
        let paint = self.corner.paint(quad.colour());
        let corner = &self.corner;
        let parts = quad.lay(kept, self.profile, &mut self.vertices, |at, uv| {
            corner.vertex(at, uv, paint)
        });
        self.parts.push(parts);
    }
}

/// One list of a picture's particles, six vertices a quad, in the order they are drawn.
#[derive(Debug)]
pub struct List<'a, V> {
    vertices: &'a [V],
    parts: &'a [u8],
    /// Added to what is behind it by its alpha, not laid over.
    pub added: bool,
}

impl<'a, V> List<'a, V> {
    /// As far into the list as `room` quads last, which are taken off `room`. A bar that does
    /// not fit whole is left out with everything after it.
    #[must_use]
    pub fn within(&self, room: &mut usize) -> &'a [V] {
        let mut quads = self.vertices.len() / 6;
        if quads > *room {
            quads = 0;
            for &part in self.parts {
                if quads + usize::from(part) > *room {
                    break;
                }
                quads += usize::from(part);
            }
        }
        *room -= quads;
        &self.vertices[..quads * 6]
    }
}

/// A picture's particle quads, kept so their memory is.
#[derive(Debug)]
pub struct Quads<C: Corner> {
    underlay: Layer<C>,
    additive: Layer<C>,
    over: Layer<C>,
}

impl<C: Corner + Copy> Quads<C> {
    /// Room for `most` quads of each of the two lists that fill, off the sheet that has the
    /// glow of the quads without a sprite at `profile` ([`psys::Library::profile_cell`]).
    #[must_use]
    pub fn with_room(corner: C, profile: Option<[f32; 4]>, most: usize) -> Self {
        Self {
            underlay: Layer::with_room(corner, profile, 0),
            additive: Layer::with_room(corner, profile, most),
            over: Layer::with_room(corner, profile, most),
        }
    }

    /// Every particle in sight of `camera`, and the person's wall sparks of `spark`, no list
    /// past `most` quads. `psp_strips` builds strips screen-parallel, as a PSP source's are.
    pub fn lay(
        &mut self,
        race: &Race,
        camera: &Camera,
        spark: Option<&psys::Effect>,
        (most, psp_strips): (usize, bool),
    ) {
        let (right, up, forward) = (camera.right(), camera.up(), camera.forward());
        let cone = camera.cone();
        let guard = psp_strips.then_some(GuardBand {
            eye: camera.eye,
            right,
            up,
            forward,
        });
        let near = Cull {
            guard: None,
            near: Some(NearEye {
                eye: camera.eye,
                forward,
                draw_alpha: 1.0,
            }),
            hidden: &[],
            seen: Some(&cone),
            most: Some(most),
        };
        let guarded = Cull {
            guard: guard.as_ref(),
            ..near
        };
        self.underlay.clear();
        self.additive.clear();
        self.over.clear();
        let stage = race.stage();
        stage.extend_underlay_vertices(&mut self.underlay, right, up, guarded);
        stage.extend_vertices(&mut self.additive, &mut self.over, right, up, guarded);
        if let Some(spark) = spark {
            race.sparks().extend_vertices(
                &mut self.additive,
                &mut self.over,
                spark,
                right,
                up,
                near,
            );
        }
    }

    #[must_use]
    pub fn lists(&self) -> [List<'_, C::Vertex>; 3] {
        [
            self.underlay.list(true),
            self.over.list(false),
            self.additive.list(true),
        ]
    }
}

#[cfg(test)]
mod tests;
