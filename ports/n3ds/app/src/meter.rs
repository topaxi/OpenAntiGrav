//! What each frame spent where: a line a second, the second's longest frame taken apart,
//! and the sums of a figures pass.

/// One frame's parts, in ms.
#[derive(Debug, Clone, Copy, Default)]
pub struct Frame {
    /// Start to start.
    pub whole: f32,
    pub sim: f32,
    /// Visibility and shadow casts.
    pub cull: f32,
    pub shadow: f32,
    /// Laying the craft effects out.
    pub fx: f32,
    /// Laying the HUD and the screens out.
    pub hud: f32,
    /// The processor's recording, and the GPU's drawing of the frame before.
    pub cpu: f32,
    pub gpu: f32,
    /// What the frame's end waited for the GPU and for the screen.
    pub gpu_wait: f32,
    pub vblank_wait: f32,
    /// The lower screen, the log and the card.
    pub text: f32,
    pub late: bool,
}

/// The columns of [`Frame::trace`].
pub const TRACE_HEAD: &str = "tick\twhole\tsim\tcull\tshadow\tfx\thud\tcpu\tvblank\ttext\n";

impl Frame {
    /// Appends this frame as a line of [`TRACE_HEAD`]'s columns. `whole` is the time from the
    /// start of the frame before to the start of this one.
    pub fn trace(&self, tick: u64, into: &mut String) {
        use std::fmt::Write as _;
        let _ = writeln!(
            into,
            "{tick}\t{:.2}\t{:.2}\t{:.2}\t{:.2}\t{:.2}\t{:.2}\t{:.2}\t{:.2}\t{:.2}",
            self.whole,
            self.sim,
            self.cull,
            self.shadow,
            self.fx,
            self.hud,
            self.cpu,
            self.vblank_wait,
            self.text,
        );
    }
}

/// The frames since the last [`Meter::take`].
#[derive(Default)]
pub struct Meter {
    whole: Vec<f32>,
    cpu: Vec<f32>,
    gpu: Vec<f32>,
    sum: Frame,
    longest: Frame,
    late: u32,
}

/// Mean, 95th percentile and worst.
pub fn spread(values: &mut [f32]) -> [f32; 3] {
    values.sort_unstable_by(f32::total_cmp);
    let mean = values.iter().sum::<f32>() / values.len().max(1) as f32;
    let at = |i: usize| values.get(i).copied().unwrap_or(0.0);
    [
        mean,
        at(values.len() * 95 / 100),
        at(values.len().saturating_sub(1)),
    ]
}

impl Meter {
    pub fn add(&mut self, frame: Frame) {
        self.whole.push(frame.whole);
        self.cpu.push(frame.cpu);
        self.gpu.push(frame.gpu);
        self.sum.sim += frame.sim;
        self.sum.shadow += frame.shadow;
        self.sum.fx += frame.fx;
        self.sum.hud += frame.hud;
        self.late += u32::from(frame.late);
        if frame.whole > self.longest.whole {
            self.longest = frame;
        }
    }

    pub fn frames(&self) -> usize {
        self.whole.len()
    }

    /// The figures of the frames added, and forgets them.
    pub fn take(&mut self) -> String {
        let count = self.frames().max(1) as f32;
        let whole = spread(&mut self.whole);
        let cpu = spread(&mut self.cpu);
        let gpu = spread(&mut self.gpu);
        let l = self.longest;
        let line = format!(
            "frame {:.1}/95 {:.1}/worst {:.1} CPU {:.1}/{:.1} GPU {:.1}/{:.1} sim {:.1} shad {:.1} fx {:.1} hud {:.1} late {}\n \
             longest {:.1}: sim {:.1} cull+shad {:.1} cpu {:.1} gpuwait {:.1} vblank {:.1} text {:.1}",
            whole[0],
            whole[1],
            whole[2],
            cpu[0],
            cpu[2],
            gpu[0],
            gpu[2],
            self.sum.sim / count,
            self.sum.shadow / count,
            self.sum.fx / count,
            self.sum.hud / count,
            self.late,
            l.whole,
            l.sim,
            l.cull,
            l.cpu,
            l.gpu_wait,
            l.vblank_wait,
            l.text,
        );
        *self = Self::default();
        line
    }
}
