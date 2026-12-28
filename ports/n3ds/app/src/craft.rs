//! One craft as a frame shows it: under the circuit's lights (`light`), its airbrake flaps
//! swung by the desktop's own law (`oag_raceplay::airbrake_flaps`).

use oag_core::math::Mat4;
use oag_raceplay::Race;
use oag_raceplay::craft_light::HullRig;

use crate::gpu;
use crate::light;
use crate::scene::Scene;

pub struct Craft<'a> {
    pub rig: Option<&'a HullRig>,
    pub race: &'a Race,
    pub slot: usize,
    /// [`oag_raceplay::craft_light::located`]'s answer for this slot.
    pub before: Option<usize>,
    pub model: Mat4,
    /// The flaps' levels (`0..=100`, left then right) and the angle of a full one.
    pub levels: [f32; 2],
    pub amount: f32,
}

/// Draws `craft`; `rows` is the eye's matrix for a model matrix.
pub fn draw(
    screen: &mut gpu::Gpu,
    hull: &mut Scene,
    craft: &Craft<'_>,
    rows: &dyn Fn(Mat4) -> [[f32; 4]; 4],
) {
    let &Craft {
        rig,
        race,
        slot,
        before,
        model,
        levels,
        amount,
    } = craft;
    // Without the circuit's lights or its own normals a craft is drawn as packed.
    let rig = rig.filter(|_| hull.has_normals());
    let mut swung = [Vec::new(), Vec::new()];
    let mut rest = Vec::new();
    let flaps = hull.flaps();
    for i in 0..hull.draws.len() {
        let side = (0..2).find(|&s| levels[s] > 0.0 && flaps[s].draws.contains(&(i as u16)));
        match side {
            Some(side) => swung[side].push(i),
            None => rest.push(i),
        }
    }
    let turned = [0, 1].map(|side| {
        let hinge = Mat4::from_cols_array(&hull.flaps()[side].hinge);
        // `oag_mesh::mesh::flap::Flap::deflect`: about the hinge's own X.
        let angle = amount * levels[side] / 100.0;
        model * hinge * Mat4::from_rotation_x(angle) * hinge.inverse()
    });
    for (which, placed) in [(rest, model)]
        .into_iter()
        .chain(swung.into_iter().zip(turned))
    {
        if which.is_empty() {
            continue;
        }
        screen.matrix(rows(placed));
        match rig {
            Some(rig) => screen.lit(&light::craft(rig, race, slot, before, placed)),
            None => screen.unlit(),
        }
        hull.draw(screen, &which);
    }
}
