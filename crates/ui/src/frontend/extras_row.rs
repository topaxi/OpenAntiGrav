//! Which of `2048extras`' tiles the original shows, and where
//! (`docs/formats/2048-frontend.md`, "The EXTRAS row", `FUN_81123a26`).

use super::Frontend;
use super::touch::Tile;

/// The row's tiles by `idstring`, in the order the executable lays them out.
const ROW: [&str; 5] = [
    "FE_MANUAL",
    "FE_MANUAL_DLC1",
    "EXT_TUTORIALS",
    "ONL_CON_EULA",
    "EXT_CREDITS",
];

/// The distance between the left edges of two tiles the executable lays out.
const PITCH: f32 = 162.0;

/// The width of the Vita's screen, in the layout's own units.
const WIDTH: f32 = 960.0;

/// Whether the original hides the tile `idstring`: the manual on a release whose
/// region mode is not zero, the pack manual when neither package is mounted.
fn hidden(idstring: &str, manual_hidden: bool, packs: bool) -> bool {
    match idstring {
        "FE_MANUAL" => manual_hidden,
        "FE_MANUAL_DLC1" => !packs,
        _ => false,
    }
}

impl Frontend {
    /// Which release is booting, against the releases with no base manual
    /// (`oag_title::FrontEnd::manual_hidden_serials`).
    pub fn set_release_serial(&mut self, serial: Option<&str>, hidden_serials: &[&str]) {
        self.touch.extras_manual_hidden =
            serial.is_some_and(|serial| hidden_serials.contains(&serial));
    }

    /// Drops the tiles of `2048extras` the original hides and centres what is left, on
    /// the screen that carries any of them. With three or fewer left the executable moves
    /// nothing.
    pub(super) fn lay_out_extras(&self, tiles: &mut Vec<Tile>) {
        if !tiles.iter().any(|tile| ROW.contains(&tile.name.as_str())) {
            return;
        }
        let (dlc1, dlc2) = self.mounted_campaigns();
        tiles.retain(|tile| !hidden(&tile.name, self.touch.extras_manual_hidden, dlc1 || dlc2));
        let shown: Vec<usize> = ROW
            .iter()
            .filter_map(|id| tiles.iter().position(|tile| tile.name == *id))
            .collect();
        if shown.len() <= 3 {
            return;
        }
        let left = (WIDTH - shown.len() as f32 * PITCH) * 0.5;
        for (slot, at) in shown.into_iter().enumerate() {
            tiles[at].rect[0] = left + slot as f32 * PITCH;
        }
    }
}
