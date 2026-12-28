use std::io::Write;
use std::path::{Path, PathBuf};

use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

use super::*;

const MANIFEST_TEXT: &str = r#"
toml-schema = { location = "https://openantigrav.pages.dev/mods/schemas/v1/mod.tosd", version = "1.0.0" }

[mod]
id = "test.example"
name = "Example"
version = "1.2.3"
authors = ["A. Modder"]
license = "CC-BY-4.0"
description = "A mod for the tests."
"#;

fn scratch(name: &str) -> oag_testdata::scratch::TempDir {
    oag_testdata::scratch::dir(&format!("mod-{name}"))
}

fn folder(dir: &Path, manifest: &str) {
    std::fs::write(dir.join(MANIFEST), manifest).unwrap();
    std::fs::create_dir_all(dir.join("strings")).unwrap();
    std::fs::write(dir.join("menu.toml"), "# rows\n".repeat(200)).unwrap();
    std::fs::write(dir.join("strings/english.toml"), "[strings]\n").unwrap();
    std::fs::write(dir.join("icon.png"), [0x89, b'P', b'N', b'G']).unwrap();
}

fn zip_with(path: &Path, method: CompressionMethod, wrapper: &str) {
    let mut writer = ZipWriter::new(std::fs::File::create(path).unwrap());
    let options = SimpleFileOptions::default().compression_method(method);
    for (name, bytes) in [
        (MANIFEST, MANIFEST_TEXT.as_bytes().to_vec()),
        ("menu.toml", "# rows\n".repeat(200).into_bytes()),
    ] {
        writer
            .start_file(format!("{wrapper}{name}"), options)
            .unwrap();
        writer.write_all(&bytes).unwrap();
    }
    writer.finish().unwrap();
}

#[test]
fn a_folder_a_deflate_zip_a_stored_zip_and_a_zstd_oagmod_all_read_the_same_mod() {
    let dir = scratch("four");
    let folder_mod = dir.join("folder");
    std::fs::create_dir_all(&folder_mod).unwrap();
    folder(&folder_mod, MANIFEST_TEXT);
    zip_with(&dir.join("deflate.zip"), CompressionMethod::Deflated, "");
    zip_with(&dir.join("stored.zip"), CompressionMethod::Stored, "");
    pack::pack(&folder_mod, &dir.join("zstd.oagmod")).unwrap();

    let want = "# rows\n".repeat(200);
    for (path, origin) in [
        (folder_mod.clone(), Origin::Folder),
        (dir.join("deflate.zip"), Origin::Zip),
        (dir.join("stored.zip"), Origin::Zip),
        (dir.join("zstd.oagmod"), Origin::OagMod),
    ] {
        let module = Mod::open(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        assert_eq!(module.manifest.id, "test.example", "{}", path.display());
        assert_eq!(module.origin(), origin);
        assert_eq!(module.menu().unwrap().as_deref(), Some(want.as_str()));
        assert_eq!(module.read("nothing.toml").unwrap(), None);
    }
}

#[test]
fn pack_writes_zstd_for_text_and_stores_what_is_already_compressed() {
    let dir = scratch("pack");
    let source = dir.join("m");
    std::fs::create_dir_all(&source).unwrap();
    folder(&source, MANIFEST_TEXT);
    let out = dir.join("m.oagmod");
    let packed = pack::pack(&source, &out).unwrap();
    assert_eq!(packed.stored, 1, "icon.png");
    assert_eq!(packed.zstd, 3, "manifest, menu, strings");
    assert!(packed.bytes_out < packed.bytes_in + 600);

    let mut zip = zip::ZipArchive::new(std::fs::File::open(&out).unwrap()).unwrap();
    let method = |zip: &mut zip::ZipArchive<std::fs::File>, name: &str| {
        zip.by_name(name).unwrap().compression()
    };
    assert_eq!(method(&mut zip, "menu.toml"), CompressionMethod::Zstd);
    assert_eq!(method(&mut zip, "icon.png"), CompressionMethod::Stored);
    assert_eq!(zip.by_index(0).unwrap().name().unwrap(), MANIFEST);
}

#[test]
fn a_zip_of_the_folder_itself_reads_with_its_wrapping_directory_stripped() {
    let dir = scratch("wrapped");
    zip_with(
        &dir.join("wrapped.zip"),
        CompressionMethod::Deflated,
        "mymod/",
    );
    let module = Mod::open(&dir.join("wrapped.zip")).unwrap();
    assert_eq!(module.manifest.id, "test.example");
    assert!(module.names().contains(&"menu.toml".to_string()));
}

#[test]
fn a_finder_zip_with_its_extras_still_reads_with_the_wrapping_directory_stripped() {
    let dir = scratch("wrapped-extras");
    let path = dir.join("m.zip");
    let mut writer = ZipWriter::new(std::fs::File::create(&path).unwrap());
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    for (name, bytes) in [
        ("mymod/", Vec::new()),
        (MANIFEST_PATH_IN_WRAPPER, MANIFEST_TEXT.as_bytes().to_vec()),
        ("mymod/menu.toml", b"# rows\n".to_vec()),
        ("__MACOSX/mymod/._menu.toml", b"x".to_vec()),
        ("mymod/.DS_Store", b"x".to_vec()),
    ] {
        writer.start_file(name, options).unwrap();
        writer.write_all(&bytes).unwrap();
    }
    writer.finish().unwrap();
    let module = Mod::open(&path).unwrap();
    assert_eq!(module.manifest.id, "test.example");
    assert!(module.names().contains(&"menu.toml".to_string()));
}

const MANIFEST_PATH_IN_WRAPPER: &str = "mymod/oag-mod.toml";

#[test]
fn a_path_out_of_the_mod_is_refused() {
    let dir = scratch("escape");
    folder(&dir, MANIFEST_TEXT);
    let module = Mod::open(&dir).unwrap();
    for name in ["../x", "/etc/passwd", "a/../../b", "c:/x"] {
        assert!(
            matches!(module.read(name), Err(Error::BadName { .. })),
            "{name}"
        );
    }
}

#[test]
fn no_license_loads_and_is_marked_and_the_other_checks_refuse_by_key() {
    let none = MANIFEST_TEXT.replace("license = \"CC-BY-4.0\"\n", "");
    let parsed = Manifest::parse(&none, &|_| false).unwrap();
    assert_eq!(parsed.license, License::None);
    assert_eq!(parsed.license.report(), "no license stated");

    let both = MANIFEST_TEXT.replace(
        "license = \"CC-BY-4.0\"",
        "license = \"MIT\"\nlicense-file = \"LICENSE\"",
    );
    for (text, key) in [
        (both.as_str(), "license"),
        (&MANIFEST_TEXT.replace("1.2.3", "one"), "version"),
        (&MANIFEST_TEXT.replace("test.example", "Test Example"), "id"),
        (&MANIFEST_TEXT.replace("CC-BY-4.0", "MIT OR"), "license"),
        (&MANIFEST_TEXT.replace("[\"A. Modder\"]", "[]"), "authors"),
    ] {
        let error = Manifest::parse(text, &|_| true).unwrap_err().to_string();
        assert!(error.contains(key), "{key}: {error}");
    }
    let missing = MANIFEST_TEXT.replace("license = \"CC-BY-4.0\"", "license-file = \"LICENSE\"");
    assert!(Manifest::parse(&missing, &|_| false).is_err());
    assert!(Manifest::parse(&missing, &|n| n == "LICENSE").is_ok());
}

#[test]
fn a_manifest_without_the_schema_header_or_with_an_unknown_key_is_refused() {
    let headerless = MANIFEST_TEXT.lines().skip(2).collect::<Vec<_>>().join("\n");
    assert!(Manifest::parse(&headerless, &|_| true).is_err());
    let extra = MANIFEST_TEXT.replace("[mod]", "[mod]\nsurprise = 1");
    assert!(Manifest::parse(&extra, &|_| true).is_err());
}

#[test]
fn a_search_finds_each_kind_skips_a_broken_one_and_names_a_duplicate() {
    let dir = scratch("search");
    let folder_mod = dir.join("one");
    std::fs::create_dir_all(&folder_mod).unwrap();
    folder(&folder_mod, MANIFEST_TEXT);
    zip_with(&dir.join("two.zip"), CompressionMethod::Deflated, "");
    std::fs::write(dir.join("broken.oagmod"), b"not a zip").unwrap();
    std::fs::create_dir_all(dir.join("plain-folder")).unwrap();

    let loaded = load(&[dir.to_path_buf()], &semver::Version::new(0, 1, 0));
    assert_eq!(loaded.mods.len(), 1, "{:?}", loaded.failed);
    assert_eq!(loaded.failed.len(), 2, "{:?}", loaded.failed);
    assert!(
        loaded
            .failed
            .iter()
            .any(|p| p.reason.contains("broken.oagmod") && p.id.is_none())
    );
    assert!(
        loaded
            .failed
            .iter()
            .any(|p| p.reason.contains("already loaded") && p.id.as_deref().is_some())
    );
}

#[test]
fn the_built_in_extras_open_and_carry_the_projects_own_license() {
    let extras = extras::builtin().unwrap();
    assert_eq!(extras.manifest.id, extras::ID);
    assert_eq!(extras.origin(), Origin::Builtin);
    assert_eq!(
        extras.manifest.license,
        License::Spdx(env!("CARGO_PKG_LICENSE").to_string()),
        "the workspace's own licence, so the two cannot drift"
    );
    assert!(extras.menu().unwrap().is_some());
}

#[test]
fn an_extension_table_names_its_rules_module_and_opens_nothing() {
    let text = format!(
        "{MANIFEST_TEXT}\n[extension]\nsimulation = true\napi = 1\nstate_bytes = 64\n\n[extension.rules]\nmodule = \"ext/curse.wasm\"\n"
    );
    let manifest = Manifest::parse(&text, &|path| path == "ext/curse.wasm").unwrap();
    assert_eq!(
        manifest.extension,
        Some(Extension {
            simulation: true,
            api: 1,
            memory_pages: 16,
            state_bytes: 64,
            drives_ai_pickup: false,
            rules: Some(Rules {
                module: "ext/curse.wasm".to_string()
            }),
            track: None,
        })
    );
    assert_eq!(
        Manifest::parse(MANIFEST_TEXT, &|_| false)
            .unwrap()
            .extension,
        None
    );
}

#[test]
fn a_rules_module_without_simulation_or_missing_is_refused_by_name() {
    let unsaid =
        format!("{MANIFEST_TEXT}\n[extension]\napi = 1\n[extension.rules]\nmodule = \"a.wasm\"\n");
    let error = Manifest::parse(&unsaid, &|_| true).unwrap_err().to_string();
    assert!(error.contains("simulation = true"), "{error}");
    let missing = format!(
        "{MANIFEST_TEXT}\n[extension]\nsimulation = true\napi = 1\n[extension.rules]\nmodule = \"a.wasm\"\n"
    );
    let error = Manifest::parse(&missing, &|_| false)
        .unwrap_err()
        .to_string();
    assert!(error.contains("not in the mod"), "{error}");
}

#[test]
fn a_track_module_names_its_module_and_its_track_file() {
    let text = format!(
        "{MANIFEST_TEXT}\n[extension]\nsimulation = true\napi = 1\nstate_bytes = 3\n\n[extension.track]\nmodule = \"ext/rain.wasm\"\ntrack = \"tracks/a.track.toml\"\n"
    );
    let all = |path: &str| matches!(path, "ext/rain.wasm" | "tracks/a.track.toml");
    let extension = Manifest::parse(&text, &all).unwrap().extension.unwrap();
    assert_eq!(extension.rules, None);
    assert_eq!(
        extension.track,
        Some(Track {
            module: "ext/rain.wasm".to_string(),
            track: "tracks/a.track.toml".to_string(),
        })
    );
    let no_track_file = |path: &str| path == "ext/rain.wasm";
    let error = Manifest::parse(&text, &no_track_file)
        .unwrap_err()
        .to_string();
    assert!(error.contains("extension.track.track"), "{error}");
    let unsaid = text.replace("simulation = true\n", "");
    let error = Manifest::parse(&unsaid, &all).unwrap_err().to_string();
    assert!(error.contains("simulation = true"), "{error}");
}

#[test]
fn only_a_track_module_may_say_it_changes_the_picture_alone_and_it_has_no_pickup() {
    let picture = format!(
        "{MANIFEST_TEXT}\n[extension]\nsimulation = false\napi = 1\n[extension.track]\nmodule = \"ext/rain.wasm\"\ntrack = \"a.track.toml\"\n"
    );
    let parsed = Manifest::parse(&picture, &|_| true).unwrap();
    assert!(!parsed.extension.unwrap().simulation);
    let refused = |text: &str, why: &str| {
        let error = Manifest::parse(text, &|_| true).unwrap_err().to_string();
        assert!(error.contains(why), "{error}");
    };
    refused(
        &picture.replace("api = 1\n", "api = 1\ndrives_ai_pickup = true\n"),
        "no pickup",
    );
    refused(
        &format!(
            "{picture}[pickup]\nicon = {{ title = \"turbo\" }}\ncolour = {{ title = \"turbo\" }}\n"
        ),
        "hands out no pickup",
    );
    refused(
        &picture.replace(
            "[extension.track]",
            "[extension.rules]\nmodule = \"a.wasm\"\n[extension.track]",
        ),
        "simulation = true",
    );
}

#[test]
fn a_manifest_carries_icons_that_are_pngs_or_svgs_in_the_mod() {
    let text = format!("{MANIFEST_TEXT}\n[icons]\nbadge = \"ui/badge.png\"\n");
    let parsed = Manifest::parse(&text, &|path| path == "ui/badge.png").unwrap();
    assert_eq!(parsed.icons["badge"], "ui/badge.png");
    let missing = Manifest::parse(&text, &|_| false).unwrap_err().to_string();
    assert!(
        missing.contains("badge") && missing.contains("not a .png or .svg in the mod"),
        "{missing}"
    );
    let wrong = text.replace("ui/badge.png", "ui/badge.jpg");
    assert!(
        Manifest::parse(&wrong, &|_| true).is_err(),
        "only a PNG or SVG"
    );
    let vector = text.replace("ui/badge.png", "ui/badge.SVG");
    let parsed = Manifest::parse(&vector, &|_| true).unwrap();
    assert_eq!(
        parsed.icons["badge"], "ui/badge.SVG",
        "a vector icon, any case"
    );
    let spaced = text.replace("badge =", "\"bad name\" =");
    assert!(Manifest::parse(&spaced, &|_| true).is_err());
    assert!(
        Manifest::parse(MANIFEST_TEXT, &|_| true)
            .unwrap()
            .icons
            .is_empty()
    );
}

#[test]
fn a_manifest_carries_shaders_that_are_wgsl_or_wesl_in_the_mod() {
    let text =
        format!("{MANIFEST_TEXT}\n[shaders]\nglow = \"fx/glow.wgsl\"\nrim = \"fx/rim.wesl\"\n");
    let parsed = Manifest::parse(&text, &|_| true).unwrap();
    assert_eq!(parsed.shaders["glow"], "fx/glow.wgsl");
    assert_eq!(parsed.shaders["rim"], "fx/rim.wesl");
    let missing = Manifest::parse(&text, &|_| false).unwrap_err().to_string();
    assert!(
        missing.contains("not a .wgsl or .wesl in the mod"),
        "{missing}"
    );
    let wrong = text.replace("glow.wgsl", "glow.png");
    assert!(Manifest::parse(&wrong, &|_| true).is_err(), "only a shader");
    assert!(
        Manifest::parse(MANIFEST_TEXT, &|_| true)
            .unwrap()
            .shaders
            .is_empty()
    );
}

#[test]
fn a_manifest_carries_effects_that_are_tomls_in_the_mod() {
    let text = format!("{MANIFEST_TEXT}\n[effects]\nspark = \"fx/spark.toml\"\n");
    let parsed = Manifest::parse(&text, &|path| path == "fx/spark.toml").unwrap();
    assert_eq!(parsed.effects["spark"].file, "fx/spark.toml");
    assert!(
        parsed.effects["spark"].takes.is_empty(),
        "a bare path takes over nothing"
    );
    let missing = Manifest::parse(&text, &|_| false).unwrap_err().to_string();
    assert!(
        missing.contains("spark") && missing.contains("not a .toml in the mod"),
        "{missing}"
    );
    let wrong = text.replace("spark.toml", "spark.png");
    assert!(Manifest::parse(&wrong, &|_| true).is_err(), "only a TOML");
    let spaced = text.replace("spark =", "\"bad name\" =");
    assert!(Manifest::parse(&spaced, &|_| true).is_err());
    assert!(
        Manifest::parse(MANIFEST_TEXT, &|_| true)
            .unwrap()
            .effects
            .is_empty()
    );
}

/// A manifest for `titles` whose `[effects]` is `effects`.
fn with_effects(titles: &str, effects: &str) -> Result<Manifest, ManifestError> {
    let text = format!(
        "{}\n[effects]\n{effects}\n",
        MANIFEST_TEXT.replace("[mod]\n", &format!("[mod]\ntitles = [{titles}]\n"))
    );
    Manifest::parse(&text, &|_| true)
}

const BOTH: &str = "\"wipeout-pulse\", \"wipeout-pure\"";

#[test]
fn an_effects_as_is_a_trigger_name_a_table_or_a_list_of_either() {
    use oag_disc::Platform;
    use oag_title::Trigger;
    use oag_title::takeover::Takeover;

    let parsed = with_effects(
        BOTH,
        r#"
string = { file = "fx/a.toml", as = "rocket-flare" }
table = { file = "fx/b.toml", as = { trigger = "track-blast", title = "wipeout-pulse", platform = "ps2" } }
list = { file = "fx/c.toml", as = ["craft-blast", { trigger = "trail-hitship", title = "wipeout-pure" }] }
played = "fx/d.toml"
"#,
    )
    .unwrap();
    let claim = |trigger, title: Option<&str>, platform| Takeover {
        trigger,
        title: title.map(String::from),
        platform,
    };
    assert_eq!(
        parsed.effects["string"].takes,
        [claim(Trigger::RocketFlare, None, None)]
    );
    assert_eq!(
        parsed.effects["table"].takes,
        [claim(
            Trigger::TrackBlast,
            Some("wipeout-pulse"),
            Some(Platform::Ps2)
        )]
    );
    assert_eq!(
        parsed.effects["list"].takes,
        [
            claim(Trigger::CraftBlast, None, None),
            claim(Trigger::TrailHitship, Some("wipeout-pure"), None)
        ]
    );
    assert!(parsed.effects["played"].takes.is_empty());
    assert_eq!(parsed.effects["list"].file, "fx/c.toml");
}

#[test]
fn a_claim_no_race_could_honour_is_refused_naming_the_entry() {
    for (effects, why) in [
        (
            r#"e = { file = "a.toml", as = "rocket-flair" }"#,
            "no trigger",
        ),
        (
            r#"e = { file = "a.toml", as = { trigger = "rocket-flare", title = "wipeout-hd" } }"#,
            "not in the manifest's titles",
        ),
        (
            r#"e = { file = "a.toml", as = { trigger = "rocket-flare", platform = "ps3" } }"#,
            "no platform",
        ),
        (
            r#"e = { file = "a.toml", as = { trigger = "rocket-flare", title = "wipeout-pure", platform = "ps2" } }"#,
            "no ps2 pressing",
        ),
        (
            r#"e = { file = "a.toml", as = { title = "wipeout-pure" } }"#,
            "names no trigger",
        ),
        (
            r#"e = { file = "a.toml", as = { trigger = "rocket-flare", titel = "x" } }"#,
            "unknown key",
        ),
        (r#"e = { as = "rocket-flare" }"#, "names no `file`"),
        (r#"e = { file = "a.toml", as = [] }"#, "empty list"),
        (
            r#"e = { file = "a.png", as = "rocket-flare" }"#,
            "not a .toml",
        ),
    ] {
        let error = with_effects(BOTH, effects).unwrap_err().to_string();
        assert!(
            error.contains("e: ") && error.contains(why),
            "{effects}: {error}"
        );
    }
}

#[test]
fn two_equally_specific_claims_on_one_trigger_are_a_manifest_error() {
    let error = with_effects(
        BOTH,
        "a = { file = \"a.toml\", as = \"rocket-flare\" }\nb = { file = \"b.toml\", as = \"rocket-flare\" }",
    )
    .unwrap_err()
    .to_string();
    assert!(
        error.contains("b: ") && error.contains("rocket-flare"),
        "{error}"
    );
    // A more specific claim beside a general one is how one title gets its own.
    with_effects(
        BOTH,
        "a = { file = \"a.toml\", as = \"rocket-flare\" }\nb = { file = \"b.toml\", as = { trigger = \"rocket-flare\", title = \"wipeout-pure\" } }",
    )
    .unwrap();
}

/// `mod.tosd` names the triggers an `as` may take over, and the loader reads them off the
/// engine's own list: a trigger added or renamed there is listed here.
#[test]
fn the_mod_schema_lists_exactly_the_engines_triggers() {
    let table: toml::Table =
        std::fs::read_to_string(oag_schema::validate::schemas_dir().join("v1/mod.tosd"))
            .unwrap()
            .parse()
            .unwrap();
    let listed: Vec<&str> = table["types"]["trigger-name"]["allowedvalues"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap())
        .collect();
    let ours: Vec<String> = oag_title::Trigger::ALL.iter().map(|t| t.name()).collect();
    assert_eq!(listed, ours);
}

/// Each form of `[effects]` the loader reads, and the shapes it refuses.
#[test]
fn the_mod_schema_accepts_each_form_of_an_effects_entry() {
    let with = |effects: &str| {
        let text = format!(
            "toml-schema = {{ location = \"https://openantigrav.pages.dev/mods/schemas/v1/mod.tosd\", version = \"1.0.0\" }}\n\
             [mod]\nid = \"test.x\"\nname = \"X\"\nversion = \"1.0.0\"\nauthors = [\"x\"]\ndescription = \"d\"\n\
             [effects]\n{effects}\n"
        );
        oag_schema::validate::accepts("mod", 1, &text)
    };
    for good in [
        r#"a = "fx/a.toml""#,
        r#"a = { file = "fx/a.toml", as = "rocket-flare" }"#,
        r#"a = { file = "fx/a.toml", as = { trigger = "rocket-flare", title = "wipeout-pulse", platform = "psp" } }"#,
        r#"a = { file = "fx/a.toml", as = ["craft-blast", { trigger = "trail-hitship", title = "wipeout-pure" }] }"#,
    ] {
        with(good).unwrap_or_else(|e| panic!("{good}: {e:#?}"));
    }
    for bad in [
        r#"a = { as = "rocket-flare" }"#,
        r#"a = { file = "fx/a.toml", as = "rocket-flair" }"#,
        r#"a = { file = "fx/a.toml", as = { trigger = "rocket-flare", platform = "ps3" } }"#,
        r#"a = { file = "fx/a.toml", as = [] }"#,
    ] {
        assert!(with(bad).is_err(), "{bad}");
    }
}

#[test]
fn a_manifest_carries_sounds_that_are_wavs_in_the_mod() {
    let text = format!("{MANIFEST_TEXT}\n[sounds]\nhum = \"snd/hum.wav\"\n");
    let parsed = Manifest::parse(&text, &|path| path == "snd/hum.wav").unwrap();
    assert_eq!(parsed.sounds["hum"], "snd/hum.wav");
    let missing = Manifest::parse(&text, &|_| false).unwrap_err().to_string();
    assert!(
        missing.contains("hum") && missing.contains("not a .wav in the mod"),
        "{missing}"
    );
    let wrong = text.replace("hum.wav", "hum.ogg");
    assert!(Manifest::parse(&wrong, &|_| true).is_err(), "only a WAV");
    let spaced = text.replace("hum =", "\"bad name\" =");
    assert!(Manifest::parse(&spaced, &|_| true).is_err());
    assert!(
        Manifest::parse(MANIFEST_TEXT, &|_| true)
            .unwrap()
            .sounds
            .is_empty()
    );
}

#[test]
fn a_manifest_pickup_names_its_icon_and_colour_sources_and_a_bad_one_is_refused_by_name() {
    use oag_tables::pickup_look::{Colour, Icon};
    use oag_tables::weapons::Weapon;
    let with = |pickup: &str| {
        let text =
            format!("{MANIFEST_TEXT}\n[icons]\nbolt = \"ui/bolt.png\"\n\n[pickup]\n{pickup}");
        Manifest::parse(&text, &|_| true).map(|m| m.pickup)
    };
    let look = with("icon = { title = \"turbo\" }\ncolour = { rgba = \"E0202080\" }")
        .unwrap()
        .unwrap();
    assert_eq!(look.icon, Icon::Title(Weapon::Turbo));
    assert_eq!(look.colour, Colour::Rgba([0xE0, 0x20, 0x20, 0x80]));
    let look = with("icon = { mod = \"bolt\" }\ncolour = { title = \"shield\" }")
        .unwrap()
        .unwrap();
    assert_eq!(look.icon, Icon::Mod("bolt".into()));
    assert_eq!(look.colour, Colour::Title(Weapon::Shield));
    assert_eq!(
        with("icon = { title = \"leachbeam\" }\ncolour = { title = \"repulser\" }")
            .unwrap()
            .unwrap()
            .icon,
        Icon::Title(Weapon::LeachBeam)
    );
    for (pickup, named) in [
        (
            "icon = { title = \"laser\" }\ncolour = { rgba = \"E0202080\" }",
            "laser",
        ),
        (
            "icon = { mod = \"nope\" }\ncolour = { rgba = \"E0202080\" }",
            "[icons]",
        ),
        (
            "icon = { title = \"turbo\" }\ncolour = { rgba = \"E02020\" }",
            "RRGGBBAA",
        ),
        (
            "icon = { title = \"turbo\", mod = \"bolt\" }\ncolour = { rgba = \"E0202080\" }",
            "exactly one",
        ),
        (
            "icon = { title = \"turbo\" }\ncolour = { title = \"extension\" }",
            "extension",
        ),
    ] {
        let error = with(pickup).unwrap_err().to_string();
        assert!(error.contains("pickup") && error.contains(named), "{error}");
    }
    assert_eq!(
        Manifest::parse(MANIFEST_TEXT, &|_| true).unwrap().pickup,
        None
    );
}

#[test]
fn campaign_medals_name_an_atlas_and_a_bad_table_is_refused_by_name() {
    let with = |table: &str| {
        let text = format!(
            "{MANIFEST_TEXT}\n[icons]\natlas = \"ui/atlas.png\"\n\n[campaign-medals]\n{table}"
        );
        Manifest::parse(&text, &|_| true).map(|m| m.campaign_medals)
    };
    let medals = with("source = { title = \"HD\" }\nper-difficulty = true")
        .unwrap()
        .unwrap();
    assert_eq!(medals.source, MedalSource::Title("hd".into()));
    assert!(medals.per_difficulty && medals.tiers.is_empty());
    let medals = with("source = { mod = \"atlas\" }\ntiers = [\"bronze\", \"silver\", \"gold\"]")
        .unwrap()
        .unwrap();
    assert_eq!(medals.source, MedalSource::Mod("atlas".into()));
    assert!(!medals.per_difficulty);
    assert_eq!(medals.tiers, ["bronze", "silver", "gold"]);
    let medals = with("source = { mod = \"atlas\" }\ntiers = [\"platinum\", \"gold\"]")
        .unwrap()
        .unwrap();
    assert_eq!(medals.tiers, ["platinum", "gold"]);
    let text = format!(
        "{}\nneeds-titles = [\"hd\"]\n\n[icons]\natlas = \"a.png\"\n\n[campaign-medals]\nsource = {{ mod = \"atlas\" }}\nper-difficulty = true\ntiers = [\"gold\", \"silver\", \"bronze\"]\n",
        MANIFEST_TEXT.replace(
            "description = \"A mod for the tests.\"",
            "description = \"x\"\ntitles = [\"wipeout-pulse\"]"
        )
    );
    oag_schema::validate::accepts(SCHEMA_KIND, SCHEMA_MAJOR, &text)
        .unwrap_or_else(|e| panic!("{e:?}\n{text}"));
    for (table, named) in [
        ("source = { mod = \"nope\" }", "[icons]"),
        (
            "source = { title = \"hd\", mod = \"atlas\" }",
            "exactly one",
        ),
        ("source = {}", "exactly one"),
        (
            "source = { title = \"hd\" }\ntiers = [\"gold\", \"Silver\"]",
            "not a tier name",
        ),
        (
            "source = { title = \"hd\" }\ntiers = [\"gold\", \"gold\", \"silver\"]",
            "named twice",
        ),
    ] {
        let error = with(table).unwrap_err().to_string();
        assert!(
            error.contains("campaign-medals") && error.contains(named),
            "{error}"
        );
    }
    assert_eq!(
        Manifest::parse(MANIFEST_TEXT, &|_| true)
            .unwrap()
            .campaign_medals,
        None
    );
    let text = MANIFEST_TEXT.replace("description = ", "needs-titles = [\"hd\"]\ndescription = ");
    assert_eq!(
        Manifest::parse(&text, &|_| true).unwrap().needs_titles,
        ["hd"]
    );
}

#[test]
fn needs_title_count_is_two_or_more() {
    let with = |value: &str| {
        let text = MANIFEST_TEXT.replace(
            "description = ",
            &format!("needs-title-count = {value}\ndescription = "),
        );
        (Manifest::parse(&text, &|_| true), text)
    };
    let (parsed, text) = with("2");
    assert_eq!(parsed.unwrap().needs_title_count, Some(2));
    oag_schema::validate::accepts(SCHEMA_KIND, SCHEMA_MAJOR, &text)
        .unwrap_or_else(|e| panic!("{e:?}\n{text}"));
    for value in ["0", "1"] {
        let error = with(value).0.unwrap_err().to_string();
        assert!(error.contains("needs-title-count"), "{error}");
    }
    assert_eq!(
        Manifest::parse(MANIFEST_TEXT, &|_| true)
            .unwrap()
            .needs_title_count,
        None
    );
}

#[test]
fn a_channels_table_declares_what_the_mod_publishes_and_listens_to() {
    let text = format!(
        "{MANIFEST_TEXT}\n[channels]\npublishes = [\"test.example/gate\"]\nlistens = [\"other.mod/open\", \"test.example/gate\"]\n"
    );
    let channels = Manifest::parse(&text, &|_| true).unwrap().channels;
    assert_eq!(channels.publishes, ["test.example/gate"]);
    assert_eq!(channels.listens, ["other.mod/open", "test.example/gate"]);
    assert_eq!(
        Manifest::parse(MANIFEST_TEXT, &|_| true).unwrap().channels,
        Channels::default()
    );
}

#[test]
fn a_malformed_or_foreign_channel_is_refused_by_name() {
    for (body, names) in [
        ("publishes = [\"gate\"]", "\"gate\""),
        ("listens = [\"a/b/c\"]", "\"a/b/c\""),
        ("listens = [\"Other/Gate\"]", "\"Other/Gate\""),
        ("publishes = [\"someone.else/gate\"]", "someone.else/gate"),
        (
            "publishes = [\"test.example/a\", \"test.example/a\"]",
            "listed twice",
        ),
    ] {
        let text = format!("{MANIFEST_TEXT}\n[channels]\n{body}\n");
        let error = Manifest::parse(&text, &|_| true).unwrap_err().to_string();
        assert!(error.contains("channels."), "{body}: {error}");
        assert!(error.contains(names), "{body}: {error}");
    }
}

#[test]
fn an_extension_with_limits_out_of_range_or_no_module_is_refused_at_parse_by_key() {
    let rules = |table: &str| {
        format!(
            "{MANIFEST_TEXT}\n[extension]\nsimulation = true\n{table}\n[extension.rules]\nmodule = \"a.wasm\"\n"
        )
    };
    assert!(
        Manifest::parse(
            &rules("api = 1\nmemory_pages = 256\nstate_bytes = 1024"),
            &|_| true
        )
        .is_ok()
    );
    for (table, key) in [
        ("api = 2", "extension.api"),
        ("api = 1\nmemory_pages = 0", "extension.memory_pages"),
        ("api = 1\nmemory_pages = 257", "extension.memory_pages"),
        ("api = 1\nstate_bytes = 1025", "extension.state_bytes"),
    ] {
        let error = Manifest::parse(&rules(table), &|_| true)
            .unwrap_err()
            .to_string();
        assert!(error.contains(key), "{table}: {error}");
    }
    let empty = format!("{MANIFEST_TEXT}\n[extension]\nsimulation = true\napi = 1\n");
    let error = Manifest::parse(&empty, &|_| true).unwrap_err().to_string();
    assert!(error.contains("names no module"), "{error}");
}

#[test]
fn an_icon_name_longer_than_a_hud_icon_can_send_is_refused_at_parse() {
    let name = |len: usize| "a".repeat(len);
    let text = |len: usize| format!("{MANIFEST_TEXT}\n[icons]\n{} = \"ui/a.png\"\n", name(len));
    let fits = oag_ext_abi::MAX_HUD_TEXT;
    assert!(Manifest::parse(&text(fits), &|_| true).is_ok());
    let error = Manifest::parse(&text(fits + 1), &|_| true)
        .unwrap_err()
        .to_string();
    assert!(
        error.contains("icons") && error.contains("hud-icon"),
        "{error}"
    );
}

#[test]
fn an_appimage_searches_beside_the_file_and_inside_the_image() {
    let mut paths = Vec::new();
    discover::packaged_mods(
        Some(Path::new("/home/p/OpenAntiGrav.AppImage")),
        Some(Path::new("/tmp/.mount_x/usr/bin/oag-game")),
        &mut paths,
    );
    assert_eq!(
        paths,
        [
            PathBuf::from("/home/p/mods"),
            PathBuf::from("/tmp/.mount_x/usr/bin/mods")
        ]
    );
}

#[test]
fn a_plain_program_searches_beside_itself_once() {
    let mut paths = Vec::new();
    discover::packaged_mods(None, Some(Path::new("/opt/oag/oag-game")), &mut paths);
    discover::packaged_mods(None, Some(Path::new("/opt/oag/oag-game")), &mut paths);
    assert_eq!(paths, [PathBuf::from("/opt/oag/mods")]);
}

#[test]
fn a_program_in_a_macos_bundle_also_searches_the_resources_folder() {
    let mut paths = Vec::new();
    discover::packaged_mods(
        None,
        Some(Path::new(
            "/Applications/OpenAntiGrav.app/Contents/MacOS/oag-game",
        )),
        &mut paths,
    );
    assert_eq!(
        paths,
        [
            PathBuf::from("/Applications/OpenAntiGrav.app/Contents/MacOS/mods"),
            PathBuf::from("/Applications/OpenAntiGrav.app/Contents/Resources/mods"),
        ]
    );
    let mut elsewhere = Vec::new();
    discover::packaged_mods(
        None,
        Some(Path::new("/opt/Contents/bin/oag-game")),
        &mut elsewhere,
    );
    discover::packaged_mods(
        None,
        Some(Path::new("/opt/oag/MacOS/oag-game")),
        &mut elsewhere,
    );
    assert_eq!(
        elsewhere,
        [
            PathBuf::from("/opt/Contents/bin/mods"),
            PathBuf::from("/opt/oag/MacOS/mods")
        ]
    );
}

/// `[[pickup.odds]]` rows read into the manifest; a negative or non-finite weight is
/// refused by name; no rows is no pad odds.
#[test]
fn a_manifest_pickup_reads_its_pad_odds_and_refuses_a_bad_weight() {
    let with = |odds: &str| {
        let text = format!(
            "{MANIFEST_TEXT}\n[pickup]\nicon = {{ title = \"turbo\" }}\ncolour = {{ rgba = \"E0202080\" }}\n{odds}"
        );
        Manifest::parse(&text, &|_| true).map(|m| m.pickup_odds)
    };
    assert_eq!(with("").unwrap(), Vec::new());
    let rows = with(
        "[[pickup.odds]]\nai = 2.0\nhuman = 3.0\nfront = 1.0\nback = 4.0\n\n\
         [[pickup.odds]]\ntitle = \"2048\"\nclass = \"Speed\"\nai = 1.0\nhuman = 1.0\nfront = 0.0\nback = 0.0\n",
    )
    .unwrap();
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].odds.back, 4.0);
    assert_eq!(rows[1].class.as_deref(), Some("Speed"));
    let bad = with("[[pickup.odds]]\nai = -1.0\nhuman = 1.0\nfront = 0.0\nback = 0.0\n");
    assert!(bad.unwrap_err().to_string().contains("pickup.odds"));
}

#[test]
fn a_manifest_is_on_by_default_and_default_enabled_false_ships_it_off() {
    let dir = scratch("default-enabled");
    let on = dir.join("on");
    let off = dir.join("off");
    std::fs::create_dir_all(&on).unwrap();
    std::fs::create_dir_all(&off).unwrap();
    folder(&on, MANIFEST_TEXT);
    folder(
        &off,
        &MANIFEST_TEXT.replace("[mod]\n", "[mod]\ndefault-enabled = false\n"),
    );
    assert!(Mod::open(&on).unwrap().manifest.default_enabled);
    assert!(!Mod::open(&off).unwrap().manifest.default_enabled);
}

#[test]
fn a_pickup_title_row_overrides_the_icon_and_colour_it_names_and_inherits_the_rest() {
    let text = format!(
        "{MANIFEST_TEXT}\n[icons]\nmain = \"icon.png\"\nhd = \"icon.png\"\n\n[pickup]\nicon = {{ mod = \"main\" }}\ncolour = {{ rgba = \"11223344\" }}\n\n[pickup.titles.wipeout-hd]\nicon = {{ mod = \"hd\" }}\n\n[pickup.titles.wipeout-pure]\ncolour = {{ title = \"shield\" }}\n"
    );
    let manifest = Manifest::parse(&text, &|path| path == "icon.png").unwrap();
    let icon = |title| manifest.pickup_for(title).map(|look| look.icon.clone());
    use oag_tables::pickup_look::{Colour, Icon};
    assert_eq!(icon("wipeout-pulse"), Some(Icon::Mod("main".into())));
    assert_eq!(icon("wipeout-hd"), Some(Icon::Mod("hd".into())));
    assert_eq!(
        manifest.pickup_for("wipeout-hd").unwrap().colour,
        Colour::Rgba([0x11, 0x22, 0x33, 0x44]),
        "the colour it leaves out is the base's"
    );
    assert_eq!(icon("wipeout-pure"), Some(Icon::Mod("main".into())));
    assert!(matches!(
        manifest.pickup_for("wipeout-pure").unwrap().colour,
        Colour::Title(_)
    ));
    let missing = text.replace("icon = { mod = \"hd\" }", "icon = { mod = \"nope\" }");
    assert!(Manifest::parse(&missing, &|path| path == "icon.png").is_err());
}

#[test]
fn a_weapon_stats_table_naming_nothing_known_is_refused_by_name() {
    let with = |table: &str| Manifest::parse(&format!("{MANIFEST_TEXT}\n{table}\n"), &|_| true);
    let good = with("[weapon-stats.elimination.shield]\ntime = 2\n").unwrap();
    assert_eq!(good.weapon_stats[0].path(), "elimination.shield.time");
    assert_eq!(good.weapon_stats[0].value(), 2.0);
    for (table, word) in [
        ("[weapon-stats.zone.shield]\ntime = 2", "\"zone\""),
        ("[weapon-stats.race.lazer]\ntime = 2", "\"lazer\""),
        ("[weapon-stats.race.shield]\ntiem = 2", "\"tiem\""),
        ("[weapon-stats.race.shield]\ntime = inf", "finite"),
    ] {
        let error = with(table).unwrap_err().to_string();
        assert!(
            error.contains("weapon-stats") && error.contains(word),
            "{table}: {error}"
        );
    }
    assert!(with("[weapon-stats.race.shield]\ntime = \"2\"").is_err());
}

/// The official `oag.rebalance` patches, set on an Eliminator table, move its four values
/// and nothing else. Every number below is **invented**; the disc's own are checked in
/// `oag-raceplay`'s `rebalance_ground_truth`.
#[test]
fn the_rebalance_mod_moves_its_four_values_and_nothing_else() {
    use oag_tables::weapons::patch::{Table, from_blob_patched};

    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/mods/official/rebalance");
    if !folder.join(MANIFEST).is_file() {
        eprintln!("skipped: the official-mods submodule is not checked out");
        return;
    }
    let manifest = Mod::open(&folder).expect("the mod opens").manifest;
    assert_eq!(manifest.titles, ["wipeout-pulse"]);
    assert!(manifest.default_enabled && manifest.network_races);
    assert!(
        manifest
            .weapon_stats
            .iter()
            .all(|patch| patch.table() == Table::Elimination),
        "the ordinary race modes are untouched"
    );

    let disc = r#"<WeaponStats>
<Weapon type="Global"><Stats slowdown_limit="1"/></Weapon>
<Weapon type="LeachBeam"><Stats repair="11" absorb="12" damage="13" slowShipFactor="14" range="15" active_time="16" energy_multiplier="17" lock_min_dist="18" lock_max_dist="19"/></Weapon>
<Weapon type="Shield"><Stats absorb="20" time="21"/></Weapon>
<Weapon type="Turbo"><Stats absorb="22" time="23"/></Weapon>
<Pickupodds class="Venom"><Weapon type="Turbo"><Stats ai="1" back="2" front="3" human="4"/></Weapon></Pickupodds>
</WeaponStats>"#;
    let expected = disc
        .replace("damage=\"13\"", "damage=\"0.2\"")
        .replace("active_time=\"16\"", "active_time=\"5\"")
        .replace("slowShipFactor=\"14\"", "slowShipFactor=\"0.6\"")
        .replace("time=\"21\"", "time=\"2.5\"");
    let patched = from_blob_patched(disc.as_bytes(), &manifest.weapon_stats).expect("parses");
    assert_eq!(
        patched.stats,
        oag_tables::weapons::parse(&expected).expect("parses")
    );
}

#[test]
fn a_tournament_grid_names_a_setting_of_the_mods_own() {
    let id = Manifest::parse(MANIFEST_TEXT, &|_| true)
        .expect("the fixture")
        .id;
    let with = |grid: &str| {
        let text = format!("{MANIFEST_TEXT}\n[tournament]\ngrid = \"{grid}\"\n");
        Manifest::parse(&text, &|_| true).map(|m| m.tournament_grid)
    };
    let own = format!("mod.{id}.order");
    assert_eq!(with(&own).expect("its own setting"), Some(own));
    for bad in ["mod.someone.else.order", "order", &format!("mod.{id}.")] {
        let error = with(bad).expect_err(bad).to_string();
        assert!(error.contains("tournament.grid"), "{error}");
    }
}

#[test]
fn an_ai_aim_table_reads_its_values_and_refuses_what_it_does_not_know_by_name() {
    let with = |table: &str| Manifest::parse(&format!("{MANIFEST_TEXT}\n{table}\n"), &|_| true);
    let good =
        with("[ai-aim.rocket]\npull = 0.5\nmin-range = 60\n\n[ai-aim.cannon]\nlead = 0\n").unwrap();
    let read: Vec<(String, f32)> = good
        .ai_aim
        .iter()
        .map(|patch| (patch.path(), patch.value()))
        .collect();
    assert_eq!(
        read,
        [
            ("cannon.lead".to_string(), 0.0),
            ("rocket.min-range".to_string(), 60.0),
            ("rocket.pull".to_string(), 0.5),
        ]
    );
    assert!(with("").unwrap().ai_aim.is_empty());
    for (table, word) in [
        ("[ai-aim.lazer]\npull = 0.5", "\"lazer\""),
        ("[ai-aim.missile]\npull = 0.5", "\"missile\""),
        ("[ai-aim.rocket]\npul = 0.5", "\"pul\""),
        ("[ai-aim.rocket]\npull = 1.5", "pull"),
        ("[ai-aim.rocket]\npatience = -1", "patience"),
        ("[ai-aim.rocket]\nlead-miss = nan", "lead-miss"),
    ] {
        let error = with(table).unwrap_err().to_string();
        assert!(
            error.contains("ai-aim") && error.contains(word),
            "{table}: {error}"
        );
    }
    assert!(with("[ai-aim.rocket]\npull = \"0.5\"").is_err());
}

#[test]
fn a_search_does_not_list_what_an_add_is_still_staging() {
    let dir = scratch("search-hidden");
    let staging = dir.join(".oag-adding");
    std::fs::create_dir_all(&staging).unwrap();
    folder(&staging, MANIFEST_TEXT);
    zip_with(&staging.join("half.zip"), CompressionMethod::Deflated, "");
    std::fs::write(staging.join("half.oagmod"), b"PK").unwrap();
    assert!(search(&[dir.to_path_buf()]).is_empty());
    zip_with(&dir.join("whole.zip"), CompressionMethod::Deflated, "");
    assert_eq!(search(&[dir.to_path_buf()]).len(), 1);
}

/// A manifest is a stranger's file, so nesting without end is an error. `toml_parser` 1.1.5 let
/// the stray `[]` unwind its depth count and then overflowed the stack, which ends the process.
#[test]
fn a_manifest_that_nests_without_end_is_refused() {
    const DEEP: usize = 100_000;
    let text = format!("x = {{{}a = {}", "[] ".repeat(DEEP), "[".repeat(DEEP));
    assert!(matches!(
        manifest::Manifest::parse(&text, &|_| true),
        Err(manifest::Error::Toml(_))
    ));
}
