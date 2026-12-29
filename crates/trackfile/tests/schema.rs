//! `schemas/v1/track.tosd` and the manifest reader must give the same verdict on
//! the shape of a manifest.
//!
//! One deliberate difference: a key the reader does not know is read and named as
//! unread (a file from a later revision of the same v1 schema), where the closed
//! schema refuses it. `an_unknown_key_is_the_one_place_they_differ` pins that.

use oag_trackfile::{Parts, fixture, from_parts, to_parts};

fn parts() -> Parts {
    to_parts(&fixture::oval(), "oval.glb").expect("the fixture is writable")
}

fn cases(m: &str) -> Vec<(&'static str, String, bool)> {
    let cut = |from: &str, to: &str| m.replace(from, to);
    let sent = |row: &str| {
        let channel = "test.oval/way";
        format!(
            "{m}\n[channels]\npublishes = [\"{channel}\"]\n\n[[channels.send]]\nchannel = \"{channel}\"\n{row}\n"
        )
    };
    let air = |value: &str| cut("[track]\n", &format!("[track]\nair_seconds = {value}\n"));
    vec![
        ("as written", m.to_owned(), true),
        (
            "another major",
            cut("/v1/track.tosd", "/v2/track.tosd"),
            false,
        ),
        ("another kind", cut("track.tosd", "pilot.tosd"), false),
        (
            "no header",
            m.split_once("[track]")
                .map(|(_, rest)| format!("[track]{rest}"))
                .unwrap(),
            false,
        ),
        (
            "old format keys",
            cut(
                "[track]\n",
                "[track]\nformat = \"oag-track\"\nversion = \"1.1\"\n",
            )
            .replace("[toml-schema]", "[unused]"),
            false,
        ),
        (
            "no counts table",
            m.split_once("[counts]").map(|(a, _)| a.to_owned()).unwrap(),
            false,
        ),
        (
            "count not an integer",
            cut("speedup_pads = 1", "speedup_pads = \"1\""),
            false,
        ),
        (
            "count negative",
            cut("speedup_pads = 1", "speedup_pads = -1"),
            false,
        ),
        (
            "empty id",
            cut("id = \"fixture-octagon\"", "id = \"\""),
            false,
        ),
        (
            "title not a string",
            cut("title = \"Fixture Octagon\"", "title = 4"),
            false,
        ),
        (
            "a trapped craft destroyed",
            cut("[track]\n", "[track]\ntrapped = \"destroyed\"\n"),
            true,
        ),
        (
            "a trapped craft put back",
            cut("[track]\n", "[track]\ntrapped = \"put_back\"\n"),
            true,
        ),
        (
            "a trapped craft eaten",
            cut("[track]\n", "[track]\ntrapped = \"eaten\"\n"),
            false,
        ),
        (
            "a lap the race sends",
            sent("on = \"leader_lap\"\nafter = 2\nevery = 3"),
            true,
        ),
        (
            "seconds and values",
            sent("on = \"go\"\nafter = 2.5\nvalues = [1, 2.5]"),
            true,
        ),
        (
            "a row that counts nothing",
            sent("on = \"lap\"\nafter = 2"),
            false,
        ),
        ("a row without a number", sent("on = \"go\""), false),
        ("a row before GO", sent("on = \"go\"\nafter = -1"), false),
        (
            "a value in words",
            sent("on = \"go\"\nafter = 1\nvalues = [\"left\"]"),
            false,
        ),
        ("six and a half seconds in the air", air("6.5"), true),
        ("whole seconds in the air", air("12"), true),
        ("no time in the air", air("0"), false),
        ("over a minute in the air", air("60.5"), false),
        ("a time in the air in words", air("\"8\""), false),
        (
            "junction pair of three",
            cut("prev = [", "prev = [0, "),
            false,
        ),
        (
            "a pad table with both keys",
            format!("{m}\n[pads.eliminator]\nweapon_sets = 12\nspeed = false\n"),
            true,
        ),
        (
            "a pad table with no key",
            format!("{m}\n[pads.tournament]\n"),
            true,
        ),
        (
            "a pad table for a mode there is not",
            format!("{m}\n[pads.elimination]\nspeed = false\n"),
            false,
        ),
        (
            "a pad set mask above 15",
            format!("{m}\n[pads.single_race]\nweapon_sets = 16\n"),
            false,
        ),
        (
            "a negative pad set mask",
            format!("{m}\n[pads.single_race]\nweapon_sets = -1\n"),
            false,
        ),
        (
            "a pad speed switch that is not a bool",
            format!("{m}\n[pads.single_race]\nspeed = 0\n"),
            false,
        ),
    ]
}

#[test]
fn the_schema_and_the_reader_agree_on_every_example() {
    let p = parts();
    for (what, text, accepted) in cases(&p.manifest) {
        let schema = oag_schema::validate::accepts("track", 1, &text);
        let reader = from_parts(&text, &p.glb);
        assert_eq!(schema.is_ok(), accepted, "schema, {what}: {schema:?}");
        assert_eq!(
            reader.is_ok(),
            accepted,
            "reader, {what}: {:?}",
            reader.err()
        );
    }
}

#[test]
fn an_unknown_key_is_the_one_place_they_differ() {
    let p = parts();
    let newer = p.manifest.replace("[spline]", "future_key = 3\n\n[spline]");
    assert!(oag_schema::validate::accepts("track", 1, &newer).is_err());
    let loaded = from_parts(&newer, &p.glb).expect("the reader tolerates it");
    assert!(loaded.unread.iter().any(|u| u.contains("future_key")));
}

#[test]
fn the_committed_fixture_is_valid_and_reads() {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures");
    let text = std::fs::read_to_string(format!("{dir}/oval.track.toml")).unwrap();
    oag_schema::validate::accepts("track", 1, &text).expect("schema");
    let glb = std::fs::read(format!("{dir}/oval.glb")).unwrap();
    from_parts(&text, &glb).expect("reader");
}

#[test]
fn what_the_blender_add_on_writes_is_valid_and_reads() {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures");
    for name in [
        "blender_loop",
        "blender_loop.reexport",
        "blender_pads",
        "blender_pads.reexport",
        "oval.reexport",
    ] {
        let text = std::fs::read_to_string(format!("{dir}/{name}.track.toml")).unwrap();
        oag_schema::validate::accepts("track", 1, &text)
            .unwrap_or_else(|e| panic!("{name}: {e:?}"));
        let glb = std::fs::read(format!("{dir}/{name}.glb")).unwrap();
        from_parts(&text, &glb).unwrap_or_else(|e| panic!("{name}: {e}"));
    }
}

/// The art section (ADR-0076): the two forms of a texture row are exclusive,
/// and the sun's keys are all required but `shadows`.
#[test]
fn the_schema_and_the_reader_agree_on_the_art_section() {
    let p = to_parts(&crate::art::with_art(crate::art::art()), "t.glb").expect("writable");
    let m = &p.manifest;
    let image = "[[art.texture]]\nimage = \"checker.png\"\n";
    assert!(m.contains(image), "{m}");
    let cut = |from: &str, to: &str| {
        assert!(m.contains(from), "{from:?} is not in\n{m}");
        m.replacen(from, to, 1)
    };
    // The host sky's line swapped for an own skybox table at the end.
    let own_sky = |table: &str| {
        let without: String = m
            .lines()
            .filter(|l| !l.starts_with("sky = "))
            .map(|l| format!("{l}\n"))
            .collect();
        assert_ne!(&without, m, "the fixture names a host sky");
        format!("{without}\n[art.skybox]\n{table}")
    };
    let cases = [
        ("as written", m.clone(), true),
        (
            "an own skybox: one picture over the gradient",
            own_sky(
                "faces = [-1, -1, 0, -1, -1, -1]\nzenith = [0.1, 0.2, 0.6]\nhorizon = [0.7, 0.8, 0.9]\n",
            ),
            true,
        ),
        (
            "an own skybox with five faces",
            own_sky("faces = [0, 0, 0, 0, 0]\n"),
            false,
        ),
        (
            "an own skybox whose colour is not three numbers",
            own_sky("zenith = [0.1, 0.2]\nhorizon = [0.7, 0.8, 0.9]\n"),
            false,
        ),
        (
            "a texture row with both forms",
            cut(
                image,
                "[[art.texture]]\nimage = \"checker.png\"\nhost = { entry = \"a\", name = \"b\" }\n",
            ),
            false,
        ),
        (
            "a texture row with neither",
            cut(image, "[[art.texture]]\n"),
            false,
        ),
        (
            "a sun with no shadows key (it casts)",
            cut("shadows = true\n", ""),
            true,
        ),
        (
            "a light row of an unknown kind",
            cut("kind = \"directional\"", "kind = \"point\""),
            false,
        ),
        (
            "an atlas index that is negative",
            cut("atlas = 1", "atlas = -1"),
            false,
        ),
        (
            "an art mesh count that is negative",
            cut("art_meshes = 2", "art_meshes = -2"),
            false,
        ),
    ];
    for (what, text, accepted) in cases {
        let schema = oag_schema::validate::accepts("track", 1, &text);
        let reader = from_parts(&text, &p.glb);
        assert_eq!(
            schema.is_ok(),
            accepted,
            "schema, {what}: {schema:?}\n{text}"
        );
        assert_eq!(
            reader.is_ok(),
            accepted,
            "reader, {what}: {:?}",
            reader.err()
        );
    }
}
