//! 2048's cube field (`zonefc07_cube_animation_1`,
//! `docs/ghidra/functions/vita-2048-eu-v104/zone-paint.md`, "The cube field's colour"): the
//! stage's three-stop ramp at the vertex's coordinate, squared, times ambient plus emissive.
//! Dropping the shader's branch draws the quad through another path and fails every assertion.
//!
//! Skips when there is no adapter, like `zone_recolour.rs`.

use super::zone_recolour::{SIZE, draw_frame_scaled, gpu, model, texture};
use oag_mesh::mesh::rcs::psp2::zone_tags::ZONE_CUBE_ALPHA;
use oag_mesh_render::mesh_render::{Scene, Zone, zone};

fn pixel(coordinate: f32, ambient: f32, emissive: f32) -> Option<[u8; 3]> {
    let (device, queue) = gpu()?;
    let mut quad = model(texture("white", [255, 255, 255, 255]), 0.0);
    for v in &mut quad.vertices {
        v.colour = [coordinate, 0.0, 0.0, ZONE_CUBE_ALPHA];
    }
    let art = zone::StageArt {
        track: None,
        track_outer: None,
        scene: None,
        scene_outer: None,
    };
    let mut scene = Scene::off();
    scene.fog.camera = [0.0, 0.0, 100.5];
    scene.zone = Zone {
        stage_light: [
            [ambient, ambient, ambient, 2.0],
            [1.0, 1.0, 1.0, 0.0],
            [0.0, 0.0, 1.0, 0.0],
        ],
        cube: [
            [1.0, 0.0, 0.0, emissive],
            [0.0, 1.0, 0.0, 0.0],
            [0.0, 0.0, 1.0, 0.0],
        ],
        ..Zone::default()
    };
    let frame = draw_frame_scaled(&device, &queue, &quad, &art, scene, None, 1.0);
    let at = (((SIZE / 2) * SIZE + SIZE / 2) * 4) as usize;
    Some([frame[at], frame[at + 1], frame[at + 2]])
}

#[test]
fn a_2048_cube_vertex_shows_the_stages_ramp_squared_under_ambient_plus_emissive() {
    let near = |got: Option<[u8; 3]>, want: [f32; 3], what: &str| {
        let Some(got) = got else { return };
        for c in 0..3 {
            let want = want[c] * 255.0;
            assert!((f32::from(got[c]) - want).abs() <= 2.0, "{what}: {got:?}");
        }
    };
    near(pixel(0.0, 1.0, 0.0), [1.0, 0.0, 0.0], "first stop");
    near(pixel(0.5, 1.0, 0.0), [0.0, 1.0, 0.0], "middle stop");
    near(pixel(1.0, 1.0, 0.0), [0.0, 0.0, 1.0], "last stop");
    // Halfway between two stops is half of each, and the program squares it.
    near(pixel(0.25, 1.0, 0.0), [0.25, 0.25, 0.0], "a quarter in");
    // No sun term: the scene's sun is white and facing, and only ambient + emissive light it.
    near(
        pixel(0.0, 0.25, 0.25),
        [0.5, 0.0, 0.0],
        "ambient plus emissive",
    );
}
