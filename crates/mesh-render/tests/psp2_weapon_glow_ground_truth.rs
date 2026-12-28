//! Omega's glowing weapon bodies are drawn by the programs their own materials hold.
//!
//! **`#[ignore]`d and never run in CI.** It needs game content; run with `just test-data`.
//!
//! One row per material of each body: the file, its hash, and the program number its
//! vertices' glow-table entry carries into `shaders/weapon_glow.wesl`. Remove the builder's
//! `weapon_glow::plan` call and every row reads no entry.
//! `docs/rendering/hd-unlit-programs.md`, "The weapon glows on Omega".

use oag_mesh_render::mesh_render::encode::Program;
use std::collections::BTreeSet;
use std::path::Path;

use oag_assets::psarc::Archive;
use oag_core::hash::StateHasher;
use oag_mesh::mesh::rcs::psp2;
use oag_mesh::mesh::slots;
use oag_rcs::rcsmodel::psp2 as container;

/// Archives newest first, so a patch's material wins as it does on the console.
const OMEGA: [&str; 3] = [
    "ps4/omega-eu-patch/uroot/data08.psarc",
    "ps4/omega-eu-patch/uroot/data05.psarc",
    "ps4/omega-eu/uroot/data00.psarc",
];

/// A glowing material: its file stem, hash and program number.
type Glow = (&'static str, u64, u32);

/// A body's model stem and its glowing materials.
const BODIES: &[(&str, &[Glow])] = &[
    (
        "hd_plasma_ball",
        &[("plasmasphere_subtractive_glow", 0x4fe8_0d25_9db6_0083, 1)],
    ),
    (
        "hd_bomb_sphere",
        &[("hd_bombfire_glow", 0x8fc6_1c79_1cab_0955, 3)],
    ),
    (
        "hd_bomb_sphere_white",
        &[("hd_bombfire_glow", 0x8fc6_1c79_1cab_0955, 3)],
    ),
    (
        "hd_bomb_sphere_bloomring",
        &[("hd_bombfire_bloomring", 0x1ee4_8e81_d4f6_62c1, 6)],
    ),
    (
        "hd_bomb_shockwaves",
        &[("hd_bombfire_shockwaves_glow", 0xac69_5d48_1507_3e3a, 4)],
    ),
    (
        "hd_bomb_halo",
        &[("hd_bomb_halo", 0x972d_fb00_222f_936b, 5)],
    ),
    (
        "hd_leachbeam_ball_bloomring",
        &[
            ("hd_leachbeam_ball_glow", 0x60d6_9758_b027_436a, 2),
            ("hd_leachbeam_bloomring", 0x4082_72f0_5d6e_c1e3, 7),
        ],
    ),
    (
        "hd_missile_ball_bloomring",
        &[
            ("hd_leachbeam_ball_glow", 0x60d6_9758_b027_436a, 2),
            ("hd_leachbeam_bloomring", 0x4082_72f0_5d6e_c1e3, 7),
        ],
    ),
    (
        "hd_plasma_ring",
        &[("hd_plasmaring_glow", 0x82a0_aa99_f2e0_27f6, 8)],
    ),
    (
        "hd_plasma_halo",
        &[("hd_plasmahalo_glow", 0x8e62_01cc_4100_84b5, 9)],
    ),
];

/// The Missile's explosion, whose constructor names `Data/Weapons2048` where every body above is
/// read from `Data/weapons`.
const MISSILE_BLAST: (&str, &[Glow]) = (
    "hd_missile_explosion",
    &[
        ("hd_missile_explosion_core_glow", 0x4183_d535_e294_8199, 10),
        (
            "hd_missile_explosion_lightrays_glow",
            0x9bf5_59e1_dffd_a48d,
            11,
        ),
        (
            "hd_missile_explosion_shockwaves_glow",
            0x9f87_a713_51bf_173d,
            12,
        ),
    ],
);

/// Every body with its folder under `Data/`.
fn bodies() -> impl Iterator<Item = (&'static str, &'static str, &'static [Glow])> {
    let blast = [("weapons2048", MISSILE_BLAST.0, MISSILE_BLAST.1)];
    let weapons = BODIES.iter().map(|&(body, rows)| ("weapons", body, rows));
    weapons.chain(blast)
}

fn open() -> Option<Vec<Archive>> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/extracted");
    let open: Vec<_> = OMEGA
        .iter()
        .filter_map(|a| Archive::open_file(&root.join(a)).ok())
        .collect();
    if open.len() == OMEGA.len() {
        return Some(open);
    }
    assert!(
        std::env::var_os("OAG_REQUIRE_GAME_DATA").is_none(),
        "OAG_REQUIRE_GAME_DATA is set but {OMEGA:?} is not extracted"
    );
    println!("skipping: {OMEGA:?} not extracted");
    None
}

fn hash(bytes: &[u8]) -> u64 {
    let mut hasher = StateHasher::new();
    hasher.write(bytes);
    hasher.finish()
}

#[test]
#[ignore = "needs data/extracted/ps4"]
fn each_omega_glow_body_draws_its_own_programs() {
    let Some(mut open) = open() else { return };
    let mut read = |p: &str| open.iter_mut().find_map(|a| a.read_path(p).ok());
    let mut got = Vec::new();
    for (folder, body, _) in bodies() {
        let path = format!("Data/{folder}/{body}.rcsmodel");
        let blob = read(&path).unwrap_or_else(|| panic!("{path} ships"));
        let (model, report) = psp2::build(&path, &blob, None, &mut |p| read(p)).expect("builds");
        assert_eq!(
            report.weapon_glow_unread,
            0,
            "{path}: {}",
            report.describe()
        );
        let decoded = container::parse(&blob).expect("parses");
        // The programs each material's vertices reach, through the slot word the shader reads.
        let mut at = 0;
        let mut rows = BTreeSet::new();
        for submesh in &decoded.submeshes {
            let count = submesh.positions.len();
            for vertex in &model.vertices[at..at + count] {
                let entry = slots::material_index(vertex.slots);
                let program = (entry as usize)
                    .checked_sub(1)
                    .and_then(|i| {
                        model
                            .materials
                            .get(i)
                            .map(oag_mesh_render::mesh_render::encode::row)
                    })
                    .filter(|e| e.program[0] == Program::WeaponGlow.lane())
                    .map(|e| e.program[1] as u32);
                if let (Some(material), Some(program)) = (submesh.material, program) {
                    rows.insert((material, program));
                }
            }
            at += count;
        }
        let rows: BTreeSet<_> = rows
            .into_iter()
            .map(|(material, program)| {
                let name = &decoded.materials[material].name;
                let bytes = read(name).unwrap_or_else(|| panic!("{name} ships"));
                let stem = name.rsplit(['/', '\\']).next().unwrap_or(name);
                let stem = stem.trim_end_matches(".rcsmaterial").to_ascii_lowercase();
                (stem, hash(&bytes), program)
            })
            .collect();
        got.push((body, rows));
    }
    let want: Vec<_> = bodies()
        .map(|(_, body, rows)| {
            let rows = rows.iter().map(|&(m, h, p)| (m.to_string(), h, p));
            (body, rows.collect::<BTreeSet<_>>())
        })
        .collect();
    assert_eq!(got, want, "{got:#x?}");
}

/// The shockwave's and the Plasma ring's programs take `VertexColour1.rgb` and
/// `VertexColour2.a`; the Plasma halo's takes `VertexColour1.rgb * VertexColour1.a`. Drop the
/// plan's `vertex` and the ring keeps one vertex colour whole.
#[test]
#[ignore = "needs data/extracted/ps4"]
fn the_baked_colours_reach_the_ring_and_halo_programs() {
    let Some(mut open) = open() else { return };
    let mut read = |p: &str| open.iter_mut().find_map(|a| a.read_path(p).ok());
    let unit = |v: u8| f32::from(v) / 255.0;
    for body in ["hd_bomb_shockwaves", "hd_plasma_ring", "hd_plasma_halo"] {
        let path = format!("Data/weapons/{body}.rcsmodel");
        let blob = read(&path).unwrap_or_else(|| panic!("{path} ships"));
        let (model, _) = psp2::build(&path, &blob, None, &mut |p| read(p)).expect("builds");
        let decoded = container::parse(&blob).expect("parses");
        let mut vertices = model.vertices.iter();
        let mut varied = BTreeSet::new();
        for submesh in &decoded.submeshes {
            for (i, &[r, g, b, a]) in submesh.colours.iter().enumerate() {
                let vertex = vertices.next().expect("one per source vertex");
                let (rgb, alpha) = if body == "hd_plasma_halo" {
                    ([r, g, b].map(|c| unit(c) * unit(a)), 1.0)
                } else {
                    let second = submesh.ps4_vertex_colour2[i];
                    ([r, g, b].map(unit), unit(second[3]))
                };
                assert_eq!(vertex.colour[..3], rgb, "{path} vertex {i}");
                assert_eq!(vertex.sun_mask, alpha, "{path} vertex {i}");
                varied.insert([r, g, b, a, (alpha * 255.0) as u8]);
            }
        }
        assert!(varied.len() > 1, "{path}: the colours are authored");
    }
}
