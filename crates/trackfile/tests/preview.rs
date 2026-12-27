//! `[preview]`: the pictures a track screen shows of a track.

use oag_trackfile::fixture::oval;
use oag_trackfile::{Error, from_parts, to_parts};

fn with(previews: &[&str]) -> oag_trackfile::Track {
    let mut track = oval();
    track.previews = previews.iter().map(ToString::to_string).collect();
    track
}

#[test]
fn preview_pictures_round_trip_and_the_schema_takes_them() {
    let pictures = ["art/one.png", "two.png"];
    let parts = to_parts(&with(&pictures), "t.glb").expect("writable");
    assert!(parts.manifest.contains("[preview]"), "{}", parts.manifest);
    let loaded = from_parts(&parts.manifest, &parts.glb).expect("reads");
    assert_eq!(loaded.track.previews, pictures);
    assert!(loaded.unread.is_empty(), "{:?}", loaded.unread);
    oag_schema::validate::accepts("track", 1, &parts.manifest).expect("the schema takes [preview]");
}

#[test]
fn a_track_without_the_table_writes_none() {
    let parts = to_parts(&oval(), "t.glb").expect("writable");
    assert!(!parts.manifest.contains("[preview]"));
    let loaded = from_parts(&parts.manifest, &parts.glb).expect("reads");
    assert!(loaded.track.previews.is_empty());
}

#[test]
fn a_picture_outside_the_tracks_folder_is_refused_by_name() {
    for name in ["../x.png", "/etc/x.png"] {
        let written = to_parts(&with(&[name]), "t.glb").unwrap_err().to_string();
        assert!(written.contains("preview.pictures"), "{written}");
        let parts = to_parts(&oval(), "t.glb").expect("writable");
        let hand = format!(
            "{}\n[preview]\npictures = [{name:?}]\n",
            parts.manifest.trim_end()
        );
        let read = from_parts(&hand, &parts.glb).unwrap_err();
        assert!(
            matches!(&read, Error::Manifest(why) if why.contains("preview.pictures")),
            "{read}"
        );
    }
}

#[test]
fn a_heading_reads_the_host_without_the_model() {
    let dir = oag_testdata::scratch::dir("preview-heading");
    let mut track = with(&[]);
    track.host = Some("wipeout-pulse".into());
    let parts = to_parts(&track, "t.glb").expect("writable");
    let file = dir.join("t.track.toml");
    std::fs::write(&file, parts.manifest).expect("written");
    let heading = oag_trackfile::read_heading(&file).expect("a heading without the glb");
    assert_eq!(heading.host.as_deref(), Some("wipeout-pulse"));
}
