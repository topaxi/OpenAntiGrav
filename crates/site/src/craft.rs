//! The site's three craft as wire meshes: points in the craft's own frame (forward, right,
//! up, in units of about a tenth of its length) and the edges between them.

/// A craft's shape.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Design {
    /// Long and slender: a spear of a nose, a narrow body, short swept wings and twin fins.
    Needle,
    /// Wide and flat: two prongs reaching forward either side of a low cockpit, a broad tail.
    Splitter,
    /// Short and heavy: a blunt nose between two big side pods and one tall fin.
    Bulwark,
}

impl Design {
    /// Every design, in slot order.
    pub const ALL: [Self; 3] = [Self::Needle, Self::Splitter, Self::Bulwark];

    /// The design flying `slot`.
    #[must_use]
    pub fn for_slot(slot: usize) -> Self {
        Self::ALL[slot % Self::ALL.len()]
    }

    /// The points and edges.
    #[must_use]
    pub fn mesh(self) -> Mesh {
        let mut m = Mesh::default();
        match self {
            Self::Needle => needle(&mut m),
            Self::Splitter => splitter(&mut m),
            Self::Bulwark => bulwark(&mut m),
        }
        m
    }
}

/// Points `[forward, right, up]` and edges between them by index.
#[derive(Debug, Default, Clone)]
pub struct Mesh {
    pub points: Vec<[f32; 3]>,
    pub edges: Vec<(u16, u16)>,
}

/// A point on the centre line, or a left-right pair mirrored across it.
#[derive(Clone, Copy)]
enum P {
    One(u16),
    Two(u16, u16),
}

impl Mesh {
    fn one(&mut self, f: f32, u: f32) -> P {
        self.points.push([f, 0.0, u]);
        P::One(self.points.len() as u16 - 1)
    }

    fn two(&mut self, f: f32, r: f32, u: f32) -> P {
        self.points.push([f, -r, u]);
        self.points.push([f, r, u]);
        let k = self.points.len() as u16;
        P::Two(k - 2, k - 1)
    }

    /// Joins `a` to `b` on each side; a centre point joins both of a pair.
    fn join(&mut self, a: P, b: P) {
        match (a, b) {
            (P::One(a), P::One(b)) => self.edges.push((a, b)),
            (P::One(c), P::Two(l, r)) | (P::Two(l, r), P::One(c)) => {
                self.edges.push((c, l));
                self.edges.push((c, r));
            }
            (P::Two(al, ar), P::Two(bl, br)) => {
                self.edges.push((al, bl));
                self.edges.push((ar, br));
            }
        }
    }

    /// Joins a pair's two sides to each other.
    fn across(&mut self, a: P) {
        if let P::Two(l, r) = a {
            self.edges.push((l, r));
        }
    }

    /// Joins each point to the next, `closed` back to the first.
    fn chain(&mut self, points: &[P], closed: bool) {
        for w in points.windows(2) {
            self.join(w[0], w[1]);
        }
        if closed && points.len() > 2 {
            self.join(points[points.len() - 1], points[0]);
        }
    }
}

fn needle(m: &mut Mesh) {
    let nose = m.one(5.2, 0.25);
    // A diamond section behind the nose, then the cockpit's hump, then the tail's section.
    let neck_side = m.two(2.2, 0.55, 0.35);
    let neck_top = m.one(2.2, 0.85);
    let neck_belly = m.one(2.2, -0.05);
    let canopy = m.one(0.6, 1.2);
    let tail_side = m.two(-3.4, 0.75, 0.4);
    let tail_top = m.one(-3.4, 0.95);
    let tail_belly = m.one(-3.4, 0.0);
    for p in [neck_side, neck_top, neck_belly] {
        m.join(nose, p);
    }
    m.chain(&[neck_top, neck_side, neck_belly], false);
    m.chain(&[tail_top, tail_side, tail_belly], false);
    m.join(neck_side, tail_side);
    m.join(neck_belly, tail_belly);
    m.chain(&[neck_top, canopy, tail_top], false);
    m.join(canopy, neck_side);
    // Short swept wings, low on the body.
    let wing_root = m.two(-0.6, 0.65, 0.25);
    let wing_tip = m.two(-2.9, 2.7, 0.05);
    let wing_back = m.two(-3.2, 0.75, 0.25);
    m.chain(&[wing_root, wing_tip, wing_back], false);
    // Twin fins raked back from the tail.
    let fin_top = m.two(-3.9, 0.55, 1.9);
    let fin_foot = m.two(-2.6, 0.6, 0.85);
    m.chain(&[fin_foot, fin_top, tail_side], false);
}

fn splitter(m: &mut Mesh) {
    // Two prongs: each a flat blade from a tip out front back to the body.
    let tip = m.two(4.6, 1.7, 0.15);
    let prong_in = m.two(1.2, 0.75, 0.3);
    let prong_out = m.two(0.6, 2.5, 0.3);
    let prong_top = m.two(1.6, 1.6, 0.6);
    m.chain(&[tip, prong_in, prong_out], true);
    m.join(tip, prong_top);
    m.join(prong_top, prong_in);
    m.join(prong_top, prong_out);
    // The gap between the prongs, and a low cockpit set back in it.
    let notch = m.one(1.4, 0.3);
    m.join(notch, prong_in);
    let canopy_front = m.one(0.7, 0.9);
    let canopy_back = m.one(-1.0, 1.05);
    let canopy_side = m.two(-0.6, 0.6, 0.7);
    m.chain(&[notch, canopy_front, canopy_back], false);
    m.join(canopy_front, canopy_side);
    m.join(canopy_side, canopy_back);
    // A broad, flat tail.
    let tail_out = m.two(-3.2, 2.8, 0.25);
    let tail_in = m.two(-3.4, 1.1, 0.55);
    let tail_mid = m.one(-3.5, 0.5);
    m.join(prong_out, tail_out);
    m.join(prong_in, tail_in);
    m.join(canopy_side, tail_in);
    m.chain(&[tail_out, tail_in, tail_mid], false);
    // Two stubby fins at the tail's outer corners.
    let fin = m.two(-3.6, 2.5, 1.1);
    m.join(tail_out, fin);
    m.join(fin, tail_in);
}

fn bulwark(m: &mut Mesh) {
    // A short, blunt nose block.
    let nose_top = m.two(3.4, 0.6, 0.75);
    let nose_low = m.two(3.6, 0.6, 0.05);
    m.across(nose_top);
    m.across(nose_low);
    m.join(nose_top, nose_low);
    // The body, high and boxy, with a raised cockpit.
    let body_top = m.two(1.2, 0.8, 1.2);
    let body_low = m.two(1.2, 0.9, 0.0);
    let canopy = m.one(0.4, 1.7);
    let rear_top = m.two(-3.0, 0.9, 1.25);
    let rear_low = m.two(-3.0, 0.9, 0.0);
    m.join(nose_top, body_top);
    m.join(nose_low, body_low);
    m.join(body_top, body_low);
    m.join(body_top, canopy);
    m.join(canopy, rear_top);
    m.join(body_top, rear_top);
    m.join(body_low, rear_low);
    m.join(rear_top, rear_low);
    m.across(rear_top);
    // Two big side pods, wide at the shoulders and squared off at the back.
    let pod_front_top = m.two(1.6, 2.2, 0.85);
    let pod_front_low = m.two(1.8, 2.2, 0.0);
    let pod_out_top = m.two(0.2, 2.9, 0.95);
    let pod_out_low = m.two(0.2, 2.9, 0.0);
    let pod_back_top = m.two(-3.5, 2.7, 0.95);
    let pod_back_low = m.two(-3.5, 2.7, 0.0);
    let pod_back_in = m.two(-3.5, 1.6, 0.9);
    m.chain(
        &[pod_front_top, pod_out_top, pod_back_top, pod_back_in],
        false,
    );
    m.chain(&[pod_front_low, pod_out_low, pod_back_low], false);
    m.join(pod_front_top, pod_front_low);
    m.join(pod_out_top, pod_out_low);
    m.join(pod_back_top, pod_back_low);
    m.join(pod_front_top, body_top);
    m.join(pod_front_low, body_low);
    m.join(pod_back_in, rear_top);
    // One tall fin on the centre line.
    let fin_front = m.one(-1.6, 1.4);
    let fin_top = m.one(-3.6, 2.9);
    let fin_back = m.one(-3.4, 1.3);
    m.chain(&[fin_front, fin_top, fin_back], false);
}
