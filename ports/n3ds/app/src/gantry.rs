//! The start gantry as Pulse draws it: its model, seen by its own camera into the card the
//! circuit's slot 8 quad samples (`n3ds-packer --gantry`), run by the desktop's own clock
//! and hidden sets (`oag_raceplay::gantry`).

use std::cell::Cell;

use oag_console_pack as pack;
use oag_core::math::Mat4;
use oag_raceplay::gantry::{BoardTracker, Clock, race_clock};

use crate::gpu;
use crate::moving::Moving;
use crate::scene::Scene;

/// The original's target (`oag_title::adverts::Adverts::target` on Pulse).
const CARD: (u16, u16) = (128, 128);

pub struct Gantry {
    pub scene: Scene,
    pub card: gpu::Card,
    /// The card's camera, into the GPU's clip space.
    camera: Mat4,
    tracker: Cell<BoardTracker>,
    /// The race tick last drawn: an earlier one is a race begun again.
    tick: u64,
}

impl Gantry {
    pub fn load(packed: &[u8], moving: &[u8]) -> Result<Self, String> {
        let packed = pack::read(packed).map_err(|e| e.to_string())?;
        let mut scene = Scene::load(&packed)?;
        let moving = Moving::read(moving, packed.draws.len())?;
        let view = moving
            .card
            .view
            .ok_or("the gantry's .move file has no camera")?;
        scene.set_moving(moving);
        // Depth 0 to 1 into the GPU's -1 near and 0 far: z less w.
        let mut camera = Mat4::from_cols_array(&view);
        for axis in [
            &mut camera.x_axis,
            &mut camera.y_axis,
            &mut camera.z_axis,
            &mut camera.w_axis,
        ] {
            axis.z -= axis.w;
        }
        Ok(Self {
            scene,
            card: gpu::Card::new(CARD.0, CARD.1).ok_or("out of video memory for the card")?,
            camera,
            tracker: Cell::default(),
            tick: 0,
        })
    }

    /// The draws the board shows as last placed, in the pack's order, which is the
    /// desktop's for a card.
    pub fn shown(&self) -> Vec<usize> {
        (0..self.scene.draws.len())
            .filter(|&i| !self.scene.is_hidden(i))
            .collect()
    }

    /// Draws the card as `race`'s clock has the board: once a frame, before the eyes.
    pub fn draw(&mut self, screen: &mut gpu::Gpu, race: &oag_raceplay::Race) {
        let tick = race.core.sim.world.tick;
        if tick < self.tick {
            self.tracker.set(BoardTracker::default());
        }
        self.tick = tick;
        // Pulse's clock: a port of another title takes its own here.
        let seconds = race_clock(&Clock::PULSE, &self.tracker, race);
        self.scene.animate(seconds);
        let which = self.shown();
        let camera = self.camera;
        let rows = |model: Mat4| (camera * model).transpose().to_cols_array_2d();
        screen.card(&self.card);
        screen.matrix(rows(Mat4::IDENTITY));
        self.scene.draw_moving(screen, &which, &rows, None);
    }
}
