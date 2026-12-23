//! Laps flown without anyone at the buttons, so one photo of the last screen holds them.

use alloc::{format, string::String, vec::Vec};

/// One lap with one setting.
#[derive(Clone, Copy)]
pub struct Run {
    pub mhz: i32,
    /// The disc's visibility sets.
    pub sets: bool,
    /// Textures from video memory, as far as they fit there.
    pub vram: bool,
}

pub const RUNS: [Run; 4] = [
    Run {
        mhz: 222,
        sets: true,
        vram: true,
    },
    Run {
        mhz: 333,
        sets: true,
        vram: true,
    },
    Run {
        mhz: 333,
        sets: true,
        vram: false,
    },
    Run {
        mhz: 333,
        sets: false,
        vram: true,
    },
];

/// What one frame took and drew.
#[derive(Clone, Copy)]
pub struct Frame {
    pub build: u32,
    pub wait: u32,
    pub draws: u32,
    pub triangles: u32,
    pub list_bytes: u32,
}

pub fn line(run: Run, frames: &[Frame]) -> [String; 2] {
    let count = frames.len().max(1) as u64;
    let mean = |of: fn(&Frame) -> u32| frames.iter().map(|f| u64::from(of(f))).sum::<u64>() / count;
    let most = |of: fn(&Frame) -> u32| frames.iter().map(of).max().unwrap_or(0);
    let mut whole: Vec<u32> = frames.iter().map(|f| f.build + f.wait).collect();
    whole.sort_unstable();
    let at = |share: usize| {
        whole
            .get((whole.len() * share / 100).min(whole.len().saturating_sub(1)))
            .copied()
            .unwrap_or(0)
    };
    let ms = |us: u64| (us / 1000, us % 1000 / 100);
    let (a, b) = ms(mean(|f| f.build + f.wait));
    let (c, d) = ms(u64::from(at(50)));
    let (e, f) = ms(u64::from(at(95)));
    let (g, h) = ms(u64::from(most(|f| f.build + f.wait)));
    let (i, j) = ms(mean(|f| f.build));
    let (k, l) = ms(mean(|f| f.wait));
    [
        format!(
            "{} {}{} mean {a}.{b} med {c}.{d} p95 {e}.{f} max {g}.{h} cpu {i}.{j} +{k}.{l}",
            run.mhz,
            if run.sets { "sets" } else { "ALL " },
            if run.vram { " vram" } else { " ram " },
        ),
        format!(
            "  draws {}/{} tris {}/{} list {}/{} B, {} frames",
            mean(|f| f.draws),
            most(|f| f.draws),
            mean(|f| f.triangles),
            most(|f| f.triangles),
            mean(|f| f.list_bytes),
            most(|f| f.list_bytes),
            frames.len()
        ),
    ]
}
