//! Whether a race runs with weapons, and at which rung, asked of the options.

use super::{Options, SimSetup};
use oag_trackfile::{PadRule, PadRules};

impl Options {
    /// Whether this race runs with weapons: the override when one is set,
    /// otherwise [`oag_race::Mode::weapons_enabled`]. Every reader that used to ask the
    /// mode asks this, so pads, damage and the load report agree.
    #[must_use]
    pub fn weapons_on(&self) -> bool {
        self.weapons_override
            .unwrap_or_else(|| self.mode.weapons_enabled())
    }
}

impl Options {
    /// The original's integer difficulty this race flies at, `0` Easy to `2` Hard:
    /// [`Self::skill_level`] where the launch named a rung, else the level
    /// [`Self::difficulty`] stands for. The index into a craft's three shield slots.
    #[must_use]
    pub fn skill_level(&self) -> u8 {
        self.skill_level
            .unwrap_or_else(|| u8::try_from(self.difficulty.level()).unwrap_or(u8::MAX))
    }
}

impl SimSetup {
    /// [`Options::weapons_on`], on the half of the options a running race keeps.
    #[must_use]
    pub fn weapons_on(&self) -> bool {
        self.weapons_override
            .unwrap_or_else(|| self.mode.weapons_enabled())
    }
}

impl Options {
    /// The weapon pad mask this race arms: the event's own when it authored one, else the
    /// track file's for the mode (`track`, `[pads.<mode>]`), else the title's mode default.
    /// `None` arms every pad: an add-on campaign that binds no event
    /// ([`oag_title::AddOn::arms_every_weapon_pad`]), or a title with no pad sets ([`oag_title::Title::weapon_pad_sets`])
    /// under a track with no table of its own (`docs/formats/track-file.md`, "Pads per race
    /// mode").
    #[must_use]
    pub fn weapon_pad_mask(&self, title: &oag_title::Title, track: &PadRules) -> Option<u8> {
        let own = self.pad_rule(track);
        if let Some(mask) = own.and_then(|own| self.active_weapon_pads.or(own.weapon_sets)) {
            return Some(mask);
        }
        let sets = title.weapon_pad_sets?;
        if self.active_weapon_pads.is_none() && self.in_campaign_arming_every_pad(title) {
            return None;
        }
        let free = if self.mode == oag_race::Mode::Eliminator {
            sets.value.eliminator_mask
        } else {
            sets.value.race_mask
        };
        Some(self.active_weapon_pads.unwrap_or(free))
    }

    fn in_campaign_arming_every_pad(&self, title: &oag_title::Title) -> bool {
        self.add_on_campaign.as_deref().is_some_and(|campaign| {
            title
                .archives
                .add_ons
                .iter()
                .any(|add_on| add_on.campaign == campaign && add_on.arms_every_weapon_pad)
        })
    }

    /// Whether this race switches the circuit's speed pads off. Under a track file's table,
    /// the event's answer, else the mode's `speed`, else they stay. With none, the title's
    /// mode default, taken only by an event that says or a circuit that authors elimination
    /// pad sets (`has_elimination_pads`): HD's and Fury's circuits and their campaign cells
    /// keep theirs.
    #[must_use]
    pub fn speed_pads_off(
        &self,
        title: &oag_title::Title,
        track: &PadRules,
        has_elimination_pads: bool,
    ) -> bool {
        if let Some(own) = self.pad_rule(track) {
            return !self.speed_pads.or(own.speed).unwrap_or(true);
        }
        let switches = self.speed_pads.is_some() || has_elimination_pads;
        switches && !self.speed_pads_on(title)
    }

    /// What a track file's table says of this race's mode: `None` for a track with no table,
    /// a rule with no keys for a mode the table leaves out.
    fn pad_rule(&self, track: &PadRules) -> Option<PadRule> {
        (!track.is_empty()).then(|| track.for_mode(self.mode).unwrap_or_default())
    }

    /// Whether the title's mode default, or the event, keeps the speed pads. Every title with
    /// no event-level switch keeps them.
    fn speed_pads_on(&self, title: &oag_title::Title) -> bool {
        let Some(sets) = title.weapon_pad_sets else {
            return true;
        };
        self.speed_pads
            .unwrap_or(self.mode != oag_race::Mode::Eliminator || sets.value.eliminator_speed_pads)
    }
}
