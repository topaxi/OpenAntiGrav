//! The selected team's ship turning on `Team Selection`: the converter's model of its
//! front-end hull, drawn flat over the page by the screen's own camera.

use n3ds_drive::cup::Cup;
use n3ds_drive::painter::Fit;
use n3ds_drive::team_select::Craft;
use oag_console_pack as pack;
use oag_core::math::Mat4;
use oag_mesh::stereo::{Eye, EyePair, Side, Strength, pair};

use crate::gpu;
use crate::moving::Moving;
use crate::scene::{Scene, Textures};

pub struct Ship {
    scene: Scene,
    view_projection: Mat4,
    place: Mat4,
    /// How far the page's grid reaches of the screen's width and height.
    fit: (f32, f32),
    from: u64,
    /// Drawn over a finished race: the model's own depth, squashed to the nearest slice of the
    /// buffer, which the race's is behind.
    over: bool,
    /// The eyes' offsets at the full slider, for a model with a depth of its own; the others
    /// stand at screen depth, as on the desktop.
    eyes: Option<EyePair>,
}

impl Ship {
    /// `craft`'s model out of the data folder, on a page of `grid`.
    pub fn load(craft: &Craft, grid: (f32, f32)) -> Result<Self, String> {
        let mut ship = Self::read(&craft.pack, craft.view_projection, craft.place, grid)?;
        ship.eyes = craft.eyes.map(|base| pair(base, Strength::default()));
        Ok(ship)
    }

    /// The converted model `pack` at `place` under `view_projection`, on a page of `grid`.
    pub fn read(
        pack_name: &str,
        view_projection: Mat4,
        place: Mat4,
        grid: (f32, f32),
    ) -> Result<Self, String> {
        let file = |extension| {
            let name = format!("{pack_name}.{extension}");
            std::fs::read(&name).map_err(|e| format!("{name}: {e}"))
        };
        let (packed, moving) = (file("pack")?, file("move")?);
        let packed = pack::read(&packed).map_err(|e| e.to_string())?;
        let mut scene = Scene::load_linear(&packed)?;
        scene.set_moving(Moving::read(&moving, packed.draws.len())?);
        let fit = Fit::of(grid, (400.0, 240.0));
        Ok(Self {
            scene,
            view_projection,
            place,
            fit: (grid.0 * fit.scale / 400.0, grid.1 * fit.scale / 240.0),
            from: now(),
            over: false,
            eyes: None,
        })
    }

    /// The converted model of a results page's medal or cup, on a page of `grid`, drawn over
    /// the race.
    pub fn cup(cup: &Cup, grid: (f32, f32)) -> Result<Self, String> {
        let pack_name = n3ds_drive::cup::pack(&cup.entry);
        let mut ship = Self::read(&pack_name, cup.view_projection, cup.place, grid)?;
        if cup.strips {
            ship.scene.clamp_textures();
            // The normals its environment pass reads its texture by.
            let name = format!("{pack_name}.craft");
            let craft = std::fs::read(&name).map_err(|e| format!("{name}: {e}"))?;
            ship.scene.set_craft(&craft)?;
        }
        ship.over = true;
        Ok(ship)
    }

    /// Where the model stands and how far it has drawn in, set by the caller each frame in
    /// place of its own clock.
    pub fn pose(&mut self, view_projection: Mat4, place: Mat4, seconds: f32) {
        self.view_projection = view_projection;
        self.place = place;
        self.from = now() - (f64::from(seconds) * f64::from(ctru_sys::SYSCLOCK_ARM11)) as u64;
    }

    /// Over the page just drawn into `eye`, 0 the left, with the 3D slider at `slider`.
    pub fn draw(&mut self, screen: &mut gpu::Gpu, eye: usize, slider: f32) {
        let seconds = (now() - self.from) as f64 / f64::from(ctru_sys::SYSCLOCK_ARM11);
        self.scene.animate(seconds as f32);
        let (wide, tall) = self.fit;
        let seen = self.eyes.map_or(self.view_projection, |EyePair { a, b }| {
            let pair = EyePair {
                a: a * slider,
                b: b * slider,
            };
            let side = Side::BOTH[eye];
            Eye { side, pair }.through(self.view_projection)
        });
        let view = seen * self.place;
        let (scale, shift) = if self.over { (0.01, -0.99) } else { (1.0, 0.0) };
        // The camera's clip space (y up, depth 0 to 1) as the PICA200 takes it: the screen
        // turned a quarter, depth -1 near and 0 far.
        let rows = |part: Mat4| {
            let [x, y, z, w] = [0, 1, 2, 3].map(|row| (view * part).row(row));
            [
                (y * tall).to_array(),
                (-x * wide).to_array(),
                ((z - w) * scale + w * shift).to_array(),
                w.to_array(),
            ]
        };
        self.scene.environment = self.place;
        screen.clear_depth();
        screen.unlit();
        screen.matrix(rows(Mat4::IDENTITY));
        for blended in [false, true] {
            let which: Vec<usize> = (0..self.scene.draws.len())
                .filter(|&i| (self.scene.draws[i].list == pack::List::Transparent) == blended)
                .collect();
            self.scene
                .draw_moving(screen, &which, &rows, &mut Textures::default());
        }
    }
}

fn now() -> u64 {
    // SAFETY: reads the system tick counter.
    unsafe { ctru_sys::svcGetSystemTick() }
}
