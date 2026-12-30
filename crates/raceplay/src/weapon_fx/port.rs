//! The weapon effects of a race with no `view`: the stage a port draws, and the tick's own
//! calls into [`super::WeaponStage`].

use oag_core::Rng;
use oag_core::math::{Mat4, Quat, Vec3};
use oag_fx::psys;
use oag_fx::shield::ShipShield;
use oag_gameplay::MAX_SHIPS;
use oag_mesh::locators::SparkAnchor;
use oag_tables::weapons::Weapon;
use oag_title::Trigger;
use oag_weapons::projectile::{MAX_PROJECTILES, Occupied, WeaponHit};

use super::absorb::{AbsorbBursts, absorb_burst_for};
use super::blast::{blast_for, craft_blast_velocity};
use super::bomb::spawn_ship_shockwave;
use super::bomb::{self, BOMB_BLAST_SLOTS, BombBlast};
use super::flash::{blown_kind, flash_for};
use super::leach::Leeches;
use super::plasma::PlasmaBlasts;
use super::repulsor::Repulsors;
use super::sparks::{HIT_SPARK_SEVERITY, Sparks, spark_severity};
use super::{FlaresFrom, Riders, WeaponFacts, WeaponStage, bounced_this_tick, charging_owners};
use crate::contact_gates::Fired;
use crate::craft_edges::{CraftEdges, Edges};
use crate::handles::EffectHandles;
use crate::hull_pose::model_matrix_of;
use crate::leach_pulses::{LeachPulse, POOL as LEACH_POOL};
use crate::quake_road::nearest_flash;
use crate::quake_road::wave_sections;
use crate::wreck_fx::WreckFx;
use crate::{Race, STAGE_SEED, SimRace};
use oag_fx::flash::{self, ScreenFlash};
use oag_title::destroyed::BlastAt;

/// What [`Race::set_weapon_effects`] arms: everything a port's weapon effects play from.
#[derive(Debug)]
pub(crate) struct PortWeaponFx {
    /// Set by [`Race::set_weapon_effects`]. Until then no effect answers a trigger.
    armed: bool,
    stage: psys::Stage,
    rng: Rng,
    handles: EffectHandles,
    facts: WeaponFacts,
    head: [Option<psys::Playing>; MAX_PROJECTILES],
    orbit: [Option<psys::Playing>; MAX_PROJECTILES],
    faded_mine: [Option<psys::Playing>; MAX_PROJECTILES],
    /// The slots [`Riders::holds`] answered for after the last tick: the three arrays above are
    /// large to walk, and nearly all of it empty.
    riding: Occupied,
    pub(super) own_hull_hidden: bool,
    camera_back: Vec3,
    pub(super) bomb_blasts: [Option<BombBlast>; BOMB_BLAST_SLOTS],
    /// Whether `bomb_blasts` holds any: a race seldom has one, and the pool is large.
    pub(super) bomb_blasting: bool,
    shockwave_fades: bool,
    /// `oag_title::weapons::WeaponModels::bomb_blast_hd`: HD's blast is not the pool above.
    hd_bomb_blast: bool,
    pub(super) plasma: PlasmaBlasts,
    absorb: AbsorbBursts,
    hit_sparks: Sparks,
    repulsors: Repulsors,
    leeches: Leeches,
    quake: [Option<psys::Playing>; 2],
    pub(super) shields: [ShipShield; MAX_SHIPS],
    /// The full-screen wash, `None` on a source that draws none (`Race::set_screen_flash`).
    screen_flash: Option<ScreenFlash>,
    /// The port camera's eye, which a flash's falloff is measured from.
    flash_eye: Vec3,
    craft_edges: CraftEdges,
    /// Where each craft was wrecked, for the big blast a moment later.
    wrecked_at: [Option<(Vec3, Mat4)>; MAX_SHIPS],
    wreck: WreckFx,
}

impl Default for PortWeaponFx {
    /// Unarmed: no effect answers any trigger, so the tick plays nothing.
    fn default() -> Self {
        Self {
            armed: false,
            stage: psys::Stage::with_instances(0),
            rng: Rng::new(STAGE_SEED),
            handles: EffectHandles::default(),
            facts: WeaponFacts {
                plasma_head_unscaled: false,
                bomb_effects: None,
                mine_glow: None,
                plasma_lightning: false,
                craft_blast_carry: false,
                forced_blast_velocity: None,
            },
            head: [None; MAX_PROJECTILES],
            orbit: [None; MAX_PROJECTILES],
            faded_mine: [None; MAX_PROJECTILES],
            riding: Occupied::default(),
            own_hull_hidden: false,
            camera_back: Vec3::Z,
            bomb_blasts: [None; BOMB_BLAST_SLOTS],
            bomb_blasting: false,
            shockwave_fades: false,
            hd_bomb_blast: false,
            plasma: PlasmaBlasts::default(),
            absorb: AbsorbBursts::default(),
            hit_sparks: Sparks::new(Vec::new()),
            repulsors: Repulsors::default(),
            leeches: Leeches::default(),
            quake: [None; 2],
            shields: std::array::from_fn(|_| ShipShield::default()),
            screen_flash: None,
            flash_eye: Vec3::ZERO,
            craft_edges: CraftEdges::default(),
            wrecked_at: [None; MAX_SHIPS],
            wreck: WreckFx::new(Vec::new()),
        }
    }
}

impl PortWeaponFx {
    pub(super) fn stage(&self) -> &psys::Stage {
        &self.stage
    }

    pub(super) fn handles(
        &self,
    ) -> (
        &[Option<psys::Playing>; MAX_PROJECTILES],
        &[Option<psys::Playing>; MAX_PROJECTILES],
    ) {
        (&self.head, &self.orbit)
    }

    pub(super) fn repulsor_draws(
        &self,
        core: &SimRace,
    ) -> [Option<(Mat4, f32, f32)>; oag_weapons::projectile::repulser::POOL_SIZE] {
        self.repulsors.draws(core)
    }

    pub(super) fn repulsor_handles(
        &self,
    ) -> [[Option<psys::Playing>; 4]; oag_weapons::projectile::repulser::POOL_SIZE] {
        self.repulsors.effects
    }

    pub(super) fn quake_handles(&self) -> [Option<psys::Playing>; 2] {
        self.quake
    }

    fn weapon_stage(&mut self) -> (WeaponStage<'_>, Riders<'_>) {
        (
            WeaponStage {
                stage: &mut self.stage,
                rng: &mut self.rng,
                handles: &self.handles,
                facts: self.facts,
            },
            Riders {
                head: &mut self.head,
                orbit: &mut self.orbit,
                faded_mine: &mut self.faded_mine,
            },
        )
    }

    #[inline(never)]
    pub(crate) fn advance_flares(&mut self, core: &SimRace) {
        if !self.armed {
            return;
        }
        let mut muzzles = [None; MAX_SHIPS];
        let flying = core.sim.world.projectiles.occupied();
        if self.weapon_stage().0.head_rides_owner() {
            for owner in charging_owners(core, flying) {
                let ship = &core.sim.world.ships[owner];
                muzzles[owner] = ship
                    .muzzle
                    .map(|local| crate::hull_pose::model_matrix_of(ship).transform_point3(local));
            }
        }
        let from = FlaresFrom {
            muzzles,
            own_hull_hidden: self.own_hull_hidden,
        };
        let visit = flying.or(self.riding);
        let (mut weapon, riders) = self.weapon_stage();
        weapon.advance_projectile_flares(core, riders, &from, visit);
        let mut riding = Occupied::default();
        let (_, riders) = self.weapon_stage();
        for slot in visit.slots() {
            riding.set(slot, riders.holds(slot));
        }
        self.riding = riding;
    }

    pub(crate) fn ignite_blast(
        &mut self,
        core: &SimRace,
        kind: Weapon,
        point: Vec3,
        struck: Option<usize>,
        orientation: Quat,
    ) {
        let Some((trigger, at)) = blast_for(core, self.facts.plasma_lightning, kind, point, struck)
        else {
            return;
        };
        if kind == Weapon::Plasma {
            self.plasma.spawn(core, at);
        }
        if kind == Weapon::Bomb {
            if !self.hd_bomb_blast {
                bomb::spawn(&mut self.bomb_blasts, at, orientation);
                self.bomb_blasting = true;
            }
            if let Some(law) = self.facts.bomb_effects {
                let back = self.camera_back;
                self.weapon_stage()
                    .0
                    .play_bomb_blast(core, law, at, orientation, 0, back);
                return;
            }
        }
        if let Some(kind) = flash_for(kind, struck.is_some()) {
            self.flash(kind, at);
        }
        let carried = craft_blast_velocity(core, self.facts, trigger, struck);
        self.weapon_stage().0.play_blast(trigger, at, carried);
    }

    /// The Bomb blasts' own tick, and the wall bursts of what bounced since `before` was read.
    #[inline(never)]
    pub(crate) fn advance_blasts(&mut self, core: &SimRace, before: &super::BeforeProjectileStep) {
        if self.bomb_blasting {
            bomb::advance(&mut self.bomb_blasts, self.shockwave_fades, core.sim.dt);
            self.bomb_blasting = self.bomb_blasts.iter().any(Option::is_some);
        }
        // HD's collapse effect is not played here: no port runs an HD title.
        self.plasma.advance(core.sim.dt);
        for slot in before.flying.slots() {
            let projectile = &core.sim.world.projectiles.slots[slot];
            if bounced_this_tick(projectile.kind, before.bounces[slot], projectile.bounces) {
                self.weapon_stage().0.play_bounce(projectile);
            }
        }
    }

    /// The fire riding the Quake wave's fronts, after the simulation has moved the wave.
    // Out of line: `Race::tick_body` is close to what a MIPS branch reaches.
    #[inline(never)]
    pub(crate) fn advance_quake(&mut self, core: &SimRace) {
        if !self.armed {
            return;
        }
        let rides = core.sim.quake_hit.rides_wave();
        let wave = core.sim.world.quake;
        let sections = wave.map_or([None; 2], |wave| wave_sections(core, &wave, rides));
        let mut flashes = [None; 2];
        for (front, section) in sections.into_iter().enumerate() {
            match section {
                Some(section) => {
                    let (left, right, _) = section;
                    flashes[front] = super::quake::ride_front(
                        &mut self.stage,
                        &self.handles,
                        &mut self.quake[front],
                        section,
                    )
                    .then_some(((left + right) * 0.5, left));
                }
                None if wave.is_none() || front > 0 => {
                    super::quake::release_front(&mut self.stage, &mut self.quake[front]);
                }
                None => {}
            }
        }
        // One flash a tick, the nearer front's, at the span's first edge point.
        if let Some(at) = nearest_flash(flashes, core.ship().physics.body.position) {
            self.flash(flash::QUAKE, at);
        }
    }

    /// The sparks of every slot `hits` says a hit landed on, at the locators `fired` by the race.
    // Out of line: `Race::tick_body` is close to what a MIPS branch reaches.
    #[inline(never)]
    pub(crate) fn throw_hit_sparks(
        &mut self,
        core: &SimRace,
        hits: &[WeaponHit],
        fired: &[Fired],
        leach: bool,
    ) {
        if !self.armed {
            return;
        }
        let trigger = if leach {
            Trigger::LeachHitSpark
        } else {
            Trigger::HitSpark
        };
        for (slot, (hit, nodes)) in hits.iter().zip(fired).enumerate() {
            if !hit.landed {
                continue;
            }
            for &node in nodes.iter().flatten() {
                self.hit_sparks.draw(
                    &mut self.stage,
                    &self.handles,
                    core,
                    (slot, node),
                    trigger,
                    HIT_SPARK_SEVERITY,
                );
            }
        }
    }

    /// The spark of a craft-to-craft or cage contact ([`Race::contact_spark`]).
    // Out of line: `Race::tick_body` is close to what a MIPS branch reaches.
    #[inline(never)]
    pub(crate) fn throw_contact_spark(
        &mut self,
        core: &SimRace,
        at: (usize, usize),
        impulse: f32,
        damaged: bool,
    ) {
        if !self.armed {
            return;
        }
        let trigger = if damaged {
            Trigger::HitSpark
        } else {
            Trigger::CollisionSparkNoDamage
        };
        self.hit_sparks.draw(
            &mut self.stage,
            &self.handles,
            core,
            at,
            trigger,
            spark_severity(damaged, impulse),
        );
    }

    /// The LeachBeams' charge, energy effect and ribbon, on this tick's pulses.
    // Out of line: `Race::tick_body` is close to what a MIPS branch reaches.
    #[inline(never)]
    pub(crate) fn advance_leeches(
        &mut self,
        core: &SimRace,
        pulses: &[Option<LeachPulse>; LEACH_POOL],
    ) {
        if !self.armed {
            return;
        }
        self.leeches
            .advance_charge(core, &mut self.stage, &self.handles);
        for (at, pulse) in pulses.iter().enumerate() {
            self.leeches
                .advance_beam(core, &mut self.stage, &self.handles, *pulse, at);
        }
    }

    pub(crate) fn armed(&self) -> bool {
        self.armed
    }

    pub(crate) fn leeches(&self) -> &Leeches {
        &self.leeches
    }

    pub(super) fn leach_vertices(
        &self,
        core: &SimRace,
        right: Vec3,
        up: Vec3,
    ) -> Vec<oag_mesh::mesh::GpuVertex> {
        self.leeches.ribbon_vertices(core, right, up)
    }

    /// The Repulsors' particles and field models, after the simulation has moved the waves.
    // Out of line: `Race::tick_body` is close to what a MIPS branch reaches.
    #[inline(never)]
    pub(crate) fn advance_repulsors(&mut self, core: &SimRace) {
        if self.armed {
            let spawned = self.repulsors.advance(core, &mut self.stage, &self.handles);
            for firer in spawned.into_iter().flatten() {
                self.flash(flash::REPULSER, firer);
            }
        }
    }

    // Out of line: `Race::tick_body` is close to what a MIPS branch reaches.
    #[inline(never)]
    pub(crate) fn flash(&mut self, kind: flash::Kind, at: Vec3) {
        if let Some(screen) = &mut self.screen_flash {
            screen.start(kind, at);
        }
    }

    // Out of line: `Race::tick_body` is close to what a MIPS branch reaches.
    #[inline(never)]
    /// `Ship_SetState` case 3 and `Ship_UpdateRespawn` start kind 6 for the local player only.
    pub(crate) fn flash_player_reset(&mut self, core: &SimRace, slot: usize) {
        if slot == core.player_slot() {
            self.flash(flash::RESET, Vec3::ZERO);
        }
    }

    /// The washes a craft's destruction starts, once a tick after the destroyed-craft pass.
    /// Returns the player's edges, which the camera shakes by.
    // Out of line: `Race::tick_body` is close to what a MIPS branch reaches.
    #[inline(never)]
    pub(crate) fn advance_destroyed(&mut self, core: &SimRace) -> Edges {
        // The edges step every tick, armed or not: they are the one holder of them on a port.
        let player = core.player_slot();
        let mut players = Edges::default();
        for slot in 0..usize::from(core.sim.world.ship_count) {
            let position = core.sim.world.ships[slot].physics.body.position;
            let edges = self.craft_edges.step(&core.sim, slot);
            if slot == player {
                players = edges;
            }
            let Edges {
                wrecked,
                out_of_race,
                blew_up,
                ..
            } = edges;
            if !self.armed {
                continue;
            }
            // Only on an edge: a hull's matrix is not free to build.
            let model = || model_matrix_of(&core.sim.world.ships[slot]);
            if wrecked && core.sim.destroyed.blast_at == BlastAt::Explosion {
                self.explode(core, slot, model());
            }
            if out_of_race {
                self.flash(flash::BLAST, position);
                if core.sim.destroyed.blast_at == BlastAt::DwellEnd {
                    self.wrecked_at[slot] = Some((position, model()));
                }
                self.wreck
                    .throw_nodes(&mut self.stage, &self.handles, core, slot);
            }
            if blew_up && let Some((at, model)) = self.wrecked_at[slot].take() {
                self.flash(blown_kind(slot, player), at);
                self.explode(core, slot, model);
            }
        }
        players
    }

    fn explode(&mut self, core: &SimRace, slot: usize, model: Mat4) {
        let started = self
            .wreck
            .explode(&mut self.stage, &self.handles, core, slot, model);
        if let Some((position, up)) = started
            && spawn_ship_shockwave(&mut self.bomb_blasts, position, up)
        {
            self.bomb_blasting = true;
        }
    }

    /// [`CraftEdges::wreck_gone`].
    pub(crate) fn wreck_gone(&self, slot: usize) -> bool {
        self.craft_edges.wreck_gone(slot)
    }

    // Out of line: `Race::tick_body` is close to what a MIPS branch reaches.
    #[inline(never)]
    pub(crate) fn advance_screen_flash(&mut self, dt: f32) {
        if let Some(screen) = &mut self.screen_flash {
            screen.advance(dt, self.flash_eye);
        }
    }

    pub(super) fn flash_colour(&self) -> Option<[f32; 4]> {
        self.screen_flash.as_ref().and_then(ScreenFlash::colour)
    }

    pub(crate) fn advance_shields(&mut self, core: &SimRace) {
        super::shield::advance(&mut self.shields, core);
    }

    pub(crate) fn hit_shield(&mut self, slot: usize) {
        self.shields[slot].hit();
    }

    /// Schedules the burst of `slot`'s absorb.
    // Out of line: `Race::tick_body` is close to what a MIPS branch reaches.
    #[inline(never)]
    pub(crate) fn schedule_absorb(&mut self, slot: usize) {
        // Nothing is scheduled until a burst is set.
        self.absorb.schedule(slot);
    }

    // Out of line: `Race::tick_body` is close to what a MIPS branch reaches.
    #[inline(never)]
    pub(crate) fn advance_stage(&mut self, core: &SimRace) {
        self.hit_sparks.advance(&mut self.stage, core);
        self.wreck.advance(&mut self.stage, core);
        let effect = self.handles.get(Trigger::ShieldAbsorb).cloned();
        self.absorb
            .advance(core, &mut self.stage, effect.as_ref(), |_, _, _| {});
        let _span = oag_physics::tick_span::enter(oag_physics::tick_span::Part::Particles);
        self.stage.advance(core.sim.dt, &mut self.rng);
    }
}

impl Race {
    /// Each slot's `Ship Collision Fx` locators, model space
    /// (`oag_mesh::locators::collision_fx_locators`): where an absorb bursts and where hit and
    /// contact sparks are thrown, on a title whose path is read.
    pub fn set_effect_anchors(&mut self, title: &oag_title::Title, anchors: Vec<Vec<SparkAnchor>>) {
        let fx = &mut self.fx.weapons;
        fx.absorb.anchors = anchors
            .iter()
            .map(|slot| slot.iter().map(|anchor| anchor.position).collect())
            .collect();
        fx.hit_sparks = Sparks::new(match title.effect_on(Trigger::HitSpark) {
            Some(_) => anchors,
            None => Vec::new(),
        });
    }

    /// Arms the weapons' effects of a race with no view: `library` is the effects of the race
    /// (`craft_fx::spark_art` loads every one), `title` the title they are, `instances` the
    /// effects the port can hold at once (`psys::MAX_INSTANCES` on a desktop).
    pub fn set_weapon_effects(
        &mut self,
        title: &oag_title::Title,
        library: &psys::Library,
        instances: usize,
    ) {
        let fx = &mut self.fx.weapons;
        fx.stage = psys::Stage::with_instances(instances);
        fx.armed = true;
        fx.absorb.burst = absorb_burst_for(title);
        fx.plasma = PlasmaBlasts {
            hd: title.weapon_models.plasma_blast_hd.is_some(),
            law: title
                .weapon_models
                .plasma_blast_pulse
                .map(|blast| blast.law),
            ..PlasmaBlasts::default()
        };
        fx.handles = EffectHandles::resolve(title, library);
        fx.facts = WeaponFacts {
            plasma_head_unscaled: title.effects.plasma_head_unscaled.is_some(),
            bomb_effects: title.effects.bomb_effects,
            mine_glow: title.effects.mine_glow,
            plasma_lightning: title.weapon_models.plasma_blast_hd.is_some()
                || title.weapon_models.plasma_blast_pulse.is_none(),
            craft_blast_carry: title.effects.craft_blast_carry.is_some(),
            forced_blast_velocity: None,
        };
        fx.shockwave_fades = title
            .weapon_models
            .bomb_blast_pulse
            .is_some_and(|blast| blast.shockwave_fades);
        fx.hd_bomb_blast = title.weapon_models.bomb_blast_hd.is_some();
    }

    /// Arms the absorb burst alone: every other effect's trigger stays unanswered.
    // Out of line: the port's load functions are close to what a MIPS branch reaches.
    #[inline(never)]
    pub(crate) fn set_absorb_effect(
        &mut self,
        title: &oag_title::Title,
        library: &psys::Library,
        instances: usize,
        anchors: Vec<Vec<SparkAnchor>>,
    ) {
        let fx = &mut self.fx.weapons;
        fx.stage = psys::Stage::with_instances(instances);
        fx.handles = EffectHandles::resolve(title, library);
        fx.absorb.burst = absorb_burst_for(title);
        fx.absorb.anchors = anchors
            .iter()
            .map(|slot| slot.iter().map(|anchor| anchor.position).collect())
            .collect();
    }

    /// Arms the screen washes where `title`'s own source draws them: every kind on the PSP
    /// disc's measured draws, the Quake's alone where only that one is measured.
    pub fn set_screen_flash(&mut self, title: &oag_title::Title, platform: oag_disc::Platform) {
        self.fx.weapons.screen_flash = if title.looks.measured_draws.applies(platform) {
            Some(ScreenFlash::default())
        } else {
            title
                .effects
                .quake_look
                .flash
                .then(|| ScreenFlash::only(flash::QUAKE))
        };
    }

    /// The wreck's `Ship Collision Fx` locators per slot (`shipwreck.vex`), which the
    /// destruction effects ride. A slot with none throws no node effect.
    pub fn set_wreck_locators(
        &mut self,
        title: &oag_title::Title,
        locators: Vec<Vec<oag_mesh::locators::SparkAnchor>>,
    ) {
        self.fx.weapons.wreck = WreckFx::for_title(title, locators);
    }

    /// The port camera's eye, which a flash's falloff is measured from.
    pub fn set_effect_camera_eye(&mut self, eye: Vec3) {
        self.fx.weapons.flash_eye = eye;
    }

    /// The port camera's back axis in world space, which a title's Bomb rays face.
    pub fn set_effect_camera_back(&mut self, back: Vec3) {
        self.fx.weapons.camera_back = back;
    }

    /// Whether the port's camera hides the player's own hull (a cockpit view).
    pub fn set_own_hull_hidden(&mut self, hidden: bool) {
        self.fx.weapons.own_hull_hidden = hidden;
    }
}
