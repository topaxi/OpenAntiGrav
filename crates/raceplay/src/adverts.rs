//! The billboard adverts: each slot's model is drawn through its own camera
//! into a small texture, and that texture is what the circuit's placeholder
//! quads show.
//!
//! **What the original does, read off a live PPSSPP frame** (Pulse PSP,
//! Talon's Junction, `docs/ghidra/functions/psp-pulse-usa/billboards.md`):
//! the GE list renders twice into a 128 x 128 offscreen buffer (`FBPTR`
//! `0x04154000`, width `0x80`, viewport scale 64) before the scene pass samples
//! that buffer on two of the track's quads. The advert's matrix there is the
//! inverse of the model's own `camera1` transform and its projection is built
//! from the model's own `Camera` node (`VexCamera_BuildProjection`,
//! [`oag_vex::camera::Camera::fov_degrees`]), so **the adverts have no placement
//! transform to find**: the thing the constructor writes as an identity matrix
//! is the camera's cached view matrix, filled in on the first update. Where the
//! picture lands is decided by the track, which authors a quad textured
//! `billboardN.tga` for slot N - the same quad `oag_mesh::gantry` measures
//! for slot 8's mount.
//!
//! **The target size and the clip planes are the title's**
//! ([`oag_title::adverts::Adverts`]): Pulse draws into 128 x 128 with near 1.2
//! (`FUN_0891fe14(object + 0x98, 0x80, 0x80)`, `VexCamera_BuildProjection`) and a
//! far plane solved from the captured matrix; Wipeout HD into 512 x 256 with near
//! 0.5, read live off RPCS3 (`docs/ghidra/functions/ps3-hdfury-eu/billboards.md`).
//! The projection law itself - `x = 1 / tan(fov / 2)`, `y = aspect * x` - is the
//! same on both, checked against all eight HD slots.
//!
//! This module is the load half ([`load`]: model and camera per slot) and the GPU
//! half ([`Cards`]: the targets, the per-frame pass and the rebinding of the
//! track's own placeholder materials).

use super::*;
use crate::drawable::Rest;
use crate::drawable::draw::ListDraw;
use crate::gpu_texture::texture_2d;
use oag_mesh::card::view_projection;
use oag_tables::billboard_pool::Order;
use oag_title::adverts::ColourPool;

/// What a circuit's billboard slots become: the start gantry on slot 8's quad,
/// and an advert drawn into each of the other slots' quads that has a model.
#[derive(Debug, Default)]
pub struct Billboards {
    /// Slot 8: [`crate::gantry`].
    pub gantry: Option<crate::gantry::Placed>,
    /// The other slots, see [`Card`].
    pub adverts: Vec<Card>,
    /// The track screens that play a movie, see [`crate::video_screens`].
    pub screens: Option<crate::video_screens::Screens>,
    /// The slots a Zone race shows the stage's shared target on, see [`crate::zone_equaliser`].
    pub zone_equaliser: Vec<u32>,
    /// Whether that target draws the equaliser's bars, see `oag_title::Adverts::zone_equaliser_bars`.
    pub zone_equaliser_bars: bool,
    /// How often and how large the adverts are redrawn, the player's `graphics.advert_cards`.
    pub quality: oag_display::display::AdvertCards,
}

/// The slot a card fills, drawn through the camera its own file authors.
pub struct Card {
    /// The billboard slot, the `num` of the manifest entry.
    pub slot: u32,
    /// The advert model, as loaded.
    pub model: Model,
    /// The projection times the inverse of the camera's world transform.
    pub view_projection: Mat4,
    /// The target's size in pixels, the title's [`oag_title::adverts::Adverts::target`].
    pub size: (u32, u32),
    /// Whether a track quad samples the target wrapping, the title's
    /// [`oag_title::adverts::Adverts::wrap`].
    pub wrap: bool,
    /// What the target stores of a card's colour, the title's
    /// [`oag_title::adverts::Adverts::card_store`].
    pub card_store: oag_title::adverts::CardStore,
    /// The gantry's clock and board-window cull, on the card that is slot 8 of
    /// a title that draws it as one; `None` for an advert, which runs on the
    /// scenery clock.
    pub timeline: Option<crate::gantry::CardTimeline>,
}

impl std::fmt::Debug for Card {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Card")
            .field("slot", &self.slot)
            .field("model", &self.model.label)
            .finish_non_exhaustive()
    }
}

/// The catalogue a colour fill draws from, on a title that ships one.
const CATALOGUE: &str = r"Data\Plugins\PI004\Definition.xml";

/// What a race's seeded advert pool is shuffled from (Pure's).
///
/// The original takes its application clock at each circuit load. Ours takes the
/// seed the race drew its field from, which is new at each launch, kept by a
/// restart, the same for every player of a network race and written in a replay,
/// mixed with the circuit's entry name so a Tournament's legs differ. Looks only:
/// nothing of the simulation reads it. [`crate::Options::advert_seed`] overrides
/// it (`docs/ghidra/functions/psp-pure-usa/billboards.md`, "What ours does").
#[must_use]
pub fn pool_seed(options: &crate::Options, circuit: &str) -> u32 {
    if let Some(seed) = options.advert_seed {
        return seed;
    }
    // FNV-1a over the name, then SplitMix64's finaliser over both.
    let name = circuit
        .bytes()
        .fold(0xcbf2_9ce4_8422_2325_u64, |hash, byte| {
            (hash ^ u64::from(byte.to_ascii_lowercase())).wrapping_mul(0x0100_0000_01b3)
        });
    let mut x = options.roster_seed() ^ name;
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    (x ^ (x >> 31)) as u32
}

/// Loads the advert every slot of `manifest` names, for the slots whose
/// placeholder this circuit's track authors, drawn as `spec` says.
///
/// Slot 8 is the start gantry and is left to [`crate::gantry`]. **A slot that
/// names a colour draws its advert from the engine's pool**
/// ([`oag_tables::billboard_pool`]), and the draws are made for every colour slot
/// in manifest order, including those without a quad, because each takes its
/// entry out of the pool. A colour no catalogue entry answers is reported and
/// left undrawn. Every refusal is a line in `report`.
pub fn load(
    archives: &mut oag_assets::Archives,
    manifest: &oag_tables::trackstartup::TrackStartup,
    track_model: &Model,
    spec: &oag_title::adverts::Adverts,
    seed: u32,
    report: &mut Vec<String>,
) -> Vec<Card> {
    let placeholders = oag_mesh::gantry::placeholder_texture_slots(track_model);
    let catalogue = archives
        .read_name(CATALOGUE)
        .map(|blob| oag_tables::billboard_pool::parse(&blob))
        .unwrap_or_default();
    let order = match spec.colour_pool {
        ColourPool::None => None,
        ColourPool::Counter => Some(Order::Counter),
        ColourPool::Seeded => {
            report.push(format!("advert pool shuffled from seed {seed:#010x}"));
            Some(Order::Seeded(seed))
        }
    };
    let fills = order.map_or_else(Vec::new, |order| {
        oag_tables::billboard_pool::colour_fills(manifest, catalogue, order)
    });
    let mut cards = Vec::new();
    for billboard in &manifest.billboards {
        if billboard.num == 8 || !placeholders.iter().any(|&(_, n)| n == billboard.num) {
            continue;
        }
        let name = match billboard.location() {
            Some(name) => name.to_string(),
            None => match fills.iter().find(|(num, _)| *num == billboard.num) {
                Some((_, Some(entry))) => {
                    report.push(format!(
                        "billboard slot {}: the colour {:?} draws {} from the engine's advert pool",
                        billboard.num, billboard.fill, entry.name
                    ));
                    entry.location.clone()
                }
                _ if order.is_none() => {
                    report.push(format!(
                        "billboard slot {} names a colour ({:?}) and this title's advert pool \
                         order is not measured, so its placeholder draws nothing",
                        billboard.num, billboard.fill
                    ));
                    continue;
                }
                _ => {
                    report.push(format!(
                        "billboard slot {} names a colour ({:?}) and the advert catalogue \
                         holds no entry for it, so its placeholder draws nothing",
                        billboard.num, billboard.fill
                    ));
                    continue;
                }
            },
        };
        match load_card(archives, billboard.num, &name, spec, report) {
            Ok(card) => {
                report.push(format!(
                    "billboard slot {}: {name} drawn through its own camera into a {}x{} \
                     target shown on the circuit's billboard{}.tga quad(s)",
                    card.slot, spec.target.0, spec.target.1, card.slot
                ));
                cards.push(card);
            }
            Err(why) => report.push(format!(
                "billboard slot {}: {name} not drawn ({why}) - its placeholder draws nothing",
                billboard.num
            )),
        }
    }
    cards
}

fn load_card(
    archives: &mut oag_assets::Archives,
    slot: u32,
    name: &str,
    spec: &oag_title::adverts::Adverts,
    report: &mut Vec<String>,
) -> Result<Card> {
    let (model, blob) = super::gantry::load_with_blob(archives, name, report)?;
    let mut card = card_from(slot, model, &blob, spec)?;
    if spec.adverts_unlit {
        super::gantry::unlit(&mut card.model);
    }
    Ok(card)
}

/// A card for `slot` from an already-loaded model and the file's own bytes,
/// framed by the camera that file authors ([`one_camera`]).
pub(super) fn card_from(
    slot: u32,
    model: Model,
    blob: &[u8],
    spec: &oag_title::adverts::Adverts,
) -> Result<Card> {
    let cameras = oag_vex::camera::cameras(blob);
    let camera = one_camera(&cameras)?;
    let view_projection = view_projection(camera, spec.near, spec.far)
        .context("its camera is orthographic or has a multi-key curve")?;
    Ok(Card {
        slot,
        model,
        view_projection,
        size: spec.target,
        wrap: spec.wrap,
        card_store: spec.card_store,
        timeline: None,
    })
}

/// The one camera of `cameras`. Copies that differ in nothing but their name count once
/// (Pure's `advert_010.vex` authors its camera twice); two that differ leave the framing
/// ambiguous and are refused.
fn one_camera(cameras: &[oag_vex::camera::Camera]) -> Result<&oag_vex::camera::Camera> {
    let unnamed = |camera: &oag_vex::camera::Camera| oag_vex::camera::Camera {
        name: None,
        ..camera.clone()
    };
    match cameras.split_first() {
        Some((first, rest)) if rest.iter().all(|c| unnamed(c) == unnamed(first)) => Ok(first),
        _ => anyhow::bail!("{} cameras, expected one", cameras.len()),
    }
}

struct CardGpu {
    slot: u32,
    timeline: Option<crate::gantry::CardTimeline>,
    drawable: Drawable,
    view_projection: Mat4,
    /// Whether the card's uniforms are in its buffer: its own camera, an identity model
    /// and no motion, the same on every frame, so they are written once.
    uniforms_written: std::cell::Cell<bool>,
    colour: wgpu::TextureView,
    wrap: bool,
    /// Whether the target has been drawn into yet.
    drawn: std::cell::Cell<bool>,
    /// The [`Cards::frame`] it was last drawn on.
    drawn_on: std::cell::Cell<Option<u32>>,
    /// The track's draws that show this card ([`Cards::bind_into`]).
    shown_by: Vec<ListDraw>,
    #[cfg(test)]
    target: wgpu::Texture,
    #[cfg(test)]
    size: (u32, u32),
}

/// The depth and velocity attachments cards of one size share.
struct Scratch {
    depth: wgpu::TextureView,
    velocity: wgpu::TextureView,
}

/// The cards on the GPU: one target each, drawn once a frame ahead of the
/// scene pass.
pub(super) struct Cards {
    cards: Vec<CardGpu>,
    /// How many of the track's placeholder materials [`Cards::bind_into`]
    /// pointed at a card.
    #[cfg(test)]
    rebound: usize,
    #[cfg(test)]
    wrapped: usize,
    /// How many uniform writes [`Cards::render`] has made, all cards together.
    #[cfg(test)]
    uniform_writes: std::cell::Cell<usize>,
    /// How many card passes [`Cards::render`] has encoded, all frames together.
    #[cfg(test)]
    encoded: std::cell::Cell<usize>,
    /// The attachments a card's pass shares at the title's own size.
    scratch: Scratch,
    /// The same at [`oag_display::display::AdvertCards::target`]'s size, when that differs.
    reduced_scratch: Option<Scratch>,
    quality: oag_display::display::AdvertCards,
    /// How many times [`Cards::render`] has run, which [`oag_display::display::AdvertCards::redraws`] alternates on.
    frame: std::cell::Cell<u32>,
    /// The one-pixel target of `OAG_SKIP_PASSES=extra-passes`, built only when it is named.
    pass_probe: Option<wgpu::TextureView>,
}

impl std::fmt::Debug for Cards {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Cards")
            .field(
                "slots",
                &self.cards.iter().map(|c| c.slot).collect::<Vec<_>>(),
            )
            .finish_non_exhaustive()
    }
}

/// The scenery-clock reading a board is drawn at under [`oag_display::display::AdvertCards::Off`],
/// which draws it once: a reading well into the loop, where the picture is complete (HD's FX-350
/// logo is whole at 3.0 s of its 4.5 s loop), not the plain board the clock's zero gives. Chosen,
/// not measured: the loops differ per advert and their lengths are not read generically.
pub(crate) const HELD_SECONDS: f32 = 3.0;

/// A card's colour format: raw, as the capture path draws, because the mesh
/// shader writes gamma-space values to a target that is not linear and the
/// track samples this as an ordinary albedo.
pub(crate) const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

/// The one view that samples a frame's cards: the track and the culling its scene pass
/// draws the track with.
#[derive(Clone, Copy)]
pub(super) struct Seen<'a> {
    pub track: &'a Drawable,
    pub sections: Option<&'a DrawSections>,
    pub set: Option<&'a VisibleSet>,
    pub chunks: Option<&'a ChunkSet>,
    pub frustum: Option<&'a Frustum>,
}

impl Seen<'_> {
    /// Whether one of `draws` can be drawn by the view.
    pub(super) fn shows(&self, draws: &[ListDraw]) -> bool {
        draws.iter().any(|&draw| {
            self.track
                .may_draw(draw, self.sections, self.set, self.chunks, self.frustum)
        })
    }
}

/// Draws the cards of `cards`, if the circuit has any, ahead of the scene pass that samples
/// them, at `seconds` on the scenery clock: every card, or with `seen` only the cards a
/// track draw that survives its culling shows. `rest` is a 3D frame's second eye: it draws
/// only what its first eye, which drew the cards it saw itself, left out.
///
/// A card is a function of the scenery clock alone, cleared before each draw, so one left
/// out holds a picture nobody samples and is drawn whole on the frame a view shows it
/// again: the picture is the same as drawing every card every frame, which is what the
/// originals do (`docs/rendering/frame-thread-cpu.md`, "Advert cards: drawn only when shown").
pub(super) fn render(
    cards: &Option<Cards>,
    queue: &wgpu::Queue,
    encoder: &mut wgpu::CommandEncoder,
    seconds: f32,
    (race, anim_seconds): (&Race, Option<f32>),
    seen: Option<Seen<'_>>,
    rest: bool,
) {
    if oag_gpu::skip::skipped("adverts") {
        return;
    }
    if let Some(cards) = cards {
        cards.render(
            queue,
            encoder,
            seconds,
            &|timeline| timeline.seconds(race, anim_seconds),
            seen,
            rest,
        );
    }
}

impl Cards {
    /// Builds a drawable and a target per card.
    ///
    /// # Errors
    ///
    /// Propagates a pipeline or geometry upload failure.
    pub(super) fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        cards: Vec<Card>,
        anisotropy: Anisotropy,
        quality: oag_display::display::AdvertCards,
    ) -> Result<Self> {
        // One title draws every card at one size, which is what lets the depth
        // and velocity attachments below be shared. The start gantry keeps that size
        // whatever the player chose: its countdown is race information.
        let full = cards.first().map_or((1, 1), |card| card.size);
        debug_assert!(cards.iter().all(|card| card.size == full));
        let reduced = quality.target(full);
        let scratch_at = |size: (u32, u32)| {
            let target = |label: &str, format| {
                texture_2d(
                    device,
                    label,
                    size,
                    1,
                    format,
                    wgpu::TextureUsages::RENDER_ATTACHMENT,
                )
                .create_view(&wgpu::TextureViewDescriptor::default())
            };
            Scratch {
                depth: target("advert depth", mesh_render::DEPTH_FORMAT),
                velocity: target("advert velocity", oag_gpu::formats::VELOCITY_FORMAT),
            }
        };
        let scratch = scratch_at(full);
        let reduced_scratch = (reduced != full && cards.iter().any(|card| card.timeline.is_none()))
            .then(|| scratch_at(reduced));
        let pass_probe = oag_gpu::skip::named("extra-passes").then(|| {
            texture_2d(
                device,
                "extra pass",
                (1, 1),
                1,
                FORMAT,
                wgpu::TextureUsages::RENDER_ATTACHMENT,
            )
            .create_view(&wgpu::TextureViewDescriptor::default())
        });
        let mut gpu = Vec::with_capacity(cards.len());
        for card in cards {
            let drawable = Drawable::new(
                device,
                queue,
                card.model,
                mesh_render::BuildOptions {
                    store: match card.card_store {
                        oag_title::adverts::CardStore::Rgba8 => {
                            oag_display::scene_store::SceneStore::Computed
                        }
                        oag_title::adverts::CardStore::R5G6B5Linear => {
                            oag_display::scene_store::SceneStore::Packed565
                        }
                        oag_title::adverts::CardStore::R5G6B5Gamma => {
                            oag_display::scene_store::SceneStore::Packed565Gamma
                        }
                    },
                    anisotropy,
                    receives_shadow: mesh_render::ShadowReceiver::Never,
                    velocity: mesh_render::Velocity::Write,
                    bindless: true,
                    ..mesh_render::BuildOptions::new(FORMAT)
                },
            )?;
            let size = if card.timeline.is_some() {
                full
            } else {
                reduced
            };
            let target = texture_2d(
                device,
                "advert",
                size,
                1,
                FORMAT,
                wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::TEXTURE_BINDING
                    | wgpu::TextureUsages::COPY_SRC,
            );
            gpu.push(CardGpu {
                slot: card.slot,
                timeline: card.timeline,
                drawable,
                view_projection: card.view_projection,
                uniforms_written: std::cell::Cell::new(false),
                colour: target.create_view(&Default::default()),
                wrap: card.wrap,
                drawn: std::cell::Cell::new(false),
                drawn_on: std::cell::Cell::new(None),
                shown_by: Vec::new(),
                #[cfg(test)]
                target,
                #[cfg(test)]
                size,
            });
        }
        Ok(Self {
            cards: gpu,
            #[cfg(test)]
            rebound: 0,
            #[cfg(test)]
            wrapped: 0,
            #[cfg(test)]
            uniform_writes: std::cell::Cell::new(0),
            #[cfg(test)]
            encoded: std::cell::Cell::new(0),
            scratch,
            reduced_scratch,
            quality,
            frame: std::cell::Cell::new(0),
            pass_probe,
        })
    }

    /// Points every placeholder material of `track` whose slot has a card at
    /// that card's target. `placeholders` is
    /// [`oag_mesh::gantry::placeholder_texture_slots`] of the track model.
    pub(super) fn bind_into(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        track: &mut Drawable,
        placeholders: &[(usize, u32)],
    ) {
        for &(texture_slot, number) in placeholders {
            if let Some(card) = self.cards.iter_mut().find(|c| c.slot == number) {
                let rest = Rest::Card { wrap: card.wrap };
                track.set_albedo(device, queue, texture_slot, &card.colour, rest);
                card.shown_by.extend(track.draws_of_texture(texture_slot));
                #[cfg(test)]
                {
                    self.rebound += 1;
                    self.wrapped += usize::from(card.wrap);
                }
            }
        }
    }

    /// Whether one of the cards is the start gantry.
    pub(super) fn has_gantry(&self) -> bool {
        self.cards.iter().any(|card| card.timeline.is_some())
    }

    /// How many placeholder materials were pointed at a card.
    #[cfg(test)]
    pub(super) fn rebound(&self) -> usize {
        self.rebound
    }

    /// How many of those were bound with a wrapping sampler.
    #[cfg(test)]
    pub(super) fn wrapped(&self) -> usize {
        self.wrapped
    }

    /// How many card passes [`Self::render`] has encoded.
    #[cfg(test)]
    pub(super) fn encoded(&self) -> usize {
        self.encoded.get()
    }

    /// Draws every card into its target at `seconds` on the scenery clock, or with `seen`
    /// only the cards that view shows, or the `rest` of those ([`render`]).
    pub(super) fn render(
        &self,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        seconds: f32,
        gantry_clock: &dyn Fn(&crate::gantry::CardTimeline) -> f32,
        seen: Option<Seen<'_>>,
        rest: bool,
    ) {
        // A card is drawn into its own texture, outside any view: its matrices go straight to
        // its own buffer.
        let queue = &Uploads::immediate(queue);
        oag_gpu::skip::extra_passes(encoder, self.pass_probe.as_ref());
        let draws = !oag_gpu::skip::skipped("advert-draws");
        let next = self.frame.get();
        let frame = if rest {
            next.wrapping_sub(1)
        } else {
            self.frame.set(next.wrapping_add(1));
            next
        };
        for (index, card) in self.cards.iter().enumerate() {
            if rest && card.drawn_on.get() == Some(frame) {
                continue;
            }
            if seen.is_some_and(|seen| !seen.shows(&card.shown_by)) {
                continue;
            }
            // A gantry runs the race's countdown: it is never reduced, and `off` redraws it when
            // the state it shows changes.
            let reducible = card.timeline.is_none();
            if reducible && card.drawn.get() && !self.quality.redraws(frame, index) {
                continue;
            }
            let off = self.quality == oag_display::display::AdvertCards::Off;
            let held = match &card.timeline {
                Some(timeline) => {
                    let Some(held) = timeline.held(gantry_clock(timeline), off, card.drawn.get())
                    else {
                        continue;
                    };
                    Some(held)
                }
                None => None,
            };
            card.drawn.set(true);
            card.drawn_on.set(Some(frame));
            let seconds = if reducible && off {
                HELD_SECONDS
            } else {
                seconds
            };
            let scratch = match (&self.reduced_scratch, reducible) {
                (Some(reduced), true) => reduced,
                _ => &self.scratch,
            };
            #[cfg(test)]
            self.encoded.set(self.encoded.get() + 1);
            let seconds = card
                .timeline
                .as_ref()
                .zip(held)
                .map_or(seconds, |(timeline, held)| {
                    timeline.apply(&card.drawable, held)
                });
            if !card.uniforms_written.replace(true) {
                card.drawable.write(
                    queue,
                    card.view_projection,
                    Mat4::IDENTITY,
                    card.view_projection,
                );
                #[cfg(test)]
                self.uniform_writes.set(self.uniform_writes.get() + 1);
            }
            card.drawable.write_anims(queue, seconds);
            card.drawable.write_node_anims(queue, seconds);
            let stamp = oag_gpu::timing::stamp("advert card");
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("advert"),
                color_attachments: &[
                    Some(wgpu::RenderPassColorAttachment {
                        view: &card.colour,
                        depth_slice: None,
                        resolve_target: None,
                        // The captured pass clears with a sprite of colour 0. Alpha stays 0 on
                        // purpose: a lit billboard material (`billboarddiffuse`,
                        // `cf_vex_billboard`) gates the shader's stand-in specular by the texel's
                        // alpha, so an opaque clear blows the board out to white on those
                        // circuits (docs/rendering/start-gantry.md).
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                            store: wgpu::StoreOp::Store,
                        },
                    }),
                    Some(wgpu::RenderPassColorAttachment {
                        view: &scratch.velocity,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                            store: wgpu::StoreOp::Discard,
                        },
                    }),
                ],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &scratch.depth,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Discard,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: stamp.as_ref().map(oag_gpu::timing::Stamp::render_writes),
                occlusion_query_set: None,
                multiview_mask: None,
            });
            oag_gpu::perfprobe::marks::mark(&mut pass, "advert card");
            if draws {
                card.drawable
                    .draw(&mut pass, ViewBlock::NONE, None, None, None, None);
            }
            oag_gpu::perfprobe::marks::close(&mut pass);
        }
    }
}

#[cfg(test)]
mod tests;
