//! Measures the vertical loop of each spline path of a track file: the stretch where the road
//! turns over (its up points below the horizon), widened to where it is level again.
//! Prints per loop: its height and extent in its own plane, the radius of curvature along it
//! against the turn, its lateral drift from entry to exit, and the road's width.
//!
//! `cargo run -p oag-trackfile --example track_loops -- <manifest.track.toml> [csv-out]`
//!
//! The csv holds every loop point in the loop's plane (along, up, lateral), its radius and the
//! road's width: a side view (`docs/formats/track-file.md`, "Measuring a track's loops").

use std::error::Error;

type V = [f32; 3];

fn sub(a: V, b: V) -> V {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn dot(a: V, b: V) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross(a: V, b: V) -> V {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
fn unit(a: V) -> V {
    let l = dot(a, a).sqrt();
    a.map(|c| c / l)
}

/// Radius of the circle through three points of a plane.
fn circumradius(a: [f32; 2], b: [f32; 2], c: [f32; 2]) -> f32 {
    let d = |p: [f32; 2], q: [f32; 2]| ((p[0] - q[0]).powi(2) + (p[1] - q[1]).powi(2)).sqrt();
    let area2 = ((b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])).abs();
    if area2 < 1e-6 {
        f32::INFINITY
    } else {
        d(a, b) * d(b, c) * d(c, a) / (2.0 * area2)
    }
}

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let manifest = args
        .first()
        .ok_or("usage: track_loops <manifest.track.toml> [csv-out]")?;
    let loaded = oag_trackfile::read(std::path::Path::new(manifest))?;
    let mut csv = String::from("path,index,along,up,lateral,radius,turn_deg,width\n");
    for (p, path) in loaded.track.ai.paths.iter().enumerate() {
        let pts = &path.points;
        let n = pts.len();
        let up_y = |k: usize| -pts[k % n].down[1];
        let inverted: Vec<usize> = (0..n).filter(|&k| up_y(k) < -0.2).collect();
        let (Some(&first), Some(&last)) = (inverted.first(), inverted.last()) else {
            println!("path {p}: no loop ({n} points)");
            continue;
        };
        // Widen to level road either side (up within about 8 degrees of vertical).
        let mut a = first + n;
        while up_y(a) < 0.99 {
            a -= 1;
        }
        let mut b = last + n;
        while up_y(b) < 0.99 {
            b += 1;
        }
        let span: Vec<usize> = (a..=b).map(|k| k % n).collect();
        // The loop's plane: its normal is the mean lateral over the inverted part; along is
        // the entry's heading in that plane.
        let axis = unit(inverted.iter().fold([0.0; 3], |s, &k| {
            let l = pts[k].lateral;
            [s[0] + l[0], s[1] + l[1], s[2] + l[2]]
        }));
        let entry = pts[span[0]].pos;
        let heading = sub(pts[span[1]].pos, entry);
        let along = unit(sub(heading, axis.map(|c| c * dot(heading, axis))));
        let mut up = cross(axis, along);
        if up[1] < 0.0 {
            up = up.map(|c| -c);
        }
        let local: Vec<V> = span
            .iter()
            .map(|&k| {
                let d = sub(pts[k].pos, entry);
                [dot(d, along), dot(d, up), dot(d, axis)]
            })
            .collect();
        let width = |k: usize| pts[k].half_width_left + pts[k].half_width_right;
        let (mut lo, mut hi) = ([f32::INFINITY; 2], [f32::NEG_INFINITY; 2]);
        for l in &local {
            lo = [lo[0].min(l[0]), lo[1].min(l[1])];
            hi = [hi[0].max(l[0]), hi[1].max(l[1])];
        }
        let exit = local[local.len() - 1];
        let widths: Vec<f32> = span.iter().map(|&k| width(k)).collect();
        println!(
            "path {p}: loop over points {}..{} ({} points), height {:.0}, along {:.0}..{:.0}, \
             exit {:.0} along {:.0} up, lateral drift {:.1}, road width {:.1}..{:.1} (approach {:.1})",
            span[0],
            span[span.len() - 1],
            span.len(),
            hi[1] - lo[1],
            lo[0],
            hi[0],
            exit[0],
            exit[1],
            exit[2],
            widths.iter().copied().fold(f32::INFINITY, f32::min),
            widths.iter().copied().fold(0.0, f32::max),
            width((a + n - 40) % n),
        );
        println!("  turn(deg)  radius   along      up  lateral  width");
        for (s, &k) in span.iter().enumerate() {
            let radius = if s >= 3 && s + 3 < span.len() {
                let q = |j: usize| [local[j][0], local[j][1]];
                circumradius(q(s - 3), q(s), q(s + 3))
            } else {
                f32::NAN
            };
            let u = pts[k].down.map(|c| -c);
            let turn = (-dot(u, along)).atan2(dot(u, up)).to_degrees();
            let l = local[s];
            if s % 3 == 0 {
                println!(
                    "  {turn:8.1} {radius:7.1} {:7.1} {:7.1} {:7.1} {:6.1}",
                    l[0],
                    l[1],
                    l[2],
                    width(k)
                );
            }
            csv.push_str(&format!(
                "{p},{k},{:.2},{:.2},{:.2},{radius:.2},{turn:.1},{:.2}\n",
                l[0],
                l[1],
                l[2],
                width(k)
            ));
        }
    }
    if let Some(out) = args.get(1) {
        std::fs::write(out, csv)?;
    }
    Ok(())
}
