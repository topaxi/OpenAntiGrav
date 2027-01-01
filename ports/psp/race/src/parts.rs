//! What each lap of an autopilot race leaves out, to measure what it costs, and the figures
//! a lap's pictures had.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use crate::gu::Times;
use crate::scene::Weight;

/// Which of the parts whose cost is in question are drawn.
#[derive(Clone, Copy)]
pub struct Parts {
    pub shadows: bool,
    pub sky: bool,
    pub motion: bool,
}

const ALL: Parts = Parts {
    shadows: true,
    sky: true,
    motion: true,
};

impl Parts {
    /// The autopilot's second lap has no shadows, its third no sky and nothing moving; a
    /// person who drives has everything.
    pub fn of(lap: u32, manual: bool) -> Self {
        match lap {
            2 if !manual => Self {
                shadows: false,
                ..ALL
            },
            3 if !manual => Self {
                sky: false,
                motion: false,
                ..ALL
            },
            _ => ALL,
        }
    }

    /// The words for the top line.
    pub fn off(self) -> &'static str {
        if !self.shadows {
            ": NO SHADOWS"
        } else if !self.sky {
            ": NO SKY, NO MOTION"
        } else {
            ""
        }
    }

    /// The words for a lap's figures.
    fn name(self) -> &'static str {
        if !self.shadows {
            "no shadows"
        } else if !self.sky {
            "no sky or motion"
        } else {
            "everything"
        }
    }
}

const LAPS: usize = 3;
/// Room for a lap's pictures, taken before the race.
const PICTURES: usize = 4096;

#[derive(Default)]
struct Lap {
    frames: Vec<u32>,
    build: Vec<u32>,
    wait: Vec<u32>,
    blank: Vec<u32>,
    ge: Vec<u32>,
    tick: Vec<u32>,
    vertices: Vec<u32>,
    draws: Vec<u32>,
    late: u32,
    /// What its last picture was drawn with.
    shown: Option<Parts>,
}

/// The figures of each lap's pictures.
pub struct Laps {
    laps: [Lap; LAPS],
    /// The lap of the picture whose frame time comes next.
    last: Option<usize>,
}

/// Mean, 95% and worst of `values`, which it sorts.
fn spread(values: &mut [u32]) -> [u32; 3] {
    values.sort_unstable();
    let n = values.len().max(1);
    let sum: u64 = values.iter().map(|&v| u64::from(v)).sum();
    [
        (sum / n as u64) as u32,
        values.get(n * 95 / 100).copied().unwrap_or(0),
        values.last().copied().unwrap_or(0),
    ]
}

impl Laps {
    pub fn new() -> Self {
        let mut laps: [Lap; LAPS] = Default::default();
        for lap in &mut laps {
            for list in [
                &mut lap.frames,
                &mut lap.build,
                &mut lap.wait,
                &mut lap.blank,
                &mut lap.ge,
                &mut lap.tick,
                &mut lap.vertices,
                &mut lap.draws,
            ] {
                list.reserve(PICTURES);
            }
        }
        Self { laps, last: None }
    }

    /// The time from the picture before to this one.
    pub fn frame(&mut self, micros: u32, late: bool) {
        if let Some(at) = self.last.take() {
            self.laps[at].frames.push(micros);
            self.laps[at].late += u32::from(late);
        }
    }

    pub fn picture(&mut self, lap: u32, shown: Parts, tick: u32, times: &Times, weight: &Weight) {
        let Some(at) = (lap as usize).checked_sub(1).filter(|&at| at < LAPS) else {
            return;
        };
        let lap = &mut self.laps[at];
        lap.shown = Some(shown);
        lap.tick.push(tick);
        lap.build.push(times.build);
        lap.wait.push(times.wait);
        lap.blank.push(times.blank);
        lap.ge.push(times.ge);
        lap.vertices.push(weight.vertices);
        lap.draws.push(weight.draws);
        self.last = Some(at);
    }

    pub fn lines(&mut self) -> Vec<String> {
        let mut lines = Vec::new();
        lines.push("per lap: mean / 95% / worst (times in ms)".into());
        for (at, lap) in self.laps.iter_mut().enumerate() {
            if lap.build.is_empty() {
                continue;
            }
            lines.push(format!(
                "lap {} ({}): {} pictures, {} late",
                at + 1,
                lap.shown.unwrap_or(ALL).name(),
                lap.build.len(),
                lap.late
            ));
            let time: u64 = lap.frames.iter().map(|&v| u64::from(v)).sum();
            lines.push(format!(
                "  pictures a second {:.1}",
                lap.frames.len() as f64 * 1e6 / time.max(1) as f64
            ));
            for (name, values) in [
                ("frame", &mut lap.frames),
                ("ticks", &mut lap.tick),
                ("CPU build", &mut lap.build),
                ("GE wait", &mut lap.wait),
                ("GE time", &mut lap.ge),
                ("vblank", &mut lap.blank),
            ] {
                let [mean, most, worst] = spread(values).map(|v| f64::from(v) / 1000.0);
                lines.push(format!("  {name:<10}{mean:7.2} {most:7.2} {worst:7.2}"));
            }
            for (name, values) in [("vertices", &mut lap.vertices), ("draws", &mut lap.draws)] {
                let [mean, most, worst] = spread(values);
                lines.push(format!("  {name:<10}{mean:7} {most:7} {worst:7}"));
            }
        }
        lines
    }
}
