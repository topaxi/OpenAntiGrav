//! The trail-hit burst a title authors and its original never fires.
//!
//! 2048 and Omega ship `WO_TRAIL_HITSHIP`, but their executables never spawn it
//! (`docs/ghidra/functions/ps4-omega-eu/trail-hits.md`): [`gate`] keeps it off the race.
//! Wipeout HD fires its own. A mod's effect takes the trigger over after this
//! (`crate::taken_effects`).

use oag_title::Trigger;

/// `handles` without the title's own trail-hit burst when the title's original never fires it
/// (`oag_title::Effects::trail_hits_native`).
pub(super) fn gate(
    craft_title: &oag_title::Title,
    handles: crate::EffectHandles,
) -> crate::EffectHandles {
    if craft_title.effects.trail_hits_native {
        return handles;
    }
    handles
        .without(Trigger::TrailHitship)
        .without(Trigger::TrailHitshipRed)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn both_bursts() -> crate::EffectHandles {
        let mut handles = crate::EffectHandles::default();
        for trigger in [Trigger::TrailHitship, Trigger::TrailHitshipRed] {
            let pob = crate::tests::respawn::one_emitter_pob("WO_TRAIL_HITSHIP", 0);
            let effect =
                oag_fx::psys::Effect::parse(&pob, oag_fx::psys::ColourScale::Full).expect("parses");
            handles.insert(trigger, effect);
        }
        handles
    }

    fn plays(handles: &crate::EffectHandles) -> [bool; 2] {
        [Trigger::TrailHitship, Trigger::TrailHitshipRed].map(|t| handles.get(t).is_some())
    }

    /// 2048 and Omega author the burst but never fire it.
    #[test]
    fn a_title_whose_original_never_fires_the_burst_does_not_play_it() {
        for title in [oag_2048::TITLE, oag_omega::TITLE] {
            assert!(!title.effects.plays_trail_hits_natively(), "{}", title.name);
            assert_eq!(plays(&gate(title, both_bursts())), [false, false]);
        }
    }

    #[test]
    fn hd_plays_its_own_burst() {
        assert!(oag_hd::TITLE.effects.plays_trail_hits_natively());
        assert_eq!(plays(&gate(oag_hd::TITLE, both_bursts())), [true, true]);
    }
}
