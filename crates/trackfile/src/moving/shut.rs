//! A gate that starts shut and has nothing on the road before it that would open it.

use oag_vex::collision::SurfaceKind;
use oag_vex::pads::PadVolume;

use super::{Mover, add, called, cross, dot, scaled, sub, turned};
use crate::Track;

/// How high over the road a craft's middle is taken to be, in world units.
const OVER: f32 = 4.0;
/// The places looked at between two points of the line.
const LOOKS: usize = 8;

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
        let walls = walls(track, mover);
        let shut =
            |step: &Step| (walls.iter()).find_map(|(node, abc)| meets(step, abc).then_some(*node));
        let Some(node) = steps.iter().find_map(shut) else {
            continue;
        };
        if !opened_on_the_way(track, channel, &steps, |step| shut(step).is_some()) {
            warnings.push(format!(
                "{} starts shut across the road, and between the grid and it nothing sends \
                 {channel:?}: put a trigger before it, or let it start open. Opponents wait at it \
                 for about 20 seconds",
                called(node, track.nodes[node].name.as_deref())
            ));
        }
    }
    warnings
}

/// Whether a craft that sets out from the grid meets a trigger that sends `channel` before
/// `shut` stops it, whichever way it takes.
fn opened_on_the_way(
    track: &Track,
    channel: &str,
    steps: &[Step],
    shut: impl Fn(&Step) -> bool,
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
    let grid = track.start.position;
    let far = |step: &Step| {
        let away = sub(step.from, grid);
        dot(away, away)
    };
    let nearest = (0..steps.len()).min_by(|&a, &b| far(&steps[a]).total_cmp(&far(&steps[b])));
    let mut open: Vec<usize> = nearest.into_iter().collect();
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
        if !shut(step) {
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

/// The triangles of the walls `mover` moves, where they start, each with its node's index.
fn walls(track: &Track, mover: &Mover) -> Vec<(usize, Triangle)> {
    let mut walls = Vec::new();
    for part in &mover.parts {
        let node = &track.nodes[part.node];
        if !matches!(node.kind, SurfaceKind::Wall | SurfaceKind::TrackWall) {
            continue;
        }
        let (at, turn) = part.start();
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
