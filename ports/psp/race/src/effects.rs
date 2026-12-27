//! Every particle a race throws: the race's own `oag_fx` state (`Race::stage`, the wall
//! sparks), built into quads each picture and handed to the GE from the effects' own sheet,
//! which a console loads at a size the GE binds (`craft_fx::console_art`).

use alloc::string::{String, ToString};
use alloc::vec::Vec;
use std::sync::Arc;

use glam::{Mat4, Vec3};
use oag_fx::psys::guard::GuardBand;
use oag_fx::psys::{self, Cull, NearEye, ViewCone};
use oag_mesh::mesh::GpuVertex;
use oag_raceplay::{Race, craft_fx};
use psp::sys;

use crate::flame::{Mix, Picture, Point, add_with, colour};
use crate::scene::Weight;
use crate::{disc, gu};

/// The sheet's sides: what the effects of a race with weapons take.
pub const SIDE: u32 = 512;
/// The most quads a picture draws, from one display list of a megabyte.
const MOST_QUADS: usize = 1024;
/// The quads each list is sized for when the race loads.
const RESERVED: usize = 384;
/// The same for the list drawn over, which fewer effects fill.
const RESERVED_OVER: usize = 128;

/// The two models a Bomb's blast stands as, out of the title's own entries.
pub struct Blasts {
    hemisphere: Option<disc::Circuit>,
    shockwave: Option<disc::Circuit>,
}

impl Blasts {
    /// Empty for a title that names none; a model that does not load is said and not drawn.
    pub fn load(
        archives: &mut oag_assets::Archives,
        title: &oag_title::Title,
        report: &mut Vec<String>,
    ) -> Self {
        let named = title.weapon_models.bomb_blast_pulse;
        let mut model = |entry: Option<&str>| {
            let entry = entry?;
            let loaded = archives
                .read_name(entry)
                .map_err(|error| error.to_string())
                .and_then(|data| disc::Circuit::from_vex(&data, false));
            match loaded {
                Ok(model) => Some(model),
                Err(error) => {
                    report.push(alloc::format!("{entry}: {error}: not drawn"));
                    None
                }
            }
        };
        Self {
            hemisphere: model(named.map(|named| named.hemisphere)),
            shockwave: model(named.map(|named| named.shockwave)),
        }
    }

    /// Each live blast in sight of `cone`, its textures at its own age.
    fn draw(
        &mut self,
        screen: &mut gu::Gpu,
        race: &Race,
        eye: Vec3,
        cone: &ViewCone,
        weight: &mut Weight,
    ) {
        for draw in race.bomb_blast_draws_seen_from(eye).iter().flatten() {
            let shown = |model: &disc::Circuit, place: Mat4| {
                let stretch = [place.x_axis, place.y_axis, place.z_axis]
                    .map(|axis| axis.truncate().length())
                    .into_iter()
                    .fold(0.0, f32::max);
                cone.sees(place.w_axis.truncate(), model.reach() * stretch)
            };
            if draw.hemisphere_visible
                && let Some(model) = &mut self.hemisphere
                && shown(model, draw.hemisphere_matrix)
            {
                model.animate(draw.age, disc::EVERYWHERE);
                model.draw_moving_at(screen, draw.hemisphere_matrix, weight);
            }
            if draw.shockwave_visible
                && let Some(model) = &mut self.shockwave
                && shown(model, draw.shockwave_matrix)
            {
                model.animate(draw.age, disc::EVERYWHERE);
                model.draw_faded(screen, draw.shockwave_matrix, draw.shockwave_alpha, weight);
            }
        }
    }
}

pub struct Effects {
    /// First, so it is dropped before what the GE reads.
    _waits: gu::Waits,
    sheet: Picture,
    blasts: Option<Blasts>,
    /// The collision spark, drawn from the race's own pool.
    spark: Option<Arc<psys::Effect>>,
    psp_strips: bool,
    underlay: Vec<GpuVertex>,
    additive: Vec<GpuVertex>,
    over: Vec<GpuVertex>,
}

/// The camera a picture's quads are built for.
pub struct Camera {
    pub view: Mat4,
    pub eye: Vec3,
    /// The tangent of half the field of view, across and down.
    pub tan: [f32; 2],
}

/// The rows the GE is given: the placed ones, as a power of two.
fn height(library: &oag_fx::psys::Library) -> u32 {
    library.sheet().rows().next_power_of_two()
}

impl Effects {
    /// `art`'s sheet in the GE's memory, or `None` where the library placed nothing.
    pub fn new(art: &craft_fx::SparkArt, blasts: Option<Blasts>) -> Option<Self> {
        let pixels = art.library.sheet().pixels()?;
        Some(Self {
            _waits: gu::Waits,
            blasts,
            sheet: Picture::of_4444(SIDE, height(&art.library), pixels),
            spark: art.spark.clone(),
            psp_strips: art.psp_strips,
            underlay: Vec::new(),
            additive: Vec::with_capacity(RESERVED * 6),
            over: Vec::with_capacity(RESERVED_OVER * 6),
        })
    }

    /// Everything playing, seen by `camera`. Call after what writes depth.
    #[inline(never)]
    pub fn draw(
        &mut self,
        screen: &mut gu::Gpu,
        race: &Race,
        camera: &Camera,
        weight: &mut Weight,
    ) {
        let view = &camera.view;
        let right = Vec3::new(view.x_axis.x, view.y_axis.x, view.z_axis.x);
        let up = Vec3::new(view.x_axis.y, view.y_axis.y, view.z_axis.y);
        let forward = -Vec3::new(view.x_axis.z, view.y_axis.z, view.z_axis.z);
        let cone = ViewCone::new(camera.eye, right, up, forward, camera.tan);
        if let Some(blasts) = &mut self.blasts {
            blasts.draw(screen, race, camera.eye, &cone, weight);
        }
        let guard = self.psp_strips.then_some(GuardBand {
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
        if let Some(spark) = &self.spark {
            race.sparks().extend_vertices(
                &mut self.additive,
                &mut self.over,
                spark,
                right,
                up,
                near,
            );
        }
        let mut room = MOST_QUADS;
        for (list, mix) in [
            (&self.underlay, Mix::Add),
            (&self.over, Mix::Over),
            (&self.additive, Mix::Add),
        ] {
            if list.is_empty() {
                continue;
            }
            // SAFETY: inside the frame.
            unsafe {
                self.sheet.bind();
                // The points' coordinates are of the sheet's side, down as across.
                sys::sceGuTexScale(1.0, SIDE as f32 / self.sheet.height() as f32);
                submit(list, mix, &mut room, weight);
            }
        }
    }
}

/// How many quads the GE is handed for one of the race's.
fn quads_of(quad: &[GpuVertex]) -> usize {
    if psys::streak::is_capped(quad) { 3 } else { 1 }
}

/// One list of quads, a capped bar split into its three, as far as `room`
/// lasts.
///
/// # Safety
///
/// Inside a frame, with the sheet bound.
unsafe fn submit(list: &[GpuVertex], mix: Mix, room: &mut usize, weight: &mut Weight) {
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
    if quads == 0 {
        return;
    }
    weight.draws += 1;
    weight.vertices += quads as u32 * 6;
    // SAFETY: the caller's; every one of the `quads * 6` points is written below.
    unsafe {
        add_with(mix, quads * 6, |block| {
            let mut at = block;
            let mut write = |quad: &[GpuVertex]| {
                for vertex in quad {
                    at.write(Point {
                        uv: vertex.texcoord,
                        colour: colour(vertex.colour),
                        at: vertex.position,
                    });
                    at = at.add(1);
                }
            };
            for quad in list[..taken].as_chunks::<6>().0 {
                match psys::streak::unfold_capped(quad) {
                    Some(three) => write(&three),
                    None => write(quad),
                }
            }
        });
    }
}
