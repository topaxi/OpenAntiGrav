//! Whether a race runs with weapons, and at which rung, asked of the options.

use super::{Options, SimSetup};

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
    /// The weapon pad mask this race arms on `title`: the event's own when it authored one, else
    /// the title's mode default; `None` on a title whose pads are all armed
    /// ([`oag_title::Title::weapon_pad_sets`]).
    #[must_use]
    pub fn weapon_pad_mask(&self, title: &oag_title::Title) -> Option<u8> {
        let sets = title.weapon_pad_sets?;
        let free = if self.mode == oag_race::Mode::Eliminator {
            sets.value.eliminator_mask
        } else {
            sets.value.race_mask
        };
        Some(self.active_weapon_pads.unwrap_or(free))
    }

    /// Whether this race keeps the circuit's speed pads on `title`: the event's own answer when
    /// it gave one, else the title's mode default. Every title with no event-level switch keeps
    /// them.
    #[must_use]
    pub fn speed_pads_on(&self, title: &oag_title::Title) -> bool {
        let Some(sets) = title.weapon_pad_sets else {
            return true;
        };
        self.speed_pads
            .unwrap_or(self.mode != oag_race::Mode::Eliminator || sets.value.eliminator_speed_pads)
    }
}
