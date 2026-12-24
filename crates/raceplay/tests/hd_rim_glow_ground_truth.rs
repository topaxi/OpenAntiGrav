//! Wipeout HD's two rim-shaded weapon glows, routed off their own programs.
//!
//! **`#[ignore]`d and never run in CI.** It needs game content, which this
//! project does not ship. See
//! `docs/architecture/adr/0006-no-copyrighted-content.md`.
//!
//! ```sh
//! OAG_REQUIRE_GAME_DATA=1 cargo nextest run -p oag-raceplay --run-ignored all \
//!     -E 'test(/^hd_rim_glow_ground_truth::/)'
//! ```
//!
//! What `docs/rendering/hd-unlit-programs.md` claims of the disc, pinned:
//! the LeachBall's glow material earns `slots::RIM_GLOW`, the Plasma head's
//! earns `slots::RIM_EDGE`, the bloomring stays on the plain emissive path,
//! and the inline sphere these three share now reads a real, varying `Uv1`
//! rather than the colour bytes behind it.

use oag_mesh_render::mesh_render::encode::Program;
use std::path::{Path, PathBuf};

use oag_mesh::mesh::{self, slots};

const PS3_IMAGE: &str = "hdfury-ps3-eu-dec.iso";

fn image() -> Option<PathBuf> {
    oag_testdata::image(PS3_IMAGE)
}

/// Builds a weapon model with its materials and textures read through the
/// race's own `oag_assets::Archives` for Wipeout HD - the same precedence
/// `race::load` gets, which decides which of the LeachBall glow material's
/// two differing copies (`DATA00`'s, `DATA02`'s) is the one drawn.
fn build(image: &Path, path: &str) -> mesh::Model {
    let mut archives = oag_assets::Archives::open(&image.to_string_lossy(), oag_hd::TITLE)
        .expect("the archives open");
    let data = archives.read_name(path).expect("the .vex reads");
    let sibling = mesh::rcs::sibling_name(path).expect("a PS3 .vex names its .rcsmodel");
    let geometry = archives
        .read_name(&sibling)
        .expect("an .rcsmodel beside it");
    let (mut model, _) = mesh::rcs::build_scene(
        path,
        &data,
        &geometry,
        &mut |name| archives.read_name(name).ok(),
        Default::default(),
    )
    .expect("the scene builds");
    // The role bits these tests read are the ones the renderer is handed.
    oag_mesh_render::mesh_render::encode::lower(&mut model);
    model
}

/// The copy the race serves is `DATA00`'s - the one whose program bakes the
/// `0.9` `rim_glow` matches. Its length alone tells the two apart.
#[test]
#[ignore = "needs a decrypted PS3 disc image in data/images"]
fn the_race_serves_the_data00_copy_of_the_leachball_glow_material() {
    let Some(image) = image() else { return };
    let mut archives = oag_assets::Archives::open(&image.to_string_lossy(), oag_hd::TITLE)
        .expect("the archives open");
    let blob = archives
        .read_name("/data/weapons/materials/hd_leachbeam_ball_glow.rcsmaterial")
        .expect("the material reads");
    assert_eq!(
        blob.len(),
        28_368,
        "DATA00's copy is 28,368 bytes, DATA02's 29,984"
    );
}

fn roles(model: &mesh::Model) -> Vec<u32> {
    model
        .transparent_draws
        .iter()
        .chain(&model.draws)
        .map(|draw| model.vertices[model.indices[draw.range.start as usize] as usize].slots)
        .collect()
}

#[test]
#[ignore = "needs a decrypted PS3 disc image in data/images"]
fn the_leachball_glows_through_its_own_program_and_its_ring_stays_emissive() {
    let Some(image) = image() else { return };
    let model = build(&image, "/data/weapons/hd_leachbeam_ball_bloomring.vex");
    let roles = roles(&model);
    assert_eq!(roles.len(), 2, "the sphere and the ring");
    let glowing = roles.iter().filter(|r| *r & slots::RIM_GLOW != 0).count();
    assert_eq!(glowing, 1, "exactly the sphere: {roles:x?}");
    for r in &roles {
        assert_eq!(r & slots::RIM_EDGE, 0, "{r:#x}");
        if r & slots::RIM_GLOW == 0 {
            assert_eq!(r & slots::EMISSIVE, slots::EMISSIVE, "the ring: {r:#x}");
        }
    }
}

#[test]
#[ignore = "needs a decrypted PS3 disc image in data/images"]
fn the_plasma_head_earns_rim_edge_and_its_inline_sphere_reads_a_real_uv() {
    let Some(image) = image() else { return };
    let model = build(&image, "/data/weapons/hd_plasma_ball.vex");
    let roles = roles(&model);
    assert!(!roles.is_empty());
    for r in &roles {
        assert_eq!(r & slots::RIM_EDGE, slots::RIM_EDGE, "{r:#x}");
        assert_eq!(r & slots::RIM_GLOW, 0, "{r:#x}");
    }
    // The stride-18 inline chunk's tail is `ff ff ff cc`; before the fix
    // every coordinate was that read as two NaN halves, zeroed on emit.
    let (lo, hi) = model
        .vertices
        .iter()
        .fold((f32::MAX, f32::MIN), |(lo, hi), v| {
            (lo.min(v.texcoord[0]), hi.max(v.texcoord[0]))
        });
    assert!(hi - lo > 0.9, "u spans {lo}..{hi}");
}

/// The Plasma explosion's ring and halo each earn their own clock-scroll bit
/// (and none of the rim bits), off their own `UV_offset` programs; the
/// sphere's lit program earns `PLASMA_SPHERE`.
#[test]
#[ignore = "needs a decrypted PS3 disc image in data/images"]
fn the_explosion_ring_and_halo_earn_their_clock_scroll_bits() {
    let Some(image) = image() else { return };
    for (path, bit, other) in [
        (
            "/data/weapons/hd_plasma_ring.vex",
            slots::CLOCK_SCROLL_RING,
            slots::CLOCK_SCROLL_HALO,
        ),
        (
            "/data/weapons/hd_plasma_halo.vex",
            slots::CLOCK_SCROLL_HALO,
            slots::CLOCK_SCROLL_RING,
        ),
    ] {
        let roles = roles(&build(&image, path));
        assert!(!roles.is_empty(), "{path}");
        for r in &roles {
            assert_eq!(r & bit, bit, "{path}: {r:#x}");
            assert_eq!(r & other, 0, "{path}: {r:#x}");
            assert_eq!(r & (slots::RIM_GLOW | slots::RIM_EDGE), 0, "{path}: {r:#x}");
        }
    }
    // The sphere's lit program is the one shape with three samplers: it earns its own
    // pair, compared under the four weapon bits like the ring and the halo.
    let sphere = roles(&build(&image, "/data/weapons/hd_plasma_sphere.vex"));
    assert!(!sphere.is_empty());
    for r in sphere {
        assert_eq!(
            r & slots::WEAPON_PROGRAM_BITS,
            slots::PLASMA_SPHERE,
            "the sphere: {r:#x}"
        );
    }
    for (path, bit) in [
        ("/data/weapons/hd_plasma_ring.vex", slots::CLOCK_SCROLL_RING),
        ("/data/weapons/hd_plasma_halo.vex", slots::CLOCK_SCROLL_HALO),
    ] {
        for r in roles(&build(&image, path)) {
            assert_eq!(r & slots::WEAPON_PROGRAM_BITS, bit, "{path}: {r:#x}");
        }
    }
}

/// The ring's and the halo's programs take their colour off the vertex, which neither
/// chunk declares: the ring's two inline fields (violet, alpha 0 at the rim to 0.85) and
/// the halo's one (violet and clear at the rim, white and opaque at the centre) ride the
/// vertex. Without them the ring drew white at full alpha and the halo white.
#[test]
#[ignore = "needs a decrypted PS3 disc image in data/images"]
fn the_explosion_ring_and_halo_carry_their_inline_vertex_colours() {
    let Some(image) = image() else { return };
    let range = |path: &str| {
        let model = build(&image, path);
        assert!(!model.vertices.is_empty(), "{path}");
        model
            .vertices
            .iter()
            .fold(([f32::MAX; 4], [f32::MIN; 4]), |(mut lo, mut hi), v| {
                let c = [v.colour[0], v.colour[1], v.colour[2], v.sun_mask];
                for i in 0..4 {
                    lo[i] = lo[i].min(c[i]);
                    hi[i] = hi[i].max(c[i]);
                }
                (lo, hi)
            })
    };
    let (lo, hi) = range("/data/weapons/hd_plasma_ring.vex");
    assert!(
        lo[1] < 0.2 && hi[1] > 0.9,
        "the ring's green runs {lo:?}..{hi:?}"
    );
    assert!(
        lo[3] == 0.0 && (hi[3] - 0.855).abs() < 0.01,
        "its alpha {lo:?}..{hi:?}"
    );
    let (lo, hi) = range("/data/weapons/hd_plasma_halo.vex");
    assert!(
        lo[1] < 0.25 && hi[1] == 1.0,
        "the halo's green runs {lo:?}..{hi:?}"
    );
    assert!(lo[3] == 0.0 && hi[3] == 1.0, "its alpha {lo:?}..{hi:?}");
}

/// The Bomb's detonation models: the fireball and its white core earn
/// `BOMB_FIRE` (the two rim bits *together*), the shockwaves `BOMB_SHOCK`
/// (the two clock-scroll bits together), and the bloomring stays on the plain
/// emissive path. Pairs, so no single-bit test in the shader or the loader
/// reads them as the LeachBall, the Plasma head or the explosion ring.
#[test]
#[ignore = "needs a decrypted PS3 disc image in data/images"]
fn the_bomb_blast_models_earn_their_paired_bits() {
    let Some(image) = image() else { return };
    for path in [
        "/data/weapons/hd_bomb_sphere.vex",
        "/data/weapons/hd_bomb_sphere_white.vex",
    ] {
        let roles = roles(&build(&image, path));
        assert!(!roles.is_empty(), "{path}");
        for r in &roles {
            assert_eq!(r & slots::BOMB_FIRE, slots::BOMB_FIRE, "{path}: {r:#x}");
            assert_eq!(r & slots::BOMB_SHOCK, 0, "{path}: {r:#x}");
        }
    }
    let shock = build(&image, "/data/weapons/hd_bomb_shockwaves.vex");
    let shock_roles = roles(&shock);
    assert!(!shock_roles.is_empty());
    for r in &shock_roles {
        assert_eq!(r & slots::BOMB_SHOCK, slots::BOMB_SHOCK, "{r:#x}");
        assert_eq!(r & slots::BOMB_FIRE, 0, "{r:#x}");
    }
    // `ff 9f 00 4c` twice at the end of each vertex: the coordinate is read
    // at `+0x0a` (it was NaN, zeroed), and the colours ride the vertex.
    let (lo, hi) = shock
        .vertices
        .iter()
        .fold((f32::MAX, f32::MIN), |(lo, hi), v| {
            (lo.min(v.texcoord[1]), hi.max(v.texcoord[1]))
        });
    assert!(hi - lo > 0.2, "v spans {lo}..{hi}");
    assert!(
        shock
            .vertices
            .iter()
            .any(|v| v.colour[0] > 0.9 && v.sun_mask > 0.0 && v.sun_mask < 1.0),
        "the first colour's red and the second colour's alpha are carried"
    );
    for r in roles(&build(&image, "/data/weapons/hd_bomb_sphere_bloomring.vex")) {
        assert_eq!(r & slots::EMISSIVE, slots::EMISSIVE, "the ring: {r:#x}");
        assert_eq!(r & (slots::BOMB_FIRE | slots::BOMB_SHOCK), 0, "{r:#x}");
    }
}

/// The laid Bomb's halo earns `BOMB_HALO`, its vertex
/// program's `Speed` (`6.428`, authored on the material) is folded into `v`,
/// and `hd_bomb.vex` carries the same material on one chunk of its own. No
/// other Bomb model and no Plasma model earns the bit.
#[test]
#[ignore = "needs a decrypted PS3 disc image in data/images"]
fn the_laid_bombs_halo_earns_its_bit_and_its_v_offset() {
    let Some(image) = image() else { return };
    let halo = build(&image, "/data/weapons/hd_bomb_halo.vex");
    assert!(!halo.vertices.is_empty());
    for v in &halo.vertices {
        let r = v.slots & slots::ROLE_MASK;
        assert_eq!(r & slots::BOMB_HALO, slots::BOMB_HALO, "{r:#x}");
        assert_eq!(r & (slots::BOMB_FIRE | slots::BOMB_SHOCK), 0, "{r:#x}");
        assert!(
            (6.0..9.0).contains(&v.texcoord[1]),
            "v carries Speed 6.428: {}",
            v.texcoord[1]
        );
    }
    let body = roles(&build(&image, "/data/weapons/hd_bomb.vex"));
    assert!(
        body.iter().any(|r| r & slots::BOMB_HALO != 0),
        "hd_bomb.vex's sixth chunk is the same material"
    );
    for path in [
        "/data/weapons/hd_bomb_sphere.vex",
        "/data/weapons/hd_bomb_sphere_white.vex",
        "/data/weapons/hd_bomb_shockwaves.vex",
        "/data/weapons/hd_bomb_sphere_bloomring.vex",
        "/data/weapons/hd_plasma_sphere.vex",
        "/data/weapons/hd_plasma_halo.vex",
    ] {
        for r in roles(&build(&image, path)) {
            assert_eq!(r & slots::BOMB_HALO, 0, "{path}: {r:#x}");
        }
    }
}

/// The laid Mine's halo earns `MINE_HALO`, the Bomb halo's bit and `RIM_GLOW`, and carries no `v`
/// offset of its own: the material authors `Speed` 0 and the mine drives it. The Bomb's halo never
/// earns the pair, which would dim it fivefold.
#[test]
#[ignore = "needs a decrypted PS3 disc image in data/images"]
fn the_laid_mines_halo_earns_its_pair() {
    let Some(image) = image() else { return };
    let halo = build(&image, "/data/weapons/hd_mine_halo.vex");
    assert!(!halo.vertices.is_empty());
    for v in &halo.vertices {
        let r = v.slots & slots::ROLE_MASK;
        assert_eq!(r & slots::MINE_HALO, slots::MINE_HALO, "{r:#x}");
        assert!(v.texcoord[1].abs() < 0.1, "v: {}", v.texcoord[1]);
    }
    for r in roles(&build(&image, "/data/weapons/hd_bomb_halo.vex")) {
        assert_ne!(r & slots::MINE_HALO, slots::MINE_HALO, "{r:#x}");
    }
}

/// The Missile explosion's three programs each earn their own pair of bits,
/// and no Bomb or Plasma model earns any of the three.
#[test]
#[ignore = "needs a decrypted PS3 disc image in data/images"]
fn the_missile_explosion_programs_earn_their_pairs() {
    let Some(image) = image() else { return };
    let missile = roles(&build(&image, "/data/weapons/hd_missile_explosion.vex"));
    assert!(!missile.is_empty());
    let pairs = [
        slots::MISSILE_CORE,
        slots::MISSILE_RAYS,
        slots::MISSILE_SHOCK,
    ];
    for pair in pairs {
        assert!(
            missile.iter().any(|r| r & pair == pair),
            "no surface earned {pair:#x}: {missile:x?}"
        );
    }
    for r in &missile {
        assert!(
            pairs.iter().any(|&pair| r & pair == pair),
            "every surface is one of the three: {r:#x}"
        );
        // Each pair shares one bit with a Bomb pair, so the test is the whole
        // pair, never the bit.
        assert_ne!(r & slots::BOMB_FIRE, slots::BOMB_FIRE, "{r:#x}");
        assert_ne!(r & slots::BOMB_SHOCK, slots::BOMB_SHOCK, "{r:#x}");
        assert_eq!(r & slots::BOMB_HALO, 0, "{r:#x}");
    }
    for path in [
        "/data/weapons/hd_bomb_sphere.vex",
        "/data/weapons/hd_bomb_shockwaves.vex",
        "/data/weapons/hd_bomb_halo.vex",
        "/data/weapons/hd_plasma_ring.vex",
        "/data/weapons/hd_plasma_halo.vex",
    ] {
        for r in roles(&build(&image, path)) {
            for pair in pairs {
                assert_ne!(r & pair, pair, "{path}: {r:#x}");
            }
        }
    }
}

/// The Missile's flying head is the LeachBall's own model (`Missile.cpp`'s
/// constructor loads `HD_missile_ball_bloomring`, whose materials are the
/// ball's): a race on HD loads it into the head pool and says so, and its
/// sphere takes the same rim glow with an emissive ring.
#[test]
#[ignore = "needs a decrypted PS3 disc image in data/images"]
fn the_missile_head_loads_off_the_disc_and_glows_like_the_leach_ball() {
    let Some(image) = image() else { return };
    let loaded = oag_raceplay::load(&oag_raceplay::Options {
        source: image.display().to_string(),
        class: "VENOM".to_string(),
        mode: oag_race::Mode::SingleRace,
        track: Some("/data/environments/talons_junction/track.vex".to_string()),
        seed: Some(1),
        no_effects: true,
        ..oag_raceplay::Options::default()
    })
    .expect("loading the race");
    assert!(
        loaded.plasma_blast_models.missile_head.is_some(),
        "the head model did not load"
    );
    assert!(
        loaded.report.iter().any(|line| {
            line.contains("HD_missile_ball_bloomring.vex")
                && line.contains("a missile's head is this model, not a billboard")
        }),
        "the loader report names the head: {:?}",
        loaded
            .report
            .iter()
            .filter(|line| line.contains("missile"))
            .collect::<Vec<_>>()
    );
    let roles = roles(&build(
        &image,
        "/data/weapons/hd_missile_ball_bloomring.vex",
    ));
    assert_eq!(roles.len(), 2, "the sphere and the ring");
    assert_eq!(
        roles.iter().filter(|r| *r & slots::RIM_GLOW != 0).count(),
        1,
        "exactly the sphere takes the rim glow: {roles:x?}"
    );
}

/// The glow-table row index (1-based) of the first entry running `program`, and whether some
/// slot of `model` names it.
fn program_row(model: &mesh::Model, program: f32) -> Option<(usize, bool)> {
    let at = oag_mesh_render::mesh_render::encode::rows(&model.materials)
        .iter()
        .position(|e| e.program[0] == program)?;
    let named = model
        .material_slots
        .iter()
        .any(|&word| slots::material_index(word) as usize == at + 1);
    Some((at + 1, named))
}

/// The Detonator mine's two models run `detonator_mine_normal_alpha`, an unlit rim over
/// `MineColour` and `MineBrightness` (`detonator-mine-material.md`, "The mine's fragment program"):
/// each earns a `Program::MineRim` entry its slot names, holding the authored colour and
/// brightness, with the normal map bound third, the tangent frame carried and the draw naming
/// its slot (a draw with no picture reads the shared row, which holds no normal map).
#[test]
#[ignore = "needs a decrypted PS3 disc image in data/images"]
fn the_mine_models_earn_their_rim_program_with_a_bound_normal_map() {
    let Some(image) = image() else { return };
    for (path, colour) in [
        ("/data/weapons/mine_rita_football.vex", [0.239, 0.5596, 1.0]),
        ("/data/weapons/mine_rita_spikes.vex", [0.329, 0.7275, 1.0]),
    ] {
        let model = build(&image, path);
        let (row, named) = program_row(&model, Program::MineRim.lane())
            .unwrap_or_else(|| panic!("{path}: no mine rim entry"));
        assert!(named, "{path}: no slot names row {row}");
        let entry = oag_mesh_render::mesh_render::encode::row(&model.materials[row - 1]);
        for (got, want) in entry.tint.iter().zip(colour) {
            assert!((got - want).abs() < 1e-3, "{path}: {:?}", entry.tint);
        }
        assert_eq!(entry.offset, 0.0, "{path}: authored MineBrightness");
        assert!(
            model.pad_masks.iter().flatten().count() == 1,
            "{path}: the normal map rides the third binding"
        );
        assert!(
            model.material_tangent.iter().any(|frame| frame.carried()),
            "{path}: the chunk carries its tangent"
        );
        // The state word makes both models cutouts (`alpha_tested_draws`), which the map's
        // alpha, the program's output alpha, is tested in.
        assert!(
            model.draws.is_empty() && model.transparent_draws.is_empty(),
            "{path}: the draws are a cutout's"
        );
        assert!(
            !model.alpha_tested_draws.is_empty()
                && model
                    .alpha_tested_draws
                    .iter()
                    .all(|draw| draw.texture.is_some()),
            "{path}: every draw names its slot"
        );
    }
}

/// Each material of the three bomb models runs a program of its own, told by what it patches
/// (`detonator-mine-material.md`, "The bomb's programs"), and earns a `Program::BombTint` entry of
/// its part holding the authored values, with the pictures that part samples bound.
#[test]
#[ignore = "needs a decrypted PS3 disc image in data/images"]
fn every_bomb_material_earns_its_own_parts_program() {
    use oag_mesh::mesh::material::{BombPart, Surface};
    let Some(image) = image() else { return };
    let white = [1.0; 3];
    for (path, want) in [
        (
            "/data/weapons/detonator_bomb_final.vex",
            vec![(BombPart::Body, [1.0, 0.5843, 0.9922], 2.24584)],
        ),
        (
            "/data/weapons/detonator_bomb_final_equalisers.vex",
            vec![
                (BombPart::Equalisers, white, 0.0),
                (BombPart::Lamps, white, 0.0),
                (BombPart::Rays, white, 0.0),
                (BombPart::Rays, [0.911, 0.822, 1.0], 0.4659),
            ],
        ),
        (
            "/data/weapons/detonator_bomb_glowedges.vex",
            vec![(BombPart::GlowEdges, white, 0.74774)],
        ),
    ] {
        let model = build(&image, path);
        let got: Vec<_> = model
            .materials
            .iter()
            .filter_map(|m| match m.surface {
                Surface::BombTint {
                    colour,
                    value,
                    part,
                } => Some((part, colour, value)),
                _ => None,
            })
            .collect();
        assert_eq!(got.len(), want.len(), "{path}: {got:?}");
        let drawn = model.draws.len() + model.transparent_draws.len();
        assert_eq!(drawn, want.len(), "{path}: a draw for each of them");
        for (slot, ((part, colour, value), (want_part, want_colour, want_value))) in
            got.into_iter().zip(want).enumerate()
        {
            assert_eq!(part, want_part, "{path} slot {slot}");
            assert!((value - want_value).abs() < 1e-3, "{path}: {value}");
            for (got, want) in colour.iter().zip(want_colour) {
                assert!((got - want).abs() < 1e-3, "{path}: {colour:?}");
            }
            let bound =
                |slots: &oag_mesh::mesh::TextureSlots| slots.get(slot).is_some_and(Option::is_some);
            assert!(bound(&model.textures), "{path} slot {slot}: the first");
            assert_eq!(
                bound(&model.lightmaps),
                !matches!(part, BombPart::Rays | BombPart::Lamps),
                "{path} slot {slot}: the second"
            );
            assert_eq!(
                bound(&model.pad_masks),
                part.reads_normal_map(),
                "{path} slot {slot}: the normal map"
            );
        }
    }
}

/// The ring's edges fade by the alpha its undeclared vertex ends in: full on one rim of each band
/// and nothing on the other.
#[test]
#[ignore = "needs a decrypted PS3 disc image in data/images"]
fn the_bombs_ring_carries_its_vertex_fade() {
    let Some(image) = image() else { return };
    let ring = build(&image, "/data/weapons/detonator_bomb_glowedges.vex");
    let fades: Vec<f32> = ring.vertices.iter().map(|v| v.sun_mask).collect();
    let at = |want: f32| fades.iter().filter(|f| (**f - want).abs() < 1e-3).count();
    println!("{} clear, {} full of {}", at(0.0), at(1.0), fades.len());
    assert!(at(0.0) > 0 && at(1.0) > 0, "{fades:?}");
}

/// The Detonator hull's `detonator_bulletgaugesegments` declares `StandardBullets` in its vertex
/// programs and `StandardColour`, `PowerBullets` and `PowerColour` in its fragment ones
/// (`detonator-ammo-gauge.md`, "The segment program"): it, and nothing else on the hull, earns a
/// `Program::BulletGauge` entry its slot names, holding the bind-time block (full, red), never the
/// material's authored `StandardColour`.
#[test]
#[ignore = "needs a decrypted PS3 disc image in data/images"]
fn the_detonator_hull_gauge_earns_its_segment_program() {
    let Some(image) = image() else { return };
    let model = build(&image, "/data/ships/detonator/ship.vex");
    let gauges = oag_mesh_render::mesh_render::encode::rows(&model.materials)
        .iter()
        .filter(|e| e.program[0] == Program::BulletGauge.lane())
        .count();
    assert_eq!(gauges, 1, "one gauge material on the hull");
    let (row, named) = program_row(&model, Program::BulletGauge.lane()).expect("a gauge entry");
    assert!(named, "no slot names row {row}");
    let entry = oag_mesh_render::mesh_render::encode::row(&model.materials[row - 1]);
    assert_eq!(entry.tint, [1.0, 0.0, 0.0]);
    assert_eq!(entry.offset, 1.0);
}

/// The Detonator hull's two plasma shells declare `Charge1` (`detonator_shield_plasma`) and `Charge2`
/// (`detonator_shield_plasma1`) as their alpha (`detonator-ammo-gauge.md`, "`Charge1`, `Charge2`"):
/// each earns the program its parameter names, an entry a slot names, holding the bind-time charge
/// `0`; nothing else on the hull does.
#[test]
#[ignore = "needs a decrypted PS3 disc image in data/images"]
fn the_detonator_hull_plasma_shells_earn_their_charge() {
    let Some(image) = image() else { return };
    let model = build(&image, "/data/ships/detonator/ship.vex");
    for program in [Program::HullCharge1.lane(), Program::HullCharge2.lane()] {
        let shells = oag_mesh_render::mesh_render::encode::rows(&model.materials)
            .iter()
            .filter(|e| e.program[0] == program)
            .count();
        assert_eq!(shells, 1, "one shell material for program {program}");
        let (row, named) = program_row(&model, program).expect("a charge entry");
        assert!(named, "no slot names row {row}");
        assert_eq!(
            oag_mesh_render::mesh_render::encode::row(&model.materials[row - 1]).offset,
            0.0
        );
    }
}

/// The Detonator cannon bolt's `hd_detonator_cannonbolt_halo` runs its own program, block `@0x1b70`
/// (`docs/rendering/hd-unlit-programs.md`, "The Detonator cannon bolt"): it earns a
/// `Program::CannonBolt` entry its slot names, holding the model's `fresnelBase` (`0.49874`), binds
/// the ring strip second, and its vertices carry both halves of the one `float4` attribute: `uv1`
/// (`+0x0e`, unit 0's) as the coordinate and `uv0` (`+0x0a`, the ring strip's) as the second set.
/// Vertex 0 of the chunk reads `uv0 (0.529, 0.990)`, `uv1 (0.500, -0.522)`.
#[test]
#[ignore = "needs a decrypted PS3 disc image in data/images"]
fn the_cannon_bolt_earns_its_ring_program_with_both_coordinate_pairs() {
    let Some(image) = image() else { return };
    let model = build(&image, "/data/weapons/detonator_cannonbolt.vex");
    let (row, named) = program_row(&model, Program::CannonBolt.lane()).expect("a bolt entry");
    assert!(named, "no slot names row {row}");
    assert!(
        (oag_mesh_render::mesh_render::encode::row(&model.materials[row - 1]).offset - 0.49874)
            .abs()
            < 1e-4
    );
    let slot = model
        .material_slots
        .iter()
        .position(|&word| slots::material_index(word) as usize == row)
        .expect("the slot");
    let ring = model.lightmaps[slot]
        .as_ref()
        .expect("the ring strip bound second");
    assert_eq!((ring.width, ring.height), (4, 128));
    let near = |a: [f32; 2], b: [f32; 2]| (a[0] - b[0]).abs() < 2e-3 && (a[1] - b[1]).abs() < 2e-3;
    assert!(
        model
            .vertices
            .iter()
            .any(|v| near(v.texcoord, [0.5, -0.5225]) && near(v.lightmap_texcoord, [0.529, 0.990])),
        "vertex 0's two pairs"
    );
    assert!(
        model.vertices.iter().all(|v| v.lightmap_texcoord[1] >= 0.0),
        "the ring strip's v is uv0's, which stays in [0, 1]"
    );
}
