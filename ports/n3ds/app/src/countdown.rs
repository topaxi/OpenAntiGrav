//! The start countdown of a race with no gantry: the layout's digits over the `ReadyGo` ring,
//! each model in a perspective pass of its own, as the desktop draws them
//! (`docs/rendering/start-gantry.md`, "The start countdown on the original").

use n3ds_drive::countdown::{DIGITS, RING, Widget, widget};
use n3ds_drive::field::Field;
use n3ds_drive::painter::Fit;
use oag_console_pack as pack;
use oag_core::math::{Mat4, Vec3, Vec4};
use oag_hud::start_countdown::{self, Shown, place};
use oag_title::hud::StartCountdown;

use crate::gpu;
use crate::moving::Moving;
use crate::scene::{Scene, Textures};

/// The top screen.
const SCREEN: (f32, f32) = (400.0, 240.0);

struct Stood {
    scene: Scene,
    /// Widget centre and depth.
    place: Widget,
}

pub struct Countdown {
    art: StartCountdown,
    digits: Option<Stood>,
    ring: Option<Stood>,
    /// The HUD grid's share of the screen, on each axis.
    fit: [f32; 2],
    shown: Option<Shown>,
}

fn stand(field: &Field, file: &str, name: &str) -> Result<Option<Stood>, String> {
    let read = |extension| std::fs::read(format!("countdown/{file}.{extension}"));
    let (Ok(packed), Ok(moving)) = (read("pack"), read("move")) else {
        println!("no countdown {file} in the data folder: not drawn");
        return Ok(None);
    };
    let place = widget(&field.hud, name)?;
    let packed = pack::read(&packed).map_err(|e| e.to_string())?;
    let mut scene = Scene::load(&packed)?;
    scene.set_moving(Moving::read(&moving, packed.draws.len())?);
    Ok(Some(Stood { scene, place }))
}

impl Countdown {
    /// The title's countdown, or `None` where it has none.
    pub fn load(title: &oag_title::Title, field: &Field) -> Result<Option<Self>, String> {
        let Some(art) = title.hud_art.start_countdown else {
            return Ok(None);
        };
        let grid = field.hud.space.size;
        let scale = Fit::of(grid, SCREEN).scale;
        Ok(Some(Self {
            art,
            digits: stand(field, "digits", DIGITS)?,
            ring: stand(field, "ring", RING)?,
            fit: [grid.0 * scale / SCREEN.0, grid.1 * scale / SCREEN.1],
            shown: None,
        }))
    }

    /// Whether the race display is over it, as the desktop has Pure's rings.
    pub fn under_hud(&self) -> bool {
        matches!(self.art, StartCountdown::Rings(_))
    }

    /// Places the models at race tick `tick`: once a frame, before [`Self::draw`].
    pub fn prepare(&mut self, tick: u64) {
        self.shown = start_countdown::shown_at(Some(self.art), tick);
        let Some(shown) = self.shown else {
            return;
        };
        if let (Some(stood), Some(ring)) = (&mut self.ring, shown.ring) {
            let [r, g, b] = ring.rgb.map(|c| f32::from(c) / 255.0);
            stood.scene.tint = Some([r, g, b, ring.alpha]);
            stood.scene.animate(ring.seconds);
        }
        if let (Some(stood), Some(seconds)) = (&mut self.digits, shown.digits) {
            stood.scene.animate(seconds);
        }
    }

    /// Draws what [`Self::prepare`] placed, the ring first, over all an eye has drawn so far.
    /// The matrix is left set to the last model's.
    pub fn draw(&mut self, screen: &mut gpu::Gpu) {
        let Some(shown) = self.shown else {
            return;
        };
        let pass = self.art.pass();
        let fit = self.fit;
        screen.shift(0.0, 0.0);
        screen.unlit();
        screen.flat(true);
        if let (Some(stood), Some(ring)) = (&mut self.ring, shown.ring) {
            stood.draw(screen, pass, fit, ring.advance);
        }
        if let (Some(stood), Some(_)) = (&mut self.digits, shown.digits) {
            stood.draw(screen, pass, fit, 0.0);
        }
        screen.flat(false);
    }
}

impl Stood {
    fn draw(
        &mut self,
        screen: &mut gpu::Gpu,
        pass: oag_title::hud::CountdownPass,
        [across, down]: [f32; 2],
        advance: f32,
    ) {
        let projection =
            place::view_projection(self.place.centre, pass, None, (0.0, 0.0, 1.0, 1.0));
        let view = Mat4::from_translation(Vec3::new(0.0, 0.0, self.place.depth + advance));
        // Into the GPU's turned clip space (the screen's up is its x), depth -1 near.
        let turned = Mat4::from_cols(
            Vec4::new(0.0, -across, 0.0, 0.0),
            Vec4::new(down, 0.0, 0.0, 0.0),
            Vec4::new(0.0, 0.0, 1.0, 0.0),
            Vec4::new(0.0, 0.0, -1.0, 1.0),
        );
        let camera = turned * projection * view;
        let rows = |model: Mat4| (camera * model).transpose().to_cols_array_2d();
        let which: Vec<usize> = (0..self.scene.draws.len())
            .filter(|&i| !self.scene.is_hidden(i))
            .collect();
        screen.matrix(rows(Mat4::IDENTITY));
        self.scene
            .draw_moving(screen, &which, &rows, &mut Textures::default());
    }
}
