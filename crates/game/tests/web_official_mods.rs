//! The official mods as the web build carries them (`docs/tools/web.md`, "Official mods"):
//! `scripts/pack-web-mods.py`'s zips, handed over in memory, loaded by the ordinary mod
//! loader and trimmed by the limits of a browser build. Skips when the official-mods
//! submodule is not checked out.

use std::path::Path;
use std::process::Command;

use oag_game::mods::build_limits::BuildLimits;
use oag_game::mods::{Listing, Mods};
use oag_ui::menu::{BUILT_IN, For};

const DETONATOR: &str = "oag.detonator-pulse";
const HD_MEDALS: &str = "oag.hd-medals";
const OWN_ROCKETS: &str = "oag.rocket-fx";
const PURE_CAMPAIGN: &str = "oag.pure-campaign";
const REBALANCE: &str = "oag.rebalance";
const REMIX: &str = "oag.remix";
const SLIPSTREAM: &str = "oag.slipstream";
const TRAIL_HITS: &str = "oag.trail-hits";

/// Packs the checkout's official mods and hands them to the loader as the page does.
/// `false` when the submodule is not checked out.
fn hand_over_packed_mods() -> bool {
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    if !repo
        .join("assets/mods/official/remix/oag-mod.toml")
        .is_file()
    {
        eprintln!("skipped: the official-mods submodule is not checked out");
        return false;
    }
    let dir = oag_testdata::scratch::dir("web-official-mods");
    let status = Command::new("python3")
        .arg(repo.join("scripts/pack-web-mods.py"))
        .arg(dir.path())
        .status()
        .expect("python3 runs the packer");
    assert!(status.success(), "pack-web-mods.py failed");
    let index = std::fs::read_to_string(dir.path().join("index.json")).unwrap();
    let names: Vec<&str> = index
        .split('"')
        .filter(|part| part.ends_with(".zip"))
        .collect();
    assert_eq!(names.len(), 8, "{index}");
    for name in names {
        oag_mod::register_packaged(name, std::fs::read(dir.path().join(name)).unwrap());
    }
    true
}

fn mods(limits: BuildLimits) -> Mods {
    let mods = Mods::load_from(&[], &Default::default()).unwrap();
    assert!(mods.failed.is_empty(), "{:?}", mods.failed);
    mods.with_limits(limits)
}

fn listing(mods: &Mods, title: &'static oag_title::Title) -> Vec<Listing> {
    mods.build(
        BUILT_IN,
        None,
        Some(For {
            title,
            platform: oag_assets::Platform::Psp,
            updated: false,
        }),
    )
    .unwrap()
    .listing
}

fn entry<'a>(listing: &'a [Listing], id: &str) -> Option<&'a Listing> {
    listing.iter().find(|entry| entry.id == id)
}

const WEB: BuildLimits = BuildLimits {
    one_disc: true,
    extensions: false,
};

#[test]
fn the_packed_zips_load_and_detonator_answers_pulse_entries_from_memory() {
    if !hand_over_packed_mods() {
        return;
    }
    let loaded = mods(WEB);
    let layers = loaded.fallbacks();
    let pulse = layers
        .iter()
        .find(|fallback| fallback.slug == "wipeout-pulse")
        .expect("Detonator's fallback entries for Pulse");
    for name in [
        "Data\\XML\\DetonatorLayouts_Pulse\\WeaponStats_Detonator.xml",
        "Data\\Ships\\Detonator_Pulse\\hull.glb",
    ] {
        assert!(!pulse.layer.read(name).unwrap().is_empty(), "{name}");
    }
}

#[test]
fn a_browser_build_lists_what_it_can_run_and_hides_what_one_disc_cannot_feed() {
    if !hand_over_packed_mods() {
        return;
    }
    let web = mods(WEB);

    let pulse = listing(&web, oag_pulse::TITLE);
    let detonator = entry(&pulse, DETONATOR).expect("Detonator is offered on Pulse");
    assert_eq!((detonator.enabled, &detonator.error), (Some(true), &None));
    assert!(
        entry(&pulse, REMIX).is_none(),
        "Remix needs two titles' discs"
    );
    assert!(
        entry(&pulse, HD_MEDALS).is_none(),
        "no HD disc can ever be picked"
    );
    assert!(
        entry(&pulse, PURE_CAMPAIGN).is_none(),
        "a Pure disc is never picked beside Pulse's"
    );
    let rebalance = entry(&pulse, REBALANCE).expect("Rebalance is data only, so offered");
    assert_eq!((rebalance.enabled, &rebalance.error), (Some(true), &None));
    let rockets = entry(&pulse, OWN_ROCKETS).expect("Smoke Trail Rockets is data only, so offered");
    assert_eq!((rockets.enabled, &rockets.error), (Some(false), &None));
    let sparks = entry(&pulse, TRAIL_HITS).expect("Trail Hit Sparks is data only, so offered");
    assert_eq!((sparks.enabled, &sparks.error), (Some(false), &None));
    let slipstream = entry(&pulse, SLIPSTREAM).expect("Slipstream is listed");
    assert_eq!(
        slipstream.error.as_deref(),
        Some("THIS BUILD CANNOT RUN MOD CODE")
    );

    let hd = listing(&web, oag_hd::TITLE);
    assert!(entry(&hd, REMIX).is_none());
    assert!(entry(&hd, HD_MEDALS).is_none());
    assert!(entry(&hd, DETONATOR).is_none(), "Detonator is Pulse's");
    assert!(entry(&hd, REBALANCE).is_none(), "Rebalance is Pulse's");
    assert!(entry(&hd, OWN_ROCKETS).is_none(), "not a mod for HD");
    assert!(entry(&hd, TRAIL_HITS).is_none(), "HD keeps its own burst");

    // A desktop build holds as many discs as the player has, and runs modules.
    let desktop = mods(BuildLimits {
        one_disc: false,
        extensions: true,
    });
    let pulse = listing(&desktop, oag_pulse::TITLE);
    assert!(entry(&pulse, HD_MEDALS).is_some());
    assert!(entry(&pulse, REMIX).is_some());
    assert_eq!(entry(&pulse, SLIPSTREAM).unwrap().error, None);
}
