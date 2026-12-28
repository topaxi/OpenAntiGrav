//! Every particle a race throws: the race's own `oag_fx` state (`Race::stage`, the wall
//! sparks), built into quads each picture and handed to the GE from the effects' own sheet,
//! which a console loads at a size the GE binds (`craft_fx::console_art`).

use alloc::string::{String, ToString};
use alloc::vec::Vec;
use std::sync::Arc;

use glam::{Mat4, Vec3};
use n3ds_drive::fx::{effect_entry, shield_entries};
use oag_fx::psys::{self, ViewCone};
use oag_mesh::mesh::GpuVertex;
use oag_raceplay::port_arming::EffectModel;
use oag_raceplay::weapon_fx::placed::models::{self, Which};
use oag_raceplay::weapon_fx::placed::{self, Camera, Quads};
use oag_raceplay::{Race, cannon_quads, craft_fx};
use psp::sys::{self, GuPrimitive, GuTexWrapMode};

use crate::flame::{Mix, Picture, Point, add_as, add_with, colour};
use crate::scene::Weight;
use crate::{disc, gu};

/// The sheet's sides: what the effects of a race with weapons take.
pub const SIDE: u32 = 512;
/// The most quads a picture draws, from one display list of a megabyte.
const MOST_QUADS: usize = 1024;
/// The most quads each list is built to, and what the two that fill are sized for when the race
/// loads. A limit of the PSP's memory: unbounded, a rocket worst case grew them past 2,000 quads
/// and 2.2 MB (`ports/psp/README.md`, "Memory"). A race without one stays under it.
const LIST_QUADS: usize = 384;

/// The models the blasts, the Repulsor's ring and the cockpit's shield stand as
/// ([`EffectModel`]), out of the title's own entries.
pub struct Blasts {
    models: [Option<disc::Circuit>; EffectModel::ALL.len()],
}

impl Blasts {
    /// Empty for a title that names none; a model that does not load is said and not drawn.
    pub fn load(
        archives: &mut oag_assets::Archives,
        title: &oag_title::Title,
        report: &mut Vec<String>,
    ) -> Self {
        Self {
            models: EffectModel::ALL
                .map(|model| load_model(archives, effect_entry(model, title)?, report)),
        }
    }
}

/// The shells a fired Shield raises: one model a team, and the sphere seen from the cockpit.
pub struct Shields {
    models: Vec<disc::Circuit>,
    /// Each grid slot's model.
    slots: Vec<Option<usize>>,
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
                let names = shield_entries(title, platform, team, team_model);
                let at = names
                    .iter()
                    .find_map(|name| load_model(archives, name, report))
                    .map(|model| {
                        models.push(model);
                        models.len() - 1
                    });
                loaded.push((team, at));
                at
            })
            .collect();
        Self { models, slots }
    }

    fn of(&mut self, slot: usize) -> Option<&mut disc::Circuit> {
        let at = self.slots.get(slot).copied().flatten()?;
        self.models.get_mut(at)
    }
}

/// Every model of the race's blasts and shields in sight of `cone`, its textures at its own
/// clock.
fn draw_models(
    mut blasts: Option<&mut Blasts>,
    mut shields: Option<&mut Shields>,
    screen: &mut gu::Gpu,
    race: &Race,
    camera: Mat4,
    cone: &ViewCone,
    weight: &mut Weight,
) {
    for stood in models::standing(race, camera) {
        let model = match stood.which {
            Which::Effect(model) => blasts
                .as_deref_mut()
                .and_then(|blasts| blasts.models[model as usize].as_mut()),
            Which::Shell(slot) => shields.as_deref_mut().and_then(|shields| shields.of(slot)),
        };
        let Some(model) = model else {
            continue;
        };
        let reach = model.reach() * models::stretch(stood.place);
        if !cone.sees(stood.place.w_axis.truncate(), reach) {
            continue;
        }
        model.animate(stood.clock, disc::EVERYWHERE);
        match stood.colour {
            Some(colour) => model.draw_tinted(screen, stood.place, colour, weight),
            None => model.draw_moving_at(screen, stood.place, weight),
        }
    }
}

/// The model at `entry`, or `None` with why in `report`.
fn load_model(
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
    quads: Quads,
    /// The Cannon's bolt and muzzle flash textures, and the quads of this picture's rounds.
    cannon: [Option<Picture>; 2],
    rounds: [Vec<GpuVertex>; 2],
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
            quads: Quads::with_room(LIST_QUADS),
            cannon: [None, None],
            rounds: [Vec::new(), Vec::new()],
        })
    }

    /// The LeachBeam ribbon's texture, drawn once it is here.
    pub fn set_beam(&mut self, texture: oag_fx::exhaust::FlareTexture) {
        self.beam = Some(Picture::of(texture.width, texture.height, &texture.rgba));
    }

    /// The Cannon's rounds drawn once their textures are here.
    pub fn set_cannon(&mut self, textures: [Option<oag_fx::exhaust::FlareTexture>; 2]) {
        self.cannon = textures.map(|t| t.map(|t| Picture::of(t.width, t.height, &t.rgba)));
    }

    /// Each Cannon round's bolt streak, then the muzzle flashes, added to what is drawn.
    fn draw_cannon(&mut self, race: &Race, camera: &Camera, weight: &mut Weight) {
        let [bolt, flash] = &mut self.rounds;
        bolt.clear();
        flash.clear();
        let sees = cannon_quads::in_view(camera.cone());
        race.port_cannon_quads(camera.right(), camera.up(), sees, bolt, flash);
        for (picture, list) in self.cannon.iter().zip(&self.rounds) {
            let Some(picture) = picture else {
                continue;
            };
            if list.is_empty() {
                continue;
            }
            weight.draws += 1;
            weight.vertices += list.len() as u32;
            // SAFETY: inside the frame; the block holds every vertex.
            unsafe {
                picture.bind();
                // The quads' coordinates run to the texture's edges.
                sys::sceGuTexWrap(GuTexWrapMode::Clamp, GuTexWrapMode::Clamp);
                add_with(Mix::Add, list.len(), |block| {
                    for (i, vertex) in list.iter().enumerate() {
                        block.add(i).write(Point {
                            uv: vertex.texcoord,
                            colour: colour(vertex.colour),
                            at: vertex.position,
                        });
                    }
                });
            }
        }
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
        let (right, up, forward) = (camera.right(), camera.up(), camera.forward());
        let cone = camera.cone();
        let world = Mat4::from_cols(
            right.extend(0.0),
            up.extend(0.0),
            (-forward).extend(0.0),
            camera.eye.extend(1.0),
        );
        draw_models(
            self.blasts.as_mut(),
            self.shields.as_mut(),
            screen,
            race,
            world,
            &cone,
            weight,
        );
        let from = crate::micros();
        self.quads.lay(
            race,
            camera,
            self.spark.as_deref(),
            (LIST_QUADS, self.psp_strips),
        );
        weight.fx_build += crate::micros().wrapping_sub(from);
        weight.fx_live = race.stage().alive_count() as u32;
        let from = crate::micros();
        let mut room = MOST_QUADS;
        for list in self.quads.lists() {
            if list.vertices.is_empty() {
                continue;
            }
            let mix = if list.added { Mix::Add } else { Mix::Over };
            // SAFETY: inside the frame.
            unsafe {
                self.sheet.bind();
                // The points' coordinates are of the sheet's side, down as across.
                sys::sceGuTexScale(1.0, SIDE as f32 / self.sheet.height() as f32);
                submit(list.vertices, mix, &mut room, weight);
            }
        }
        self.draw_beam(race, right, up, weight);
        self.draw_cannon(race, camera, weight);
        weight.fx_submit += crate::micros().wrapping_sub(from);
        weight.fx_quads += (MOST_QUADS - room) as u32;
    }
}

/// One list of quads, a capped bar split into its three, as far as `room`
/// lasts.
///
/// # Safety
///
/// Inside a frame, with the sheet bound.
unsafe fn submit(list: &[GpuVertex], mix: Mix, room: &mut usize, weight: &mut Weight) {
    let (list, quads) = placed::within(list, room);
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
            for quad in list.as_chunks::<6>().0 {
                match psys::streak::unfold_capped(quad) {
                    Some(three) => write(&three),
                    None => write(quad),
                }
            }
        });
    }
}
