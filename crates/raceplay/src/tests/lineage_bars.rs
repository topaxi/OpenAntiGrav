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

/// Every loaded effect's camera-facing and streak emitters step their size block exactly where
/// `title` sets `stepped_size` (`docs/ghidra/functions/ps4-omega-eu/particle-channels.md`):
/// a template stays on the keys. A title that steps has at least one emitter that does.
pub(super) fn check_the_size_blocks_step_where_the_title_says(race: &Race, title: &Title) {
    let stepped = title.effects.stepped_size.is_some();
    let mut seen = 0usize;
    for trigger in Trigger::ALL {
        let Some(effect) = race.view.handles.get(trigger) else {
            continue;
        };
        for emitter in &effect.emitters {
            let want = stepped && !emitter.template && emitter.authored_size_steps.is_some();
            assert_eq!(
                emitter.size_steps.is_some(),
                want,
                "{}/{}",
                effect.name,
                emitter.name
            );
            seen += usize::from(want);
        }
    }
    assert_eq!(seen > 0, stepped, "{}: no emitter steps", title.name);
}

/// The emitters' own quads turn and stretch where `title` sets `rolled_quads` and nowhere else;
/// the LeachBeam's motes (aspect 0.125, `WO204_Spark_Mote`) are the ones that show it.
pub(super) fn check_the_quads_roll_where_the_title_says(race: &Race, title: &Title) {
    let aspects: Vec<f32> = Trigger::ALL
        .into_iter()
        .filter_map(|trigger| race.view.handles.get(trigger))
        .flat_map(|effect| &effect.emitters)
        .filter_map(|emitter| emitter.rotation.as_ref()?.rectangle_aspect())
        .collect();
    assert_eq!(
        !aspects.is_empty(),
        title.effects.rolled_quads.is_some(),
        "{}",
        title.name
    );
    assert_eq!(aspects.contains(&0.125), !aspects.is_empty());
}
