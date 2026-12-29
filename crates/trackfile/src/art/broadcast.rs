//! What a track carries for the pictures the engine makes itself: the places a trackside camera
//! stands (`[[art.camera]]`), the mesh the running race is shown on (`[art.screen]`) and the one
//! the start is counted down on (`[art.start_board]`).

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

/// The board over the start line: the host title's own counting card is drawn on it, `3 2 1 GO`
/// at the start and what the title shows in the laps after. Nothing is drawn there on a title
/// whose circuits have no such card.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StartBoard {
    /// The name of one still art mesh, a flat 4 by 1 rectangle whose texture coordinates run
    /// `0..1` across it, `v` up or down.
    pub mesh: String,
}

/// The cameras are finite, the screen names one still, textured mesh and the start board
/// another still one.
pub(super) fn validate(art: &Art) -> Result<(), Error> {
    for (index, camera) in art.cameras.iter().enumerate() {
        let what = format!("art camera {index}");
        finite(&what, "eye", camera.eye)?;
        finite(&what, "aim", camera.aim)?;
    }
    let screen = art.screen.as_ref().map(|s| s.mesh.as_str());
    let board = art.start_board.as_ref().map(|b| b.mesh.as_str());
    for (what, name) in [("art screen", screen), ("art start_board", board)] {
        let Some(name) = name else { continue };
        let refuse = |why: &str| {
            Err(Error::Range {
                what: what.into(),
                why: format!("mesh {name:?} {why}"),
            })
        };
        let mut named = art.meshes.iter().filter(|m| m.name == name);
        let mesh = match (named.next(), named.next()) {
            (None, _) => return refuse("is no art mesh"),
            (Some(_), Some(_)) => return refuse("names more than one art mesh"),
            (Some(mesh), None) => mesh,
        };
        if what == "art screen" && mesh.material.texture.is_none() {
            return refuse("has no texture");
        }
        if mesh.transform.is_some() {
            return refuse("moves");
        }
    }
    if screen.is_some() && screen == board {
        return Err(Error::Range {
            what: "art start_board".into(),
            why: format!("mesh {:?} is the screen", board.unwrap_or_default()),
        });
    }
    Ok(())
}
