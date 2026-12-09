//! Dumps the world-space triangles of a circuit model's material family as flat f32 records.
//!
//! ```sh
//! cargo run -p oag-rcs --example psp2_road_dump -- <archive.psarc> <entry path> <material substring> <out.bin>
//! ```
//!
//! Output: per triangle, three vertices of `x y z nx ny nz` as little-endian f32 (72 bytes).

use std::io::Write;
use std::path::Path;

use oag_rcs::rcsmodel::psp2;

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let [archive, path, mat, out] = a.as_slice() else {
        panic!("usage: <archive.psarc> <entry path> <material substring> <out.bin>");
    };
    let mut arch = oag_assets::psarc::Archive::open_file(Path::new(archive)).expect("opens");
    let blob = arch.read_path(path).expect("reads");
    let model = psp2::parse(&blob).expect("parses");
    let mut w = std::io::BufWriter::new(std::fs::File::create(out).expect("creates"));
    let (mut tris, mut skipped) = (0usize, 0usize);
    for s in &model.submeshes {
        let name = s
            .material
            .map_or(String::new(), |m| model.materials[m].name.to_lowercase());
        if !name.contains(&mat.to_lowercase()) {
            continue;
        }
        if s.node.is_some() {
            skipped += s.indices.len() / 3;
            continue;
        }
        for t in s.indices.as_chunks::<3>().0 {
            for &i in t {
                let p = s.positions[usize::from(i)];
                let n = s.normals.get(usize::from(i)).copied().unwrap_or([0.0; 3]);
                for v in p.into_iter().chain(n) {
                    w.write_all(&v.to_le_bytes()).expect("writes");
                }
            }
            tris += 1;
        }
    }
    eprintln!("{tris} triangles written, {skipped} node-bound triangles skipped");
}
