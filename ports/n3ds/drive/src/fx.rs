//! What a race's craft effects are drawn with and armed by, loaded once a race
//! (`oag_raceplay::craft_fx`, which also holds their state and advances it). A port asks
//! the race for the vertices each frame.

use std::sync::Arc;

use oag_assets::Archives;
use oag_fx::exhaust::FlareTexture;
use oag_fx::psys;
use oag_raceplay::Race;
use oag_raceplay::craft_fx::{self, ConsoleEffects};
use oag_raceplay::port_arming::{EffectModel, PortArming, PortWeaponArming};

/// The effects' sprite sheet as the 3DS's GPU takes it.
pub struct Sheet {
    /// Rows of `side` texels, red in the top four bits.
    pub texels: Vec<u16>,
    /// What the particles' texture coordinates are of, across and down.
    pub side: u32,
    /// The rows of `texels`, a power of two.
    pub height: u32,
}

pub struct Effects {
    pub flare: Option<FlareTexture>,
    pub ribbon: Option<FlareTexture>,
    pub ps2_trail: bool,
    pub sheet: Option<Sheet>,
    /// The person's collision spark, drawn from the race's own pool.
    pub spark: Option<Arc<psys::Effect>>,
    /// The LeachBeam ribbon's texture.
    pub beam: Option<FlareTexture>,
    /// The Cannon's bolt streak and muzzle flash textures.
    pub cannon: [Option<FlareTexture>; 2],
    /// Whether strips are built screen-parallel, as a PSP source's are.
    pub psp_strips: bool,
}

/// The sides of the sheet the 3DS's effects are placed on.
const SHEET_SIDE: u32 = 512;

fn sheet(art: &craft_fx::SparkArt) -> Option<Sheet> {
    let pixels = art.library.sheet().pixels()?;
    let side = art.library.sheet().side();
    let height = art.library.sheet().rows().next_power_of_two().max(8);
    // Rows past the placed ones are transparent.
    let mut texels = vec![0; (side * height) as usize];
    for (to, texel) in texels.iter_mut().zip(pixels.as_chunks::<4>().0) {
        *to = texel
            .iter()
            .fold(0, |packed, &byte| packed << 4 | u16::from(byte >> 4));
    }
    Some(Sheet {
        texels,
        side,
        height,
    })
}

/// The effects a port holds at once, each 33 KB of particle pool: a normal race was seen
/// at 16 and a wreck holds some 20 (`ports/psp/README.md`, "Memory"). Past it a play
/// recycles another instance and never waits.
const INSTANCES: usize = 40;

/// A race's grid, as its effects are loaded: one team and hull file a slot.
pub struct Grid<'a> {
    pub mode: oag_race::Mode,
    pub teams: &'a [String],
    pub hulls: &'a [oag_raceplay::SlotWorn],
}

impl Grid<'_> {
    fn hull(
        &self,
        archives: &mut Archives,
        title: &oag_title::Title,
        slot: usize,
    ) -> Option<Vec<u8>> {
        let team = self.teams.get(slot)?;
        let own = self.hulls.get(slot).and_then(|worn| worn.hull.as_deref());
        archives
            .read_name(&oag_raceplay::hull_entry(title, self.mode, team, own))
            .ok()
    }

    /// Gives the race each hull's `Engine Flare` locator.
    pub fn set_nozzles(&self, race: &mut Race, archives: &mut Archives, title: &oag_title::Title) {
        for slot in 0..self.teams.len() {
            let nozzle = self
                .hull(archives, title, slot)
                .and_then(|hull| oag_mesh::locators::engine_flare(&hull))
                .map(|(position, _)| position);
            race.set_port_nozzle(slot, nozzle);
        }
    }

    /// Hands the race the wall sparks, and with `weapons` every weapon effect's trigger,
    /// washes, shields and wreck points, out of `art`. Without the person's hull the race
    /// gets none of them.
    pub fn arm(
        &self,
        race: &mut Race,
        archives: &mut Archives,
        title: &'static oag_title::Title,
        art: &craft_fx::SparkArt,
        throws: ConsoleEffects,
    ) {
        let player = race.core.player_slot();
        let Some(hull) = self.hull(archives, title, player) else {
            return;
        };
        let locators = oag_mesh::locators::collision_fx_locators(&hull);
        let weapons = (throws != ConsoleEffects::Sparks).then(|| PortWeaponArming {
            throws,
            library: &art.library,
            instances: INSTANCES,
            platform: archives.layout.platform,
            anchors: (0..self.teams.len())
                .map(|slot| {
                    self.hull(archives, title, slot)
                        .map(|hull| oag_mesh::locators::collision_fx_locators(&hull))
                        .unwrap_or_default()
                })
                .collect(),
            wrecks: self
                .teams
                .iter()
                .filter(|_| throws == ConsoleEffects::All)
                .map(|team| {
                    archives
                        .read_name(&crate::field::wreck_entry(title, self.mode, team))
                        .map(|wreck| oag_mesh::locators::collision_fx_locators(&wreck))
                        .unwrap_or_default()
                })
                .collect(),
        });
        race.arm_port_effects(PortArming {
            title,
            spark: (art.spark.clone(), locators),
            weapons,
        });
    }
}

/// The weapon effects a port's race of `title` throws. Pulse's every one. Pure's the absorb
/// burst alone: its whole set leaves its large circuits under the memory a race needs on a
/// PSP (`ports/psp/README.md`, "Memory").
#[must_use]
pub fn throws_effects(title: &oag_title::Title, weapons: bool) -> ConsoleEffects {
    match weapons {
        false => ConsoleEffects::Sparks,
        true if title.name == oag_pulse::TITLE.name => ConsoleEffects::All,
        true => ConsoleEffects::Absorb,
    }
}

/// Loads what the craft effects of a race of `grid` need and arms `race` with them. What
/// does not load is absent, and `report` says so.
pub fn load(
    race: &mut Race,
    archives: &mut Archives,
    title: &'static oag_title::Title,
    grid: &Grid<'_>,
    (track, weapons): (&str, bool),
    report: &mut Vec<String>,
) -> Effects {
    let throws = throws_effects(title, weapons);
    let weapons = throws == ConsoleEffects::All;
    grid.set_nozzles(race, archives, title);
    let art = craft_fx::console_art(
        archives,
        title,
        track,
        (grid.mode, throws),
        SHEET_SIDE,
        report,
    );
    grid.arm(race, archives, title, &art, throws);
    let beam = weapons
        .then(|| craft_fx::leach_beam_art(archives, report))
        .flatten();
    let cannon = if weapons {
        craft_fx::cannon_art(archives, report)
    } else {
        [None, None]
    };
    let exhaust = craft_fx::exhaust_art(archives, title, report);
    Effects {
        flare: exhaust.flare,
        ribbon: exhaust.ribbon,
        ps2_trail: exhaust.ps2_trail,
        sheet: sheet(&art),
        spark: art.spark.clone(),
        beam,
        cannon,
        psp_strips: art.psp_strips,
    }
}

/// The archive entry `model` is loaded from; the cockpit's shell is Pulse's where the title
/// names none.
pub fn effect_entry(model: EffectModel, title: &oag_title::Title) -> Option<&'static str> {
    model.entry(title).or_else(|| {
        (model == EffectModel::CockpitShield).then_some(oag_pulse::race::COCKPIT_SHIELD)
    })
}

/// The archive entries `team`'s shield shell is looked for under, the first that exists, when
/// the person's hull file is `own`.
pub fn shield_entries(
    title: &oag_title::Title,
    platform: oag_assets::Platform,
    team: &str,
    own: Option<&str>,
) -> [String; 2] {
    oag_pulse::race::shield_entry_names(title.race.ships_for(team).dir, team, platform, own)
}
