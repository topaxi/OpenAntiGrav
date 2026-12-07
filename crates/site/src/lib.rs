//! The website's background: [`Site`] is the race and who flies slot 0; [`draw`] puts it
//! on a surface or a texture as wire; [`camera`] frames it.

pub mod camera;
pub mod craft;
pub mod draw;
pub mod wire;

#[cfg(target_arch = "wasm32")]
mod web;

use oag_core::math::Vec3;
use oag_gameplay::{Controller, InputSnapshot, PlayerInputs};
use oag_raceplay::{Race, ViewSetup, site};

/// The simulation's fixed step (ADR-0007).
pub const TICK_SECONDS: f64 = 1.0 / 60.0;

/// How long a player may leave the pad untouched before the AI takes the craft back
/// and the camera returns to the attract view.
pub const IDLE_SECONDS: f64 = 20.0;

/// The chase view's grid cell, in world units ([`wire::grid`]).
pub const FINE_CELL: f32 = 10.0;

/// How far from the chase camera the fine grid has faded out.
pub const FINE_FADE: f32 = 420.0;

/// The slot a player is handed.
pub const PLAYER_SLOT: usize = 0;

/// Who flies the player's slot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// Every craft the AI's; the isometric camera follows the field.
    Attract,
    /// A person flies [`PLAYER_SLOT`] under the chase camera.
    Playing {
        /// Ticks since the last input that was not at rest.
        idle_ticks: u32,
    },
}

/// One craft's pose for drawing.
#[derive(Debug, Clone, Copy)]
pub struct Pose {
    pub position: Vec3,
    pub right: Vec3,
    pub up: Vec3,
    pub forward: Vec3,
}

/// The race and its takeover state.
#[allow(missing_debug_implementations)]
pub struct Site {
    pub race: Race,
    pub mode: Mode,
    pub track: oag_trackfile::Track,
}

impl Site {
    /// The site's race, before its first tick.
    #[must_use]
    pub fn new(seed: u64) -> Self {
        let track = oag_trackfile::infinity::track();
        let race = site::start(
            site::setup(track.clone(), site::handling(), seed),
            ViewSetup::headless(),
        );
        Self {
            race,
            mode: Mode::Attract,
            track,
        }
    }

    /// Hands [`PLAYER_SLOT`] to a person: the autopilot lets go of it.
    pub fn take_over(&mut self) {
        if self.mode != Mode::Attract {
            return;
        }
        self.race.core.sim.set_autopilot(false);
        self.race.core.sim.world.controllers[PLAYER_SLOT] = Controller::Local;
        self.mode = Mode::Playing { idle_ticks: 0 };
    }

    /// Gives the craft back to the autopilot and returns to the attract view.
    pub fn release(&mut self) {
        if self.mode == Mode::Attract {
            return;
        }
        self.race.core.sim.world.controllers[PLAYER_SLOT] = Controller::Ai;
        self.race.core.sim.set_autopilot(true);
        self.mode = Mode::Attract;
    }

    /// Steps one tick. `pad` is the person's input, read only while playing.
    pub fn tick(&mut self, pad: InputSnapshot) {
        let mut inputs = PlayerInputs::none();
        if let Mode::Playing { idle_ticks } = self.mode {
            let active =
                pad.buttons.held_mask() != 0 || pad.stick_x.abs() > 0.2 || pad.stick_y.abs() > 0.2;
            let idle_ticks = if active { 0 } else { idle_ticks + 1 };
            self.mode = Mode::Playing { idle_ticks };
            inputs.set(PLAYER_SLOT, pad);
            if f64::from(idle_ticks) * TICK_SECONDS > IDLE_SECONDS {
                self.release();
            }
        }
        self.race.tick(&inputs);
        self.race.core.sim.drain_cues();
        self.race.core.sim.drain_mod_sounds();
    }

    /// What to draw this frame through `camera` on a `width` x `height` target: the
    /// isometric view while attracting, the chase view while a person plays.
    pub fn frame(
        &self,
        camera: &mut camera::Camera,
        width: u32,
        height: u32,
        ease: f32,
    ) -> (draw::Frame, Vec<wire::Segment>) {
        let poses = self.poses();
        let aspect = width as f32 / height.max(1) as f32;
        let scale = height as f32 / 1080.0;
        let mut craft = Vec::new();
        let (view_projection, line, fade, craft_scale) = match self.mode {
            Mode::Attract => (camera.attract(&poses, aspect, ease), 1.6, 0.0, 8.0),
            Mode::Playing { .. } => (
                camera.chase(&poses[PLAYER_SLOT], aspect, ease),
                1.8,
                1800.0,
                2.0,
            ),
        };
        for (slot, pose) in poses.iter().enumerate() {
            wire::craft(pose, craft::Design::for_slot(slot), craft_scale, &mut craft);
        }
        (
            draw::Frame {
                view_projection,
                eye: camera.eye(),
                width,
                height,
                line: (line * scale).max(1.0),
                fade,
                fine: if matches!(self.mode, Mode::Playing { .. }) {
                    FINE_FADE
                } else {
                    0.0
                },
                track: true,
            },
            craft,
        )
    }

    /// Every racing craft's pose.
    #[must_use]
    pub fn poses(&self) -> Vec<Pose> {
        let world = &self.race.core.sim.world;
        world.ships[..usize::from(world.ship_count)]
            .iter()
            .map(|ship| {
                let body = &ship.physics.body;
                Pose {
                    position: body.position,
                    right: body.right(),
                    up: body.up(),
                    forward: body.forward(),
                }
            })
            .collect()
    }
}
