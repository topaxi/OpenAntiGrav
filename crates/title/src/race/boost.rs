//! Which entries a craft's boost plume is read from, for the desktop's liveries and the ports.

use super::{ShipPaths, ZoneCraft, entry_name_in};

impl ShipPaths {
    /// The boost plume that goes with [`Self::hull_entry_name`]'s hull, or `None` when
    /// this title's own package names no standalone boost model at all.
    ///
    /// **`None` is a title fact, not a lookup failure.** [`Self::boost`]
    /// is `Some` only where a title's own executable composes a per-team boost
    /// path - Pulse - and `None` everywhere else, Pure's measured absent
    /// (`docs/ghidra/functions/psp-pure-usa/ship-models.md`) included. A caller
    /// that gets `None` back should say "this title has none", never "not
    /// found" - see `livery::plume`.
    ///
    /// **Zone mode has its own plume file.** Every team ships a `Zoneboost.vex` beside its
    /// `Zone.vex`, and the plume follows the hull. On Feisar the two plumes decode to the same
    /// geometry; the other teams are not checked.
    ///
    /// [`ZoneCraft::boost`] returns `None` for [`ZoneCraft::OwnShip`] and
    /// [`ZoneCraft::PlayerShip`], which fly what a race outside Zone does: the title's own
    /// [`Self::boost`]. A title with a Zone ship directory and no boost model, Pure, so has none
    /// in Zone either.
    #[must_use]
    pub fn boost_entry_name(self, team: &str, craft: Option<ZoneCraft>) -> Option<String> {
        let Some(craft) = craft else {
            return Some(entry_name_in(self.dir, team, self.boost?));
        };
        let stem = craft.boost().or(self.boost)?;
        Some(entry_name_in(
            craft.root(self.dir),
            craft.directory(team),
            stem,
        ))
    }

    /// The plume files to try for a craft, best first: the picked hull's own, then
    /// [`Self::boost_entry_name`]'s.
    ///
    /// `team_model` is the player's hull stem and names **every** craft's plume, as it does the shield
    /// shell: `ExhaustFlare_Init` formats `%s\%sboost.vex` from the `FE_TeamModel` registry value
    /// (`docs/ghidra/functions/psp-pulse-usa/exhaust.md`, "The plume follows the picked hull"). A mode
    /// that flies a craft of its own keeps that craft's plume.
    #[must_use]
    pub fn boost_entry_names(
        self,
        team: &str,
        craft: Option<ZoneCraft>,
        team_model: Option<&str>,
    ) -> Vec<String> {
        let Some(default) = self.boost_entry_name(team, craft) else {
            return Vec::new();
        };
        let mut names = Vec::new();
        if let Some(model) = team_model.filter(|_| craft.is_none()) {
            let picked = entry_name_in(self.dir, team, &format!("{model}boost"));
            if !picked.eq_ignore_ascii_case(&default) {
                names.push(picked);
            }
        }
        names.push(default);
        names
    }
}
