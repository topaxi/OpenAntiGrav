//! The options a race takes, as both consoles apply them.

use oag_raceplay::front::options::Options;

use crate::field::Field;

impl Field {
    /// What the race, its HUD and its camera take of `options`; the sound is the program's.
    pub fn apply_options(&mut self, options: &Options) {
        options.apply(&mut self.race.core.sim);
        self.set_screen_size(options.graphics.hud_safe_area);
        self.follow_display(&options.display);
        self.load_camera(&options.graphics);
    }
}
