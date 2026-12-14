use super::*;

fn note() {
    note_read("test read", format_args!("a file"));
}

#[test]
fn a_read_counts_only_on_a_frame_thread_that_is_drawing() {
    std::thread::spawn(|| {
        note();
        assert_eq!(reads(), 0, "unmarked");
        mark_frame_thread();
        note();
        assert_eq!(reads(), 0, "marked, not drawing: a boot read");
        frame_began();
        note();
        assert_eq!(reads(), 1);
    })
    .join()
    .unwrap();
}

#[test]
fn a_thread_the_frame_waits_for_carries_the_mark() {
    std::thread::spawn(|| {
        frame_began();
        let big = crate::on_big_stack("test-frame-mark", || {
            note();
            reads()
        })
        .unwrap();
        assert_eq!(big, 1);
        let mapped = crate::par_map(&[0], |_| {
            note();
            reads()
        });
        assert_eq!(mapped, vec![Ok(1)]);
        let mut task = crate::Task::spawn("test-frame-worker", || {
            note();
            reads()
        });
        assert_eq!(task.join(), Some(Ok(0)), "a worker nobody waits on");
    })
    .join()
    .unwrap();
}

#[test]
fn a_site_is_the_first_frame_outside_the_readers_and_names_the_session_that_led_there() {
    let backtrace = "   0: std::backtrace::Backtrace::force_capture
             at /rustc/abc/library/std/src/backtrace.rs:1:2
   1: oag_thread::frame::report::read
             at ./crates/thread/src/frame.rs:10:5
   2: oag_disc::image::DiscImage::read_entry
             at ./crates/disc/src/image.rs:20:5
   3: oag_game::preview::open_archives
             at ./crates/game/src/preview.rs:30:5
   4: oag_game::app::session::picker::open_picker
             at ./crates/game/src/app/session/picker.rs:40:9
";
    assert_eq!(
        super::report::site(backtrace),
        "crates/game/src/preview.rs:30, from crates/game/src/app/session/picker.rs:40"
    );
}
