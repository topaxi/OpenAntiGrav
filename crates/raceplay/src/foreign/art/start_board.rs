//! The board over a track file's start line (`[art.start_board]`), made into the surface a disc
//! circuit's own counting card is bound to (`docs/rendering/start-gantry.md`, "A track file's
//! board").

use std::sync::Arc;

use oag_mesh::gantry::SLOT8_STEM;
use oag_mesh::mesh::{ModelTexture, TextureSlots};
use oag_trackfile::art::Art;

/// Gives the mesh `[art.start_board]` names a texture slot of its own under the name a disc
/// circuit's board wears, which is all the card's own path looks for. Its picture is a black
/// texel nobody sees: without a card the mesh is not drawn. Whether the track has a board.
pub fn hang(art: &mut Art, textures: &mut TextureSlots, report: &mut Vec<String>) -> bool {
    let Some(board) = &art.start_board else {
        return false;
    };
    let Some(mesh) = art.meshes.iter_mut().find(|m| m.name == board.mesh) else {
        return false;
    };
    let middle = mesh.positions.iter().map(|p| p[1]).sum::<f32>() / mesh.positions.len() as f32;
    let rises = mesh.positions.iter().zip(&mesh.texcoords);
    if rises.map(|(p, uv)| (p[1] - middle) * uv[1]).sum::<f32>() > 0.0 {
        // The card's top row is its first.
        for uv in &mut mesh.texcoords {
            uv[1] = 1.0 - uv[1];
        }
    }
    mesh.material.texture = Some(textures.len());
    textures.push(Some(Arc::new(ModelTexture::rgba8(
        SLOT8_STEM.into(),
        1,
        1,
        vec![0, 0, 0, 255],
        None,
    ))));
    report.push(format!(
        "art start board: {:?} takes the host title's counting card",
        board.mesh
    ));
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use oag_trackfile::art::broadcast::StartBoard;

    fn board(top: f32, bottom: f32) -> Art {
        let mut mesh =
            crate::foreign::art::tests::quad(0.0, None, oag_trackfile::art::Blend::Opaque, false);
        mesh.name = "board".into();
        mesh.positions = vec![
            [0.0, 9.0, 0.0],
            [0.0, 9.0, 40.0],
            [0.0, 19.0, 40.0],
            [0.0, 19.0, 0.0],
        ];
        mesh.texcoords = vec![[0.0, bottom], [1.0, bottom], [1.0, top], [0.0, top]];
        Art {
            meshes: vec![mesh],
            start_board: Some(StartBoard {
                mesh: "board".into(),
            }),
            ..Art::default()
        }
    }

    #[test]
    fn the_board_wears_the_cards_name_and_stands_upright_whichever_way_v_runs() {
        for (top, bottom) in [(0.0, 1.0), (1.0, 0.0)] {
            let (mut art, mut textures) = (board(top, bottom), TextureSlots::new());
            assert!(hang(&mut art, &mut textures, &mut Vec::new()));
            let slot = art.meshes[0].material.texture.expect("a slot of its own");
            let label = &textures[slot].as_ref().expect("a texel").label;
            assert_eq!(oag_mesh::gantry::slot_number(label), Some(8));
            let v: Vec<f32> = art.meshes[0].texcoords.iter().map(|uv| uv[1]).collect();
            assert_eq!(v, [1.0, 1.0, 0.0, 0.0]);
        }
    }

    #[test]
    fn a_track_without_a_board_keeps_its_textures() {
        let mut art = board(0.0, 1.0);
        art.start_board = None;
        let (before, mut textures) = (art.clone(), TextureSlots::new());
        assert!(!hang(&mut art, &mut textures, &mut Vec::new()));
        assert_eq!((art, textures.len()), (before, 0));
    }
}
