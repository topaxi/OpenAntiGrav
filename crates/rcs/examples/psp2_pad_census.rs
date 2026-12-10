//! Every `.rcsmodel` of the given archives that draws a speed pad: the pad submeshes' material,
//! shape names, triangle count, samplers and uniforms.
//!
//! ```sh
//! cargo run -p oag-rcs --example psp2_pad_census -- <archive.psarc>...
//! ```
//!
//! With `PAD_CENTRES=1` it also prints a `CENTRE <model> x y z` line per speed pad submesh, a
//! point to pose a capture at.

use std::collections::BTreeMap;
use std::path::Path;

use oag_rcs::rcsmodel::psp2;

fn main() {
    for archive in std::env::args().skip(1) {
        let mut a = oag_assets::psarc::Archive::open_file(Path::new(&archive)).expect("archive");
        let paths: Vec<String> = a
            .paths()
            .iter()
            .filter(|p| p.to_ascii_lowercase().ends_with(".rcsmodel"))
            .cloned()
            .collect();
        for path in paths {
            let Ok(blob) = a.read_path(&path) else {
                continue;
            };
            let Ok(model) = psp2::parse(&blob) else {
                continue;
            };
            let mut found: BTreeMap<(usize, String), (usize, usize)> = BTreeMap::new();
            for s in &model.submeshes {
                let shape = s
                    .mesh
                    .and_then(|m| model.scene.meshes.get(m))
                    .map_or_else(String::new, |m| m.name.to_ascii_lowercase());
                let Some(m) = s.material else { continue };
                let name = model.materials[m].name.to_ascii_lowercase();
                if !(name.contains("speed") || shape.contains("speedup_pad")) {
                    continue;
                }
                let kind: String = shape.chars().filter(|c| !c.is_ascii_digit()).collect();
                let e = found.entry((m, kind)).or_default();
                e.0 += 1;
                e.1 += s.triangle_count();
            }
            if std::env::var_os("PAD_CENTRES").is_some() {
                for s in &model.submeshes {
                    let Some(m) = s.material else { continue };
                    let name = model.materials[m].name.to_ascii_lowercase();
                    if !(name.contains("speed_pads") || name.contains("speedup_material")) {
                        continue;
                    }
                    let n = s.positions.len() as f32;
                    let c = s.positions.iter().fold([0.0f32; 3], |a, p| {
                        [a[0] + p[0] / n, a[1] + p[1] / n, a[2] + p[2] / n]
                    });
                    println!("CENTRE {path} {:.1} {:.1} {:.1}", c[0], c[1], c[2]);
                }
            }
            for ((m, shape), (subs, tris)) in found {
                let mat = &model.materials[m];
                println!(
                    "{archive}\t{path}\t#{m} {}\t{shape}\t{subs} sub {tris} tri\n  textures {:?}\n  samplers {:08x?}\n  lightmap {:?}",
                    mat.name, mat.textures, mat.samplers, mat.lightmap
                );
                for p in &mat.params {
                    let v: Vec<f32> = p.bits.iter().map(|&b| f32::from_bits(b)).collect();
                    println!("  param {:08x} {v:?}", p.hash);
                }
            }
        }
    }
}
