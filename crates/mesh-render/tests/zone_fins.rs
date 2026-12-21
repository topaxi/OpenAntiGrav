//! A 2048 Zone fin (`ZoneFin2048`, `docs/rendering/2048-zone-growing.md`, "The fins") added to
//! the frame through the additive pipeline: nothing at rest, and its height ramp times the
//! front's tent where a front passes. Reverting the `zone_fin` wiring (the vertex's marker test,
//! the lift and the fragment's `(y * b)^2`) leaves the fin drawn at its full colour at rest, which
//! the first assertion refuses.
//!
//! Skips when there is no adapter, like `zone_recolour.rs`.

use super::zone_recolour::{SIZE, draw_frame_scaled, gpu, model, texture};
use oag_mesh::mesh::DrawCall;
use oag_mesh::mesh::Model;
use oag_mesh::mesh::rcs::psp2::zone_tags::ZONE_FIN_LANE;
use oag_mesh_render::mesh_render::{Scene, zone};

/// A fin quad whose three vertices carry the height ramp `ramp`, as the loader marks them.
fn fin(ramp: f32) -> Model {
    let mut fin = model(texture("white", [255, 255, 255, 255]), 0.0);
    for v in &mut fin.vertices {
        v.texcoord2 = [0.0, ZONE_FIN_LANE + ramp];
    }
    let draw = fin.draws.remove(0);
    fin.transparent_draws.push(DrawCall {
        blend: Some(oag_vex::vex::BlendClass::Additive),
        ..draw
    });
    fin
}

/// The centre texel of a frame with `front` as `Zone::fin` and the eye 100.5 units from the quad.
fn pixel(ramp: f32, front: [f32; 4]) -> [u8; 4] {
    let Some((device, queue)) = gpu() else {
        return [0; 4];
    };
    let art = zone::StageArt {
        track: None,
        track_outer: None,
        scene: None,
        scene_outer: None,
    };
    let mut scene = Scene::off();
    scene.fog.camera = [0.0, 0.0, 100.5];
    scene.zone.fin = front;
    let frame = draw_frame_scaled(&device, &queue, &fin(ramp), &art, scene, None, 1.0);
    let at = (((SIZE / 2) * SIZE + SIZE / 2) * 4) as usize;
    [frame[at], frame[at + 1], frame[at + 2], frame[at + 3]]
}

/// **A fin draws nothing at rest and its height ramp times the front's tent at a front.** Rest is
/// no amplitude and a radius far off; a front at the quad's own distance (100) is `b = 1`, so a
/// ramp of 1 is `(y * b)^2 = 1`, a ramp of a half a quarter of it, and a front 100 units off
/// (the tent's width) is `b = 0` again.
#[test]
fn a_2048_fin_draws_only_where_the_front_passes() {
    if gpu().is_none() {
        return;
    }
    let rest = [0.0, -1.0e6, 0.01, 0.005];
    let at_front = [1.0, 100.0, 0.01, 0.005];
    let past_front = [1.0, 200.0, 0.01, 0.005];
    assert_eq!(
        &pixel(1.0, rest)[..3],
        &[0, 0, 0],
        "a fin at rest adds nothing"
    );
    let lit = pixel(1.0, at_front);
    assert!(lit[..3].iter().all(|&c| c > 100), "{lit:?}");
    let half = pixel(0.5, at_front);
    assert!(
        half[0] > 0 && half[0] < lit[0],
        "a half ramp is dimmer: {half:?} against {lit:?}"
    );
    assert_eq!(
        &pixel(1.0, past_front)[..3],
        &[0, 0, 0],
        "a fin past the front adds nothing"
    );
}
