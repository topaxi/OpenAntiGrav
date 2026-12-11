//! `--picture`: the picture controls of a shot drawn again (`docs/formats/shot-png.md`).

use oag_raceplay::Race;
use oag_raceplay::photo::FixedPicture;

use crate::shot_meta::Context;

/// Draws `race` with the controls `context` names, as photo mode's panel held them: the same
/// pass, over the finished frame, with the speed blur's ring where the title has one.
pub(super) fn apply(race: &mut Race, context: &Context, medals: &super::tick::Medals) {
    if let Some((cell, difficulty)) = &medals.cell {
        crate::medal_watch::arm(cell, *difficulty, race);
    }
    if let Some(picture) = &context.picture {
        race.set_picture(FixedPicture::new(
            picture.effects(),
            Some(oag_source::title::borrowed_zoom_ring()),
        ));
    }
}
