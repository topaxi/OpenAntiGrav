//! Laps at a fixed step a frame, without a key: one eye and both, textures in linear and in
//! video memory, without the wait for the screen. The first frames of a lap are not counted.

const SETTLE: u32 = 4;

/// The pass in hand.
#[derive(Clone, Copy)]
pub struct Run {
    pub distance: f32,
    pub both: bool,
    pub vram: bool,
}

const PASSES: [(bool, bool, &str); 4] = [
    (false, false, "1 eye  lin "),
    (true, false, "2 eyes lin "),
    (false, true, "1 eye  vram"),
    (true, true, "2 eyes vram"),
];

pub struct Bench {
    step: f32,
    pass: usize,
    frame: u32,
    distance: f32,
    last: u64,
    frames: Vec<f32>,
    cpu: f64,
    gpu: f64,
    most_draws: u32,
    lines: Vec<String>,
}

fn now() -> u64 {
    // SAFETY: reads the system tick counter.
    unsafe { ctru_sys::svcGetSystemTick() }
}

impl Bench {
    pub fn new(step: f32) -> Self {
        Self {
            step,
            pass: 0,
            frame: 0,
            distance: 0.0,
            last: now(),
            frames: Vec::new(),
            cpu: 0.0,
            gpu: 0.0,
            most_draws: 0,
            lines: vec!["ms a frame: mean med 95% worst".to_owned()],
        }
    }

    pub fn current(&self) -> Option<Run> {
        PASSES.get(self.pass).map(|&(both, vram, _)| Run {
            distance: self.distance,
            both,
            vram,
        })
    }

    /// Takes one frame's figures; returns the table once, after the last pass.
    pub fn frame(&mut self, cpu: f32, gpu: f32, draws: u32, length: f32) -> Option<Vec<String>> {
        let at = now();
        let ms = (at - self.last) as f64 / f64::from(ctru_sys::SYSCLOCK_ARM11) * 1e3;
        self.last = at;
        self.frame += 1;
        if self.frame > SETTLE {
            self.frames.push(ms as f32);
            self.cpu += f64::from(cpu);
            self.gpu += f64::from(gpu);
            self.most_draws = self.most_draws.max(draws);
            self.distance += self.step;
        }
        if self.distance < length {
            return None;
        }
        let count = self.frames.len().max(1);
        self.frames.sort_by(f32::total_cmp);
        let of = |share: usize| self.frames.get((count - 1) * share / 100).copied();
        let mean = self.frames.iter().sum::<f32>() / count as f32;
        let over = self.frames.iter().filter(|&&ms| ms > 16.7).count();
        self.lines.push(format!(
            "{} {mean:.1} {:.1} {:.1} {:.1}",
            PASSES[self.pass].2,
            of(50).unwrap_or(0.0),
            of(95).unwrap_or(0.0),
            of(100).unwrap_or(0.0),
        ));
        self.lines.push(format!(
            "  CPU {:.1} GPU {:.1} over16.7 {over}/{count}",
            self.cpu / count as f64,
            self.gpu / count as f64,
        ));
        self.pass += 1;
        (self.frame, self.distance, self.cpu, self.gpu) = (0, 0.0, 0.0, 0.0);
        self.frames.clear();
        if self.pass < PASSES.len() {
            println!("pass {} of {}", self.pass + 1, PASSES.len());
            return None;
        }
        self.lines.push(format!("most draws {}", self.most_draws));
        Some(self.lines.clone())
    }
}
