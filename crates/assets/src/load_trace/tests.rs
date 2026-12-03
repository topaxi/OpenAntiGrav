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

/// Every `debug` record of the process, for what [`finish`] prints. Nextest gives each test a
/// process of its own.
struct Captured(Mutex<Vec<String>>);

impl log::Log for Captured {
    fn enabled(&self, _: &log::Metadata<'_>) -> bool {
        true
    }

    fn log(&self, record: &log::Record<'_>) {
        self.0.lock().unwrap().push(record.args().to_string());
    }

    fn flush(&self) {}
}

static CAPTURED: Captured = Captured(Mutex::new(Vec::new()));

#[test]
fn a_handed_off_thread_that_starts_after_the_finish_is_still_in_the_table() {
    log::set_logger(&CAPTURED).expect("this test's own process");
    log::set_max_level(log::LevelFilter::Debug);
    let tables = || -> Vec<String> {
        let lines = CAPTURED.0.lock().unwrap();
        lines
            .iter()
            .filter(|line| line.starts_with("late load: "))
            .cloned()
            .collect()
    };
    begin_if("late load", true);
    let handoff = handoff();
    finish();
    assert!(!is_open());
    assert_eq!(tables(), Vec::<String>::new(), "the table waits");
    std::thread::Builder::new()
        .name("late-worker".to_string())
        .spawn(move || {
            let _trace = handoff.join();
            drop(span("late stage"));
        })
        .unwrap()
        .join()
        .unwrap();
    let tables = tables();
    assert_eq!(tables.len(), 1, "{tables:?}");
    let table = &tables[0];
    let apart = table
        .find("concurrent with the load")
        .expect("listed apart");
    let row = table.find("late stage").expect("the late stage's row");
    assert!(apart < row && table.contains("late-worker"), "{table}");
}

mod live_view {
    use std::sync::mpsc;

    use super::*;

    fn mine(thread: &str) -> Vec<live::Row> {
        live::rows()
            .into_iter()
            .filter(|row| row.thread == thread)
            .collect()
    }

    fn on_thread<T: Send + 'static>(name: &str, work: impl FnOnce() -> T + Send + 'static) -> T {
        std::thread::Builder::new()
            .name(name.to_string())
            .spawn(work)
            .unwrap()
            .join()
            .unwrap()
    }

    #[test]
    fn the_innermost_open_stage_is_the_row_and_it_goes_when_the_work_ends() {
        on_thread("live-nest", || {
            live::set(true);
            assert!(live::rows().is_empty(), "nothing attached yet");
            let scope = join();
            assert!(mine("live-nest").is_empty(), "joined, no stage open");
            phase("outer");
            assert_eq!(mine("live-nest")[0].stage, "outer");
            let inner = span("inner");
            assert_eq!(mine("live-nest").len(), 1, "one row per thread");
            assert_eq!(mine("live-nest")[0].stage, "inner");
            drop(inner);
            assert_eq!(mine("live-nest")[0].stage, "outer");
            phase("next");
            assert_eq!(mine("live-nest")[0].stage, "next");
            end_phase();
            assert!(mine("live-nest").is_empty());
            assert_eq!(live::attached(), 1);
            drop(scope);
            assert!(live::rows().is_empty());
            assert_eq!(live::attached(), 0, "the thread's slot is released");
        });
    }

    #[test]
    fn each_thread_has_its_own_row_and_loses_it_alone() {
        live::set(true);
        let (opened, opened_rx) = mpsc::channel();
        let (release, release_rx) = mpsc::channel::<()>();
        let worker = std::thread::Builder::new()
            .name("live-worker".to_string())
            .spawn(move || {
                let _scope = join();
                phase("reading");
                opened.send(()).unwrap();
                release_rx.recv().unwrap();
            })
            .unwrap();
        opened_rx.recv().unwrap();
        on_thread("live-other", || {
            let _scope = join_concurrent();
            phase("music");
        });
        let rows = live::rows();
        let stages: Vec<_> = rows
            .iter()
            .map(|row| (row.thread.as_str(), row.stage))
            .collect();
        assert_eq!(stages, [("live-worker", "reading")]);
        release.send(()).unwrap();
        worker.join().unwrap();
        assert!(live::rows().is_empty());
    }

    #[test]
    fn bytes_read_count_from_the_stage_that_is_open() {
        on_thread("live-bytes", || {
            live::set(true);
            let _scope = join();
            note_source_read(7, Duration::ZERO);
            phase("first");
            note_source_read(100, Duration::ZERO);
            note_source_read(24, Duration::ZERO);
            assert_eq!(mine("live-bytes")[0].stored, 124);
            let nested = span("nested");
            assert_eq!(mine("live-bytes")[0].stored, 0);
            note_source_read(5, Duration::ZERO);
            assert_eq!(mine("live-bytes")[0].stored, 5);
            drop(nested);
            assert_eq!(mine("live-bytes")[0].stored, 129);
        });
    }

    #[test]
    fn with_the_view_off_a_thread_is_never_shown_and_no_trace_is_needed() {
        on_thread("live-off", || {
            live::set(false);
            let _scope = join();
            phase("quiet");
            live::set(true);
            assert!(mine("live-off").is_empty());
            live::set(false);
            assert!(live::rows().is_empty());
        });
    }

    #[test]
    fn a_second_join_on_an_attached_thread_leaves_the_first_alone() {
        on_thread("live-twice", || {
            live::set(true);
            let outer = join();
            phase("outer");
            drop(join());
            assert_eq!(mine("live-twice")[0].stage, "outer");
            drop(outer);
            assert!(mine("live-twice").is_empty());
        });
    }

    #[test]
    fn a_trace_still_records_what_it_always_did_beside_the_view() {
        on_thread("live-trace", || {
            live::set(true);
            begin_if("trace", true);
            let scope = join();
            phase("recorded");
            assert_eq!(mine("live-trace")[0].stage, "recorded");
            end_phase();
            drop(scope);
            let shared = CURRENT.lock().unwrap().take().unwrap();
            let done = shared.done.lock().unwrap();
            assert_eq!(done.len(), 1);
            assert_eq!(done[0].name, "recorded");
        });
    }
}
