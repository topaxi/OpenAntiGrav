//! The player's own settings a race reads when it loads and only its picture and words take.

use super::Session;

impl Session {
    /// Puts the settings a load draws by on `options`: a race's launch and a watched replay
    /// both, so a recording looks as the race did. Read from the settings at every load, since a
    /// menu row changes them without touching the session's race options.
    ///
    /// Nothing here reaches the simulation. OPPONENT PAINT is not here: it picks the field's
    /// paint, which a recording carries.
    pub(super) fn take_drawing_settings(&self, options: &mut oag_raceplay::Options) {
        options.language = self.settings.language.clone();
        options.hud_style = self.settings.display.hud_style_choice();
        let profile = self.render_profile();
        options.shadow_resolution = profile.shadow_resolution;
        options.scene_precision = profile.scene_precision;
        options.circuit_lighting = profile.circuit_lighting;
        options.reflection_resolution = profile.reflection_resolution;
        options.bloom = profile.bloom;
        options.reflection_timed = Some(self.pass_stamps.is_some());
        if let Some(shell) = self.shell.as_ref() {
            // A saved skin still locked draws the default. The menus' loads only: `--race` and
            // `--hud-style` name a skin outright and pass, as `--unlock-all` does.
            options.hud_style = oag_raceplay::campaign::unlock::available_hud_style(
                options.hud_style.take(),
                &self.records,
                shell.title,
            );
            // The profile's choice, resolved against the discs this machine has.
            options.water = crate::water_setting::resolve(
                profile.water,
                shell.title,
                &crate::menu_tree::disc_probe(),
            );
        }
        let graphics = &self.settings.graphics;
        options.boost_zoom = graphics
            .boost_zoom
            .then(oag_source::title::borrowed_zoom_ring);
        options.wingtip_contrails =
            crate::launcher::wingtip_contrails_from(graphics.wingtip_contrails, &self.titles);
        options.own_shield = graphics.own_shield;
        options.quake_fx = graphics.quake_fx;
        options.advert_cards = graphics.advert_cards;
    }
}
