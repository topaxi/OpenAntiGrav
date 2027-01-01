//! Secondary-screen race map and standings (`oag_hud::minimap`), driven when the platform
//! exposes a second display (`oag_mobile::second_screen`).

use std::sync::atomic::{AtomicBool, Ordering};

use oag_hud::minimap::{HEIGHT, Minimap, Ship, Snapshot, Style, WIDTH};
use oag_raceplay as race;

static ENABLED: AtomicBool = AtomicBool::new(true);

/// Enables or disables secondary-screen output globally. Turning it off clears any active
/// secondary-screen presentation immediately.
pub(crate) fn set_enabled(on: bool) {
    ENABLED.store(on, Ordering::Relaxed);
    if !on {
        oag_mobile::second_screen::clear();
    }
}

/// Whether secondary-screen output is currently enabled in settings.
pub(crate) fn is_enabled() -> bool {
    ENABLED.load(Ordering::Relaxed)
}

/// Per-race minimap state and row-major RGB565 output buffer for a secondary display.
#[derive(Default)]
pub(crate) struct SecondScreen {
    /// Lazily constructed once a secondary display is detected; `Some(None)` if the course has
    /// no closed line.
    map: Option<Option<Minimap>>,
    pixels: Vec<u16>,
}

impl SecondScreen {
    /// Updates the secondary display with the current race state when one is attached.
    pub(crate) fn update(&mut self, race: &race::Race, circuit_name: &str) {
        if !is_enabled() {
            if self.map.take().is_some() {
                oag_mobile::second_screen::clear();
            }
            return;
        }
        if !oag_mobile::second_screen::available() {
            return;
        }
        let map = self.map.get_or_insert_with(|| {
            let course = race.core.sim.course()?;
            let ship_count = usize::from(race.core.sim.world.ship_count);
            Minimap::new(course, ship_count, circuit_name, Style::plain())
        });
        let Some(map) = map else {
            return;
        };
        let core = &race.core;
        let world = &core.sim.world;
        let own = core.player_slot();
        let places = core.places();
        let course = core.sim.course();
        let readout = race.readout();
        let ships: Vec<Ship<'_>> = (0..usize::from(world.ship_count))
            .map(|slot| {
                let ship = &world.ships[slot];
                let standing = &ship.standing;
                let distance = standing
                    .progress
                    .and_then(|_| course.map(|course| standing.distance(course)));
                Ship {
                    position: ship.physics.body.position,
                    place: places[slot],
                    in_world: ship.in_world(),
                    wrecked: race::craft_edges::wrecked(true, &core.sim, slot),
                    finished: standing.finished(),
                    distance,
                    team: race.core.slot_team(slot).unwrap_or(""),
                }
            })
            .collect();
        let snapshot = Snapshot {
            tick: world.tick,
            own,
            own_speed_kmh: readout.speed_kmh,
            own_pace: world.ships[own].physics.body.linear_velocity.length(),
            lap: readout.lap,
            laps: readout.laps,
            own_finished: world.race[own].finished,
            ships: &ships,
        };
        map.follow(&snapshot);
        if self.pixels.len() != WIDTH * HEIGHT {
            self.pixels.resize(WIDTH * HEIGHT, 0);
        }
        if map.take_rgb565_rows(&mut self.pixels) {
            oag_mobile::second_screen::show_rgb565(WIDTH as u32, HEIGHT as u32, &self.pixels);
        }
    }
}

impl Drop for SecondScreen {
    fn drop(&mut self) {
        if self.map.is_some() {
            oag_mobile::second_screen::clear();
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::settings::Settings;

    #[test]
    fn second_screen_is_on_by_default_and_round_trips_off() {
        assert!(Settings::default().display.second_screen);
        let off: Settings = toml::from_str("[display]\nsecond_screen = false\n").unwrap();
        assert!(!off.display.second_screen);
        let missing: Settings = toml::from_str("[display]\nvsync = \"off\"\n").unwrap();
        assert!(missing.display.second_screen);
    }
}
