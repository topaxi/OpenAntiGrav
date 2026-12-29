//! What to tell an author about a gate: one that starts shut with nothing on the road before it
//! that would open it, one that shuts the only road for good, and one that shuts too soon after
//! its order.

use oag_vex::collision::SurfaceKind;
use oag_vex::pads::PadVolume;

use super::{Mover, add, called, cross, dot, scaled, sub, turned};
use crate::Track;
use crate::art::motion::Repeat;
use crate::sends::{On, Send};

/// How high over the road a craft's middle is taken to be, in world units.
const OVER: f32 = 4.0;
/// The places looked at between two points of the line.
const LOOKS: usize = 8;
/// The seconds from an order until the road may be taken: what the fastest craft of any title needs
/// to stop short of the gate, or else to be through (`docs/physics/moving-collision.md`, "In a
/// race", fair warning).
const FAIR: f32 = 3.5;
/// Seconds from one look at a moving wall to the next.
const LOOK: f32 = 0.1;

/// From one point of the line to the next, at the height of a craft.
struct Step {
    from: [f32; 3],
    to: [f32; 3],
    next: Vec<usize>,
}

/// What to tell the author of `track` about its gates.
pub(crate) fn warnings(track: &Track) -> Vec<String> {
    if track.movers.iter().all(|mover| mover.on.is_none()) {
        return Vec::new();
    }
    let steps = steps(track);
    let mut warnings = Vec::new();
    for mover in &track.movers {
        let Some(channel) = &mover.on else {
            continue;
        };
        let end = track.mover_seconds(mover);
        let gate = Gate {
            track,
            mover,
            steps: &steps,
            grid: nearest(track, &steps),
        };
        let (first, last) = (gate.shut_at(0.0), gate.shut_at(end));
        let gives_way = (mover.back.as_ref())
            .map(|back| back.gives_way)
            .filter(|&seconds| seconds > 0.0);
        if let Some((node, taken)) = &first
            && !gate.by_the_clock(channel, |_| true)
            && !gate.opened_on_the_way(channel, taken)
            // By lap is soon enough where another way is open until then.
            && !(track.sends.iter().any(|send| send.channel == *channel) && gate.other_way(taken))
        {
            let then = gives_way.map_or(
                "Opponents wait at it for about 20 seconds".to_owned(),
                |seconds| format!("It opens by itself when a craft has waited {seconds} seconds"),
            );
            warnings.push(format!(
                "{} starts shut across the road, and between the grid and it nothing sends \
                 {channel:?}: put a trigger before it, or let it start open. {then}",
                called(*node, track.nodes[*node].name.as_deref())
            ));
        }
        let opening = mover.back.as_ref().map(|back| back.on.as_str());
        if first.is_none()
            && mover.repeat == Repeat::Clamp
            && gives_way.is_none()
            && !opening.is_some_and(|opening| gate.sent(opening))
            && let Some((node, taken)) = &last
            && !gate.other_way(taken)
        {
            let then = match opening {
                Some(opening) => format!(
                    "nothing on the track sends {opening:?}, which would open it: put a trigger \
                     for it on the road, or let it give way (oag_gives_way)"
                ),
                None => "nothing opens it again: give it an oag_off".to_owned(),
            };
            warnings.push(format!(
                "{} shuts the only road when {channel:?} is sent, and {then}",
                called(*node, track.nodes[*node].name.as_deref())
            ));
        }
        // From where it is open to where it takes the road, either way.
        let orders = [
            (first.is_none(), Some(channel.as_str()), 0.0, 1.0),
            (last.is_none(), opening, end, -1.0),
        ];
        for (open, order, from, way) in orders {
            let Some(order) = order.filter(|_| open) else {
                continue;
            };
            let looks = (1..(FAIR / LOOK).round() as usize)
                .map(|look| look as f32 * LOOK)
                .take_while(|&after| after <= end);
            let soon = looks
                .map(|after| (after, gate.shut_at(from + way * after)))
                .find_map(|(after, shut)| Some((after, shut?.0)));
            if let Some((after, node)) = soon {
                warnings.push(format!(
                    "{} takes the road {after:.1} seconds after {order:?}, and a craft at full \
                     speed needs {FAIR} to stop or to be through: let it stand still first, and \
                     show that it is about to shut",
                    called(node, track.nodes[node].name.as_deref())
                ));
            }
        }
    }
    warnings
}

/// An animation whose walls may take the road.
struct Gate<'a> {
    track: &'a Track,
    mover: &'a Mover,
    steps: &'a [Step],
    /// The step the grid is nearest to.
    grid: Option<usize>,
}

/// The step of the line nearest to the grid.
fn nearest(track: &Track, steps: &[Step]) -> Option<usize> {
    let far = |step: &Step| {
        let away = sub(step.from, track.start.position);
        dot(away, away)
    };
    (0..steps.len()).min_by(|&a, &b| far(&steps[a]).total_cmp(&far(&steps[b])))
}

impl Gate<'_> {
    /// The node that shuts the road `second` seconds into the animation, and which steps of the
    /// line are taken then; `None` where the road is free.
    fn shut_at(&self, second: f32) -> Option<(usize, Vec<bool>)> {
        let walls = walls(self.track, self.mover, second);
        let corners = || walls.iter().flat_map(|(_, abc)| abc);
        let bound = |axis: usize, most: fn(f32, f32) -> f32, from: f32| {
            corners().map(|at| at[axis]).fold(from, most)
        };
        let low: [f32; 3] = std::array::from_fn(|axis| bound(axis, f32::min, f32::INFINITY));
        let high: [f32; 3] = std::array::from_fn(|axis| bound(axis, f32::max, f32::NEG_INFINITY));
        let near = |step: &Step| {
            (0..3).all(|axis| {
                let (a, b) = (step.from[axis], step.to[axis]);
                a.min(b) <= high[axis] && a.max(b) >= low[axis]
            })
        };
        let mut by = None;
        let taken = (self.steps.iter())
            .map(|step| {
                let node = (walls.iter().filter(|_| near(step)))
                    .find_map(|(node, abc)| meets(step, abc).then_some(*node));
                by = by.or(node);
                node.is_some()
            })
            .collect();
        by.map(|node| (node, taken))
    }

    /// Whether a trigger of the track sends `channel`, or the race's clock does again and again.
    /// Not by lap: nobody completes one on a road that is shut.
    fn sent(&self, channel: &str) -> bool {
        let mut triggers = self.track.triggers.iter();
        triggers.any(|trigger| trigger.emits.as_deref() == Some(channel))
            || self.by_the_clock(channel, |send| send.every.is_some())
    }

    fn by_the_clock(&self, channel: &str, which: impl Fn(&Send) -> bool) -> bool {
        let mut sends = self.track.sends.iter();
        sends.any(|send| send.on == On::Go && send.channel == channel && which(send))
    }

    /// Whether the line leads from the grid back to it without any step that is `taken`.
    fn other_way(&self, taken: &[bool]) -> bool {
        let Some(grid) = self.grid.filter(|&grid| !taken[grid]) else {
            return false;
        };
        let mut open = self.steps[grid].next.clone();
        let mut seen = vec![false; self.steps.len()];
        while let Some(at) = open.pop() {
            if taken[at] || std::mem::replace(&mut seen[at], true) {
                continue;
            }
            if at == grid {
                return true;
            }
            open.extend(&self.steps[at].next);
        }
        false
    }

    /// Whether a craft that sets out from the grid meets a trigger that sends `channel` before a
    /// step that is `taken` stops it, whichever way it takes.
    fn opened_on_the_way(&self, channel: &str, taken: &[bool]) -> bool {
        opened_on_the_way(self.track, channel, self.steps, self.grid, taken)
    }
}

fn opened_on_the_way(
    track: &Track,
    channel: &str,
    steps: &[Step],
    grid: Option<usize>,
    taken: &[bool],
) -> bool {
    let boxes: Vec<PadVolume> = track
        .triggers
        .iter()
        .filter(|trigger| trigger.emits.as_deref() == Some(channel))
        .map(|trigger| PadVolume {
            to_world: trigger.to_world,
            min: trigger.min,
            max: trigger.max,
            disabled: 0.0,
            set: oag_vex::pads::PadSet::default(),
        })
        .collect();
    let mut open: Vec<usize> = grid.into_iter().collect();
    let mut seen = vec![false; steps.len()];
    while let Some(at) = open.pop() {
        if std::mem::replace(&mut seen[at], true) {
            continue;
        }
        let step = &steps[at];
        let sends = (0..=LOOKS).any(|look| {
            let along = scaled(sub(step.to, step.from), look as f32 / LOOKS as f32);
            boxes.iter().any(|b| b.contains(add(step.from, along)))
        });
        if sends {
            return true;
        }
        if !taken[at] {
            open.extend(&step.next);
        }
    }
    false
}

/// The line's steps, along each path and on into the paths that follow it.
fn steps(track: &Track) -> Vec<Step> {
    let paths = &track.ai.paths;
    let mut first = Vec::with_capacity(paths.len());
    let mut count = 0;
    for path in paths {
        first.push(count);
        count += path.points.len();
    }
    let over = |path: usize, at: usize| {
        let point = &paths[path].points[at];
        let aside = scaled(point.lateral, point.racing_line);
        add(add(point.pos, aside), scaled(point.down, -OVER))
    };
    let mut steps = Vec::with_capacity(count);
    for (index, path) in paths.iter().enumerate() {
        let follows: Vec<usize> = (path.exit)
            .and_then(|junction| track.ai.junctions.get(junction))
            .into_iter()
            .flat_map(|junction| junction.next.into_iter().flatten())
            .filter(|&next| paths.get(next).is_some_and(|path| !path.points.is_empty()))
            .collect();
        for at in 0..path.points.len() {
            let from = over(index, at);
            if at + 1 < path.points.len() {
                steps.push(Step {
                    from,
                    to: over(index, at + 1),
                    next: vec![first[index] + at + 1],
                });
            } else {
                // Its end to the start of whatever follows; the first stands for the others, whose
                // first points are close together.
                steps.push(Step {
                    from,
                    to: follows.first().map_or(from, |&next| over(next, 0)),
                    next: follows.iter().map(|&next| first[next]).collect(),
                });
            }
        }
    }
    steps
}

type Triangle = [[f32; 3]; 3];

/// The triangles of the walls `mover` moves, where they are `second` seconds in, each with its
/// node's index.
fn walls(track: &Track, mover: &Mover, second: f32) -> Vec<(usize, Triangle)> {
    let mut walls = Vec::new();
    for part in &mover.parts {
        let node = &track.nodes[part.node];
        if !matches!(node.kind, SurfaceKind::Wall | SurfaceKind::TrackWall) {
            continue;
        }
        let (at, turn) = part.at(second);
        for mesh in &node.geometry.meshes {
            let corner = |i: u16| add(turned(turn, mesh.vertices[usize::from(i)]), at);
            walls.extend((mesh.triangles.iter()).map(|abc| (part.node, abc.map(corner))));
        }
    }
    walls
}

/// Whether `step` goes through the triangle, from either side.
fn meets(step: &Step, [a, b, c]: &Triangle) -> bool {
    let along = sub(step.to, step.from);
    let (ab, ac) = (sub(*b, *a), sub(*c, *a));
    let normal = cross(along, ac);
    let det = dot(ab, normal);
    if det == 0.0 {
        return false;
    }
    let from = sub(step.from, *a);
    let u = dot(from, normal) / det;
    let turned = cross(from, ab);
    let v = dot(along, turned) / det;
    let t = dot(ac, turned) / det;
    u >= 0.0 && v >= 0.0 && u + v <= 1.0 && (0.0..=1.0).contains(&t)
}
