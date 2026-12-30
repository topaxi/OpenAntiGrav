//! How a port hands its race what it read off the disc for the craft effects, and where its
//! picture is seen from.
//!
//! A build with `view` loads and places these itself, so here they do nothing: a host tool
//! that shares a port's loader, to record what the port reads, builds that way.

use crate::craft_edges::{self, CraftModel, Dressing};
use std::sync::Arc;

use oag_core::math::Vec3;
use oag_fx::psys;
use oag_mesh::locators::SparkAnchor;

use crate::Race;

/// What a race's craft effects are armed with.
#[derive(Debug)]
pub struct PortArming<'a> {
    pub title: &'static oag_title::Title,
    /// The collision spark, and the person's hull's `Ship Collision Fx` locators.
    pub spark: (Option<Arc<psys::Effect>>, Vec<SparkAnchor>),
    pub weapons: Option<PortWeaponArming<'a>>,
}

/// What the weapon effects are armed with, on top of the wall sparks.
#[derive(Debug)]
pub struct PortWeaponArming<'a> {
    /// Every effect the craft can throw.
    pub library: &'a psys::Library,
    /// The effects the port holds at once.
    pub instances: usize,
    pub platform: oag_disc::Platform,
    /// Each grid slot's hull's `Ship Collision Fx` locators.
    pub anchors: Vec<Vec<SparkAnchor>>,
    /// Each grid slot's wreck's.
    pub wrecks: Vec<Vec<SparkAnchor>>,
}

impl Race {
    /// Arms the wall sparks, and with `weapons` every weapon effect's trigger, washes,
    /// shields and wreck points.
    #[cfg_attr(
        feature = "view",
        allow(unused_variables, clippy::needless_pass_by_value)
    )]
    // Out of its callers: the PSP's `race` is near the MIPS branch range.
    #[inline(never)]
    pub fn arm_port_effects(&mut self, arming: PortArming<'_>) {
        #[cfg(not(feature = "view"))]
        {
            let title = arming.title;
            let (spark, locators) = arming.spark;
            self.set_collision_sparks(spark, locators);
            let Some(weapons) = arming.weapons else {
                return;
            };
            self.set_weapon_effects(title, weapons.library, weapons.instances);
            self.set_screen_flash(title, weapons.platform);
            // The hit and contact sparks' gates, and the cue each raises.
            self.set_hull_locators(
                title,
                weapons
                    .anchors
                    .iter()
                    .map(|slot| slot.iter().map(|anchor| anchor.position).collect())
                    .collect(),
            );
            self.set_effect_anchors(title, weapons.anchors);
            self.set_wreck_locators(title, weapons.wrecks);
            let palette = title.looks.shield_palette.on(weapons.platform);
            self.set_shields(crate::weapon_fx::shield::palette_of(palette), &[]);
        }
    }

    /// `slot`'s engine nozzle, its hull's `Engine Flare` locator.
    #[cfg_attr(feature = "view", allow(unused_variables))]
    pub fn set_port_nozzle(&mut self, slot: usize, local: Option<Vec3>) {
        #[cfg(not(feature = "view"))]
        self.set_nozzle(slot, local);
    }

    /// What a port draws for the craft in `slot`, which has a wreck packed when `has_wreck`:
    /// the desktop's own choice of model.
    #[must_use]
    pub fn craft_model(&self, slot: usize, has_wreck: bool) -> CraftModel {
        if !craft_edges::wrecked(has_wreck, &self.core.sim, slot) {
            CraftModel::Hull
        } else if self.port_wreck_gone(slot) {
            CraftModel::Gone
        } else {
            CraftModel::Wreck
        }
    }

    /// What a port draws around that model: [`craft_edges::dressing`].
    #[must_use]
    pub fn craft_dressing(&self, slot: usize, has_wreck: bool) -> Dressing {
        craft_edges::dressing(has_wreck, &self.core.sim, slot)
    }

    /// Whether the big blast squashed `slot`'s wreck
    /// ([`CraftEdges::wreck_gone`](crate::craft_edges::CraftEdges::wreck_gone)), which also
    /// takes its shadow.
    #[must_use]
    pub fn port_wreck_gone(&self, slot: usize) -> bool {
        #[cfg(not(feature = "view"))]
        return self.fx.weapons.wreck_gone(slot);
        #[cfg(feature = "view")]
        return self.view.wreck_gone(slot);
    }

    /// Where the port's picture is seen from: its back axis, its eye and whether the
    /// person's own hull is hidden.
    #[cfg_attr(feature = "view", allow(unused_variables))]
    pub fn set_port_eye(&mut self, back: Vec3, eye: Vec3, own_hull_hidden: bool) {
        #[cfg(not(feature = "view"))]
        {
            self.set_effect_camera_back(back);
            self.set_effect_camera_eye(eye);
            self.set_own_hull_hidden(own_hull_hidden);
        }
    }
}

/// The models a port loads for the weapon effects, beside each team's shield shell.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EffectModel {
    Repulsor,
    BombHemisphere,
    BombShockwave,
    PlasmaHalo,
    PlasmaOuter,
    PlasmaInner,
    /// The shell seen from inside the craft.
    CockpitShield,
    /// Where a Disruptor bolt ended.
    DisruptorHalo,
    /// What a disrupted craft wears.
    DisruptorCraft,
}

impl EffectModel {
    /// Every model, so that `ALL[model as usize] == model`.
    pub const ALL: [Self; 9] = [
        Self::Repulsor,
        Self::BombHemisphere,
        Self::BombShockwave,
        Self::PlasmaHalo,
        Self::PlasmaOuter,
        Self::PlasmaInner,
        Self::CockpitShield,
        Self::DisruptorHalo,
        Self::DisruptorCraft,
    ];

    /// The name a converted data folder files it under.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Repulsor => "repulsor",
            Self::BombHemisphere => "bomb-hemisphere",
            Self::BombShockwave => "bomb-shockwave",
            Self::PlasmaHalo => "plasma-halo",
            Self::PlasmaOuter => "plasma-outer",
            Self::PlasmaInner => "plasma-inner",
            Self::CockpitShield => "shield-cockpit",
            Self::DisruptorHalo => "disruptor-halo",
            Self::DisruptorCraft => "disruptor-craft",
        }
    }

    /// The archive entry `title` names it by, `None` where it names none.
    #[must_use]
    pub fn entry(self, title: &oag_title::Title) -> Option<&'static str> {
        let models = &title.weapon_models;
        match self {
            Self::Repulsor => models.repulser_field,
            Self::BombHemisphere => models.bomb_blast_pulse.map(|m| m.hemisphere),
            Self::BombShockwave => models.bomb_blast_pulse.map(|m| m.shockwave),
            Self::PlasmaHalo => models.plasma_blast_pulse.map(|m| m.halo),
            Self::PlasmaOuter => models.plasma_blast_pulse.map(|m| m.hemisphere2),
            Self::PlasmaInner => models.plasma_blast_pulse.map(|m| m.hemisphere1),
            Self::CockpitShield => models.cockpit_shield,
            Self::DisruptorHalo => models.disruptor_halo.map(|halo| halo.model),
            Self::DisruptorCraft => models.disruptor_craft.map(|fx| fx.model),
        }
    }
}

/// The name a converted data folder files `team`'s shield shell under, when the person's hull
/// file is `own` (`None` for the team's own).
#[must_use]
pub fn shield_file(team: &str, own: Option<&str>) -> String {
    let team = team.to_ascii_lowercase();
    match own {
        Some(own) if !own.eq_ignore_ascii_case("ship") => {
            format!("shield-{team}-{}", own.to_ascii_lowercase())
        }
        _ => format!("shield-{team}"),
    }
}
