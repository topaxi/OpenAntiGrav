//! The one-shot effect that follows its owner while it emits - see
//! [`Stage::play_riding`].
//!
//! Split out of `psys.rs`, which is past the 1,000-line rule and ratcheted.

use oag_core::math::Vec3;

use super::{Effect, Playing, Stage};

impl Stage {
    /// Fires `effect` at `point` the way [`Self::play`] does - same slot
    /// choice, never refused while any instance is unattached - but hands
    /// back a handle the caller can [`Self::follow`] until it
    /// [`Self::detach`]es it.
    ///
    /// For a **one-shot effect parented to something that moves**, which is
    /// neither of the two cases above: the absorb burst rides its locator for
    /// the third of a second its emitters run, and is then let go. Through
    /// [`Self::attach`] it was refused whenever the stage was busy - on HD a
    /// field inside each other's trails re-fires `WO_TRAIL_HITSHIP` every
    /// tick, which alone keeps fewer than [`super::RESERVED_FOR_BURSTS`] slots free -
    /// and a burst the stage refuses is a burst the player never sees. The
    /// caller owns the detach: until then the slot is held like any attached
    /// one.
    pub fn play_riding(
        &mut self,
        effect: &std::sync::Arc<Effect>,
        point: Vec3,
        scale: f32,
    ) -> Option<Playing> {
        let index = self.free_slot().or_else(|| {
            self.instances
                .iter()
                .enumerate()
                .filter(|(_, instance)| !instance.attached)
                .min_by_key(|(_, instance)| instance.system.alive_count())
                .map(|(index, _)| index)
        })?;
        Some(self.claim(index, effect, point, scale, true))
    }

    /// The severity an attached instance plays at - see [`super::System::scale`]. `None` on a
    /// stale handle.
    #[must_use]
    pub fn scale(&self, playing: Playing) -> Option<f32> {
        self.instance(playing)
            .map(|instance| instance.system.scale())
    }

    /// Whether an attached instance's emitters are still running - see
    /// [`super::System::is_emitting`]. `false` on a stale handle.
    ///
    /// What an owner that follows a one-shot effect asks before
    /// [`Self::detach`]: once nothing emits, following moves nothing, and the
    /// slot can go back to the stage while the last particles finish.
    #[must_use]
    pub fn is_emitting(&self, playing: Playing) -> bool {
        self.instance(playing)
            .is_some_and(|instance| instance.system.is_emitting())
    }

    /// The name of the effect an attached instance plays. `None` on a stale handle.
    #[doc(hidden)]
    #[must_use]
    pub fn effect_name_of(&self, playing: Playing) -> Option<&str> {
        self.instance(playing)
            .and_then(|instance| instance.effect.as_deref())
            .map(|effect| effect.name.as_str())
    }

    /// Every instance claimed since the stage had made `after` claims, oldest claim first:
    /// its effect's name, anchor and up, for tests. The new claim count comes back with them.
    #[doc(hidden)]
    #[must_use]
    pub fn claimed_after(&self, after: u64) -> (u64, Vec<(&str, Vec3, Vec3)>) {
        let mut claimed: Vec<_> = self
            .instances
            .iter()
            .filter(|instance| instance.claimed > after)
            .collect();
        claimed.sort_by_key(|instance| instance.claimed);
        let found = claimed
            .into_iter()
            .filter_map(|instance| {
                let effect = instance.effect.as_deref()?;
                Some((effect.name.as_str(), instance.anchor, instance.system.up))
            })
            .collect();
        (self.claims, found)
    }

    /// Whether `playing` is an instance of `effect` - for an owner whose weapon changes which
    /// effect it rides. `false` on a stale handle.
    #[must_use]
    pub fn plays(&self, playing: Playing, effect: &std::sync::Arc<Effect>) -> bool {
        self.instance(playing)
            .and_then(|instance| instance.effect.as_ref())
            .is_some_and(|own| std::sync::Arc::ptr_eq(own, effect))
    }
}
