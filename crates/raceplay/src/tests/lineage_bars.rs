//! 2048's and Omega's lineage bars: the streak emitters of the effects their `Title` lists draw
//! the disc's sprite as HD's bars, not the procedural white profile
//! (`docs/formats/pob.md`, "The 2048 and Omega check").

use std::collections::BTreeSet;

use oag_fx::psys::{Render, streak::StreakDraw};
use oag_title::{Title, Trigger};

use super::Race;

/// Every streak emitter of every triggered effect in `title`'s two bar lists, as `race` loaded
/// it, is the far bar or the capped bar and has a sprite. Returns the effects that had one.
pub(super) fn check_the_listed_streaks_draw_the_discs_bars(
    race: &Race,
    title: &Title,
) -> BTreeSet<&'static str> {
    let effects = title.effects;
    let mut checked = BTreeSet::new();
    for trigger in Trigger::ALL {
        let Some(spec) = effects.on(trigger) else {
            continue;
        };
        if !effects.far_bars.contains(&spec.effect) && !effects.capped_bars.contains(&spec.effect) {
            continue;
        }
        let Some(effect) = race.view.handles.get(trigger) else {
            continue;
        };
        for emitter in &effect.emitters {
            if emitter.template || !matches!(emitter.render, Render::Streak { .. }) {
                continue;
            }
            assert!(
                matches!(
                    emitter.streak,
                    StreakDraw::FarBar { .. } | StreakDraw::Capped { .. }
                ),
                "{}/{}: {:?}",
                effect.name,
                emitter.name,
                emitter.streak
            );
            assert!(
                emitter.sheet_rect.is_some(),
                "{}/{} draws no sprite",
                effect.name,
                emitter.name
            );
            checked.insert(spec.effect);
        }
    }
    checked
}
