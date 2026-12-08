//! Which mesh objects of a 2048 circuit model the original's sun-occlusion pass may draw.
//!
//! `Environment_Load` flags a mesh object `0x1` when its name contains `wohdtrack`, and the pass's
//! chunk list keeps the flagged ones with none of `0x2` (`weapon_pad`), `0x4` (`speedup_pad`),
//! `0x10` (`wohdmeshreflect`) or `0x20` (`wohdmeshrefract`)
//! (`docs/ghidra/functions/vita-2048-eu-v104/ship-shadows.md`, "Which sub-meshes the pass draws").
//!
//! ```sh
//! cargo run -p oag-rcs --example psp2_occlusion_census -- <archive.psarc> <entry path>...
//! ```

use std::path::Path;

use oag_rcs::rcsmodel::psp2;

fn main() {
    let mut args = std::env::args().skip(1);
    let archive = args.next().expect("archive");
    let verbose = std::env::var_os("OAG_CENSUS_VERBOSE").is_some();
    let mut a = oag_assets::psarc::Archive::open_file(Path::new(&archive)).expect("opens");
    let mut paths: Vec<String> = args.collect();
    if paths.is_empty() {
        paths = a
            .paths()
            .iter()
            .filter(|p| p.ends_with("track.rcsmodel") || p.ends_with("track.final.rcsmodel"))
            .cloned()
            .collect();
    }
    for path in paths {
        let blob = a.read_path(&path).expect("reads");
        let model = psp2::parse(&blob).expect("parses");
        let mesh_of: std::collections::HashMap<usize, usize> =
            model.scene.mesh_by_record().into_iter().collect();
        let cpu = &blob[model.sections[0].at..model.sections[0].at + model.sections[0].len];
        let word = |at: usize| u32::from_le_bytes(cpu[at..at + 4].try_into().unwrap());
        let fl = |at: usize| f32::from_bits(word(at));
        let spheres = word(0x30) as usize;
        if verbose {
            println!(
                "header +0x28 {:#x} +0x2c {:#x} +0x30 {:#x} +0x34 {:#x}",
                word(0x28),
                word(0x2c),
                spheres,
                word(0x34)
            );
        }
        // The submesh object's `+0x14` word, bit `0x2`, against the material's lightmap sampler.
        let mut agree = [[0usize; 2]; 2];
        for s in &model.submeshes {
            let flag = (word(s.record - 4) & 2 != 0) as usize;
            let lit = s
                .material
                .and_then(|i| model.materials.get(i))
                .is_some_and(|mat| mat.lightmap.is_some()) as usize;
            agree[flag][lit] += 1;
        }
        let unordered = model
            .scene
            .meshes
            .iter()
            .filter(|m| m.submesh_records.windows(2).any(|w| w[0] > w[1]))
            .count();
        println!("  mesh objects whose submesh list is not in record order: {unordered}");
        println!("  +0x14&2 x lightmap: [flag][lit] {agree:?}");
        let mut kept = 0;
        let mut lit_kept = 0;
        let mut lit_all = 0;
        for (m, mesh) in model.scene.meshes.iter().enumerate() {
            let name = mesh.name.to_ascii_lowercase();
            let flag = |s: &str| name.contains(s);
            let keep = flag("wohdtrack")
                && !flag("weapon_pad")
                && !flag("speedup_pad")
                && !flag("wohdmeshreflect")
                && !flag("wohdmeshrefract");
            let lit: Vec<usize> = model
                .submeshes
                .iter()
                .filter(|s| mesh_of.get(&s.record) == Some(&m))
                .filter(|s| {
                    s.material
                        .and_then(|i| model.materials.get(i))
                        .is_some_and(|mat| mat.lightmap.is_some())
                })
                .map(|s| s.indices.len())
                .collect();
            lit_all += usize::from(!lit.is_empty());
            if keep {
                kept += 1;
                lit_kept += usize::from(!lit.is_empty());
            }
            // Vertex box of the mesh object, to compare with the file's sphere.
            let mut lo = [f32::MAX; 3];
            let mut hi = [f32::MIN; 3];
            for s in model
                .submeshes
                .iter()
                .filter(|s| mesh_of.get(&s.record) == Some(&m))
            {
                for p in &s.positions {
                    for a in 0..3 {
                        lo[a] = lo[a].min(p[a]);
                        hi[a] = hi[a].max(p[a]);
                    }
                }
            }
            if verbose && spheres + (m + 1) * 16 <= cpu.len() {
                let at = spheres + m * 16;
                println!(
                    "       sphere {:.1} {:.1} {:.1} r {:.1}  box centre {:.1} {:.1} {:.1}",
                    fl(at),
                    fl(at + 4),
                    fl(at + 8),
                    fl(at + 12),
                    (lo[0] + hi[0]) / 2.0,
                    (lo[1] + hi[1]) / 2.0,
                    (lo[2] + hi[2]) / 2.0
                );
            }
            if verbose {
                println!(
                    "  {m:4} {} {:>5} {:<60} lit {:?}",
                    if keep { "K" } else { "-" },
                    mesh.flags,
                    mesh.name,
                    lit
                );
            }
        }
        println!(
            "{path}: {} mesh objects, {kept} named wohdtrack (kept), {lit_all} with a lightmapped submesh, {lit_kept} of those kept",
            model.scene.meshes.len()
        );
    }
}
