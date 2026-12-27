//! The selected team's ship turning on `Team Selection`: the converter's model of its
//! front-end hull, drawn flat over the page by the screen's own camera.

use n3ds_drive::painter::Fit;
use n3ds_drive::team_select::Craft;
use oag_console_pack as pack;
use oag_core::math::Mat4;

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
}

impl Ship {
    /// `craft`'s model out of the data folder, on a page of `grid`.
    pub fn load(craft: &Craft, grid: (f32, f32)) -> Result<Self, String> {
        Self::read(&craft.pack, craft.view_projection, craft.place, grid)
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
        })
    }

    /// Over the page just drawn into an eye.
    pub fn draw(&mut self, screen: &mut gpu::Gpu) {
        let seconds = (now() - self.from) as f64 / f64::from(ctru_sys::SYSCLOCK_ARM11);
        self.scene.animate(seconds as f32);
        let (wide, tall) = self.fit;
        let view = self.view_projection * self.place;
        // The camera's clip space (y up, depth 0 to 1) as the PICA200 takes it: the screen
        // turned a quarter, depth -1 near and 0 far.
        let rows = |part: Mat4| {
            let [x, y, z, w] = [0, 1, 2, 3].map(|row| (view * part).row(row));
            [
                (y * tall).to_array(),
                (-x * wide).to_array(),
                (z - w).to_array(),
                w.to_array(),
            ]
        };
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
