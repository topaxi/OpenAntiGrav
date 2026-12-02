//! The circuit's bytes and the grid's hulls read while Ship Select is up
//! (`oag_raceplay::Prefetch`) change when a race loads, never what it loads: the race's state hash, tick by tick, and the load's report
//! line about its reads are the same with the read-ahead, without it, and after a back-out to
//! another circuit.

use super::{Run, drive_args, pulse};

const WALK: &str = "boot; select racebox; press cross; until page=race; \
                    select launch_race; press cross; until screen=picker; ";

/// A launch through Track Select and Ship Select with `between` run on Ship Select, then
/// 120 ticks of the race.
fn launch(tag: &str, track: &str, between: &str, env: &[(&str, &str)]) -> Run {
    let image = pulse().expect("checked by the caller");
    let script = format!(
        "{WALK}select {track}; press cross; until screen.id=ship-select; {between}\
         press cross; until stage=race within 4000; ticks 120; quit"
    );
    let mut env = env.to_vec();
    env.push(("RUST_LOG", "warn,oag=debug"));
    let run = drive_args(&image, tag, &script, None, &env, &["--seed", "7"]);
    assert!(run.output.status.success(), "{}", run.why_not_success());
    run
}

/// `(sim_tick, hash)` of every race state line.
fn race_hashes(run: &Run) -> Vec<(u64, String)> {
    run.states
        .iter()
        .filter(|state| state["stage"] == "race")
        .filter_map(|state| {
            Some((
                state["sim_tick"].as_u64()?,
                state["hash"].as_str()?.to_string(),
            ))
        })
        .collect()
}

/// The load's own line about its reads, which the read-ahead must not move.
fn memo_line(run: &Run) -> String {
    run.stderr()
        .lines()
        .find(|line| line.contains("archive reads: "))
        .unwrap_or_else(|| panic!("no memo line:\n{}", run.stderr()))
        .to_string()
}

/// What the load took from the read-ahead: `(entries, KiB)`, or `None` where it logged none.
fn taken(run: &Run) -> Option<(u32, u32)> {
    let line = run
        .stderr()
        .lines()
        .find(|line| line.contains("race read-ahead: the load took "))?
        .to_string();
    let rest = line.split("the load took ").nth(1)?;
    let (entries, rest) = rest.split_once(" entries (")?;
    let (kib, _) = rest.split_once(" KiB)")?;
    Some((entries.parse().ok()?, kib.parse().ok()?))
}

#[test]
#[ignore = "needs a disc image in data/images/"]
fn a_pause_on_ship_select_hands_the_circuit_to_the_load_and_changes_nothing_it_reads() {
    if pulse().is_none() {
        return;
    }
    let ahead = launch("read-ahead-dwell", "16_Track", "wait 1500; ", &[]);
    let without = launch(
        "read-ahead-off",
        "16_Track",
        "wait 1500; ",
        &[("OAG_NO_READ_AHEAD", "1")],
    );
    let (entries, kib) = taken(&ahead).unwrap_or_else(|| {
        panic!("the load took nothing:\n{}", ahead.stderr());
    });
    // The circuit's file and, with the team Ship Select opened on, the grid's eight hulls.
    assert!(entries >= 9 && kib >= 1024, "{entries} entries, {kib} KiB");
    assert!(
        !ahead.stderr().contains("(the launch came first)"),
        "{}",
        ahead.stderr()
    );
    assert_eq!(taken(&without), None, "{}", without.stderr());
    let hashes = race_hashes(&ahead);
    assert!(hashes.len() >= 100, "{} race ticks", hashes.len());
    assert_eq!(hashes, race_hashes(&without));
    assert_eq!(memo_line(&ahead), memo_line(&without));
}

#[test]
#[ignore = "needs a disc image in data/images/"]
fn backing_out_to_another_circuit_reads_that_circuit_and_nothing_of_the_first() {
    if pulse().is_none() {
        return;
    }
    let after_back_out = launch(
        "read-ahead-back-out",
        "03_Track",
        "wait 800; press circle; until screen=picker; select 16_Track; press cross; \
         until screen.id=ship-select; wait 800; ",
        &[],
    );
    let clean = launch("read-ahead-clean", "16_Track", "wait 800; ", &[]);
    let stderr = after_back_out.stderr();
    for track in ["03_Track", "16_Track"] {
        assert!(
            stderr.contains("race read-ahead: ") && stderr.contains(track),
            "no read-ahead of {track}:\n{stderr}"
        );
    }
    // Both runs raced 16_Track: what the load took is that circuit's bytes, not 03_Track's.
    assert!(
        taken(&clean).is_some_and(|(entries, _)| entries >= 1),
        "{}",
        clean.stderr()
    );
    assert_eq!(taken(&after_back_out), taken(&clean), "{stderr}");
    assert_eq!(race_hashes(&after_back_out), race_hashes(&clean));
    assert_eq!(memo_line(&after_back_out), memo_line(&clean));
}
