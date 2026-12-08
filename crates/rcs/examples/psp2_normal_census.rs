//! |N| census of a 2048/Omega circuit model's vertex normals, raw and through the node's bind matrix.
//!
//! ```sh
//! cargo run -p oag-rcs --example psp2_normal_census -- <archive.psarc> <entry path>...
//! ```

use std::collections::BTreeMap;
use std::path::Path;

use oag_rcs::rcsmodel::psp2;

#[derive(Default)]
struct Acc {
    n: usize,
    sum: f64,
    min: f32,
    max: f32,
    below_90: usize,
    below_97: usize,
}

impl Acc {
    fn add(&mut self, l: f32) {
        if self.n == 0 {
            self.min = l;
            self.max = l;
        }
        self.n += 1;
        self.sum += f64::from(l);
        self.min = self.min.min(l);
        self.max = self.max.max(l);
        self.below_90 += usize::from(l < 0.9);
        self.below_97 += usize::from(l < 0.97);
    }
    fn show(&self) -> String {
        format!(
            "n {:>8} mean {:.4} min {:.3} max {:.3} <0.97 {:>7} <0.90 {:>7}",
            self.n,
            self.sum / self.n.max(1) as f64,
            self.min,
            self.max,
            self.below_97,
            self.below_90
        )
    }
}

fn len(v: [f32; 3]) -> f32 {
    (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt()
}

fn main() {
    let mut args = std::env::args().skip(1);
    let archive = args.next().expect("archive");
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
        let mut by_mat: BTreeMap<String, (Acc, Acc)> = BTreeMap::new();
        for s in &model.submeshes {
            let m = s.material.map_or("-".into(), |m| {
                model.materials[m]
                    .name
                    .rsplit('/')
                    .next()
                    .unwrap_or("")
                    .to_string()
            });
            let e = by_mat.entry(m).or_default();
            let bind = s
                .node
                .and_then(|n| model.scene.nodes.get(n))
                .and_then(|n| n.bind);
            for n in &s.normals {
                e.0.add(len(*n));
                if let Some(b) = bind {
                    // row-major, translation in row 3: v * M
                    let t = [
                        n[0] * b[0] + n[1] * b[4] + n[2] * b[8],
                        n[0] * b[1] + n[1] * b[5] + n[2] * b[9],
                        n[0] * b[2] + n[1] * b[6] + n[2] * b[10],
                    ];
                    e.1.add(len(t));
                } else {
                    e.1.add(len(*n));
                }
            }
        }
        println!("== {path}");
        for (m, (raw, via)) in &by_mat {
            println!(
                "{m:<48} raw  {}\n{:<48} bind {}",
                raw.show(),
                "",
                via.show()
            );
        }
    }
}
