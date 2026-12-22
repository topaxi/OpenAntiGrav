//! [`RunStats`], the Zone results screen's two tallies.

use crate::results::RunStats;

/// `Zone_Update` keeps `u16(speed * 100)` and the screen prints `top * 3600 /
/// 100000`: a craft at 100 units a second reads 360 km/h - the speedometer's own 3.6.
#[test]
fn top_speed_is_the_zone_updates_hundredths_and_the_screens_integer_kmh() {
    let mut stats = RunStats::default();
    assert_eq!(stats.top_speed_kmh(), 0);
    stats.observe(100.0);
    assert_eq!(stats.top_speed_kmh(), 360);
    // A slower moment does not lower it.
    stats.observe(40.0);
    assert_eq!(stats.top_speed_kmh(), 360);
    // 226.4 u/s: 22640 hundredths, 22640 * 3600 / 100000 = 815 (truncated).
    stats.observe(226.4);
    assert_eq!(stats.top_speed_kmh(), 815);
}

/// The stored value is a `u16`: `(uint)(speed * 100)` masked to sixteen bits, so a
/// figure past 655.35 wraps as the original's does rather than saturating.
#[test]
fn the_stored_speed_is_sixteen_bits_wide() {
    let mut stats = RunStats::default();
    stats.observe(700.0);
    // 70000 & 0xffff = 4464 hundredths.
    assert_eq!(stats.top_speed_kmh(), 4464 * 3600 / 100_000);
}

/// Flies `times` as laps 1.. of a Speed Lap and answers the table's `(lap, ticks)` rows.
fn table_after(times: &[u32]) -> Vec<(u32, u32)> {
    let mut stats = RunStats::default();
    let mut race = oag_race::RaceState::new(oag_race::Mode::SpeedLap, oag_race::SpeedClass::VENOM);
    let mut start = oag_race::COUNTDOWN_TICKS;
    race.lap_start_tick = start;
    stats.observe_lap(&race);
    for &time in times {
        start += u64::from(time);
        race.lap += 1;
        race.lap_start_tick = start;
        stats.observe_lap(&race);
    }
    stats.table_rows().map(|row| (row.lap, row.ticks)).collect()
}

fn numbered(times: &[u32], laps: impl IntoIterator<Item = u32>) -> Vec<(u32, u32)> {
    laps.into_iter()
        .map(|lap| (lap, times[lap as usize - 1]))
        .collect()
}

#[test]
fn seven_laps_are_all_listed() {
    let times = [1007, 1006, 1005, 1004, 1003, 1002, 1001];
    assert_eq!(table_after(&times), numbered(&times, 1..=7));
}

#[test]
fn past_seven_laps_the_latest_seven_are_listed() {
    let times = [1009, 1008, 1007, 1006, 1005, 1004, 1003, 1002, 1001];
    assert_eq!(table_after(&times), numbered(&times, 3..=9));
}

#[test]
fn a_fastest_lap_older_than_the_latest_seven_takes_the_first_row() {
    let times = [1001, 1002, 1003, 1004, 1005, 1006, 1007, 1008, 1009];
    assert_eq!(table_after(&times), numbered(&times, [1, 4, 5, 6, 7, 8, 9]));
}

/// A pad entered on the tick that ends a lap, before the change is seen, is the new lap's.
#[test]
fn a_laps_pads_are_its_own() {
    let mut stats = RunStats::default();
    let mut race = oag_race::RaceState::new(oag_race::Mode::SpeedLap, oag_race::SpeedClass::VENOM);
    race.lap_start_tick = oag_race::COUNTDOWN_TICKS;
    stats.observe_lap(&race);
    stats.count_boost(1);
    stats.count_boost(1);
    stats.count_boost(2);
    race.lap = 2;
    race.lap_start_tick += 100;
    stats.observe_lap(&race);
    race.lap = 3;
    race.lap_start_tick += 100;
    stats.observe_lap(&race);
    let pads: Vec<_> = stats.table_rows().map(|row| row.boosts).collect();
    assert_eq!(pads, [2, 1]);
}
