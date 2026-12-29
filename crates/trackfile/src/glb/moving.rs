//! Colliders that move, in the glb: a collision node an animation targets carries its rest pose
//! as `translation` and `rotation`, its vertices in its own space, and `oag_carries` when a floor
//! does not take a craft along. The animation is the same glTF one that moves the art.

use serde_json::{Value, json};

use super::Error;
use crate::art::motion::{Animation, Channel, Interpolation, Keys};
use crate::moving::{Mover, Part, called, never_moves};

/// A collision node an animation targets.
pub(super) struct Target {
    /// Its node in the glb.
    pub at: usize,
    pub part: Part,
}

/// What `node` says of itself; its keys come with the animations.
///
/// # Errors
///
/// A matrix or a scale: a collider moves and turns, and is never stretched.
pub(super) fn target(
    node: &gltf::Node<'_>,
    index: usize,
    name: Option<&str>,
) -> Result<Target, Error> {
    let what = called(index, name);
    let refuse = |why: &str| Error::Range {
        what: what.clone(),
        why: why.into(),
    };
    let rest = super::anim::trs_of(node).ok_or_else(|| {
        refuse("it moves and its node has a matrix: write translation and rotation")
    })?;
    if rest.scale != [1.0; 3] {
        return Err(refuse(
            "it moves and its node has a scale: apply the scale to its mesh",
        ));
    }
    Ok(Target {
        at: node.index(),
        part: Part {
            node: index,
            translation: rest.translation,
            rotation: rest.rotation,
            moves: Vec::new(),
            turns: Vec::new(),
            carries: true,
        },
    })
}

/// A node's `oag_carries`, for a floor that moves alone.
pub(super) fn carries(
    extras: Option<&Value>,
    moves: bool,
    index: usize,
    name: Option<&str>,
) -> Result<bool, Error> {
    let Some(value) = extras.and_then(|extras| extras.get("oag_carries")) else {
        return Ok(true);
    };
    let refuse = |why: String| Error::Range {
        what: called(index, name),
        why,
    };
    if !moves {
        return Err(refuse(
            "oag_carries is for a floor that moves: take it off".into(),
        ));
    }
    value
        .as_bool()
        .ok_or_else(|| refuse(format!("oag_carries is {value}; write true or false")))
}

/// Puts one channel's keys on `part`.
///
/// # Errors
///
/// A kind that never moves, a `STEP` (a wall would appear inside a craft), a scale, a second
/// channel for the same property.
pub(super) fn add_keys(
    part: &mut Part,
    node: &oag_vex::collision::CollisionNode,
    interpolation: Interpolation,
    times: Vec<f32>,
    keys: Keys,
) -> Result<(), Error> {
    let what = called(part.node, node.name.as_deref());
    let refuse = |why: String| {
        Err(Error::Range {
            what: what.clone(),
            why,
        })
    };
    if let Some(why) = never_moves(node.kind) {
        return refuse(why.into());
    }
    if interpolation == Interpolation::Step {
        return refuse(
            "a STEP key would make it jump: use LINEAR keys, with the time it takes to get there"
                .into(),
        );
    }
    let given = match &keys {
        Keys::Translation(k) | Keys::Scale(k) => k.len(),
        Keys::Rotation(k) => k.len(),
    };
    if given != times.len() {
        return refuse(format!("{given} keys for {} times", times.len()));
    }
    let had = match keys {
        Keys::Translation(k) => {
            let new = times.into_iter().zip(k).collect();
            std::mem::replace(&mut part.moves, new).len()
        }
        Keys::Rotation(k) => {
            let new = times.into_iter().zip(k).collect();
            std::mem::replace(&mut part.turns, new).len()
        }
        Keys::Scale(_) => {
            return refuse(
                "its size is animated: a collider moves and turns, and keeps its size".into(),
            );
        }
    };
    if had > 0 {
        return refuse("a second channel drives the same property: put its keys into one".into());
    }
    Ok(())
}

/// The rest pose and `oag_carries` on the glb node of `part`.
pub(super) fn set_rest(node: &mut Value, part: &Part) {
    let rest = crate::art::motion::Trs {
        translation: part.translation,
        rotation: part.rotation,
        ..crate::art::motion::Trs::IDENTITY
    };
    super::anim::set_trs(node, &rest);
    if !part.carries {
        node["extras"]["oag_carries"] = json!(false);
    }
}

/// Every channel of `mover` with the glb node it drives. `nodes[i]` is collision node `i`'s.
pub(super) fn channels(mover: &Mover, nodes: &[usize]) -> Vec<(usize, Vec<f32>, Keys)> {
    let mut out = Vec::new();
    for part in &mover.parts {
        let at = nodes[part.node];
        if !part.moves.is_empty() {
            let (times, keys) = part.moves.iter().copied().unzip();
            out.push((at, times, Keys::Translation(keys)));
        }
        if !part.turns.is_empty() {
            let (times, keys) = part.turns.iter().copied().unzip();
            out.push((at, times, Keys::Rotation(keys)));
        }
    }
    out
}

/// `mover` as an animation with these art `channels`, for what the two halves write alike.
pub(super) fn animation(mover: &Mover, channels: Vec<Channel>) -> Animation {
    Animation {
        name: mover.name.clone(),
        repeat: mover.repeat,
        channels,
        on: mover.on.clone(),
        on_value: mover.on_value,
        back: mover.back.clone(),
        moves_collision: true,
    }
}

/// `animation`'s clock moving `parts`.
pub(super) fn mover(animation: &Animation, parts: Vec<Part>) -> Mover {
    Mover {
        name: animation.name.clone(),
        repeat: animation.repeat,
        on: animation.on.clone(),
        on_value: animation.on_value,
        back: animation.back.clone(),
        parts,
    }
}
