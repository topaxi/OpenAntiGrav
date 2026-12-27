//! A circuit family a title races under another title's rules: the HUD it draws and the laps
//! it runs.
//!
//! Omega ships two games in one executable, HD's and 2048's, and the Race Box's `GAME MODE`
//! picks between them. Our circuit list is one list, and a circuit's directory says which game
//! it belongs to (`Data\Environments2048\`), the same key [`RaceDefaults::effect_dir_by_circuit`]
//! already uses for the particle directory.

use super::RaceDefaults;
use crate::craft_laws::DamageOffRecovery;
use crate::hud::{HudArt, HudLayouts};
use crate::weapons::WeaponShields;

/// What a circuit family draws and runs instead of the title's own.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CircuitLineage {
    /// The leading part of a circuit's track path (either slash, any case).
    pub prefix: &'static str,
    /// The HUD layouts a race on this family reads, in place of [`crate::Title::hud`] and any
    /// `HUD Style` skin.
    pub layouts: &'static HudLayouts,
    /// How those layouts' sprites, fonts and readouts reach the screen, in place of
    /// [`crate::Title::hud_art`].
    pub art: &'static HudArt,
    /// The platform whose layout grid the set is authored in, when it is not the title's own
    /// (`oag_display::space::Space::of`): 2048's HUD is laid out for the Vita's 960x544 panel
    /// and Omega draws it scaled onto 1920x1080.
    pub grid: Option<oag_disc::Platform>,
    /// Laps of a single race, tournament leg or time trial per speed class, Venom, Flash,
    /// Rapier, Phantom and Super Phantom, or `None` to keep the engine's table.
    pub laps_by_class: Option<[u32; 5]>,
    /// Points of a craft's hull that touch a wall together share the push between them, on a title
    /// whose hull touches the nearest triangle
    /// ([`crate::craft_laws::UpdateLaws::hull_touches_nearest`]).
    pub shares_hull_contacts: bool,
    /// The grid hold puts a waiting craft back into its whole spawn pose, its height, pitch and
    /// roll too ([`crate::craft_laws::UpdateLaws::grid_holds`]).
    pub grid_holds_whole_pose: bool,
    /// [`RaceDefaults::free_lap_turbo`] on this family's circuits.
    pub free_lap_turbo: bool,
    /// What the pool regains with the Damage option off on this family's circuits, in place of
    /// [`crate::craft_laws::CraftLaws::damage_off_recovery`]; `None` keeps the title's own.
    pub damage_off_recovery: Option<DamageOffRecovery>,
    /// The weapon tables a race on this family's circuits reads, in place of
    /// [`crate::weapons::Weapons::race`] and [`crate::weapons::Weapons::elimination`]; `None` keeps
    /// the title's own.
    pub weapon_tables: Option<WeaponTables>,
    /// [`crate::weapons::Weapons::weapon_shields`] on this family's circuits; `None` keeps the
    /// title's own.
    pub weapon_shields: Option<WeaponShields>,
}

/// The two weapon tables a circuit family reads, as entry names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WeaponTables {
    /// Every mode's but an Eliminator's and a Detonator's.
    pub race: &'static str,
    /// An Eliminator's, or `None` for a title that ships one table.
    pub elimination: Option<&'static str>,
}

impl crate::Title {
    /// The weapon tables a race on `circuit` reads: the circuit family's, else those of the
    /// add-on campaign the race is of, else the title's own.
    #[must_use]
    pub fn weapon_tables(&self, circuit: &str, add_on_campaign: Option<&str>) -> WeaponTables {
        self.race
            .circuit_lineage(circuit)
            .and_then(|lineage| lineage.weapon_tables)
            .or_else(|| {
                self.archives
                    .add_ons
                    .iter()
                    .find(|add_on| Some(add_on.campaign) == add_on_campaign)
                    .and_then(|add_on| add_on.weapon_tables)
            })
            .unwrap_or(WeaponTables {
                race: self.weapons.race,
                elimination: self.weapons.elimination,
            })
    }

    /// Whether an event of `add_on_campaign` runs the HD-lineage modes
    /// (`GameMode_IsHdLineage`): an add-on campaign's does.
    #[must_use]
    pub fn hd_lineage_event(&self, add_on_campaign: Option<&str>) -> bool {
        self.archives
            .add_ons
            .iter()
            .any(|add_on| Some(add_on.campaign) == add_on_campaign)
    }

    /// What an Autopilot and a LeachBeam do to their firer's Shield in a race on `circuit`: the
    /// circuit family's answer, else the title's own. An add-on campaign's events run the
    /// HD-lineage modes, which raise none.
    #[must_use]
    pub fn weapon_shields(&self, circuit: &str, add_on_campaign: Option<&str>) -> WeaponShields {
        let own = self
            .race
            .circuit_lineage(circuit)
            .and_then(|lineage| lineage.weapon_shields)
            .unwrap_or(self.weapons.weapon_shields.value);
        let hd_lineage = self.hd_lineage_event(add_on_campaign);
        WeaponShields {
            raised: own.raised && !hd_lineage,
            pickup_lasts_craft_time: own.pickup_lasts_craft_time && !hd_lineage,
            ..own
        }
    }

    /// Whether a Time Trial or a Speed Lap on `circuit` hands out a Turbo on every line crossing:
    /// the circuit family's answer, else the add-on campaign's the race is of, else the title's
    /// own. The race HUD's layouts are picked in the same order, so a race that grants one draws
    /// the slot it sits in.
    #[must_use]
    pub fn free_lap_turbo(&self, circuit: &str, add_on_campaign: Option<&str>) -> bool {
        if let Some(lineage) = self.race.circuit_lineage(circuit) {
            return lineage.free_lap_turbo;
        }
        self.archives
            .add_ons
            .iter()
            .find(|add_on| Some(add_on.campaign) == add_on_campaign)
            .map_or(self.race.free_lap_turbo.value, |add_on| {
                add_on.free_lap_turbo
            })
    }
}

impl RaceDefaults {
    /// The [`CircuitLineage`] of `circuit`: the first of [`Self::circuit_lineages`] whose prefix
    /// the track path starts with, or `None` for the title's own circuits.
    #[must_use]
    pub fn circuit_lineage(&self, circuit: &str) -> Option<&'static CircuitLineage> {
        let norm = |s: &str| s.replace('/', "\\").to_ascii_lowercase();
        let circuit = norm(circuit);
        self.circuit_lineages
            .iter()
            .find(|lineage| circuit.starts_with(&norm(lineage.prefix)))
    }

    /// What a craft with the Damage option off regains on `circuit`: the circuit family's
    /// figures, else the title's own. `None` is a title with no [`Self::craft_laws`].
    #[must_use]
    pub fn damage_off_recovery(&self, circuit: &str) -> Option<DamageOffRecovery> {
        self.circuit_lineage(circuit)
            .and_then(|lineage| lineage.damage_off_recovery)
            .or_else(|| self.craft_laws.map(|laws| laws.damage_off_recovery.value))
    }
}
