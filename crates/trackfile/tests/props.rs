//! Author-defined properties and trigger volumes (`oag_trackfile::props`): a track
//! carrying them on its pads, on a trigger, on a spline path and on itself writes and
//! reads back equal,
//! and what a mod could not read (a string, two names hashing alike, a list that does
//! not match its pads) is refused by name.

use oag_trackfile::props::{Props, Trigger};
use oag_trackfile::sends::{On, Send};
use oag_trackfile::{Error, Track, fixture, from_parts, to_parts};

fn props(pairs: &[(&str, f32)]) -> Props {
    pairs.iter().map(|(k, v)| ((*k).to_string(), *v)).collect()
}

/// The fixture with a second speed pad, properties on both, on the weapon pad, on
/// one trigger, on its spline path and on the track. 0.1 is not dyadic: a decimal detour would move it.
fn with_props() -> Track {
    let mut track = fixture::oval();
    let mut second = track.speedup_pads[0];
    second.to_world[12] += 40.0;
    track.speedup_pads.push(second);
    track.speedup_pad_props = vec![
        props(&[("boost", 1.5), ("lit", 1.0)]),
        props(&[("boost", 0.1)]),
    ];
    track.weapon_pad_props = vec![Props::new()];
    track.props = props(&[("laps", 3.0), ("gravity", 0.1)]);
    track.path_props = vec![props(&[("pit", 1.0), ("limit", 0.1)]); track.ai.paths.len()];
    track.triggers = vec![Trigger {
        name: "tunnel".into(),
        to_world: second.to_world,
        min: [-20.0, -2.0, -5.0],
        max: [20.0, 12.0, 5.0],
        props: props(&[("dark", 0.1), ("gate", 2.0)]),
        emits: Some("test.gate/passed".into()),
    }];
    track.channels = vec!["test.gate/passed".into()];
    track
}

#[test]
fn props_on_two_pads_a_trigger_a_path_and_the_track_round_trip_exactly() {
    let track = with_props();
    let parts = to_parts(&track, "t.glb").expect("writable");
    assert!(parts.manifest.contains("[props]"), "{}", parts.manifest);
    assert!(
        parts.manifest.contains("triggers = 1"),
        "{}",
        parts.manifest
    );
    let loaded = from_parts(&parts.manifest, &parts.glb).expect("reads");
    assert!(loaded.unread.is_empty(), "{:?}", loaded.unread);
    assert_eq!(loaded.track, track);
    assert_eq!(
        loaded.track.speedup_pad_props[1]["boost"].to_bits(),
        0.1_f32.to_bits()
    );
    oag_schema::validate::accepts("track", 1, &parts.manifest).expect("the schema takes [props]");
    // A second write of what was read is byte-identical.
    assert_eq!(to_parts(&loaded.track, "t.glb").unwrap(), parts);
}

#[test]
fn a_track_without_props_writes_none_of_their_keys() {
    let parts = to_parts(&fixture::oval(), "t.glb").unwrap();
    assert!(!parts.manifest.contains("props"), "{}", parts.manifest);
    assert!(!parts.manifest.contains("triggers"), "{}", parts.manifest);
    let json = String::from_utf8_lossy(&parts.glb);
    assert!(!json.contains("oag_props") && !json.contains("oag/triggers"));
}

#[test]
fn a_bool_reads_as_one_or_zero_and_a_string_is_refused_by_name() {
    let parts = to_parts(&with_props(), "t.glb").unwrap();
    let as_bool = parts.manifest.replace("laps = 3.0", "laps = true");
    let loaded = from_parts(&as_bool, &parts.glb).expect("a bool reads");
    assert_eq!(loaded.track.props["laps"], 1.0);
    let as_text = parts.manifest.replace("laps = 3.0", "laps = \"three\"");
    let err = from_parts(&as_text, &parts.glb).unwrap_err();
    assert!(
        matches!(&err, Error::Props { why, .. } if why.contains("\"laps\" is a string")),
        "{err}"
    );
    assert!(oag_schema::validate::accepts("track", 1, &as_text).is_err());
}

#[test]
fn what_a_mod_could_not_read_is_refused_naming_it() {
    assert_eq!(
        oag_ext_abi::track::prop_key("costarring"),
        oag_ext_abi::track::prop_key("liquid")
    );
    let mut clash = with_props();
    clash.triggers[0].props = props(&[("costarring", 1.0), ("liquid", 2.0)]);
    let err = to_parts(&clash, "t.glb").unwrap_err();
    assert!(
        matches!(&err, Error::Props { what, why } if what.contains("tunnel") && why.contains("\"costarring\" and \"liquid\"")),
        "{err}"
    );
    let mut short = with_props();
    short.speedup_pad_props.pop();
    assert!(matches!(
        to_parts(&short, "t.glb"),
        Err(Error::Props { .. })
    ));
    let mut paths = with_props();
    paths.path_props.push(Props::new());
    let err = to_parts(&paths, "t.glb").unwrap_err();
    assert!(
        matches!(&err, Error::Props { what, .. } if what == "spline paths"),
        "{err}"
    );
    let mut empty = with_props();
    empty.props.insert(String::new(), 1.0);
    assert!(matches!(
        to_parts(&empty, "t.glb"),
        Err(Error::Props { .. })
    ));
    let mut crowded = with_props();
    crowded.triggers = vec![crowded.triggers[0].clone(); oag_ext_abi::track::MAX_TRIGGERS + 1];
    let err = to_parts(&crowded, "t.glb").unwrap_err();
    assert!(
        matches!(&err, Error::Props { why, .. } if why.contains("65 triggers")),
        "{err}"
    );
}

#[test]
fn a_trigger_names_the_channel_it_sends_and_the_track_publishes_it() {
    let track = with_props();
    let parts = to_parts(&track, "t.glb").expect("writable");
    assert!(
        parts.manifest.contains("[channels]") && parts.manifest.contains("test.gate/passed"),
        "{}",
        parts.manifest
    );
    let loaded = from_parts(&parts.manifest, &parts.glb).expect("reads");
    assert_eq!(
        loaded.track.triggers[0].emits.as_deref(),
        Some("test.gate/passed")
    );
    assert_eq!(loaded.track.channels, ["test.gate/passed"]);
    oag_schema::validate::accepts("track", 1, &parts.manifest)
        .expect("the schema takes [channels]");
}

#[test]
fn an_emit_the_track_does_not_publish_or_a_malformed_channel_is_refused_by_name() {
    let mut track = with_props();
    track.channels.clear();
    let error = to_parts(&track, "t.glb").unwrap_err().to_string();
    assert!(
        error.contains("test.gate/passed") && error.contains("publishes"),
        "{error}"
    );
    let mut track = with_props();
    track.triggers[0].emits = Some("passed".into());
    track.channels = vec!["passed".into()];
    let error = to_parts(&track, "t.glb").unwrap_err().to_string();
    assert!(
        error.contains("\"passed\"") && error.contains("<mod id>/<name>"),
        "{error}"
    );
}

fn send(on: On, after: f32, every: Option<f32>, values: &[f32]) -> Send {
    Send {
        channel: "test.gate/passed".into(),
        on,
        after,
        every,
        values: values.to_vec(),
    }
}

#[test]
fn what_the_track_sends_by_itself_reads_back_equal() {
    let mut track = with_props();
    track.sends = vec![
        send(On::LeaderLap, 2.0, Some(3.0), &[]),
        send(On::CraftLap, 1.0, None, &[1.0, 2.0, 0.1]),
        send(On::Go, 0.1, Some(7.5), &[-3.0]),
        send(On::Go, 0.0, None, &[]),
    ];
    let parts = to_parts(&track, "t.glb").expect("writable");
    let loaded = from_parts(&parts.manifest, &parts.glb).expect("reads");
    assert!(loaded.unread.is_empty(), "{:?}", loaded.unread);
    assert_eq!(loaded.track, track);
    oag_schema::validate::accepts("track", 1, &parts.manifest).expect("the schema takes it");
    assert_eq!(to_parts(&loaded.track, "t.glb").unwrap(), parts);

    // A person writes whole numbers, and a key of a later revision is named.
    let table = "[[channels.send]]\nchannel = \"test.gate/passed\"\non = \"go\"\nafter = 2\n";
    track.sends.clear();
    let plain = to_parts(&track, "t.glb").expect("writable");
    assert!(!plain.manifest.contains("send"), "{}", plain.manifest);
    let manifest = format!(
        "{}\n{table}values = [1, 2]\nsoftly = 1\n\n[[channels.sends]]\n",
        plain.manifest
    );
    let loaded = from_parts(&manifest, &plain.glb).expect("reads");
    assert_eq!(loaded.track.sends, [send(On::Go, 2.0, None, &[1.0, 2.0])]);
    assert_eq!(
        loaded.unread,
        [
            "manifest key channels.sends",
            "manifest key channels.send.softly"
        ]
    );
}

#[test]
fn a_row_no_race_could_follow_is_refused_with_what_to_change() {
    let refused = |sends: Vec<Send>, says: &str| {
        let mut track = with_props();
        track.sends = sends;
        let error = to_parts(&track, "t.glb").unwrap_err().to_string();
        assert!(error.contains(says), "{error}");
    };
    let mut elsewhere = send(On::Go, 1.0, None, &[]);
    elsewhere.channel = "test.gate/other".into();
    refused(
        vec![send(On::Go, 1.0, None, &[]), elsewhere],
        "row 2 (test.gate/other): the channel is not in [channels] publishes",
    );
    for (on, after, every, says) in [
        (On::LeaderLap, 0.0, None, "after is 0: write 1 to 999 laps"),
        (
            On::CraftLap,
            1.5,
            None,
            "after is 1.5: write 1 to 999 laps, a whole number",
        ),
        (
            On::LeaderLap,
            1.0,
            Some(0.0),
            "every is 0: write 1 to 999 laps",
        ),
        (On::Go, -1.0, None, "after is -1: write 0 to 3600 seconds"),
        (
            On::Go,
            0.0,
            Some(0.5),
            "every is 0.5: write 1 to 3600 seconds",
        ),
        (On::Go, f32::NAN, None, "after is NaN"),
        (On::Go, 3601.0, None, "after is 3601"),
    ] {
        refused(vec![send(on, after, every, &[])], says);
    }
    refused(vec![send(On::Go, 0.0, None, &[f32::INFINITY])], "finite");
    refused(vec![send(On::Go, 0.0, None, &[1.0; 17])], "16 is the most");
    refused(vec![send(On::Go, 0.0, None, &[]); 17], "16 is the most");
}
