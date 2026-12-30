//! What one view holds, counted on the host with the viewer's own camera and view test.

use std::collections::BTreeSet;

use oag_console_pack as pack;

use crate::camera;
use crate::eyes;

#[derive(Clone, Copy, Default)]
struct View {
    draws: usize,
    triangles: u32,
    /// Draws left if neighbours of one list, material, texture, culling and section set
    /// were one.
    merged: usize,
}

fn view(built: &pack::Pack<'_>, path: &camera::Path<'_>, distance: f32, sets: bool) -> View {
    let eye = path.view(distance);
    let in_sight = if sets {
        path.visible(distance)
    } else {
        u64::MAX
    };
    let mut seen = View::default();
    let mut kinds = BTreeSet::new();
    for draw in &built.draws {
        if draw.sections & in_sight != 0 && eyes::sees(&eye, draw.centre, draw.radius) {
            seen.draws += 1;
            seen.triangles += draw.indices / 3;
            kinds.insert((
                draw.list as u8,
                draw.material,
                draw.texture,
                draw.culled,
                draw.sections,
            ));
        }
    }
    seen.merged = kinds.len();
    seen
}

pub fn report(built: &pack::Pack<'_>) {
    let path = camera::Path::new(&built.path);
    for distance in [1617.0, 897.0, 1257.0] {
        let (eye, target, up) = path.pose(distance);
        let ahead = target - eye;
        say!(
            "pose at {distance}: --camera-pose={},{},{},{},{},{},{},{},{} --camera-fov {}",
            eye.x,
            eye.y,
            eye.z,
            ahead.x,
            ahead.y,
            ahead.z,
            up.x,
            up.y,
            up.z,
            camera::FOV_Y.to_degrees()
        );
    }
    for (sets, name) in [(false, "view test only"), (true, "with visibility sets")] {
        // The viewer's frames at 3 units a frame.
        for frame in [60_u16, 120, 180, 240, 300, 360, 420] {
            let seen = view(built, &path, f32::from(frame - 1) * 3.0, sets);
            say!(
                "{name}, frame {frame}: draws {}, triangles {}, merged would be {}",
                seen.draws,
                seen.triangles,
                seen.merged
            );
        }
        let (mut most, mut sum, mut samples) = (View::default(), View::default(), 0_usize);
        let mut distance = 0.0;
        while distance < path.length() {
            let seen = view(built, &path, distance, sets);
            most.draws = most.draws.max(seen.draws);
            most.triangles = most.triangles.max(seen.triangles);
            most.merged = most.merged.max(seen.merged);
            sum.draws += seen.draws;
            sum.triangles += seen.triangles;
            sum.merged += seen.merged;
            samples += 1;
            distance += 3.0;
        }
        say!(
            "{name}, round the circuit ({samples} views): maximum draws {}, triangles {}, merged {}; mean draws {}, triangles {}, merged {}",
            most.draws,
            most.triangles,
            most.merged,
            sum.draws / samples,
            sum.triangles / samples as u32,
            sum.merged / samples
        );
    }
}
