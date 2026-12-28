//! The Rockets and Cannon rounds in flight and the Mines and Bombs laid, as models of their
//! own where the race says they stand (`oag_raceplay`'s `weapon_poses`), moving on the race's clock.

use oag_console_pack as pack;
use oag_core::math::{Mat4, Vec3};
use oag_raceplay::Race;

use crate::camera;
use crate::gpu::{self, Lights};
use crate::moving::Moving;
use crate::scene::{Scene, Textures};

/// In the order of the models [`Weapons::seen`] asks the race for.
const KINDS: [&str; 4] = ["rocket", "mine", "bomb", "cannon"];

/// The desktop's stand-in light, which is what a Pulse weapon is drawn under there
/// (`mesh-render`'s `shade.wesl`): the ambient, then each direction and its strength.
const AMBIENT: f32 = 0.15;
const TOWARDS: [([f32; 3], f32); 2] = [([0.4, 0.8, 0.5], 0.75), ([-0.5, 0.2, -0.7], 0.25)];

/// One weapon model in view.
pub struct Standing {
    kind: usize,
    model: Mat4,
}

pub struct Weapons {
    /// A kind the data folder has no model of is not drawn.
    kinds: [Option<Scene>; KINDS.len()],
}

impl Weapons {
    pub fn load() -> Result<Self, String> {
        let mut kinds: [Option<Scene>; KINDS.len()] = Default::default();
        for (name, kind) in KINDS.iter().zip(&mut kinds) {
            let file = |extension| std::fs::read(format!("weapon-{name}.{extension}"));
            let (Ok(packed), Ok(craft), Ok(moving)) = (file("pack"), file("craft"), file("move"))
            else {
                println!("no {name} model in the data folder: not drawn");
                continue;
            };
            let packed = pack::read(&packed).map_err(|e| e.to_string())?;
            let mut scene = Scene::load(&packed)?;
            scene.set_craft(&craft)?;
            scene.set_moving(Moving::read(&moving, packed.draws.len())?);
            *kind = Some(scene);
        }
        Ok(Self { kinds })
    }

    /// Places every model's moving parts at `seconds`.
    pub fn animate(&mut self, seconds: f32) {
        for scene in self.kinds.iter_mut().flatten() {
            scene.animate(seconds);
        }
    }

    /// The models in view, after [`Self::animate`].
    pub fn seen(&self, race: &Race, view: &Mat4, fov: f32) -> Vec<Standing> {
        let placed = [
            race.rocket_model_matrices(),
            race.mine_model_matrices(),
            race.bomb_model_matrices(),
            race.cannon_round_model_matrices(),
        ];
        let mut seen = Vec::new();
        for (kind, (models, scene)) in placed.into_iter().zip(&self.kinds).enumerate() {
            let Some(scene) = scene else { continue };
            let reach = scene
                .draws
                .iter()
                .map(|d| Vec3::from_array(d.centre).length() + d.radius)
                .fold(0.0, f32::max);
            seen.extend(models.into_iter().filter_map(|model| {
                let at = model.w_axis.truncate().to_array();
                let stretch = [model.x_axis, model.y_axis, model.z_axis]
                    .map(|axis| axis.truncate().length())
                    .into_iter()
                    .fold(0.0, f32::max);
                camera::sees_at(view, at, reach * stretch, fov).then_some(Standing { kind, model })
            }));
        }
        seen
    }

    /// What `standing` draws.
    pub fn draws(&self, standing: &Standing) -> &[pack::Draw] {
        self.kinds[standing.kind]
            .as_ref()
            .map_or(&[], |scene| &scene.draws)
    }

    /// Draws the solid or the blended parts of `standing`; `rows` is the eye's matrix for a
    /// model matrix. Leaves the lights and the matrix set.
    pub fn draw(
        &mut self,
        screen: &mut gpu::Gpu,
        standing: &[Standing],
        blended: bool,
        rows: &dyn Fn(Mat4) -> [[f32; 4]; 4],
    ) {
        for &Standing { kind, model } in standing {
            let Some(scene) = &mut self.kinds[kind] else {
                continue;
            };
            let mut which: Vec<usize> = (0..scene.draws.len())
                .filter(|&i| (scene.draws[i].list == pack::List::Transparent) == blended)
                .collect();
            // One light setting per node: a part's normals are in its node's space.
            while let Some(&first) = which.first() {
                let Some(moving) = scene.moving() else { break };
                let node = moving.hung[first].0;
                let world = usize::from(node)
                    .checked_sub(1)
                    .and_then(|n| moving.worlds.get(n))
                    .copied()
                    .unwrap_or(Mat4::IDENTITY);
                let same: Vec<usize>;
                (same, which) = which.into_iter().partition(|&i| moving.hung[i].0 == node);
                screen.lit(&lights(model * world));
                screen.matrix(rows(model));
                scene.draw_moving(screen, &same, &|part| rows(model * part), &mut Textures::default());
            }
        }
    }
}

/// The stand-in light in the space of a part standing at `placed`.
fn lights(placed: Mat4) -> Lights {
    let axes =
        [placed.x_axis, placed.y_axis, placed.z_axis].map(|a| a.truncate().normalize_or_zero());
    let mut towards = [[0.0; 3]; 4];
    let mut diffuse = [[0.0; 3]; 4];
    for (i, (direction, strength)) in TOWARDS.into_iter().enumerate() {
        let direction = Vec3::from_array(direction).normalize();
        towards[i] = axes.map(|axis| axis.dot(direction));
        diffuse[i] = [strength; 3];
    }
    Lights {
        tinted: true,
        ambient: [AMBIENT; 3],
        towards,
        diffuse,
    }
}
