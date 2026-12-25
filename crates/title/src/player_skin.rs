//! Player skins: a picture of their own on a team's ship
//! (`docs/gameplay/player-skins.md`).

/// The prefix of a player skin's id, in a setting and a pick. No `PI_ModelSkin` name holds a
/// colon.
pub const PREFIX: &str = "user:";

/// Whether `id` names a player's own skin rather than one the disc declares.
#[must_use]
pub fn is_player_skin(id: &str) -> bool {
    id.starts_with(PREFIX)
}

/// Where a hull texture sits in a PS2 hull's one atlas, as `(column, row)` of its quadrants.
pub type Quadrant = (u8, u8);

/// Where the PS2 atlas holds `texture1`, `texture2` and `texture3`, in that order.
pub type AtlasOrder = [Quadrant; 3];

/// A title that takes player skins.
#[derive(Debug, PartialEq, Eq)]
pub struct PlayerSkins {
    /// The title's folder name under `skins/`.
    pub folder: &'static str,
    /// Folder names accepted for a team besides its id, `(team id, name)`.
    pub aliases: &'static [(&'static str, &'static str)],
    /// The PS2 atlas order of the teams not in [`Self::atlas_exceptions`].
    pub atlas: AtlasOrder,
    /// The teams whose PS2 atlas holds the textures elsewhere, `(team id, order)`.
    pub atlas_exceptions: &'static [(&'static str, AtlasOrder)],
}

impl PlayerSkins {
    /// Where `team`'s PS2 atlas holds `texture1` to `texture3`.
    #[must_use]
    pub fn atlas_of(&self, team: &str) -> AtlasOrder {
        self.atlas_exceptions
            .iter()
            .find(|(id, _)| id.eq_ignore_ascii_case(team))
            .map_or(self.atlas, |(_, order)| *order)
    }
}
