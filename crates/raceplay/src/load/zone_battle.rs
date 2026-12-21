//! Zone Battle's load: `DuelStats.xml` and the race table's `LightBarrier` block.

use oag_race::Mode;

/// Zone Battle's tuning, or `None` off the mode, on a title that names none, or where
/// `DuelStats.xml` is unreadable (the race then runs no Zone Battle rules; the report says why).
pub(super) fn load_zone_battle(
    archives: &mut oag_assets::Archives,
    title: &'static oag_title::Title,
    mode: Mode,
    target: Option<u16>,
    weapons: Option<&oag_tables::weapons::WeaponStats>,
    report: &mut Vec<String>,
) -> Option<crate::zone_battle::Setup> {
    if mode != Mode::ZoneBattle {
        return None;
    }
    let Some(zone_battle) = title.race.zone_battle else {
        report.push("no Zone Battle named for this title; no Zone Battle rules run".to_string());
        return None;
    };
    let entry = zone_battle.duel_stats;
    let stats = match archives.read_name(entry) {
        Ok(blob) => oag_tables::duel_stats::parse(&String::from_utf8_lossy(&blob)),
        Err(e) => {
            report.push(format!("{entry}: {e}; no Zone Battle rules run"));
            return None;
        }
    };
    let Some(stats) = stats else {
        report.push(format!(
            "{entry}: no <GamePlayStats>; no Zone Battle rules run"
        ));
        return None;
    };
    let barrier = weapons.and_then(oag_tables::weapons::WeaponStats::light_barrier);
    if barrier.is_none() {
        report.push(
            "zone battle: the race's weapon table authors no LightBarrier; no barrier is dropped"
                .to_string(),
        );
    }
    let target = target.unwrap_or(zone_battle.default_target).max(1);
    report.push(format!(
        "{entry}: bar {}, boost {} zones at full, {} s a zone, target {target}",
        stats.max_bar, stats.max_zone_increase, stats.seconds_per_zone
    ));
    Some(crate::zone_battle::Setup {
        stats,
        barrier,
        stage_wrap_to: zone_battle.stage_wrap_to,
        target,
    })
}
