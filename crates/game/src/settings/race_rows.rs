//! What a title's races read of the player's ghost, tag and marker rows.

use oag_raceplay::TagSettings;

use super::Display;

impl Display {
    /// Whether `title`'s races draw the ghost ship: the player's `Ghost Ship Visible` where the
    /// title's options list it, always elsewhere.
    #[must_use]
    pub fn ghost_ship_shown(&self, title: &oag_title::Title) -> bool {
        !title.race.game_options.ship_visible || self.ghost_ship_visible
    }

    /// Whether `title`'s races load the stored ghost: the player's `Auto Load Ghost` where the
    /// title's options list it, always elsewhere.
    #[must_use]
    pub fn ghost_auto_loads(&self, title: &oag_title::Title) -> bool {
        !title.race.game_options.auto_load || self.auto_load_ghost
    }

    /// Whether `title`'s multiplayer races draw player tags: the player's `Multiplayer Tags` where
    /// the title's options list it, never elsewhere (no other title's tags are wired).
    #[must_use]
    pub fn multiplayer_tags_shown(&self, title: &oag_title::Title) -> bool {
        title.race.game_options.multiplayer_tags && self.multiplayer_tags
    }

    /// The tags and markers `title`'s races draw.
    #[must_use]
    pub fn tag_settings(&self, title: &oag_title::Title) -> TagSettings {
        TagSettings {
            multiplayer: self.multiplayer_tags_shown(title),
            law: title.hud.player_tags.map(|tags| tags.law),
            rear_markers: self.rear_markers,
        }
    }
}
