//! Collision that moves: a lift, a gate, a sliding wall (`docs/formats/track-file.md`, "Moving
//! collision").
//!
//! One glTF animation drives colliders and art together. The colliders' half is here and not in
//! [`crate::art`], because the simulation never reads the art. The art's half of the same
//! animation is the [`crate::art::motion::Animation`] with the same name.
//!
//! The keys are kept as the file has them. Checking them takes arithmetic and `sqrt` alone.

use oag_vex::collision::{CollisionNode, SurfaceKind};

use crate::art::motion::{Back, Repeat, unit_length};
use crate::{Error, Track};

pub(crate) mod shut;

/// The fastest any point of a moving collider may go, in world units a second: the fastest the
/// contacts were tried at (`docs/physics/moving-collision.md`, "Against a wall").
pub const FASTEST: f32 = 120.0;
/// The longest an animation that moves collision may be, in seconds. A race looks along all of it
/// as it loads (`docs/physics/moving-collision.md`, "What it costs a race with parts").
pub const LONGEST: f32 = 120.0;
/// The most colliders that may move on one track. Every query asks each of them.
pub const MOST_PARTS: usize = 64;

/// What rounding may add to [`FASTEST`].
const ROUNDING: f32 = 1.001;
/// How far a point may be from where it began when a loop starts again.
const LOOP_GAP: f32 = 0.05;

/// One animation that moves colliders, all by one clock.
#[derive(Debug, Clone, PartialEq)]
pub struct Mover {
    /// The animation's name, its own on the track.
    pub name: String,
    /// What it does past its last key.
    pub repeat: Repeat,
    /// `oag_on`: the channel that starts it; `None` runs from the race's first tick.
    pub on: Option<String>,
    /// `oag_on_value`: with [`Self::on`], start only on an event carrying exactly this value.
    pub on_value: Option<f32>,
    /// `oag_off`: with [`Self::on`], what plays it backwards.
    pub back: Option<Back>,
    /// The colliders it moves.
    pub parts: Vec<Part>,
}

/// How one collision node moves. Its vertices are in its own space.
#[derive(Debug, Clone, PartialEq)]
pub struct Part {
    /// Its index in [`Track::nodes`].
    pub node: usize,
    /// Where it is without [`Self::moves`].
    pub translation: [f32; 3],
    /// How it is turned without [`Self::turns`], a unit quaternion `x, y, z, w`.
    pub rotation: [f32; 4],
    /// Positions by second, ascending and blended linearly.
    pub moves: Vec<(f32, [f32; 3])>,
    /// Turns by second, likewise.
    pub turns: Vec<(f32, [f32; 4])>,
    /// `oag_carries`: whether a floor takes a craft over it along. One that does not slides away
    /// under the craft, and lifts it all the same.
    pub carries: bool,
}

/// What happens to a craft a moving part leaves no room (`track.trapped`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Trapped {
    /// It is put back on the road, as after a fall.
    #[default]
    PutBack,
    /// It is destroyed.
    Destroyed,
}

impl Trapped {
    const ALL: [(Self, &str); 2] = [(Self::PutBack, "put_back"), (Self::Destroyed, "destroyed")];

    /// As the manifest has it; the default is left out.
    pub(crate) fn written(self) -> Option<String> {
        let (_, tag) = Self::ALL.into_iter().find(|(one, _)| *one == self)?;
        (self != Self::default()).then(|| tag.to_owned())
    }

    pub(crate) fn read(tag: Option<&str>) -> Result<Self, String> {
        let Some(tag) = tag else {
            return Ok(Self::default());
        };
        Self::ALL
            .into_iter()
            .find(|(_, known)| *known == tag)
            .map(|(one, _)| one)
            .ok_or_else(|| format!("track.trapped is {tag:?}; write \"put_back\" or \"destroyed\""))
    }
}

impl Mover {
    /// Whether another start plays it again, where nothing sends it back. One that stops elsewhere
    /// than it began plays once: starting over would take its colliders through whatever stands
    /// between.
    #[must_use]
    pub fn plays_again(&self, nodes: &[CollisionNode]) -> bool {
        self.repeat == Repeat::Clamp
            && self
                .parts
                .iter()
                .all(|part| part.gap(&nodes[part.node]) <= LOOP_GAP)
    }
}

impl Part {
    /// Where it stands before it moves: its translation and its rotation.
    #[must_use]
    pub fn start(&self) -> ([f32; 3], [f32; 4]) {
        (
            self.moves.first().map_or(self.translation, |key| key.1),
            self.turns.first().map_or(self.rotation, |key| key.1),
        )
    }

    /// Where it stands `second` seconds into its animation, blended as a race blends it.
    fn at(&self, second: f32) -> ([f32; 3], [f32; 4]) {
        let share = |from: f32, to: f32| (second - from) / (to - from);
        let held = |first: f32| second > first;
        let (first_at, first_turn) = self.start();
        let at = match segment(&self.moves, second) {
            Some([(t0, a), (t1, b)]) => add(a, scaled(sub(b, a), share(t0, t1))),
            None => (self.moves.last())
                .filter(|_| held(self.moves[0].0))
                .map_or(first_at, |key| key.1),
        };
        let turn = match segment(&self.turns, second) {
            Some([(t0, a), (t1, b)]) => {
                let dot = a[0] * b[0] + a[1] * b[1] + a[2] * b[2] + a[3] * b[3];
                let (side, t) = (if dot < 0.0 { -1.0 } else { 1.0 }, share(t0, t1));
                let q: [f32; 4] = std::array::from_fn(|i| a[i] + (b[i] * side - a[i]) * t);
                let long = q.iter().map(|c| c * c).sum::<f32>().sqrt();
                q.map(|c| c / long)
            }
            None => (self.turns.last())
                .filter(|_| held(self.turns[0].0))
                .map_or(first_turn, |key| key.1),
        };
        (at, turn)
    }

    /// The last second it has a key for.
    fn last(&self) -> f32 {
        let moved = self.moves.last().map_or(0.0, |key| key.0);
        moved.max(self.turns.last().map_or(0.0, |key| key.0))
    }

    /// The most any of its points is from its place at the start when the last key is reached.
    fn gap(&self, node: &CollisionNode) -> f32 {
        let (at, turn) = self.start();
        let end_at = self.moves.last().map_or(at, |key| key.1);
        let end_turn = self.turns.last().map_or(turn, |key| key.1);
        vertices(node)
            .map(|v| {
                length(sub(
                    add(turned(turn, v), at),
                    add(turned(end_turn, v), end_at),
                ))
            })
            .fold(0.0, f32::max)
    }
}

/// How fast a part goes at most, and between which seconds.
struct Pace {
    speed: f32,
    from: f32,
    to: f32,
}

/// The fastest any point of `node` goes as `part` moves it.
///
/// Between two keys the way is a straight line at one speed, and a turn blended component by
/// component is fastest halfway, at four times the tangent of a quarter of its angle over the
/// time it takes.
fn pace(part: &Part, node: &CollisionNode) -> Pace {
    let mut seconds: Vec<f32> = part.moves.iter().map(|key| key.0).collect();
    seconds.extend(part.turns.iter().map(|key| key.0));
    seconds.sort_by(f32::total_cmp);
    seconds.dedup();
    let mut fastest = Pace {
        speed: 0.0,
        from: 0.0,
        to: 0.0,
    };
    for pair in seconds.windows(2) {
        let (from, to) = (pair[0], pair[1]);
        let along = segment(&part.moves, from).map_or([0.0; 3], |[(t0, a), (t1, b)]| {
            scaled(sub(b, a), 1.0 / (t1 - t0))
        });
        let mut speed = length(along);
        if let Some([(t0, a), (t1, b)]) = segment(&part.turns, from) {
            speed = speed.max(turning_pace(node, along, (a, b), t1 - t0));
        }
        if speed > fastest.speed {
            fastest = Pace { speed, from, to };
        }
    }
    fastest
}

/// The fastest any point of `node` goes while it is taken `along` and turned from one quaternion
/// to another in `seconds`.
fn turning_pace(
    node: &CollisionNode,
    along: [f32; 3],
    (a, b): ([f32; 4], [f32; 4]),
    seconds: f32,
) -> f32 {
    let dot = a[0] * b[0] + a[1] * b[1] + a[2] * b[2] + a[3] * b[3];
    let side = if dot < 0.0 { -1.0 } else { 1.0 };
    let b = b.map(|c| c * side);
    // The vector part of `b * conj(a)`: the axis times the sine of half the angle.
    let (av, bv) = ([a[0], a[1], a[2]], [b[0], b[1], b[2]]);
    let axis = sub(sub(scaled(bv, a[3]), scaled(av, b[3])), cross(bv, av));
    let sine = length(axis);
    if sine <= 0.0 {
        return length(along);
    }
    let quarter = sine / (1.0 + dot * side);
    let spin = scaled(axis, 4.0 * quarter / seconds / sine);
    // Close enough together that no point's direction turns far between two of them.
    let steps = 1 + (quarter * 32.0) as usize;
    (0..=steps)
        .map(|step| {
            let t = step as f32 / steps as f32;
            let q: [f32; 4] = std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t);
            let long = q.iter().map(|c| c * c).sum::<f32>().sqrt();
            let q = q.map(|c| c / long);
            vertices(node)
                .map(|v| length(add(along, cross(spin, turned(q, v)))))
                .fold(0.0, f32::max)
        })
        .fold(0.0, f32::max)
}

type Key<T> = (f32, T);

/// The two keys whose way covers what follows `second`; `None` where the value is held.
fn segment<T: Copy>(keys: &[Key<T>], second: f32) -> Option<[Key<T>; 2]> {
    let next = keys.partition_point(|key| key.0 <= second);
    Some([*keys.get(next.checked_sub(1)?)?, *keys.get(next)?])
}

impl Track {
    /// How long a mover runs in seconds: to the last key of anything its animation moves, the art
    /// too, so that a collider and its picture start again together.
    #[must_use]
    pub fn mover_seconds(&self, mover: &Mover) -> f32 {
        let art = self.art.iter().flat_map(|art| &art.animations);
        art.filter(|animation| animation.name == mover.name)
            .map(crate::art::motion::Animation::duration)
            .chain(mover.parts.iter().map(Part::last))
            .fold(0.0, f32::max)
    }

    /// Leaves every moving collider standing where it starts, its vertices in the world like the
    /// others'. For what has no use for motion: a viewer, a map, a race that cannot move it. How
    /// many there were.
    pub fn stand_still(&mut self) -> usize {
        let parts: Vec<Part> = std::mem::take(&mut self.movers)
            .into_iter()
            .flat_map(|mover| mover.parts)
            .collect();
        for part in &parts {
            let (at, turn) = part.start();
            for mesh in &mut self.nodes[part.node].geometry.meshes {
                for vertex in &mut mesh.vertices {
                    *vertex = add(turned(turn, *vertex), at);
                }
            }
        }
        parts.len()
    }
}

/// What a message calls a collision node: its author's name for it, and its place in the file.
pub(crate) fn called(index: usize, name: Option<&str>) -> String {
    match name {
        Some(name) => format!("{name:?} (oag/collision/{index})"),
        None => format!("oag/collision/{index}"),
    }
}

/// Why a collider of this kind may not move, with what to do about it; `None` for one that may.
pub(crate) fn never_moves(kind: SurfaceKind) -> Option<&'static str> {
    match kind {
        SurfaceKind::Floor | SurfaceKind::Wall | SurfaceKind::TrackWall => None,
        SurfaceKind::MagFloor => Some(
            "a mag floor cannot move: take the animation off it, or make the part that moves an \
             ordinary floor",
        ),
        SurfaceKind::Reset => Some(
            "a reset surface cannot move: take the animation off it, and let it stand under the \
             whole way of what does move",
        ),
        _ => Some("it cannot move: take the animation off it, or tag it floor or wall"),
    }
}

fn refuse(what: &str, why: impl Into<String>) -> Error {
    Error::Range {
        what: what.to_owned(),
        why: why.into(),
    }
}

/// Checks what moves: each collider there, of a kind that may move and moved once, its keys well
/// formed, nowhere faster than [`FASTEST`], a loop that ends where it began, and none of it longer
/// than [`LONGEST`].
pub(crate) fn check(track: &Track) -> Result<(), Error> {
    let mut moved: Vec<usize> = Vec::new();
    for animation in track.art.iter().flat_map(|art| &art.animations) {
        let moves = track.movers.iter().any(|m| m.name == animation.name);
        if animation.back.is_some() && !moves {
            return Err(refuse(
                &format!("animation {:?}", animation.name),
                "oag_off: it moves no collision, and only what does goes back",
            ));
        }
    }
    for (index, mover) in track.movers.iter().enumerate() {
        let what = format!("animation {:?}", mover.name);
        check_animation(track, index, mover, &what)?;
        for part in &mover.parts {
            let Some(node) = track.nodes.get(part.node) else {
                return Err(refuse(
                    &what,
                    format!(
                        "it moves collision node {}, the track has {}",
                        part.node,
                        track.nodes.len()
                    ),
                ));
            };
            let what = called(part.node, node.name.as_deref());
            if moved.contains(&part.node) {
                return Err(refuse(
                    &what,
                    "two animations move it: put its keys into one",
                ));
            }
            moved.push(part.node);
            check_part(&what, part, node)?;
            if mover.repeat == Repeat::Loop {
                let gap = part.gap(node);
                if gap > LOOP_GAP {
                    return Err(refuse(
                        &what,
                        format!(
                            "its loop ends {gap:.1} units from where it began, so it would jump: \
                             make the last key the first pose again, or let it hold its last key \
                             (oag_loop \"clamp\")"
                        ),
                    ));
                }
            }
        }
        let seconds = track.mover_seconds(mover);
        if seconds > LONGEST {
            return Err(refuse(
                &what,
                format!(
                    "it is {seconds:.1} s long, and {LONGEST} is the most: put the last key of what \
                     it moves earlier, its picture's too"
                ),
            ));
        }
    }
    if moved.len() > MOST_PARTS {
        return Err(refuse(
            "moving collision",
            format!(
                "{} collision objects move, {MOST_PARTS} may: join the ones that move together",
                moved.len()
            ),
        ));
    }
    Ok(())
}

fn check_animation(track: &Track, index: usize, mover: &Mover, what: &str) -> Result<(), Error> {
    if mover.parts.is_empty() {
        return Err(refuse(what, "it moves no collider"));
    }
    if let Some(channel) = &mover.on {
        crate::props::check_channel(what, "oag_on", channel)?;
    }
    if mover.on_value.is_some_and(|value| !value.is_finite()) {
        return Err(refuse(what, "oag_on_value is not a finite number"));
    }
    if mover.on_value.is_some() && mover.on.is_none() {
        return Err(refuse(what, "oag_on_value needs an oag_on"));
    }
    if let Some(back) = &mover.back {
        check_back(what, mover, back)?;
    }
    let art: Vec<_> = track
        .art
        .iter()
        .flat_map(|art| &art.animations)
        .filter(|animation| animation.name == mover.name)
        .collect();
    let namesakes = track.movers[..index]
        .iter()
        .filter(|other| other.name == mover.name)
        .count();
    if namesakes > 0 || art.len() > 1 {
        return Err(refuse(
            what,
            "two animations have this name and one of them moves collision: give each its own",
        ));
    }
    let same = |animation: &crate::art::motion::Animation| {
        animation.repeat == mover.repeat
            && animation.on == mover.on
            && animation.on_value == mover.on_value
            && animation.back == mover.back
    };
    if !art.into_iter().all(same) {
        return Err(refuse(
            what,
            "its art and its collision disagree on oag_loop, oag_on or oag_off, or on their values",
        ));
    }
    Ok(())
}

fn check_back(what: &str, mover: &Mover, back: &Back) -> Result<(), Error> {
    crate::props::check_channel(what, "oag_off", &back.on)?;
    if back.value.is_some_and(|value| !value.is_finite()) {
        return Err(refuse(what, "oag_off_value is not a finite number"));
    }
    let [least, most] = Back::GIVES_WAY_RANGE;
    if back.gives_way != 0.0 && !(least..=most).contains(&back.gives_way) {
        return Err(refuse(
            what,
            format!(
                "oag_gives_way is {}: write {least} to {most} seconds, or 0 for a gate that never \
                 opens by itself",
                back.gives_way
            ),
        ));
    }
    let Some(on) = &mover.on else {
        return Err(refuse(
            what,
            "oag_off needs an oag_on: say what starts it too",
        ));
    };
    if mover.repeat == Repeat::Loop {
        return Err(refuse(
            what,
            "a loop cannot go back: let it hold its last key (oag_loop \"clamp\"), or take oag_off \
             away",
        ));
    }
    if back.hears(on, mover.on_value) {
        return Err(refuse(
            what,
            "one event would start it and send it back: give oag_off another channel than oag_on, \
             or each its own value",
        ));
    }
    Ok(())
}

fn check_part(what: &str, part: &Part, node: &CollisionNode) -> Result<(), Error> {
    if let Some(why) = never_moves(node.kind) {
        return Err(refuse(what, why));
    }
    if !part.carries && node.kind != SurfaceKind::Floor {
        return Err(refuse(
            what,
            "oag_carries is for a floor that moves: take it off",
        ));
    }
    if part.moves.is_empty() && part.turns.is_empty() {
        return Err(refuse(what, "no keys"));
    }
    let seconds = [
        part.moves.iter().map(|key| key.0).collect::<Vec<_>>(),
        part.turns.iter().map(|key| key.0).collect(),
    ];
    let values = part.moves.iter().flat_map(|key| key.1);
    let finite = seconds
        .iter()
        .flatten()
        .copied()
        .chain(values)
        .chain(part.translation)
        .all(f32::is_finite);
    if !finite {
        return Err(Error::NonFinite {
            record: what.to_owned(),
            field: "keys".into(),
        });
    }
    for times in &seconds {
        if times.first().is_some_and(|first| *first < 0.0)
            || times.windows(2).any(|pair| pair[0] >= pair[1])
        {
            return Err(refuse(
                what,
                "key times must start at or after 0 and strictly increase",
            ));
        }
    }
    unit_length(what, part.rotation)?;
    for key in &part.turns {
        unit_length(what, key.1)?;
    }
    let pace = pace(part, node);
    if pace.speed > FASTEST * ROUNDING {
        return Err(refuse(
            what,
            format!(
                "it goes {:.0} units a second between {:.2} s and {:.2} s, and {FASTEST} is the \
                 most: give it more time or a shorter way",
                pace.speed, pace.from, pace.to
            ),
        ));
    }
    Ok(())
}

fn vertices(node: &CollisionNode) -> impl Iterator<Item = [f32; 3]> {
    node.geometry
        .meshes
        .iter()
        .flat_map(|mesh| mesh.vertices.iter().copied())
}

fn add(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

fn sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn scaled(a: [f32; 3], by: f32) -> [f32; 3] {
    a.map(|c| c * by)
}

fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn length(a: [f32; 3]) -> f32 {
    dot(a, a).sqrt()
}

/// `v` turned by the unit quaternion `q`.
fn turned(q: [f32; 4], v: [f32; 3]) -> [f32; 3] {
    let axis = [q[0], q[1], q[2]];
    let twice = scaled(cross(axis, v), 2.0);
    add(add(v, scaled(twice, q[3])), cross(axis, twice))
}
