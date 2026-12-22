//! Omega's hull ambient reaches the draw: an Omega circuit loads its `track.shprobes` and the two
//! weights beside it, a craft's blend is the one the original's live block showed, and a Zone
//! circuit (which ships no probe file) keeps the constant ambient.
//!
//! **`#[ignore]`d and never run in CI.** It needs the corrected Omega extraction
//! (`data/extracted/ps4`, or `$OAG_OMEGA_SOURCE`). The census over every shipped file rides
//! `omega_lightmap_ground_truth`'s pass; the HD and 2048 controls (no probes bound) are in
//! `hd_env_probes_ground_truth`.
//!
//! ```sh
//! OAG_REQUIRE_GAME_DATA=1 cargo nextest run -p oag-raceplay --run-ignored all \
//!     -E 'test(/^sh_probes_ground_truth::/)'
//! ```

use oag_raceplay as race;

fn source() -> Option<String> {
    let path = match std::env::var_os("OAG_OMEGA_SOURCE") {
        Some(path) => oag_testdata::repo_root().join(path),
        None => oag_testdata::exact("data/extracted/ps4")?,
    };
    Some(path.display().to_string())
}

fn load(track: &str) -> Option<race::Loaded> {
    let source = source()?;
    Some(
        race::load(&race::Options {
            source,
            track: Some(track.to_string()),
            team: Some("FEISAR_C1".to_string()),
            opponents: true,
            no_effects: true,
            ..race::Options::default()
        })
        .unwrap_or_else(|e| panic!("loading {track}: {e:#}")),
    )
}

/// Modesto Heights loads its 9,216 records and `K = Ks = 0.25`, the load says so, and a craft's
/// row is the blend the original's live block showed (`hull-tone.md`, "Read 1, live"): there the
/// player's block equalled `record 1388 + 0.076 * (record 1391 - record 1388)` to five decimals.
///
/// **The position is constructed, not the live one**: the live run recorded no craft position, so
/// a point on lane 2 at 0.076 along 1388 to 1391 is placed by hand and `locate` is asked what it
/// makes of it. That proves the lane bookkeeping, the weight and the blend arithmetic (within
/// `1e-4`), not the locate law at the original's own craft position. Ours' player, settled on
/// the grid, is at `(-290.6, 194.8, -291.8)`: weight 0.85 between records 1394 and 1397, the same
/// lane (records `= 2 mod 3`) and 3 units further along than the original's.
#[test]
#[ignore = "needs the corrected Omega extraction"]
fn an_omega_circuit_loads_its_probes_and_a_craft_blends_its_lane() {
    let Some(loaded) = load(r"Data\Environments\modesto_heights\track.vex") else {
        return;
    };
    let sh = loaded.probes.sh.as_ref().expect("Modesto ships shprobes");
    let oag_raceplay::sh_probes::ProbeSource::Omega { probes, k, ks } = &sh.source else {
        panic!("expected Omega probes");
    };
    assert_eq!(probes.len(), 9_216);
    assert_eq!((*k, *ks), (0.25, 0.25));
    assert!(
        loaded
            .report
            .iter()
            .any(|l| l.contains("9216 spherical-harmonic probes, weights K 0.25 / Ks 0.25")),
        "{:#?}",
        loaded.report
    );
    assert!(loaded.probes.hd.is_none(), "no HD probes beside it");

    let (a, b) = (probes.position(1388), probes.position(1391));
    let at = [
        a[0] + 0.076 * (b[0] - a[0]),
        a[1] + 0.076 * (b[1] - a[1]),
        a[2] + 0.076 * (b[2] - a[2]),
    ];
    let taps = probes.locate(at);
    assert_eq!((taps.from, taps.to), (1388, 1391));
    assert!((taps.weight - 0.076).abs() < 1e-4, "{taps:?}");
    let blend = probes.blend(taps);
    let (c, d) = (probes.coefficients(1388), probes.coefficients(1391));
    for i in 0..27 {
        let expected = c[i] + 0.076 * (d[i] - c[i]);
        assert!((blend[i] - expected).abs() < 1e-4, "coefficient {i}");
    }
    // The row the hull reads: the blend, then `(K, Ks, 1, 0)`.
    let row = sh.row(at);
    for k in 0..9 {
        assert_eq!(row[4 * k..4 * k + 3], blend[3 * k..3 * k + 3], "texel {k}");
    }
    assert_eq!(row[36..], [0.25, 0.25, 1.0, 0.0]);

    // Ours' player, started and settled on the grid, takes the same lane.
    let mut race = race::Race::start(loaded.setup, loaded.view, loaded.modules);
    for _ in 0..100 {
        race.tick(&oag_gameplay::PlayerInputs::single(Default::default()));
    }
    let taps = probes.locate(race.core.sim.ship_probe_position(0));
    assert_eq!(taps.from % 3, 2, "{taps:?}");
    assert_eq!(taps.to % 3, 2, "{taps:?}");
}

/// The Zone circuits ship no `.shprobes` (and no `(shadow)` weight): their hulls keep the
/// constant ambient and the load binds nothing.
#[test]
#[ignore = "needs the corrected Omega extraction"]
fn a_zone_circuit_binds_no_probes() {
    let Some(loaded) = load(r"Data\Environments\zone_1\track.vex") else {
        return;
    };
    assert!(loaded.probes.sh.is_none());
}

/// 2048's reflection images against the six-colour cubes of the same file: the two describe the
/// same surroundings, so a node whose cube is brighter above than below has an image brighter on
/// the side its program reads for an upward `R`. That side is the **last** rows (`v = 0.5 + 0.5
/// R.y`), and the raw texels stand at the cubes' own level, where a gamma decode leaves them at a
/// third of it (`docs/ghidra/functions/vita-2048-eu-v104/hull-colour.md`, "The reflection row").
#[test]
#[ignore = "needs data/extracted/vita/PCSF00007"]
fn a_2048_reflection_image_is_raw_and_up_is_its_last_row() {
    use oag_vex::psp2_probes::{HULL_CUBE_SCALE, Psp2Probes, REFLECTION_HEIGHT, REFLECTION_WIDTH};
    let Some(package) = oag_testdata::exact("data/extracted/vita/PCSF00007/base/PSP2/data.psarc")
    else {
        return;
    };
    let mut archive =
        oag_assets::psarc::Archive::open(&package.display().to_string()).expect("opens");
    let paths: Vec<String> = archive
        .paths()
        .iter()
        .filter(|p| p.ends_with("track.probes"))
        .take(3)
        .cloned()
        .collect();
    assert!(!paths.is_empty());
    for path in paths {
        let probes = Psp2Probes::parse(&archive.read_path(&path).expect("reads")).expect("parses");
        // Per node: the cube's up minus down, the image's last half minus its first, both means.
        let mut nodes = Vec::new();
        for node in 0..probes.len() {
            let at = probes.position(node);
            let alone = probes
                .taps(at)
                .is_some_and(|t| t.iter().any(|&(n, w)| n == node && w > 0.999));
            if !alone {
                continue;
            }
            let cube = probes.hull_cube(at);
            let level = |face: usize| cube[face].iter().sum::<f32>() / 3.0 / HULL_CUBE_SCALE;
            let image = oag_texture::gxt::decode_pvrtii_4bpp(
                probes.reflection_raw(node).expect("an image"),
                REFLECTION_WIDTH as u32,
                REFLECTION_HEIGHT as u32,
            )
            .expect("decodes");
            let half = REFLECTION_WIDTH * REFLECTION_HEIGHT / 2;
            let mean = |texels: &[[u8; 4]]| {
                let sum: f32 = texels
                    .iter()
                    .map(|t| t[..3].iter().map(|&c| f32::from(c)).sum::<f32>())
                    .sum();
                sum / (texels.len() as f32 * 3.0 * 255.0)
            };
            nodes.push((
                level(2) - level(3),
                mean(&image[half..]) - mean(&image[..half]),
                level(2) + level(3),
                mean(&image) * 2.0,
            ));
        }
        let count = nodes.len() as f32;
        assert!(count > 20.0, "{path}: {count} nodes");
        let (mx, my) = (
            nodes.iter().map(|n| n.0).sum::<f32>() / count,
            nodes.iter().map(|n| n.1).sum::<f32>() / count,
        );
        let (mut xy, mut xx, mut yy) = (0.0, 0.0, 0.0);
        for (x, y, ..) in &nodes {
            xy += (x - mx) * (y - my);
            xx += (x - mx) * (x - mx);
            yy += (y - my) * (y - my);
        }
        let correlation = xy / (xx * yy).sqrt();
        let ratio = nodes.iter().map(|n| n.3).sum::<f32>() / nodes.iter().map(|n| n.2).sum::<f32>();
        println!("{path}: {count} nodes, correlation {correlation:.3}, level {ratio:.2}");
        assert!(correlation > 0.5, "{path}: correlation {correlation}");
        assert!((0.7..1.4).contains(&ratio), "{path}: level {ratio}");
    }
}
