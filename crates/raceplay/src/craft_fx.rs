//! Every craft's exhaust: what advances it once a tick, what arms its boost, and the textures and
//! blends it is drawn with. Plain state and vertices (`oag_fx`), so a renderer of its own draws
//! the flame, the flare and the ribbon the desktop's does, off the same ticks.
//!
//! With the `view` feature the state lives in the race's view, which adds Wipeout HD's and
//! 2048's own trails, flames and sprites on top. Without it the [`Race`] holds the state and
//! advances it itself; a port gives it each craft's nozzle ([`Race::set_nozzle`], read with
//! `oag_mesh::locators::engine_flare`) and asks [`Race::exhaust_of`] for the vertices, with
//! [`Race::nozzle_of`] as the trail's head.
//!
//! **Nothing here is simulation state.**

use std::ops::{Index, IndexMut};
use std::sync::Arc;

use oag_core::Rng;
use oag_core::math::Vec3;
use oag_fx::exhaust::{self, Exhaust, FlareTexture};
#[cfg(not(feature = "view"))]
use oag_fx::hull_overlay::AbsorbWindow;
use oag_fx::psys;
use oag_gameplay::MAX_SHIPS;
#[cfg(not(feature = "view"))]
use oag_mesh::locators::SparkAnchor;
use oag_title::Trigger;

use crate::wall_sparks::WallSpark;
use crate::{EXHAUST_SEED, Mode, Race, SimRace};

/// What a race's wall sparks are drawn with.
#[derive(Debug)]
pub struct SparkArt {
    /// Every effect a race of the title on this circuit loads, in the load's order, so
    /// the sprite sheet every effect shares is the desktop's.
    pub library: psys::Library,
    /// The title's collision spark, `None` where it did not load.
    pub spark: Option<Arc<psys::Effect>>,
    /// Whether its strips are built screen-parallel, as a PSP source's are
    /// ([`psys::Cull::guard`]).
    pub psp_strips: bool,
}

/// Loads a single-source race's effects as the race loader does. `vex_geometry` is true for a
/// circuit drawn from its `.vex` (Pulse, Pure), where the circuit's weather is loaded too.
pub fn spark_art(
    archives: &mut oag_assets::Archives,
    title: &'static oag_title::Title,
    track: &str,
    vex_geometry: bool,
    mode: Mode,
    report: &mut Vec<String>,
) -> SparkArt {
    let mut library = psys::Library::new();
    if title.looks.every_texture_lod_levels() != 0.0 {
        library.chain_every_sprite();
    }
    crate::load::effect_library::load(
        crate::load::effect_library::Sources {
            archives,
            craft: &mut None,
            title,
            craft_title: title,
            track,
            vex_geometry,
            mode,
            scenery: true,
        },
        &mut library,
        report,
    );
    library.repack_if_unplaced();
    art_of(archives, title, library)
}

/// Which effects of the craft a console loads and arms, beside the wall sparks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConsoleEffects {
    /// None: a race without weapons.
    Sparks,
    /// The burst of an absorbed pickup.
    Absorb,
    /// Every effect the craft can throw.
    All,
}

/// What a console loads of a race's particles: the collision spark and `throws`, no scenery
/// and no weather. The sprites are placed on a sheet `side` texels square and then let go.
pub fn console_art(
    archives: &mut oag_assets::Archives,
    title: &'static oag_title::Title,
    track: &str,
    (mode, throws): (Mode, ConsoleEffects),
    side: u32,
    report: &mut Vec<String>,
) -> SparkArt {
    let mut library = psys::Library::with_sheet_side(side);
    if throws == ConsoleEffects::All {
        crate::load::effect_library::load(
            crate::load::effect_library::Sources {
                archives,
                craft: &mut None,
                title,
                craft_title: title,
                track,
                vex_geometry: false,
                mode,
                scenery: false,
            },
            &mut library,
            report,
        );
    } else {
        let absorb = (throws == ConsoleEffects::Absorb).then_some(Trigger::ShieldAbsorb);
        crate::load::effect_library::load_triggers(
            archives,
            title,
            track,
            &[Some(Trigger::CollisionSpark), absorb],
            &mut library,
            report,
        );
    }
    library.repack_if_unplaced();
    library.release_sprites();
    art_of(archives, title, library)
}

fn art_of(
    archives: &oag_assets::Archives,
    title: &'static oag_title::Title,
    library: psys::Library,
) -> SparkArt {
    let spark = title
        .effect_on(Trigger::CollisionSpark)
        .and_then(|spec| library.get(spec.effect))
        .cloned();
    let psp_strips = title.looks.measured_draws.applies(archives.layout.platform);
    SparkArt {
        library,
        spark,
        psp_strips,
    }
}

/// [`spark_art`] for a program that draws the collision spark and no other effect: the
/// library holds that one effect and its sprite, and nothing else is read or decoded.
pub fn collision_spark_art(
    archives: &mut oag_assets::Archives,
    title: &'static oag_title::Title,
    track: &str,
    report: &mut Vec<String>,
) -> SparkArt {
    let mut library = psys::Library::new();
    if title.looks.every_texture_lod_levels() != 0.0 {
        library.chain_every_sprite();
    }
    crate::load::effect_library::load_triggers(
        archives,
        title,
        track,
        &[Some(Trigger::CollisionSpark)],
        &mut library,
        report,
    );
    art_of(archives, title, library)
}

/// The exhaust flicker seed for one craft.
///
/// Slot 0 is [`EXHAUST_SEED`] itself and an opponent is that plus its slot, so
/// eight craft side by side on the grid do not flicker in lockstep. Adjacent
/// seeds are safe to use this way because `Rng::new` runs a SplitMix64 expansion
/// over the seed before the first draw, which is what decorrelates them; a raw
/// LCG would need a stride instead.
pub(crate) fn exhaust_seed(slot: usize) -> u64 {
    EXHAUST_SEED + slot as u64
}

/// Each craft's exhaust state and the generator it flickers off, indexed by ship slot.
///
/// The generators are not `World::rng`: the exhaust draws two random numbers a tick, and
/// taking them from the simulation's would let the picture change the physics.
#[derive(Debug, Clone)]
pub struct Exhausts {
    craft: [Exhaust; MAX_SHIPS],
    rng: [Rng; MAX_SHIPS],
}

impl Default for Exhausts {
    fn default() -> Self {
        Self::new()
    }
}

impl Exhausts {
    /// Every craft cold, with an empty trail ring: no craft draws a ribbon across the track
    /// from the origin to its grid slot on the opening ticks.
    #[must_use]
    pub fn new() -> Self {
        Self {
            craft: [Exhaust::new(); MAX_SHIPS],
            rng: std::array::from_fn(|slot| Rng::new(exhaust_seed(slot))),
        }
    }

    /// One tick of `slot`'s flame, off its own thrust and speed. Returns the thrust it was
    /// advanced with.
    ///
    /// **Zone mode does not read `ship.thrust` for this.** Confirmed live: the
    /// original shows a lit flare and a full trail with no button held at all,
    /// which `ship.thrust` alone cannot explain - it is the raw accelerate-button
    /// state `oag_physics::controls::update` writes every tick, and Zone's
    /// `Environment::auto_speed` (`crates/physics/src/forces.rs`) replaces the
    /// throttle entirely at the force law without touching it. Left wired to the
    /// button, `crates/raceplay/tests/zone_ground_truth.rs`'s
    /// `zone_speed_is_automatic_but_exhaust_intensity_still_follows_the_accelerate_button`
    /// caught exhaust intensity pinned at exactly `0.0` for 300 ticks at 374 km/h.
    /// So this mirrors `oag_physics::engine::engine`'s own four-corner gate -
    /// `grounded > 0.0` - rather than the button, which is the same condition the
    /// force law is already using to decide whether the auto-speed thrust applies
    /// this tick.
    pub(crate) fn advance(&mut self, core: &SimRace, slot: usize) -> f32 {
        let ship = &core.sim.world.ships[slot].physics;
        let thrust = if core.sim.zone.is_some() && ship.grounded > 0.0 {
            oag_physics::controls::CONTROL_MAX
        } else {
            ship.thrust
        };
        let speed = ship.body.linear_velocity.length();
        self.craft[slot].advance(core.sim.dt, thrust, speed, &mut self.rng[slot]);
        thrust
    }

    /// Lays `slot`'s trail sample at `nozzle`, after [`Self::advance`].
    ///
    /// One sample a tick, which is what `Trail_Update` does per frame - it takes no `dt` at
    /// all. The direction is the craft's own backwards axis, so a segment keeps the
    /// orientation the craft had when it was laid down.
    pub(crate) fn push_trail(&mut self, core: &SimRace, slot: usize, nozzle: Vec3) {
        let back = -core.sim.world.ships[slot].physics.body.forward();
        self.craft[slot].push_trail(nozzle, back);
    }

    /// Lights `slot`'s boost plume, as a speed pad, a Turbo or a perfect start does.
    pub(crate) fn boost(&mut self, slot: usize) {
        self.craft[slot].boost(exhaust::BOOST_SECONDS);
    }

    /// `slot`'s state and generator together, for a warm-up that steps one craft by hand.
    #[cfg(feature = "view")]
    pub(crate) fn pair_mut(&mut self, slot: usize) -> (&mut Exhaust, &mut Rng) {
        (&mut self.craft[slot], &mut self.rng[slot])
    }

    /// Every slot's state.
    #[cfg(feature = "view")]
    pub(crate) fn iter_mut(&mut self) -> impl Iterator<Item = &mut Exhaust> {
        self.craft.iter_mut()
    }

    /// `slot`'s generator, for what else flickers off the same stream.
    #[cfg(feature = "view")]
    pub(crate) fn rng_mut(&mut self, slot: usize) -> &mut Rng {
        &mut self.rng[slot]
    }
}

impl Index<usize> for Exhausts {
    type Output = Exhaust;

    fn index(&self, slot: usize) -> &Exhaust {
        &self.craft[slot]
    }
}

impl IndexMut<usize> for Exhausts {
    fn index_mut(&mut self, slot: usize) -> &mut Exhaust {
        &mut self.craft[slot]
    }
}

/// What a race without the `view` feature keeps of its craft's exhausts.
#[cfg(not(feature = "view"))]
#[derive(Debug)]
pub(crate) struct CraftFx {
    pub(crate) exhaust: Exhausts,
    /// Each craft's `Engine Flare` locator, model space.
    pub(crate) nozzles: [Option<Vec3>; MAX_SHIPS],
    /// The player's wall-contact sparks.
    wall: WallSpark,
    /// This tick's craft-to-craft contact on each craft, what the desktop's view holds.
    pub(crate) pair_contacts: [Option<crate::wall_sparks::PairContact>; MAX_SHIPS],
    spark: Option<Arc<psys::Effect>>,
    collision_fx: Vec<SparkAnchor>,
    /// Each craft's window after absorbing a pickup.
    pub(crate) absorb: [AbsorbWindow; MAX_SHIPS],
    /// The weapons' flares.
    pub(crate) weapons: Box<crate::weapon_fx::port::PortWeaponFx>,
    /// Each craft's airbrake flaps, left then right, on `0..=100`.
    #[cfg(feature = "camera")]
    pub(crate) flaps: [[f32; 2]; MAX_SHIPS],
    /// The player's team's `<AirbrakeGraphics>`, which the desktop gives the whole field.
    #[cfg(feature = "camera")]
    pub(crate) airbrakes: oag_gameplay::AirbrakeGraphics,
}

#[cfg(not(feature = "view"))]
impl CraftFx {
    /// A race's opening state: every flap out on the grid. Out of line: its caller is close
    /// to a MIPS branch's reach.
    #[inline(never)]
    pub(crate) fn starting(
        #[cfg(feature = "camera")] airbrakes: oag_gameplay::AirbrakeGraphics,
    ) -> Box<Self> {
        Box::new(Self {
            exhaust: Exhausts::new(),
            nozzles: Default::default(),
            wall: Default::default(),
            pair_contacts: [None; MAX_SHIPS],
            spark: None,
            collision_fx: Vec::new(),
            absorb: Default::default(),
            weapons: Default::default(),
            #[cfg(feature = "camera")]
            flaps: [[crate::GRID_FLAP_LEVEL; 2]; MAX_SHIPS],
            #[cfg(feature = "camera")]
            airbrakes,
        })
    }

    /// One tick of every flap, after the tick's step.
    #[cfg(feature = "camera")]
    pub(crate) fn advance_flaps(&mut self, core: &SimRace) {
        let phase = crate::airbrake_flaps::phase(core, &self.airbrakes, core.sim.world.tick);
        crate::airbrake_flaps::advance(core, &self.airbrakes, phase, &mut self.flaps);
    }
}

/// What a Pulse (or Pure) race's exhaust is drawn with, read off the disc.
#[derive(Debug, Clone)]
pub struct ExhaustArt {
    /// The flare quad's sprite, or `None` where the title authors the flare as a model. Drawn
    /// additively (`oag_fx::exhaust::BLEND`).
    pub flare: Option<FlareTexture>,
    /// The ribbon's noise texture.
    pub ribbon: Option<FlareTexture>,
    /// The ribbon's blend, where the title authors one; `None` is the recovered PSP blend
    /// (`oag_fx::exhaust::TRAIL_BLEND`).
    pub ribbon_blend: Option<oag_mesh::mesh::Blend>,
    /// Whether the ribbon draws by the PS2's colour law
    /// ([`oag_fx::exhaust::TrailLaw::for_ps2`]).
    pub ps2_trail: bool,
}

/// `title`'s exhaust textures and blend out of `archives` (the craft's title's), with what was
/// read or missing added to `report`.
pub fn exhaust_art(
    archives: &mut oag_assets::Archives,
    title: &oag_title::Title,
    report: &mut Vec<String>,
) -> ExhaustArt {
    let (ribbon, ribbon_blend, _) = crate::assets::trail_texture(archives, title, report);
    let flare = crate::assets::flare_texture(archives, title, report);
    ExhaustArt {
        flare,
        ribbon,
        ribbon_blend,
        ps2_trail: title.looks.ps2_trail.applies(archives.layout.platform),
    }
}

/// The LeachBeam ribbon's texture out of `archives` (Pulse's), with what was read or missing
/// added to `report`.
pub fn leach_beam_art(
    archives: &mut oag_assets::Archives,
    report: &mut Vec<String>,
) -> Option<FlareTexture> {
    crate::assets::leach_beam_texture(archives, false, true, report)
}

/// The textures of the hull overlays `title` wears out of its `archives`, their texels
/// prepared as the desktop's are ([`oag_fx::hull_overlay::glow_texels`]), in the order of
/// [`crate::craft_glow::Overlay::ALL`].
pub fn hull_overlay_art(
    archives: &mut oag_assets::Archives,
    title: &oag_title::Title,
    report: &mut Vec<String>,
) -> [Option<FlareTexture>; 2] {
    let [absorb, leach] = crate::craft_glow::overlays_worn(title);
    [
        (
            absorb,
            oag_fx::hull_overlay::OVERLAY_TEXTURE,
            "the absorb overlay",
        ),
        (
            leach,
            oag_fx::hull_overlay::LEACH_OVERLAY_TEXTURE,
            "the LeachBeam overlay",
        ),
    ]
    .map(|(worn, entry, what)| {
        if !worn {
            return None;
        }
        match crate::assets::exhaust_texture(archives, entry) {
            Ok((mut texture, note)) => {
                oag_fx::hull_overlay::glow_texels(&mut texture.rgba);
                report.push(format!("{note} - {what}'s own texture"));
                Some(texture)
            }
            Err(why) => {
                report.push(format!("{why} - {what} draws nothing"));
                None
            }
        }
    })
}

/// The Cannon's bolt streak and muzzle flash textures out of `archives` (Pulse's), with what
/// was read or missing added to `report`.
pub fn cannon_art(
    archives: &mut oag_assets::Archives,
    report: &mut Vec<String>,
) -> [Option<FlareTexture>; 2] {
    [
        (crate::CANNON_BOLT_TEXTURE_ENTRY, "the cannon bolt streak"),
        (
            crate::CANNON_MUZZLE_FLASH_TEXTURE_ENTRY,
            "the cannon muzzle flash",
        ),
    ]
    .map(
        |(entry, what)| match crate::assets::exhaust_texture(archives, entry) {
            Ok((texture, note)) => {
                report.push(format!("{note} - {what}'s own texture"));
                Some(texture)
            }
            Err(why) => {
                report.push(format!("{why} - {what} draws nothing"));
                None
            }
        },
    )
}

impl Race {
    fn wall(&self) -> &WallSpark {
        #[cfg(feature = "view")]
        return &self.view.contact.wall;
        #[cfg(not(feature = "view"))]
        return &self.fx.wall;
    }

    /// The player's collision sparks, for [`psys::System::extend_vertices`].
    #[must_use]
    pub fn sparks(&self) -> &psys::System {
        &self.wall().sparks
    }

    /// How many spark bursts the contact rule has triggered, whether or not an effect was
    /// loaded to play them.
    #[must_use]
    pub fn spark_ignitions(&self) -> u32 {
        self.wall().ignitions
    }

    /// The collision spark the player's wall hits play ([`spark_art`]) and the hull's
    /// `Ship Collision Fx` locators (`oag_mesh::locators::collision_fx_locators`).
    #[cfg(not(feature = "view"))]
    pub fn set_collision_sparks(
        &mut self,
        spark: Option<Arc<psys::Effect>>,
        locators: Vec<SparkAnchor>,
    ) {
        self.fx.spark = spark;
        self.fx.collision_fx = locators;
    }

    /// `slot`'s craft-to-craft contact this tick, or with `None` none on any craft. Out of
    /// line: the pair loop is close to a MIPS branch's reach.
    #[cfg(not(feature = "view"))]
    #[inline(never)]
    pub(crate) fn note_port_pair_contact(&mut self, contact: Option<(usize, Vec3, f32)>) {
        match contact {
            None => self.fx.pair_contacts = [None; MAX_SHIPS],
            Some((slot, point, impulse)) => {
                self.fx.pair_contacts[slot] =
                    Some(crate::wall_sparks::PairContact { point, impulse });
            }
        }
    }

    /// The tick's wall sparks without a view: `slot`'s wall contact this tick.
    #[cfg(not(feature = "view"))]
    #[inline(never)]
    pub(crate) fn advance_wall_sparks(&mut self, slot: usize, evaluated: &oag_physics::Evaluated) {
        let ship = &self.core.sim.world.ships[slot];
        self.fx.wall.sparks.hold_still();
        #[cfg_attr(not(feature = "camera"), allow(unused_variables))]
        let struck = self.fx.wall.advance(
            self.fx.spark.as_deref(),
            &self.fx.collision_fx,
            ship,
            crate::hull_pose::model_matrix_of(ship),
            self.core.sim.dt,
            crate::wall_sparks::Touch {
                evaluated,
                pair: self.fx.pair_contacts[slot],
            },
        );
        #[cfg(feature = "camera")]
        if let Some(struck) = struck {
            self.shake_on_contact(slot, struck);
        }
    }

    fn exhausts(&self) -> &Exhausts {
        #[cfg(feature = "view")]
        return &self.view.exhaust;
        #[cfg(not(feature = "view"))]
        &self.fx.exhaust
    }

    /// The **player's** exhaust animation state.
    ///
    /// Slot 0, which is what every capture and every pinned exhaust number is
    /// taken against. [`Self::exhaust_of`] is the one to reach for when drawing
    /// the field.
    #[must_use]
    pub fn exhaust(&self) -> &Exhaust {
        &self.exhausts()[0]
    }

    /// Whether `slot` is inside the second after absorbing a pickup: what
    /// `oag_hud::shield_flash::ShieldFlash::advance` and `oag_hud::Readout::shield_absorbing`
    /// take.
    #[must_use]
    pub fn absorb_window_active(&self, slot: usize) -> bool {
        #[cfg(feature = "view")]
        return self.view.absorb_window_active(slot);
        #[cfg(not(feature = "view"))]
        self.fx
            .absorb
            .get(slot)
            .is_some_and(|window| window.is_open())
    }

    /// One craft's exhaust animation state.
    ///
    /// Indexed by ship slot, the player at 0. A slot past `RaceSim::ship_count`
    /// holds a cold `Exhaust` that nothing advances - drawn, it would be an
    /// invisible flare at whatever pose an unused ship slot carries, so a caller
    /// iterating the field bounds itself by `ship_count` the way the hull draw
    /// does.
    ///
    /// # Panics
    ///
    /// If `slot` is not a ship slot.
    #[must_use]
    pub fn exhaust_of(&self, slot: usize) -> &Exhaust {
        &self.exhausts()[slot]
    }

    /// `slot`'s engine flare locator in world space, `None` where its hull has none.
    #[must_use]
    pub fn nozzle_of(&self, slot: usize) -> Option<Vec3> {
        #[cfg(feature = "view")]
        return self.view.nozzle_of(&self.core, slot);
        #[cfg(not(feature = "view"))]
        {
            let local = self.fx.nozzles.get(slot).copied().flatten()?;
            let ship = &self.core.sim.world.ships[slot];
            Some(crate::hull_pose::model_matrix_of(ship).transform_point3(local))
        }
    }

    /// Gives `slot`'s craft its `Engine Flare` locator, in its hull's model space
    /// (`oag_mesh::locators::engine_flare`). A craft without one lays no trail.
    #[cfg(not(feature = "view"))]
    pub fn set_nozzle(&mut self, slot: usize, local: Option<Vec3>) {
        if let Some(nozzle) = self.fx.nozzles.get_mut(slot) {
            *nozzle = local;
        }
    }

    /// `slot`'s boost plume lighting.
    pub(crate) fn boost_plume(&mut self, slot: usize) {
        #[cfg(feature = "view")]
        crate::stage::stage!(self).boost_plume(slot);
        #[cfg(not(feature = "view"))]
        if !self.quiet {
            self.fx.exhaust.boost(slot);
        }
    }

    /// The tick's exhaust work without a view: the boosts armed by a perfect start or a roll
    /// payout on this tick, then every craft in the world, in slot order.
    #[cfg(not(feature = "view"))]
    pub(crate) fn advance_craft_fx(
        &mut self,
        launch_grades: &[oag_physics::launch::Grade; MAX_SHIPS],
        roll_payouts: &[f32; MAX_SHIPS],
    ) {
        for window in &mut self.fx.absorb {
            window.advance(self.core.sim.dt);
        }
        for slot in self.core.sim.perfect_starts_since(launch_grades) {
            self.fx.exhaust.boost(slot);
        }
        for slot in self.core.sim.roll_payouts_since(roll_payouts) {
            self.fx.exhaust.boost(slot);
        }
        for slot in 0..self.core.sim.world.ship_count as usize {
            if !self.core.sim.world.ships[slot].in_world() {
                continue;
            }
            self.fx.exhaust.advance(&self.core, slot);
            if let Some(nozzle) = self.nozzle_of(slot) {
                self.fx.exhaust.push_trail(&self.core, slot, nozzle);
            }
        }
    }
}
