//! What a race's craft effects are drawn with and armed by, loaded once a race
//! (`oag_raceplay::craft_fx`, which also holds their state and advances it). A port asks
//! the race for the vertices each frame.

use std::sync::Arc;

use oag_assets::Archives;
use oag_fx::exhaust::FlareTexture;
use oag_fx::psys;
use oag_raceplay::{Race, craft_fx};

/// The collision spark's sprites cut out of the effects' sheet, which is too wide for a
/// console to bind.
pub struct Spark {
    pub effect: Arc<psys::Effect>,
    /// The cut, RGBA8, both sides a power of two.
    pub rgba: Vec<u8>,
    pub width: u32,
    pub height: u32,
    /// The cut's corner on the sheet, in texels.
    pub corner: [f32; 2],
    /// The sheet's sides, in texels.
    pub side: f32,
}

pub struct Effects {
    pub flare: Option<FlareTexture>,
    pub ribbon: Option<FlareTexture>,
    pub ps2_trail: bool,
    pub spark: Option<Spark>,
}

/// The sides a cut may have at most.
const MOST_SIDE: usize = 512;

/// The sides of the sheet the 3DS's effects are placed on.
const SHEET_SIDE: u32 = 512;

/// The effects a port holds at once, each 33 KB of particle pool: a normal race was seen
/// at 16 and a wreck holds some 20 (`ports/psp/README.md`, "Memory"). Past it a play
/// recycles another instance and never waits.
const INSTANCES: usize = 40;

fn cut(art: &craft_fx::SparkArt) -> Option<Spark> {
    let effect = art.spark.clone()?;
    let sheet = art.library.sheet().pixels()?;
    let side = art.library.sheet().side() as f32;
    let (mut low, mut high) = ([side; 2], [0.0_f32; 2]);
    for [u0, v0, u1, v1] in effect.emitters.iter().filter_map(|e| e.sheet_rect) {
        low = [low[0].min(u0 * side), low[1].min(v0 * side)];
        high = [high[0].max(u1 * side), high[1].max(v1 * side)];
    }
    let (x, y) = (low[0] as usize, low[1] as usize);
    let power = |from: f32, to: usize| {
        (from as usize)
            .checked_sub(to)
            .map(|n| n.max(8).next_power_of_two())
    };
    let (width, height) = (power(high[0], x)?, power(high[1], y)?);
    if width > MOST_SIDE || height > MOST_SIDE {
        return None;
    }
    let row = art.library.sheet().side() as usize * 4;
    let mut rgba = vec![0; width * height * 4];
    for line in 0..height {
        let from = (y + line) * row + x * 4;
        let most = (width * 4).min(row - x * 4);
        if let Some(texels) = sheet.get(from..from + most) {
            rgba[line * width * 4..][..most].copy_from_slice(texels);
        }
    }
    Some(Spark {
        effect,
        rgba,
        width: width as u32,
        height: height as u32,
        corner: [x as f32, y as f32],
        side,
    })
}

/// A race's grid, as its effects are loaded: one team and hull file a slot.
pub struct Grid<'a> {
    pub mode: oag_race::Mode,
    pub teams: &'a [String],
    pub hulls: &'a [Option<String>],
}

impl Grid<'_> {
    fn hull(
        &self,
        archives: &mut Archives,
        title: &oag_title::Title,
        slot: usize,
    ) -> Option<Vec<u8>> {
        let team = self.teams.get(slot)?;
        let own = self.hulls.get(slot).and_then(Option::as_deref);
        archives
            .read_name(&crate::field::hull_entry(title, self.mode, team, own))
            .ok()
    }

    /// Gives the race each hull's `Engine Flare` locator.
    pub fn set_nozzles(&self, race: &mut Race, archives: &mut Archives, title: &oag_title::Title) {
        for slot in 0..self.teams.len() {
            let nozzle = self
                .hull(archives, title, slot)
                .and_then(|hull| oag_mesh::locators::engine_flare(&hull))
                .map(|(position, _)| position);
            race.set_nozzle(slot, nozzle);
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
        weapons: bool,
    ) {
        let player = race.core.player_slot();
        let Some(hull) = self.hull(archives, title, player) else {
            return;
        };
        let locators = oag_mesh::locators::collision_fx_locators(&hull);
        race.set_collision_sparks(art.spark.clone(), locators);
        if !weapons {
            return;
        }
        race.set_weapon_effects(title, &art.library, INSTANCES);
        race.set_screen_flash(title, archives.layout.platform);
        let anchors: Vec<_> = (0..self.teams.len())
            .map(|slot| {
                self.hull(archives, title, slot)
                    .map(|hull| oag_mesh::locators::collision_fx_locators(&hull))
                    .unwrap_or_default()
            })
            .collect();
        // The hit and contact sparks' gates, and the cue each raises.
        race.set_hull_locators(
            title,
            anchors
                .iter()
                .map(|slot| slot.iter().map(|anchor| anchor.position).collect())
                .collect(),
        );
        race.set_effect_anchors(title, anchors);
        let wrecks = self
            .teams
            .iter()
            .map(|team| {
                archives
                    .read_name(&crate::field::wreck_entry(title, self.mode, team))
                    .map(|wreck| oag_mesh::locators::collision_fx_locators(&wreck))
                    .unwrap_or_default()
            })
            .collect();
        race.set_wreck_locators(title, wrecks);
        let palette = title.looks.shield_palette.on(archives.layout.platform);
        race.set_shields(oag_raceplay::weapon_fx::shield::palette_of(palette), &[]);
    }
}

/// Whether a port's race of `title` throws weapon effects. Pulse's alone: Pure's leave
/// its large circuits under the memory a race needs on a PSP (`ports/psp/README.md`,
/// "Memory"), so its races show the wall sparks.
#[must_use]
pub fn throws_effects(title: &oag_title::Title, weapons: bool) -> bool {
    weapons && title.name == oag_pulse::TITLE.name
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
    let weapons = throws_effects(title, weapons);
    grid.set_nozzles(race, archives, title);
    let art = craft_fx::console_art(
        archives,
        title,
        track,
        (grid.mode, weapons),
        SHEET_SIDE,
        report,
    );
    let spark = cut(&art);
    if spark.is_none() {
        report.push("no wall sparks: no sprites to cut for them".to_owned());
    }
    grid.arm(race, archives, title, &art, weapons);
    let exhaust = craft_fx::exhaust_art(archives, title, report);
    Effects {
        flare: exhaust.flare,
        ribbon: exhaust.ribbon,
        ps2_trail: exhaust.ps2_trail,
        spark,
    }
}
