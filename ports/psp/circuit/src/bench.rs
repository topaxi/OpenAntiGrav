//! Laps flown without anyone at the buttons, so one photo of the last screen holds them.

use alloc::{format, string::String, vec::Vec};

/// What a lap changes against the first way of drawing.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum How {
    /// The pack's vertices, one list.
    Base,
    /// Base with one pixel on screen: the GE's cost a vertex.
    NoPixels,
    /// Base without textures.
    NoTexture,
    /// Base, the next list built while the GE runs this one.
    Two,
    /// Two, with the compact draws.
    Compact,
    /// Compact, with long triangles split for the guard band.
    Split,
    /// Base without the visibility sets: slow on purpose.
    NoSets,
}

impl How {
    pub fn name(self) -> &'static str {
        match self {
            Self::Base => "base",
            Self::NoPixels => "1pixel",
            Self::NoTexture => "notex",
            Self::Two => "2lists",
            Self::Compact => "compact",
            Self::Split => "split",
            Self::NoSets => "without visibility data, slow on purpose:",
        }
    }

    pub fn deferred(self) -> bool {
        matches!(self, Self::Two | Self::Compact | Self::Split)
    }
}

pub const RUNS: [(i32, How); 8] = [
    (222, How::Base),
    (333, How::Base),
    (333, How::NoPixels),
    (333, How::NoTexture),
    (333, How::Two),
    (333, How::Compact),
    (333, How::Split),
    (333, How::NoSets),
];

/// What one frame took and drew.
#[derive(Clone, Copy)]
pub struct Frame {
    pub build: u32,
    pub wait: u32,
    pub draws: u32,
    pub triangles: u32,
    /// Vertices the GE is made to transform: the indices sent.
    pub vertices: u32,
    pub list_bytes: u32,
}

pub fn line(mhz: i32, how: How, frames: &[Frame]) -> [String; 2] {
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
            "{mhz} {} {}f cpu {i}.{j} +{k}.{l}",
            how.name(),
            frames.len()
        ),
        format!(
            " mean {a}.{b} med {c}.{d} p95 {e}.{f} max {g}.{h} v {}k/{}k t {}k d {}",
            mean(|f| f.vertices) / 1000,
            most(|f| f.vertices) / 1000,
            mean(|f| f.triangles) / 1000,
            mean(|f| f.draws),
        ),
    ]
}
