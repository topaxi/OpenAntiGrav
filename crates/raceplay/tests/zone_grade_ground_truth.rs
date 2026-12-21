//! A Zone race reads its title's own stage table and grades the circuit with it.
//!
//! **`#[ignore]`d and never run in CI.** It needs game content, which this
//! project does not ship. See
//! `docs/architecture/adr/0006-no-copyrighted-content.md`.
//!
//! ```sh
//! just test-data
//! # or only this file:
//! OAG_REQUIRE_GAME_DATA=1 cargo nextest run --release -p oag-raceplay \
//!     --run-ignored all -E 'test(/^zone_grade_ground_truth::/)'
//! ```
//!
//! # What this file is the evidence for
//!
//! `zone_ground_truth.rs` proves a Zone race opens the right *circuit*. This
//! one proves the escalation laid over it is the disc's: on HD/Fury's Zone
//! circuits `/data/environments/zonemodedlc3.effectsettings` reaches
//! `oag_raceplay::Loaded` through a real race load (an ordinary circuit takes
//! `zonemode.effectsettings`, `Environment_LoadRaceScene`'s split), its
//! fifteen stages are the file's own, and two adjacent stages produce two
//! visibly different fogs whose numbers are the ones the file authors - not a
//! pair this test made up.
//!
//! # What is deliberately not asserted
//!
//! **Nothing about when HD's own stage changes.** HD/Fury's Zone stage index
//! comes from a per-craft field (`craftArray[n]->+0x640`) whose writer is not
//! found, so an HD race still rests on stage `0` and the HD tests below drive
//! the stage by hand to check the plumbing. **2048 is different**: its
//! zone-number ladder *is* recovered
//! (`oag_2048::race::ZONE_STAGES`), and the last test in this file drives a
//! real 2048 table through it, asserting the disc's own colours at the
//! recovered band boundaries. See `oag_raceplay::zone_grade`'s module docs.

use std::path::{Path, PathBuf};

use oag_raceplay as race;

/// One image, or `None` with a printed reason when it is not present.
fn image(name: &str) -> Option<PathBuf> {
    oag_testdata::image(name)
}

fn load(mode: oag_race::Mode) -> Option<race::Loaded> {
    load_on(mode, None)
}

fn load_on(mode: oag_race::Mode, track: Option<&str>) -> Option<race::Loaded> {
    let path = image("data/images/hdfury-ps3-eu-dec.iso")?;
    Some(
        race::load(&race::Options {
            source: path.display().to_string(),
            class: "VENOM".to_string(),
            mode,
            track: track.map(str::to_string),
            ..race::Options::default()
        })
        .expect("loading the race"),
    )
}

/// Whether the load report names `entry` as the table the Zone colour grade came from.
fn graded_from(loaded: &race::Loaded, entry: &str) -> bool {
    let line = format!("{entry}: the Zone colour grade");
    loaded.report.iter().any(|l| l.starts_with(&line))
}

/// **The table reaches a real race load**, with the ladder the file names, and
/// the load report says so.
#[test]
#[ignore = "needs a disc image in data/images/"]
fn an_hd_zone_race_loads_the_titles_own_stage_table() {
    let Some(loaded) = load(oag_race::Mode::Zone) else {
        return;
    };
    for line in &loaded.report {
        println!("{line}");
    }
    let grade = loaded
        .zone_grade
        .as_ref()
        .expect("HD ships /data/environments/zonemodedlc3.effectsettings");
    // Fifteen stages, `0` through `14` - `Start` to `Supersonic`.
    assert_eq!(grade.last_stage(), 14);
    // **And the race opens on stage 1, not stage 0.** `Start` is the pre-race
    // state: it authors a flat black `Track.Base Colour` where `Sub Venom`
    // authors the cyan the original visibly shows at a start line. Opening on
    // `Start` is what this port did until 2026-08-31, and it drew a black
    // scene where the original draws cyan.
    //
    // This asserts the *opening* stage, which is inferred - see
    // `race::load::environment::ZONE_OPENING_STAGE` for the three sources.
    // What advances the stage during the race is still unrecovered on this
    // title, so nothing here asserts movement.
    assert_eq!(grade.blend().current, 1);
    assert_eq!(grade.blend().requested, 1);
    // Shown whole rather than fading up out of `Start`.
    assert_eq!(grade.blend().weight, 1.0);
    assert!(
        loaded
            .report
            .iter()
            .any(|line| line.contains("the Zone colour grade")),
        "the load report should say what it read"
    );
}

/// **All fifteen per-stage Zone textures decode off the disc, and they are
/// fifteen different pictures.**
///
/// The distinctness is the point: HD ships *two* fifteen-entry sets, and the
/// one the obvious publisher binds is fifteen byte-identical flat whites. This
/// asserts the port loaded the other one - `zonemodetrack{0..14}.gtf` - by
/// checking that no two stages carry the same texels. A regression that
/// re-pointed the loader at the general set would pass every other test in
/// this file and fail this one.
#[test]
#[ignore = "needs a disc image in data/images/"]
fn all_fifteen_per_stage_zone_textures_decode_and_differ() {
    let Some(loaded) = load(oag_race::Mode::Zone) else {
        return;
    };
    let mut grade = loaded.zone_grade.expect("the table loads");
    let (decoded, numbered) = grade.stage_art_counts();
    assert_eq!(numbered, 15, "HD numbers fifteen stages of texture");
    assert_eq!(decoded, 15, "every one of them decodes");

    let mut seen: Vec<Vec<u8>> = Vec::new();
    for stage in 0..=grade.last_stage() {
        grade.request_stage(stage);
        grade.commit();
        let art = grade
            .stage_art()
            .unwrap_or_else(|| panic!("stage {stage} has a texture"));
        // 256x256 on every stage, per the set's own header.
        assert_eq!((art.width, art.height), (256, 256), "stage {stage} size");
        let texels = art
            .to_rgba()
            .unwrap_or_else(|| panic!("stage {stage} decodes to pixels"))
            .into_owned();
        assert!(
            !seen.contains(&texels),
            "stage {stage} repeats an earlier stage's texture - the flat-white \
             'general' set was loaded instead of the 'track' set"
        );
        seen.push(texels);
    }
}

/// **Two adjacent stages grade the circuit differently, off the file's own
/// numbers.** `Start` authors no fog of its own and leaves the circuit's
/// standing; `Sub Venom` authors the cyan the file states, at the density the
/// file states.
#[test]
#[ignore = "needs a disc image in data/images/"]
fn two_stages_of_the_real_table_produce_two_different_fogs() {
    let Some(loaded) = load(oag_race::Mode::Zone) else {
        return;
    };
    let mut grade = loaded.zone_grade.expect("the table loads");
    // The circuit's own fog, whatever this circuit authors - the thing a stage
    // lays over. A `zone_N` circuit authors one; if it ever stops, this test
    // says so rather than silently comparing two `None`s.
    let base = loaded.authored_fog.expect("a zone_N circuit fogs");

    // Driven to `Start` explicitly: a race opens on stage 1 now, because
    // `Start` is the pre-race state. It is still the stage that proves a
    // zero-density stage draws no fog, the circuit's own fog included.
    grade.request_stage(0);
    grade.commit();
    grade.set_weight(1.0);
    let start = grade.fog(Some(base)).expect("stage 0 authors its own fog");
    assert_eq!(
        start.enabled, 0.0,
        "Start authors Fog density 0, so there is no fog"
    );

    grade.request_stage(1);
    assert!(grade.commit());
    grade.set_weight(1.0);
    let sub_venom = grade.fog(Some(base)).expect("stage 1 authors its own");
    // Straight out of `/data/environments/zonemodedlc3.effectsettings`, the
    // table a `zone_N` circuit takes:
    // `"1 Sub Venom.Lighting.Fog colour"=0.000000 1.733333 2.000000 0.000000`
    // and `"1 Sub Venom.Lighting.Fog density"=0.002000`.
    assert_eq!(sub_venom.colour, [0.0, 1.733_333, 2.0]);
    assert_eq!(sub_venom.density, 0.002);
    assert_ne!(
        sub_venom.colour, base.colour,
        "a stage change has to be visible, or the table is doing nothing"
    );
    assert_eq!(sub_venom.enabled, 1.0, "Sub Venom's fog is drawn");

    // Halfway between them is halfway between the two authored colours - the
    // recovered cross-fade, on real data.
    grade.set_weight(0.5);
    let half = grade.fog(Some(base)).expect("still over zero density");
    assert_eq!(half.colour, [0.0, 1.733_333 / 2.0, 1.0]);
}

/// **A stage recolours the circuit's rig without aiming it.** The schema has no
/// `Sun direction` key, so a graded rig keeps the circuit's own direction and
/// takes the stage's own ambient.
#[test]
#[ignore = "needs a disc image in data/images/"]
fn a_stage_tints_the_circuits_own_light_rig() {
    let Some(loaded) = load(oag_race::Mode::Zone) else {
        return;
    };
    let mut grade = loaded.zone_grade.expect("the table loads");
    let base = loaded.light;
    grade.request_stage(1);
    grade.commit();
    grade.set_weight(1.0);
    let lit = grade.light(base);
    assert_eq!(lit.direction, base.direction, "the circuit aims the sun");
    // `zonemodedlc3`'s `"1 Sub Venom.Lighting.Constant Ambient Colour"=1.100000 x3`.
    assert_eq!(lit.ambient, [1.1, 1.1, 1.1]);
}

/// **On a Zone circuit the hull's sun is the DLC3 table's.** HD loads
/// `zonemodedlc3.effectsettings` when the race's track id is `25_Track`..`28_Track`
/// (`Environment_LoadRaceScene`, `0x003f4084`-`0x003f51b8`), and its stage 3 `Sun colour`
/// is the `directionalLight0Colour` read live on RPCS3 in a `zone_1` race at `Sub Flash`:
/// `(1.144, 1.091, 1.906)`. The base table authors `1 1 1` there, which is what this port
/// fed until 2026-11-01 and why its Zone hull read darker and whiter than the original's.
#[test]
#[ignore = "needs a disc image in data/images/"]
fn a_zone_circuit_lights_the_hull_with_the_dlc3_sun() {
    let Some(loaded) = load(oag_race::Mode::Zone) else {
        return;
    };
    assert!(
        graded_from(&loaded, "/data/environments/zonemodedlc3.effectsettings"),
        "a zone_N circuit takes the DLC3 table: {:?}",
        loaded.report
    );
    let mut grade = loaded.zone_grade.expect("the table loads");
    let base = loaded.light;
    grade.request_stage(3);
    grade.commit();
    grade.set_weight(1.0);
    let lit = grade.light(base);
    // `"3 Sub Flash.Lighting.Sun colour"=1.143733 1.091405 1.906221 0.000000`.
    assert_eq!(lit.sun, [1.143_733, 1.091_405, 1.906_221]);
}

/// **An ordinary circuit raced in Zone keeps the title-wide table.** The other half of
/// `Environment_LoadRaceScene`'s split: a track id that is not `25_Track`..`28_Track`
/// loads `zonemode.effectsettings`, whose stage 3 sun is `1 1 1`.
#[test]
#[ignore = "needs a disc image in data/images/"]
fn an_ordinary_circuit_in_zone_keeps_the_base_table() {
    let Some(loaded) = load_on(oag_race::Mode::Zone, Some(oag_hd::race::DEFAULT_TRACK)) else {
        return;
    };
    assert!(
        graded_from(&loaded, "/data/environments/zonemode.effectsettings"),
        "an ordinary circuit takes the base table: {:?}",
        loaded.report
    );
    let mut grade = loaded.zone_grade.expect("the table loads");
    grade.request_stage(3);
    grade.commit();
    grade.set_weight(1.0);
    assert_eq!(grade.light(loaded.light).sun, [1.0, 1.0, 1.0]);
}

/// **Only Zone reads it.** A single race on the same title loads no grade at
/// all, which is what keeps a table meant for one mode out of the other three.
#[test]
#[ignore = "needs a disc image in data/images/"]
fn a_race_outside_zone_loads_no_grade() {
    let Some(loaded) = load(oag_race::Mode::SingleRace) else {
        return;
    };
    assert!(loaded.zone_grade.is_none());
}

/// **The 2048 branch resolves against a real 2048 source, not just against a
/// hand-written path.** Its table sits beside the circuit rather than at a
/// title-wide entry, and its `DEFAULT_TRACK` is spelled with backslashes and a
/// capital `Data` where the shipped entry is lowercase with forward slashes -
/// so this is a check that the sibling rewrite plus the archive's own fold
/// actually reach the file, which is the one thing an HD-only test cannot say.
#[test]
#[ignore = "needs the decrypted Vita package in data/extracted/vita/"]
fn the_2048_branch_resolves_its_per_circuit_table() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join("data/extracted/vita/PCSF00007/base");
    if !path.exists() {
        assert!(
            std::env::var_os("OAG_REQUIRE_GAME_DATA").is_none(),
            "OAG_REQUIRE_GAME_DATA is set but {} is missing",
            path.display()
        );
        println!("skipping: {} not present", path.display());
        return;
    }
    let mut archives = oag_2048::open(&path.display().to_string()).expect("opening 2048");
    let palette = oag_2048::race::DEFAULTS
        .zone_palette
        .expect("2048 ships a table");
    let name = palette
        .entry_for(oag_2048::race::DEFAULT_TRACK)
        .expect("the circuit's own directory");
    let blob = archives
        .read_name(&name)
        .unwrap_or_else(|e| panic!("{name}: {e}"));
    let text = String::from_utf8(blob).expect("UTF-8");
    let table = oag_tables::effectsettings::EffectSettings::parse(&text).expect("it parses");
    // 2048's own thirteen-stage ladder: HD's fifteen with `Sub Venom` and
    // `Venom` dropped.
    assert_eq!(table.stages.len(), 13);
    assert_eq!(table.stages[&0].name, "Start");
    assert_eq!(table.stages[&12].name, "Supersonic");
}

/// **The recovered ladder moves a real 2048 table, at the recovered zone
/// boundaries, to the colours the disc itself authors.**
///
/// This is the end-to-end check that separates "the plumbing works when driven
/// by hand" from "a race escalates on its own": nothing here picks a stage.
/// Every stage comes from `ZONE_STAGES::stage_for`, which is
/// `Hud_UpdateZoneSpeedClassWidget`'s own `0x11 - i` against the seventeen
/// thresholds read out of `0x8151faf8`.
#[test]
#[ignore = "needs the decrypted Vita package in data/extracted/vita/"]
fn a_2048_zone_race_escalates_on_the_recovered_ladder() {
    let Some(mut archives) = open_2048() else {
        return;
    };
    let palette = oag_2048::race::DEFAULTS
        .zone_palette
        .expect("2048 ships a table");
    let name = palette
        .entry_for(oag_2048::race::DEFAULT_TRACK)
        .expect("the circuit's own directory");
    let text = String::from_utf8(archives.read_name(&name).expect("the table")).expect("UTF-8");
    let table = oag_tables::effectsettings::EffectSettings::parse(&text).expect("it parses");
    let mut grade = race::zone_grade::ZoneGrade::new(
        name,
        table,
        oag_2048::race::DEFAULTS.zone_stages,
        Vec::new(),
        Vec::new(),
    )
    .expect("it names stages");

    // A race *opens* on stage 1, not on `Start`: zone 0 matches the table's
    // last record (threshold `0`), which is class 1.
    assert!(grade.show_zone(0));
    assert_eq!(grade.blend().current, 1);
    let opening = grade.palette();

    // Every band boundary the thresholds state, and nothing between them.
    let boundaries = [
        (0u16, 1u32),
        (1, 1),
        (2, 2),
        (8, 2),
        (9, 3),
        (16, 3),
        (17, 4),
        (33, 5),
        (40, 6),
        (70, 12),
        // Past the file's own last row the clamp holds, exactly as
        // `Zone_UpdateStage` clamps to `0xc` against this same thirteen-stage
        // table.
        (90, 12),
        (200, 12),
    ];
    for (zone, expected) in boundaries {
        grade.show_zone(zone);
        assert_eq!(
            grade.blend().current,
            expected,
            "zone {zone} should show stage {expected}"
        );
    }

    // And the picture really differs, in the file's own numbers. Straight out
    // of `ZoneMode2048.effectSettings`:
    //   "Zone 1 Sub Flash.Fog.Environment Fog Colour"=0.592157 x3 0.001500
    //   "Zone 12 Supersonic.Fog.Environment Fog Colour"
    //       =0.129412 0.968627 1.000000 0.002500
    // The fourth lane is the density this file has no separate key for - see
    // `oag_tables::effectsettings::key::ENVIRONMENT_FOG_COLOUR_2048`.
    assert_eq!(opening.fog_colour, Some([0.592_157; 3]));
    assert_eq!(opening.fog_density, Some(0.001_5));
    grade.show_zone(70);
    let top = grade.palette();
    assert_eq!(top.fog_colour, Some([0.129_412, 0.968_627, 1.0]));
    assert_eq!(top.fog_density, Some(0.002_5));
    assert_ne!(
        (opening.fog_colour, opening.fog_density),
        (top.fog_colour, top.fog_density),
        "stage 1 and stage 12 must not author the same fog"
    );
}

/// **The Flash stage's `Colour 7` and the Zone light reach the uniform, off the real table.**
/// `Zone_Colour7` is the material default yellow `(1, 1, 0)`; the stage authors
/// `"Zone 2 Flash.Colour 7.Colour"=1.000000 0.035294 0.125490` and `.Emissive=0.100000`, which
/// is what the original's Zone frame draws (a red tower sphere, not yellow slabs).
#[test]
#[ignore = "needs the decrypted Vita package in data/extracted/vita/"]
fn a_2048_zone_race_publishes_the_flash_stages_zone_colours() {
    let Some(mut archives) = open_2048() else {
        return;
    };
    let palette = oag_2048::race::DEFAULTS
        .zone_palette
        .expect("2048 ships a table");
    let name = palette
        .entry_for(oag_2048::race::DEFAULT_TRACK)
        .expect("the circuit's own directory");
    let text = String::from_utf8(archives.read_name(&name).expect("the table")).expect("UTF-8");
    let table = oag_tables::effectsettings::EffectSettings::parse(&text).expect("it parses");
    let mut grade = race::zone_grade::ZoneGrade::new(
        name,
        table,
        oag_2048::race::DEFAULTS.zone_stages,
        Vec::new(),
        Vec::new(),
    )
    .expect("it names stages");
    // Zone 5 is class 2, `Flash` (`2048`'s own HUD reads FLASH there).
    grade.show_zone(5);
    assert_eq!(grade.blend().current, 2);
    let zone = grade.zone_uniform();
    assert_eq!(zone.stage_colours[6], [1.0, 0.035_294, 0.125_49, 0.1]);
    assert_eq!(zone.stage_colours[0][3], 0.2, "Colour 1's emissive");
    // `Zone 2 Flash.Background.Diffuse Colour`, `Zone_Background` of the pixelated surfaces.
    assert_eq!(zone.background, [0.411_765, 0.403_922, 0.537_255, 0.0]);
    assert_eq!(zone.stage_light[0], [0.603_922, 0.588_235, 0.588_235, 1.0]);
    assert_eq!(zone.stage_light[1][..3], [0.984_314; 3]);
}

/// **2048 samples its Zone track skins with the mip filter off, so each binds one level.**
///
/// HD's ported circuits take the fifteen `zoneModeTrack<n>.gxt`. Drop
/// `ZoneStageTextures::track_single_level` and the upload synthesises a box chain
/// under each, which reads `mip_count: None` here.
#[test]
#[ignore = "needs the unpacked 2048 packages in data/extracted/"]
fn a_2048_zone_race_binds_its_track_skins_from_one_level() {
    let Some(path) = oag_testdata::exact("data/extracted/vita/PCSF00007") else {
        return;
    };
    let loaded = race::load(&race::Options {
        no_effects: true,
        source: path.display().to_string(),
        class: "VENOM".to_string(),
        mode: oag_race::Mode::Zone,
        track: Some(r"data\art\published\DLC1\environments\Vineta_K\track.vex".to_string()),
        ..race::Options::default()
    })
    .expect("loading a 2048 Zone race");
    let mut grade = loaded.zone_grade.expect("the fallback table loads");
    assert_eq!(grade.stage_art_counts(), (15, 15));
    for stage in 0..=grade.last_stage() {
        grade.request_stage(stage);
        grade.commit();
        let art = grade.stage_art_pair();
        let track = art.track.expect("a track skin");
        assert_eq!(track.mip_count, Some(1), "stage {stage}: {}", track.label);
        let general = art.scene.expect("a general set texture");
        assert_eq!(
            general.mip_count, None,
            "stage {stage}: the general set's sampler was not read"
        );
    }
}

/// The base Vita package, or `None` with a printed reason.
fn open_2048() -> Option<oag_assets::Archives> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join("data/extracted/vita/PCSF00007/base");
    if !path.exists() {
        assert!(
            std::env::var_os("OAG_REQUIRE_GAME_DATA").is_none(),
            "OAG_REQUIRE_GAME_DATA is set but {} is missing",
            path.display()
        );
        println!("skipping: {} not present", path.display());
        return None;
    }
    Some(oag_2048::open(&path.display().to_string()).expect("opening 2048"))
}

/// **The Zone shader's own parameters assemble off the disc, and they come
/// from the half of HD's paired publication whose textures this build binds.**
///
/// `Texture U/V scale` are the two title-wide, prefix-free keys
/// `Environment_RegisterStageSchema` (`0x003d0b98`) registers straight into
/// shader parameter 52 - `zoneColourTint.xy`. `Track.Texture Colour` is what
/// `Environment_UpdateStageBlend` (`0x003da540`) copies into
/// `zoneEffectInner`/`zoneEffectOuter` **in the block that also binds the
/// `zoneModeTrack*` textures**, which are the ones this build loads. Both are
/// read here off the real file, not from a constant this test carries.
///
/// **Both halves travel, each with its own colours.** `Start` authors the
/// two in opposite corners - `Scene.Texture Colour` pure black against
/// `Track.Texture Colour` at `9.0` - so a regression that filled either
/// group from the other's keys would draw the environment lit or the road
/// dark where the disc draws a dark environment around a lit road, and only
/// this pair catches it. Which chunk reads which is the chunk's own
/// render-block bit, asserted in `crates/rcs/tests/rcsmodel_ground_truth.rs`.
#[test]
#[ignore = "needs a disc image in data/images/"]
fn the_zone_shader_parameters_come_from_the_half_whose_textures_are_bound() {
    // On an ordinary circuit, which takes `zonemode.effectsettings`, the table
    // the numbers below are quoted from; a `zone_N` circuit takes the DLC3 one.
    let Some(loaded) = load_on(oag_race::Mode::Zone, Some(oag_hd::race::DEFAULT_TRACK)) else {
        return;
    };
    let mut grade = loaded.zone_grade.expect("the table loads");

    // `Start` is driven to explicitly: a race no longer *opens* on it, because
    // it is the pre-race state and the original visibly is not on it at a
    // start line. It is still the stage worth asserting here - it is where the
    // `Scene`/`Track` halves sit in opposite corners.
    grade.request_stage(0);
    grade.commit();
    grade.set_weight(1.0);
    assert_eq!(grade.blend().current, 0);
    let start = grade.zone_uniform();
    // `"Texture U scale"=1.000000` / `"Texture V scale"=1.000000`, the only
    // two keys in the file with no stage prefix at all.
    assert_eq!(start.uv_scale, [1.0, 1.0], "zoneColourTint.xy off the file");
    assert_eq!(
        start.enabled, 1.0,
        "every input resolved, so the term is switched on"
    );
    // `"0 Start.Track.Texture Colour"=9.000000 9.000000 9.000000`, against
    // `"0 Start.Scene.Texture Colour"=0.000000 0.000000 0.000000`.
    assert_eq!(start.track.effect, [9.0, 9.0, 9.0, 0.0]);
    assert_eq!(
        start.scene.effect,
        [0.0, 0.0, 0.0, 0.0],
        "Start's Scene half is black: a dark environment around a lit road"
    );
    // `"0 Start.Scene.Base Colour"` and its highlight, the scene group's own
    // rim summands, come from the Scene keys and not the Track ones.
    assert_eq!(
        start.scene.base_alt[..3],
        grade.palette().scene_base_colour.unwrap_or([0.0; 3]),
        "the scene group's rim colour is the Scene key"
    );
    assert_eq!(
        start.track.base_alt[..3],
        grade.palette().track_base_colour.unwrap_or([0.0; 3]),
        "the track group's rim colour is the Track key"
    );

    // `"1 Sub Venom.Track.Texture Colour"=4.584567 6.537755 6.917541`,
    // `"1 Sub Venom.Track.EQ brightness"=20.000000`.
    grade.request_stage(1);
    assert!(grade.commit());
    let sub_venom = grade.zone_uniform();
    assert_eq!(sub_venom.uv_scale, [1.0, 1.0]);
    assert_eq!(
        sub_venom.track.effect,
        [4.584_567, 6.537_755, 6.917_541, 20.0],
        "the stage's own Track.Texture Colour, and the disc's own glow drive \
         scalar now that mesh.wgsl's zone_glow draws it"
    );
    // `"1 Sub Venom.Scene.Texture Colour"=0.721569 0.909804 0.964706`,
    // `"1 Sub Venom.Scene.EQ brightness"=20.000000` - the showing stage's
    // own, unblended, on the same terms as the track group below.
    assert_eq!(
        sub_venom.scene.effect,
        [0.721_569, 0.909_804, 0.964_706, 20.0],
        "the scene group's effect is Scene.Texture Colour with Scene.EQ brightness in .w"
    );
    assert_ne!(
        sub_venom.scene.effect[..3],
        sub_venom.track.effect[..3],
        "the two groups author different colours on Sub Venom"
    );

    // **The unblended stage, not the cross-fade.** `commit` zeroes the weight,
    // so `palette()` here reads stage 0's - and the Zone parameters must not,
    // because the original hands the shader both stages separately and picks
    // between them with a sphere test rather than mixing them.
    assert_eq!(grade.blend().weight, 0.0);
    assert_eq!(
        grade.palette().track_texture_colour,
        Some([9.0, 9.0, 9.0]),
        "the colour-space cross-fade is at stage 0's end"
    );
    assert_ne!(
        sub_venom.track.effect[0], 9.0,
        "zoneEffect must read the showing stage itself, not the cross-fade"
    );

    // Every one of the fifteen stages carries a texture and a track colour, so
    // `enabled` never drops - and none of the fifteen is black, which is why
    // an HD Zone race resting on stage 0 still shows something.
    for stage in 0..=grade.last_stage() {
        grade.request_stage(stage);
        grade.commit();
        let uniform = grade.zone_uniform();
        assert_eq!(uniform.enabled, 1.0, "stage {stage} has all three inputs");
        assert_ne!(
            uniform.track.effect[..3],
            [0.0; 3],
            "stage {stage} authors a Track.Texture Colour that draws"
        );
    }
}

/// **A title with no `.effectSettings` Zone table draws no Zone recolour**,
/// and says so rather than reaching for HD's numbers.
///
/// Wipeout Pulse ships no such table, so its Zone race has no grade at all and
/// the scene's Zone uniform stays at its all-zero default - which is the
/// identity on every albedo.
#[test]
#[ignore = "needs a disc image in data/images/"]
fn a_title_with_no_zone_table_leaves_every_albedo_alone() {
    let Some(path) = image("data/images/pulse-psp-eu.chd") else {
        return;
    };
    let loaded = race::load(&race::Options {
        source: path.display().to_string(),
        class: "VENOM".to_string(),
        mode: oag_race::Mode::Zone,
        ..race::Options::default()
    })
    .expect("loading the race");
    assert!(
        loaded.zone_grade.is_none(),
        "Pulse ships no .effectSettings table"
    );
    let zone = oag_mesh_render::mesh_render::Zone::default();
    assert_eq!(zone.enabled, 0.0, "so nothing is added to any albedo");
}

/// Every native 2048 circuit authors, for all its stages, what its Zone race is painted and
/// outlined with, and the light its surfaces take. Fails on a key misspelt or read off one
/// circuit alone.
#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn every_native_2048_circuit_authors_its_paint_its_edges_and_its_light() {
    let Some(mut archives) = open_2048() else {
        return;
    };
    for circuit in [
        "altima",
        "arena",
        "bridge",
        "cathedral",
        "mall",
        "park",
        "sol",
        "square",
        "subway",
        "tower",
    ] {
        let name = format!(
            r"Data\art\published\environments\{circuit}\{}",
            oag_2048::race::ZONE_PALETTE
        );
        let text = String::from_utf8(archives.read_name(&name).expect(&name)).expect("text");
        let table = oag_tables::effectsettings::EffectSettings::parse(&text).expect(&name);
        for &stage in table.stages.keys() {
            assert!(table.zone_paint(stage).is_some(), "{name} {stage}: paint");
            assert!(table.zone_edge(stage).is_some(), "{name} {stage}: edge");
            assert!(
                table.zone_cube(stage).is_some(),
                "{name} {stage}: cube ramp"
            );
            if circuit == "tower" {
                println!("{stage} {:?}", table.zone_cube(stage));
            }
        }
        assert!(
            !table.stages.is_empty() && table.zone_lighting().is_some(),
            "{name}"
        );
        assert!(table.zone_luminance().is_some(), "{name}");
    }
}
