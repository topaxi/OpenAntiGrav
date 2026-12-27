//! Zone Battle's load: `DuelStats.xml` and the race table's `LightBarrier` block.

use oag_race::Mode;

/// Zone Battle's tuning, or `None` off the mode, on a title that names none, or where
/// `DuelStats.xml` is unreadable (the race then runs no Zone Battle rules; the report says why).
#[cfg_attr(any(target_os = "psp", target_os = "horizon"), optimize(size))]
#[inline(never)]
pub(super) fn load_zone_battle(
    archives: &mut oag_assets::Archives,
    title: &'static oag_title::Title,
    options: &crate::Options,
    weapons: Option<&oag_tables::weapons::WeaponStats>,
    report: &mut Vec<String>,
) -> Option<crate::zone_battle::Setup> {
    if options.mode != Mode::ZoneBattle {
        return None;
    }
    let Some(zone_battle) = title.race.zone_battle else {
        report.push("no Zone Battle named for this title; no Zone Battle rules run".to_string());
        return None;
    };
    let entry = zone_battle.duel_stats;
    let file = match archives.read_name(entry) {
        Ok(blob) => oag_tables::duel_stats::parse(&String::from_utf8_lossy(&blob)),
        Err(e) => {
            report.push(format!("{entry}: {e}; no Zone Battle rules run"));
            return None;
        }
    };
    let Some(file) = file else {
        report.push(format!(
            "{entry}: no <GamePlayStats>; no Zone Battle rules run"
        ));
        return None;
    };
    // One rung for the whole race, as every other AI table is read: a campaign cell's own, else
    // the difficulty's.
    let rung = match options.skill_level {
        Some(level) => usize::from(level),
        None => crate::finished_thrust::rung(options.difficulty) as usize,
    };
    let skill = file.skills[rung.min(file.skills.len() - 1)];
    let stats = file.game_play;
    let barrier = weapons.and_then(oag_tables::weapons::WeaponStats::light_barrier);
    if barrier.is_none() {
        report.push(
            "zone battle: the race's weapon table authors no LightBarrier; no barrier is dropped"
                .to_string(),
        );
    }
    let target = options
        .zone_battle_target
        .unwrap_or(zone_battle.default_target)
        .max(1);
    report.push(format!(
        "{entry}: bar {}, boost {} zones at full, {} s a zone, target {target}, AI skill {rung}: \
         bar x{}, boosts from {}",
        stats.max_bar,
        stats.max_zone_increase,
        stats.seconds_per_zone,
        skill.bar_multiplier,
        skill.use_bar_min
    ));
    Some(crate::zone_battle::Setup {
        stats,
        skill,
        barrier,
        stage_wrap_to: zone_battle.stage_wrap_to,
        target,
    })
}
