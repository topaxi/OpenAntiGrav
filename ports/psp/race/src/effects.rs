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
use oag_raceplay::weapon_fx::shield::Shell;
use oag_raceplay::{Race, craft_fx};
use psp::sys::{self, GuPrimitive};

use crate::flame::{Mix, Picture, Point, add_as, add_with, colour};
use crate::scene::Weight;
use crate::{disc, gu, view};

/// The sheet's sides: what the effects of a race with weapons take.
pub const SIDE: u32 = 512;
/// The most quads a picture draws, from one display list of a megabyte.
const MOST_QUADS: usize = 1024;
/// The most quads each list is built to, and what the two that fill are sized for when the race
/// loads. A limit of the PSP's memory: unbounded, a rocket worst case grew them past 2,000 quads
/// and 2.2 MB (`ports/psp/README.md`, "Memory"). A race without one stays under it.
const LIST_QUADS: usize = 384;

/// The models a Bomb's and a Plasma's blast and the Repulsor's ring stand as, out of the title's
/// own entries.
pub struct Blasts {
    /// The Repulsor's field model, placed by `Race::repulsor_field_draws`.
    repulsor: Option<disc::Circuit>,
    hemisphere: Option<disc::Circuit>,
    shockwave: Option<disc::Circuit>,
    /// The Plasma's halo and two hemispheres, in the order `Race::plasma_blast_draws` places
    /// them.
    plasma: [Option<disc::Circuit>; 3],
}

impl Blasts {
    /// Empty for a title that names none; a model that does not load is said and not drawn.
    pub fn load(
        archives: &mut oag_assets::Archives,
        title: &oag_title::Title,
        report: &mut Vec<String>,
    ) -> Self {
        let named_entry = title.weapon_models.bomb_blast_pulse;
        let mut named = |entry: Option<&str>| model(archives, entry?, report);
        let hemisphere = named(named_entry.map(|entries| entries.hemisphere));
        let shockwave = named(named_entry.map(|entries| entries.shockwave));
        let plasma = title.weapon_models.plasma_blast_pulse;
        Self {
            repulsor: named(title.weapon_models.repulser_field),
            hemisphere,
            shockwave,
            plasma: [
                named(plasma.map(|entries| entries.halo)),
                named(plasma.map(|entries| entries.hemisphere2)),
                named(plasma.map(|entries| entries.hemisphere1)),
            ],
        }
    }

    /// Each live blast in sight of `cone`, its textures at its own age.
    fn draw(
        &mut self,
        screen: &mut gu::Gpu,
        race: &Race,
        camera: Mat4,
        cone: &ViewCone,
        weight: &mut Weight,
    ) {
        let eye = camera.w_axis.truncate();
        // A model scaled to nothing is one its blast hides.
        let shown = |model: &disc::Circuit, place: Mat4| {
            let stretch = [place.x_axis, place.y_axis, place.z_axis]
                .map(|axis| axis.truncate().length())
                .into_iter()
                .fold(0.0, f32::max);
            stretch > 0.0 && cone.sees(place.w_axis.truncate(), model.reach() * stretch)
        };
        for (place, alpha, age) in race.repulsor_field_draws().into_iter().flatten() {
            if let Some(model) = &mut self.repulsor
                && shown(model, place)
            {
                model.animate(age, disc::EVERYWHERE);
                model.draw_faded(screen, place, alpha, weight);
            }
        }
        for draw in race.plasma_blast_draws(camera).iter().flatten() {
            for ((model, place), tint) in self.plasma.iter_mut().zip(draw.matrices).zip(draw.tints)
            {
                if let Some(model) = model
                    && shown(model, place)
                {
                    model.animate(draw.clock, disc::EVERYWHERE);
                    model.draw_tinted(screen, place, [tint, tint, tint, 1.0], weight);
                }
            }
        }
        for draw in race.bomb_blast_draws_seen_from(eye).iter().flatten() {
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

/// The shells a fired Shield raises: one model a team, and the sphere seen from the cockpit.
pub struct Shields {
    models: Vec<disc::Circuit>,
    /// Each grid slot's model.
    slots: Vec<Option<usize>>,
    cockpit: Option<disc::Circuit>,
}

impl Shields {
    /// The shells of `teams`, one a grid slot, from the names the desktop asks for
    /// (`team_model` is the player's own hull file); what does not load is said and not drawn.
    pub fn load(
        archives: &mut oag_assets::Archives,
        title: &oag_title::Title,
        teams: &[String],
        team_model: Option<&str>,
        report: &mut Vec<String>,
    ) -> Self {
        let platform = archives.layout.platform;
        let mut models = Vec::new();
        let mut loaded: Vec<(&str, Option<usize>)> = Vec::new();
        let slots = teams
            .iter()
            .map(|team| {
                if let Some((_, at)) = loaded.iter().find(|(named, _)| named == team) {
                    return *at;
                }
                let dir = title.race.ships_for(team).dir;
                let names = oag_pulse::race::shield_entry_names(dir, team, platform, team_model);
                let at = names
                    .iter()
                    .find_map(|name| model(archives, name, report))
                    .map(|model| {
                        models.push(model);
                        models.len() - 1
                    });
                loaded.push((team, at));
                at
            })
            .collect();
        let cockpit = title
            .weapon_models
            .cockpit_shield
            .unwrap_or(oag_pulse::race::COCKPIT_SHIELD);
        Self {
            models,
            slots,
            cockpit: model(archives, cockpit, report),
        }
    }

    /// The shell of every craft that wears one (`Race::shield_worn`) and is in sight.
    fn draw(&mut self, screen: &mut gu::Gpu, race: &Race, cone: &ViewCone, weight: &mut Weight) {
        let world = &race.core.sim.world;
        let seconds = world.tick as f32 * n3ds_drive::TICK_SECONDS as f32;
        for slot in 0..usize::from(world.ship_count) {
            let Some(worn) = race.shield_worn(slot) else {
                continue;
            };
            let shield = race.shield_of(slot);
            let (model, scale, colour) = match worn {
                Shell::Hull => (
                    self.slots
                        .get(slot)
                        .copied()
                        .flatten()
                        .and_then(|at| self.models.get_mut(at)),
                    shield.scale(),
                    shield.shell_colour(),
                ),
                Shell::Cockpit => (
                    self.cockpit.as_mut(),
                    shield.cockpit_scale(),
                    shield.colour(),
                ),
            };
            let Some(model) = model else {
                continue;
            };
            let place = view::model(&world.ships[slot].physics);
            if !cone.sees(place.w_axis.truncate(), model.reach() * scale) {
                continue;
            }
            model.animate(seconds, disc::EVERYWHERE);
            let place = place * Mat4::from_scale(Vec3::splat(scale));
            model.draw_tinted(screen, place, colour, weight);
        }
    }
}

/// The model at `entry`, or `None` with why in `report`.
fn model(
    archives: &mut oag_assets::Archives,
    entry: &str,
    report: &mut Vec<String>,
) -> Option<disc::Circuit> {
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
}

pub struct Effects {
    /// First, so it is dropped before what the GE reads.
    _waits: gu::Waits,
    sheet: Picture,
    blasts: Option<Blasts>,
    shields: Option<Shields>,
    /// The collision spark, drawn from the race's own pool.
    spark: Option<Arc<psys::Effect>>,
    /// The LeachBeam ribbon's texture, `None` where it did not load.
    beam: Option<Picture>,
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
    pub fn new(
        art: &craft_fx::SparkArt,
        blasts: Option<Blasts>,
        shields: Option<Shields>,
    ) -> Option<Self> {
        let pixels = art.library.sheet().pixels()?;
        Some(Self {
            _waits: gu::Waits,
            blasts,
            shields,
            sheet: Picture::of_4444(SIDE, height(&art.library), pixels),
            spark: art.spark.clone(),
            beam: None,
            psp_strips: art.psp_strips,
            underlay: Vec::new(),
            additive: Vec::with_capacity(LIST_QUADS * 6),
            over: Vec::with_capacity(LIST_QUADS * 6),
        })
    }

    /// The LeachBeam ribbon's texture, drawn once it is here.
    pub fn set_beam(&mut self, texture: oag_fx::exhaust::FlareTexture) {
        self.beam = Some(Picture::of(texture.width, texture.height, &texture.rgba));
    }

    /// The LeachBeams' ribbons as one triangle strip, added to what is drawn
    /// (`LeachBeam_SubmitStrip`'s own blend).
    fn draw_beam(&self, race: &Race, right: Vec3, up: Vec3, weight: &mut Weight) {
        let Some(picture) = &self.beam else {
            return;
        };
        let ribbon = race.leach_ribbon_vertices(right, up);
        if ribbon.is_empty() {
            return;
        }
        weight.draws += 1;
        weight.vertices += ribbon.len() as u32;
        // SAFETY: inside the frame; the block holds every vertex.
        unsafe {
            picture.bind();
            add_as(
                GuPrimitive::TriangleStrip,
                Mix::Add,
                ribbon.len(),
                |block| {
                    for (i, vertex) in ribbon.iter().enumerate() {
                        block.add(i).write(Point {
                            uv: vertex.texcoord,
                            colour: colour(vertex.colour),
                            at: vertex.position,
                        });
                    }
                },
            );
        }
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
            let world = Mat4::from_cols(
                right.extend(0.0),
                up.extend(0.0),
                (-forward).extend(0.0),
                camera.eye.extend(1.0),
            );
            blasts.draw(screen, race, world, &cone, weight);
        }
        if let Some(shields) = &mut self.shields {
            shields.draw(screen, race, &cone, weight);
        }
        let from = crate::micros();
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
            most: Some(LIST_QUADS),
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
        weight.fx_build += crate::micros().wrapping_sub(from);
        weight.fx_live = race.stage().alive_count() as u32;
        let from = crate::micros();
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
        self.draw_beam(race, right, up, weight);
        weight.fx_submit += crate::micros().wrapping_sub(from);
        weight.fx_quads += (MOST_QUADS - room) as u32;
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
            // A billboard's corners share one colour, so it is packed once, not six times.
            let mut last = ([0.0; 4], colour([0.0; 4]));
            let mut write = |quad: &[GpuVertex]| {
                for vertex in quad {
                    if vertex.colour != last.0 {
                        last = (vertex.colour, colour(vertex.colour));
                    }
                    at.write(Point {
                        uv: vertex.texcoord,
                        colour: last.1,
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
