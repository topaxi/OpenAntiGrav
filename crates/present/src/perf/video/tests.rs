use super::*;

/// One test, because the slot and the flag are the process's.
#[test]
fn the_row_names_the_stream_on_screen_and_times_it_only_for_the_dev_overlay() {
    let stream = Arc::new(Stream::new(Some("h264"), (1280, 720)));
    assert!(!wanted(), "nothing is timed before a dev overlay was drawn");
    assert_eq!(row("libav"), "VIDEO libav");

    set_wanted(true);
    assert!(wanted());
    show(&stream);
    assert_eq!(row("libav"), "VIDEO libav h264 1280x720");
    for ms in [2, 4] {
        stream.record(Duration::from_millis(ms));
    }
    assert_eq!(row("libav"), "VIDEO libav h264 1280x720 3.0 MS");
    for _ in 0..WINDOW {
        stream.record(Duration::from_millis(5));
    }
    assert_eq!(stream.mean(), Some(Duration::from_millis(5)));

    show(&Arc::new(Stream::new(None, (480, 272))));
    assert_eq!(row("WebCodecs"), "VIDEO WebCodecs 480x272");
}
