//! One craft as a frame shows it: under the circuit's lights (`light`), its airbrake flaps
//! swung by the desktop's own law (`oag_raceplay::airbrake_flaps`).

use oag_core::math::Mat4;
use oag_mesh::mesh::shine_pass::{ENV_BASIS_0, ENV_BASIS_1};
use oag_raceplay::Race;
use oag_raceplay::craft_glow::Overlay;
use oag_raceplay::craft_light::HullRig;

use crate::gpu;
use crate::light;
use crate::scene::Scene;

#[derive(Clone, Copy)]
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
        ..
    } = craft;
    // Without the circuit's lights or its own normals a craft is drawn as packed.
    let rig = rig.filter(|_| hull.has_normals());
    for (which, placed) in groups(hull, craft, false) {
        screen.matrix(rows(placed));
        match rig {
            Some(rig) => screen.lit(&light::craft(rig, race, slot, before, placed)),
            None => screen.unlit(),
        }
        hull.draw(screen, &which);
    }
}

/// The hull's extra pass over what [`draw`] drew: the environment map read by the fixed light
/// pair (`oag_render::shine`), in the race's colour, added.
pub fn shine(
    screen: &mut gpu::Gpu,
    hull: &mut Scene,
    craft: &Craft<'_>,
    rows: &dyn Fn(Mat4) -> [[f32; 4]; 4],
) {
    if !hull.has_normals() {
        return;
    }
    let groups = groups(hull, craft, true);
    if groups.is_empty() {
        return;
    }
    let [r, g, b] = craft.rig.map_or([1.0; 3], |rig| {
        light::shine(rig, craft.race, craft.slot, craft.before, craft.model)
    });
    screen.unlit();
    hull.tint = Some([r, g, b, 1.0]);
    hull.lights = Some([ENV_BASIS_0, ENV_BASIS_1]);
    for (which, placed) in groups {
        screen.matrix(rows(placed));
        hull.environment = placed;
        hull.draw(screen, &which);
    }
    hull.tint = None;
    hull.lights = None;
}

/// The draws of `craft`'s hull, or its extra pass's, with where each group stands: the body,
/// then each flap that is swung.
fn groups(hull: &Scene, craft: &Craft<'_>, environment: bool) -> Vec<(Vec<usize>, Mat4)> {
    let &Craft {
        model,
        levels,
        amount,
        ..
    } = craft;
    let mut swung = [Vec::new(), Vec::new()];
    let mut rest = Vec::new();
    let flaps = hull.flaps();
    for i in (0..hull.draws.len()).filter(|&i| hull.is_environment(i) == environment) {
        let side = (0..2).find(|&s| levels[s] > 0.0 && flaps[s].draws.contains(&(i as u16)));
        match side {
            Some(side) => swung[side].push(i),
            None => rest.push(i),
        }
    }
    let turned = [0, 1].map(|side| {
        let hinge = Mat4::from_cols_array(&flaps[side].hinge);
        // `oag_mesh::mesh::flap::Flap::deflect`: about the hinge's own X.
        let angle = amount * levels[side] / 100.0;
        model * hinge * Mat4::from_rotation_x(angle) * hinge.inverse()
    });
    [(rest, model)]
        .into_iter()
        .chain(swung.into_iter().zip(turned))
        .filter(|(which, _)| !which.is_empty())
        .collect()
}

/// Every overlay `craft` wears now, over its hull: `overlay` is the hull's glow pack. Which,
/// how strongly and where its texture has slid to are `oag_raceplay::craft_glow`'s.
pub fn glow(
    screen: &mut gpu::Gpu,
    overlay: &mut Scene,
    craft: &Craft<'_>,
    rows: &dyn Fn(Mat4) -> [[f32; 4]; 4],
) {
    for (texture, which) in (0..).zip(Overlay::ALL) {
        let Some(worn) = craft.race.hull_glow(craft.slot, which) else {
            continue;
        };
        overlay.tint = Some(worn.tint);
        overlay.over = Some(texture);
        // The pack's `t` is the desktop's `v` flipped.
        screen.uvmap([1.0, 1.0, 0.0, -worn.scroll]);
        // The texels alone, unlit: the hull's lights are not the overlay's.
        let unlit = Craft {
            rig: None,
            ..*craft
        };
        draw(screen, overlay, &unlit, rows);
        screen.uvmap([1.0, 1.0, 0.0, 0.0]);
    }
}

/// The boost plume `craft` shows now, added over what is drawn: `plume` is the pack of the
/// craft's plume model. When it shows and where its texture has slid to are the race's.
pub fn plume(
    screen: &mut gpu::Gpu,
    plume: &mut Scene,
    craft: &Craft<'_>,
    rows: &dyn Fn(Mat4) -> [[f32; 4]; 4],
) {
    let &Craft {
        race, slot, model, ..
    } = craft;
    if !race.plume_shown(slot) {
        return;
    }
    let uv = race.plume_uv(slot, plume.track());
    let ((su, sv), (ou, ov)) = (uv.scale, uv.offset);
    screen.matrix(rows(model));
    screen.unlit();
    // The packed `t` is `1 - v`.
    screen.uvmap([su, sv, ou, 1.0 - sv - ov]);
    let every: Vec<usize> = (0..plume.draws.len()).collect();
    plume.draw(screen, &every);
    screen.uvmap([1.0, 1.0, 0.0, 0.0]);
}
