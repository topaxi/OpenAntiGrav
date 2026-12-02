//! A race launched from the menus says where its load went.

use super::{drive_with, pulse};

/// The player's path logs one line per stage on `race-load` and `race-build`, the main
/// thread's hand-off between them, and one summary table that a stage covers nearly all of;
/// at `trace`, one line per archive entry read.
#[test]
#[ignore = "needs a disc image in data/images/"]
fn a_menu_launched_race_logs_its_load_stages_and_one_summary() {
    let Some(image) = pulse() else {
        return;
    };
    let run = drive_with(
        &image,
        "load-trace",
        "boot; select racebox; press cross; until page=race; \
         set race.mode=speed_lap; select launch_race; press cross; \
         until screen=picker; select 03_Track; press cross; \
         until screen.id=ship-select; select Feisar; press cross; \
         until stage=race within 4000; ticks 2; quit",
        None,
        &[("RUST_LOG", "warn,oag=debug,oag_assets=trace")],
    );
    assert!(run.output.status.success(), "{}", run.why_not_success());
    let stderr = run.stderr();

    let stage_lines: Vec<&str> = stderr
        .lines()
        .filter(|line| line.contains("load stage: "))
        .collect();
    for thread in ["race-load", "race-build", "main"] {
        assert!(
            stage_lines
                .iter()
                .any(|line| line.contains(&format!(" on {thread}: "))),
            "no stage line from {thread}:\n{stderr}"
        );
    }
    for stage in ["track inputs", "scene: track drawable", "warm up"] {
        assert!(
            stage_lines.iter().any(|line| line.contains(stage)),
            "no `{stage}` stage:\n{stderr}"
        );
    }

    let header = stderr
        .lines()
        .find(|line| line.contains("race load (menus): "))
        .unwrap_or_else(|| panic!("no summary table:\n{stderr}"));
    let percent: f64 = header
        .rsplit_once('(')
        .and_then(|(_, tail)| tail.split_once(" %"))
        .and_then(|(percent, _)| percent.parse().ok())
        .unwrap_or_else(|| panic!("no share of the wall clock in `{header}`"));
    assert!(
        percent >= 80.0,
        "the stages explain {percent} % of the load:\n{stderr}"
    );
    assert!(
        stderr.contains("  unaccounted: "),
        "the table says nothing of the remainder:\n{stderr}"
    );

    // The wait a player sees, from the press to the first race frame, as one line a window-less
    // run can read.
    assert!(
        stderr.contains("race load: confirm to first race frame "),
        "no confirm-to-first-frame line:\n{stderr}"
    );

    assert!(
        stderr.contains("memo miss") && stderr.contains("source "),
        "no per-entry read at trace:\n{stderr}"
    );
}
