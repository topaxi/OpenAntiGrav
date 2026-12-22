//! Where 2048's copy of an HD circuit collides differently from HD's own, within a craft's
//! reach (`docs/formats/2048-collision.md`, "Against HD's own copy").
//!
//! **`#[ignore]`d, needs the HD disc image and the 2048 packages.**
//!
//! Each count is of triangles whose centre is more than a unit from every triangle of the
//! other title's copy. Both sides are read whole by their own reader (HD's `.vex` nodes,
//! 2048's `track_col.col`), so a reader that starts dropping, adding or moving triangles
//! moves a count. A zero control circuit sits beside the ones that differ.

use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};

use oag_vex::collision::{self, CollisionNode, SurfaceKind};
use oag_vex::kdcol;

type Triangle = [[f32; 3]; 3];

fn data(name: &str) -> Option<PathBuf> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join("data")
        .join(name);
    if path.exists() {
        return Some(path);
    }
    assert!(
        std::env::var_os("OAG_REQUIRE_GAME_DATA").is_none(),
        "OAG_REQUIRE_GAME_DATA is set but {} is missing",
        path.display()
    );
    println!("skipping: {} not present", path.display());
    None
}

fn read(spec: &str, entry: &str) -> Vec<u8> {
    oag_assets::psarc::Archive::open(spec)
        .unwrap_or_else(|e| panic!("opening {spec}: {e}"))
        .read_path(entry)
        .unwrap_or_else(|e| panic!("{spec}: reading {entry}: {e}"))
}

/// HD's own collision nodes for `circuit/file`, out of `archive` on the disc.
fn hd(archive: &str, circuit: &str, file: &str) -> Option<Vec<CollisionNode>> {
    let image = data("images/hdfury-ps3-eu-dec.iso")?;
    let blob = read(
        &format!("{}:PS3_GAME/USRDIR/{archive}", image.display()),
        &format!("/data/environments/{circuit}/{file}.vex"),
    );
    Some(collision::from_vex(&blob).expect("HD's collision nodes decode"))
}

/// An entry of one of 2048's packages (`base`, `dlc1`, `dlc2`).
fn vita(package: &str, circuit: &str, file: &str) -> Option<Vec<u8>> {
    let name = if package == "base" { "data" } else { package };
    let path = data(&format!(
        "extracted/vita/PCSF00007/{package}/PSP2/{name}.psarc"
    ))?;
    Some(read(
        &path.display().to_string(),
        &format!("data/art/published/DLC1/environments/{circuit}/{file}"),
    ))
}

fn vita_col(package: &str, circuit: &str, file: &str) -> Option<Vec<CollisionNode>> {
    let blob = vita(package, circuit, file)?;
    let decoded = kdcol::parse(&blob).expect("2048's collision file decodes");
    let (nodes, unplaced) = kdcol::collision_nodes(&decoded);
    assert!(
        unplaced.is_empty(),
        "{circuit}: unplaced bytes {unplaced:?}"
    );
    Some(nodes)
}

fn triangles(nodes: &[CollisionNode], kind: Option<SurfaceKind>) -> Vec<Triangle> {
    nodes
        .iter()
        .filter(|node| kind.is_none_or(|kind| node.kind == kind))
        .flat_map(|node| &node.geometry.meshes)
        .flat_map(|mesh| {
            (0..mesh.triangles.len()).map(|t| mesh.triangle(t).expect("an index in range"))
        })
        .collect()
}

fn sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn segment_distance(p: [f32; 3], a: [f32; 3], b: [f32; 3]) -> f32 {
    let ab = sub(b, a);
    let length = dot(ab, ab);
    let t = if length > 0.0 {
        (dot(sub(p, a), ab) / length).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let off = sub(sub(p, a), [ab[0] * t, ab[1] * t, ab[2] * t]);
    dot(off, off).sqrt()
}

fn triangle_distance(p: [f32; 3], [a, b, c]: Triangle) -> f32 {
    let (ab, ac, ap) = (sub(b, a), sub(c, a), sub(p, a));
    let normal = cross(ab, ac);
    let area = dot(normal, normal);
    if area > 1e-12 {
        let v = dot(cross(ap, ac), normal) / area;
        let w = dot(cross(ab, ap), normal) / area;
        if v >= 0.0 && w >= 0.0 && v + w <= 1.0 {
            return dot(ap, normal).abs() / area.sqrt();
        }
    }
    segment_distance(p, a, b)
        .min(segment_distance(p, b, c))
        .min(segment_distance(p, c, a))
}

/// Side of a lookup cell, in world units.
const CELL: f32 = 16.0;
/// The distance past which a triangle counts as missing from the other copy.
const REACH: f32 = 1.0;

/// How many of `from`'s triangle centres have no triangle of `to` within [`REACH`].
fn off(from: &[Triangle], to: &[Triangle]) -> usize {
    let cell = |v: f32| (v / CELL).floor() as i32;
    let mut grid: HashMap<[i32; 3], Vec<usize>> = HashMap::new();
    for (index, triangle) in to.iter().enumerate() {
        let span = [0, 1, 2].map(|axis| {
            let values = triangle.map(|corner| corner[axis]);
            let low = values.into_iter().fold(f32::MAX, f32::min);
            let high = values.into_iter().fold(f32::MIN, f32::max);
            cell(low - REACH)..=cell(high + REACH)
        });
        for x in span[0].clone() {
            for y in span[1].clone() {
                for z in span[2].clone() {
                    grid.entry([x, y, z]).or_default().push(index);
                }
            }
        }
    }
    from.iter()
        .filter(|triangle| {
            let centre = [0, 1, 2]
                .map(|axis| (triangle[0][axis] + triangle[1][axis] + triangle[2][axis]) / 3.0);
            !grid.get(&centre.map(cell)).is_some_and(|near| {
                near.iter()
                    .any(|&index| triangle_distance(centre, to[index]) <= REACH)
            })
        })
        .count()
}

/// `(HD triangles off 2048's copy, 2048 triangles off HD's)`.
fn differ(hd_nodes: &[CollisionNode], vita_nodes: &[CollisionNode]) -> (usize, usize) {
    let (ours, theirs) = (triangles(hd_nodes, None), triangles(vita_nodes, None));
    (off(&ours, &theirs), off(&theirs, &ours))
}

macro_rules! circuits {
    ($($name:ident: $archive:literal $hd:literal $hd_file:literal, $package:literal $vita:literal
       $col:literal => $counts:expr;)*) => {$(
        #[test]
        #[ignore = "needs the HD disc image and the 2048 packages"]
        fn $name() {
            let (Some(hd_nodes), Some(vita_nodes)) =
                (hd($archive, $hd, $hd_file), vita_col($package, $vita, $col))
            else {
                return;
            };
            assert_eq!(differ(&hd_nodes, &vita_nodes), $counts);
        }
    )*};
}

circuits! {
    the_control_circuit_matches: "DATA02.PSARC" "12_sol_2" "track",
        "dlc1" "Sol_2" "track_col.col" => (0, 0);
    moa_therma: "DATA02.PSARC" "03_track" "track",
        "base" "Moa_Therma" "track_col.col" => (147, 0);
    metropia: "DATA02.PSARC" "02_track" "track",
        "dlc1" "Metropia" "track_col.col" => (250, 102);
    metropia_reversed: "DATA03.PSARC" "02_track" "track_reversed",
        "dlc1" "Metropia" "track_col_reversed.col" => (430, 135);
    sebenco_climb: "DATA02.PSARC" "10_sebenco_climb" "track",
        "dlc1" "Sebenco_Climb" "track_col.col" => (46, 12);
    sebenco_climb_reversed: "DATA03.PSARC" "10_sebenco_climb" "track_reversed",
        "dlc1" "Sebenco_Climb" "track_col_reversed.col" => (418, 378);
    modesto_heights_reversed: "DATA00.PSARC" "modesto_heights" "track_reversed",
        "dlc2" "modesto_heights" "track_col_reversed.col" => (601, 2);
}

/// HD's Zone 1 and 2 author walls in `.vex` that 2048's `.col` of the same circuit leaves
/// out; 2048's own `.vex` keeps them, and that is what this engine loads.
#[test]
#[ignore = "needs the 2048 packages"]
fn the_zone_circuits_keep_walls_in_vex_that_the_col_leaves_out() {
    for (circuit, vex_walls, col_walls) in [("zone_1", 3846, 0), ("zone_2", 1281, 333)] {
        let (Some(vex), Some(col)) = (
            vita("dlc2", circuit, "track.vex"),
            vita_col("dlc2", circuit, "track_col.col"),
        ) else {
            return;
        };
        let vex = collision::from_vex(&vex).expect("2048's collision nodes decode");
        let walls = |nodes: &[CollisionNode]| triangles(nodes, Some(SurfaceKind::Wall)).len();
        assert_eq!(
            (walls(&vex), walls(&col)),
            (vex_walls, col_walls),
            "{circuit}"
        );
    }
}

/// `MagFloor` triangles with a `Floor` triangle on the very same three corners.
fn twins(nodes: &[CollisionNode]) -> usize {
    let key = |triangle: Triangle| {
        let mut corners = triangle.map(|corner| corner.map(f32::to_bits));
        corners.sort_unstable();
        corners
    };
    let floor: BTreeSet<_> = triangles(nodes, Some(SurfaceKind::Floor))
        .into_iter()
        .map(key)
        .collect();
    triangles(nodes, Some(SurfaceKind::MagFloor))
        .into_iter()
        .filter(|&triangle| floor.contains(&key(triangle)))
        .count()
}

/// HD's two layouts that author a floor under their own magstrip, and which of them 2048
/// repeats. The floor collider comes first, so which of the two a ray
/// reports is the title's tie order (`docs/formats/collision.md`, "A floor under a magstrip").
#[test]
#[ignore = "needs the HD disc image and the 2048 packages"]
fn hd_authors_floor_under_the_magstrip_on_two_reversed_circuits() {
    let (Some(hd_chenghou), Some(chenghou), Some(hd_modesto), Some(modesto)) = (
        hd("DATA03.PSARC", "04_chenghou_project", "track_reversed"),
        vita_col("base", "Chenghou_Project", "track_col_reversed.col"),
        hd("DATA00.PSARC", "modesto_heights", "track_reversed"),
        vita_col("dlc2", "modesto_heights", "track_col_reversed.col"),
    ) else {
        return;
    };
    assert_eq!((twins(&hd_chenghou), twins(&chenghou)), (785, 0));
    assert_eq!((twins(&hd_modesto), twins(&modesto)), (48, 48));
}
