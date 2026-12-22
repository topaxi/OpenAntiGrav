//! A 2048 campaign event's recording reproduces the race it was made from, on its own campaign
//! and on a downloadable one: watching it reaches its last tick instead of dropping to the pose
//! view (`docs/formats/replay-file.md`, "The header").

use super::{destroyed_race::vita, drive_in, drive_with};

/// From launch to the focused event's card, on the native campaign and on the HD one.
const NATIVE_CARD: &str = "until frontend=\"Boot Intro Movie\" within 600; press start; \
    until frontend=TitleScreen within 600; press cross; \
    until frontend=GameModeChoice within 600; ticks 60; press cross; \
    until frontend=newFEshell within 600; ticks 90; press cross; until event_card=0 within 600";
const HD_CARD: &str = "until frontend=\"Boot Intro Movie\" within 600; press start; \
    until frontend=TitleScreen within 600; press cross; \
    until frontend=GameModeChoice within 600; ticks 60; press right; ticks 5; press cross; \
    until frontend=newFEshell within 600; ticks 90; press cross; until event_card=0 within 600";

/// Fly 25 seconds of the event, then leave from the pause menu, which writes the recording.
const FLY_AND_LEAVE: &str = "press cross; until stage=race within 6000; ticks 1500; press start; \
    ticks 60; select pause_quit; press cross; ticks 60; press left; ticks 5; press cross; \
    ticks 60; until stage=frontend within 600";

const WATCH: &str = "until replay=playing within 4000; until replay=ended within 8000";

fn record_and_watch(tag: &str, card: &str) {
    let Some(image) = vita() else { return };
    let run = drive_with(&image, tag, &format!("{card}; {FLY_AND_LEAVE}"), None, &[]);
    assert!(run.output.status.success(), "{}", run.why_not_success());
    let recorded = std::fs::read_dir(run.profile.join("data/oag/replays/auto"))
        .expect("the race was recorded")
        .map(|entry| entry.expect("an entry").path())
        .max()
        .expect("a recording");
    let watched = drive_in(
        run.profile,
        "state-watched.jsonl",
        &image,
        WATCH,
        None,
        &[],
        &["--replay-png", recorded.to_str().expect("a path")],
        &["--no-audio", "--no-effects", "--no-intro"],
        false,
    );
    assert!(
        watched.output.status.success(),
        "{}",
        watched.why_not_success()
    );
}

#[test]
#[ignore = "needs the extracted 2048 package"]
fn a_2048_campaign_events_recording_reproduces_the_race() {
    record_and_watch("campaign-replay-2048", NATIVE_CARD);
}

#[test]
#[ignore = "needs the extracted 2048 package"]
fn an_hd_campaign_events_recording_on_2048_reproduces_the_race() {
    record_and_watch("campaign-replay-hd", HD_CARD);
}
