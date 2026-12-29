//! The art's motion in the glb (ADR-0076 decision 10): a moving mesh node's
//! rest pose as its glTF `translation`, `rotation` and `scale`, the sun as an
//! `oag/sun` node carrying only a rest rotation, and glTF `animations` whose
//! samplers are float accessors, read and written bit for bit. `oag_loop`
//! (`loop`, `clamp`) is an extra on the animation. Nothing is sampled here. An animation moves
//! collision nodes too ([`super::moving`]).

use gltf::accessor::{DataType, Dimensions, Item, Iter};
use gltf::animation::{Interpolation as GltfInterpolation, Property};
use serde_json::{Value, json};

use super::moving;
use super::{ARRAY_BUFFER, Bin, Error, FLOAT};
use crate::art::Art;
use crate::art::motion::{Animation, Back, Channel, Interpolation, Keys, Repeat, Target, Trs};
use crate::moving::Mover;

/// The sun's node: no mesh, a rest rotation.
pub(super) const SUN: &str = "oag/sun";

/// The rest pose on `node`, glTF's decomposed form; identity parts are left out.
pub(super) fn set_trs(node: &mut Value, trs: &Trs) {
    if trs.translation != Trs::IDENTITY.translation {
        node["translation"] = json!(trs.translation);
    }
    if trs.rotation != Trs::IDENTITY.rotation {
        node["rotation"] = json!(trs.rotation);
    }
    if trs.scale != Trs::IDENTITY.scale {
        node["scale"] = json!(trs.scale);
    }
}

/// A node's decomposed transform, or `None` for one given as a matrix that is
/// not the identity (refused by the caller).
pub(super) fn trs_of(node: &gltf::Node<'_>) -> Option<Trs> {
    match node.transform() {
        gltf::scene::Transform::Decomposed {
            translation,
            rotation,
            scale,
        } => Some(Trs {
            translation,
            rotation,
            scale,
        }),
        gltf::scene::Transform::Matrix { .. } => None,
    }
}

/// The glb nodes an animation's channels drive.
#[derive(Default)]
pub(super) struct Driven {
    /// `meshes[i]` is art mesh `i`'s.
    pub meshes: Vec<usize>,
    pub sun: Option<usize>,
    /// `collision[i]` is collision node `i`'s.
    pub collision: Vec<usize>,
}

/// The glTF `animations` array: the art's in their order, each with what it moves of the
/// collision, then the movers with no art. Empty when nothing moves, so a file with no motion
/// is byte for byte what it was before motion existed.
pub(super) fn write(
    bin: &mut Bin,
    art: Option<&Art>,
    movers: &[Mover],
    driven: &Driven,
) -> Vec<Value> {
    let drawn = art.map_or(&[][..], |art| &art.animations);
    let alone: Vec<Animation> = movers
        .iter()
        .filter(|mover| drawn.iter().all(|animation| animation.name != mover.name))
        .map(|mover| moving::animation(mover, Vec::new()))
        .collect();
    let mut out = Vec::new();
    for anim in drawn.iter().chain(&alone) {
        let mut samplers = Vec::new();
        let mut channels = Vec::new();
        let mut channel =
            |node: usize, interpolation: Interpolation, times: &[f32], keys: &Keys| {
                let lo = f64::from(times[0]);
                let hi = f64::from(*times.last().expect("validated: keys"));
                let bytes: Vec<u8> = times.iter().flat_map(|t| t.to_le_bytes()).collect();
                let input = bin.add(&bytes, FLOAT, "SCALAR", times.len(), ARRAY_BUFFER, None);
                bin.accessors[input]["min"] = json!([lo]);
                bin.accessors[input]["max"] = json!([hi]);
                let output = match keys {
                    Keys::Translation(k) | Keys::Scale(k) => bin.floats(k, "VEC3"),
                    Keys::Rotation(k) => bin.floats(k, "VEC4"),
                };
                samplers.push(json!({
                    "input": input, "output": output,
                    "interpolation": interpolation.tag(),
                }));
                channels.push(json!({
                    "sampler": samplers.len() - 1,
                    "target": { "node": node, "path": keys.path() },
                }));
            };
        for ch in &anim.channels {
            let node = match ch.target {
                Target::Mesh(m) => driven.meshes[m],
                Target::Sun => driven.sun.expect("validated: a turned sun has a node"),
            };
            channel(node, ch.interpolation, &ch.times, &ch.keys);
        }
        for mover in movers.iter().filter(|mover| mover.name == anim.name) {
            for (node, times, keys) in moving::channels(mover, &driven.collision) {
                channel(node, Interpolation::Linear, &times, &keys);
            }
        }
        out.push(json!({
            "name": anim.name,
            "channels": channels,
            "samplers": samplers,
            "extras": anim_extras(anim),
        }));
    }
    out
}

fn floats<T: Item>(
    what: &str,
    accessor: gltf::Accessor<'_>,
    dims: Dimensions,
    blob: &[u8],
) -> Result<Vec<T>, Error> {
    if accessor.data_type() != DataType::F32 || accessor.dimensions() != dims {
        return Err(Error::accessor(
            what,
            "sampler",
            format!("not float {dims:?} (normalised integer keys are not read)"),
        ));
    }
    Iter::<T>::new(accessor, |_| Some(blob))
        .map(Iterator::collect)
        .ok_or_else(|| Error::accessor(what, "sampler", "unreadable accessor"))
}

/// Why the node called `name` never moves, with what to do about it.
fn never_moves(name: &str) -> &'static str {
    if name == super::SPEEDUP || name == super::WEAPON {
        "a pad cannot move: take the animation off it, and put the pad on road that stands still"
    } else if name == super::TRIGGERS {
        "a trigger cannot move: take the animation off it"
    } else if name == super::START || name.starts_with(super::SPLINE) {
        "the line the race follows cannot move: take the animation off it"
    } else {
        "only art, the sun, and collision tagged floor or wall move: take the animation off it"
    }
}

/// Every animation of the document: what each moves of the art and the sun, and what each moves
/// of the collision. `target_of` finds the art mesh or the sun at a glb node index; `colliders`
/// are the collision nodes an animation targets, of `nodes`. Any other node is refused by name.
pub(super) fn read(
    doc: &gltf::Document,
    blob: &[u8],
    target_of: impl Fn(usize) -> Option<Target>,
    colliders: &[moving::Target],
    nodes: &[oag_vex::collision::CollisionNode],
) -> Result<(Vec<Animation>, Vec<Mover>), Error> {
    let mut out = Vec::new();
    let mut movers = Vec::new();
    for (a, anim) in doc.animations().enumerate() {
        let name = anim.name().unwrap_or("").to_string();
        let what = format!("animation {a} ({name})");
        let extras: Option<Value> = anim
            .extras()
            .as_ref()
            .and_then(|raw| serde_json::from_str(raw.get()).ok());
        let repeat = match extras.as_ref().and_then(|e| e.get("oag_loop")) {
            None => Repeat::Loop,
            Some(v) => v.as_str().and_then(Repeat::from_tag).ok_or_else(|| {
                Error::accessor(
                    &what,
                    "oag_loop",
                    format!("{v} is not \"loop\" or \"clamp\""),
                )
            })?,
        };
        let mut channels = Vec::new();
        let mut parts: Vec<crate::moving::Part> = Vec::new();
        for (c, ch) in anim.channels().enumerate() {
            let what = format!("{what} channel {c}");
            let node = ch.target().node();
            let target = target_of(node.index());
            let collider = colliders.iter().find(|c| c.at == node.index());
            if target.is_none() && collider.is_none() {
                let name = node.name().unwrap_or("");
                return Err(Error::Range {
                    what,
                    why: format!("it moves node {name:?}: {}", never_moves(name)),
                });
            }
            let sampler = ch.sampler();
            let interpolation = match sampler.interpolation() {
                GltfInterpolation::Linear => Interpolation::Linear,
                GltfInterpolation::Step => Interpolation::Step,
                GltfInterpolation::CubicSpline => {
                    return Err(Error::accessor(
                        &what,
                        "interpolation",
                        "CUBICSPLINE is not read; sample it to LINEAR keys",
                    ));
                }
            };
            let times: Vec<f32> = floats(&what, sampler.input(), Dimensions::Scalar, blob)?;
            let output = sampler.output();
            let keys = match ch.target().property() {
                Property::Translation => {
                    Keys::Translation(floats(&what, output, Dimensions::Vec3, blob)?)
                }
                Property::Rotation => {
                    Keys::Rotation(floats(&what, output, Dimensions::Vec4, blob)?)
                }
                Property::Scale => Keys::Scale(floats(&what, output, Dimensions::Vec3, blob)?),
                Property::MorphTargetWeights => {
                    return Err(Error::accessor(&what, "path", "morph weights are not read"));
                }
            };
            if let Some(target) = target {
                channels.push(Channel {
                    target,
                    interpolation,
                    times,
                    keys,
                });
            } else if let Some(collider) = collider {
                let of = collider.part.node;
                let at = parts.iter().position(|part| part.node == of);
                let at = at.unwrap_or_else(|| {
                    parts.push(collider.part.clone());
                    parts.len() - 1
                });
                moving::add_keys(&mut parts[at], &nodes[of], interpolation, times, keys)?;
            }
        }
        let on = channel_name(&what, extras.as_ref(), "oag_on")?;
        let on_value = number(&what, extras.as_ref(), "oag_on_value")?;
        if on.is_none() && on_value.is_some() {
            return Err(Error::accessor(&what, "oag_on_value", "needs an oag_on"));
        }
        let off_value = number(&what, extras.as_ref(), "oag_off_value")?;
        let gives_way = number(&what, extras.as_ref(), "oag_gives_way")?;
        let back = channel_name(&what, extras.as_ref(), "oag_off")?.map(|on| Back {
            on,
            value: off_value,
            gives_way: gives_way.unwrap_or(Back::GIVES_WAY),
        });
        for (key, given) in [("oag_off_value", off_value), ("oag_gives_way", gives_way)] {
            if back.is_none() && given.is_some() {
                return Err(Error::accessor(&what, key, "needs an oag_off"));
            }
        }
        let animation = Animation {
            name,
            repeat,
            channels,
            on,
            on_value,
            back,
            moves_collision: !parts.is_empty(),
        };
        if !parts.is_empty() {
            movers.push(moving::mover(&animation, parts));
            if animation.channels.is_empty() {
                continue;
            }
        }
        out.push(animation);
    }
    Ok((out, movers))
}

/// The channel an extra of an animation names.
fn channel_name(
    what: &str,
    extras: Option<&Value>,
    key: &'static str,
) -> Result<Option<String>, Error> {
    extras.and_then(|e| e.get(key)).map_or(Ok(None), |v| {
        let name = v.as_str().map(str::to_owned);
        name.map(Some)
            .ok_or_else(|| Error::accessor(what, key, format!("{v} is not a channel name")))
    })
}

/// The number an extra of an animation gives.
fn number(what: &str, extras: Option<&Value>, key: &'static str) -> Result<Option<f32>, Error> {
    extras.and_then(|e| e.get(key)).map_or(Ok(None), |v| {
        let value = v.as_f64().map(|f| f as f32).filter(|f| f.is_finite());
        value
            .map(Some)
            .ok_or_else(|| Error::accessor(what, key, format!("{v} is not a finite number")))
    })
}

/// An animation's extras: `oag_loop`, `oag_on` when a channel starts it, and `oag_off` when one
/// sends it back.
fn anim_extras(anim: &Animation) -> Value {
    let mut extras = json!({ "oag_loop": anim.repeat.tag() });
    if let Some(on) = &anim.on {
        extras["oag_on"] = json!(on);
        if let Some(value) = anim.on_value {
            extras["oag_on_value"] = json!(value);
        }
    }
    if let Some(back) = &anim.back {
        extras["oag_off"] = json!(back.on);
        if let Some(value) = back.value {
            extras["oag_off_value"] = json!(value);
        }
        if back.gives_way != Back::GIVES_WAY {
            extras["oag_gives_way"] = json!(back.gives_way);
        }
    }
    extras
}
