//! The weapon pads' colour now (`oag_mesh::weapon_pad`); a speed pad is drawn as authored.

use alloc::vec::Vec;

use oag_mesh::weapon_pad;

use crate::Session;

/// Fills `colours` with one entry a weapon pad, in the race's order, or none in a race
/// that hands no weapons out.
pub fn colours(session: &Session, colours: &mut Vec<[u8; 3]>) {
    colours.clear();
    if !session.weapons {
        return;
    }
    let sim = &session.field.race.core.sim;
    let clock = sim.world.tick as f32 * n3ds_drive::TICK_SECONDS as f32;
    let byte = |colour: [f32; 3]| colour.map(|c| (c * 255.0 + 0.5) as u8);
    let (ready, cooling) = (
        byte(weapon_pad::ready_colour(clock)),
        byte(weapon_pad::COOLDOWN_COLOUR),
    );
    colours.extend(
        sim.weapon_pad_refresh_left()
            .iter()
            .map(|&left| if left <= 0.0 { ready } else { cooling }),
    );
}
