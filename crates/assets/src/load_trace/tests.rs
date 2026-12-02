use super::*;

fn stage(name: &'static str, thread: &str, depth: usize, start: u64, took: u64) -> Done {
    Done {
        name,
        thread: thread.to_string(),
        depth,
        concurrent: false,
        start: Duration::from_millis(start),
        took: Duration::from_millis(took),
        reads: Reads::default(),
    }
}

#[test]
fn nested_stages_and_overlapping_threads_are_counted_once() {
    let mut music = stage("music", "race-music", 0, 0, 200);
    music.concurrent = true;
    let stages = [
        stage("a", "race-load", 0, 0, 100),
        stage("a inner", "race-load", 1, 10, 40),
        stage("b", "race-build", 0, 80, 70),
        music,
    ];
    let summary = Summary::of("load", &stages, Duration::from_millis(200));
    assert_eq!(summary.accounted, Duration::from_millis(150));
    assert_eq!(summary.unaccounted(), Duration::from_millis(50));
    assert!((summary.accounted_percent() - 75.0).abs() < 1e-9);
}

#[test]
fn a_gap_between_stages_is_the_unaccounted_remainder() {
    let stages = [
        stage("a", "race-load", 0, 10, 30),
        stage("b", "race-build", 0, 60, 20),
    ];
    let summary = Summary::of("load", &stages, Duration::from_millis(100));
    assert_eq!(summary.accounted, Duration::from_millis(50));
    let table = summary.table();
    assert!(
        table.starts_with("load: 100.0 wall, 50.0 in stages (50.0 %)"),
        "{table}"
    );
    assert!(table.ends_with("unaccounted: 50.0"), "{table}");
}

#[test]
fn a_stage_running_past_the_wall_clock_is_cut_at_it() {
    let stages = [stage("late", "race-build", 0, 90, 500)];
    let summary = Summary::of("load", &stages, Duration::from_millis(100));
    assert_eq!(summary.accounted, Duration::from_millis(10));
}

#[test]
fn the_table_lists_nested_stages_indented_and_concurrent_ones_apart() {
    let mut music = stage("music", "race-music", 0, 5, 20);
    music.concurrent = true;
    let stages = [
        stage("outer", "race-load", 0, 0, 50),
        stage("inner", "race-load", 1, 5, 10),
        music,
    ];
    let table = Summary::of("load", &stages, Duration::from_millis(50)).table();
    let at = |needle: &str| {
        table
            .find(needle)
            .unwrap_or_else(|| panic!("{needle} in\n{table}"))
    };
    assert!(table.contains("  outer"), "{table}");
    assert!(table.contains("    inner"), "{table}");
    assert!(at("outer") < at("inner"));
    assert!(at("inner") < at("concurrent with the load"));
    assert!(at("concurrent with the load") < at("music"));
}

#[test]
fn phases_and_spans_nest_per_thread_and_carry_their_reads() {
    begin_if("test load", true);
    let shared = CURRENT.lock().unwrap().clone().expect("the trace opened");
    {
        let _scope = join();
        phase("first");
        {
            let _outer = span("outer");
            note_source_read(4096, Duration::from_millis(3));
            note_inflated(10_000);
            let _inner = span("inner");
        }
        phase("second");
    }
    let done = shared.done.lock().unwrap().clone();
    let shape: Vec<_> = done.iter().map(|d| (d.name, d.depth)).collect();
    assert_eq!(
        shape,
        [("inner", 2), ("outer", 1), ("first", 0), ("second", 0)]
    );
    let first = &done[2];
    assert_eq!(first.reads.count, 1);
    assert_eq!(first.reads.stored, 4096);
    assert_eq!(first.reads.inflated, 10_000);
    assert_eq!(done[0].reads, Reads::default(), "inner read nothing");
    finish();
    assert!(!is_open());
}

#[test]
fn nothing_is_recorded_without_a_trace_or_a_joined_thread() {
    begin_if("off", false);
    assert!(!is_open());
    let _scope = join();
    phase("nothing");
    drop(span("nothing"));
    end_phase();
    finish();
}

#[test]
fn an_archive_read_is_noted_in_the_threads_totals() {
    let dir = crate::testing::temp_dir("load-trace-reads");
    let spec = crate::testing::write_wad(
        dir.path(),
        "Data.wad",
        &[("first", b"0123456789"), ("second", b"abc")],
    );
    let mut archive = crate::Archive::open(&spec).expect("the archive opens");
    let before = reads();
    let blob = archive.read_name("first").expect("the entry reads");
    let after = reads().since(before);
    assert_eq!(blob, b"0123456789");
    assert_eq!(after.count, 1);
    assert_eq!(after.stored, 10);
}
