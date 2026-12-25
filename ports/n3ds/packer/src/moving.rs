//! The `.move` file: the model's animation in the pack's own plain form.

use std::path::Path;

use anyhow::{Context as _, Result};
use oag_console_pack::moving as plain;
use oag_mesh::mesh::{AnimTrack, Model, Motion};
use oag_vex::vex;

fn channel(from: &vex::AnimChannel) -> plain::Channel {
    plain::Channel {
        times: from.times.clone(),
        values: from.values.clone(),
        w: from.w.clone(),
        wide: from.wide,
    }
}

fn keys(from: &vex::TexTransformTrack) -> plain::Keys {
    plain::Keys {
        times: from.times.clone(),
        values: from.values.clone(),
    }
}

pub use oag_console_pack::moving::Card;

/// What the file says of the pack's draws, each entry by a draw's place in the pack.
pub struct Draws {
    /// The node and the track each hangs on.
    pub hung: Vec<(u16, u16)>,
    pub queue: Vec<plain::Queue>,
    /// The draws of weapon pads, and which pad.
    pub pads: Vec<(u16, u16)>,
}

pub fn write(
    model: &Model,
    draws: Draws,
    hidden: plain::Hidden,
    card: Card,
    rig: Option<plain::Rig>,
    pack: &Path,
) -> Result<()> {
    let nodes = model
        .anim_nodes
        .iter()
        .map(|node| {
            let Motion::Vex(t) = &node.transform else {
                anyhow::bail!("a node is moved by something other than an Anim Transform");
            };
            Ok(plain::Node {
                parent: node.parent.map(u16::try_from).transpose()?,
                above: node.static_above,
                translation: channel(&t.translation),
                quantum: t.translation_quantum,
                base: t.translation_base,
                rotation: channel(&t.rotation),
                scale: channel(&t.scale),
                seconds_per_key: t.seconds_per_key,
                flags: t.flags,
                rate_denominator: t.rate_denominator,
                loop_seconds: t.loop_seconds,
                step: t.step,
            })
        })
        .collect::<Result<Vec<_>>>()?;
    let tracks = model
        .anim_tracks
        .iter()
        .map(|track| {
            let AnimTrack::Psp(t) = track else {
                anyhow::bail!("a texture moves by something other than a TEXOFFSET block");
            };
            Ok(plain::Track {
                offset: keys(&t.offset),
                scale: keys(&t.scale),
                seconds_per_key: t.seconds_per_key,
                loop_seconds: t.loop_seconds,
                step: t.step,
            })
        })
        .collect::<Result<Vec<_>>>()?;
    let moving = plain::Moving {
        draws: draws.hung,
        nodes,
        tracks,
        hidden,
        queue: draws.queue,
        card,
        rig,
        pads: draws.pads,
    };
    let bytes = plain::write(&moving);
    anyhow::ensure!(
        plain::read(&bytes).as_ref() == Some(&moving),
        "the .move file does not read back"
    );
    let path = pack.with_extension("move");
    std::fs::write(&path, &bytes).with_context(|| path.display().to_string())?;
    println!(
        "moving: {} nodes, {} texture transforms, {} of {} draws hang on one, {} bytes",
        moving.nodes.len(),
        moving.tracks.len(),
        moving.draws.iter().filter(|d| **d != (0, 0)).count(),
        moving.draws.len(),
        bytes.len()
    );
    Ok(())
}
