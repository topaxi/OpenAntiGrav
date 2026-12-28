//! A track file's trackside cameras and the screen that shows the race
//! (`oag_trackfile::art::broadcast`), as the race's directors and [`crate::big_screen`] take them.

use oag_core::math::Vec3;
use oag_mesh::camera::destroy::Station;
use oag_mesh::mesh::TextureSlots;
use oag_trackfile::art::Art;

use crate::big_screen::Setup;

/// The track's cameras as the directors read a disc circuit's `Camera` nodes.
pub(super) fn cameras(art: &Art, report: &mut Vec<String>) -> Vec<Station> {
    if !art.cameras.is_empty() {
        report.push(format!(
            "art cameras: {} trackside camera(s)",
            art.cameras.len()
        ));
    }
    art.cameras
        .iter()
        .map(|camera| Station {
            eye: Vec3::from_array(camera.eye),
            aim: Vec3::from_array(camera.aim),
        })
        .collect()
}

/// Gives the mesh `[art.screen]` names a texture slot of its own, so that swapping its picture
/// touches nothing else that wears the same advert. `None` for a track without a screen, or one
/// whose advert did not resolve: the mesh then draws as any other does.
pub fn hang(art: &mut Art, textures: &mut TextureSlots, report: &mut Vec<String>) -> Option<Setup> {
    let name = &art.screen.as_ref()?.mesh;
    let mesh = art.meshes.iter_mut().find(|m| m.name == *name)?;
    let advert = textures.get(mesh.material.texture?).cloned().flatten();
    let Some(advert) = advert else {
        report.push("art screen: its advert did not resolve, so it shows nothing".into());
        return None;
    };
    let points = || mesh.positions.iter().copied().map(Vec3::from_array);
    let (low, high) = points().fold((Vec3::INFINITY, Vec3::NEG_INFINITY), |(low, high), p| {
        (low.min(p), high.max(p))
    });
    let centre = (low + high) * 0.5;
    let setup = Setup {
        slot: textures.len(),
        centre,
        normal: mesh.normals.first().copied().map(Vec3::from_array)?,
        radius: (high - low).length() * 0.5,
        v_up: points()
            .zip(&mesh.texcoords)
            .map(|(p, uv)| (p.y - centre.y) * uv[1])
            .sum::<f32>()
            > 0.0,
    };
    textures.push(Some(advert));
    mesh.material.texture = Some(setup.slot);
    report.push(format!(
        "art screen: {name:?} at {} shows the race",
        setup.centre
    ));
    Some(setup)
}
