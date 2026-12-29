//! [`Scene`]: the GPU-side composition of a race - the pipelines, the textures
//! and the per-slot drawables one frame is assembled from.
//!
//! Split out of `race.rs` under the 1,000-line rule in
//! `scripts/check-file-size.py`; a move, with no behaviour change. Drawing a
//! frame with it is `race/frame.rs`; its tests are `race/tests/scene.rs`.

use super::*;
use log::{debug, warn};
use sky_dome::SkyDome;

mod absorb_overlay;
mod absorb_shell;
mod ammo_gauge;
mod beam;
pub(crate) mod behind_glass;
mod big_screen;
mod bloom;
mod boost_flare;
mod bursts;
mod clouds;
mod craft_cull;
mod detonator_look;
mod draw_ids;
pub(crate) mod early;
mod falls;
mod frame;
mod frame_plan;
mod ghost;
mod hd_chain;
mod lens_flare;
mod magstrip_wake;
mod mist;
mod mod_shaders;
mod motion;
mod per_slot;
mod photo_fx;
mod plan;
mod portal_view;
mod queries;
mod record;
#[cfg(test)]
mod recorder_tests;
mod shockwaves;
mod sky_dome;
mod wake;
#[cfg(test)]
pub(crate) use record::{TRACK_STAGES, TrackStage, track_blended};
mod caustic;
mod closing;
#[cfg(test)]
mod msaa_tests;
mod ribbons;
mod scene_blocks;
mod scratch;
mod shine;
mod split_blur;
mod split_exposure;
mod split_record;
mod stereo;
pub use split_record::Recording;
mod ship_debris;
mod velocity_gate;
mod view_pass;
mod viewports;
mod weapon_models;
mod weapon_quads;
mod wreck;
mod zone_end;

pub use closing::{CallerPass, Closing};
pub use frame::ViewSettings;
use frame::{depth_texture, msaa_color_texture, transient_saves_memory};
use motion::Attachments;
pub(super) use scratch::Scratch;
pub use viewports::{Build, Encoding, Gpu, Placement, WindowEffects};

/// Counts of the frame's camera-independent work, one each per frame that
/// did it: a split screen's first view does it and later views must not.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct FrameWork {
    pub(crate) shadow_maps: u32,
    pub(crate) shadow_gathers: u32,
    pub(crate) scenery_clocks: u32,
    pub(crate) advert_cards: u32,
    pub(crate) mirrors: u32,
    /// The craft's texture-animation and node tables (`write_anims`, `write_node_anims`).
    pub(crate) craft_anims: u32,
    /// The craft shine passes' environment-mapped coordinates (`Scene::write_shine`).
    pub(crate) shine_maps: u32,
    /// Split-screen views whose glow was prepared ([`Scene::prepare_split_bloom`]), and
    /// the composites [`Scene::composite_bloom`] added for them.
    pub(crate) bloom_views_prepared: u32,
    pub(crate) bloom_views_composited: u32,
    /// Scenes drawn for a `portal-view` (`scene::portal_view`).
    pub(crate) portal_views: u32,
    /// How many of the track's draws the latest `mapped` near layer recorded: the
    /// animated nodes whose bound reaches that layer's box, and never a static one.
    #[cfg(test)]
    pub(crate) track_ranges_in_depth_map: u32,
    /// The sun occlusion maps drawn, a craft each.
    #[cfg(test)]
    pub(crate) hulls_shaded: u32,
}

/// The track and the ship on the GPU, drawn from a chase camera.
#[derive(Debug)]
pub struct Scene {
    track: Drawable,
    /// The circuit's spot lights and their shadow maps, `None` for a circuit with none.
    spots: Option<frame::lamp_shadow::SpotRig>,
    /// The buffer every drawable the frame writes a scene block into reads it from, a block
    /// per view and per kind - see [`SceneBlocks`] and `scene_blocks.rs`.
    scene_blocks: SceneBlocks,
    /// The buffer behind every shared drawable's matrices, and the memory a view stages them in.
    uniform_blocks: UniformBlocks,
    upload_staging: std::cell::RefCell<Staging>,
    /// The circuit's own light rig, where it authors one.
    ///
    /// [`mesh_render::Light::stand_in`] for every title whose rig has not been
    /// recovered, which is all of them but Wipeout HD; HD states a sun
    /// direction, a sun colour and a constant ambient in the `.envsettings`
    /// beside its `track.vex`, and `CLAUDE.md`'s rule about not inventing what
    /// the assets already author is why that is read rather than approximated.
    /// See [`oag_tables::envsettings`].
    light: mesh_render::Light,
    /// The circuit's baked environment probes and the per-craft array they are blended
    /// into - `None` where the circuit ships none. See [`crate::env_probes`].
    env_probes: Option<crate::env_probes::EnvProbes>,
    /// The circuit's spherical-harmonic ambient table, `None` where it ships no probes - see
    /// [`crate::sh_probes`].
    sh_ambient: Option<crate::sh_probes::ShAmbient>,
    /// Which engine lights each static draw of the circuit keeps, `None` for a model with no
    /// boxes - see [`crate::light_select`].
    light_select: Option<crate::light_select::LightSelect>,
    /// The track's authored fog volumes, sampled at the camera each frame.
    ///
    /// Empty for a track that authors no `fogCube` - four of the forty - and the
    /// race then renders unfogged, which is what the original does too.
    fog_volumes: Vec<oag_vex::fog::FogVolume>,
    /// Wipeout HD's authored distance fog, static for the whole race - what
    /// binds when no `fogCube` volume covers the camera, which on HD is
    /// always, since HD authors no `fogCube` at all. See
    /// [`crate::Loaded::authored_fog`].
    authored_fog: Option<mesh_render::Fog>,
    /// The track model's second fog ([`oag_mesh::mesh::caustic_pass::Caustic::underwater_fog`]).
    underwater_fog: oag_mesh::mesh::TrackFog,
    /// The Zone colour grade laid over the two above, stage by stage -
    /// `None` outside Zone and on a title shipping no stage table. Held here
    /// rather than in `oag_gameplay::World` deliberately: nothing in the
    /// simulation reads it, no force depends on it, and `World` is
    /// exhaustively destructured into the determinism hash - so a field there
    /// would have to enter that hash and move its committed reference
    /// constants, which `CLAUDE.md` forbids outright. A colour grade is
    /// presentation, and this is where the rest of the presentation lives.
    /// See [`crate::zone_grade::ZoneGrade`].
    zone_grade: Option<crate::zone_grade::ZoneGrade>,
    /// The track's `Skycube`, drawn camera-centred behind the solid circuit -
    /// `None` when the file authors no sky, which is every Pure track and every
    /// non-track `.vex`. Its own [`mesh_render::Depth::Sky`] pipelines write no
    /// depth and land only where nothing solid has - see `Scene::draw_track`,
    /// and [`mesh_render::Depth`] for why it is not scaled to the far plane
    /// instead.
    sky: Option<Drawable>,
    /// Where [`Self::sky`] is HD's Zone dome (`mesh::sky_cube::zone_dome`): the
    /// store its colours are encoded for and the stage colours last written, so
    /// a frame writes the dome's vertices only when they change.
    sky_dome: Option<SkyDome>,
    /// The track's `Speedup Pad` geometry, drawn with the track. Same
    /// pipeline, same textures, same fog, same world matrix as
    /// [`Self::track`]; separate only because a pad belongs to no visibility
    /// `section`, so it is offered frustum culling but not the PVS. `None` when
    /// the track authors none.
    pads: Option<Drawable>,
    /// The track's `Weapon Pad` geometry, drawn beside [`Self::pads`].
    weapon_pads: Option<Drawable>,
    /// The start gantry, standing on the mount this circuit's own track
    /// geometry authors - see `race::gantry`. `None` on a circuit that
    /// authors no mount, which draws no gantry rather than a placed guess.
    gantry: Option<gantry::Gantry>,
    /// The billboard adverts, drawn once a frame into the targets the track's
    /// placeholder quads show - see [`crate::adverts`]. `None` with no card.
    adverts: Option<crate::adverts::Cards>,
    /// The track screens' movie textures, see [`crate::video_screens`].
    video_screens: Option<crate::video_screens::Bound>,
    /// Vineta K's behind-the-glass target, drawn before the main view - see
    /// [`behind_glass`]. `None` on every other circuit.
    behind_glass: Option<behind_glass::Target>,
    /// The track's authored visibility partition, when it decoded. `None`
    /// for a track with no `section` nodes - every Pure track - and the
    /// first tier is then skipped entirely rather than approximated.
    visibility: Option<TrackVisibility>,
    /// One drawable per craft, the player's first.
    ///
    /// Separate drawables over a cloned mesh rather than instancing: a
    /// `Drawable` owns its uniform buffer, and eight craft need eight matrices a
    /// frame. See `oag_mesh::mesh::Model`'s note on the trade.
    ships: Vec<Drawable>,
    /// One boost plume per craft: ordinary `Drawable`s with their blend pipeline
    /// overridden to [`exhaust::BLEND`] instead of
    /// [`mesh_render::TRANSPARENT_BLEND`].
    ///
    /// **Empty** when the source carries no `shipboost.vex` under this team's
    /// name - see `Loaded::boost_model`. Each is drawn only while its craft's
    /// [`Exhaust::plume_visible`] is true, with that craft's own model matrix,
    /// since the original parents the plume to the craft rather than to the
    /// flare.
    ///
    /// Eight copies for the same reason [`Self::ships`] holds eight: a
    /// `Drawable` owns the uniform buffer its model matrix and UV transform
    /// write into, and two craft boosting at once need two. Empty rather
    /// than `Option<Vec<_>>` so the no-plume source and the iteration read
    /// the same way `ships` does.
    boost: Vec<Option<Drawable>>,
    /// One always-on engine flame per craft, for a title that authors its flare
    /// as geometry rather than as a sprite.
    ///
    /// **Empty of everything but `None` on Pulse, Pure and the PS2 port**,
    /// whose flare is the six camera-facing vertices `oag_fx_render::exhaust::Pipeline`
    /// draws: a different mechanism, not a missing model. See
    /// [`oag_title::flare::Flare`] and `oag_livery::flare`.
    ///
    /// Indexed by slot for the reason [`Self::boost`] is: eight craft need
    /// eight model matrices a frame, and the draw loop indexes rather than
    /// zips.
    flares: Vec<Option<Drawable>>,
    /// Each slot's five flare spikes, drawn beside [`Self::flares`] with a
    /// flicker scale of their own - `EngineFlare_PlaceShapes` gives every spike
    /// a fresh `Spikes Random Scale` draw per frame. Empty for a slot whose
    /// title splits none out.
    flare_spikes: Vec<Vec<boost_flare::SpikeDrawable>>,
    /// Each slot's `EF_Main` and `EF_Boost` origins, the points the flare's
    /// length and cross-section scale are about.
    flare_origins: Vec<oag_livery::FlareOrigins>,
    /// One shield shell per craft, on the same additive pipeline as
    /// [`Self::boost`] and for the same reason: both textures carry the artists'
    /// `_ADD` suffix.
    ///
    /// `None` for a slot whose source carries neither the per-team
    /// `shipshield.vex` nor the shared `Data\Weapons\shield.vex` - see
    /// `oag_livery::Livery::shield`, which reports which of the two answered.
    /// Drawn only while that craft's `oag_fx::shield::ShipShield` is
    /// visible, with the craft's own model matrix scaled by the shell's swell.
    ///
    /// Eight copies for the reason [`Self::ships`] holds eight, plus one this
    /// one has on its own: the shell's colour is uploaded into its *vertex*
    /// buffer every frame (`Drawable::tint`), so two craft with shields up at
    /// different points of their fade need two buffers.
    shield: Vec<Option<Drawable>>,
    /// The shield seen from **inside** the cockpit: one sphere, not one per
    /// craft, because only the player's camera can ever be inside one.
    ///
    /// Drawn *instead of* the player's entry in [`Self::shield`] while
    /// `RaceView::draws_own_ship` is false, which is exactly the branch
    /// `ShipShield_Update` takes on `craft+0x6d`. `None` on a source that does
    /// not carry `Data\Weapons\vr_shield_cockpit.vex`.
    shield_cockpit: Option<Drawable>,
    /// The absorb, then the LeachBeam hull overlay per slot - see [`absorb_overlay`].
    absorb_overlay: [Vec<Option<Drawable>>; 2],
    /// The hull's environment-mapped extra pass per slot - see [`shine`].
    shine: Vec<Option<Drawable>>,
    /// Every slot's wreck, drawn instead of its hull once the craft is out of
    /// the race - see [`wreck`].
    wrecks: wreck::Wrecks,
    /// A Zone craft's shell and debris - see [`zone_end`].
    zone_end: zone_end::ZoneEndDraws,
    /// An ordinary craft's thrown pieces - see [`ship_debris`].
    ship_debris: ship_debris::ShipDebrisDraws,
    /// The circuit's own extra pass - see [`shine::TrackShine`].
    track_shine: Option<shine::TrackShine>,
    /// Pulse's caustic pass over the circuit - see [`caustic::TrackCaustic`].
    track_caustic: Option<caustic::TrackCaustic>,
    /// This frame's animation clock, in seconds: set where the frame reads it,
    /// read where the circuit's extra pass samples its animated nodes.
    anim_clock: std::cell::Cell<f32>,
    /// HD's absorb shell per slot - see [`absorb_shell`].
    absorb_shell: Vec<Option<Drawable>>,
    /// One drawable per projectile slot, for rockets drawn as their own
    /// model. **Empty** when `Data\Weapons\Rocket.vex` did not load, and the sprite
    /// fallback in [`Race::projectile_sprites`] carries the whole effect then.
    /// Sized to `MAX_PROJECTILES` and clone-per-slot for the same reason
    /// [`Self::ships`] is clone-per-craft: a `Drawable` owns the uniform buffer
    /// its model matrix goes in, and three rockets in the air at once need three
    /// matrices. Eighty-four vertices apiece makes sixteen copies cheap.
    rockets: Vec<Drawable>,
    /// The Mine's own drawables, one per pool slot, on the same terms as
    /// [`Self::rockets`]: empty when `Data\Weapons\Pulse_Mine.vex` did not
    /// load. See [`weapon_models::build`].
    mines: Vec<Drawable>,
    /// The Bomb's own, one size up from the Mine's model, same terms.
    bombs: Vec<Drawable>,
    /// A Cannon round's own, same terms: empty when
    /// `Data\Weapons\pulse_muzzleflash.vex` did not load - a round then
    /// draws as nothing rather than an invented stand-in.
    cannon_rounds: Vec<Drawable>,
    /// The Plasma's own drawables - the blast's three plus the bolt's own
    /// head, [`blast_models::PlasmaBlastDrawables::ball`]; see that type's
    /// own doc comment for why the bolt rides in this container.
    plasma_blast: blast_models::PlasmaBlastDrawables,
    /// The Bomb's own - a hemisphere and a shockwave; see [`bomb_blast::BombBlastDrawables`].
    bomb_blast: bomb_blast::BombBlastDrawables,
    /// The LeachBeam's own balls, HD only - one per pool entry, empty when
    /// `Data\Weapons\hd_leachbeam_ball_bloomring.vex` did not load. Drawn
    /// at `oag_fx::beam::hd_ball::position` each tick a beam is locked
    /// (see [`Race::leach_ball_model_matrix`] and `scene/frame/beam.rs`),
    /// through its own material's program, `mesh::rcs::rim_glow`'s
    /// `RIM_GLOW` (docs/rendering/hd-unlit-programs.md).
    leach_ball: Vec<Drawable>,
    /// Each slot's own plume's authored texture-transform keyframes, sampled
    /// per frame and applied to that plume's authored UVs - the recovered
    /// mechanism (`TEXMAPMODE` 0 plus the animated `TEXOFFSET` u-scroll; see
    /// `oag_livery::Livery::boost_uv`). `None` falls back to the engine's
    /// own identity default.
    ///
    /// **Per slot, because the plumes are.** Every team read so far carries
    /// the identical track, so sharing one would be invisible today and wrong
    /// the moment a team did not.
    boost_uv_transforms: Vec<Option<oag_vex::vex::TexTransform>>,
    /// The collision soup overlay, present only when `Options::collision` asked
    /// for it. Drawn with the identity transform, same as the track: the
    /// collision geometry is already in world space.
    collision: Option<Drawable>,
    /// The engine flare and the boost plume: the frame's blended pipelines.
    ///
    /// `RefCell` because its per-frame upload needs `&mut` while [`Scene::render`]
    /// stays `&self`. That signature is worth keeping: the alternative threads
    /// `&mut` through `RaceStage::render` and `race::capture` for a buffer write
    /// that `queue` already accepts through a shared reference. The borrow is
    /// taken and released inside `render` with nothing re-entrant in between.
    exhaust: std::cell::RefCell<oag_fx_render::exhaust::Pipeline>,
    weapon_quads: weapon_quads::Cannon,
    clouds: std::cell::RefCell<clouds::Clouds>,
    /// The weather's mist overlay, once [`Scene::attach_mist`] built it.
    mist: std::cell::RefCell<Option<oag_fx_render::mist::Pipeline>>,
    /// What the race pass writes: a chain's linear target where a title has one, so not
    /// always the format the scene was built for.
    pass_format: wgpu::TextureFormat,
    /// The race's mod shaders, once [`Scene::attach_mod_shaders`] built them; `None` in a
    /// race with no mod.
    mod_shaders: std::cell::RefCell<Option<oag_fx_render::mod_shader::Stage>>,
    /// The secondary view's target, once a mod asked for one.
    portal: std::cell::RefCell<Option<portal_view::Target>>,
    /// A track file's screen, once [`Scene::attach_big_screen`] hung it.
    big_screen: Option<big_screen::BigScreen>,
    /// The slot whose view reads this frame's secondary view, and `engine_uv`'s matrix.
    portal_engine: std::cell::Cell<Option<(usize, Mat4)>>,
    /// Pure's sun lens flare, once [`Scene::attach_lens_flare`] built it.
    lens_flare: std::cell::RefCell<Option<oag_fx_render::lens_flare::Pipeline>>,
    /// The 2048-lineage sun flare, once [`Scene::attach_lens_flare`] built it.
    sun_flare: std::cell::RefCell<Option<oag_fx_render::sun_flare::Pipeline>>,
    /// The wakes of 2048's own craft, where the race lays any ([`Self::attach_wakes`]).
    wakes: std::cell::RefCell<Option<oag_fx_render::exhaust::wake::Pipeline>>,
    /// `enhanced` water's waterfalls, where the circuit has any ([`Self::attach_falls`]).
    falls: std::cell::RefCell<Option<oag_fx_render::falls::Pipeline>>,
    /// The effects a track file places, where it does ([`Self::attach_bursts`]).
    bursts: std::cell::RefCell<Option<oag_fx_render::psys::soft::Pipeline>>,
    /// The LeachBeam's own ribbon, `None` on an undecoded texture - see `beam`.
    beam: Option<std::cell::RefCell<oag_fx_render::beam::Pipeline>>,
    /// The magstrip arc wake and the Rocket smoke, each `None` where it is not built.
    ribbons: ribbons::Ribbons,
    /// Collision sparks. `RefCell` for the same reason [`Self::exhaust`] is.
    sparks: std::cell::RefCell<oag_fx_render::psys::Pipeline>,
    /// The `blob` shadow tier: one ground-aligned quad per craft, drawn after
    /// the track and before the hulls.
    ///
    /// Built with the scene whatever `[render_profiles.<title>] shadows` says,
    /// for the reason [`Self::motion_blur`] is: the tier is read fresh every
    /// frame so the setting applies live, and at `off` nothing is uploaded and
    /// the draw returns immediately. `RefCell` for the reason
    /// [`Self::exhaust`] is one. See `oag_render::shadow` and
    /// [`crate::shadow`], which split what is the disc's from what is
    /// ours.
    shadow: std::cell::RefCell<oag_render::shadow::Pipeline>,
    /// The `original` tier's shadow map on Wipeout HD: what the craft cast
    /// into and the track samples. `RefCell` for the reason [`Self::exhaust`]
    /// is - its pass is encoded inside `render`'s `&self`.
    ///
    /// Built for every race and bound by every drawable, because the setting
    /// applies live; the strength in `Scene::shadow` is what turns it on. See
    /// `oag_render::shadow::map`.
    shadow_map: std::cell::RefCell<oag_render::shadow::map::Map>,
    /// The texel sizes [`Self::shadow_map`] was built at, kept beside it so a fit is snapped
    /// without borrowing the map.
    shadow_resolution: oag_render::shadow::map::Resolution,
    /// How many `blob` silhouettes this project generated for want of the
    /// disc's own, and whether the log has said so yet - see
    /// `Scene::shadow_geometry`.
    generated_silhouettes: usize,
    shadow_silhouette_count: usize,
    generated_silhouettes_said: std::cell::Cell<bool>,
    /// How often the camera-independent work ran, for `tests/split_shadows.rs`:
    /// once a frame however many views a split draws.
    frame_work: std::cell::Cell<FrameWork>,
    /// Set while a window of a multi-window race draws after another window of the same
    /// frame: that window already did the camera-independent work, so this one reads what
    /// it left (see [`Scene::render_window`]). Set for a 3D frame's second eye too, which reads
    /// what the first left. Never set outside those draws.
    reuse_frame_work: std::cell::Cell<bool>,
    /// The right eye's culling frustum while a 3D frame's first eye draws, so the work it does
    /// for both covers what only the second sees (`Scene::onlookers`).
    second_eye_frustum: std::cell::Cell<Option<Frustum>>,
    /// The blob quads and projected hulls [`Scene::shadow_geometry`] gathered for
    /// the frame in progress. A split screen gathers once, on its first view, and
    /// every later view uploads the same lists: where the craft cast is not a
    /// property of the camera. See `Scene::upload_shadow_geometry`.
    shadow_gathered: std::cell::RefCell<frame::ShadowGathered>,
    /// The last two ticks' projected hulls, so the `original` tier gathers once
    /// per tick rather than once per drawn frame. See `frame/hull_cache.rs`.
    hull_cache: std::cell::RefCell<frame::HullCache>,
    /// The texels the track's, the collision overlay's, the pads' and the weapon pads' Zone
    /// lookups were last given, in that order, so a frame writes only texels that changed
    /// (`Drawable::write_zone_vis`). Here rather than on each drawable, which every view
    /// walks, to keep a kilobyte each out of them; reset by [`Self::rebind_zone_art`].
    zone_vis_written:
        std::cell::RefCell<[Option<oag_mesh_render::mesh_render::zone::VisTexels>; 4]>,
    /// The Zone stage's equaliser target on billboard slots 1 to 7, stepped once a frame
    /// (`crate::zone_equaliser`). `None` outside an HD Zone race.
    zone_equaliser: Option<std::cell::RefCell<crate::zone_equaliser::Live>>,
    /// The lists a view's pass carries, kept from frame to frame: see
    /// `Scene::keep_view_lists`.
    view_lists: std::cell::RefCell<view_pass::ViewLists>,
    /// What the craft shadow map's ranking works in, kept from frame to frame.
    shadow_rank: std::cell::RefCell<frame::ShadowRank>,
    /// The `original` tier's two per-craft maps: on Wipeout HD the track
    /// under the craft drawn from the sun as its own baked sun-occlusion mask,
    /// and the craft's own depth from the sun, which together gate the hull's
    /// sun term; on Omega one depth map of the circuit near the craft and the
    /// craft ([`Self::hull_shade`]). Built for every race and bound by
    /// every drawable like [`Self::shadow_map`]; a hull that names no layer
    /// never samples it. See `oag_render::shadow::occlusion`.
    sun_occlusion: std::cell::RefCell<oag_render::shadow::occlusion::Maps>,
    /// How the craft's title shades a hull under the `original` tier, which
    /// decides what [`Self::sun_occlusion`] draws (`crate::shadow::Assets::hull_shade`).
    hull_shade: oag_title::shadow::HullShade,
    /// How the layers the last `render_sun_occlusion` drew are read: [`Self::hull_shade`],
    /// or the road mask times the craft under the `mapped` tier, which keeps that path on
    /// every title. A later view of a split reads what the first view drew.
    sun_occlusion_shade: std::cell::Cell<oag_title::shadow::HullShade>,
    /// The `original` tier's geometry, one authored hull per grid slot where
    /// the craft's model carries one. CPU-side: it is projected afresh every
    /// frame against the surface under the craft, so there is nothing to
    /// upload until then. See [`crate::shadow::hulls`].
    shadow_hulls: Vec<Option<oag_vex::shadow_occluder::Occluder>>,
    /// The axis each craft's coverage map is cast along where the circuit authors one apart from
    /// its sun ([`crate::shadow::Assets::ship_axis`]); `None` casts along [`Self::light`].
    ship_shadow_axis: Option<[f32; 3]>,
    /// The four vertex lists [`Scene::render`] gathers each frame, kept so
    /// their capacity is.
    ///
    /// They were four `Vec::new()`s a frame, and the ribbon is what made that
    /// cost real: `Exhaust::trail_vertices` produces a fixed 648 vertices per
    /// craft, so a full grid grew the trail list from empty to 5,184 by
    /// doubling - eight appends over four reallocations, every one copying
    /// what it had so far. Measured on Talon's Junction, gathering the exhaust
    /// allocated 1.18 MB a frame with a full grid; cleared and refilled they
    /// reach their high-water mark once and stay there.
    ///
    /// `RefCell` for the reason [`Self::exhaust`] is one: [`Scene::render`]
    /// takes `&self`, and this is per-frame scratch rather than scene state -
    /// nothing reads it between frames, and [`Scratch::clear`] is the first
    /// thing done with it.
    scratch: std::cell::RefCell<Scratch>,
    /// The recovered bloom, run after the scene pass over whatever the frame
    /// stamped into its alpha channel. `None` when the pipelines would not
    /// build, which costs the glow and nothing else.
    ///
    /// **Not exhaust-specific**, even though the exhaust is currently its only
    /// writer: it blooms the glow mask, and any surface that opts into the mask
    /// is handled by the same three passes. See `oag_post::bloom`.
    bloom: Option<oag_post::bloom::Bloom>,
    /// Pulse PS2's own bloom, in place of [`Self::bloom`] over a PS2 race's glow mask.
    ps2_bloom: Option<oag_post::ps2_bloom::Ps2Bloom>,
    /// Whether [`Self::bloom`] or [`Self::ps2_bloom`] was prepared this frame and still owes its
    /// composite: [`Scene::composite_bloom`], after the HUD.
    bloom_pending: std::cell::Cell<bool>,
    /// `graphics.bloom` is `off`: the PSP's and PS2's glow is not prepared or stamped. The
    /// other chains carry it themselves ([`Scene::set_bloom`]).
    bloom_off: std::cell::Cell<bool>,
    /// The eye [`Scene::composite_bloom`] adds the glow of ([`Scene::set_glow_eye`]).
    glow_eye: std::cell::Cell<Option<oag_mesh::stereo::Side>>,
    /// 2048's scene blur over the finished picture, `a` from 0 to 1 ([`Scene::set_scene_blur`]).
    scene_blur: std::cell::Cell<f32>,
    /// Whether the plan lists the composite before the HUD rather than over it: Pure's order,
    /// set by [`Scene::attach_bloom_order`].
    bloom_under_hud: std::cell::Cell<bool>,
    /// What the caller draws over the frame last recorded, per stereo eye ([`Scene::closing`]).
    closing: [std::cell::Cell<[Option<CallerPass>; 2]>; 2],
    /// A split screen's glow, prepared once per view after the last view was drawn
    /// ([`Scene::prepare_split_bloom`]) and still owing its composites to
    /// [`Scene::composite_bloom`]. Empty for a frame of one view, which owes
    /// [`Self::bloom_pending`] instead.
    bloom_views: std::cell::RefCell<Vec<bloom::ViewBloom>>,
    /// Which split-screen view the next [`Scene::render`] draws. See
    /// [`Scene::render_viewports`].
    layer: std::cell::Cell<viewports::Layer>,
    /// [`view_pass::ViewPass::resolves`] of the view being drawn.
    view_resolves: std::cell::Cell<bool>,
    /// Whether the views being drawn leave their flares, wakes and zoom for after the last.
    effects_after: std::cell::Cell<bool>,
    /// Which craft's hull holds its flaps at rest in the vertex buffer, so a craft a person
    /// stopped flying (a window closed, the seat went to the AI) is written back to rest once
    /// and then left alone like every AI craft.
    flaps_stowed: std::cell::Cell<[bool; oag_gameplay::MAX_SHIPS]>,
    boost_zoom: hd_chain::BoostZoom,
    /// Photo mode's exposure, saturation and depth of field, built when first asked for.
    photo_fx: photo_fx::PhotoFxPass,
    /// Wipeout HD's post chain: the linear float scene target the whole race
    /// draws into, the read `FunkLayerBloom` passes over it, and the encode
    /// into the caller's own view. `None` for every other title, where the
    /// scene draws straight into the caller's target. See `oag_post::hd_bloom`
    /// and [`Scene::render`].
    hd: Option<oag_post::hd_bloom::Chain>,
    /// Omega's tone map: the same linear float scene target, then the
    /// executable's adaptive exposure and cubic curve, and the encode. `None`
    /// for every other title. See `oag_post::omega_tonemap`.
    omega: Option<oag_post::omega_tonemap::Chain>,
    /// Wipeout 2048's `wo_*` chain: the same linear float scene target, in the
    /// gamma-2 space its programs square a texel into, then the gate, the two
    /// blurs, the composite at the adapted exposure, and the step. `None` for
    /// every other title. See `oag_post::wo_composite`.
    wo: Option<oag_post::wo_composite::Chain>,
    /// Per-object motion blur, run last over the finished frame - an
    /// enhancement of this project's, not a reading of the original. Built
    /// with the scene whatever `[graphics] motion_blur` says, because that
    /// setting is a *strength* [`Scene::render`] reads fresh every frame -
    /// the row applies live, per `docs/rendering/motion-blur.md`'s design -
    /// and at `off` the pass simply never encodes anything. `RefCell` for
    /// the reason [`Self::exhaust`] is: its scratch targets resize inside
    /// `render`'s `&self`.
    ///
    /// It reads [`Self::velocity`] and the depth attachment; under MSAA both
    /// are multisampled and the pass's prepare stage reads sample 0, so
    /// unlike the camera-reprojection tier this replaced there is no MSAA
    /// gate. See `oag_post::motion_blur` and ADR-0030.
    motion_blur: Option<std::cell::RefCell<oag_post::motion_blur::MotionBlur>>,
    /// Whether that blur gathers at half resolution - the profile's
    /// `motion_blur_resolution`, handed in before each frame by
    /// [`Scene::set_blur_resolution`].
    blur_half: std::cell::Cell<bool>,
    /// The share of the full width the viewport keeps while the host squeezes the picture into
    /// fewer columns ([`Scene::set_squeeze`]). `1.0` when the viewport is the picture.
    squeeze: std::cell::Cell<f32>,
    /// The audio output's sixteen band levels, raw, as `SoundSystem_GetBandLevel` returns them,
    /// handed in before each frame by [`Scene::set_band_levels`]. Silent until then. Read by the
    /// Detonator mine's envelope ([`crate::detonator_look`]).
    band_levels: std::cell::Cell<[f32; 16]>,
    /// The audio output's whole-spectrum level (`oag_audio::Spectrum::total`), handed in before
    /// each frame by [`Scene::set_music_level`]. Read by the Detonator mine's visualiser.
    music_level: std::cell::Cell<f32>,
    /// The scene's velocity attachment: every draw's screen-space motion
    /// since the previous tick, in uv units -
    /// `oag_gpu::formats::VELOCITY_FORMAT`, at the scene's own sample
    /// count. **Written for the frames that read it.** Its readers are the motion
    /// blur and a temporal upscaler (`scene::velocity_gate::Readers`); the track and
    /// the hulls, where nearly every velocity fragment is, draw with the write masked
    /// on a frame with none, which is every frame at the defaults. The buffer is cleared
    /// every frame, so a reader never finds the previous frame's.
    velocity: wgpu::Texture,
    /// Each camera's frame-to-frame history: the previous tick's camera and model
    /// matrices for the `prev_mvp` every drawable's velocity is measured against
    /// ([`motion::MotionState`]), the camera-jitter phase, what the last frame was drawn
    /// with for a temporal upscaler, and the cut watch. **One per window**
    /// ([`motion::MAX_HISTORIES`]) **and one per split-screen seat**
    /// ([`motion::split_history`], after the windows'), because each is one camera's: a second window drawn at
    /// the same tick would otherwise read the first's previous view, take every other
    /// jitter phase, and find a camera cut in every frame. Window 1, and everything that
    /// is not a multi-window race, is history 0. Which one a draw reads and writes is
    /// [`Self::history`]; see [`Scene::history`].
    histories: Vec<motion::History>,
    /// The history the draw in progress reads and writes: the window's, set by
    /// [`Scene::render_window`] and put back to 0 after.
    history: std::cell::Cell<usize>,
    /// The stereo eye being drawn ([`Scene::render_stereo`]), `None` in mono: picks HD's
    /// exposure lane.
    stereo_eye: std::cell::Cell<Option<oag_mesh::stereo::Side>>,
    /// Whether the split-screen seats' histories hold a frame the last split drew, so the
    /// first single-view frame after it forgets them ([`Scene::retire_split_histories`]).
    split_live: std::cell::Cell<bool>,
    /// Whether the split being drawn will run the motion blur after its last view
    /// ([`Scene::blur_split_views`]): each view is drawn with the blur off, so the velocity
    /// gate reads this instead. Set and cleared by [`Scene::render_viewports`].
    split_blur_reads: std::cell::Cell<bool>,
    /// The views each window's last split drew, `(seat, rectangle of the scene target)`, and
    /// nothing for a window whose last frame was a picture of its own: what [`Scene::temporal`]
    /// answers per view.
    split_views: std::cell::RefCell<Vec<Vec<motion::SplitView>>>,
    /// The frame count a seat's split state is stamped with: one more for every draw that
    /// starts a frame (one that does the frame's shared work, [`Scene::begin_split_frame`]).
    split_frame: std::cell::Cell<u32>,
    /// The frame each split seat was last drawn as a view in, so a seat missing for a frame
    /// is forgotten alone, whatever the other windows of the frame draw
    /// ([`Scene::keep_split_seat`]).
    seat_drawn: [std::cell::Cell<Option<u32>>; motion::MAX_HISTORIES],
    /// How a split records its views ([`Scene::set_split_recording`]).
    split_recording: std::cell::Cell<Recording>,
    /// The later views' write logs, kept between frames for their memory (`split_record`).
    split_logs: std::cell::RefCell<Vec<oag_gpu::writes::Log>>,
    /// Where a split's held-back writes go up, kept between frames (`split_record::Folded`).
    split_upload: std::cell::RefCell<oag_gpu::writes::UploadBuffer>,
    depth: wgpu::Texture,
    /// The colour attachment every pipeline here actually draws into, and its
    /// sample count.
    ///
    /// `Some` for `[graphics] anti_aliasing`'s two MSAA levels: every pipeline
    /// above is built at `sample_count`, and [`Scene::render`] draws them into
    /// this multisampled target and resolves it into the caller's own view at
    /// the end of the one pass. `None` at sample count 1, where there is
    /// nothing to resolve and the pipelines draw straight into the caller's
    /// view - see [`Scene::render`].
    ///
    /// Baked in at [`Scene::new`] rather than read from settings each frame:
    /// every pipeline's `multisample` state is fixed at the moment it is
    /// built, so changing this setting mid-race would need every pipeline
    /// above rebuilt, not just this texture. See
    /// `oag_display::display::AntiAliasing::msaa_samples`.
    msaa_color: Option<wgpu::Texture>,
    /// The three attachment views the race pass binds, held rather than made
    /// each frame.
    ///
    /// A `create_view` is a driver object - a `VkImageView` or its equivalent -
    /// and the three textures behind these move only in [`Self::new`] and
    /// [`Self::resize`], so a per-frame rebuild was three allocations and three
    /// driver calls producing the same three handles every time. They are also
    /// what lets `oag_post::motion_blur` cache its own bind groups:
    /// a group is only reusable while the views inside it are, and views made
    /// fresh each frame are never the same views twice.
    attachment_views: Attachments,
    /// What this scene's pipelines were actually built with, for the
    /// GRAPHICS menu's restart note - see `Session::open_menus` in `main.rs`.
    msaa: oag_display::display::Msaa,
    /// Where the far plane goes, from the track's own extent.
    far: f32,
    /// The ghost ship - see [`ghost`].
    ghost: ghost::Ghosts,
    /// How many of [`Self::new`]'s render pipelines were asked for, reused and
    /// built, from `mesh_render::BuildCacheScope`. Kept so a test can tell a
    /// pool of 128 drawables sharing one pipeline set from one that compiled
    /// 128 of them.
    build_cache: BuildCacheCounts,
    /// The foliage pairs the build left as recipes - see [`Self::pending_foliage`].
    foliage_recipes: Vec<mesh_render::FoliageRecipe>,
    /// `(distinct pipelines carrying the title's every-texture LOD bias, all distinct)`.
    lod_biased: (usize, usize),
    /// The title's every-texture LOD bias, for the pipelines built after [`Self::new`].
    disc_lod_bias: f32,
}

/// One scene build's pipeline cache: `(asked for, reused, distinct built)`.
type BuildCacheCounts = (u32, u32, usize);

/// What [`Scene::new`] builds a race scene from: the models, textures and settings, named.
#[derive(Debug)]
pub struct SceneBuild<'a> {
    pub track_model: Model,
    pub liveries: &'a [Livery],
    pub collision_model: Option<Model>,
    pub sky_model: Option<Model>,
    pub pad_model: Option<Model>,
    pub weapon_pad_model: Option<Model>,
    pub billboards: crate::adverts::Billboards,
    pub weapons_on: bool,
    pub rocket_model: Option<Model>,
    pub mine_model: Option<Model>,
    pub bomb_model: Option<Model>,
    pub cannon_model: Option<Model>,
    pub plasma_blast_models: blast_models::PlasmaBlastModels,
    pub bomb_blast_models: bomb_blast::BombBlastModels,
    pub leach_ball_model: Option<Model>,
    pub shield_cockpit: Option<Model>,
    pub flare: Option<FlareTexture>,
    pub leach_beam_texture: Option<FlareTexture>,
    pub ribbon_textures: crate::rocket_smoke::RibbonTextures,
    pub noise: Option<FlareTexture>,
    pub trail_blend: Option<oag_mesh::mesh::Blend>,
    pub trail_shape: Option<FlareTexture>,
    pub cannon: crate::CannonAssets,
    pub cloud_layer: Option<(oag_fx::cloud::Layer, FlareTexture)>,
    pub format: wgpu::TextureFormat,
    pub size: (u32, u32),
    pub anisotropy: Anisotropy,
    pub visibility: Option<TrackVisibility>,
    pub msaa: oag_display::display::Msaa,
    /// The sort the race starts under: anything but `Depth` leaves the foliage pairs as
    /// recipes, built from [`Scene::pending_foliage`] if the player switches.
    pub scenery_sort: oag_display::display::ScenerySort,
    pub fog_volumes: Vec<oag_vex::fog::FogVolume>,
    pub light: mesh_render::Light,
    pub circuit_lighting: oag_display::display::CircuitLighting,
    pub probes: crate::env_probes::Baked,
    pub authored_fog: Option<mesh_render::Fog>,
    pub hd_bloom: Option<oag_post::hd_bloom::Params>,
    pub omega_tonemap: Option<oag_post::omega_tonemap::Params>,
    pub wo_composite: Option<oag_post::wo_composite::Params>,
    pub zone_grade: Option<crate::zone_grade::ZoneGrade>,
    pub shadows: crate::shadow::Assets,
    pub behind_glass: behind_glass::BehindGlassModels,
    /// `oag_title::Looks::every_texture_lod_levels`: 0 leaves each model's own bias.
    pub disc_lod_bias: f32,
    /// `oag_title::Looks::spot_lamps`: a title with no lamps compiles them out, unless the
    /// circuit's model carries a table.
    pub spot_lamps: bool,
    /// The pipelines the load asked for (`Loaded::early_pipelines`), or the default for none.
    pub early: early::EarlyPipelines,
}

impl Scene {
    /// Builds both pipelines and a depth buffer for a viewport of `size`.
    ///
    /// # Errors
    ///
    /// Propagates a pipeline or geometry upload failure from `oag-render`.
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue, args: SceneBuild<'_>) -> Result<Self> {
        let SceneBuild {
            mut track_model,
            liveries,
            collision_model,
            sky_model,
            pad_model,
            weapon_pad_model,
            billboards,
            weapons_on,
            rocket_model,
            mine_model,
            bomb_model,
            cannon_model,
            plasma_blast_models,
            bomb_blast_models,
            leach_ball_model,
            shield_cockpit,
            flare,
            leach_beam_texture,
            ribbon_textures,
            noise,
            trail_blend,
            trail_shape,
            cannon,
            cloud_layer,
            format,
            size,
            anisotropy,
            visibility,
            msaa,
            scenery_sort,
            fog_volumes,
            light,
            circuit_lighting,
            probes,
            authored_fog,
            hd_bloom,
            omega_tonemap,
            wo_composite,
            zone_grade,
            shadows,
            behind_glass,
            disc_lod_bias,
            spot_lamps,
            early,
        } = args;
        // The shine and caustic passes and the gantry copy the track's vertices before it is a
        // drawable, so its looks go in first.
        mesh_render::encode::lower(&mut track_model);

        // **Opened here, not by the caller.** Every drawable below shares this
        // `device`, so `mesh_render::build` parses `mesh.wgsl` once and reuses
        // a pipeline whenever two drawables ask for the descriptor-identical
        // one. A caller that opened it itself is a caller that can forget: the
        // `--screenshot` path did, and compiled 9,859 pipelines for 53
        // distinct ones - about 7 MiB of resident memory per weapon drawable,
        // 8.4 GiB for a Pulse race. See `pipeline_cache`.
        let crate::adverts::Billboards {
            gantry,
            adverts,
            zone_equaliser,
            screens,
            zone_equaliser_bars,
            quality: advert_quality,
        } = billboards;
        oag_assets::load_trace::phase("scene: targets and shadow maps");
        // Opened on what the load asked for already (`early`), with the same settings.
        let cache_scope = mesh_render::BuildCacheScope::open_with(early.take());
        let spot_lamps = spot_lamps || track_model.spot_lights.is_some();
        early::Lighting {
            light: &light,
            scenery_sort,
            disc_lod_bias,
            circuit_lighting,
            zone_grade: zone_grade.as_ref(),
            spot_lamps,
        }
        .configure(&cache_scope);
        // The far plane comes from the track's own bounding sphere: a track is
        // hundreds of units across, and a fixed guess would either clip it away or
        // waste the depth range on empty space.
        let far = track_model.radius * 4.0;
        let supported = mesh_render::msaa_sample_counts();
        let asked = msaa;
        let msaa = asked.within(&supported);
        if msaa != asked {
            log::warn!("MSAA {asked} is not available on this device; drawing with {msaa}");
        }
        let sample_count = msaa.samples();
        let scene_depth = mesh_render::Depth::Scene;
        // See `hd_chain::build`'s own doc comment for what this chain is and
        // why `format` comes back shadowed.
        let (hd, format, caller_format) = hd_chain::build(device, format, size, hd_bloom);
        // What the scene target stores, which every pipeline drawing into it is
        // built for: HD's chain says (`oag_display::scene_store::SceneStore`).
        let (omega, format) = hd_chain::build_omega(
            device,
            format,
            caller_format,
            hd.is_some(),
            size,
            omega_tonemap,
        );
        let (wo, format) = hd_chain::build_wo(
            device,
            format,
            caller_format,
            hd.is_some() || omega.is_some(),
            size,
            wo_composite,
        );
        // What the scene target stores, which every pipeline drawing into it is
        // built for: HD's chain or 2048's says (`oag_display::scene_store::SceneStore`).
        let store = hd_chain::store(hd.as_ref(), omega.as_ref(), wo.is_some());
        let targets = early::Targets {
            format,
            store,
            anisotropy,
            sample_count,
        };
        // **The Zone stage's own texture, bound once per model.** The showing
        // stage's `zoneModeTrack<n>.gtf`, which `mesh.wgsl` samples at
        // `zoneColourTint.xy * (1 - meshUV)` wherever the material's albedo is
        // pure black - see `mesh_render::Zone`. `None` outside a Zone race, or
        // on a title with no located set, and then the shader's own
        // `zone.enabled` is zero too and nothing is added.
        //
        // **Bound at build time, so it does not follow a stage change.** HD
        // does step stages mid-race now, and the original publishes a
        // `zoneTexInner`/`zoneTexOuter` pair the way it publishes the colour
        // sets - but re-binding every drawable's scene group mid-race is
        // machinery this has no caller for yet, so a stage step moves the
        // two colour sets over the opening stage's texture. Stated on
        // `docs/rendering/hd-zone-recolour.md` as open.
        let zone_art = zone_grade
            .as_ref()
            .map_or(mesh_render::zone::StageArt::NONE, |grade| {
                grade.stage_art_pair()
            });
        let zone_art = &zone_art;
        // **Built for every race, whatever the setting says**, and bound by
        // every drawable: `Scene::shadow.strength` at zero is what makes it
        // inert, so the shadow row applies live without rebuilding a pipeline.
        // A caller that never casts pays one megabyte and a cleared pass.
        crate::stages::checkpoint()?;
        let crate::shadow::Assets {
            silhouettes: shadows,
            hulls: shadow_hulls,
            ship_axis: ship_shadow_axis,
            resolution,
            hull_shade,
            occlusion_clear,
            occlusion_box,
        } = shadows;
        let shadow_resolution = oag_render::shadow::map::Resolution::scaled(resolution.scale());
        let shadow_map = oag_render::shadow::map::Map::with_lamp_layer(
            device,
            shadow_resolution,
            track_model.spot_lights.is_some(),
        );
        let spots = track_model.spot_lights.as_deref().map(|set| {
            let lamps = crate::spot_lights::lamps(set);
            let maps = oag_render::shadow::lamp::Maps::new(device, shadow_map.depth_texture());
            frame::lamp_shadow::SpotRig::new(lamps, maps)
        });
        let mut sun_occlusion = oag_render::shadow::occlusion::Maps::new(
            device,
            &mesh_render::material_bind_group_layout(device),
            crate::shadow::mask_law(hull_shade),
        );
        sun_occlusion.set_clear(occlusion_clear);
        sun_occlusion.set_box_fit(crate::shadow::box_fit(occlusion_box));
        // The circuit's baked environment probes, blended per craft each frame: only a
        // circuit that ships them (Wipeout HD's) has an array to bind.
        let env_probes = probes
            .hd
            .map(|probes| crate::env_probes::EnvProbes::new(device, probes));
        let sh_ambient = probes
            .sh
            .map(|hull| crate::sh_probes::ShAmbient::new(device, hull));
        let light_select = crate::light_select::LightSelect::new(device, &track_model.light_bounds);
        let spot_lights = crate::spot_lights::words(track_model.spot_lights.as_deref());
        // The circuit's sky as the engine's `paraboloidReflectionTex`, for the materials that read it.
        // A mesh sky (Pulse's, Pure's) has no map of its own: one is cast out of it only where
        // the track's water reads the sky (`mesh::vex_water`).
        // 2048 ships the map baked beside the circuit, and the track model carries it.
        let sky_probe = track_model
            .sky_reflection
            .as_ref()
            .map(|map| map.to_vec())
            .or_else(|| {
                sky_model.as_ref().and_then(|sky| {
                    mesh::sky_paraboloid::from_sky(sky).or_else(|| {
                        mesh::vex_water::is_tagged(&track_model)
                            .then(|| mesh::sky_paraboloid::from_mesh(sky))
                            .flatten()
                    })
                })
            })
            .map(|map| mesh_render::upload_sky_probe(device, queue, &map));
        let shadow_maps = mesh_render::ShadowMaps {
            coverage: Some(shadow_map.view()),
            depth: Some(shadow_map.depth_view()),
            occlusion: Some(sun_occlusion.view()),
            self_shadow: Some(sun_occlusion.self_shadow().view()),
            behind_glass: None,
            env_probes: env_probes
                .as_ref()
                .map(crate::env_probes::EnvProbes::view)
                .or_else(|| {
                    sh_ambient
                        .as_ref()
                        .and_then(crate::sh_probes::ShAmbient::env_view)
                }),
            sh_probes: sh_ambient.as_ref().map(crate::sh_probes::ShAmbient::buffer),
            light_select: light_select
                .as_ref()
                .map(crate::light_select::LightSelect::buffer),
            sky_probe: sky_probe.as_ref(),
            spot_table: spot_lights.as_deref(),
        };
        crate::stages::checkpoint()?;
        // Single-sampled whatever the race draws at: the target is its own attachment.
        let behind_glass = behind_glass::Target::build(
            device,
            queue,
            behind_glass,
            (sky_model.as_ref(), &track_model),
            mesh_render::BuildOptions {
                sample_count: 1,
                ..targets.written(zone_art, shadow_maps)
            },
        )?;
        crate::stages::checkpoint()?;
        oag_assets::load_trace::phase("scene: sky, track shine, caustics");
        let sky_dome = sky_model
            .as_ref()
            .is_some_and(|model| model.label == mesh::sky_cube::ZONE_DOME_LABEL)
            .then(|| SkyDome {
                store,
                written: std::cell::Cell::new(None),
            });
        let sky = sky_model
            .filter(|model| !model.indices.is_empty())
            .map(|model| Drawable::new(device, queue, model, targets.sky(zone_art, shadow_maps)))
            .transpose()?;
        crate::stages::checkpoint()?;
        let measured_mask = track_model.stamps_glow; // see `bloom` below
        let ps2_mask = measured_mask && track_model.glow_by_texel;
        let track_shine = shine::TrackShine::build(
            device,
            queue,
            &track_model,
            format,
            store,
            anisotropy,
            sample_count,
            zone_art,
            shadow_maps,
        )?;
        let track_caustic = caustic::TrackCaustic::build(
            device,
            queue,
            &track_model,
            format,
            store,
            anisotropy,
            sample_count,
            zone_art,
            shadow_maps,
        )?;
        crate::stages::checkpoint()?;
        if let Some(unit) = oag_mesh::mesh::debug_tint_requested() {
            let colours = track_model.debug_tint_blended(unit);
            log::debug!(
                "OAG_DEBUG_TINT_BLENDED: {colours} colour(s) over the circuit's blended list"
            );
        }
        let placeholders = oag_mesh::gantry::placeholder_texture_slots(&track_model);
        let underwater_fog = track_model
            .caustic
            .underwater_fog
            .unwrap_or(oag_mesh::mesh::TrackFog::NONE);
        oag_assets::load_trace::phase("scene: track drawable");
        let mut track = Drawable::new(
            device,
            queue,
            track_model,
            targets.track(
                zone_art,
                // The circuit's glass reads the behind-the-glass target.
                mesh_render::ShadowMaps {
                    behind_glass: behind_glass.as_ref().map(behind_glass::Target::colour),
                    ..shadow_maps
                },
            ),
        )?;
        crate::stages::checkpoint()?;
        let zone_equaliser = crate::zone_equaliser::bind_into(
            device,
            queue,
            &mut track,
            &placeholders,
            &zone_equaliser,
            zone_equaliser_bars,
        )
        .map(std::cell::RefCell::new);
        let adverts = if adverts.is_empty() {
            None
        } else {
            let mut cards =
                crate::adverts::Cards::new(device, queue, adverts, anisotropy, advert_quality)?;
            cards.bind_into(device, queue, &mut track, &placeholders);
            Some(cards)
        };
        let video_screens = screens.map(|s| s.bind_into(device, queue, Some(&mut track)));
        // One per grid slot, each drawing **its own team's hull**. Built up
        // front rather than on demand, because a `Drawable` needs the device
        // and the pass does not have it. A grid shorter than `GRID_SLOTS`
        // liveries repeats the last one rather than panicking - `livery::load`
        // returns one per slot, so that is a defensive floor and not a path
        // any caller takes.
        oag_assets::load_trace::phase("scene: craft");
        let mut ships = Vec::with_capacity(GRID_SLOTS as usize);
        // Drawn under `ship_scene` (`scene/frame.rs`): the scope's light, no Zone.
        cache_scope.craft(true);
        for slot in 0..GRID_SLOTS as usize {
            crate::stages::checkpoint()?;
            let livery = &liveries[slot.min(liveries.len().saturating_sub(1))];
            ships.push(Drawable::new(
                device,
                queue,
                livery.hull.clone(),
                targets.craft(zone_art, shadow_maps),
            )?);
        }
        cache_scope.craft(false);
        crate::stages::checkpoint()?;
        oag_assets::load_trace::phase("scene: collision, pads, gantry");
        let written = || targets.written(zone_art, shadow_maps);
        let collision = collision_model
            .map(|model| Drawable::new(device, queue, model, written()))
            .transpose()?;
        let pad_drawable = |model: Option<Model>| {
            model
                .filter(|model| !model.indices.is_empty())
                .map(|model| Drawable::new(device, queue, model, written()))
                .transpose()
        };
        crate::stages::checkpoint()?;
        let pads = pad_drawable(pad_model)?;
        // `World_CollectNodeLists` clears the node's own visibility bit
        // whenever `g_weapons_enabled` is `0`, which the front end forces for
        // time trial, speed lap and Zone alike - see `Mode::weapons_enabled`.
        // **The same predicate gates the trigger** (`SimRace::test_weapon_pads`),
        // deliberately: in the original both come from that one global, so a
        // pad that draws is a pad that can be crossed and there is no mode
        // where one is true and the other is not.
        // The geometry is still decoded and still in
        // `Loaded` either way (`the_weapon_pads_are_drawn_where_they_trigger`
        // checks the decode, not the mode), so this is the one place that
        // decision turns into "never uploaded to the GPU at all" rather than
        // "decoded, then hidden" - closer to what clearing a visibility bit
        // before the submit pass actually does than a flag checked at draw
        // time would be.
        let weapon_pads = if weapons_on {
            pad_drawable(weapon_pad_model)?
        } else {
            None
        };
        // The start gantry, already measured onto its mount by `race::gantry`.
        crate::stages::checkpoint()?;
        let gantry = gantry
            .map(|placed| {
                gantry::Gantry::new(
                    device,
                    queue,
                    placed,
                    format,
                    store,
                    anisotropy,
                    sample_count,
                    shadow_maps,
                )
            })
            .transpose()?;
        crate::stages::checkpoint()?;
        let flare_origins = (0..GRID_SLOTS as usize)
            .map(|slot| liveries[slot.min(liveries.len().saturating_sub(1))].flare_origins)
            .collect();
        let (boost, boost_uv_transforms, flares, flare_spikes) = boost_flare::build(
            device,
            queue,
            liveries,
            format,
            store,
            anisotropy,
            sample_count,
            scene_depth,
            zone_art,
            shadow_maps,
        )?;
        // **A PS2 plume reaches none of that**: its four batches carry no
        // `0x0700` class bit, so they land in `Model::draws` and `draw` would
        // submit them through the opaque pipeline. `frame` calls
        // `Drawable::draw_additive` for the plume instead, which puts every
        // list on `ADDITIVE_BLEND` - the same equation the PSP plume's own
        // `0x200` batches already select, so the two discs share one blend.
        // That is a **model-scoped override, not a decode**, and the reference
        // frame that justifies it plus the PS2 dispatch still unfollowed are
        // both on `draw_additive`. The `pass_mask & 0xc0` glow-mask stamp is a
        // separate and still-standing read, and it is why `GlowMask::Written`
        // below is right on both discs. See
        // `docs/ghidra/functions/ps2-pulse-eu/batch-draw-state.md`.

        // The shield shell, on the plume's own additive pipeline. Both models'
        // textures carry the artists' `_ADD` suffix - `pulse_shield_test_ADD`
        // here, `pulse_boost2_ADD` there - which is what says they share a
        // blend, and the shell's whole look is a bright surface over the hull
        // rather than a surface that occludes it.
        //
        // **`Written` is a reading, not a recovered draw path**, and on Pulse
        // PSP it does not apply: the shell is `Model::stamps_glow` there, so its
        // own batches decide, and a transparent batch without `0xc0` writes no
        // mask - the stencil rule measured on docs/rendering/glow-mask.md.
        // Other sources keep it in the mask, as a shield is one of the frame's
        // brightest things; the shell's own GE state has not been read.
        crate::stages::checkpoint()?;
        oag_assets::load_trace::phase("scene: shields, wrecks, plumes");
        let slots = per_slot::Build {
            device,
            queue,
            liveries,
            format,
            store,
            anisotropy,
            sample_count,
            zone_art,
            shadow_maps,
        };
        let shield = slots.drawables(
            |l| l.shield.clone(),
            mesh_render::lower_blend_state(exhaust::BLEND),
            scene_depth,
            mesh_render::ShadowReceiver::Mapped,
        )?;
        // The cockpit sphere, on the shell's own pipeline: same additive blend,
        // same glow mask, same argument. One rather than eight - a craft whose
        // camera is inside it is the player's, and there is one of those.
        crate::stages::checkpoint()?;
        let shield_cockpit = match shield_cockpit.filter(|model| !model.indices.is_empty()) {
            Some(model) => Some(Drawable::new(
                device,
                queue,
                model,
                targets.shield_cockpit(zone_art, shadow_maps),
            )?),
            None => None,
        };
        crate::stages::checkpoint()?;
        let absorb_overlay = [slots.absorb_overlays()?, slots.leach_overlays()?];
        let shine = slots.shines()?;
        let wrecks = wreck::Wrecks::build(&slots, scene_depth, zone_art)?;
        let zone_end = zone_end::ZoneEndDraws::build(&slots, scene_depth, zone_art)?;
        let ship_debris = ship_debris::ShipDebrisDraws::build(&slots, scene_depth, zone_art)?;
        let shell = |l: &oag_livery::Livery| l.absorb_shell.clone();
        let never = mesh_render::ShadowReceiver::Never;
        let absorb_shell = slots.drawables(
            shell,
            mesh_render::lower_blend_state(exhaust::BLEND),
            scene_depth,
            never,
        )?;
        // One per projectile slot - the Rocket's, the Mine's, the Bomb's,
        // the Cannon round's, the Plasma blast's and the Bomb blast's -
        // built the same way, see `weapon_models::build_all`. A laid mine's
        // hull is opaque too, so every one takes the ordinary transparent
        // blend and protected glow mask the ships take.
        oag_assets::load_trace::phase("scene: weapon models");
        let (rockets, mines, bombs, cannon_rounds, plasma_blast, bomb_blast) =
            weapon_models::build_all(
                device,
                queue,
                weapon_models::WeaponSources {
                    rocket: rocket_model,
                    mine: mine_model,
                    bomb: bomb_model,
                    cannon: cannon_model,
                    plasma_blast: plasma_blast_models,
                    bomb_blast: bomb_blast_models,
                },
                targets.written(zone_art, shadow_maps),
            )?;
        // The LeachBeam's own ball, HD only: one drawable per pool entry, since each
        // live locked beam carries its own ball (`Race::leach_ball_model_matrix`).
        // Same transparent blend and protected glow mask every other weapon body
        // above takes - see `oag_fx::beam::hd_ball`'s own doc comment for what is
        // measured about this model's placement and what is chosen.
        let mut leach_ball = Vec::new();
        if let Some(model) = leach_ball_model.filter(|model| !model.indices.is_empty()) {
            for _ in 0..oag_weapons::projectile::leach_beam::POOL_SIZE {
                leach_ball.push(Drawable::new(device, queue, model.clone(), written())?);
            }
        }
        // 64 is a stand-in size only, and only when the disc's own texture did not
        // decode; `load` has already reported that when it happens.
        crate::stages::checkpoint()?;
        oag_assets::load_trace::phase("scene: exhaust, sparks, beams, shadow, post");
        let flare = flare.unwrap_or_else(|| FlareTexture::placeholder(64));
        let noise = noise.unwrap_or_else(|| FlareTexture::placeholder(64));
        // The ribbon's own blend where the title authors one, and the recovered
        // PSP preset's otherwise - see `Loaded::trail_blend`.
        let trail_blend = trail_blend.unwrap_or(exhaust::TRAIL_BLEND);
        let exhaust = std::cell::RefCell::new(oag_fx_render::exhaust::Pipeline::new(
            device,
            queue,
            format,
            store,
            &flare,
            &noise,
            trail_shape.as_ref(),
            trail_blend,
            sample_count,
            // The race pass carries the velocity attachment, so these
            // pipelines carry its (write-masked) second target - see
            // `mesh_render::Velocity`.
            mesh_render::Velocity::Write,
            !ps2_mask,
        ));
        let sparks = std::cell::RefCell::new(oag_fx_render::psys::Pipeline::with_lod_bias(
            device,
            format,
            store,
            sample_count,
            mesh_render::Velocity::Write,
            disc_lod_bias,
        ));
        let weapon_quads =
            weapon_quads::build(device, queue, format, store, cannon, liveries, sample_count);
        let beam = beam::build(
            device,
            queue,
            format,
            store,
            leach_beam_texture.as_ref(),
            sample_count,
        );
        crate::stages::checkpoint()?;
        let ribbons = ribbons::build(device, queue, format, store, &ribbon_textures, sample_count);
        // One silhouette per grid slot, in the same slot order the liveries
        // are in - `race::shadow::silhouettes` built them, and the load report
        // already said which slots got the disc's own image and which got the
        // generated falloff.
        let shadow_silhouette_count = shadows.len();
        let generated_silhouettes = shadows.iter().filter(|s| s.generated).count();
        crate::stages::checkpoint()?;
        let shadow = std::cell::RefCell::new(oag_render::shadow::Pipeline::new(
            device,
            queue,
            format,
            &shadows,
            sample_count,
            mesh_render::Velocity::Write,
        ));
        // A failure here is reported and dropped: a race without a bloom is
        // dimmer, not broken. The HD chain replaces this pass outright, and it
        // runs only over a mask stamped as Pulse PSP's is measured to be -
        // Pure's and the PS2's are not (docs/rendering/glow-mask.md).
        crate::stages::checkpoint()?;
        let bloom = match (hd.is_none() && omega.is_none() && measured_mask && !ps2_mask)
            .then(|| oag_post::bloom::Bloom::new(device, format))
            .transpose()
        {
            Ok(bloom) => bloom,
            Err(e) => {
                warn!("bloom unavailable ({e}) - the frame draws without it");
                None
            }
        };
        let ps2_bloom = match (hd.is_none() && omega.is_none() && ps2_mask)
            .then(|| oag_post::ps2_bloom::Ps2Bloom::new(device, format))
            .transpose()
        {
            Ok(bloom) => bloom,
            Err(e) => {
                warn!("PS2 bloom unavailable ({e}) - the frame draws without it");
                None
            }
        };

        // Built against the caller's own format: whichever chain runs, the
        // frame this pass reads is the one already encoded into the caller's
        // view - after the HD chain's encode, after the PSP bloom's
        // composite. A failure is reported and dropped the way the bloom's
        // is: a race without motion blur is a sharper race, not a broken one.
        // See `Self::motion_blur` for why this is not gated on the setting.
        let motion_blur = match oag_post::motion_blur::MotionBlur::new(device, caller_format) {
            Ok(pass) => Some(std::cell::RefCell::new(pass)),
            Err(e) => {
                warn!("motion blur unavailable ({e}) - the frame draws without it");
                None
            }
        };

        crate::stages::checkpoint()?;
        let depth = depth_texture(device, size, sample_count);
        let velocity = motion::velocity_texture(device, size, sample_count);
        let msaa_color = msaa_color_texture(
            device,
            format,
            size,
            sample_count,
            transient_saves_memory(device),
        );
        debug!(
            "msaa colour target: transient saves memory on this adapter: {:?}",
            device.adapter_info().transient_saves_memory
        );
        let attachment_views = Attachments::new(&depth, &velocity, msaa_color.as_ref());
        oag_assets::load_trace::phase("scene: pipeline compiles");
        let (on_workers, waited) = cache_scope.finish_compiles();
        let (early_compiled, early_used) = cache_scope.early_counts();
        debug!(
            "race scene pipelines: {on_workers} compiled on workers, {waited} read before they were done; \
             {early_compiled} asked for by the load, {early_used} of them used"
        );
        let planned = cache_scope.planned();
        debug!(
            "race scene pipelines planned in the menus: {} not begun, {} still compiling",
            planned.untouched, planned.compiling
        );
        let (shader_calls, shader_hits) = cache_scope.shader_counts();
        let (texture_calls, texture_hits) = cache_scope.texture_counts();
        let build_cache = cache_scope.pipeline_counts();
        let foliage_recipes = cache_scope.deferred_foliage();
        let lod_biased = cache_scope.lod_biased_pipeline_counts();
        if disc_lod_bias != 0.0 {
            debug!(
                "race scene texture LOD bias {disc_lod_bias}: {} of {} distinct pipelines that read it",
                lod_biased.0, lod_biased.1
            );
        }
        debug!(
            "race scene build cache: shader {shader_hits}/{shader_calls} reused, pipeline \
             {}/{} reused ({} distinct built), texture upload {texture_hits}/{texture_calls} reused",
            build_cache.1, build_cache.0, build_cache.2
        );
        let mut scene = Self {
            scene_blocks: SceneBlocks::new(device, queue),
            uniform_blocks: UniformBlocks::new(device),
            upload_staging: std::cell::RefCell::default(),
            build_cache,
            foliage_recipes,
            lod_biased,
            disc_lod_bias,
            bloom,
            ps2_bloom,
            bloom_pending: std::cell::Cell::new(false),
            bloom_off: std::cell::Cell::new(false),
            glow_eye: std::cell::Cell::new(None),
            scene_blur: std::cell::Cell::new(0.0),
            bloom_under_hud: std::cell::Cell::new(false),
            closing: std::array::from_fn(|_| std::cell::Cell::new([Some(CallerPass::Hud), None])),
            bloom_views: std::cell::RefCell::new(Vec::new()),
            layer: std::cell::Cell::new(viewports::Layer::Whole),
            view_resolves: std::cell::Cell::new(true),
            effects_after: Default::default(),
            flaps_stowed: std::cell::Cell::new([true; oag_gameplay::MAX_SHIPS]),
            boost_zoom: hd_chain::BoostZoom::new(caller_format),
            photo_fx: photo_fx::PhotoFxPass::new(caller_format),
            hd,
            omega,
            wo,
            motion_blur,
            blur_half: std::cell::Cell::new(false),
            squeeze: std::cell::Cell::new(1.0),
            band_levels: std::cell::Cell::new([0.0; 16]),
            music_level: std::cell::Cell::new(0.0),
            velocity,
            histories: (0..motion::HISTORY_COUNT)
                .map(|_| motion::History::default())
                .collect(),
            history: std::cell::Cell::new(0),
            stereo_eye: std::cell::Cell::new(None),
            split_live: std::cell::Cell::new(false),
            split_blur_reads: std::cell::Cell::new(false),
            split_views: std::cell::RefCell::default(),
            split_frame: std::cell::Cell::new(0),
            seat_drawn: Default::default(),
            split_recording: std::cell::Cell::new(Recording::default_for_target()),
            split_logs: std::cell::RefCell::default(),
            split_upload: std::cell::RefCell::default(),
            track,
            spots,
            visibility,
            ships,
            boost,
            flares,
            flare_spikes,
            flare_origins,
            shield,
            shield_cockpit,
            absorb_overlay,
            shine,
            wrecks,
            zone_end,
            ship_debris,
            track_shine,
            track_caustic,
            anim_clock: std::cell::Cell::new(0.0),
            absorb_shell,
            rockets,
            mines,
            bombs,
            cannon_rounds,
            plasma_blast,
            bomb_blast,
            leach_ball,
            boost_uv_transforms,
            collision,
            sky,
            pads,
            weapon_pads,
            gantry,
            adverts,
            video_screens,
            behind_glass,
            fog_volumes,
            light,
            env_probes,
            sh_ambient,
            light_select,
            authored_fog,
            underwater_fog,
            zone_grade,
            exhaust,
            weapon_quads,
            clouds: clouds::Clouds::build(device, queue, format, store, sample_count, cloud_layer),
            mist: std::cell::RefCell::new(None),
            pass_format: format,
            mod_shaders: std::cell::RefCell::new(None),
            portal: std::cell::RefCell::new(None),
            big_screen: None,
            portal_engine: std::cell::Cell::new(None),
            lens_flare: std::cell::RefCell::new(None),
            sun_flare: std::cell::RefCell::new(None),
            wakes: std::cell::RefCell::new(None),
            falls: std::cell::RefCell::new(None),
            bursts: std::cell::RefCell::new(None),
            beam,
            ribbons,
            sparks,
            shadow,
            shadow_map: std::cell::RefCell::new(shadow_map),
            shadow_resolution,
            generated_silhouettes,
            shadow_silhouette_count,
            generated_silhouettes_said: std::cell::Cell::new(false),
            shadow_gathered: Default::default(),
            hull_cache: Default::default(),
            zone_vis_written: Default::default(),
            zone_equaliser,
            sky_dome,
            view_lists: Default::default(),
            shadow_rank: Default::default(),
            frame_work: Default::default(),
            reuse_frame_work: std::cell::Cell::new(false),
            second_eye_frustum: std::cell::Cell::new(None),
            sun_occlusion: std::cell::RefCell::new(sun_occlusion),
            hull_shade,
            sun_occlusion_shade: std::cell::Cell::new(hull_shade),
            shadow_hulls,
            ship_shadow_axis,
            scratch: std::cell::RefCell::default(),
            depth,
            msaa_color,
            attachment_views,
            msaa,
            far,
            ghost: ghost::Ghosts::default(),
        };
        scene.share_scene_blocks(device);
        scene.share_uniform_blocks(device);
        Ok(scene)
    }
}
