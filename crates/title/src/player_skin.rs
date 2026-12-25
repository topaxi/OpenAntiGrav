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

/// A title whose field can wear a paint other than its own: the one the player picked, on
/// their own teams (Pulse's `Ship_LoadModel`, `docs/ghidra/functions/psp-pulse-usa/ship-skin.md`,
/// "The opponents' paint"), or the player's own pictures at random.
#[derive(Debug, PartialEq, Eq)]
pub struct OpponentPaintRule {
    /// The `PI_ModelSkin` name a team's alternative paint goes under, `None` where the title
    /// declares none.
    pub alternative: Option<&'static str>,
    /// The `PI_ModelSkin` name a team's Eliminator paint goes under.
    pub eliminator: Option<&'static str>,
}

impl OpponentPaintRule {
    /// The `PI_ModelSkin` name the field wears when the player picked `skin`: the original
    /// searches the picked path for "eliminator", then for "alt". A player's own picture holds
    /// neither word there, so the field keeps its own paint.
    #[must_use]
    pub fn follows(&self, skin: &str) -> Option<&'static str> {
        if is_player_skin(skin) {
            return None;
        }
        let skin = skin.to_ascii_lowercase();
        if skin.contains("eliminator") {
            self.eliminator
        } else if skin.contains("alt") {
            self.alternative
        } else {
            None
        }
    }
}

/// How a picture's quarters map onto a hull's textures.
#[derive(Debug, PartialEq, Eq)]
pub enum Sheet {
    /// The community editor's: `texture1` to `texture3`, each upside down, and the PS2 atlas.
    Editor {
        /// The PS2 atlas order of the teams not in `atlas_exceptions`.
        atlas: AtlasOrder,
        /// The teams whose PS2 atlas holds the textures elsewhere, `(team id, order)`.
        atlas_exceptions: &'static [(&'static str, AtlasOrder)],
    },
    /// The hull's paintable textures in name order, upright, each at its own size at the top left
    /// of its quarter (top left, top right, bottom left, bottom right).
    NameOrder,
}

/// A title that takes player skins.
#[derive(Debug, PartialEq, Eq)]
pub struct PlayerSkins {
    /// The title's folder name under `skins/`.
    pub folder: &'static str,
    /// Folder names accepted for a team besides its id, `(team id, name)`.
    pub aliases: &'static [(&'static str, &'static str)],
    /// The picture's layout.
    pub sheet: Sheet,
    /// Hull files a circuit forces that need pictures of their own, as `(hull stem, folder)`:
    /// `<team>/<folder>/<name>.png`.
    pub hull_folders: &'static [(&'static str, &'static str)],
    /// Teams downloadable content adds to the title's roster: a skin that names one is theirs.
    pub downloadable_teams: &'static [&'static str],
}

impl PlayerSkins {
    /// Where `team`'s PS2 atlas holds `texture1` to `texture3`, on an editor sheet.
    #[must_use]
    pub fn atlas_of(&self, team: &str) -> Option<AtlasOrder> {
        let Sheet::Editor {
            atlas,
            atlas_exceptions,
        } = &self.sheet
        else {
            return None;
        };
        Some(
            atlas_exceptions
                .iter()
                .find(|(id, _)| id.eq_ignore_ascii_case(team))
                .map_or(*atlas, |(_, order)| *order),
        )
    }

    /// The hull stem a picture for `stem` is filed under, `None` when the team's own hull's
    /// pictures serve it.
    #[must_use]
    pub fn own_hull(&self, stem: Option<&str>) -> Option<&'static str> {
        let stem = stem?;
        self.hull_folders
            .iter()
            .find(|(own, _)| own.eq_ignore_ascii_case(stem))
            .map(|(own, _)| *own)
    }
}
