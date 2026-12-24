//! [`RaceView`]: everything a race carries only so it can be shown or heard.
//!
//! `Race` was one 97-field struct in which the world, the collision broadphase
//! and the opponents' drivers sat interleaved with a chase camera, four
//! particle libraries and a sound bank. The field doc comments already told
//! the two apart - forty-odd of them say "Render-only state" in so many words,
//! and `Race::state_hash` names the same set as the state it must not fold in.
//! Nothing in the type made the boundary checkable, though, so the only thing
//! keeping a renderer handle out of the simulation was that nobody had put one
//! there yet.
//!
//! Splitting the presentation half out first is what makes that boundary cost
//! nothing to verify: **not one field here appears in `Race::state_hash`**, so
//! moving them cannot move a hash, and the simulation half is then whatever is
//! left rather than a second judgement call.
//!
//! # What is here and what is not
//!
//! Here: the camera and its shake, the exhaust and its trails, the shield
//! bubble and the HUD flash it drives, every particle system and its seeds,
//! the *loaded* sound banks, the boost kick, the airbrake flap animation and the
//! lock-on reticle. The finished scoreboard is not here: it is the race's
//! [`Outcome`](crate::outcome::Outcome), beside `RaceSim`.
//!
//! Not here, deliberately: the cue vectors (`Race::cues`,
//! `Race::announcements`, `Race::class_announcements`). ADR-0018 calls a cue a
//! per-tick **output** of the simulation rather than presentation state, and
//! that is the reading this split keeps. They are produced by the tick and
//! drained by the caller; what plays them is the bank, and the bank is here.

use super::*;

/// The half of a race that exists to be looked at and listened to.
///
/// Held by [`Race`] as its `view` field, and read from outside the crate through
/// [`Race::view_state`]. Its tick-time methods take the [`SimRace`] they read as an
/// argument (see [`crate::stage`]). Every field is out of the determinism hash by
/// construction - see the module doc comment - so a change here can move a
/// picture and cannot move a race.
#[derive(Debug)]
pub struct RaceView {
    /// Which of the three perspectives is live. **Render-only state**, on `Race`
    /// rather than in `World` for the same reason [`Self::exhaust`] is - and here
    /// it is load-bearing rather than tidy: cycling the view mid-race must not
    /// move a determinism hash or a replay by a single bit. See
    /// [`oag_display::display::CameraView`] and
    /// `tests::cycling_the_camera_changes_no_simulation_state`.
    pub(super) camera_view: oag_display::display::CameraView,
    pub(super) camera: Chase,
    /// The followed craft's moves along the circuit ([`Race::move_to`]) as of the camera's
    /// last step: a change seats the camera behind the craft where it came out.
    pub(super) camera_jumps: u32,
    /// Where each craft in a transit is followed from. See [`super::transit_camera`].
    pub(super) transit_seats: [Option<super::transit_camera::Seat>; oag_gameplay::MAX_SHIPS],
    /// The previous tick's draw poses and the alpha a draw blends them by.
    /// See [`super::between_ticks`].
    pub(super) poses: super::between_ticks::Poses,
    /// How far each craft is drawn from where the simulation has it, while a
    /// reconciliation's jump glides out. View-only: see [`super::correction`].
    pub(super) correction: [Vec3; MAX_SHIPS],
    /// Whether a correction glides or is drawn where it lands.
    pub(super) correction_smoothing: bool,
    /// Each craft's drawn-hull shake, made on its first drawn tick; see [`super::hull_shake`].
    pub(super) hull_shake: [Option<super::hull_shake::Shake>; MAX_SHIPS],
    /// The title's shake law, `None` for a title without one.
    pub(super) hull_shake_law: Option<oag_title::hull_shake::HullShake>,
    /// What [`super::Race::drawn_model`]'s hull matrix is scaled by on top of the model's own `0.75`
    /// (`crate::camera::hull_draw_factor`).
    pub(super) hull_draw_factor: f32,
    /// Whether the shake runs ([`super::Race::set_hull_shake`]).
    pub(super) hull_shake_on: bool,
    /// Whether an impact shakes the camera; a demo's does not ([`super::Race::fly_as_demo`]).
    pub(super) camera_shake_on: bool,
    /// Whether the announcer voices a perfect lap or a new lap record; a demo's does not ([`super::Race::fly_as_demo`]).
    pub(super) lap_voices_on: bool,
    /// The run is to end on the next tick ([`super::Race::ask_end_session`]).
    pub(super) end_session_asked: bool,
    /// Whether other people's multiplayer tags are drawn ([`super::Race::set_player_tags`]).
    pub(super) player_tags_on: bool,
    /// The track's section-visibility rows, which gate a multiplayer tag by the viewer's section.
    pub(super) track_sections: Option<oag_vex::pvs::TrackPvs>,
    /// The seat's wall-contact effects: the camera shake, the collision sparks and
    /// what paces them. See [`ContactFx`](super::contact_fx::ContactFx).
    pub(super) contact: super::contact_fx::ContactFx,
    /// Each craft's craft-to-craft contact of this tick, set by `resolve_craft_pairs` and read
    /// by the seat's [`ContactFx`](super::contact_fx::ContactFx) the same tick.
    pub(super) pair_contacts: [Option<super::contact_fx::PairContact>; MAX_SHIPS],
    /// The attached collision spark of every craft no person flies, on a title that authors it
    /// looping. See [`FieldSparks`](super::field_sparks::FieldSparks).
    pub(super) field_sparks: super::field_sparks::FieldSparks,
    /// The frictionless records of this tick, for the one-shot no-damage spark. See
    /// [`FloorSparks`](super::floor_sparks::FloorSparks).
    pub(super) floor_sparks: super::floor_sparks::FloorSparks,
    /// Render from this pose instead of [`Self::camera`]. See [`CameraOverride`].
    pub(super) camera_override: Option<CameraOverride>,
    /// The authored field of view a capture imposes with the chase camera kept. See
    /// [`crate::Options::fov_override`].
    pub(super) fov_override: Option<f32>,
    /// The HUD's race state imposed on the primary readout. See [`crate::CaptureHud`].
    pub(super) capture_hud: Option<crate::CaptureHud>,
    /// Whether the HUD stays hidden until the race is released
    /// (`oag_title::RaceDefaults::hud_waits_for_go`).
    pub(super) hud_waits_for_go: bool,
    /// Whether looking back takes the HUD off (`oag_title::RaceDefaults::look_back_hides_hud`).
    pub(super) look_back_hides_hud: bool,
    /// The song-name marquee ([`crate::now_playing`]), when the title authors one.
    pub(super) now_playing: Option<crate::now_playing::View>,
    /// Seconds added to the world meshes' animation clock. See [`crate::Options::world_clock_offset`].
    pub(super) world_clock_offset: f32,
    /// See [`crate::Options::gantry_seconds`].
    pub(super) gantry_seconds: Option<f32>,
    /// See [`crate::Options::flame_seconds`].
    pub(super) flame_seconds: Option<f32>,
    /// The circuit's pre-race flyby, `None` where it has none or a pose was imposed. See
    /// [`super::intro_camera`].
    pub(super) intro: Option<super::intro_camera::IntroCamera>,
    /// The spectator director that flies the camera behind the end-race panels, `None` on a
    /// title it was not read for. See [`super::finish_camera`].
    pub(super) finish_camera: Option<super::finish_camera::FinishCamera>,
    /// Whether the director runs from the race's first tick, not after the player's finish: an
    /// attract demo's camera ([`super::Race::fly_as_demo`]).
    pub(super) spectates_from_start: bool,
    /// An attract demo's chase camera moving between craft ([`super::demo_follow`]).
    pub(super) demo_follow: Option<super::demo_follow::DemoFollow>,
    /// Photo mode's camera while it is open. See [`super::photo`].
    pub(super) photo: Option<super::photo::Photo>,
    /// The picture controls of a saved shot drawn again, with photo mode closed.
    pub(super) picture: Option<super::photo::FixedPicture>,
    /// How many times a viewer has put the race back to another tick
    /// ([`Race::restore_for_viewing`]): each is a cut, so the motion blur and a temporal
    /// upscaler do not read the jump as motion ([`crate::RaceView::camera_cuts`]).
    pub(super) restores: u32,
    /// The external block the chase camera is currently flying, which is
    /// whichever of [`Self::chase_far`] / [`Self::chase_close`]
    /// [`Self::camera_view`] names. Kept as its own field rather than looked up
    /// per use, so every consumer reads one thing and cannot pick the wrong
    /// block.
    pub(super) chase_params: ChaseParams,
    /// `<ExternalCameraFar>`, kept so a view change can swap it back in.
    pub(super) chase_far: ChaseParams,
    /// `<ExternalCameraClose>`.
    pub(super) chase_close: ChaseParams,
    /// The extra views of a split-screen race; empty and inert with one view.
    /// See [`super::viewpoint`].
    pub(super) viewpoints: super::viewpoint::Viewpoints,
    /// `<InternalCamera>`: the cockpit view, which has no spring and so no state
    /// of its own beside these five numbers.
    pub(super) internal_params: InternalParams,
    /// `<BackwardCamera>`: the look-back view, rigid like the cockpit.
    pub(super) backward_params: oag_render::camera::backward::BackwardParams,
    /// Whether each seat, by slot, is holding the look-back button this frame. Render-only,
    /// like [`Self::camera_view`]: the original's simulation never reads the button
    /// (`docs/ghidra/functions/psp-pulse-usa/look-back.md`). The player's own view reads its
    /// slot, a split screen's extra views theirs, as the HD family selects each seat's own
    /// `local player%d backward tripod`. See [`Self::looking_back`].
    pub(super) look_back: [bool; MAX_SHIPS],
    /// Each press and release of [`Self::look_back`], by slot: a cut, like a respawn. See
    /// [`Self::camera_cuts`].
    pub(super) look_back_cuts: [u32; MAX_SHIPS],
    /// Each craft's exhaust animation state, advanced on the simulation tick.
    ///
    /// **One per racer, slot 0 the player's**, because the original runs
    /// `Exhaust_Update` per craft: a flare, a ribbon and a boost plume belong to
    /// the craft that is burning, not to the race. Indexed by ship slot, so
    /// `exhaust[n]` and `world.ships[n]` are the same craft; entries past
    /// `world.ship_count` are simply never advanced.
    ///
    /// Here rather than in `World` for the same reason [`Chase`] is: it is
    /// render-only state, so it must not enter a snapshot a replay or a
    /// determinism hash reads. `physics/src/probe.rs` destructures `ShipState`
    /// exhaustively on purpose, and adding a visual field there would move the
    /// pinned hashes for no reason.
    pub(super) exhaust: [Exhaust; MAX_SHIPS],
    /// HD/Fury's zoom-streak pulses, stepped once a tick; `None` on a title with
    /// no ring. Render-side only, like [`Self::exhaust`]. See [`crate::zoom`].
    pub(super) zoom: Option<oag_post::hd_zoom::Pulse>,
    /// Whether [`Self::zoom`] is HD's ring borrowed by a title that has none of its
    /// own, drawn by the scene's host pass. See [`crate::zoom`].
    pub(super) zoom_borrowed: bool,
    /// The flicker's generators, deliberately **not** `world.rng`.
    ///
    /// The exhaust draws two random numbers per tick. Taking them from the
    /// simulation's generator would make the picture change what the simulation
    /// does next - the determinism rules exist to prevent exactly that. Seeded, so
    /// a capture at tick *n* is still reproducible.
    ///
    /// **One stream per craft** rather than one shared stream drawn from eight
    /// times a tick, for two reasons: a shared stream makes slot 0's flicker
    /// depend on how many opponents the mode fields, which would break every
    /// capture taken against a single-craft race, and it couples eight flares
    /// that should be independent. See [`exhaust_seed`].
    pub(super) exhaust_rng: [Rng; MAX_SHIPS],
    /// Wipeout HD's exhaust states. Render-only; see `oag_fx::exhaust::hd`.
    pub(super) hd_trail: [exhaust::hd::Tube; MAX_SHIPS],
    pub(super) hd_trail_active: bool,
    /// Slots whose craft lays no ribbon: 2048's own roster. Its [`Self::hd_trail`] is never fed, so
    /// it draws nothing and no craft can fly into it
    /// (`docs/ghidra/functions/vita-2048-eu-v104/exhaust.md`, "The trail of a native craft").
    pub(super) no_ribbon: [bool; MAX_SHIPS],
    /// The wake each native 2048 craft lays instead; `None` where the craft or the title has none.
    pub(super) wakes: [Option<Box<exhaust::wake::Wake>>; MAX_SHIPS],
    pub(super) hd_trail_red: [f32; MAX_SHIPS],
    /// The PSP-preset ribbon draws by the PS2's law; see [`crate::RaceView::trail_law`].
    pub(super) ps2_trail: bool,
    /// Whether a Plasma detonation plays Wipeout HD's own three-model scale
    /// ease rather than Pulse's baked anim-time scrub. See
    /// `options::ViewSetup::hd_plasma_blast`.
    pub(super) hd_plasma_blast: bool,
    /// See `options::ViewSetup::plasma_blast_law`.
    pub(super) plasma_blast_law: Option<oag_title::weapons::PlasmaBlastLaw>,
    /// See `options::ViewSetup::disruptor_halo_law`.
    pub(super) disruptor_halo_law: Option<oag_title::weapons::DisruptorHalo>,
    /// Live Disruptor explosion halos, one per [`blast_models::PLASMA_BLAST_SLOTS`].
    pub(super) disruptor_halos:
        [Option<blast_models::DisruptorHaloBlast>; blast_models::PLASMA_BLAST_SLOTS],
    /// See `options::ViewSetup::disruptor_craft_law`.
    pub(super) disruptor_craft_law: Option<oag_title::weapons::DisruptorCraftFx>,
    /// Each craft's live on-craft Disruptor effect, by slot.
    pub(super) disruptor_craft: [Option<blast_models::DisruptorCraftBlast>; MAX_SHIPS],
    /// See `options::ViewSetup::pulse_laid_pose`.
    pub(super) pulse_laid_pose: bool,
    /// See `options::ViewSetup::laid_pose_scaled`.
    pub(super) laid_pose_scaled: bool,
    /// See `options::ViewSetup::laid_mine_spins_upright`.
    pub(super) laid_mine_spins_upright: bool,
    /// The weapon detonations' full-screen wash; `Some` on Pulse's PSP
    /// source alone - see `options::ViewSetup::screen_flash`.
    pub(super) screen_flash: Option<oag_fx::flash::ScreenFlash>,
    /// See `options::ViewSetup::craft_blast_carry`.
    pub(super) craft_blast_carry: bool,
    /// See `options::ViewSetup::plasma_head_unscaled`.
    pub(super) plasma_head_unscaled: bool,
    /// See `options::ViewSetup::bomb_effects`.
    pub(super) bomb_effects: Option<oag_title::BombEffects>,
    /// See `options::ViewSetup::mine_glow`.
    pub(super) mine_glow: Option<oag_title::MineGlow>,
    /// The live shockwave rings, `None` on a title that draws none.
    pub(super) shockwaves: Option<super::shockwaves::Pool>,
    /// The velocity a craft blast on this slot carries instead of the craft's, see
    /// [`crate::Race::force_struck_velocity`].
    pub(super) forced_blast_velocity: Option<(usize, oag_core::math::Vec3)>,
    /// The washes a craft's state edges start - see `race::craft_flash`.
    pub(super) craft_flashes: super::craft_flash::CraftFlashes,
    /// A Zone craft's end: the death shell and the debris - see `race::zone_end`.
    pub(super) zone_end: super::zone_end::ZoneEndFx,
    /// The pieces an ordinary craft breaks into - see `race::ship_debris`.
    pub(super) ship_debris: super::ship_debris::ShipDebrisFx,
    /// The explosion and sparks a craft throws as it goes out - see
    /// `race::wreck_fx`.
    pub(super) wreck_fx: super::wreck_fx::WreckFx,
    /// The camera the player is cut to when their craft goes out - see
    /// `race::destroy_camera`.
    pub(super) destroy_camera: super::destroy_camera::DestroyCamera,
    /// See `ViewSetup::absorb_burst`.
    pub(super) absorb_burst: Option<oag_title::Burst>,
    /// See `ViewSetup::absorb_anchors`.
    pub(super) absorb_anchors: Vec<Vec<Vec3>>,
    /// Every absorb burst scheduled or still playing - see
    /// `RaceView::advance_absorb_bursts`.
    pub(super) absorb_bursts: Vec<super::absorb::PendingAbsorb>,
    /// How many of them have started, ever - a count the tests read, since
    /// the stage's own is shared with every other effect in the race.
    pub(super) absorb_started: u32,
    /// The hit sparks a landed weapon hit throws - see `race::hit_sparks`.
    pub(super) hit_sparks: super::hit_sparks::HitSparks,
    /// The static a weapon hit throws over the cockpit view, on a title that
    /// draws one - see `race::cockpit_hit`.
    ///
    /// Boxed: a race is copied about on the stack more times than a test thread's 2 MiB
    /// allows for another hundred bytes (`correction::smoothing_changes_the_picture_and_not_the_hash`
    /// overflowed at its edge).
    pub(super) cockpit_hit: Option<Box<super::cockpit_hit::CockpitHit>>,
    /// HD's damage smoke after a weapon hit - see `race::damage_fx`.
    pub(super) damage_fx: super::damage_fx::DamageFx,
    /// Seconds since each craft's last pickup absorb, `None` once past the
    /// hull overlay's window - `craft+0x830 - craft+0x878` in the original.
    pub(super) absorb_overlay: [Option<f32>; MAX_SHIPS],
    /// HD's absorb shell fade per craft, `craft+0x7a50..+0x7a5c` - see
    /// `oag_fx::absorb_shell`.
    pub(super) absorb_shell: [oag_fx::absorb_shell::AbsorbShell; MAX_SHIPS],
    /// The tick of each craft's last Zone Battle ABSORB that [`RaceView::play_zone_absorbs`] has
    /// played.
    pub(super) zone_absorbs_seen: [Option<u64>; MAX_SHIPS],
    /// Origin-to-nozzle distance per craft, world units - the trail-hit reach.
    pub(super) hull_reach: [f32; MAX_SHIPS],
    /// `--trail-sparks`: see [`crate::RaceView::force_trail_sparks`].
    pub(super) trail_sparks: bool,
    /// [`ViewSetup::campaign_event`]: what the HUD's `RaceXPTxt` and `ObjectiveTxt` ask.
    pub(super) campaign_event: bool,
    /// [`ViewSetup::score_pass`].
    pub(super) score_pass: Option<u32>,
    /// [`ViewSetup::zone_target`].
    pub(super) zone_target: Option<u32>,
    /// The campaign cell's gold, silver and bronze targets, for the Detonator HUD's medal
    /// widgets ([`crate::Race::set_medal_targets`]). `None` outside a campaign cell.
    pub(super) medal_targets: Option<oag_tables::race_campaign::MedalTargets>,
    /// The difficulty [`Self::medal_targets`] are for.
    pub(super) medal_rung: oag_tables::race_campaign::Difficulty,
    /// Who is inside whose trail, one bit per intruder; level, not edge.
    pub(super) trail_inside: [u8; MAX_SHIPS],
    /// Per owner, the intruders whose mod burst sits out this tick: see
    /// [`crate::RaceView::trail_hit_due`].
    pub(super) trail_hit_rest: [u8; MAX_SHIPS],
    pub(super) hd_flame: [exhaust::hd::Flame; MAX_SHIPS],
    pub(super) hd_sprite: [exhaust::hd::Sprite; MAX_SHIPS],
    /// Per slot, the law [`Self::hd_sprite`]'s glow switched on by; `None` where it is on
    /// from the first frame.
    pub(super) flare_delays: Vec<Option<oag_title::flare::StartDelay>>,
    /// Each craft's shield shell animation, when one is up.
    ///
    /// Render-only for the reason [`Self::exhaust`] is: the *simulation* half of
    /// a fired Shield is `oag_physics::ShipState::shield_pickup_timer`, which is
    /// hashed, and this is only the swell and flicker riding on it. Per craft
    /// because the original's shield object hangs off the ship entity. See
    /// [`oag_render::shield`].
    pub(super) shield: [ShipShield; MAX_SHIPS],
    /// Whether the player's shield was up on the previous tick.
    ///
    /// The latch behind `shieldactive`'s rising edge. Kept here rather than in
    /// the audio layer so that every cue *edge* is raised from one place - see
    /// [`Race::tick`] - and out of the hash like the rest of this group.
    pub(super) shield_was_up: bool,
    /// Each slot's HUD bar state: the shield bar's flash and blink, HD's twin of
    /// them, 2048's lagging bar and thrust chase, and a display-only reticle for
    /// a split-screen view. Indexed by slot; the primary slot's is the one the
    /// full-screen HUD reads. See [`super::slot_hud`]. Render-side, out of the hash.
    pub(super) huds: [super::slot_hud::SlotHud; MAX_SHIPS],
    /// Whether a craft-to-craft contact resolved on `slot` last tick and no shield
    /// swallowed it: the pair path's twin of the wall's `craft+0x860 & 0x20`
    /// spoil, read and cleared by `Stage::observe_lap`. Render-side, out of the hash.
    pub(super) pair_spoil: [bool; MAX_SHIPS],
    /// The lap-line time gap, on and off with the primary slot's lap watch.
    pub(super) split_gap: Option<super::split_gap::SplitGap>,
    /// The warnings the tick's opponent fire earned the viewer, waiting for the HUD's
    /// next advance ([`super::incoming_warnings`]).
    pub(super) incoming_raises: Vec<oag_hud::incoming::Look>,
    /// The `engine_flare` locator in model space, when the ship model has one.
    ///
    /// One value for the whole field, because every craft wears the player's hull
    /// today - see `Scene::new`. It becomes one per craft when per-team models
    /// land, at which point the locator moves with the model rather than with the
    /// race.
    pub(super) nozzles: Vec<Option<Vec3>>,
    /// Each locator's Z axis in model space, indexed like [`Self::nozzles`].
    pub(super) nozzle_axes: Vec<Option<Vec3>>,
    /// The engine light per slot (HD, 2048, Omega) - see [`ViewSetup::engine_lights`] and
    /// `race::engine_light`. Render-side, out of the hash.
    pub(super) engine_lights: Vec<Option<oag_livery::engine_light::EngineLight>>,
    /// The circuit's `"Lighting.Enable spu vertex lights"`, on by default.
    pub(super) spu_vertex_lights: bool,
    /// Pulse's point and spot lights for a hull, see [`ViewSetup::hull_points`].
    pub(super) hull_points: oag_mesh_render::mesh_render::HullPointLights,
    /// Whether the hull's ambient is fixed at the PS2's `0.5` floor (`127/255`).
    pub(super) hull_ambient_fixed: bool,
    /// Whether the weapons add their point lights; see `race::weapon_light`.
    pub(super) hd_weapon_lights: bool,
    /// See `options::ViewSetup::weapon_lights`.
    pub(super) weapon_lights: Option<&'static oag_title::weapon_lights::WeaponLights>,
    /// The timed lights of a title with its own table, see `race::weapon_light::table`.
    pub(super) light_flashes:
        [Option<crate::weapon_light::table::Flash>; crate::weapon_light::table::FLASHES],
    /// Each craft's engine-light jitter this tick, and the stream it is
    /// drawn from - one per craft, like [`Self::exhaust_rng`], and separate
    /// from it so the flare's pinned flicker stream is untouched.
    pub(super) engine_light_jitter: [super::engine_light::Jitter; MAX_SHIPS],
    pub(super) engine_light_rng: [Rng; MAX_SHIPS],
    /// Authored hull spark anchors per slot, model space.
    pub(super) spark_anchors: Vec<Vec<Vec3>>,
    /// The `Ship Collision Fx` locators in model space - see
    /// [`ViewSetup::collision_fx`].
    pub(super) collision_fx: Vec<oag_livery::SparkAnchor>,
    /// Every `.pob` this race loaded - see [`ViewSetup::effects`].
    pub(super) effects: psys::Library,
    /// Each [`Trigger`] resolved against [`Self::effects`] once at load.
    pub(super) handles: EffectHandles,
    /// A live mine's blast per Detonator stage, recoloured from that stage's mine colour
    /// ([`crate::detonator_fx::mine_blasts`]); empty where the title draws it as authored.
    pub(super) mine_blasts: Vec<Option<std::sync::Arc<psys::Effect>>>,
    /// The multi-instance pool everything *except* the hull-mounted sparks
    /// plays in: the rockets' flares and their detonations today, and
    /// whatever gets a recovered trigger next.
    ///
    /// [`Self::sparks`] stays its own [`psys::System`] because it is one
    /// permanently hull-mounted emitter re-ignited on a cooldown rather than
    /// an effect that comes and goes - see [`Self::sparks_anchor`].
    pub(super) stage: psys::Stage,
    /// The surfaces a mod placed on [`Self::stage`] that `stop-mod-effect` can still end.
    pub(super) surfaces: Vec<super::extension_effects::Surface>,
    /// The circuit's own placed effects, in a pool of their own - see
    /// `race::scenery_fx`.
    pub(super) scenery_fx: super::scenery_fx::SceneryFx,
    /// What [`Self::stage`]'s lit instances are relit from each update - see
    /// [`ViewSetup::scene_lights`] and [`Self::advance_stage`].
    pub(super) scene_lights: Option<oag_vex::probes::SceneLights>,
    /// QUAKE LIFTS SHIPS's drawn lift; `None` off. View-only: see [`super::weapons::QuakeFx`].
    pub(super) quake_fx: Option<super::weapons::QuakeFx>,
    /// The [`Trigger::EngineFlare`] instance riding each craft's nozzle, on a
    /// source that authors one. All `None` on a PSP-sourced race.
    pub(super) engine_flare: [Option<psys::Playing>; MAX_SHIPS],
    /// The flare instance riding each live projectile's **primary** anchor,
    /// indexed by its [`oag_weapons::projectile`] slot.
    ///
    /// The slot **is** the identity: it is fixed for a projectile's whole
    /// life and reused the moment the projectile is gone, which is exactly
    /// when the flare should be a fresh one.
    pub(super) projectile_flare: [Option<psys::Playing>; oag_weapons::projectile::MAX_PROJECTILES],
    /// The Missile's own **second**, orbiting flare instance - see
    /// [`weapons::missile_flare_anchors`]. `None` for every slot that is not
    /// currently a live Missile; every other kind rides [`Self::projectile_flare`]
    /// alone.
    pub(super) projectile_flare_orbit:
        [Option<psys::Playing>; oag_weapons::projectile::MAX_PROJECTILES],
    /// HD's Plasma release effects riding their craft - see
    /// [`super::plasma_launch`].
    pub(super) plasma_launch: super::plasma_launch::PlasmaLaunch,
    /// The [`Trigger::Quake`] instance riding the travelling
    /// wave, or `None` when no Quake is in flight. One slot, not an array,
    /// the same shape [`oag_gameplay::World::quake`] itself takes - see that
    /// field's own doc comment for why.
    pub(super) quake_effect: Option<psys::Playing>,
    /// The [`Trigger::DetonatorEmp`] instance riding the EMP wave's front, or `None` with no
    /// wave in flight. See `RaceView::advance_emp_visual`.
    pub(super) emp_effect: Option<psys::Playing>,
    /// The same effect on the wave's second front, once it has forked.
    pub(super) emp_fork_effect: Option<psys::Playing>,
    /// Per [`oag_gameplay::World::repulsers`] slot, the four instances a live
    /// Repulser carries: its blast, its forward and backward wave, then its
    /// fork wave. See `RaceView::advance_repulser_visual`.
    pub(super) repulser_effects:
        [[Option<psys::Playing>; 4]; oag_weapons::projectile::repulser::POOL_SIZE],
    /// Per [`oag_gameplay::World::repulsers`] slot, its field model's eases -
    /// see [`repulser_field`].
    pub(super) repulser_fields:
        [Option<repulser_field::Field>; oag_weapons::projectile::repulser::POOL_SIZE],
    /// Per ship slot, whether its magstrip effect is showing - see
    /// [`mag_floor_fx`].
    pub(super) mag_floor_fx: [mag_floor_fx::Shown; MAX_SHIPS],
    /// The HD-lineage magstrip arc wake, one per craft, on a title that builds
    /// the class - see [`magstrip_wake`]. `None` everywhere else.
    pub(super) magstrip_wake: Option<magstrip_wake::Wakes>,
    /// HD's LeachBeam strip: every craft's anchor trail. `Some` only where the
    /// title draws the strip - see [`crate::leach_strip`].
    pub(super) leach_strip: Option<crate::leach_strip::Strip>,
    /// Where the travelling wave is, on the road, for `~QUAKETRAVEL`: the
    /// midpoint [`Self::quake_effect`] follows. `None` with no wave.
    pub(super) quake_point: Option<oag_core::math::Vec3>,
    /// The road's lift under that wave, for the surfaces the title's
    /// materials mark - see [`Race::quake_wave`]. `None` with no wave.
    pub(super) quake_surface: Option<oag_mesh_render::mesh_render::QuakeWave>,
    /// The [`Trigger::LeachbeamEnergy`] instance riding the craft a beam is
    /// fastened to, or `None` when no link is connected: one per entry of
    /// [`oag_gameplay::World::leach_beams`], which it follows by index.
    pub(super) leach_beam_effect:
        [Option<psys::Playing>; oag_weapons::projectile::leach_beam::POOL_SIZE],
    /// Per craft slot, the [`Trigger::LeachbeamCharging`]
    /// instance riding that craft while it is *holding* a LeachBeam, or `None`.
    ///
    /// **Not the fired weapon - the carried one.** `FUN_0883f540` spawns this
    /// on any craft whose held-weapon id is the LeachBeam's `10`, and despawns
    /// it the moment that stops being true, so a player sees the pickup
    /// charging before they ever press fire, and so does every opponent holding
    /// one; see [`crate::RaceView::advance_leach_beam_visual`].
    pub(super) leach_charge_effect: [Option<psys::Playing>; MAX_SHIPS],
    /// The LeachBeam ribbon's own render-side state - the amplitude table and
    /// scroll phase [`oag_weapons::projectile::leach_beam::Beam`]
    /// deliberately does not carry, see `oag_fx::beam`'s module doc
    /// comment. Per entry of [`oag_gameplay::World::leach_beams`], `Some` for exactly
    /// as long as that entry is `Some(Kind::Locked)`, rebuilt fresh each time a new
    /// beam locks on.
    pub(super) leach_beam_ribbon:
        [Option<oag_fx::beam::Ribbon>; oag_weapons::projectile::leach_beam::POOL_SIZE],
    /// The LeachBeam ribbon's own generator, deliberately **not** `world.rng` -
    /// see [`Self::exhaust_rng`].
    pub(super) leach_beam_rng: Rng,
    /// The HD LeachBall's place in its trip, seconds, for
    /// [`oag_fx::beam::hd_ball`]. On a per-trip beam it is a copy of the
    /// simulation's own clock (`oag_weapons::projectile::leach_beam::Beam::trip`),
    /// which the burst's timing reads; on a per-tick title the view keeps it
    /// on the same law. Reset to `0.0` whenever no beam is locked, the same way
    /// [`Self::leach_beam_ribbon`] is torn down - see
    /// [`weapons::visuals::advance_leach_beam_ribbon`]. Per pool entry.
    pub(super) leach_ball_elapsed: [f32; oag_weapons::projectile::leach_beam::POOL_SIZE],
    /// The LeachBeam ball effects - see [`crate::leach_balls`].
    pub(super) leach_balls: crate::leach_balls::Balls,
    /// The LeachBeam launch, hit and break effects - see [`crate::leach_bursts`].
    pub(super) leach_bursts: crate::leach_bursts::Bursts,
    /// The Rocket's smoke ribbons - see [`crate::rocket_smoke`].
    pub(super) rocket_smoke: crate::rocket_smoke::Smoke,
    /// The Missile's ribbons, `None` where the title draws none - see
    /// [`crate::missile_smoke`].
    pub(super) missile_smoke: Option<crate::missile_smoke::Smoke>,
    /// The wingtip contrails, `None` where the race draws none - see [`crate::wingtip`].
    pub(super) wingtip: Option<crate::wingtip::Contrails>,
    /// The Plasma's own render-side detonation instances, one per
    /// [`blast_models::PLASMA_BLAST_SLOTS`] - see that module's own doc
    /// comment for why this lives here rather than in `World`, and
    /// [`crate::RaceView::spawn_plasma_blast_model`] for what fills a slot.
    pub(super) plasma_blasts: [Option<blast_models::PlasmaBlast>; blast_models::PLASMA_BLAST_SLOTS],
    /// The Bomb's own render-side detonation instances, one per
    /// [`bomb_blast::BOMB_BLAST_SLOTS`] - see that module's own doc comment,
    /// and [`crate::RaceView::spawn_bomb_blast_model`] for what fills a slot.
    pub(super) bomb_blasts: [Option<bomb_blast::BombBlast>; bomb_blast::BOMB_BLAST_SLOTS],
    /// Wipeout HD's Bomb detonations, a pool of their own: eleven drawables a
    /// blast, so [`bomb_blast::hd::SLOTS`] of them rather than a projectile
    /// pool's worth.
    pub(super) hd_bomb_blasts: [Option<bomb_blast::hd::HdBlast>; bomb_blast::hd::SLOTS],
    /// Whether a Bomb detonation plays HD's blast object rather than
    /// Pulse's. See `options::ViewSetup::hd_bomb_blast`.
    pub(super) hd_bomb_blast: bool,
    /// See `options::ViewSetup::bomb_shockwave_fades`.
    pub(super) bomb_shockwave_fades: bool,
    /// Wipeout HD's Missile explosions, a pool of the original's sixteen. See
    /// [`missile_blast`].
    pub(super) hd_missile_blasts: [Option<missile_blast::MissileBlast>; missile_blast::SLOTS],
    /// The streaks those explosions start and the pool they share, `None` where the title
    /// draws none. See [`missile_blast::streaks`].
    pub(super) hd_missile_streaks: Option<missile_blast::streaks::Streaks>,
    /// Whether a Missile that reaches a craft plays HD's explosion model. See
    /// `options::ViewSetup::hd_missile_blast`.
    pub(super) hd_missile_blast: bool,
    /// `options::ViewSetup::detonator_cannon_lights`.
    pub(super) detonator_cannon_lights: bool,
    /// `options::ViewSetup::detonator_emp_light`.
    pub(super) detonator_emp_light: bool,
    /// `options::ViewSetup::detonator_rounds_as_cannon`.
    pub(super) detonator_rounds_as_cannon: bool,
    /// `options::ViewSetup::detonator_emp_repulsor`.
    pub(super) detonator_emp_repulsor: bool,
    /// The running borrowed opening, see [`crate::emp_repulsor`].
    pub(super) emp_repulsor: Option<crate::emp_repulsor::EmpRepulsor>,
    /// `options::ViewSetup::score_popup_style`.
    pub(super) score_popup_style: Option<oag_title::eliminator::PopupStyle>,
    /// The floating `+N` slots of each craft's screen ([`crate::score_popups`]).
    pub(super) score_feedback: [oag_hud::ScoreFeedback; MAX_SHIPS],
    /// `options::ViewSetup::detonator_mine_spin`.
    pub(super) detonator_mine_spin: Option<f32>,
    /// `options::ViewSetup::detonator_mine_reach`.
    pub(super) detonator_mine_reach: Option<f32>,
    /// `options::ViewSetup::detonator_ammo_gauge`, and what the gauge showed last frame.
    pub(super) detonator_ammo_gauge: Option<oag_title::DetonatorAmmoGauge>,
    pub(super) ammo_gauge_shown: std::sync::Mutex<Option<crate::ammo_gauge::Shown>>,
    /// The speed the gauge's gate reads in place of the craft's (`--detonator-gauge-speed`).
    pub(super) ammo_gauge_speed: std::sync::Mutex<Option<f32>>,
    /// `options::ViewSetup::detonator_hull_charge`, and what the plasma shells showed last frame.
    pub(super) detonator_hull_charge: Option<oag_title::DetonatorHullCharge>,
    pub(super) hull_charge_shown: std::sync::Mutex<Option<crate::hull_charge::Shown>>,
    /// The stage's generator, deliberately **not** `world.rng` - see
    /// [`Self::exhaust_rng`].
    pub(super) stage_rng: Rng,
    /// The decoded sound cues, straight out of [`ViewSetup::sounds`]. Data, not a
    /// device - the mixer and the held voices are [`oag_sound::Audio`]'s.
    pub(super) sounds: oag_sound::sfx::Banks,
    /// The circuit's own authored emitters, straight out of
    /// [`ViewSetup::track_emitters`]. Data, on the same terms [`Self::sounds`] is:
    /// the held voices they open live in [`oag_sound::Audio`].
    pub(super) track_emitters: oag_sound::sfx::TrackEmitters,
    /// Zone mode's milestone announcer, straight out of [`ViewSetup::announcer`].
    pub(super) announcer: oag_sound::sfx::Announcer,
    /// Zone mode's speed-class announcer, straight out of
    /// [`ViewSetup::class_announcer`].
    pub(super) class_announcer: oag_sound::sfx::ClassAnnouncer,
    /// [`ViewSetup::rumble`].
    pub(super) rumble: oag_tables::rumble::Library,
    /// How far the boost's field-of-view kick has opened, `0.0` to `1.0`.
    ///
    /// Render-only state, on `Race` rather than in `World` for the same reason
    /// [`Self::exhaust`] is. See [`oag_display::display::BoostFovKick`], which is
    /// where the "authored, not recovered" argument for the whole effect
    /// lives.
    pub(super) boost_kick: f32,
    /// How strong the kick is, `0` off. `[graphics] boost_fov_kick`.
    pub(super) boost_fov_kick: oag_display::display::BoostFovKick,
    /// How far each airbrake flap has swung, left then right, on `0..=100`.
    ///
    /// The airbrake's own scale rather than an angle, because that is the
    /// scale `up_speed`/`down_speed` ramp on - see the tick that advances it.
    /// [`Race::airbrake_flaps_of`] is what turns it into radians.
    ///
    /// **Render-only state**, on `Race` rather than in `World` for the same
    /// reason [`Self::boost_kick`] is - and here the separation is the
    /// original's own, not this crate's convenience. `<AirbrakeGraphics>`
    /// carries `up_speed` and `down_speed` *beside* `<Airbrake>`'s `gain` and
    /// `falloff`, which is the game saying outright that the flap the pilot
    /// sees and the airbrake the force law applies ramp at different rates.
    /// Putting these two floats in `ShipState` would move the determinism
    /// hashes every time somebody adjusted an animation.
    ///
    /// One pair per slot. Every craft holds both flaps fully out ([`crate::GRID_FLAP_LEVEL`])
    /// while it is in the grid state, from the race's load. After that a craft a person flies
    /// swings its own flaps with its airbrakes, so a second local person's hull does too, and
    /// an AI craft folds them back to stowed.
    pub(super) flaps: [[f32; 2]; MAX_SHIPS],
    /// Whether the grid state forces the flaps out. Always on in play; a capture of a craft posed
    /// past the grid, or of the flaps alone, switches it off ([`Race::stow_grid_flaps`]).
    pub(super) grid_flaps: bool,
    /// The phase the flaps were last put in, so a restore from inside the grid or the fold to a
    /// tick past it knows to move them.
    pub(super) flap_phase: crate::airbrake_flaps::FlapPhase,
    /// The authored deflection and the two rates, from `<AirbrakeGraphics>`.
    ///
    /// `amount` is already radians here: `oag_gameplay::airbrake_graphics_for`
    /// applies the loader's own degrees-to-radians scale, recovered at
    /// confidence 92 - see `docs/ghidra/functions/psp-pulse-usa/camera.md`.
    pub(super) flap_graphics: oag_gameplay::AirbrakeGraphics,
    /// The lock-on reticle the player sees, and what its tone is doing.
    ///
    /// **Render-only state**: the brackets, their closing, their colour. It is
    /// advanced through the camera the player is looking through, so it sits on
    /// the craft on screen, and it **follows** the lock rather than deciding it:
    /// whether a lock is taken is `RaceSim::locks`, advanced from the world with
    /// no camera and read by the shot (see [`crate::lock`] and
    /// [`sight::Sight::follow`]). Nothing in the simulation reads this field.
    pub(super) sight: sight::Sight,
    /// The grids [`Self::sight`] and every slot's reticle take, for a view cut top and bottom
    /// (or not at all) and, where the title authors one, for a view cut left and right.
    /// `Race::fit_sights` picks per slot.
    pub(super) sight_screens: ([f32; 2], Option<[f32; 2]>),
    /// What [`Self::sight`] said last tick, which is what the tone plays off.
    pub(super) sight_state: sight::State,
    /// The craft [`Self::sight`] followed last tick and where the tick
    /// projected it: what `Race::drawn_sight` measures a draw between ticks
    /// against.
    pub(super) sight_aim: Option<(u8, sight::Projected)>,
    /// The field-of-view setting the picture is being drawn at.
    ///
    /// A setter for the same reason [`Race::set_boost_fov_kick`] is one - it is
    /// a preference out of the settings file and a headless race has none - but
    /// unlike the kick it is read by [`crate::RaceView::update_sight`] rather than by the
    /// camera, because a reticle drawn with the authored field while the player
    /// widened theirs sits off the craft it is supposed to be over. Defaults to
    /// [`oag_display::display::Fov::AUTHORED`], which is the identity.
    pub(super) sight_fov: oag_display::display::Fov,
    /// How far out the authored `LodGroup`s switch to their coarser tiers.
    /// `[render_profiles.<title>] model_detail`; see [`Race::lod_eye`].
    pub(super) model_detail: oag_mesh::mesh::ModelDetail,
    /// How far out a PSP model keeps its finer texture levels.
    /// `[render_profiles.<title>] texture_detail`; see [`Race::texture_detail`].
    pub(super) texture_detail: oag_mesh_render::mesh_render::TextureDetail,
    /// Where the PSP ribbons draw against the circuit's blended list.
    /// `[render_profiles.<title>] trail_order`; see [`Race::ribbons_first`].
    pub(super) trail_order: oag_display::display::TrailOrder,
    /// How the circuit's blended list is sorted.
    /// `[render_profiles.<title>] scenery_sort`; see [`Race::writes_foliage_depth`].
    pub(super) scenery_sort: oag_display::display::ScenerySort,
    /// What the weather adds to the original's. `[render_profiles.<title>] weather`;
    /// see [`Race::set_weather`].
    pub(super) weather: oag_display::display::Weather,
    /// Each laid Detonator mine's football and spikes size (`m+0xd8` and the spikes' own) and age, by
    /// survey entry and lane, as the scene last stepped its music envelope. Absent is size `1`, age `0`.
    /// Written by [`crate::scene`]'s `step_mine_envelopes`, read by [`Race::mine_model_matrices`]: one
    /// source for the draw, the shadows and the blur's previous pose.
    pub(super) mine_poses:
        std::sync::Mutex<std::collections::BTreeMap<(u16, i8), crate::detonator_look::MinePose>>,
    /// Laid mines a comparison holds at the original's read (`--detonator-mine-envelopes`,
    /// `--detonator-mine-ages`), by survey entry and lane.
    pub(super) mine_pins: std::sync::Mutex<crate::detonator_look::MinePins>,
}
