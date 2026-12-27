//! What a port's picture is built from, seen by a camera of its own: the race's particles
//! as quads. A port gives the lists its own blends and hands them to its GPU.

pub mod models;

use oag_core::math::{Mat4, Vec3};
use oag_fx::psys::guard::GuardBand;
use oag_fx::psys::{self, Cull, NearEye, ViewCone};
use oag_mesh::mesh::GpuVertex;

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

/// One list of a picture's particles, six vertices a quad, in the order they are drawn.
#[derive(Debug)]
pub struct List<'a> {
    pub vertices: &'a [GpuVertex],
    /// Added to what is behind it by its alpha, not laid over.
    pub added: bool,
}

/// A picture's particle quads, kept so their memory is.
#[derive(Debug, Default)]
pub struct Quads {
    underlay: Vec<GpuVertex>,
    additive: Vec<GpuVertex>,
    over: Vec<GpuVertex>,
}

impl Quads {
    /// Room for `most` quads of each of the two lists that fill.
    #[must_use]
    pub fn with_room(most: usize) -> Self {
        Self {
            underlay: Vec::new(),
            additive: Vec::with_capacity(most * 6),
            over: Vec::with_capacity(most * 6),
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
    pub fn lists(&self) -> [List<'_>; 3] {
        [
            List {
                vertices: &self.underlay,
                added: true,
            },
            List {
                vertices: &self.over,
                added: false,
            },
            List {
                vertices: &self.additive,
                added: true,
            },
        ]
    }
}

/// How many quads a GPU is handed for one of the race's: a capped bar is its three.
fn quads_of(quad: &[GpuVertex]) -> usize {
    if psys::streak::is_capped(quad) { 3 } else { 1 }
}

/// As far into `list` as `room` quads last, which are taken off `room`: the vertices to
/// draw, each capped bar still to be unfolded ([`psys::streak::unfold_capped`]), and the
/// quads they make.
#[must_use]
pub fn within<'a>(list: &'a [GpuVertex], room: &mut usize) -> (&'a [GpuVertex], usize) {
    let mut quads = 0;
    let mut taken = 0;
    for quad in list.as_chunks::<6>().0 {
        let needs = quads_of(quad);
        if needs > *room {
            break;
        }
        *room -= needs;
        quads += needs;
        taken += 6;
    }
    (&list[..taken], quads)
}
