//! What a track carries for the engine's own cameras: the places a trackside camera stands
//! (`[[art.camera]]`), and the mesh the running race is shown on (`[art.screen]`).

use serde::{Deserialize, Serialize};

use super::{Art, finite};
use crate::Error;

/// One trackside camera: the finish director and a wrecked craft's camera cut to it when the
/// craft they follow is near `aim`, and it turns to follow that craft.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Camera {
    /// Where the camera stands, world space.
    pub eye: [f32; 3],
    /// The point of the road it covers.
    pub aim: [f32; 3],
}

/// A screen in the scenery that shows the race as a trackside director films it. A reader
/// without the feature, and a race that cannot draw it, show the mesh's own texture.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Screen {
    /// The name of one still art mesh, a flat 16 by 9 rectangle whose texture coordinates run
    /// `0..1` across it, `v` up or down.
    pub mesh: String,
}

/// The cameras are finite and the screen names one still, textured mesh.
pub(super) fn validate(art: &Art) -> Result<(), Error> {
    for (index, camera) in art.cameras.iter().enumerate() {
        let what = format!("art camera {index}");
        finite(&what, "eye", camera.eye)?;
        finite(&what, "aim", camera.aim)?;
    }
    let Some(screen) = &art.screen else {
        return Ok(());
    };
    let refuse = |why: &str| {
        Err(Error::Range {
            what: "art screen".into(),
            why: format!("mesh {:?} {why}", screen.mesh),
        })
    };
    let mut named = art.meshes.iter().filter(|m| m.name == screen.mesh);
    match (named.next(), named.next()) {
        (None, _) => refuse("is no art mesh"),
        (Some(_), Some(_)) => refuse("names more than one art mesh"),
        (Some(mesh), None) if mesh.material.texture.is_none() => refuse("has no texture"),
        (Some(mesh), None) if mesh.transform.is_some() => refuse("moves"),
        (Some(_), None) => Ok(()),
    }
}
