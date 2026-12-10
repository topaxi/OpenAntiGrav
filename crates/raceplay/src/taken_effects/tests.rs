use std::sync::Arc;

use oag_disc::Platform;
use oag_source::layers::{EnabledMod, Layering, ModFiles};

use super::*;

/// One looping emitter drawing `texture`, or the round default.
fn effect_file(texture: Option<&str>) -> String {
    let texture = texture.map_or_else(String::new, |t| format!("texture = \"{t}\"\n"));
    format!(
        r##"toml-schema = {{ location = "https://openantigrav.pages.dev/mods/schemas/v1/effect.tosd", version = "1.0.0" }}

[[emitter]]
name = "puff"
duration = 1
looping = true
per-emission = 1
lifetime = [4, 0]
size = 1.0
alpha = 1.0
colour = "#ffffff"
{texture}"##
    )
}

/// A mod holding `files`, whose manifest's `[effects]` is `effects`, as the composition
/// root hands it to a load.
fn enabled(effects: &str, files: &[(&str, Vec<u8>)]) -> EnabledMod {
    let manifest = format!(
        r#"
toml-schema = {{ location = "https://openantigrav.pages.dev/mods/schemas/v1/mod.tosd", version = "1.0.0" }}
[mod]
id = "test.takes"
name = "Takes"
version = "1.0.0"
authors = ["x"]
license = "MIT"
description = "d"
titles = ["wipeout-pulse", "wipeout-pure"]
[effects]
{effects}
"#
    );
    let manifest = oag_mod::Manifest::parse(&manifest, &|_| true).expect("the manifest");
    let files: Vec<(String, Vec<u8>)> = files
        .iter()
        .map(|(name, bytes)| ((*name).to_string(), bytes.clone()))
        .collect();
    let files = ModFiles(Arc::new(move |name| {
        files
            .iter()
            .find(|(held, _)| held == name)
            .map(|(_, bytes)| bytes.clone())
            .ok_or_else(|| format!("{name}: not in the mod"))
    }));
    EnabledMod {
        id: manifest.id,
        version: manifest.version.to_string(),
        titles: manifest.titles,
        only_platform: None,
        network: true,
        weapon_stats: Vec::new(),
        ai_aim: Vec::new(),
        effects: manifest
            .effects
            .into_iter()
            .map(|(name, effect)| TakenEffect {
                name,
                file: effect.file,
                takes: effect.takes,
                files: files.clone(),
            })
            .collect(),
    }
}

fn no_disc(wanted: &TextureRef<'_>) -> Result<Sprite, String> {
    Err(format!("{wanted:?}: no disc here"))
}

fn lent(
    module: EnabledMod,
    title: &oag_title::Title,
    platform: Platform,
) -> (EffectHandles, psys::Library, Vec<String>) {
    let layering = Layering {
        enabled: vec![module],
        ..Layering::none()
    };
    let mut library = psys::Library::new();
    let mut report = Vec::new();
    let handles = load_claims(
        &layering.effect_claims(title, platform),
        &mut no_disc,
        &mut library,
        TrailColours::default(),
    )
    .lend(EffectHandles::default(), &mut report);
    (handles, library, report)
}

const EFFECTS: &str = r#"
string = { file = "fx/a.toml", as = "rocket-flare" }
table = { file = "fx/b.toml", as = { trigger = "track-blast", title = "wipeout-pulse", platform = "psp" } }
list = { file = "fx/c.toml", as = ["craft-blast", { trigger = "trail-hitship" }] }
played = "fx/d.toml"
"#;

#[test]
fn each_form_of_as_lends_its_effect_to_that_trigger() {
    let files = ["a", "b", "c", "d"].map(|n| format!("fx/{n}.toml"));
    let files: Vec<(&str, Vec<u8>)> = files
        .iter()
        .map(|f| (f.as_str(), effect_file(None).into_bytes()))
        .collect();
    let (handles, library, report) =
        lent(enabled(EFFECTS, &files), oag_pulse::TITLE, Platform::Psp);
    for (trigger, name) in [
        (Trigger::RocketFlare, "string"),
        (Trigger::TrackBlast, "table"),
        (Trigger::CraftBlast, "list"),
        (Trigger::TrailHitship, "list"),
    ] {
        let ours = library
            .get(&format!("takes:test.takes/{name}"))
            .unwrap_or_else(|| panic!("{name}: {report:?}"));
        assert!(
            handles
                .get(trigger)
                .is_some_and(|playing| Arc::ptr_eq(playing, ours)),
            "{trigger:?} does not play {name}: {report:?}"
        );
        assert!(handles.is_lent(trigger));
    }
    assert!(
        library.get("takes:test.takes/played").is_none(),
        "an effect with no `as` takes over nothing"
    );
    assert_eq!(library.len(), 3, "a file on two triggers is read once");

    // The PSP-only claim is not the PS2's, and no claim reaches a title outside the mod's.
    let (ps2, _, _) = lent(enabled(EFFECTS, &files), oag_pulse::TITLE, Platform::Ps2);
    assert!(ps2.get(Trigger::TrackBlast).is_none() && ps2.get(Trigger::RocketFlare).is_some());
    let (hd, hd_library, hd_report) = lent(enabled(EFFECTS, &files), oag_hd::TITLE, Platform::Ps3);
    assert!(
        hd.get(Trigger::RocketFlare).is_none() && hd_library.is_empty() && hd_report.is_empty()
    );
}

#[test]
fn a_picture_is_the_mods_own_first_and_a_missing_file_leaves_the_trigger() {
    let mask = b"OAGMASK 2 2\nff\nff\n".to_vec();
    let module = enabled(
        r#"
a = { file = "fx/a.toml", as = "rocket-flare" }
b = { file = "fx/gone.toml", as = "track-blast" }
"#,
        &[
            (
                "fx/a.toml",
                effect_file(Some("fx/puff.oagmask")).into_bytes(),
            ),
            ("fx/puff.oagmask", mask),
        ],
    );
    let (handles, library, report) = lent(module, oag_pulse::TITLE, Platform::Psp);
    let flight = library
        .get("takes:test.takes/a")
        .unwrap_or_else(|| panic!("{report:?}"));
    assert!(flight.emitters[0].sprite.is_some());
    assert!(handles.get(Trigger::RocketFlare).is_some());
    assert!(handles.get(Trigger::TrackBlast).is_none());
    assert!(
        report
            .iter()
            .any(|l| l.contains("effect b left out") && l.contains("fx/gone.toml")),
        "{report:?}"
    );
}

#[test]
fn no_enabled_mod_reads_nothing_and_says_nothing() {
    let (handles, library, report) = lent(
        enabled(r#"d = "fx/d.toml""#, &[]),
        oag_pulse::TITLE,
        Platform::Psp,
    );
    assert!(Trigger::ALL.iter().all(|&t| handles.get(t).is_none()));
    assert!(library.is_empty() && report.is_empty());
}
