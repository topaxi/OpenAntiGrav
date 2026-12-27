//! A Zone race on 2048's and Omega's HD-lineage circuits draws HD's Zone surface.
//!
//! **`#[ignore]`d and never run in CI.** It needs the extracted Vita packages under
//! `data/extracted/vita/PCSF00007` and `data/images/omega-ps4-eu.pkg`.
//!
//! ```sh
//! OAG_REQUIRE_GAME_DATA=1 cargo nextest run -p oag-raceplay --run-ignored all \
//!     -E 'test(/^zone_fallback_ground_truth::/)'
//! ```
//!
//! 2048's `Environment_Load` (`0x8102f6d0`) reads a circuit's own `ZoneMode2048.effectSettings` and
//! gives a circuit with no environment tree HD/Fury's title-wide table instead; those circuits'
//! materials declare HD's Zone variant (9,392 programs under `DLC1/environments`,
//! `gxp_ground_truth`). What fails here: dropping `RaceDefaults::zone_fallback` from either title
//! (no grade, or a grade with no stage art, so `enabled` is zero), pointing the texture sets at
//! the wrong entries (the counts), the ladder (stage 4 at zone 5, `68-zone-5.png`'s `Flash`
//! palette), or letting the fallback grade a circuit that keeps its own Zone model.

use std::path::{Path, PathBuf};

use oag_raceplay as race;

const VINETA_K: &str = r"Data\art\published\DLC1\environments\Vineta_K\track.vex";
const ZONE_1: &str = r"Data\art\published\DLC1\environments\zone_1\track.vex";
const ALTIMA: &str = r"Data\art\published\environments\altima\track.vex";
const TECH_DE_RA: &str = r"Data\environments\tech_de_ra\track.vex";
const BRIDGE_2048: &str = r"Data\Environments2048\bridge\track.vex";

fn vita() -> Option<PathBuf> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join("data/extracted/vita/PCSF00007");
    if path.join("base/PSP2/data.psarc").exists()
        && path.join("dlc1/PSP2/dlc1.psarc").exists()
        && path.join("patch-v104/PSP2/data2.psarc").exists()
    {
        return Some(path);
    }
    assert!(
        std::env::var_os("OAG_REQUIRE_GAME_DATA").is_none(),
        "OAG_REQUIRE_GAME_DATA is set but {} is incomplete",
        path.display()
    );
    println!("skipping: {} not complete", path.display());
    None
}

fn load(source: &Path, track: &str, mode: oag_race::Mode) -> race::Loaded {
    race::load(&race::Options {
        source: source.display().to_string(),
        track: Some(track.to_string()),
        team: Some("Feisar".to_string()),
        mode,
        seed: Some(1),
        no_effects: true,
        ..race::Options::default()
    })
    .expect("the race loads")
}

/// Altima's Zone race on its Zone model, which the game asks for, as an event of a downloadable
/// `campaign` or of none.
fn load_altima_zone(source: &Path, campaign: Option<&str>) -> race::Loaded {
    race::load(&race::Options {
        source: source.display().to_string(),
        track: Some(ALTIMA.to_string()),
        team: Some("Feisar".to_string()),
        mode: oag_race::Mode::Zone,
        zone_model: true,
        add_on_campaign: campaign.map(str::to_string),
        seed: Some(1),
        no_effects: true,
        ..race::Options::default()
    })
    .expect("the race loads")
}

/// The sphere a Shield draws round the cockpit. `ShipShield_Construct` picks its folder by the test
/// that tells 2048's own events from a pack's.
fn cockpit_sphere(loaded: &race::Loaded) -> &str {
    loaded
        .report
        .iter()
        .find(|line| line.contains("the shield seen from inside the cockpit"))
        .and_then(|line| line.split_once(':'))
        .expect("the race loads a cockpit sphere")
        .0
}

/// The last texel of the hull's probe row: `(diffuse, reflect, kind, maps undrawn)`.
fn probe_words(loaded: &race::Loaded) -> [f32; 4] {
    let row = (loaded.probes.sh.as_ref())
        .expect("the race binds probes")
        .row([0.0; 3]);
    *row.last_chunk().expect("a row")
}

/// A 2048 Zone race on one of HD's ported race circuits: HD's title-wide table, both texture sets
/// as `.gxt`, the surface switched on, and zone 5 on stage 4 (`Flash`).
#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn a_2048_zone_race_on_an_hd_circuit_draws_hds_zone_surface() {
    let Some(source) = vita() else { return };
    let loaded = load(&source, VINETA_K, oag_race::Mode::Zone);
    assert!(
        loaded.setup.zone_waves.is_none(),
        "HD's law has no pulse, so a ported circuit posts no wave cue"
    );
    // The hull's reflection row and occlusion tile are not drawn in a Zone race
    // (`docs/ghidra/functions/vita-2048-eu-v104/zone-hull.md`, "The two maps").
    let [diffuse, reflect, kind, undrawn] = probe_words(&loaded);
    assert_eq!((diffuse, reflect, kind, undrawn), (1.0, 0.0, 2.0, 1.0));
    let mut grade = loaded
        .zone_grade
        .expect("the title-wide table grades the circuit");
    assert!(
        loaded.report.iter().any(|l| l.contains(
            "data/ZoneEnvironmentHDFury/ZoneModeHDFury.effectSettings: the Zone colour grade"
        )),
        "{:#?}",
        loaded.report
    );
    assert_eq!(grade.stage_art_counts(), (15, 15));
    assert_eq!(grade.stage_scene_art_counts(), (15, 15));
    assert_eq!(grade.stage_for_zone(5), Some(4), "zone 5 reads Flash");
    grade.show_zone(5);
    assert_eq!(grade.blend().current, 4);
    let zone = grade.zone_uniform();
    assert_eq!(zone.enabled, 1.0, "the surface term is on");
    // `"4 Flash.Scene.Texture Colour"` and `"4 Flash.Track.Texture Colour"` of `ZoneModeHDFury`.
    assert_eq!(zone.scene.effect[..3], [0.709_804, 0.972_549, 0.0]);
    assert_eq!(zone.track.effect[..3], [4.694_118, 7.0, 0.247_059]);
}

/// The four `zone_N` arenas take the `DLC3` revision and the arena surface shape.
#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn a_2048_zone_arena_takes_the_dlc3_table() {
    let Some(source) = vita() else { return };
    let loaded = load(&source, ZONE_1, oag_race::Mode::Zone);
    let grade = loaded.zone_grade.expect("the DLC3 table grades the arena");
    assert!(
        loaded
            .report
            .iter()
            .any(|l| l.contains("ZoneModeHDFuryDLC3.effectSettings: the Zone colour grade")),
        "{:#?}",
        loaded.report
    );
    let zone = grade.zone_uniform();
    assert_eq!(zone.enabled, 1.0);
    assert_eq!(zone.shape[0], 1.0, "an arena is the aniso shape");
}

/// An HD Campaign cell on a native circuit is outside the original's Zone family, so its hull keeps
/// the circuit's probes, without the two maps; a native Zone race has none
/// (`docs/ghidra/functions/vita-2048-eu-v104/zone-hull.md`, "A native circuit's probes").
#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn an_hd_campaign_zone_cell_on_a_native_circuit_keeps_its_probes() {
    let Some(source) = vita() else { return };
    let pack = load_altima_zone(&source, Some("HD"));
    assert_eq!(cockpit_sphere(&pack), r"Data\Weapons\vr_shield_cockpit.vex");
    let [_, reflect, kind, undrawn] = probe_words(&pack);
    assert_eq!((reflect, kind, undrawn), (0.0, 2.0, 1.0));
    let own = load_altima_zone(&source, None);
    assert!(own.probes.sh.is_none());
    assert_eq!(
        cockpit_sphere(&own),
        r"Data\Weapons2048\vr_shield_cockpit.vex"
    );
}

/// A native 2048 circuit keeps its own table and its own Zone model: the growing paint off the
/// table, not HD's surface recolour, and no other circuit's table.
#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn a_native_2048_circuit_paints_its_zone_model_off_its_own_table() {
    let Some(source) = vita() else { return };
    let loaded = load(&source, ALTIMA, oag_race::Mode::Zone);
    let waves = loaded
        .setup
        .zone_waves
        .expect("its own law posts the wave and pulse cues");
    assert_eq!(
        (waves.pulse.wave_cue, waves.pulse.pulse_cue),
        ("ZONE_Wave", "ZONE_Pulse")
    );
    let grade = loaded.zone_grade.expect("its own ZoneMode2048 table");
    assert!(
        loaded
            .report
            .iter()
            .any(|l| l.contains("altima\\ZoneMode2048.effectSettings: the Zone colour grade")),
        "{:#?}",
        loaded.report
    );
    let zone = grade.zone_uniform();
    assert_eq!(zone.enabled, 0.0, "HD's surface is not this circuit's");
    assert!(grade.paints_growing());
    assert!(zone.growing_palette[0].iter().any(|c| c[0] > 0.0));
    let (decoded, named) = grade.stage_art_counts();
    assert_eq!((decoded, decoded), (13, named), "every growing pattern");
}

/// A native circuit's Zone race takes the stage's flat sky and its Track fog on the road:
/// `fc01_dummy` is black under it, and the circuit's sun flare is gone with its sky.
/// `"Zone 2 Flash.Fog.Track Fog Colour"` is `0.003922 0.941176 1.000000 0.010000`.
#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn a_native_2048_zone_race_draws_the_stage_sky_and_track_fog() {
    let Some(source) = vita() else { return };
    // The game races the `trackZone` model, whose road is `fc01_dummy`.
    let loaded = race::load(&race::Options {
        source: source.display().to_string(),
        track: Some(ALTIMA.to_string()),
        mode: oag_race::Mode::Zone,
        seed: Some(1),
        zone_model: true,
        no_effects: true,
        ..race::Options::default()
    })
    .expect("the race loads");
    let says = |text: &str| loaded.report.iter().any(|l| l.contains(text));
    assert!(says("Zone stage's gradient dome"), "{:#?}", loaded.report);
    assert!(
        says("vertices take the stage table's Track Paint"),
        "{:#?}",
        loaded.report
    );
    // The circuit's own baked probes are not the Zone model's.
    assert!(loaded.probes.sh.is_none());
    let trial = load(&source, ALTIMA, oag_race::Mode::TimeTrial);
    assert!(trial.probes.sh.is_some(), "{:#?}", trial.report);
    // No sun under a stage sky; the engine-flare sprites share the flare's pass and may be there.
    assert!(
        loaded
            .view
            .scenery_fx
            .sun_flare
            .as_ref()
            .is_none_or(|flare| !flare.sun)
    );
    let mut grade = loaded.zone_grade.expect("its own ZoneMode2048 table");
    assert!(grade.draws_stage_sky());
    grade.pin_stage(2);
    assert!(grade.fogs_placeholder());
    let fog = grade.track_fog();
    assert_eq!(fog.colour, [0.003_922, 0.941_176, 1.0]);
    assert_eq!(fog.density, 0.01);

    // HD's ported circuits take the dome too, off HD's table rather than 2048's `Sky` keys.
    let ported = load(&source, VINETA_K, oag_race::Mode::Zone);
    assert!(!ported.zone_grade.expect("HD's table").draws_stage_sky());
}

/// Every billboard placeholder quad of slots 1 to 8 (the vertices its draws name), and how
/// many of them the Zone grade still colours.
fn graded_billboard_vertices(loaded: &race::Loaded) -> (usize, usize) {
    let model = &loaded.track_model;
    let (mut quads, mut graded) = (0, 0);
    for draw in [
        &model.draws,
        &model.alpha_tested_draws,
        &model.transparent_draws,
    ]
    .into_iter()
    .flatten()
    {
        let slot = draw
            .texture
            .and_then(|t| model.textures.get(t))
            .and_then(Option::as_ref)
            .and_then(|t| oag_mesh::gantry::slot_number(&t.label));
        if slot.is_none() {
            continue;
        }
        for i in draw.range.clone() {
            let word = model.vertices[model.indices[i as usize] as usize].slots;
            let exempt = oag_mesh::mesh::slots::material_index(word)
                .checked_sub(1)
                .and_then(|m| model.materials.get(m as usize))
                .is_some_and(|m| m.zone == oag_mesh::mesh::material::ZoneRole::Exempt);
            quads += 1;
            graded += usize::from(!exempt && word & oag_mesh::mesh::slots::ZONE_PLAIN == 0);
        }
    }
    (quads, graded)
}

/// On a circuit the title-wide table grades, a Zone and a Detonator race draw the stage's
/// gradient dome for the circuit's sky and bind the shared billboard target to slots 1 to 7,
/// whose quads stay off the grade
/// (`docs/ghidra/functions/vita-2048-eu-v104/zone-hd-content-sky.md`).
fn assert_the_zone_family_sky_and_billboards(source: &Path, track: &str) {
    for mode in [oag_race::Mode::Zone, oag_race::Mode::Detonator] {
        let loaded = load(source, track, mode);
        let sky = loaded.sky_model.as_ref().expect("a sky");
        assert_eq!(
            sky.label,
            oag_mesh::mesh::sky_cube::ZONE_DOME_LABEL,
            "{track} {mode:?}: {:#?}",
            loaded.report
        );
        assert!(
            loaded
                .report
                .iter()
                .any(|l| l.contains("shared 512x512 equaliser target")),
            "{track} {mode:?}: {:#?}",
            loaded.report
        );
        let (quads, graded) = graded_billboard_vertices(&loaded);
        assert!(quads > 0, "{track} {mode:?}: no billboard quads");
        assert_eq!(graded, 0, "{track} {mode:?}: {graded} of {quads} graded");
    }
    let trial = load(source, track, oag_race::Mode::TimeTrial);
    assert_ne!(
        trial.sky_model.as_ref().expect("a sky").label,
        oag_mesh::mesh::sky_cube::ZONE_DOME_LABEL
    );
}

#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn a_2048_hd_circuit_takes_the_stage_dome_and_the_shared_billboard_in_the_zone_family() {
    let Some(source) = vita() else { return };
    assert_the_zone_family_sky_and_billboards(&source, VINETA_K);
}

#[test]
#[ignore = "needs data/images/omega-ps4-eu.pkg"]
fn an_omega_hd_circuit_takes_the_stage_dome_and_the_shared_billboard_in_the_zone_family() {
    let Some(source) = omega() else { return };
    assert_the_zone_family_sky_and_billboards(
        &source,
        r"Data\environments\talons_junction\track.vex",
    );
}

/// A circuit that keeps its own table keeps its own sky and adverts in Detonator.
#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn a_native_2048_detonator_race_keeps_its_own_sky_and_adverts() {
    let Some(source) = vita() else { return };
    let loaded = load(&source, ALTIMA, oag_race::Mode::Detonator);
    assert_ne!(
        loaded.sky_model.as_ref().expect("its own sky").label,
        oag_mesh::mesh::sky_cube::ZONE_DOME_LABEL
    );
    assert!(
        !loaded
            .report
            .iter()
            .any(|l| l.contains("shared 512x512 equaliser target")),
        "{:#?}",
        loaded.report
    );
}

/// 2048 takes HD's Zone frame and stage sweep in a Zone race (inherited), and neither in
/// Detonator, which is unmeasured there.
#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn a_2048_zone_race_inherits_hds_frame_and_sweep_and_detonator_does_not() {
    let Some(source) = vita() else { return };
    let mut zone = load(&source, VINETA_K, oag_race::Mode::Zone)
        .zone_grade
        .expect("HD's table");
    assert_eq!(zone.track_fog().authored, 1.0, "the frame's Track fog");
    zone.show_zone(2);
    zone.follow(2, 0.0, 1.0 / 60.0, 1200, [0.0; 3]);
    assert_eq!(zone.wavefront().frames, 0, "the sweep starts at the commit");
    assert_eq!(zone.wavefront().previous, 1);

    let detonator = load(&source, VINETA_K, oag_race::Mode::Detonator);
    assert_eq!(
        probe_words(&detonator),
        [1.0, 2.0, 2.0, 0.0],
        "the hull's maps"
    );
    let mut detonator = detonator.zone_grade.expect("HD/Fury's Detonator table");
    assert_eq!(detonator.track_fog().authored, 0.0);
    detonator.follow_laps(2, 0, [0.0; 3]);
    assert_eq!(detonator.wavefront().frames, u32::MAX, "no sweep");
}

/// Detonator's per-stage `.gxt` sets ride the fallback alone
/// (`Detonator::fallback_stage_textures`, `Environment_LoadHDFuryContent`): a native circuit's
/// Detonator race loads its own table and no stage art, and a ported one loads both sets.
#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn a_2048_detonator_race_binds_its_stage_art_on_a_ported_circuit_and_not_a_native_one() {
    let Some(source) = vita() else { return };
    let native = load(&source, ALTIMA, oag_race::Mode::Detonator);
    let grade = native.zone_grade.expect("its own ZoneMode2048 table");
    assert_eq!(grade.zone_uniform().enabled, 0.0);
    assert_eq!(grade.stage_art_counts().0, 0, "{:#?}", native.report);
    assert!(
        !native.report.iter().any(|l| l.contains("detonatorMode")),
        "{:#?}",
        native.report
    );
    let ported = load(&source, VINETA_K, oag_race::Mode::Detonator);
    let grade = ported.zone_grade.expect("HD/Fury's Detonator table");
    assert_eq!(grade.stage_art_counts(), (15, 15), "{:#?}", ported.report);
}

/// A circuit the fallback grades ends every Zone-family race in the HD lineage's composite
/// (`PostFx_RenderChain` asks the two bytes the stage sky asks); a native circuit keeps its own
/// program, and Omega's is unread.
#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn a_2048_zone_family_race_on_an_hd_circuit_takes_the_hd_composite() {
    use oag_post::wo_composite::ZoneProgram;
    let Some(source) = vita() else { return };
    let composite = |track, mode| {
        let grade = load(&source, track, mode).zone_grade.expect("a grade");
        grade.composite().expect("a composite")
    };
    let lineage = ZoneProgram::HdLineage {
        uv_scale: [1.005; 2],
    };
    for mode in [
        oag_race::Mode::Zone,
        oag_race::Mode::ZoneBattle,
        oag_race::Mode::Detonator,
    ] {
        let hd = composite(VINETA_K, mode);
        assert_eq!(hd.program, lineage, "{mode:?}");
        // The frame asks this to choose the stage colours' domain: linear light here.
        assert!(!hd.scene_holds_display_values(), "{mode:?}");
    }
    for mode in [oag_race::Mode::Zone, oag_race::Mode::ZoneBattle] {
        let grade = load(&source, VINETA_K, mode).zone_grade.expect("a grade");
        let zone = grade.zone_uniform();
        // Half the stage ambient and no sun on a chunk on its Zone program.
        assert_eq!(zone.shape[3], 1.0, "{mode:?}");
        // And the whole `N.y` under the visualiser glow, off a strip nothing decodes.
        assert_eq!(zone.surface_light_cut, [0.5, 1.0, 0.5, 0.0], "{mode:?}");
        assert_eq!(zone.shape[2], 0.0, "{mode:?}");
    }
    let native = composite(ALTIMA, oag_race::Mode::Zone);
    assert!(matches!(native.program, ZoneProgram::Native { .. }));
    assert!(native.scene_holds_display_values());
}

/// Outside a Zone race nothing is graded.
#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn a_2048_time_trial_on_an_hd_circuit_carries_no_zone_grade() {
    let Some(source) = vita() else { return };
    let loaded = load(&source, VINETA_K, oag_race::Mode::TimeTrial);
    assert!(loaded.zone_grade.is_none());
}

fn omega() -> Option<PathBuf> {
    oag_testdata::image("data/images/omega-ps4-eu.pkg")
}

/// An Omega Zone race on an HD-lineage circuit: HD's title-wide table, the `.gnf` sets, the
/// surface on.
#[test]
#[ignore = "needs data/images/omega-ps4-eu.pkg"]
fn an_omega_zone_race_on_an_hd_circuit_draws_hds_zone_surface() {
    let Some(source) = omega() else { return };
    let loaded = load(&source, TECH_DE_RA, oag_race::Mode::Zone);
    assert_eq!(
        cockpit_sphere(&loaded),
        r"Data\Weapons\vr_shield_cockpit.vex"
    );
    let mut grade = loaded
        .zone_grade
        .expect("the title-wide table grades the circuit");
    assert_eq!(grade.stage_art_counts(), (15, 15));
    assert_eq!(grade.stage_scene_art_counts(), (15, 15));
    grade.show_zone(5);
    assert_eq!(grade.blend().current, 4);
    assert_eq!(grade.zone_uniform().enabled, 1.0);
    assert!(grade.composite().is_none(), "Omega's program is unread");
}

/// Omega's 2048-lineage circuits keep their own `trackZone` model, which this build passes over,
/// so no grade is laid over the circuit the original draws another way.
#[test]
#[ignore = "needs data/images/omega-ps4-eu.pkg"]
fn an_omega_2048_lineage_circuit_is_not_graded_over_its_missing_zone_model() {
    let Some(source) = omega() else { return };
    let loaded = load(&source, BRIDGE_2048, oag_race::Mode::Zone);
    assert_eq!(
        cockpit_sphere(&loaded),
        r"Data\Weapons2048\vr_shield_cockpit.vex"
    );
    assert!(loaded.zone_grade.is_none(), "{:#?}", loaded.report);
}
