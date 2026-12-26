//! What a race's exhaust and wall sparks are drawn with, loaded once a race
//! (`oag_raceplay::craft_fx`, which also holds their state and advances it). A port asks
//! the race for the vertices each frame.

use std::sync::Arc;

use oag_assets::Archives;
use oag_core::math::Vec3;
use oag_fx::exhaust::FlareTexture;
use oag_fx::psys;
use oag_mesh::locators::SparkAnchor;
use oag_raceplay::craft_fx;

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
}

pub struct Effects {
    pub flare: Option<FlareTexture>,
    pub ribbon: Option<FlareTexture>,
    pub ps2_trail: bool,
    pub spark: Option<Spark>,
}

/// The sides a cut may have at most.
const MOST_SIDE: usize = 512;

fn cut(art: &craft_fx::SparkArt) -> Option<Spark> {
    let effect = art.spark.clone()?;
    let sheet = art.library.sheet().pixels()?;
    let side = psys::sprite::SHEET_SIZE as f32;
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
    let row = psys::sprite::SHEET_SIZE as usize * 4;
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
    })
}

/// What the race itself has to be given: each slot's nozzle and the person's spark points.
pub struct Points {
    pub nozzles: Vec<Option<Vec3>>,
    pub spark: Vec<SparkAnchor>,
}

/// Loads what the effects of a race of `teams` need. What does not load is absent, and
/// `report` says so. Hand [`Points`] to the race (`Race::set_nozzle`,
/// `Race::set_collision_sparks`).
pub fn load(
    archives: &mut Archives,
    title: &'static oag_title::Title,
    (mode, hulls): (oag_race::Mode, &[Option<String>]),
    track: &str,
    teams: &[String],
    player: usize,
    report: &mut Vec<String>,
) -> (Effects, Points) {
    let hull = |archives: &mut Archives, slot: usize| {
        let team = teams.get(slot)?;
        let own = hulls.get(slot).and_then(Option::as_deref);
        archives
            .read_name(&crate::field::hull_entry(title, mode, team, own))
            .ok()
    };
    let nozzles = (0..teams.len())
        .map(|slot| {
            hull(archives, slot)
                .and_then(|hull| oag_mesh::locators::engine_flare(&hull))
                .map(|(position, _)| position)
        })
        .collect();
    let mut points = Points {
        nozzles,
        spark: Vec::new(),
    };
    let mut spark = None;
    if let Some(hull) = hull(archives, player) {
        let art = craft_fx::spark_art(archives, title, track, true, mode, report);
        spark = cut(&art);
        if spark.is_none() {
            report.push("no wall sparks: no sprites to cut for them".to_owned());
        }
        points.spark = oag_mesh::locators::collision_fx_locators(&hull);
    }
    let art = craft_fx::exhaust_art(archives, title, report);
    let effects = Effects {
        flare: art.flare,
        ribbon: art.ribbon,
        ps2_trail: art.ps2_trail,
        spark,
    };
    (effects, points)
}
