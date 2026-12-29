//! What a track file brings to the race's own light and scenery, put in place after everything the
//! host title loads: its screen, its lens flare, its sun and the light on the hulls.

use super::Loaded;
use crate::foreign::art::Extras;

/// Hands `art` to `loaded`. `hull_rig` is whether the host title lights its hulls with the rig a
/// track file's lights make (`Looks::hull_lights`).
pub(super) fn finish(loaded: &mut Loaded, art: &mut Extras, hull_rig: bool) {
    let scenery = &mut loaded.view.scenery_fx;
    scenery.big_screen = art.big_screen.take().map(Box::new);
    if let Some(course) = &loaded.setup.course
        && loaded.setup.foreign.is_some()
    {
        scenery.branch_light = crate::branch_light::BranchLight::new(&loaded.setup.ai, course);
    }
    if art.lens_flare.is_some() {
        scenery.lens_flare = art.lens_flare.take().map(Box::new);
    }
    scenery.sun = art.sun_shadow;
    (scenery.sun_turn, scenery.flare_turns) = (art.sun_turn.take(), art.flare_turns);
    scenery.bursts.effects = std::mem::take(&mut art.effects);
    for effect in &scenery.bursts.effects {
        let state = match loaded.view.effects.get(&effect.name) {
            Some(_) => "played from the title's own particle file",
            None => "not one the title places in a circuit, so not drawn",
        };
        loaded
            .report
            .push(format!("art effect: {}, {state}", effect.name));
    }
    if let Some(hull) = art.hull.take()
        && hull_rig
    {
        // A track file's own light through the host title's hull law
        // (ADR-0076 decision 12); HD-family hosts are not wired.
        scenery.bursts.directionals = Some(hull.direction.iter().filter(|d| d[3] > 0.5).count());
        loaded.light.hull = hull;
        loaded
            .report
            .push("hull lights: the track file's ambient and sun, the host's GE rig".into());
    }
}
