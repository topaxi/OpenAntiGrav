//! One craft in Time Trial on a Pulse circuit: load from the disc's own `track.vex` and
//! handling XML, then one 60 Hz tick from an [`InputSnapshot`].
//!
//! **A copy of the player's part of `oag_raceplay`'s load and tick**, which cannot build
//! for a console (`zip`, through `oag-mod`). Each block names its source; `check/` runs
//! the real race and this one on the same input and compares them tick by tick. Left out:
//! opponents, weapons and pickups, the free lap turbo, standings and cues.

use oag_core::hash::StateHasher;
use oag_core::math::Vec3;
use oag_gameplay::grid_walk;
use oag_gameplay::world::World;
use oag_gameplay::{
    ControlScheme, Pose, collision_world, handling::handling_for, ship_controls,
    spawn::rig_spawn_height,
};
use oag_physics::{CollisionWorld, Environment, Evaluated, Ray, Raycaster};
use oag_race::recovery::{PLAYER_RESCUE_HALF_WIDTHS, RESPAWN_GIVE_UP, ResetTriggers, Trigger};
use oag_race::{Course, Mode, RaceState, SpeedClass};
use oag_tables::handling;
use oag_vex::track::AiTrack;
use oag_vex::{collision, pads, vex};

pub mod countdown;
pub mod disc_offer;
pub mod field;
pub mod fx;
pub mod gantry;
pub mod glow;
pub mod menu;
pub mod painter;
pub mod plans;
pub mod results;
pub mod replay;
pub mod screens;
pub mod shell;
#[cfg(feature = "sound")]
pub mod sound;
#[cfg(feature = "sound")]
pub mod soundtest;
mod spline;
pub mod tuning;
pub mod ui;
#[cfg(feature = "sound")]
pub mod voices;
// The files themselves, so there is one of each.
#[path = "../../../../crates/raceplay/src/breadcrumbs.rs"]
#[allow(dead_code)]
mod breadcrumbs;
#[path = "../../../../crates/raceplay/src/spline_table.rs"]
mod spline_table;

pub use oag_core::buttons::{Button, Input};
pub use oag_gameplay::InputSnapshot;
pub use spline::Spline;

pub const TICK_SECONDS: f32 = 1.0 / 60.0;
/// `oag_raceplay::SEED`.
const SEED: u64 = 1;
/// The speed class raced.
pub const CLASS: &str = "VENOM";

/// The three files of the user's disc this reads.
pub struct Files<'a> {
    pub track: &'a [u8],
    /// The team's `handlingstats.xml`.
    pub handling: &'a [u8],
    /// `Data\XML\HandlingStats.xml`.
    pub global: &'a [u8],
}

pub struct Drive {
    pub world: Box<World>,
    pub collision: CollisionWorld,
    spline: Spline,
    course: Course,
    cage: Option<oag_gameplay::cage::CageTrack>,
    speed_pads: Vec<pads::PadVolume>,
    pad_distance: Vec<f32>,
    pad_current: Option<usize>,
    pad_previous: Option<Vec3>,
    env: Environment,
    triggers: ResetTriggers,
    rescue_distance: f32,
    last_on_track: u32,
    crumbs: breadcrumbs::Breadcrumbs,
    cooldown: u32,
    in_a_row: u32,
    given_up: bool,
    distant_ticks: u32,
    pub respawns: u32,
    /// The craft was moved by a respawn this tick: a camera should snap.
    pub moved: bool,
    /// The last tick's wall contacts, for the check and the screen.
    pub wall_contacts: u32,
    /// Ticks on a new speed pad.
    pub pads_crossed: u32,
    /// `<ExternalCameraClose>`, the chase view a fresh profile starts on.
    pub camera: handling::ExternalCamera,
    /// `<BackwardCamera>` and the title's two values the file does not carry.
    pub rear: handling::Camera,
    pub rear_rig: oag_title::look_back::LookBackRig,
}

fn text<E: core::fmt::Display>(what: &str) -> impl Fn(E) -> String {
    move |e| format!("{what}: {e}")
}

impl Drive {
    /// `oag_raceplay`'s `load/sim.rs`, `load/global.rs` and `Race::start`, for one person.
    pub fn load(files: &Files<'_>) -> Result<Self, String> {
        let title = oag_pulse::TITLE;
        let blob = files.track;
        let ai: AiTrack = oag_vex::track::from_vex(blob, "track.vex")?;
        let nodes = vex::nodes(blob).map_err(text("track.vex"))?;
        let classes = vex::classes_of(blob).map_err(text("track.vex"))?;
        let start = classes
            .start_position
            .and_then(|class| nodes.iter().find(|n| n.class_id == class))
            .and_then(|node| {
                oag_vex::track::start_position(blob.get(node.payload())?, vex::byte_order(blob))
            })
            .ok_or("track.vex has no Start Position")?;
        let solid = collision::from_vex(blob).map_err(text("collision"))?;
        let collision =
            collision_world(&solid).with_tie(match title.race.later_collider_wins_tie.value {
                true => oag_physics::collide::Tie::LastCollider,
                false => oag_physics::collide::Tie::FirstCollider,
            });
        let speed_pads = classes
            .speedup_pad
            .map(|class| pads::volumes(blob, &nodes, class))
            .unwrap_or_default();

        let stats = handling::from_blob(files.handling).map_err(text("handlingstats.xml"))?;
        let global = handling::global_from_blob(files.global)
            .map_err(text("HandlingStats.xml"))?
            .ok_or("HandlingStats.xml has no <Global> block")?;
        let (pad_tunables, gravity, _) = global
            .class_named(CLASS)
            .ok_or("HandlingStats.xml has no block for the class")?;
        let skill = oag_gameplay::handling::DEFAULT_SKILL_LEVEL;
        let handling = handling_for(&stats, CLASS, pad_tunables, global.special, skill)
            .ok_or("the team's file has no block for the class")?;

        let spline = Spline::from_track(&ai);
        let header = oag_vex::track::cage_flag_in_vex(blob);
        let cage = oag_gameplay::cage::CageTrack::new(&ai, header);
        let course = Course::from_track(&ai, Some(Vec3::from_array(start.position)))
            .ok_or("the track's paths do not close into a lap")?;

        // `launch_hover::{craft_inertia, physics_rig, physics_laws}` with no craft laws.
        let mut laws = oag_physics::laws::Laws::PULSE;
        if let Some(collision) = global.collision {
            laws.wall_restitution = collision.ship_wall_cof_r;
        }
        let mode = Mode::TimeTrial;
        let env = Environment {
            class_gravity_scale: gravity.airborne,
            class_gravity_term: oag_physics::passive::ClassGravityTerm::Grounded,
            laws,
            start_boost: global.start_boost.map(|b| oag_physics::launch::StartBoost {
                window_start: b.window_start,
                window_end: b.window_end,
                stall_end: b.stall_end,
                overall_duration: b.overall_duration,
                stall_mul: b.stall_mul,
                normal_mul: b.normal_mul,
                boost_mul: b.boost_mul,
                graded: mode.grades_launch(),
            }),
            damage_rules: oag_physics::DamageRules {
                weapons: mode.weapons_enabled(),
                fixed: None,
                recovery: oag_physics::Recovery::PULSE,
                ..oag_gameplay::damage_rules(mode)
            },
            barrel_rolls: true,
            ..Environment::default()
        };
        let destroyed = title.destroyed.value;
        let env = Environment {
            destroy_sequence: oag_physics::damage::DestroySequence {
                explosion_secs: destroyed.explosion_secs,
                dwell_secs: destroyed.dwell_secs,
                settle: destroyed.settle.map(|s| (s.after_secs, s.speed_squared)),
            },
            ..env
        };

        let mut world = Box::new(World::new(SEED));
        world.ship_count = 1;
        world.race = [RaceState::new(mode, SpeedClass::census(CLASS).unwrap_or(SpeedClass::VENOM));
            oag_gameplay::MAX_PLAYERS];
        let ship = &mut world.ships[0];
        ship.active = true;
        ship.handling = handling;
        ship.physics.body.mass = handling.physical.mass;
        ship.physics.body.inertia = oag_physics::forces::ship_inertia();
        ship.physics.hover_rig = oag_physics::hover::Rig::TWO_POINT;
        ship.physics.steer_ramp_clamped = false;
        ship.physics.air_pitch_bias = true;
        ship.physics.pitch_gate = true;
        ship.physics.sideshift_grid_gate = true;
        ship.physics.turbo_running_laws = true;
        ship.physics.inertia_frame = oag_physics::InertiaFrame::World;
        oag_physics::damage::reset(&mut ship.physics, &handling.dimensions);

        // Grid slot 1, where a solo mode starts: the walked grid of `Race::start` and
        // `spawn.rs::grid_poses`.
        let height = rig_spawn_height(&handling, None, &ship.physics.hover_rig);
        let walked = grid_walk::walk(
            &ai,
            Vec3::from_array(start.position),
            grid_walk::RECORD_SCALE,
        )
        .ok_or("the grid walk does not find the track under the Start Position")?;
        ship.place_at(on_ground(walked[0], &collision, height));

        let position = ship.physics.body.position;
        let last_on_track = spline
            .nearest(position)
            .and_then(|(index, _, _)| u32::try_from(index).ok())
            .unwrap_or(0);
        let rescue_distance = spline.max_half_width() * PLAYER_RESCUE_HALF_WIDTHS;
        // Built before the first tick, so that tick does not pay for it.
        let _ = collision.raycast(Ray::new(position, Vec3::NEG_Y, 10.0), None, true);
        Ok(Self {
            pad_distance: vec![0.0; speed_pads.len()],
            world,
            collision,
            spline,
            course,
            cage,
            speed_pads,
            pad_current: None,
            pad_previous: None,
            env,
            triggers: ResetTriggers::PULSE,
            rescue_distance,
            last_on_track,
            crumbs: breadcrumbs::Breadcrumbs::seeded(position),
            cooldown: 0,
            in_a_row: 0,
            given_up: false,
            distant_ticks: 0,
            respawns: 0,
            moved: false,
            wall_contacts: 0,
            pads_crossed: 0,
            camera: stats.external_camera_close,
            rear: stats.backward_camera,
            rear_rig: oag_pulse::TITLE.race.look_back_rig,
        })
    }

    /// One fixed tick: `tick.rs::tick_body` and `player_step.rs`, the parts one person's
    /// craft goes through.
    pub fn tick(&mut self, snapshot: &InputSnapshot) -> Evaluated {
        let tick = self.world.tick;
        let ship = &mut self.world.ships[0];
        ship.physics.on_grid = RaceState::thrust_gated(tick + 1);
        ship.physics.released = !RaceState::thrust_gated(tick + 1);
        ship.physics.four_corner = false;
        ship.physics.wrong_way_kill = false;
        ship.physics.hover_cap = None;

        let mut controls = ship_controls(snapshot, ControlScheme::Veteran);
        if RaceState::thrust_gated(tick) {
            controls.thrust = 0.0;
        }

        let body = ship.physics.body.position;
        let nearest = self.spline.nearest(body);
        let index = nearest.map(|(index, _, _)| index);
        let located = nearest.map(|(_, s, _)| Vec3::from_array(s.pos));
        let track_sample = nearest.map(|(_, s, _)| Spline::track_sample(s));
        let flags = nearest.map(|(_, s, _)| s.flags);
        let next = index
            .and_then(|i| self.spline.sample(i + 1))
            .map(Spline::track_sample);
        if let Some((index, _, distance)) = nearest
            && distance <= self.rescue_distance
        {
            self.last_on_track = u32::try_from(index).unwrap_or(0);
        }
        if let Some(index) = index {
            self.world.ships[0].segment = u16::try_from(index).unwrap_or(u16::MAX);
        }
        let pad_hit = self.speed_pad(body);
        let env = Environment {
            track_sample,
            track_sample_next: next,
            pad_hit,
            thrust_scale: 1.0,
            ..self.env
        };
        let ship = &mut self.world.ships[0];
        ship.pending_thrust_scale = 1.0;
        let handling = ship.driven_handling();
        let evaluated = oag_physics::step(
            &mut ship.physics,
            &controls,
            &handling,
            &env,
            &self.collision,
            TICK_SECONDS,
        );
        let reset_contact =
            oag_physics::reset::contact(&ship.physics, &ship.handling, &env, &self.collision, body)
                .is_some();
        let cage = oag_gameplay::cage::pass(
            self.cage.as_ref(),
            &mut ship.physics,
            &ship.handling,
            &evaluated.wall,
            false,
        );
        self.wall_contacts = u32::from(evaluated.wall.contacts > evaluated.wall.floor_contacts);
        let physics = &ship.physics;
        self.crumbs.lay(
            physics.body.position,
            physics.body.linear_velocity.length(),
            physics.grounded,
            flags.unwrap_or(0),
        );

        self.rescue(reset_contact, located, cage.reset);
        self.world.tick += 1;

        // `player_step.rs::advance_player_rules`.
        let position = self.world.ships[0].physics.body.position;
        let spoiled = evaluated.wall.resolved.is_some() && !evaluated.shield.absorbed;
        if spoiled {
            self.world.race[0].spoil_lap();
        }
        let now = self.world.tick;
        self.world.race[0].update(
            &self.course,
            position,
            now,
            TICK_SECONDS,
            evaluated.wall.impact,
        );
        evaluated
    }

    /// `pads.rs::{pad_sweep, test_speedup_pads}`.
    fn speed_pad(&mut self, position: Vec3) -> Option<Vec3> {
        let previous = self.pad_previous.replace(position);
        let moved = previous.map_or(f32::INFINITY, |from| position.distance(from));
        let sweep: Vec<Vec3> = match previous {
            Some(from) if (0.0..25.0).contains(&moved) && moved > 0.0 => (1..=4u32)
                .map(|step| from.lerp(position, step as f32 / 4.0))
                .collect(),
            _ => vec![position],
        };
        let mut hit = None;
        for (index, pad) in self.speed_pads.iter().enumerate() {
            self.pad_distance[index] -= moved;
            if self.pad_distance[index] > 0.0 {
                continue;
            }
            self.pad_distance[index] = pad.distance(position.to_array());
            if hit.is_none()
                && sweep.iter().any(|p| pad.contains(p.to_array()))
                && let Some(direction) = pad.direction()
            {
                hit = Some((index, Vec3::from_array(direction)));
            }
        }
        let entered = hit.map(|(index, _)| index);
        if entered != self.pad_current {
            self.pad_current = entered;
            self.pads_crossed += u32::from(entered.is_some());
        }
        hit.map(|(_, direction)| direction)
    }

    fn armed(&self, trigger: Trigger) -> bool {
        trigger.armed(self.cooldown, self.given_up)
    }

    /// `player_step.rs::rescue_player` with `respawn.rs`'s triggers and reset.
    fn rescue(&mut self, reset_contact: bool, located: Option<Vec3>, cage: bool) {
        self.moved = false;
        self.cooldown = self.cooldown.saturating_sub(1);
        let ship = &self.world.ships[0];
        let alive = ship.physics.craft_state == oag_physics::CraftState::Racing;
        let reset = self.armed(self.triggers.reset_zone) && reset_contact;
        let airborne = self.armed(self.triggers.airborne)
            && ship.physics.time_airborne > self.triggers.airborne_seconds;
        let units = self.triggers.distance_units;
        let far = located.is_some_and(|sample| {
            ship.physics.body.position.distance_squared(sample) > units * units
        });
        self.distant_ticks = if far {
            self.distant_ticks.saturating_add(1)
        } else {
            0
        };
        let distant = self.armed(self.triggers.distance)
            && self.distant_ticks >= self.triggers.distance_ticks;
        let cage = cage && self.armed(self.triggers.cage);
        if alive && (airborne || distant || reset || cage) {
            self.reset();
        } else if self.cooldown == 0 {
            self.in_a_row = 0;
        }
    }

    /// `respawn.rs::{reset, respawn, put_back}` and `charge_the_reset`.
    fn reset(&mut self) {
        let rules = self.env.damage_rules;
        let ship = &mut self.world.ships[0];
        let charge = (ship.physics.shield - 1.0).clamp(0.0, self.triggers.shield_charge);
        if charge > 0.0 {
            oag_physics::damage::apply_weapon(
                &mut ship.physics,
                &ship.handling.dimensions,
                charge,
                rules,
            );
        }
        let speed = self.crumbs.launch_speed();
        let crumb = self.crumbs.take_oldest();
        let repeats = self.crumbs.repeats();
        let (pose, velocity) = match breadcrumbs::relocate(&self.spline, crumb, speed) {
            Some(placed) => {
                let staggered = breadcrumbs::stagger(placed, repeats, TICK_SECONDS);
                let chosen = if self.crosses(placed.pose.position, staggered.pose.position) {
                    placed
                } else {
                    staggered
                };
                (chosen.pose, chosen.velocity)
            }
            None => {
                let Some(sample) = self.spline.sample(self.last_on_track as usize).copied() else {
                    return;
                };
                let ship = &self.world.ships[0];
                let height = rig_spawn_height(&ship.handling, None, &ship.physics.hover_rig);
                (Pose::on_racing_line(&sample, height), Vec3::ZERO)
            }
        };
        let ship = &mut self.world.ships[0];
        ship.place_at(pose);
        ship.physics.body.linear_velocity = velocity;
        self.distant_ticks = 0;
        self.respawns += 1;
        self.in_a_row += 1;
        self.cooldown = self.triggers.cooldown_ticks;
        self.given_up |= self.in_a_row >= RESPAWN_GIVE_UP;
        self.moved = true;
    }

    fn crosses(&self, from: Vec3, to: Vec3) -> bool {
        let shift = to - from;
        let length = shift.length();
        length > 0.0
            && self
                .collision
                .raycast(Ray::new(from, shift / length, length), None, true)
                .is_some()
    }

    pub fn hash(&self) -> u64 {
        let mut hasher = StateHasher::new();
        oag_gameplay::hash::write_world(&mut hasher, &self.world);
        hasher.finish()
    }
}

/// The end of `grid_poses`: the pose dropped onto the ground under it.
fn on_ground(mut pose: Pose, collision: &CollisionWorld, height: f32) -> Pose {
    let up = pose.orientation * Vec3::Y;
    let foot = pose.position - up * height;
    let origin = foot + Vec3::Y * 20.0;
    if let Some(hit) = collision.raycast(Ray::new(origin, Vec3::NEG_Y, 80.0), None, false) {
        pose.position = Vec3::new(foot.x, hit.point.y, foot.z) + up * height;
    }
    pose
}

impl Drive {
    /// The point `distance` units further along the lap than the craft.
    pub fn ahead(&self, distance: f32) -> Vec3 {
        let position = self.world.ships[0].physics.body.position;
        let count = self.course.len();
        let at = |i: usize| self.course.position(i % count).unwrap_or(position);
        let near = (0..count)
            .min_by(|&a, &b| {
                at(a)
                    .distance_squared(position)
                    .total_cmp(&at(b).distance_squared(position))
            })
            .unwrap_or(0);
        let mut travelled = 0.0;
        let mut i = near;
        while travelled < distance && i < near + count {
            travelled += at(i).distance(at(i + 1));
            i += 1;
        }
        at(i)
    }
}
